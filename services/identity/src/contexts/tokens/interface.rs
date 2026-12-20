//! API tokens over HTTP. Only a signed-in session manages tokens: a token can't
//! mint or see other tokens.

use std::sync::Arc;

use chrono::Utc;
use contracts::identity::v1::server::{
    RequestContext, Tokens as TokensApi, TokensCreateTokenServerError, TokensListPermissionsServerError, TokensListTokensServerError,
    TokensRevokeTokenServerError, tokens_router,
};
use contracts::identity::v1::types::{
    Accepted, ApiToken as ApiTokenDto, ApiTokenList, CreateApiToken, CreatedApiToken, ListPermissionsRequest, ListTokensRequest, NotFound,
    Permission, PermissionCatalog, RevokeTokenRequest,
};
use uuid::Uuid;

use super::application::{ApiToken, Error, PolicyInput};
use crate::App;
use crate::auth::{denied_into, log_internal, parse_timestamp, policy_dto, timestamp};

denied_into!(
    TokensListTokensServerError,
    TokensCreateTokenServerError,
    TokensRevokeTokenServerError
);

pub fn router(app: Arc<App>) -> axum::Router {
    tokens_router(Arc::new(Http { app }))
}

struct Http {
    app: Arc<App>,
}

fn dto(token: &ApiToken) -> ApiTokenDto {
    ApiTokenDto {
        id: token.id.to_string(),
        name: token.name.clone(),
        prefix: token.prefix.clone(),
        policies: token.policies.iter().map(policy_dto).collect(),
        created_at: timestamp(token.created_at),
        expires_at: Some(token.expires_at.map(timestamp)),
        last_used_at: Some(token.last_used_at.map(timestamp)),
    }
}

impl TokensApi for Http {
    async fn list_permissions(
        &self,
        _context: RequestContext,
        _request: ListPermissionsRequest,
    ) -> Result<PermissionCatalog, TokensListPermissionsServerError> {
        Ok(PermissionCatalog {
            permissions: self
                .app
                .tokens
                .catalog()
                .iter()
                .map(|def| Permission {
                    id: def.id.into(),
                    service: def.service.into(),
                    name: def.name.into(),
                    description: def.description.into(),
                })
                .collect(),
        })
    }

    async fn list_tokens(&self, context: RequestContext, _request: ListTokensRequest) -> Result<ApiTokenList, TokensListTokensServerError> {
        let principal = self.app.require(&context.headers, true).await?;
        let tokens = self
            .app
            .tokens
            .active_for(principal.user.id, Utc::now())
            .await
            .map_err(|cause| TokensListTokensServerError::Internal(log_internal(cause)))?;
        Ok(ApiTokenList {
            tokens: tokens.iter().map(dto).collect(),
        })
    }

    async fn create_token(
        &self,
        context: RequestContext,
        request: CreateApiToken,
    ) -> Result<CreatedApiToken, TokensCreateTokenServerError> {
        let principal = self.app.require(&context.headers, true).await?;
        let expires_at = match request.expires_at.flatten() {
            Some(raw) => Some(
                parse_timestamp(&raw)
                    .ok_or_else(|| TokensCreateTokenServerError::InvalidRequest("expires_at must be a timestamp".into()))?,
            ),
            None => None,
        };
        let policies: Vec<PolicyInput> = request
            .policies
            .into_iter()
            .map(|policy| PolicyInput {
                permissions: policy.permissions,
                resources: policy.resources,
            })
            .collect();
        let (token, secret) = self
            .app
            .tokens
            .create(principal.user.id, &request.name, &policies, expires_at, Utc::now())
            .await
            .map_err(|cause| match cause {
                Error::Token(cause) => TokensCreateTokenServerError::InvalidRequest(cause.to_string()),
                Error::Internal(cause) => TokensCreateTokenServerError::Internal(log_internal(cause)),
            })?;
        Ok(CreatedApiToken {
            token: Some(Box::new(dto(&token))),
            secret,
        })
    }

    async fn revoke_token(&self, context: RequestContext, request: RevokeTokenRequest) -> Result<Accepted, TokensRevokeTokenServerError> {
        let principal = self.app.require(&context.headers, true).await?;
        let not_found = || {
            TokensRevokeTokenServerError::NotFound(NotFound {
                message: "no such token".into(),
            })
        };
        let id = Uuid::parse_str(&request.id).map_err(|_| not_found())?;
        let revoked = self
            .app
            .tokens
            .revoke(principal.user.id, id, Utc::now())
            .await
            .map_err(|cause| TokensRevokeTokenServerError::Internal(log_internal(cause)))?;
        if revoked {
            Ok(Accepted { accepted: true })
        } else {
            Err(not_found())
        }
    }
}
