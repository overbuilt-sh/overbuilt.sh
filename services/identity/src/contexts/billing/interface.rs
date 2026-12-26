//! Plans over HTTP: the public price list, people's own plans, the admins' side,
//! Whop's webhook, and what other services ask about people's plans.

use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use chrono::{DateTime, Utc};
use contracts::identity::v1::server::{
    Billing as BillingApi, BillingAdmin, BillingAdminAddDiscountServerError, BillingAdminAddGrantServerError,
    BillingAdminAddPriceServerError, BillingAdminEndDiscountServerError, BillingAdminListAllPlansServerError,
    BillingAdminListDiscountsServerError, BillingAdminListGrantsServerError, BillingAdminPublishPriceServerError,
    BillingAdminRevokeGrantServerError, BillingAdminSavePlanServerError, BillingListPlansServerError, BillingMyPlanServerError,
    BillingSetRenewalServerError, BillingStartCheckoutServerError, RequestContext, billing_admin_router, billing_router,
};
use contracts::identity::v1::types::{
    Accepted, AddDiscount, AddGrant, AddPrice, CheckoutLink, Conflict, Discount as DiscountDto, DiscountList, EndDiscountRequest,
    Grant as GrantDto, GrantList, ListAllPlansRequest, ListDiscountsRequest, ListGrantsRequest, ListPlansRequest, MyPlan, MyPlanRequest,
    NotFound, Plan as PlanDto, PlanList, Price as PriceDto, PublishPrice, RevokeGrantRequest, SavePlan, SetRenewal, StartCheckout,
    Subscription as SubscriptionDto,
};
use kit::auth::PLATFORM_KEY_HEADER;
use serde::Deserialize;
use serde_json::{Value, json};
use subtle::ConstantTimeEq as _;
use uuid::Uuid;

use super::application::{Catalog, Discount, Error, Interval, Plan, Price, Standing, best};
use crate::App;
use crate::auth::{Denied, Principal, denied_into, error, internal, log_internal, parse_timestamp, timestamp};
use crate::kernel::UserId;

denied_into!(
    BillingMyPlanServerError,
    BillingStartCheckoutServerError,
    BillingSetRenewalServerError,
    BillingAdminListAllPlansServerError,
    BillingAdminSavePlanServerError,
    BillingAdminAddPriceServerError,
    BillingAdminPublishPriceServerError,
    BillingAdminListDiscountsServerError,
    BillingAdminAddDiscountServerError,
    BillingAdminEndDiscountServerError,
    BillingAdminListGrantsServerError,
    BillingAdminAddGrantServerError,
    BillingAdminRevokeGrantServerError,
);

/// Maps [`Error`] onto the generated enums. A route that never expects something
/// to be missing, or in the way, has no answer for it, so that's a bad request.
macro_rules! error_into {
    ($not_found:tt $conflict:tt: $($name:ident),+ $(,)?) => {$(
        impl From<Error> for $name {
            fn from(cause: Error) -> Self {
                let message = cause.to_string();
                match cause {
                    Error::Invalid(_) => Self::InvalidRequest(message),
                    Error::NotFound(_) => error_into!(@not_found $not_found message),
                    Error::Conflict(_) => error_into!(@conflict $conflict message),
                    Error::Internal(cause) => Self::Internal(log_internal(cause)),
                }
            }
        }
    )+};
    (@not_found yes $message:ident) => { Self::NotFound(NotFound { message: $message }) };
    (@conflict yes $message:ident) => { Self::Conflict(Conflict { message: $message }) };
    (@$kind:ident no $message:ident) => { Self::InvalidRequest($message) };
}

error_into!(yes yes: BillingStartCheckoutServerError, BillingSetRenewalServerError, BillingAdminAddPriceServerError);
error_into!(yes no:
    BillingAdminPublishPriceServerError, BillingAdminAddDiscountServerError, BillingAdminEndDiscountServerError,
    BillingAdminAddGrantServerError, BillingAdminRevokeGrantServerError,
);
error_into!(no no:
    BillingListPlansServerError, BillingMyPlanServerError, BillingAdminListAllPlansServerError, BillingAdminSavePlanServerError,
    BillingAdminListDiscountsServerError, BillingAdminListGrantsServerError,
);

pub fn router(app: Arc<App>) -> axum::Router {
    let http = Arc::new(Http { app: app.clone() });
    // By hand: one needs the body's exact bytes, the other isn't for clients.
    let internal = axum::Router::new()
        .route("/identity/v1/billing/whop", post(whop))
        .route("/identity/v1/entitlements", post(entitlements))
        .with_state(app);
    billing_router(http.clone()).merge(billing_admin_router(http)).merge(internal)
}

struct Http {
    app: Arc<App>,
}

fn discount_dto(discount: &Discount) -> DiscountDto {
    DiscountDto {
        id: discount.id.to_string(),
        price_id: discount.price.clone(),
        percent_off: discount.percent_off,
        label: discount.label.clone(),
        starts_at: timestamp(discount.starts_at),
        ends_at: Some(discount.ends_at.map(timestamp)),
    }
}

fn plan_list(catalog: &Catalog, now: DateTime<Utc>) -> PlanList {
    let price_dto = |price: &Price| {
        let discount = best(&catalog.discounts, &price.id, now);
        PriceDto {
            id: price.id.clone(),
            amount_cents: price.amount_cents,
            interval: price.interval.as_str().to_owned(),
            published: price.published,
            current_amount_cents: discount.map_or(price.amount_cents, |discount| discount.apply(price.amount_cents)),
            discount: Some(discount.map(|discount| Box::new(discount_dto(discount)))),
        }
    };
    let plans = catalog
        .plans
        .iter()
        .map(|plan| PlanDto {
            id: plan.id.clone(),
            name: plan.name.clone(),
            tagline: plan.tagline.clone(),
            highlights: plan.highlights.clone(),
            entitlements: plan.entitlements.clone(),
            position: plan.position,
            published: plan.published,
            prices: catalog.prices.iter().filter(|price| price.plan == plan.id).map(price_dto).collect(),
        })
        .collect();
    PlanList { plans }
}

fn my_plan(standing: Standing, admin: bool) -> MyPlan {
    MyPlan {
        plan_id: standing.plan.id,
        plan_name: standing.plan.name,
        entitlements: standing.entitlements.into_iter().collect(),
        subscription: Some(standing.subscription.map(|(subscription, interval)| {
            Box::new(SubscriptionDto {
                price_id: subscription.price,
                interval: interval.as_str().to_owned(),
                status: subscription.status,
                amount_cents: Some(subscription.amount_cents),
                current_period_end: Some(subscription.current_period_end.map(timestamp)),
                cancel_at_period_end: subscription.cancel_at_period_end,
                manage_url: Some(subscription.manage_url),
            })
        })),
        granted: standing.grant.is_some(),
        granted_until: Some(standing.grant.and_then(|grant| grant.expires_at).map(timestamp)),
        admin,
    }
}

/// An optional timestamp from a request.
fn when(raw: Option<Option<String>>, name: &str) -> Result<Option<DateTime<Utc>>, Error> {
    raw.flatten()
        .map(|raw| parse_timestamp(&raw).ok_or_else(|| Error::Invalid(super::domain::invalid(format!("{name} must be a timestamp")))))
        .transpose()
}

fn id(raw: &str, what: &'static str) -> Result<Uuid, Error> {
    Uuid::parse_str(raw).map_err(|_| Error::NotFound(what))
}

const ACCEPTED: Accepted = Accepted { accepted: true };

impl Http {
    /// A billing admin, signed in: an app acting for one can't give plans away.
    async fn admin(&self, context: &RequestContext) -> Result<Principal, Denied> {
        let principal = self.app.require(&context.headers, true).await?;
        match self.app.billing.is_admin(principal.user.id).await {
            Ok(true) => Ok(principal),
            Ok(false) => Err(Denied::AdminRequired),
            Err(cause) => Err(Denied::Internal(log_internal(cause))),
        }
    }
}

impl BillingApi for Http {
    async fn list_plans(&self, _context: RequestContext, _request: ListPlansRequest) -> Result<PlanList, BillingListPlansServerError> {
        let now = Utc::now();
        Ok(plan_list(&self.app.billing.on_sale(now).await?, now))
    }

    async fn my_plan(&self, context: RequestContext, _request: MyPlanRequest) -> Result<MyPlan, BillingMyPlanServerError> {
        let user = self.app.require(&context.headers, true).await?.user.id;
        let standing = self.app.billing.standing(user, Utc::now()).await?;
        Ok(my_plan(standing, self.app.billing.is_admin(user).await?))
    }

    async fn start_checkout(
        &self,
        context: RequestContext,
        request: StartCheckout,
    ) -> Result<CheckoutLink, BillingStartCheckoutServerError> {
        let user = self.app.require(&context.headers, true).await?.user.id;
        let url = self.app.billing.checkout(user, &request.price_id, Utc::now()).await?;
        Ok(CheckoutLink { url })
    }

    async fn set_renewal(&self, context: RequestContext, request: SetRenewal) -> Result<MyPlan, BillingSetRenewalServerError> {
        let user = self.app.require(&context.headers, true).await?.user.id;
        let standing = self.app.billing.set_renewal(user, request.renew, Utc::now()).await?;
        Ok(my_plan(standing, self.app.billing.is_admin(user).await?))
    }
}

impl BillingAdmin for Http {
    async fn list_all_plans(
        &self,
        context: RequestContext,
        _request: ListAllPlansRequest,
    ) -> Result<PlanList, BillingAdminListAllPlansServerError> {
        self.admin(&context).await?;
        let now = Utc::now();
        Ok(plan_list(&self.app.billing.catalog(now).await?, now))
    }

    async fn save_plan(&self, context: RequestContext, request: SavePlan) -> Result<Accepted, BillingAdminSavePlanServerError> {
        self.admin(&context).await?;
        let plan = Plan {
            id: request.id,
            name: request.name,
            tagline: request.tagline,
            highlights: request.highlights,
            entitlements: request.entitlements,
            position: request.position,
            published: request.published,
        };
        self.app.billing.save_plan(plan).await?;
        Ok(ACCEPTED)
    }

    async fn add_price(&self, context: RequestContext, request: AddPrice) -> Result<Accepted, BillingAdminAddPriceServerError> {
        self.admin(&context).await?;
        let price = Price {
            id: request.id,
            plan: request.plan_id,
            amount_cents: request.amount_cents,
            interval: Interval::parse(&request.interval).map_err(Error::from)?,
            published: request.published,
        };
        self.app.billing.add_price(price, Utc::now()).await?;
        Ok(ACCEPTED)
    }

    async fn publish_price(&self, context: RequestContext, request: PublishPrice) -> Result<Accepted, BillingAdminPublishPriceServerError> {
        self.admin(&context).await?;
        self.app.billing.publish_price(&request.id, request.published).await?;
        Ok(ACCEPTED)
    }

    async fn list_discounts(
        &self,
        context: RequestContext,
        _request: ListDiscountsRequest,
    ) -> Result<DiscountList, BillingAdminListDiscountsServerError> {
        self.admin(&context).await?;
        let catalog = self.app.billing.catalog(Utc::now()).await?;
        Ok(DiscountList {
            discounts: catalog.discounts.iter().map(discount_dto).collect(),
        })
    }

    async fn add_discount(&self, context: RequestContext, request: AddDiscount) -> Result<Accepted, BillingAdminAddDiscountServerError> {
        self.admin(&context).await?;
        let now = Utc::now();
        let discount = Discount {
            id: Uuid::now_v7(),
            price: request.price_id,
            percent_off: request.percent_off,
            label: request.label,
            starts_at: when(request.starts_at, "starts_at")?.unwrap_or(now),
            ends_at: when(request.ends_at, "ends_at")?,
        };
        self.app.billing.add_discount(discount, now).await?;
        Ok(ACCEPTED)
    }

    async fn end_discount(
        &self,
        context: RequestContext,
        request: EndDiscountRequest,
    ) -> Result<Accepted, BillingAdminEndDiscountServerError> {
        self.admin(&context).await?;
        self.app.billing.end_discount(id(&request.id, "discount")?, Utc::now()).await?;
        Ok(ACCEPTED)
    }

    async fn list_grants(
        &self,
        context: RequestContext,
        _request: ListGrantsRequest,
    ) -> Result<GrantList, BillingAdminListGrantsServerError> {
        self.admin(&context).await?;
        let mut grants = Vec::new();
        for grant in self.app.billing.grants(Utc::now()).await? {
            let user = self
                .app
                .accounts
                .user(grant.user)
                .await
                .map_err(|cause| BillingAdminListGrantsServerError::Internal(log_internal(cause)))?;
            let Some(user) = user else { continue };
            grants.push(GrantDto {
                id: grant.id.to_string(),
                email: user.email.to_string(),
                display_name: user.display_name.as_str().to_owned(),
                plan_id: grant.plan,
                note: grant.note,
                granted_at: timestamp(grant.granted_at),
                expires_at: Some(grant.expires_at.map(timestamp)),
            });
        }
        Ok(GrantList { grants })
    }

    async fn add_grant(&self, context: RequestContext, request: AddGrant) -> Result<Accepted, BillingAdminAddGrantServerError> {
        let admin = self.admin(&context).await?;
        let expires_at = when(request.expires_at, "expires_at")?;
        let user = self
            .app
            .accounts
            .user_by_email(&request.email)
            .await
            .map_err(|cause| BillingAdminAddGrantServerError::Internal(log_internal(cause)))?
            .ok_or(Error::NotFound("an account with that email"))?;
        self.app
            .billing
            .grant(admin.user.id, user.id, &request.plan_id, &request.note, expires_at, Utc::now())
            .await?;
        Ok(ACCEPTED)
    }

    async fn revoke_grant(
        &self,
        context: RequestContext,
        request: RevokeGrantRequest,
    ) -> Result<Accepted, BillingAdminRevokeGrantServerError> {
        self.admin(&context).await?;
        self.app.billing.revoke_grant(id(&request.id, "grant")?, Utc::now()).await?;
        Ok(ACCEPTED)
    }
}

/// Whop saying something changed. It only says where to look: the membership is
/// read back from Whop, so what's in the event is never trusted for its state.
/// Anything but success makes Whop try again, for three days.
async fn whop(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let signed = app.whop.verify(
        header("webhook-id"),
        header("webhook-timestamp"),
        header("webhook-signature"),
        &body,
        Utc::now(),
    );
    if !signed {
        return error(StatusCode::UNAUTHORIZED, "the signature doesn't match");
    }
    let event: Value = match serde_json::from_slice(&body) {
        Ok(event) => event,
        Err(_) => return error(StatusCode::BAD_REQUEST, "the body isn't JSON"),
    };
    let kind = event["type"].as_str().unwrap_or_default();
    let membership = if kind.starts_with("membership.") {
        event["data"]["id"].as_str()
    } else {
        event["data"]["membership_id"].as_str()
    };
    // Its id goes into a URL, so only what one looks like.
    let membership = membership.filter(|id| id.starts_with("mem_") && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    if let Some(membership) = membership
        && let Err(cause) = app.billing.refresh(membership).await
    {
        return internal(cause);
    }
    Json(json!({ "received": true })).into_response()
}

#[derive(Deserialize)]
struct EntitlementsRequest {
    user_ids: Vec<Uuid>,
}

/// What people's plans unlock, for the platform's other services only.
async fn entitlements(State(app): State<Arc<App>>, headers: HeaderMap, Json(request): Json<EntitlementsRequest>) -> Response {
    let given = headers.get(PLATFORM_KEY_HEADER).map(|value| value.as_bytes()).unwrap_or_default();
    let allowed = app
        .settings
        .platform_key
        .as_ref()
        .is_some_and(|key| bool::from(key.as_bytes().ct_eq(given)));
    if !allowed {
        return error(StatusCode::FORBIDDEN, "for Overbuilt's own services");
    }
    let users: Vec<UserId> = request.user_ids.iter().copied().map(UserId::from_uuid).collect();
    match app.billing.standings(&users, Utc::now()).await {
        Ok(standings) => {
            let entitlements: serde_json::Map<String, Value> = users
                .iter()
                .zip(standings)
                .map(|(user, standing)| (user.to_string(), json!(standing.entitlements)))
                .collect();
            Json(json!({ "entitlements": entitlements })).into_response()
        }
        Err(cause) => internal(cause),
    }
}
