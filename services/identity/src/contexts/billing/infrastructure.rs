//! Postgres, and Whop (docs.whop.com) for payments.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit as _, Mac as _};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::PgPool;
use uuid::Uuid;

use super::application::{BillingStore, Catalog, Checkout, Payments};
use super::domain::{Discount, Grant, Interval, Plan, Price, Subscription};
use crate::kernel::UserId;

pub struct PgBilling {
    db: PgPool,
}

impl PgBilling {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

#[derive(sqlx::FromRow)]
struct PlanRow {
    id: String,
    name: String,
    tagline: String,
    highlights: Vec<String>,
    entitlements: Vec<String>,
    position: i32,
    published: bool,
}

#[derive(sqlx::FromRow)]
struct PriceRow {
    id: String,
    plan_id: String,
    amount_cents: i32,
    interval: String,
    published: bool,
}

#[derive(sqlx::FromRow)]
struct DiscountRow {
    id: Uuid,
    price_id: String,
    percent_off: i32,
    label: String,
    starts_at: DateTime<Utc>,
    ends_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct SubscriptionRow {
    membership_id: String,
    user_id: Uuid,
    price_id: String,
    status: String,
    amount_cents: Option<i32>,
    current_period_end: Option<DateTime<Utc>>,
    cancel_at_period_end: bool,
    manage_url: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct GrantRow {
    id: Uuid,
    user_id: Uuid,
    plan_id: String,
    note: String,
    granted_by: Uuid,
    granted_at: DateTime<Utc>,
    expires_at: Option<DateTime<Utc>>,
}

fn uuids(users: &[UserId]) -> Vec<Uuid> {
    users.iter().map(|user| user.as_uuid()).collect()
}

impl BillingStore for PgBilling {
    async fn catalog(&self, now: DateTime<Utc>) -> Result<Catalog> {
        let plans: Vec<PlanRow> =
            sqlx::query_as("SELECT id, name, tagline, highlights, entitlements, position, published FROM plans ORDER BY position, id")
                .fetch_all(&self.db)
                .await?;
        let prices: Vec<PriceRow> =
            sqlx::query_as("SELECT id, plan_id, amount_cents, interval, published FROM plan_prices ORDER BY amount_cents, created_at")
                .fetch_all(&self.db)
                .await?;
        let discounts: Vec<DiscountRow> = sqlx::query_as(
            "SELECT id, price_id, percent_off, label, starts_at, ends_at FROM plan_discounts
             WHERE ends_at IS NULL OR ends_at > $1 ORDER BY starts_at",
        )
        .bind(now)
        .fetch_all(&self.db)
        .await?;
        Ok(Catalog {
            plans: plans
                .into_iter()
                .map(|row| Plan {
                    id: row.id,
                    name: row.name,
                    tagline: row.tagline,
                    highlights: row.highlights,
                    entitlements: row.entitlements,
                    position: row.position,
                    published: row.published,
                })
                .collect(),
            prices: prices
                .into_iter()
                .map(|row| {
                    Ok(Price {
                        id: row.id,
                        plan: row.plan_id,
                        amount_cents: row.amount_cents,
                        interval: Interval::parse(&row.interval)?,
                        published: row.published,
                    })
                })
                .collect::<Result<_>>()?,
            discounts: discounts
                .into_iter()
                .map(|row| Discount {
                    id: row.id,
                    price: row.price_id,
                    percent_off: row.percent_off,
                    label: row.label,
                    starts_at: row.starts_at,
                    ends_at: row.ends_at,
                })
                .collect(),
        })
    }

    async fn save_plan(&self, plan: &Plan) -> Result<()> {
        sqlx::query(
            "INSERT INTO plans (id, name, tagline, highlights, entitlements, position, published) VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, tagline = excluded.tagline, highlights = excluded.highlights,
                 entitlements = excluded.entitlements, position = excluded.position, published = excluded.published",
        )
        .bind(&plan.id)
        .bind(&plan.name)
        .bind(&plan.tagline)
        .bind(&plan.highlights)
        .bind(&plan.entitlements)
        .bind(plan.position)
        .bind(plan.published)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    async fn add_price(&self, price: &Price) -> Result<bool> {
        let added = sqlx::query(
            "INSERT INTO plan_prices (id, plan_id, amount_cents, interval, published) VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
        )
        .bind(&price.id)
        .bind(&price.plan)
        .bind(price.amount_cents)
        .bind(price.interval.as_str())
        .bind(price.published)
        .execute(&self.db)
        .await?;
        Ok(added.rows_affected() == 1)
    }

    async fn publish_price(&self, id: &str, published: bool) -> Result<bool> {
        let updated = sqlx::query("UPDATE plan_prices SET published = $2 WHERE id = $1")
            .bind(id)
            .bind(published)
            .execute(&self.db)
            .await?;
        Ok(updated.rows_affected() == 1)
    }

    async fn add_discount(&self, discount: &Discount) -> Result<()> {
        sqlx::query("INSERT INTO plan_discounts (id, price_id, percent_off, label, starts_at, ends_at) VALUES ($1, $2, $3, $4, $5, $6)")
            .bind(discount.id)
            .bind(&discount.price)
            .bind(discount.percent_off)
            .bind(&discount.label)
            .bind(discount.starts_at)
            .bind(discount.ends_at)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    async fn end_discount(&self, id: Uuid, now: DateTime<Utc>) -> Result<bool> {
        // One that hasn't started never ran, so there's nothing to keep.
        let removed = sqlx::query("DELETE FROM plan_discounts WHERE id = $1 AND starts_at >= $2")
            .bind(id)
            .bind(now)
            .execute(&self.db)
            .await?;
        let ended = sqlx::query("UPDATE plan_discounts SET ends_at = $2 WHERE id = $1 AND (ends_at IS NULL OR ends_at > $2)")
            .bind(id)
            .bind(now)
            .execute(&self.db)
            .await?;
        Ok(removed.rows_affected() + ended.rows_affected() == 1)
    }

    async fn save_subscription(&self, subscription: &Subscription) -> Result<()> {
        sqlx::query(
            "INSERT INTO subscriptions AS s (membership_id, user_id, price_id, status, amount_cents, current_period_end,
                                             cancel_at_period_end, manage_url, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
             ON CONFLICT (membership_id) DO UPDATE SET status = excluded.status, amount_cents = excluded.amount_cents,
                 current_period_end = excluded.current_period_end, cancel_at_period_end = excluded.cancel_at_period_end,
                 manage_url = excluded.manage_url, updated_at = excluded.updated_at
             WHERE s.updated_at <= excluded.updated_at",
        )
        .bind(&subscription.membership)
        .bind(subscription.user.as_uuid())
        .bind(&subscription.price)
        .bind(&subscription.status)
        .bind(subscription.amount_cents)
        .bind(subscription.current_period_end)
        .bind(subscription.cancel_at_period_end)
        .bind(&subscription.manage_url)
        .bind(subscription.created_at)
        .bind(subscription.updated_at)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    async fn subscriptions(&self, users: &[UserId]) -> Result<Vec<Subscription>> {
        let rows: Vec<SubscriptionRow> = sqlx::query_as(
            "SELECT membership_id, user_id, price_id, status, amount_cents, current_period_end, cancel_at_period_end, manage_url,
                    created_at, updated_at
             FROM subscriptions WHERE user_id = ANY($1) ORDER BY created_at DESC",
        )
        .bind(uuids(users))
        .fetch_all(&self.db)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| Subscription {
                membership: row.membership_id,
                user: UserId::from_uuid(row.user_id),
                price: row.price_id,
                status: row.status,
                amount_cents: row.amount_cents,
                current_period_end: row.current_period_end,
                cancel_at_period_end: row.cancel_at_period_end,
                manage_url: row.manage_url,
                created_at: row.created_at,
                updated_at: row.updated_at,
            })
            .collect())
    }

    async fn overdue(&self, before: DateTime<Utc>) -> Result<Vec<String>> {
        Ok(sqlx::query_scalar(
            "SELECT membership_id FROM subscriptions
             WHERE status IN ('active', 'trialing', 'past_due') AND current_period_end < $1 ORDER BY current_period_end LIMIT 200",
        )
        .bind(before)
        .fetch_all(&self.db)
        .await?)
    }

    async fn user_exists(&self, user: UserId) -> Result<bool> {
        Ok(sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id = $1)")
            .bind(user.as_uuid())
            .fetch_one(&self.db)
            .await?)
    }

    async fn add_grant(&self, grant: &Grant) -> Result<()> {
        sqlx::query(
            "INSERT INTO plan_grants (id, user_id, plan_id, note, granted_by, granted_at, expires_at) VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(grant.id)
        .bind(grant.user.as_uuid())
        .bind(&grant.plan)
        .bind(&grant.note)
        .bind(grant.granted_by.as_uuid())
        .bind(grant.granted_at)
        .bind(grant.expires_at)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    async fn revoke_grant(&self, id: Uuid, now: DateTime<Utc>) -> Result<bool> {
        let revoked = sqlx::query("UPDATE plan_grants SET revoked_at = $2 WHERE id = $1 AND revoked_at IS NULL")
            .bind(id)
            .bind(now)
            .execute(&self.db)
            .await?;
        Ok(revoked.rows_affected() == 1)
    }

    async fn grants(&self, users: Option<&[UserId]>, now: DateTime<Utc>) -> Result<Vec<Grant>> {
        let rows: Vec<GrantRow> = sqlx::query_as(
            "SELECT id, user_id, plan_id, note, granted_by, granted_at, expires_at FROM plan_grants
             WHERE revoked_at IS NULL AND (expires_at IS NULL OR expires_at > $1) AND ($2::uuid[] IS NULL OR user_id = ANY($2))
             ORDER BY granted_at DESC",
        )
        .bind(now)
        .bind(users.map(uuids))
        .fetch_all(&self.db)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| Grant {
                id: row.id,
                user: UserId::from_uuid(row.user_id),
                plan: row.plan_id,
                note: row.note,
                granted_by: UserId::from_uuid(row.granted_by),
                granted_at: row.granted_at,
                expires_at: row.expires_at,
            })
            .collect())
    }

    async fn is_admin(&self, user: UserId) -> Result<bool> {
        Ok(
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM billing_admins WHERE user_id = $1)")
                .bind(user.as_uuid())
                .fetch_one(&self.db)
                .await?,
        )
    }
}

/// Whop's API. A membership is a subscription; what it's for is in the metadata
/// we set at checkout, which Whop copies onto it.
pub struct Whop {
    client: reqwest::Client,
    settings: Option<WhopSettings>,
}

struct WhopSettings {
    url: String,
    key: String,
    account: String,
    product: String,
    webhook_secret: String,
}

#[derive(Deserialize)]
struct Membership {
    id: String,
    status: String,
    product_id: String,
    #[serde(default)]
    metadata: Option<Value>,
    #[serde(default)]
    renewal_price: Option<Money>,
    #[serde(default)]
    current_period_end: Option<DateTime<Utc>>,
    cancel_at_period_end: bool,
    #[serde(default)]
    manage_url: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Money {
    amount: String,
}

impl Whop {
    /// The API as it was on this date, whatever changes later.
    const VERSION: &'static str = "2026-12-23";
    /// Whop gives up on a webhook after five seconds, and handling one makes a request.
    const TIMEOUT: Duration = Duration::from_secs(4);
    /// How old a webhook may be, so a captured one can't be replayed later.
    const TOLERANCE_SECS: i64 = 5 * 60;

    /// Without `WHOP_API_KEY` nothing can be bought, and everything else works.
    pub fn from_config(config: &kit::Config) -> Result<Self> {
        let client = reqwest::Client::builder().timeout(Self::TIMEOUT).build()?;
        let Some(key) = config.setting("WHOP_API_KEY") else {
            return Ok(Self { client, settings: None });
        };
        let need = |name: &str| {
            config
                .setting(name)
                .with_context(|| format!("{name} is required with WHOP_API_KEY"))
        };
        let url = config.setting("WHOP_API_URL").unwrap_or_else(|| {
            // Keys for one look just like keys for the other, so local never defaults to real money.
            match config.environment {
                kit::Environment::Local => "https://sandbox-api.whop.com/api/v1".into(),
                kit::Environment::Production => "https://api.whop.com/api/v1".into(),
            }
        });
        Ok(Self {
            client,
            settings: Some(WhopSettings {
                url: url.trim_end_matches('/').to_owned(),
                key,
                account: need("WHOP_ACCOUNT_ID")?,
                product: need("WHOP_PRODUCT_ID")?,
                webhook_secret: need("WHOP_WEBHOOK_SECRET")?,
            }),
        })
    }

    fn settings(&self) -> Result<&WhopSettings> {
        self.settings.as_ref().context("WHOP_API_KEY isn't set")
    }

    async fn send(&self, method: reqwest::Method, path: &str, body: Option<Value>) -> Result<reqwest::Response> {
        let settings = self.settings()?;
        let mut request = self
            .client
            .request(method, format!("{}{path}", settings.url))
            .bearer_auth(&settings.key)
            .header("Api-Version-Date", Self::VERSION);
        if let Some(body) = body {
            request = request.json(&body);
        }
        request.send().await.context("Whop is unreachable")
    }

    async fn ok(response: reqwest::Response) -> Result<Value> {
        let status = response.status();
        if !status.is_success() {
            bail!("Whop answered {status}: {}", response.text().await.unwrap_or_default());
        }
        Ok(response.json().await?)
    }

    /// Whether Whop sent this body: it signs "id.timestamp.body" with the whole
    /// `ws_…` secret, as the Standard Webhooks spec describes.
    pub fn verify(&self, id: &str, timestamp: &str, signatures: &str, body: &[u8], now: DateTime<Utc>) -> bool {
        let Some(settings) = &self.settings else { return false };
        let fresh = timestamp
            .parse::<i64>()
            .is_ok_and(|at| at.abs_diff(now.timestamp()) <= Self::TOLERANCE_SECS.unsigned_abs());
        fresh && signed_by(&settings.webhook_secret, id, timestamp, signatures, body)
    }
}

/// `signatures` is a space-separated list of `v1,<base64>`; any of them may match.
fn signed_by(secret: &str, id: &str, timestamp: &str, signatures: &str, body: &[u8]) -> bool {
    signatures
        .split(' ')
        .filter_map(|signature| STANDARD.decode(signature.strip_prefix("v1,")?).ok())
        .any(|signature| {
            let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes any key");
            mac.update(id.as_bytes());
            mac.update(b".");
            mac.update(timestamp.as_bytes());
            mac.update(b".");
            mac.update(body);
            // Compares in constant time.
            mac.verify_slice(&signature).is_ok()
        })
}

/// "5.00" as 500.
fn cents(amount: &str) -> Option<i32> {
    let (whole, part) = amount.split_once('.').unwrap_or((amount, ""));
    let part = format!("{part:0<2}");
    whole
        .parse::<i32>()
        .ok()?
        .checked_mul(100)?
        .checked_add(part.get(..2)?.parse().ok()?)
}

fn dollars(cents: i32) -> f64 {
    f64::from(cents) / 100.0
}

impl Payments for Arc<Whop> {
    fn ready(&self) -> bool {
        self.settings.is_some()
    }

    async fn checkout(&self, checkout: Checkout<'_>) -> Result<String> {
        let settings = self.settings()?;
        // Whop finds the variant with these terms, or makes it.
        let mut variant = json!({
            "product_id": settings.product,
            "currency": "usd",
            "title": checkout.title,
            "visibility": "hidden",
            "unlimited_stock": true,
        });
        let terms = match checkout.price.interval {
            Interval::Month => json!({ "billing_type": "renewal", "billing_period": 30, "renewal_price": dollars(checkout.amount_cents) }),
            Interval::Year => json!({ "billing_type": "renewal", "billing_period": 365, "renewal_price": dollars(checkout.amount_cents) }),
            Interval::Once => json!({ "billing_type": "one_time", "initial_price": dollars(checkout.amount_cents) }),
        };
        if let (Some(variant), Value::Object(terms)) = (variant.as_object_mut(), terms) {
            variant.extend(terms);
        }
        let body = json!({
            "account_id": settings.account,
            "variant": variant,
            "metadata": { "user_id": checkout.user.to_string(), "price_id": checkout.price.id },
            "redirect_url": checkout.return_url,
        });
        let created = Whop::ok(self.send(reqwest::Method::POST, "/checkout_configurations", Some(body)).await?).await?;
        created["purchase_url"]
            .as_str()
            .map(ToOwned::to_owned)
            .context("Whop made a checkout without a URL")
    }

    async fn subscription(&self, membership: &str) -> Result<Option<Subscription>> {
        let response = self.send(reqwest::Method::GET, &format!("/memberships/{membership}"), None).await?;
        // Whop's own test events are about memberships that don't exist.
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let membership: Membership = serde_json::from_value(Whop::ok(response).await?).context("Whop's membership is malformed")?;
        // The account may sell other things.
        if membership.product_id != self.settings()?.product {
            return Ok(None);
        }
        let metadata = |name: &str| membership.metadata.as_ref()?.get(name)?.as_str().map(ToOwned::to_owned);
        let (Some(user), Some(price)) = (metadata("user_id").and_then(|id| Uuid::parse_str(&id).ok()), metadata("price_id")) else {
            tracing::error!(membership = membership.id, "someone paid, but not through our checkout");
            return Ok(None);
        };
        Ok(Some(Subscription {
            user: UserId::from_uuid(user),
            price,
            status: membership.status,
            amount_cents: membership.renewal_price.as_ref().and_then(|price| cents(&price.amount)),
            current_period_end: membership.current_period_end,
            cancel_at_period_end: membership.cancel_at_period_end,
            manage_url: membership.manage_url,
            created_at: membership.created_at,
            updated_at: membership.updated_at,
            membership: membership.id,
        }))
    }

    async fn set_renewal(&self, membership: &str, renew: bool) -> Result<()> {
        let body = json!({ "cancel_at_period_end": !renew });
        Whop::ok(
            self.send(reqwest::Method::PATCH, &format!("/memberships/{membership}"), Some(body))
                .await?,
        )
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_signatures_as_whop_makes_them() {
        // The example from Whop's webhook docs.
        let secret = "ws_0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let (id, at) = ("msg_bQPHmO2eBnHYtWWuxAN9K3Xd", "1786381404");
        let body = br#"{"id":"msg_bQPHmO2eBnHYtWWuxAN9K3Xd","type":"payment.succeeded","api_version":"v1"}"#;
        let signature = "v1,046B11XXOpx7zrQSTM+XYW8FwYZ+NqHCuvMDAF5Wr/A=";
        assert!(signed_by(secret, id, at, signature, body));
        assert!(signed_by(secret, id, at, &format!("v1,AAAA {signature}"), body));
        assert!(!signed_by(secret, id, "1786381405", signature, body));
        assert!(!signed_by("ws_other", id, at, signature, body));
        assert!(!signed_by(secret, id, at, "", body));
    }

    #[test]
    fn reads_amounts() {
        assert_eq!(cents("5.00"), Some(500));
        assert_eq!(cents("4.5"), Some(450));
        assert_eq!(cents("48"), Some(4800));
        assert_eq!(cents("free"), None);
    }
}
