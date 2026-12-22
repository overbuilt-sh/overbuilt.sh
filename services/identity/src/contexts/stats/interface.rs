//! The stats over HTTP, opened with the stats key rather than an account.

use std::sync::Arc;

use contracts::identity::v1::server::{RequestContext, Stats as StatsApi, StatsReadServerError, stats_router};
use contracts::identity::v1::types::{AccountStats, DayCount as DayCountDto, ReadRequest, Unauthorized};

use super::application::DayCount;
use crate::App;
use crate::auth::log_internal;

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
    async fn read(&self, context: RequestContext, _: ReadRequest) -> Result<AccountStats, StatsReadServerError> {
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
        Ok(AccountStats {
            users: count(totals.users),
            verified_users: count(totals.verified_users),
            active_today: count(totals.active_today),
            active_this_week: count(totals.active_this_week),
            waitlist: count(totals.waitlist),
            connected_apps: count(totals.connected_apps),
            signups: days(totals.signups),
            waitlist_joins: days(totals.waitlist_joins),
        })
    }
}
