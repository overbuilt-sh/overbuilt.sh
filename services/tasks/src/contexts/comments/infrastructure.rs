use chrono::{DateTime, Utc};
use futures_util::future::BoxFuture;
use sqlx::PgPool;
use uuid::Uuid;

use super::application::{Comment, CommentStore};
use crate::kernel::{CommentId, TaskId, UserId};

pub struct PgComments {
    db: PgPool,
}

impl PgComments {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

type Row = (Uuid, Uuid, Uuid, String, DateTime<Utc>, Option<DateTime<Utc>>);

fn comment((id, task, author, body, created_at, edited_at): Row) -> Comment {
    Comment {
        id: CommentId::from_uuid(id),
        task: TaskId::from_uuid(task),
        author: UserId::from_uuid(author),
        body,
        created_at,
        edited_at,
    }
}

const SELECT: &str = "SELECT id, task_id, author_id, body, created_at, edited_at FROM comments";

impl CommentStore for PgComments {
    fn insert<'a>(&'a self, comment: &'a Comment) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query("INSERT INTO comments (id, task_id, author_id, body, created_at, edited_at) VALUES ($1, $2, $3, $4, $5, $6)")
                .bind(comment.id.as_uuid())
                .bind(comment.task.as_uuid())
                .bind(comment.author.as_uuid())
                .bind(&comment.body)
                .bind(comment.created_at)
                .bind(comment.edited_at)
                .execute(&self.db)
                .await?;
            Ok(())
        })
    }

    fn comment(&self, id: CommentId) -> BoxFuture<'_, anyhow::Result<Option<Comment>>> {
        Box::pin(async move {
            let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} WHERE id = $1")))
                .bind(id.as_uuid())
                .fetch_optional(&self.db)
                .await?;
            Ok(row.map(comment))
        })
    }

    fn for_task(&self, task: TaskId) -> BoxFuture<'_, anyhow::Result<Vec<Comment>>> {
        Box::pin(async move {
            let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} WHERE task_id = $1 ORDER BY created_at")))
                .bind(task.as_uuid())
                .fetch_all(&self.db)
                .await?;
            Ok(rows.into_iter().map(comment).collect())
        })
    }

    fn save<'a>(&'a self, comment: &'a Comment) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query("UPDATE comments SET body = $2, edited_at = $3 WHERE id = $1")
                .bind(comment.id.as_uuid())
                .bind(&comment.body)
                .bind(comment.edited_at)
                .execute(&self.db)
                .await?;
            Ok(())
        })
    }

    fn delete(&self, id: CommentId) -> BoxFuture<'_, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query("DELETE FROM comments WHERE id = $1")
                .bind(id.as_uuid())
                .execute(&self.db)
                .await?;
            Ok(())
        })
    }
}
