use chrono::{DateTime, Utc};
use futures_util::future::BoxFuture;
use sqlx::PgPool;
use uuid::Uuid;

use super::application::{Activity, FeedStore, Logged, Notification};
use crate::kernel::{NotificationId, ProjectId, TaskId, UserId};

pub struct PgFeed {
    db: PgPool,
}

impl PgFeed {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

type ActivityRow = (Uuid, Uuid, Option<Uuid>, Uuid, String, String, DateTime<Utc>);

fn logged((id, project, task, actor, kind, summary, at): ActivityRow) -> Logged {
    Logged {
        id,
        project: ProjectId::from_uuid(project),
        task: task.map(TaskId::from_uuid),
        actor: UserId::from_uuid(actor),
        kind,
        summary,
        at,
    }
}

#[derive(sqlx::FromRow)]
struct NotificationRow {
    id: Uuid,
    user_id: Uuid,
    kind: String,
    title: String,
    body: String,
    task_id: Option<Uuid>,
    project_id: Option<Uuid>,
    actor_id: Option<Uuid>,
    created_at: DateTime<Utc>,
    read_at: Option<DateTime<Utc>>,
}

impl From<NotificationRow> for Notification {
    fn from(row: NotificationRow) -> Self {
        Self {
            id: NotificationId::from_uuid(row.id),
            user: UserId::from_uuid(row.user_id),
            kind: row.kind,
            title: row.title,
            body: row.body,
            task: row.task_id.map(TaskId::from_uuid),
            project: row.project_id.map(ProjectId::from_uuid),
            actor: row.actor_id.map(UserId::from_uuid),
            created_at: row.created_at,
            read_at: row.read_at,
        }
    }
}

const ACTIVITY: &str = "SELECT id, project_id, task_id, actor_id, kind, summary, created_at FROM activity";

impl FeedStore for PgFeed {
    fn record<'a>(&'a self, activity: &'a Activity) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query(
                "INSERT INTO activity (id, project_id, task_id, actor_id, kind, summary, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(activity.id)
            .bind(activity.project.as_uuid())
            .bind(activity.task.map(TaskId::as_uuid))
            .bind(activity.actor.as_uuid())
            .bind(activity.kind)
            .bind(&activity.summary)
            .bind(activity.at)
            .execute(&self.db)
            .await?;
            Ok(())
        })
    }

    fn for_project(&self, project: ProjectId, limit: i64) -> BoxFuture<'_, anyhow::Result<Vec<Logged>>> {
        Box::pin(async move {
            let rows: Vec<ActivityRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "{ACTIVITY} WHERE project_id = $1 ORDER BY created_at DESC LIMIT $2"
            )))
            .bind(project.as_uuid())
            .bind(limit)
            .fetch_all(&self.db)
            .await?;
            Ok(rows.into_iter().map(logged).collect())
        })
    }

    fn for_task(&self, task: TaskId, limit: i64) -> BoxFuture<'_, anyhow::Result<Vec<Logged>>> {
        Box::pin(async move {
            let rows: Vec<ActivityRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "{ACTIVITY} WHERE task_id = $1 ORDER BY created_at DESC LIMIT $2"
            )))
            .bind(task.as_uuid())
            .bind(limit)
            .fetch_all(&self.db)
            .await?;
            Ok(rows.into_iter().map(logged).collect())
        })
    }

    fn notify<'a>(&'a self, notifications: &'a [Notification]) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            let mut transaction = self.db.begin().await?;
            for notification in notifications {
                sqlx::query(
                    "INSERT INTO notifications (id, user_id, kind, title, body, task_id, project_id, actor_id, created_at, read_at)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
                )
                .bind(notification.id.as_uuid())
                .bind(notification.user.as_uuid())
                .bind(&notification.kind)
                .bind(&notification.title)
                .bind(&notification.body)
                .bind(notification.task.map(TaskId::as_uuid))
                .bind(notification.project.map(ProjectId::as_uuid))
                .bind(notification.actor.map(UserId::as_uuid))
                .bind(notification.created_at)
                .bind(notification.read_at)
                .execute(&mut *transaction)
                .await?;
            }
            transaction.commit().await?;
            Ok(())
        })
    }

    fn notifications(&self, user: UserId, limit: i64) -> BoxFuture<'_, anyhow::Result<Vec<Notification>>> {
        Box::pin(async move {
            let rows: Vec<NotificationRow> = sqlx::query_as(
                "SELECT id, user_id, kind, title, body, task_id, project_id, actor_id, created_at, read_at
                 FROM notifications WHERE user_id = $1 ORDER BY created_at DESC LIMIT $2",
            )
            .bind(user.as_uuid())
            .bind(limit)
            .fetch_all(&self.db)
            .await?;
            Ok(rows.into_iter().map(Notification::from).collect())
        })
    }

    fn unread_count(&self, user: UserId) -> BoxFuture<'_, anyhow::Result<i64>> {
        Box::pin(async move {
            let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM notifications WHERE user_id = $1 AND read_at IS NULL")
                .bind(user.as_uuid())
                .fetch_one(&self.db)
                .await?;
            Ok(count)
        })
    }

    fn unread_tasks(&self, user: UserId) -> BoxFuture<'_, anyhow::Result<Vec<(TaskId, String)>>> {
        Box::pin(async move {
            let rows: Vec<(Uuid, String)> = sqlx::query_as(
                "SELECT DISTINCT task_id, kind FROM notifications WHERE user_id = $1 AND read_at IS NULL AND task_id IS NOT NULL",
            )
            .bind(user.as_uuid())
            .fetch_all(&self.db)
            .await?;
            Ok(rows.into_iter().map(|(task, kind)| (TaskId::from_uuid(task), kind)).collect())
        })
    }

    fn mark_read<'a>(&'a self, user: UserId, ids: &'a [NotificationId], now: DateTime<Utc>) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            if ids.is_empty() {
                sqlx::query("UPDATE notifications SET read_at = $2 WHERE user_id = $1 AND read_at IS NULL")
                    .bind(user.as_uuid())
                    .bind(now)
                    .execute(&self.db)
                    .await?;
            } else {
                let ids: Vec<Uuid> = ids.iter().map(|id| id.as_uuid()).collect();
                sqlx::query("UPDATE notifications SET read_at = $3 WHERE user_id = $1 AND id = ANY($2) AND read_at IS NULL")
                    .bind(user.as_uuid())
                    .bind(&ids)
                    .bind(now)
                    .execute(&self.db)
                    .await?;
            }
            Ok(())
        })
    }
}
