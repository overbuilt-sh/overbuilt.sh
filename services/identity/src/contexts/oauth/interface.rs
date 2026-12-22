//! OAuth over HTTP. The standard endpoints are form-encoded and defined by RFCs,
//! so they're mounted by hand:
//!
//! - `GET /.well-known/oauth-authorization-server`: metadata (RFC 8414)
//! - `POST /identity/v1/oauth/register`: dynamic client registration (RFC 7591)
//! - `GET /identity/v1/oauth/authorize`: sends the browser to the consent page
//! - `POST /identity/v1/oauth/token`: codes and refresh tokens for access tokens
//! - `POST /identity/v1/oauth/revoke`: a client gives a token up (RFC 7009)
//!
//! The consent page and "Connected apps" use the contract's `OAuth` interface.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::{FormRejection, JsonRejection, QueryRejection};
use axum::extract::{Form, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Redirect as RedirectTo, Response};
use axum::routing::{get, post};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chrono::Utc;
use contracts::identity::v1::server::{
    OAuth as OAuthApi, OAuthApproveAuthorizationServerError, OAuthDenyAuthorizationServerError, OAuthGetAuthorizationServerError,
    OAuthListConnectionsServerError, OAuthRevokeConnectionServerError, RequestContext, oauth_router,
};
use contracts::identity::v1::types::{
    Accepted, Approval, AuthorizationRequest as AuthorizationRequestDto, Connection as ConnectionDto, ConnectionList,
    DenyAuthorizationRequest, GetAuthorizationRequest, ListConnectionsRequest, NotFound, OAuthClient, Redirect, RevokeConnectionRequest,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::application::{AuthorizeParams, Authorized, Client, Error, Issued, OAuthError, redirect_host};
use crate::App;
use crate::auth::{denied_into, log_internal, policy_dto, timestamp};
use crate::contexts::tokens::application::PolicyInput;

denied_into!(
    OAuthGetAuthorizationServerError,
    OAuthApproveAuthorizationServerError,
    OAuthDenyAuthorizationServerError,
    OAuthListConnectionsServerError,
    OAuthRevokeConnectionServerError,
);

pub fn router(app: Arc<App>) -> axum::Router {
    axum::Router::new()
        .route("/.well-known/oauth-authorization-server", get(metadata))
        .route("/identity/v1/oauth/register", post(register))
        .route("/identity/v1/oauth/authorize", get(authorize))
        .route("/identity/v1/oauth/token", post(token))
        .route("/identity/v1/oauth/revoke", post(revoke))
        .with_state(app.clone())
        .merge(oauth_router(Arc::new(Http { app })))
}

async fn metadata(State(app): State<Arc<App>>) -> Json<Value> {
    let issuer = app.oauth.issuer();
    let scopes: Vec<&str> = app.tokens.catalog().iter().map(|permission| permission.id).collect();
    Json(json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/identity/v1/oauth/authorize"),
        "token_endpoint": format!("{issuer}/identity/v1/oauth/token"),
        "registration_endpoint": format!("{issuer}/identity/v1/oauth/register"),
        "revocation_endpoint": format!("{issuer}/identity/v1/oauth/revoke"),
        "scopes_supported": scopes,
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "token_endpoint_auth_methods_supported": ["none"],
        "revocation_endpoint_auth_methods_supported": ["none"],
        "code_challenge_methods_supported": ["S256"],
        "authorization_response_iss_parameter_supported": true,
        "service_documentation": "https://overbuilt.sh",
    }))
}

/// An OAuth error response: `{"error", "error_description"}`, never cached.
fn oauth_error(status: StatusCode, error: &OAuthError) -> Response {
    no_store(
        (
            status,
            Json(json!({ "error": error.code(), "error_description": error.to_string() })),
        )
            .into_response(),
    )
}

fn failed(error: Error) -> Response {
    match error {
        Error::OAuth(error @ OAuthError::InvalidClient) => oauth_error(StatusCode::UNAUTHORIZED, &error),
        Error::OAuth(error) => oauth_error(StatusCode::BAD_REQUEST, &error),
        Error::Internal(cause) => {
            let _ = log_internal(cause);
            no_store((StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "server_error" }))).into_response())
        }
    }
}

fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[derive(Deserialize)]
struct Registration {
    client_name: Option<String>,
    #[serde(default)]
    redirect_uris: Vec<String>,
    client_uri: Option<String>,
    token_endpoint_auth_method: Option<String>,
    #[serde(default)]
    grant_types: Vec<String>,
}

async fn register(State(app): State<Arc<App>>, body: Result<Json<Registration>, JsonRejection>) -> Response {
    let Json(registration) = match body {
        Ok(body) => body,
        Err(rejection) => return oauth_error(StatusCode::BAD_REQUEST, &OAuthError::InvalidClientMetadata(rejection.body_text())),
    };
    if registration
        .token_endpoint_auth_method
        .as_deref()
        .is_some_and(|method| method != "none")
    {
        let error = OAuthError::InvalidClientMetadata("only public clients are supported: token_endpoint_auth_method must be none".into());
        return oauth_error(StatusCode::BAD_REQUEST, &error);
    }
    if let Some(grant) = registration
        .grant_types
        .iter()
        .find(|grant| !matches!(grant.as_str(), "authorization_code" | "refresh_token"))
    {
        return oauth_error(
            StatusCode::BAD_REQUEST,
            &OAuthError::InvalidClientMetadata(format!("grant type {grant} isn't supported")),
        );
    }
    let now = Utc::now();
    match app
        .oauth
        .register(
            registration.client_name.as_deref(),
            &registration.redirect_uris,
            registration.client_uri.as_deref(),
            now,
        )
        .await
    {
        Ok(client) => {
            let mut metadata = json!({
                "client_id": client.id.to_string(),
                "client_id_issued_at": client.created_at.timestamp(),
                "client_name": client.name,
                "redirect_uris": client.redirect_uris,
                "grant_types": ["authorization_code", "refresh_token"],
                "response_types": ["code"],
                "token_endpoint_auth_method": "none",
            });
            // Left out when unset: MCP clients reject the whole registration over a null.
            if let Some(client_uri) = client.client_uri {
                metadata["client_uri"] = client_uri.into();
            }
            no_store((StatusCode::CREATED, Json(metadata)).into_response())
        }
        Err(error) => failed(error),
    }
}

#[derive(Deserialize, Default)]
struct AuthorizeQuery {
    response_type: Option<String>,
    client_id: Option<String>,
    redirect_uri: Option<String>,
    code_challenge: Option<String>,
    code_challenge_method: Option<String>,
    state: Option<String>,
    scope: Option<String>,
    resource: Option<String>,
}

async fn authorize(State(app): State<Arc<App>>, query: Result<Query<AuthorizeQuery>, QueryRejection>) -> Response {
    let query = query.map(|Query(query)| query).unwrap_or_default();
    let params = AuthorizeParams {
        response_type: query.response_type,
        client_id: query.client_id,
        redirect_uri: query.redirect_uri,
        code_challenge: query.code_challenge,
        code_challenge_method: query.code_challenge_method,
        state: query.state,
        scope: query.scope,
        resource: query.resource,
    };
    match app.oauth.authorize(params, Utc::now()).await {
        Ok(Authorized::Consent(url) | Authorized::ErrorToClient(url)) => RedirectTo::to(&url).into_response(),
        // The redirect URI can't be trusted, so the browser stays here.
        Err(Error::OAuth(error)) => (
            StatusCode::BAD_REQUEST,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            format!(
                "This app's sign-in request isn't valid ({}): {error}\n\nGo back to the app and try again.",
                error.code()
            ),
        )
            .into_response(),
        Err(error) => failed(error),
    }
}

#[derive(Deserialize)]
struct TokenForm {
    grant_type: Option<String>,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
    client_id: Option<String>,
}

/// The client id from the form, or from HTTP Basic auth, which some clients
/// send with an empty secret.
fn client_id(headers: &HeaderMap, form: &TokenForm) -> Option<String> {
    form.client_id.clone().or_else(|| {
        let basic = headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Basic ")?;
        let decoded = String::from_utf8(STANDARD.decode(basic.trim()).ok()?).ok()?;
        decoded.split(':').next().filter(|id| !id.is_empty()).map(str::to_owned)
    })
}

async fn token(State(app): State<Arc<App>>, headers: HeaderMap, form: Result<Form<TokenForm>, FormRejection>) -> Response {
    let Form(form) = match form {
        Ok(form) => form,
        Err(rejection) => return oauth_error(StatusCode::BAD_REQUEST, &OAuthError::InvalidRequest(rejection.body_text())),
    };
    let missing = |field: &str| failed(Error::OAuth(OAuthError::InvalidRequest(format!("{field} is required"))));
    let Some(client_id) = client_id(&headers, &form) else {
        return missing("client_id");
    };
    let now = Utc::now();
    let issued = match form.grant_type.as_deref() {
        Some("authorization_code") => {
            let (Some(code), Some(verifier)) = (form.code.as_deref(), form.code_verifier.as_deref()) else {
                return missing("code and code_verifier");
            };
            app.oauth
                .exchange_code(&client_id, code, form.redirect_uri.as_deref(), verifier, now)
                .await
        }
        Some("refresh_token") => {
            let Some(refresh_token) = form.refresh_token.as_deref() else {
                return missing("refresh_token");
            };
            app.oauth.refresh(&client_id, refresh_token, now).await
        }
        Some(other) => Err(Error::OAuth(OAuthError::UnsupportedGrantType(format!(
            "grant_type {other} isn't supported"
        )))),
        None => return missing("grant_type"),
    };
    match issued {
        Ok(Issued {
            access_token,
            expires_in,
            refresh_token,
            scope,
        }) => no_store(
            Json(json!({
                "access_token": access_token,
                "token_type": "Bearer",
                "expires_in": expires_in,
                "refresh_token": refresh_token,
                "scope": scope,
            }))
            .into_response(),
        ),
        Err(error) => failed(error),
    }
}

#[derive(Deserialize)]
struct RevokeForm {
    token: Option<String>,
}

async fn revoke(State(app): State<Arc<App>>, form: Result<Form<RevokeForm>, FormRejection>) -> Response {
    let Some(secret) = form.ok().and_then(|Form(form)| form.token) else {
        return failed(Error::OAuth(OAuthError::InvalidRequest("token is required".into())));
    };
    match app.oauth.revoke_token(&secret, Utc::now()).await {
        Ok(()) => StatusCode::OK.into_response(),
        Err(error) => failed(error),
    }
}

struct Http {
    app: Arc<App>,
}

fn client_dto(client: &Client) -> OAuthClient {
    OAuthClient {
        id: client.id.to_string(),
        name: client.name.clone(),
        client_uri: Some(client.client_uri.clone()),
    }
}

fn gone() -> NotFound {
    NotFound {
        message: "this request has expired or was already answered; start again from the app".into(),
    }
}

macro_rules! consent_errors {
    ($($error:ident),+ $(,)?) => {$(
        impl From<Error> for $error {
            fn from(error: Error) -> Self {
                match error {
                    Error::OAuth(OAuthError::RequestGone) => Self::NotFound(gone()),
                    Error::OAuth(error) => Self::InvalidRequest(error.to_string()),
                    Error::Internal(cause) => Self::Internal(log_internal(cause)),
                }
            }
        }
    )+};
}

consent_errors!(
    OAuthGetAuthorizationServerError,
    OAuthApproveAuthorizationServerError,
    OAuthDenyAuthorizationServerError
);

impl OAuthApi for Http {
    async fn get_authorization(
        &self,
        context: RequestContext,
        request: GetAuthorizationRequest,
    ) -> Result<AuthorizationRequestDto, OAuthGetAuthorizationServerError> {
        self.app.require(&context.headers, true).await?;
        let (pending, client) = self.app.oauth.pending(&request.id, Utc::now()).await?;
        Ok(AuthorizationRequestDto {
            id: pending.id,
            client: Some(Box::new(client_dto(&client))),
            redirect_host: redirect_host(&pending.redirect_uri),
            requested_permissions: pending.requested_permissions,
            resource: Some(pending.resource),
            expires_at: timestamp(pending.expires_at),
        })
    }

    async fn approve_authorization(
        &self,
        context: RequestContext,
        request: Approval,
    ) -> Result<Redirect, OAuthApproveAuthorizationServerError> {
        let principal = self.app.require(&context.headers, true).await?;
        let policies: Vec<PolicyInput> = request
            .policies
            .into_iter()
            .map(|policy| PolicyInput {
                permissions: policy.permissions,
                resources: policy.resources,
            })
            .collect();
        let redirect_to = self
            .app
            .oauth
            .approve(principal.user.id, &request.id, &policies, Utc::now())
            .await?;
        Ok(Redirect { redirect_to })
    }

    async fn deny_authorization(
        &self,
        context: RequestContext,
        request: DenyAuthorizationRequest,
    ) -> Result<Redirect, OAuthDenyAuthorizationServerError> {
        let principal = self.app.require(&context.headers, true).await?;
        let redirect_to = self.app.oauth.deny(principal.user.id, &request.id, Utc::now()).await?;
        Ok(Redirect { redirect_to })
    }

    async fn list_connections(
        &self,
        context: RequestContext,
        _request: ListConnectionsRequest,
    ) -> Result<ConnectionList, OAuthListConnectionsServerError> {
        let principal = self.app.require(&context.headers, true).await?;
        let connections = self
            .app
            .oauth
            .connections(principal.user.id)
            .await
            .map_err(|error| OAuthListConnectionsServerError::Internal(log_internal(error)))?;
        Ok(ConnectionList {
            connections: connections
                .iter()
                .map(|connection| ConnectionDto {
                    id: connection.grant.id.to_string(),
                    client: Some(Box::new(client_dto(&connection.client))),
                    policies: connection.policies.iter().map(policy_dto).collect(),
                    created_at: timestamp(connection.grant.created_at),
                    last_used_at: Some(connection.last_used_at.map(timestamp)),
                })
                .collect(),
        })
    }

    async fn revoke_connection(
        &self,
        context: RequestContext,
        request: RevokeConnectionRequest,
    ) -> Result<Accepted, OAuthRevokeConnectionServerError> {
        let principal = self.app.require(&context.headers, true).await?;
        let gone = || {
            OAuthRevokeConnectionServerError::NotFound(NotFound {
                message: "no such connected app".into(),
            })
        };
        let id = Uuid::parse_str(&request.id).map_err(|_| gone())?;
        match self.app.oauth.disconnect(principal.user.id, id, Utc::now()).await {
            Ok(true) => Ok(Accepted { accepted: true }),
            Ok(false) => Err(gone()),
            Err(error) => Err(OAuthRevokeConnectionServerError::Internal(log_internal(error))),
        }
    }
}
