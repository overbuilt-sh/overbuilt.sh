//! How a request proves who it is: the session cookie or an API token. Also the
//! introspection endpoint other services use, and the response helpers the
//! contexts' interfaces share.

use std::fmt::Display;
use std::sync::Arc;

use axum::Json;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, SecondsFormat, Utc};
use contracts::identity::v1::server::{Access, AccessIntrospectServerError, RequestContext, access_router};
use contracts::identity::v1::types::{
    IntrospectRequest, Introspection, Me, Policy as PolicyDto, Principal as PrincipalDto, ValidationError,
};
use uuid::Uuid;

use crate::App;
use crate::contexts::accounts::application::User;
use crate::contexts::sessions::application::Session;
use crate::contexts::tokens::application::Policy;
use crate::kernel::secret::{API_TOKEN_PREFIX, SESSION_PREFIX};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credential {
    Session(Uuid),
    ApiToken(Uuid),
}

/// The user behind a request, and what the credential they used may do.
pub struct Principal {
    pub user: User,
    pub credential: Credential,
    /// An API token's name; none for sessions.
    pub credential_name: Option<String>,
    /// Empty for sessions, which act as the user with full access.
    pub policies: Vec<Policy>,
}

impl Principal {
    /// Whether the credential may do `permission` on `resource`. Sessions may do
    /// anything their user may; API tokens only what a policy grants.
    pub fn can(&self, permission: &str, resource: &str) -> bool {
        self.session_id().is_some() || self.policies.iter().any(|policy| policy.allows(permission, resource))
    }

    pub fn session_id(&self) -> Option<Uuid> {
        match self.credential {
            Credential::Session(id) => Some(id),
            Credential::ApiToken(_) => None,
        }
    }
}

pub use kit::auth::{SESSION_COOKIE, credential};

/// Why a request may not go on.
pub enum Denied {
    /// No valid credential.
    Unauthenticated,
    /// An API token where only a signed-in session will do.
    SessionRequired,
    /// An API token whose policies don't grant what was asked.
    NotPermitted,
    /// Someone who isn't a billing admin.
    AdminRequired,
    /// Something broke; the message is safe to show.
    Internal(String),
}

/// Maps [`Denied`] onto a generated error enum with `Unauthorized`, `Forbidden`
/// and `Internal` variants.
macro_rules! denied_into {
    ($($error:ident),+ $(,)?) => {$(
        impl From<$crate::auth::Denied> for $error {
            fn from(denied: $crate::auth::Denied) -> Self {
                use contracts::identity::v1::types::{Forbidden, Unauthorized};
                match denied {
                    $crate::auth::Denied::Unauthenticated => Self::Unauthorized(Unauthorized { message: "sign in first".into() }),
                    $crate::auth::Denied::SessionRequired => {
                        Self::Forbidden(Forbidden { message: "API tokens can't do this; sign in instead".into() })
                    }
                    $crate::auth::Denied::NotPermitted => {
                        Self::Forbidden(Forbidden { message: "this token's policies don't allow that".into() })
                    }
                    $crate::auth::Denied::AdminRequired => Self::Forbidden(Forbidden { message: "this is for billing admins".into() }),
                    $crate::auth::Denied::Internal(message) => Self::Internal(message),
                }
            }
        }
    )+};
}
pub(crate) use denied_into;

/// Parses a hand-written route's JSON body and runs the contract's validation,
/// answering 400 like the generated routes do.
///
/// The body must be sent as `application/json`. Browsers can't send that
/// cross-site without a CORS preflight, so a hostile page can't sign someone in
/// to an account of its choosing with a form post.
pub fn json_body<T: serde::de::DeserializeOwned>(
    headers: &HeaderMap,
    body: &[u8],
    validate: impl FnOnce(&T) -> Result<(), ValidationError>,
) -> Result<T, Response> {
    let is_json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"));
    if !is_json {
        return Err(error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "send the body as application/json"));
    }
    let value: T = serde_json::from_slice(if body.is_empty() { b"{}" } else { body })
        .map_err(|cause| error(StatusCode::BAD_REQUEST, format!("invalid request body: {cause}")))?;
    validate(&value).map_err(|cause| error(StatusCode::BAD_REQUEST, cause))?;
    Ok(value)
}

impl App {
    /// The request's principal, or why it has none. With `session_only`, API
    /// tokens are refused: managing tokens and sessions needs the user, not a
    /// token acting for them.
    pub async fn require(&self, headers: &HeaderMap, session_only: bool) -> Result<Principal, Denied> {
        match self.authenticate(headers).await {
            Ok(Some(principal)) if session_only && principal.session_id().is_none() => Err(Denied::SessionRequired),
            Ok(Some(principal)) => Ok(principal),
            Ok(None) => Err(Denied::Unauthenticated),
            Err(error) => Err(Denied::Internal(log_internal(error))),
        }
    }

    pub async fn authenticate_token(&self, token: &str, now: DateTime<Utc>) -> anyhow::Result<Option<Principal>> {
        let (user_id, credential, credential_name, policies) = if token.starts_with(SESSION_PREFIX) {
            let Some(session) = self.sessions.resolve(token, now).await? else {
                return Ok(None);
            };
            (session.user_id, Credential::Session(session.id), None, Vec::new())
        } else if token.starts_with(API_TOKEN_PREFIX) {
            let Some(api_token) = self.tokens.resolve(token, now).await? else {
                return Ok(None);
            };
            (
                api_token.user_id,
                Credential::ApiToken(api_token.id),
                Some(api_token.name),
                api_token.policies,
            )
        } else {
            return Ok(None);
        };
        let user = self.accounts.user(user_id).await?;
        Ok(user.map(|user| Principal {
            user,
            credential,
            credential_name,
            policies,
        }))
    }

    pub async fn authenticate(&self, headers: &HeaderMap) -> anyhow::Result<Option<Principal>> {
        match credential(headers) {
            Some(token) => self.authenticate_token(&token, Utc::now()).await,
            None => Ok(None),
        }
    }

    /// Starts a session for `user` and answers with them, setting the cookie.
    pub async fn signed_in(&self, user: &User, headers: &HeaderMap, status: StatusCode) -> Response {
        let user_agent = headers.get(header::USER_AGENT).and_then(|value| value.to_str().ok());
        match self.sessions.start(user.id, user_agent, Utc::now()).await {
            Ok((_, token)) => (
                status,
                [(header::SET_COOKIE, self.cookie(&token, Session::LIFETIME.num_seconds()))],
                Json(me(user)),
            )
                .into_response(),
            Err(error) => internal(error),
        }
    }

    /// A `Set-Cookie` that deletes the session cookie.
    pub fn cleared_cookie(&self) -> HeaderValue {
        self.cookie("", 0)
    }

    fn cookie(&self, value: &str, max_age_secs: i64) -> HeaderValue {
        let mut cookie = format!("{SESSION_COOKIE}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_secs}");
        if self.settings.secure_cookies {
            cookie.push_str("; Secure");
        }
        if let Some(domain) = &self.settings.cookie_domain {
            cookie.push_str("; Domain=");
            cookie.push_str(domain);
        }
        HeaderValue::from_str(&cookie).expect("session cookies are ASCII")
    }
}

pub fn me(user: &User) -> Me {
    Me {
        id: user.id.to_string(),
        email: user.email.to_string(),
        display_name: user.display_name.as_str().to_owned(),
        email_verified: user.email_verified(),
        has_password: user.password_hash.is_some(),
        created_at: timestamp(user.created_at),
    }
}

pub fn timestamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn parse_timestamp(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw).ok().map(|at| at.with_timezone(&Utc))
}

pub fn policy_dto(policy: &Policy) -> PolicyDto {
    PolicyDto {
        permissions: policy.permissions.clone(),
        resources: policy.resources.to_strings(),
    }
}

/// An error in the generated handlers' shape: a status and `{"message": ...}`.
pub fn error(status: StatusCode, message: impl Display) -> Response {
    (status, Json(serde_json::json!({ "message": message.to_string() }))).into_response()
}

/// Logs the cause and answers 500 without it.
pub fn internal(cause: impl Display) -> Response {
    tracing::error!(error = %cause, "request failed");
    error(StatusCode::INTERNAL_SERVER_ERROR, "internal server error")
}

/// Logs the cause for a generated handler's `Internal` error, which hides it.
pub fn log_internal(cause: impl Display) -> String {
    tracing::error!(error = %cause, "request failed");
    "internal server error".to_owned()
}

pub fn router(app: Arc<App>) -> axum::Router {
    access_router(Arc::new(Introspector { app }))
}

struct Introspector {
    app: Arc<App>,
}

impl Access for Introspector {
    async fn introspect(&self, _context: RequestContext, request: IntrospectRequest) -> Result<Introspection, AccessIntrospectServerError> {
        let principal = self
            .app
            .authenticate_token(&request.token, Utc::now())
            .await
            .map_err(|error| AccessIntrospectServerError::Internal(log_internal(error)))?;
        Ok(match principal {
            None => Introspection {
                active: false,
                principal: None,
            },
            Some(principal) => {
                let (kind, credential_id) = match principal.credential {
                    Credential::Session(id) => ("session", id),
                    Credential::ApiToken(id) => ("api_token", id),
                };
                Introspection {
                    active: true,
                    principal: Some(Some(Box::new(PrincipalDto {
                        user_id: principal.user.id.to_string(),
                        email: principal.user.email.to_string(),
                        display_name: principal.user.display_name.as_str().to_owned(),
                        email_verified: principal.user.email_verified(),
                        kind: kind.to_owned(),
                        credential_id: credential_id.to_string(),
                        credential_name: principal.credential_name.clone(),
                        full_access: principal.session_id().is_some(),
                        policies: principal.policies.iter().map(policy_dto).collect(),
                    }))),
                }
            }
        })
    }
}
