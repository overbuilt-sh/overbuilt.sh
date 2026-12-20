//! Sessions over HTTP: the generated `Sessions` routes, plus signing in and out,
//! which set and clear the session cookie and so are mounted by hand.

use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, post};
use chrono::Utc;
use contracts::identity::v1::server::{
    RequestContext, Sessions as SessionsApi, SessionsListSessionsServerError, SessionsRequestEmailCodeServerError,
    SessionsRevokeSessionServerError, sessions_router,
};
use contracts::identity::v1::types::{
    Accepted, EmailCodeSignIn, ListSessionsRequest, NotFound, PasswordSignIn, RequestEmailCode, RevokeSessionRequest, SessionInfo,
    SessionList,
};
use uuid::Uuid;

use crate::App;
use crate::auth::{self, Credential, denied_into, error, internal, log_internal, timestamp};
use crate::contexts::accounts::application::{AccountError, Error as AccountsError};

denied_into!(SessionsListSessionsServerError, SessionsRevokeSessionServerError);

pub fn router(app: Arc<App>) -> axum::Router {
    axum::Router::new()
        .route("/identity/v1/sessions/password", post(sign_in_with_password))
        .route("/identity/v1/sessions/email-code/verify", post(sign_in_with_email_code))
        .route("/identity/v1/sessions/current", delete(sign_out))
        .with_state(app.clone())
        .merge(sessions_router(Arc::new(Http { app })))
}

async fn sign_in_with_password(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let request = match auth::json_body::<PasswordSignIn>(&headers, &body, PasswordSignIn::validate) {
        Ok(request) => request,
        Err(response) => return response,
    };
    match app.accounts.sign_in_with_password(&request.email, &request.password).await {
        Ok(user) => app.signed_in(&user, &headers, StatusCode::OK).await,
        Err(AccountsError::Account(cause)) => error(StatusCode::UNAUTHORIZED, cause),
        Err(AccountsError::Internal(cause)) => internal(cause),
    }
}

async fn sign_in_with_email_code(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let request = match auth::json_body::<EmailCodeSignIn>(&headers, &body, EmailCodeSignIn::validate) {
        Ok(request) => request,
        Err(response) => return response,
    };
    let now = Utc::now();
    let signed_in = match (request.token.as_deref(), request.email.as_deref(), request.code.as_deref()) {
        (Some(token), _, _) => app.accounts.sign_in_with_link(token, now).await,
        (None, Some(email), Some(code)) => app.accounts.sign_in_with_code(email, code, now).await,
        _ => {
            return error(
                StatusCode::BAD_REQUEST,
                "send either the emailed token, or the email address and code",
            );
        }
    };
    match signed_in {
        Ok(user) => app.signed_in(&user, &headers, StatusCode::OK).await,
        Err(AccountsError::Account(AccountError::InvalidProof)) => error(StatusCode::UNPROCESSABLE_ENTITY, AccountError::InvalidProof),
        Err(AccountsError::Account(cause)) => error(StatusCode::BAD_REQUEST, cause),
        Err(AccountsError::Internal(cause)) => internal(cause),
    }
}

/// Ends the request's session, if it has one, and clears the cookie either way.
async fn sign_out(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let now = Utc::now();
    if let Some(token) = auth::credential(&headers) {
        match app.authenticate_token(&token, now).await {
            Ok(Some(principal)) => {
                if let Credential::Session(id) = principal.credential
                    && let Err(cause) = app.sessions.revoke(principal.user.id, id, now).await
                {
                    return internal(cause);
                }
            }
            Ok(None) => {}
            Err(cause) => return internal(cause),
        }
    }
    ([(header::SET_COOKIE, app.cleared_cookie())], Json(Accepted { accepted: true })).into_response()
}

struct Http {
    app: Arc<App>,
}

impl SessionsApi for Http {
    async fn request_email_code(
        &self,
        _context: RequestContext,
        request: RequestEmailCode,
    ) -> Result<Accepted, SessionsRequestEmailCodeServerError> {
        self.app
            .accounts
            .request_sign_in_code(&request.email, Utc::now())
            .await
            .map_err(|cause| match cause {
                AccountsError::Account(cause) => SessionsRequestEmailCodeServerError::InvalidRequest(cause.to_string()),
                AccountsError::Internal(cause) => SessionsRequestEmailCodeServerError::Internal(log_internal(cause)),
            })?;
        Ok(Accepted { accepted: true })
    }

    async fn list_sessions(
        &self,
        context: RequestContext,
        _request: ListSessionsRequest,
    ) -> Result<SessionList, SessionsListSessionsServerError> {
        let principal = self.app.require(&context.headers, true).await?;
        let current = principal.session_id();
        let sessions = self
            .app
            .sessions
            .active_for(principal.user.id, Utc::now())
            .await
            .map_err(|cause| SessionsListSessionsServerError::Internal(log_internal(cause)))?;
        Ok(SessionList {
            sessions: sessions
                .into_iter()
                .map(|session| SessionInfo {
                    id: session.id.to_string(),
                    user_agent: Some(session.user_agent),
                    created_at: timestamp(session.created_at),
                    last_seen_at: timestamp(session.last_seen_at),
                    expires_at: timestamp(session.expires_at),
                    current: Some(session.id) == current,
                })
                .collect(),
        })
    }

    async fn revoke_session(
        &self,
        context: RequestContext,
        request: RevokeSessionRequest,
    ) -> Result<Accepted, SessionsRevokeSessionServerError> {
        let principal = self.app.require(&context.headers, true).await?;
        let not_found = || {
            SessionsRevokeSessionServerError::NotFound(NotFound {
                message: "no such session".into(),
            })
        };
        let id = Uuid::parse_str(&request.id).map_err(|_| not_found())?;
        let revoked = self
            .app
            .sessions
            .revoke(principal.user.id, id, Utc::now())
            .await
            .map_err(|cause| SessionsRevokeSessionServerError::Internal(log_internal(cause)))?;
        if revoked {
            Ok(Accepted { accepted: true })
        } else {
            Err(not_found())
        }
    }
}
