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
            users: self.count("SELECT count(*) FROM users").await?,
            verified_users: self.count("SELECT count(email_verified_at) FROM users").await?,
            active_today: self
                .count(
                    "SELECT count(*) FROM (SELECT user_id FROM sessions WHERE last_seen_at > now() - interval '1 day' \
                     UNION SELECT user_id FROM api_tokens WHERE last_used_at > now() - interval '1 day') AS seen",
                )
                .await?,
            active_this_week: self
                .count(
                    "SELECT count(*) FROM (SELECT user_id FROM sessions WHERE last_seen_at > now() - interval '7 days' \
                     UNION SELECT user_id FROM api_tokens WHERE last_used_at > now() - interval '7 days') AS seen",
                )
                .await?,
            waitlist: self.count("SELECT count(*) FROM waitlist").await?,
            connected_apps: self.count("SELECT count(*) FROM oauth_grants WHERE revoked_at IS NULL").await?,
            signups: self.by_day(by_day!("users", "created_at")).await?,
            waitlist_joins: self.by_day(by_day!("waitlist", "joined_at")).await?,
        })
    }
}
