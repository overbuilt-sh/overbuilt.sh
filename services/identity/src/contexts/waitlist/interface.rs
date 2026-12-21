//! The waitlist over HTTP: public, so the home page can call it signed out.

use std::sync::Arc;

use chrono::Utc;
use contracts::identity::v1::server::{RequestContext, Waitlist as WaitlistApi, WaitlistJoinServerError, waitlist_router};
use contracts::identity::v1::types::{Accepted, JoinWaitlistRequest};

use super::application::Error;
use crate::App;
use crate::auth::log_internal;

pub fn router(app: Arc<App>) -> axum::Router {
    waitlist_router(Arc::new(Http { app }))
}

struct Http {
    app: Arc<App>,
}

impl WaitlistApi for Http {
    async fn join(&self, _context: RequestContext, request: JoinWaitlistRequest) -> Result<Accepted, WaitlistJoinServerError> {
        let entry = request
            .entry
            .ok_or_else(|| WaitlistJoinServerError::InvalidRequest("send the email address to add".into()))?;
        // New or already there, the answer is the same: the list can't be probed.
        self.app
            .waitlist
            .join(&entry.email, Utc::now())
            .await
            .map_err(|cause| match cause {
                Error::Invalid(cause) => WaitlistJoinServerError::InvalidRequest(cause.to_string()),
                Error::Internal(cause) => WaitlistJoinServerError::Internal(log_internal(cause)),
            })?;
        Ok(Accepted { accepted: true })
    }
}
