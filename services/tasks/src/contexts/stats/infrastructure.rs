use chrono::NaiveDate;
use sqlx::PgPool;

use super::application::StatsStore;
use super::domain::{DayCount, Totals};

pub struct PgStatsStore {
    db: PgPool,
}

impl PgStatsStore {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    async fn count(&self, sql: &'static str) -> anyhow::Result<i64> {
        Ok(sqlx::query_scalar(sql).fetch_one(&self.db).await?)
    }

    /// Rows a UTC day over the last 30, today included; days with none are 0.
    async fn by_day(&self, sql: &'static str) -> anyhow::Result<Vec<DayCount>> {
        let rows: Vec<(NaiveDate, i64)> = sqlx::query_as(sql).fetch_all(&self.db).await?;
        Ok(rows.into_iter().map(|(day, count)| DayCount { day, count }).collect())
    }
}

/// `count` of `$table` rows by the UTC day of `$at`.
macro_rules! by_day {
    ($table:literal, $at:literal) => {
        concat!(
            "SELECT day::date, count(",
            $at,
            ") FROM generate_series((now() AT TIME ZONE 'UTC')::date - 29, (now() AT TIME ZONE 'UTC')::date, interval '1 day') AS day LEFT JOIN ",
            $table,
            " ON (",
            $at,
            " AT TIME ZONE 'UTC')::date = day::date GROUP BY day ORDER BY day"
        )
    };
}

impl StatsStore for PgStatsStore {
    async fn totals(&self) -> anyhow::Result<Totals> {
        Ok(Totals {
            projects: self.count("SELECT count(*) FROM projects WHERE inbox_of IS NULL").await?,
            shared_projects: self
                .count("SELECT count(*) FROM (SELECT project_id FROM memberships GROUP BY project_id HAVING count(*) > 1) AS shared")
                .await?,
            workspaces: self.count("SELECT count(*) FROM workspaces").await?,
            tasks: self.count("SELECT count(*) FROM tasks").await?,
            completed_tasks: self.count("SELECT count(*) FROM tasks WHERE status = 'done'").await?,
            comments: self.count("SELECT count(*) FROM comments").await?,
            files: self.count("SELECT count(*) FROM uploads").await?,
            file_bytes: self.count("SELECT coalesce(sum(bytes), 0)::bigint FROM uploads").await?,
            added: self.by_day(by_day!("tasks", "created_at")).await?,
            // Cancelled tasks have a completion time too.
            completed: self
                .by_day(by_day!(
                    "(SELECT completed_at FROM tasks WHERE status = 'done') AS done",
                    "completed_at"
                ))
                .await?,
        })
    }
}
