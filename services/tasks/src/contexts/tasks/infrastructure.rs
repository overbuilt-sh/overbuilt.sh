use std::collections::HashMap;

use anyhow::Context as _;
use chrono::{DateTime, NaiveDate, Utc};
use futures_util::future::BoxFuture;
use sqlx::types::Json;
use sqlx::{PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

use super::application::{Claim, Holder, Length, Link, Priority, Status, Task, TaskQuery, TaskStore, TaskView};
use crate::kernel::{ClaimId, ProjectId, TaskId, UserId};

pub struct PgTasks {
    db: PgPool,
}

impl PgTasks {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    /// The tasks in one column of the dependencies whose other column is `id`: open ones first.
    async fn linked(&self, column: &'static str, other: &'static str, id: TaskId) -> anyhow::Result<Vec<TaskView>> {
        let rows: Vec<ViewRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{} WHERE t.id IN (SELECT {column} FROM task_dependencies WHERE {other} = $1)
             ORDER BY t.status IN {OPEN} DESC, t.position, t.created_at",
            view_select()
        )))
        .bind(id.as_uuid())
        .fetch_all(&self.db)
        .await?;
        rows.into_iter().map(ViewRow::into_view).collect()
    }
}

#[derive(sqlx::FromRow)]
struct TaskRow {
    id: Uuid,
    project_id: Uuid,
    parent_id: Option<Uuid>,
    title: String,
    notes: String,
    status: String,
    priority: String,
    due_date: Option<NaiveDate>,
    tags: Vec<String>,
    links: Json<Vec<Link>>,
    assignee_id: Option<Uuid>,
    assigned_by: Option<Uuid>,
    assigned_at: Option<DateTime<Utc>>,
    created_by: Uuid,
    reminder_at: Option<DateTime<Utc>>,
    reminded_at: Option<DateTime<Utc>>,
    snoozed_until: Option<DateTime<Utc>>,
    completed_at: Option<DateTime<Utc>>,
    completed_by: Option<Uuid>,
    claim_id: Option<Uuid>,
    claim_user_id: Option<Uuid>,
    claim_agent: Option<String>,
    claim_minutes: Option<i32>,
    claimed_at: Option<DateTime<Utc>>,
    claim_expires_at: Option<DateTime<Utc>>,
    position: f64,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl TaskRow {
    fn into_task(self) -> anyhow::Result<Task> {
        let claim = match self.claim_id {
            None => None,
            Some(id) => Some(Claim {
                id: ClaimId::from_uuid(id),
                user: UserId::from_uuid(self.claim_user_id.context("stored claim has no user")?),
                agent: self.claim_agent.context("stored claim has no app")?,
                length: self.claim_minutes.map_or(Length::UntilDone, Length::Minutes),
                claimed_at: self.claimed_at.context("stored claim has no start")?,
                expires_at: self.claim_expires_at,
            }),
        };
        Ok(Task {
            id: TaskId::from_uuid(self.id),
            project: ProjectId::from_uuid(self.project_id),
            parent: self.parent_id.map(TaskId::from_uuid),
            title: self.title,
            notes: self.notes,
            status: Status::parse(&self.status).ok().context("stored status is unknown")?,
            priority: Priority::parse(&self.priority).ok().context("stored priority is unknown")?,
            due_date: self.due_date,
            tags: self.tags,
            links: self.links.0,
            assignee: self.assignee_id.map(UserId::from_uuid),
            assigned_by: self.assigned_by.map(UserId::from_uuid),
            assigned_at: self.assigned_at,
            created_by: UserId::from_uuid(self.created_by),
            reminder_at: self.reminder_at,
            reminded_at: self.reminded_at,
            snoozed_until: self.snoozed_until,
            completed_at: self.completed_at,
            completed_by: self.completed_by.map(UserId::from_uuid),
            claim,
            position: self.position,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

#[derive(sqlx::FromRow)]
struct ViewRow {
    #[sqlx(flatten)]
    task: TaskRow,
    subtask_count: i64,
    subtasks_done: i64,
    comment_count: i64,
    open_blockers: Vec<Uuid>,
}

impl ViewRow {
    fn into_view(self) -> anyhow::Result<TaskView> {
        Ok(TaskView {
            task: self.task.into_task()?,
            subtask_count: self.subtask_count,
            subtasks_done: self.subtasks_done,
            comment_count: self.comment_count,
            open_blockers: self.open_blockers.into_iter().map(TaskId::from_uuid).collect(),
        })
    }
}

const COLUMNS: &str = "t.id, t.project_id, t.parent_id, t.title, t.notes, t.status, t.priority, t.due_date, t.tags, t.links, \
    t.assignee_id, t.assigned_by, t.assigned_at, t.created_by, t.reminder_at, t.reminded_at, t.snoozed_until, t.completed_at, t.completed_by, \
    t.claim_id, t.claim_user_id, t.claim_agent, t.claim_minutes, t.claimed_at, t.claim_expires_at, t.position, t.created_at, t.updated_at";

/// Tasks with their subtask and comment counts, and what blocks them.
fn view_select() -> String {
    format!(
        "SELECT {COLUMNS}, \
         (SELECT count(*) FROM tasks s WHERE s.parent_id = t.id) AS subtask_count, \
         (SELECT count(*) FROM tasks s WHERE s.parent_id = t.id AND s.status = 'done') AS subtasks_done, \
         (SELECT count(*) FROM comments c WHERE c.task_id = t.id) AS comment_count, \
         ARRAY(SELECT b.id FROM task_dependencies d JOIN tasks b ON b.id = d.blocker_id \
               WHERE d.task_id = t.id AND b.status IN {OPEN} ORDER BY b.position, b.created_at) AS open_blockers \
         FROM tasks t"
    )
}

const OPEN: &str = "('todo', 'in_progress', 'waiting')";

/// Most urgent first: by due date, then priority, then newest.
const BY_URGENCY: &str = " ORDER BY t.due_date ASC NULLS LAST, \
    CASE t.priority WHEN 'urgent' THEN 0 WHEN 'high' THEN 1 WHEN 'medium' THEN 2 WHEN 'low' THEN 3 ELSE 4 END, t.created_at DESC";

/// `(anyone, claim)` for the two parameters of a claim check: a person passes
/// whatever the claim; an app needs the task's claim, or for none to be live.
fn holder_parts(holder: Holder) -> (bool, Option<Uuid>) {
    match holder {
        Holder::Person => (true, None),
        Holder::App(claim) => (false, claim.map(ClaimId::as_uuid)),
    }
}

fn ids<T: Copy>(values: &[T], uuid: impl Fn(T) -> Uuid) -> Vec<Uuid> {
    values.iter().map(|value| uuid(*value)).collect()
}

/// `%text%` for ILIKE, with its wildcards escaped.
fn contains_pattern(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    format!("%{escaped}%")
}

impl TaskStore for PgTasks {
    fn insert<'a>(&'a self, task: &'a Task) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query(
                "INSERT INTO tasks (id, project_id, parent_id, title, notes, status, priority, due_date, tags, links, assignee_id, assigned_by,
                    assigned_at, created_by, reminder_at, reminded_at, snoozed_until, completed_at, position, created_at, updated_at, completed_by)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22)",
            )
            .bind(task.id.as_uuid())
            .bind(task.project.as_uuid())
            .bind(task.parent.map(TaskId::as_uuid))
            .bind(&task.title)
            .bind(&task.notes)
            .bind(task.status.as_str())
            .bind(task.priority.as_str())
            .bind(task.due_date)
            .bind(&task.tags)
            .bind(Json(&task.links))
            .bind(task.assignee.map(UserId::as_uuid))
            .bind(task.assigned_by.map(UserId::as_uuid))
            .bind(task.assigned_at)
            .bind(task.created_by.as_uuid())
            .bind(task.reminder_at)
            .bind(task.reminded_at)
            .bind(task.snoozed_until)
            .bind(task.completed_at)
            .bind(task.position)
            .bind(task.created_at)
            .bind(task.updated_at)
            .bind(task.completed_by.map(UserId::as_uuid))
            .execute(&self.db)
            .await?;
            Ok(())
        })
    }

    fn task(&self, id: TaskId) -> BoxFuture<'_, anyhow::Result<Option<Task>>> {
        Box::pin(async move {
            let row: Option<TaskRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {COLUMNS} FROM tasks t WHERE t.id = $1")))
                .bind(id.as_uuid())
                .fetch_optional(&self.db)
                .await?;
            row.map(TaskRow::into_task).transpose()
        })
    }

    fn view(&self, id: TaskId) -> BoxFuture<'_, anyhow::Result<Option<TaskView>>> {
        Box::pin(async move {
            let row: Option<ViewRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{} WHERE t.id = $1", view_select())))
                .bind(id.as_uuid())
                .fetch_optional(&self.db)
                .await?;
            row.map(ViewRow::into_view).transpose()
        })
    }

    fn save<'a>(&'a self, task: &'a Task, holder: Holder) -> BoxFuture<'a, anyhow::Result<bool>> {
        Box::pin(async move {
            let (anyone, claim) = holder_parts(holder);
            let saved = sqlx::query(
                "UPDATE tasks SET project_id = $2, title = $3, notes = $4, status = $5, priority = $6, due_date = $7, tags = $8, links = $9,
                    assignee_id = $10, assigned_by = $11, assigned_at = $12, reminder_at = $13, reminded_at = $14, snoozed_until = $15,
                    completed_at = $16, position = $17, updated_at = $18,
                    claim_id = CASE WHEN $5 IN ('done', 'cancelled') THEN NULL ELSE claim_id END,
                    claim_expires_at = CASE WHEN claim_id = $20 THEN greatest(claim_expires_at, $18 + make_interval(mins => claim_minutes))
                                            ELSE claim_expires_at END,
                    claim_moved = claim_moved AND status = $5, completed_by = $21
                 WHERE id = $1 AND ($19 OR claim_id = $20 OR ($20 IS NULL AND (claim_id IS NULL OR claim_expires_at <= $18)))",
            )
            .bind(task.id.as_uuid())
            .bind(task.project.as_uuid())
            .bind(&task.title)
            .bind(&task.notes)
            .bind(task.status.as_str())
            .bind(task.priority.as_str())
            .bind(task.due_date)
            .bind(&task.tags)
            .bind(Json(&task.links))
            .bind(task.assignee.map(UserId::as_uuid))
            .bind(task.assigned_by.map(UserId::as_uuid))
            .bind(task.assigned_at)
            .bind(task.reminder_at)
            .bind(task.reminded_at)
            .bind(task.snoozed_until)
            .bind(task.completed_at)
            .bind(task.position)
            .bind(task.updated_at)
            .bind(anyone)
            .bind(claim)
            .bind(task.completed_by.map(UserId::as_uuid))
            .execute(&self.db)
            .await?;
            Ok(saved.rows_affected() > 0)
        })
    }

    fn delete(&self, id: TaskId, holder: Holder, now: DateTime<Utc>) -> BoxFuture<'_, anyhow::Result<bool>> {
        Box::pin(async move {
            let (anyone, claim) = holder_parts(holder);
            let deleted = sqlx::query(
                "DELETE FROM tasks t WHERE t.id = $1 AND ($2 OR (
                    (t.claim_id = $3 OR ($3 IS NULL AND (t.claim_id IS NULL OR t.claim_expires_at <= $4)))
                    AND NOT EXISTS (SELECT 1 FROM tasks s WHERE s.parent_id = t.id AND s.claim_id IS NOT NULL AND (s.claim_expires_at IS NULL OR s.claim_expires_at > $4))))",
            )
            .bind(id.as_uuid())
            .bind(anyone)
            .bind(claim)
            .bind(now)
            .execute(&self.db)
            .await?;
            Ok(deleted.rows_affected() > 0)
        })
    }

    fn claim<'a>(&'a self, id: TaskId, claim: &'a Claim) -> BoxFuture<'a, anyhow::Result<bool>> {
        Box::pin(async move {
            let claimed = sqlx::query(sqlx::AssertSqlSafe(format!(
                "UPDATE tasks SET claim_id = $2, claim_user_id = $3, claim_agent = $4, claim_minutes = $5, claimed_at = $6, claim_expires_at = $7,
                    claim_moved = status <> 'in_progress' OR claim_moved, status = 'in_progress', updated_at = $6
                 WHERE id = $1 AND status IN {OPEN} AND (claim_id IS NULL OR claim_expires_at <= $6)
                   AND NOT EXISTS (SELECT 1 FROM task_dependencies d JOIN tasks b ON b.id = d.blocker_id WHERE d.task_id = $1 AND b.status IN {OPEN})"
            )))
            .bind(id.as_uuid())
            .bind(claim.id.as_uuid())
            .bind(claim.user.as_uuid())
            .bind(&claim.agent)
            .bind(claim.length.minutes())
            .bind(claim.claimed_at)
            .bind(claim.expires_at)
            .execute(&self.db)
            .await?;
            Ok(claimed.rows_affected() > 0)
        })
    }

    fn renew(&self, id: TaskId, claim: ClaimId, length: Option<Length>, now: DateTime<Utc>) -> BoxFuture<'_, anyhow::Result<bool>> {
        Box::pin(async move {
            let renewed = sqlx::query(
                "UPDATE tasks SET claim_minutes = CASE WHEN $3 THEN $4 ELSE claim_minutes END,
                    claim_expires_at = CASE WHEN $3 THEN $5 ELSE greatest(claim_expires_at, $6 + make_interval(mins => claim_minutes)) END
                 WHERE id = $1 AND claim_id = $2",
            )
            .bind(id.as_uuid())
            .bind(claim.as_uuid())
            .bind(length.is_some())
            .bind(length.and_then(Length::minutes))
            .bind(length.and_then(|length| length.from(now)))
            .bind(now)
            .execute(&self.db)
            .await?;
            Ok(renewed.rows_affected() > 0)
        })
    }

    fn release(&self, id: TaskId, claim: Option<ClaimId>, now: DateTime<Utc>) -> BoxFuture<'_, anyhow::Result<bool>> {
        Box::pin(async move {
            let released = sqlx::query(
                "UPDATE tasks SET claim_id = NULL, claim_moved = false, updated_at = $3,
                    status = CASE WHEN claim_moved AND status = 'in_progress' THEN 'todo' ELSE status END
                 WHERE id = $1 AND claim_id IS NOT NULL AND ($2 IS NULL OR claim_id = $2)",
            )
            .bind(id.as_uuid())
            .bind(claim.map(ClaimId::as_uuid))
            .bind(now)
            .execute(&self.db)
            .await?;
            Ok(released.rows_affected() > 0)
        })
    }

    fn list<'a>(&'a self, query: &'a TaskQuery) -> BoxFuture<'a, anyhow::Result<Vec<TaskView>>> {
        Box::pin(async move {
            let mut sql: QueryBuilder<Postgres> = QueryBuilder::new(view_select());
            sql.push(" WHERE t.project_id = ANY(")
                .push_bind(ids(&query.projects, ProjectId::as_uuid))
                .push(")");
            match query.parent {
                Some(parent) => sql.push(" AND t.parent_id = ").push_bind(parent.as_uuid()),
                None => sql.push(" AND t.parent_id IS NULL"),
            };
            let statuses: Vec<&str> = query.statuses.iter().map(|status| status.as_str()).collect();
            sql.push(" AND t.status = ANY(").push_bind(statuses).push(")");
            if let Some(tag) = &query.tag {
                sql.push(" AND ")
                    .push_bind(tag.trim().trim_start_matches('#').to_lowercase())
                    .push(" = ANY(t.tags)");
            }
            if let Some(assignee) = query.assignee {
                sql.push(" AND t.assignee_id = ").push_bind(assignee.as_uuid());
            }
            if let Some(text) = query.text.as_deref().map(str::trim).filter(|text| !text.is_empty()) {
                let pattern = contains_pattern(text);
                sql.push(" AND (t.title ILIKE ")
                    .push_bind(pattern.clone())
                    .push(" OR t.notes ILIKE ")
                    .push_bind(pattern)
                    .push(")");
            }
            if let Some(due) = query.due_before {
                sql.push(" AND t.due_date <= ").push_bind(due);
            }
            sql.push(if query.by_position {
                " ORDER BY t.position, t.created_at"
            } else {
                BY_URGENCY
            });
            sql.push(" LIMIT ").push_bind(query.limit);
            let rows: Vec<ViewRow> = sql.build_query_as().fetch_all(&self.db).await?;
            rows.into_iter().map(ViewRow::into_view).collect()
        })
    }

    fn blockers(&self, id: TaskId) -> BoxFuture<'_, anyhow::Result<Vec<TaskView>>> {
        Box::pin(self.linked("blocker_id", "task_id", id))
    }

    fn blocking(&self, id: TaskId) -> BoxFuture<'_, anyhow::Result<Vec<TaskView>>> {
        Box::pin(self.linked("task_id", "blocker_id", id))
    }

    fn set_blockers<'a>(&'a self, task: &'a Task, blockers: &'a [TaskId]) -> BoxFuture<'a, anyhow::Result<bool>> {
        Box::pin(async move {
            let blockers = ids(blockers, TaskId::as_uuid);
            let mut tx = self.db.begin().await?;
            // One change per project at a time: two at once could close a circle neither sees.
            sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0))")
                .bind(task.project.as_uuid())
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM task_dependencies WHERE task_id = $1 AND blocker_id <> ALL($2)")
                .bind(task.id.as_uuid())
                .bind(&blockers)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "INSERT INTO task_dependencies (task_id, blocker_id)
                 SELECT $1, id FROM tasks WHERE id = ANY($2) AND project_id = $3 ON CONFLICT DO NOTHING",
            )
            .bind(task.id.as_uuid())
            .bind(&blockers)
            .bind(task.project.as_uuid())
            .execute(&mut *tx)
            .await?;
            let circle: bool = sqlx::query_scalar(
                "WITH RECURSIVE upstream (id) AS (
                     SELECT blocker_id FROM task_dependencies WHERE task_id = $1
                     UNION SELECT d.blocker_id FROM task_dependencies d JOIN upstream u ON d.task_id = u.id)
                 SELECT EXISTS (SELECT 1 FROM upstream WHERE id = $1)",
            )
            .bind(task.id.as_uuid())
            .fetch_one(&mut *tx)
            .await?;
            if circle {
                tx.rollback().await?;
            } else {
                tx.commit().await?;
            }
            Ok(!circle)
        })
    }

    fn move_subtasks(&self, parent: TaskId, project: ProjectId) -> BoxFuture<'_, anyhow::Result<()>> {
        Box::pin(async move {
            let mut tx = self.db.begin().await?;
            sqlx::query("UPDATE tasks SET project_id = $2 WHERE parent_id = $1")
                .bind(parent.as_uuid())
                .bind(project.as_uuid())
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "DELETE FROM task_dependencies d USING tasks t, tasks b
                 WHERE t.id = d.task_id AND b.id = d.blocker_id AND t.project_id <> b.project_id
                   AND ($1 IN (t.id, t.parent_id) OR $1 IN (b.id, b.parent_id))",
            )
            .bind(parent.as_uuid())
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            Ok(())
        })
    }

    fn next_position(&self, project: ProjectId, parent: Option<TaskId>) -> BoxFuture<'_, anyhow::Result<f64>> {
        Box::pin(async move {
            let (position,): (f64,) = sqlx::query_as(
                "SELECT COALESCE(max(position), 0) + 1024 FROM tasks WHERE project_id = $1 AND parent_id IS NOT DISTINCT FROM $2",
            )
            .bind(project.as_uuid())
            .bind(parent.map(TaskId::as_uuid))
            .fetch_one(&self.db)
            .await?;
            Ok(position)
        })
    }

    fn open_counts<'a>(&'a self, projects: &'a [ProjectId]) -> BoxFuture<'a, anyhow::Result<HashMap<ProjectId, i64>>> {
        Box::pin(async move {
            let rows: Vec<(Uuid, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT project_id, count(*) FROM tasks WHERE project_id = ANY($1) AND parent_id IS NULL AND status IN {OPEN} GROUP BY project_id"
            )))
            .bind(ids(projects, ProjectId::as_uuid))
            .fetch_all(&self.db)
            .await?;
            Ok(rows.into_iter().map(|(id, count)| (ProjectId::from_uuid(id), count)).collect())
        })
    }

    fn tags<'a>(&'a self, projects: &'a [ProjectId]) -> BoxFuture<'a, anyhow::Result<Vec<(String, i64)>>> {
        Box::pin(async move {
            Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT tag, count(*) FILTER (WHERE status IN {OPEN}) FROM tasks, unnest(tags) AS tag
                 WHERE project_id = ANY($1) GROUP BY tag ORDER BY 2 DESC, 1"
            )))
            .bind(ids(projects, ProjectId::as_uuid))
            .fetch_all(&self.db)
            .await?)
        })
    }

    fn unassign(&self, project: ProjectId, user: UserId) -> BoxFuture<'_, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query(
                "UPDATE tasks SET assignee_id = NULL, assigned_by = NULL, assigned_at = NULL WHERE project_id = $1 AND assignee_id = $2",
            )
            .bind(project.as_uuid())
            .bind(user.as_uuid())
            .execute(&self.db)
            .await?;
            Ok(())
        })
    }

    fn owned_open<'a>(&'a self, user: UserId, projects: &'a [ProjectId]) -> BoxFuture<'a, anyhow::Result<Vec<TaskView>>> {
        Box::pin(async move {
            let rows: Vec<ViewRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "{} WHERE t.project_id = ANY($2) AND t.status IN {OPEN}
                   AND (t.assignee_id = $1 OR (t.assignee_id IS NULL AND t.created_by = $1)){BY_URGENCY} LIMIT 500",
                view_select()
            )))
            .bind(user.as_uuid())
            .bind(ids(projects, ProjectId::as_uuid))
            .fetch_all(&self.db)
            .await?;
            rows.into_iter().map(ViewRow::into_view).collect()
        })
    }

    fn claim_due_reminders(&self, now: DateTime<Utc>, limit: i64) -> BoxFuture<'_, anyhow::Result<Vec<Task>>> {
        Box::pin(async move {
            let rows: Vec<TaskRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "UPDATE tasks t SET reminded_at = $1
                 WHERE t.id IN (SELECT id FROM tasks WHERE reminder_at <= $1 AND reminded_at IS NULL AND status IN {OPEN}
                                ORDER BY reminder_at LIMIT $2 FOR UPDATE SKIP LOCKED)
                 RETURNING {COLUMNS}"
            )))
            .bind(now)
            .bind(limit)
            .fetch_all(&self.db)
            .await?;
            rows.into_iter().map(TaskRow::into_task).collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::contains_pattern;

    #[test]
    fn search_text_is_literal() {
        assert_eq!(contains_pattern("50%_off"), "%50\\%\\_off%");
    }
}
