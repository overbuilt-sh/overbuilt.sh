//! The stats over HTTP, opened with the stats key rather than an account.

use std::sync::Arc;

use contracts::tasks::v1::server::{RequestContext, Stats as StatsApi, StatsReadServerError, stats_router};
use contracts::tasks::v1::types::{DayCount as DayCountDto, ReadRequest, TaskStats, Unauthorized};

use super::application::DayCount;
use crate::App;
use crate::http::log_internal;

pub fn router(app: Arc<App>) -> axum::Router {
    stats_router(Arc::new(Http { app }))
}

struct Http {
    app: Arc<App>,
}

fn count(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

fn days(days: Vec<DayCount>) -> Vec<DayCountDto> {
    days.into_iter()
        .map(|day| DayCountDto {
            day: day.day.to_string(),
            count: count(day.count),
        })
        .collect()
}

impl StatsApi for Http {
    async fn read(&self, context: RequestContext, _: ReadRequest) -> Result<TaskStats, StatsReadServerError> {
        if !self.app.stats_key.opens(&context.headers) {
            return Err(StatsReadServerError::Unauthorized(Unauthorized {
                message: "send the stats key".into(),
            }));
        }
        let totals = self
            .app
            .stats
            .totals()
            .await
            .map_err(|cause| StatsReadServerError::Internal(log_internal(cause)))?;
        Ok(TaskStats {
            projects: count(totals.projects),
            shared_projects: count(totals.shared_projects),
            workspaces: count(totals.workspaces),
            tasks: count(totals.tasks),
            completed_tasks: count(totals.completed_tasks),
            comments: count(totals.comments),
            files: count(totals.files),
            file_bytes: totals.file_bytes as f64,
            added: days(totals.added),
            completed: days(totals.completed),
        })
    }
}
