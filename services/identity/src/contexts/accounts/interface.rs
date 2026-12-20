//! Accounts over HTTP: the generated `Accounts` routes, plus sign-up, which sets
//! the session cookie and so is mounted by hand.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::post;
use chrono::Utc;
use contracts::identity::v1::server::{
    Accounts as AccountsApi, AccountsMeServerError, AccountsRequestPasswordResetServerError, AccountsResendVerificationServerError,
    AccountsResetPasswordServerError, AccountsUpdateProfileServerError, AccountsVerifyEmailServerError, RequestContext, accounts_router,
};
use contracts::identity::v1::types::{
    Accepted, Me, MeRequest, Rejected, RequestPasswordReset, ResendVerificationRequest, ResetPassword, SignUp, UpdateProfile, VerifyEmail,
};

use super::application::{AccountError, Error};
use crate::App;
use crate::auth::{self, Denied, denied_into, error, internal, log_internal, me};

denied_into!(
    AccountsMeServerError,
    AccountsUpdateProfileServerError,
    AccountsResendVerificationServerError
);

pub fn router(app: Arc<App>) -> axum::Router {
    axum::Router::new()
        .route("/identity/v1/accounts", post(sign_up))
        .with_state(app.clone())
        .merge(accounts_router(Arc::new(Http { app })))
}

async fn sign_up(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let request = match auth::json_body::<SignUp>(&headers, &body, SignUp::validate) {
        Ok(request) => request,
        Err(response) => return response,
    };
    match app
        .accounts
        .sign_up(&request.email, &request.password, &request.display_name, Utc::now())
        .await
    {
        Ok(user) => app.signed_in(&user, &headers, StatusCode::CREATED).await,
        Err(Error::Account(AccountError::EmailTaken)) => error(StatusCode::CONFLICT, AccountError::EmailTaken),
        Err(Error::Account(cause)) => error(StatusCode::BAD_REQUEST, cause),
        Err(Error::Internal(cause)) => internal(cause),
    }
}

struct Http {
    app: Arc<App>,
}

fn accepted() -> Accepted {
    Accepted { accepted: true }
}

/// Domain errors a generated route can answer with.
trait FromAccountError: Sized {
    fn invalid(message: String) -> Self;
    fn internal(message: String) -> Self;
    fn rejected() -> Self {
        Self::invalid(AccountError::InvalidProof.to_string())
    }
}

fn map<E: FromAccountError>(cause: Error) -> E {
    match cause {
        Error::Account(AccountError::InvalidProof) => E::rejected(),
        Error::Account(cause) => E::invalid(cause.to_string()),
        Error::Internal(cause) => E::internal(log_internal(cause)),
    }
}

macro_rules! from_account_error {
    ($($error:ident $(rejected: $rejected:ident)?),+ $(,)?) => {$(
        impl FromAccountError for $error {
            fn invalid(message: String) -> Self { Self::InvalidRequest(message) }
            fn internal(message: String) -> Self { Self::Internal(message) }
            $(fn rejected() -> Self { Self::$rejected(Rejected { message: AccountError::InvalidProof.to_string() }) })?
        }
    )+};
}

from_account_error!(
    AccountsUpdateProfileServerError,
    AccountsResendVerificationServerError,
    AccountsRequestPasswordResetServerError,
    AccountsVerifyEmailServerError rejected: Rejected,
    AccountsResetPasswordServerError rejected: Rejected,
);

impl AccountsApi for Http {
    async fn me(&self, context: RequestContext, _request: MeRequest) -> Result<Me, AccountsMeServerError> {
        let principal = self.app.require(&context.headers, false).await?;
        if !principal.can("identity.profile.read", &format!("identity.user:{}", principal.user.id)) {
            return Err(Denied::NotPermitted.into());
        }
        Ok(me(&principal.user))
    }

    async fn update_profile(&self, context: RequestContext, request: UpdateProfile) -> Result<Me, AccountsUpdateProfileServerError> {
        let principal = self.app.require(&context.headers, true).await?;
        let user = self
            .app
            .accounts
            .update_display_name(principal.user.id, &request.display_name, Utc::now())
            .await
            .map_err(map::<AccountsUpdateProfileServerError>)?;
        Ok(me(&user))
    }

    async fn verify_email(&self, _context: RequestContext, request: VerifyEmail) -> Result<Me, AccountsVerifyEmailServerError> {
        let user = self
            .app
            .accounts
            .verify_email(&request.token, Utc::now())
            .await
            .map_err(map::<AccountsVerifyEmailServerError>)?;
        Ok(me(&user))
    }

    async fn resend_verification(
        &self,
        context: RequestContext,
        _request: ResendVerificationRequest,
    ) -> Result<Accepted, AccountsResendVerificationServerError> {
        let principal = self.app.require(&context.headers, true).await?;
        self.app
            .accounts
            .resend_verification(principal.user.id, Utc::now())
            .await
            .map_err(map::<AccountsResendVerificationServerError>)?;
        Ok(accepted())
    }

    async fn request_password_reset(
        &self,
        _context: RequestContext,
        request: RequestPasswordReset,
    ) -> Result<Accepted, AccountsRequestPasswordResetServerError> {
        self.app
            .accounts
            .request_password_reset(&request.email, Utc::now())
            .await
            .map_err(map::<AccountsRequestPasswordResetServerError>)?;
        Ok(accepted())
    }

    async fn reset_password(&self, _context: RequestContext, request: ResetPassword) -> Result<Accepted, AccountsResetPasswordServerError> {
        let now = Utc::now();
        let user = self
            .app
            .accounts
            .reset_password(&request.token, &request.password, now)
            .await
            .map_err(map::<AccountsResetPasswordServerError>)?;
        // Whoever knew the old password is signed out everywhere.
        self.app
            .sessions
            .revoke_all(user.id, now)
            .await
            .map_err(|cause| AccountsResetPasswordServerError::Internal(log_internal(cause)))?;
        Ok(accepted())
    }
}
