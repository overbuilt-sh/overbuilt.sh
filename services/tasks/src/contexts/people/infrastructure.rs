use chrono::{DateTime, Utc};
use futures_util::future::BoxFuture;
use sqlx::PgPool;
use uuid::Uuid;

use super::application::{FirstSteps, PeopleStore, Person, Step};
use crate::kernel::{TaskId, UserId};

pub struct PgPeople {
    db: PgPool,
}

impl PgPeople {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

type FirstStepsRow = (
    Option<String>,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
    Option<Uuid>,
    Option<DateTime<Utc>>,
);

impl PeopleStore for PgPeople {
    fn upsert<'a>(&'a self, person: &'a Person) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query(
                "INSERT INTO people (id, email, display_name, updated_at) VALUES ($1, $2, $3, $4)
                 ON CONFLICT (id) DO UPDATE SET email = excluded.email, display_name = excluded.display_name, updated_at = excluded.updated_at
                 WHERE people.email <> excluded.email OR people.display_name <> excluded.display_name",
            )
            .bind(person.id.as_uuid())
            .bind(&person.email)
            .bind(&person.display_name)
            .bind(Utc::now())
            .execute(&self.db)
            .await?;
            Ok(())
        })
    }

    fn many<'a>(&'a self, ids: &'a [UserId]) -> BoxFuture<'a, anyhow::Result<Vec<Person>>> {
        Box::pin(async move {
            let ids: Vec<Uuid> = ids.iter().map(|id| id.as_uuid()).collect();
            let rows: Vec<(Uuid, String, String)> = sqlx::query_as("SELECT id, display_name, email FROM people WHERE id = ANY($1)")
                .bind(&ids)
                .fetch_all(&self.db)
                .await?;
            Ok(rows
                .into_iter()
                .map(|(id, display_name, email)| Person {
                    id: UserId::from_uuid(id),
                    display_name,
                    email,
                })
                .collect())
        })
    }

    fn reach<'a>(&'a self, user: UserId, app: &'a str, step: Step) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            let (added, claimed) = match step {
                Step::Connected => (false, None),
                Step::Added => (true, None),
                Step::Claimed(task) => (false, Some(task.as_uuid())),
            };
            // Whatever an app does, it's connected.
            sqlx::query(
                "INSERT INTO first_steps AS steps (user_id, app, connected_at, added_at, claimed_at, claimed_task)
                 VALUES ($1, $2, $3, CASE WHEN $4 THEN $3 END, CASE WHEN $5::uuid IS NOT NULL THEN $3 END, $5)
                 ON CONFLICT (user_id) DO UPDATE SET
                     app = coalesce(steps.app, excluded.app),
                     connected_at = coalesce(steps.connected_at, excluded.connected_at),
                     added_at = coalesce(steps.added_at, excluded.added_at),
                     claimed_at = coalesce(steps.claimed_at, excluded.claimed_at),
                     claimed_task = coalesce(steps.claimed_task, excluded.claimed_task)",
            )
            .bind(user.as_uuid())
            .bind(app)
            .bind(Utc::now())
            .bind(added)
            .bind(claimed)
            .execute(&self.db)
            .await?;
            Ok(())
        })
    }

    fn first_steps(&self, user: UserId) -> BoxFuture<'_, anyhow::Result<FirstSteps>> {
        Box::pin(async move {
            let row: Option<FirstStepsRow> = sqlx::query_as(
                "SELECT app, connected_at, added_at, claimed_at, claimed_task, closed_at FROM first_steps WHERE user_id = $1",
            )
            .bind(user.as_uuid())
            .fetch_optional(&self.db)
            .await?;
            let joined: bool = sqlx::query_scalar(
                "SELECT (EXISTS (SELECT 1 FROM memberships WHERE user_id = $1 AND role = 'member')
                         OR EXISTS (SELECT 1 FROM workspace_members WHERE user_id = $1 AND role = 'member'))
                    AND NOT EXISTS (SELECT 1 FROM projects WHERE owner_id = $1 AND inbox_of IS NULL)",
            )
            .bind(user.as_uuid())
            .fetch_one(&self.db)
            .await?;
            let (app, connected_at, added_at, claimed_at, claimed_task, closed_at) = row.unwrap_or_default();
            Ok(FirstSteps {
                app,
                connected_at,
                added_at,
                claimed_at,
                claimed_task: claimed_task.map(TaskId::from_uuid),
                closed_at,
                joined,
            })
        })
    }

    fn close_first_steps(&self, user: UserId) -> BoxFuture<'_, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query(
                "INSERT INTO first_steps AS steps (user_id, closed_at) VALUES ($1, $2)
                 ON CONFLICT (user_id) DO UPDATE SET closed_at = coalesce(steps.closed_at, excluded.closed_at)",
            )
            .bind(user.as_uuid())
            .bind(Utc::now())
            .execute(&self.db)
            .await?;
            Ok(())
        })
    }
}
