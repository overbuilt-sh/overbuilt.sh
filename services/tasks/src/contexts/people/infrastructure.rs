use chrono::Utc;
use futures_util::future::BoxFuture;
use sqlx::PgPool;
use uuid::Uuid;

use super::application::{PeopleStore, Person};
use crate::kernel::UserId;

pub struct PgPeople {
    db: PgPool,
}

impl PgPeople {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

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
}
