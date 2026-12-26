use std::collections::BTreeSet;
use std::future::Future;

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use super::domain::invalid;
pub use super::domain::{Discount, FREE, Grant, Interval, Invalid, Plan, Price, Subscription, best};
use crate::kernel::UserId;

/// Every plan, price and discount that hasn't ended.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub plans: Vec<Plan>,
    pub prices: Vec<Price>,
    pub discounts: Vec<Discount>,
}

impl Catalog {
    fn plan(&self, id: &str) -> Option<&Plan> {
        self.plans.iter().find(|plan| plan.id == id)
    }

    fn price(&self, id: &str) -> Option<&Price> {
        self.prices.iter().find(|price| price.id == id)
    }
}

pub trait BillingStore: Send + Sync + 'static {
    fn catalog(&self, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<Catalog>> + Send;
    fn save_plan(&self, plan: &Plan) -> impl Future<Output = anyhow::Result<()>> + Send;
    /// False if there's already a price with its id.
    fn add_price(&self, price: &Price) -> impl Future<Output = anyhow::Result<bool>> + Send;
    fn publish_price(&self, id: &str, published: bool) -> impl Future<Output = anyhow::Result<bool>> + Send;
    fn add_discount(&self, discount: &Discount) -> impl Future<Output = anyhow::Result<()>> + Send;
    fn end_discount(&self, id: Uuid, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<bool>> + Send;
    /// Keeps what's stored if it's newer.
    fn save_subscription(&self, subscription: &Subscription) -> impl Future<Output = anyhow::Result<()>> + Send;
    /// Newest first, whatever their status.
    fn subscriptions(&self, users: &[UserId]) -> impl Future<Output = anyhow::Result<Vec<Subscription>>> + Send;
    /// Memberships that give a plan though their period ended before `before`.
    fn overdue(&self, before: DateTime<Utc>) -> impl Future<Output = anyhow::Result<Vec<String>>> + Send;
    fn user_exists(&self, user: UserId) -> impl Future<Output = anyhow::Result<bool>> + Send;
    fn add_grant(&self, grant: &Grant) -> impl Future<Output = anyhow::Result<()>> + Send;
    fn revoke_grant(&self, id: Uuid, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<bool>> + Send;
    /// Grants in force: these people's, or everyone's.
    fn grants(&self, users: Option<&[UserId]>, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<Vec<Grant>>> + Send;
    fn is_admin(&self, user: UserId) -> impl Future<Output = anyhow::Result<bool>> + Send;
}

/// What a checkout sells.
pub struct Checkout<'a> {
    pub user: UserId,
    pub price: &'a Price,
    pub title: String,
    pub amount_cents: i32,
    pub return_url: &'a str,
}

/// Whoever takes the money.
pub trait Payments: Send + Sync + 'static {
    /// Whether it's set up at all.
    fn ready(&self) -> bool;
    /// Where to send the buyer.
    fn checkout(&self, checkout: Checkout<'_>) -> impl Future<Output = anyhow::Result<String>> + Send;
    /// The membership as it is now; none if it isn't one of ours.
    fn subscription(&self, membership: &str) -> impl Future<Output = anyhow::Result<Option<Subscription>>> + Send;
    fn set_renewal(&self, membership: &str, renew: bool) -> impl Future<Output = anyhow::Result<()>> + Send;
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Invalid(#[from] Invalid),
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error("{0}")]
    Conflict(String),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

type Result<T, E = Error> = std::result::Result<T, E>;

/// What someone has, and why.
#[derive(Debug, Clone)]
pub struct Standing {
    pub plan: Plan,
    /// Everything their plans unlock together.
    pub entitlements: BTreeSet<String>,
    /// The one they pay for, if any.
    pub subscription: Option<(Subscription, Interval)>,
    pub grant: Option<Grant>,
}

pub struct Billing<S, P> {
    store: S,
    payments: P,
    /// Where Whop sends people back to: the account page.
    return_url: String,
}

impl<S: BillingStore, P: Payments> Billing<S, P> {
    pub const SWEEP_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60 * 60);

    pub fn new(store: S, payments: P, sso_url: &str) -> Self {
        Self {
            store,
            payments,
            return_url: format!("{}/plan?paid=1", sso_url.trim_end_matches('/')),
        }
    }

    /// What's for sale.
    pub async fn on_sale(&self, now: DateTime<Utc>) -> Result<Catalog> {
        let mut catalog = self.store.catalog(now).await?;
        catalog.plans.retain(|plan| plan.published);
        let Catalog { plans, prices, discounts } = &mut catalog;
        prices.retain(|price| price.published && plans.iter().any(|plan| plan.id == price.plan));
        discounts.retain(|discount| discount.runs(now) && prices.iter().any(|price| price.id == discount.price));
        Ok(catalog)
    }

    /// What each of these people has, in the same order.
    pub async fn standings(&self, users: &[UserId], now: DateTime<Utc>) -> Result<Vec<Standing>> {
        let catalog = self.store.catalog(now).await?;
        let subscriptions = self.store.subscriptions(users).await?;
        let grants = self.store.grants(Some(users), now).await?;
        let free = catalog.plan(FREE).ok_or_else(|| anyhow::anyhow!("there's no plan called {FREE}"))?;
        Ok(users
            .iter()
            .map(|user| {
                let rank = |plan: &str| catalog.plan(plan).map(|plan| plan.position);
                let subscription = subscriptions
                    .iter()
                    .filter(|subscription| subscription.user == *user && subscription.is_live())
                    .filter_map(|subscription| Some((subscription, catalog.price(&subscription.price)?)))
                    .max_by_key(|(_, price)| rank(&price.plan));
                let grant = grants
                    .iter()
                    .filter(|grant| grant.user == *user)
                    // Of equals, the one that lasts longest.
                    .max_by_key(|grant| (rank(&grant.plan), grant.expires_at.is_none(), grant.expires_at));
                let held: Vec<&Plan> = [
                    Some(FREE),
                    subscription.map(|(_, price)| price.plan.as_str()),
                    grant.map(|grant| grant.plan.as_str()),
                ]
                .into_iter()
                .flatten()
                .filter_map(|id| catalog.plan(id))
                .collect();
                Standing {
                    plan: (*held.iter().max_by_key(|plan| plan.position).unwrap_or(&free)).clone(),
                    entitlements: held.iter().flat_map(|plan| plan.entitlements.iter().cloned()).collect(),
                    subscription: subscription.map(|(subscription, price)| (subscription.clone(), price.interval)),
                    grant: grant.cloned(),
                }
            })
            .collect())
    }

    pub async fn standing(&self, user: UserId, now: DateTime<Utc>) -> Result<Standing> {
        let mut standings = self.standings(&[user], now).await?;
        Ok(standings.remove(0))
    }

    /// Where the buyer pays for `price`, at today's price.
    pub async fn checkout(&self, user: UserId, price: &str, now: DateTime<Utc>) -> Result<String> {
        let catalog = self.on_sale(now).await?;
        let price = catalog.price(price).ok_or(Error::NotFound("price"))?;
        let plan = catalog.plan(&price.plan).ok_or(Error::NotFound("plan"))?;
        let standing = self.standing(user, now).await?;
        if standing.subscription.is_some() {
            return Err(Error::Conflict("you already have a subscription".into()));
        }
        // A grant that runs out can be followed by paying; one for life never needs to be.
        if standing.grant.is_some_and(|grant| grant.expires_at.is_none()) && standing.plan.position >= plan.position {
            return Err(Error::Conflict(format!("you already have {} for life", standing.plan.name)));
        }
        if !self.payments.ready() {
            return Err(Error::Conflict("payments aren't open yet".into()));
        }
        let amount_cents =
            best(&catalog.discounts, &price.id, now).map_or(price.amount_cents, |discount| discount.apply(price.amount_cents));
        let checkout = Checkout {
            user,
            price,
            title: format!("Overbuilt {}", plan.name),
            amount_cents,
            return_url: &self.return_url,
        };
        Ok(self.payments.checkout(checkout).await?)
    }

    /// Cancels at the end of what's paid for, or takes that back.
    pub async fn set_renewal(&self, user: UserId, renew: bool, now: DateTime<Utc>) -> Result<Standing> {
        let (subscription, interval) = self
            .standing(user, now)
            .await?
            .subscription
            .ok_or(Error::NotFound("subscription"))?;
        if interval == Interval::Once {
            return Err(Error::Conflict("this was paid once, so there's nothing to renew".into()));
        }
        self.payments.set_renewal(&subscription.membership, renew).await?;
        self.refresh(&subscription.membership).await?;
        self.standing(user, now).await
    }

    /// Stores a membership as Whop has it now. News about one only ever leads
    /// here, so repeated and out-of-order news does no harm.
    pub async fn refresh(&self, membership: &str) -> Result<()> {
        let Some(subscription) = self.payments.subscription(membership).await? else {
            return Ok(());
        };
        let catalog = self.store.catalog(Utc::now()).await?;
        if catalog.price(&subscription.price).is_none() || !self.store.user_exists(subscription.user).await? {
            tracing::error!(
                membership,
                price = subscription.price,
                "someone paid, but for no price or person we know"
            );
            return Ok(());
        }
        Ok(self.store.save_subscription(&subscription).await?)
    }

    /// Asks again about memberships that should have renewed or ended by now,
    /// in case the news of it never came.
    pub async fn sweep(&self, now: DateTime<Utc>) -> Result<()> {
        if !self.payments.ready() {
            return Ok(());
        }
        for membership in self.store.overdue(now - Duration::hours(1)).await? {
            if let Err(error) = self.refresh(&membership).await {
                tracing::warn!(%error, membership, "couldn't check a membership");
            }
        }
        Ok(())
    }

    pub async fn is_admin(&self, user: UserId) -> Result<bool> {
        Ok(self.store.is_admin(user).await?)
    }

    // The rest is for admins; the interface checks.

    pub async fn catalog(&self, now: DateTime<Utc>) -> Result<Catalog> {
        Ok(self.store.catalog(now).await?)
    }

    pub async fn save_plan(&self, plan: Plan) -> Result<()> {
        plan.check()?;
        Ok(self.store.save_plan(&plan).await?)
    }

    pub async fn add_price(&self, price: Price, now: DateTime<Utc>) -> Result<()> {
        price.check()?;
        if price.plan == FREE {
            return Err(invalid("the free plan has no price").into());
        }
        if self.store.catalog(now).await?.plan(&price.plan).is_none() {
            return Err(Error::NotFound("plan"));
        }
        if !self.store.add_price(&price).await? {
            return Err(Error::Conflict("there's already a price with that id".into()));
        }
        Ok(())
    }

    pub async fn publish_price(&self, id: &str, published: bool) -> Result<()> {
        found(self.store.publish_price(id, published).await?, "price")
    }

    pub async fn add_discount(&self, discount: Discount, now: DateTime<Utc>) -> Result<()> {
        discount.check()?;
        if self.store.catalog(now).await?.price(&discount.price).is_none() {
            return Err(Error::NotFound("price"));
        }
        Ok(self.store.add_discount(&discount).await?)
    }

    pub async fn end_discount(&self, id: Uuid, now: DateTime<Utc>) -> Result<()> {
        found(self.store.end_discount(id, now).await?, "discount")
    }

    pub async fn grants(&self, now: DateTime<Utc>) -> Result<Vec<Grant>> {
        Ok(self.store.grants(None, now).await?)
    }

    /// Gives someone a plan, until `expires_at` or for life.
    pub async fn grant(
        &self,
        by: UserId,
        user: UserId,
        plan: &str,
        note: &str,
        expires_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Result<()> {
        if expires_at.is_some_and(|at| at <= now) {
            return Err(invalid("that date has passed").into());
        }
        if note.chars().count() > 200 {
            return Err(invalid("a note is at most 200 characters").into());
        }
        let plan = match self.store.catalog(now).await?.plan(plan) {
            Some(plan) if plan.id != FREE => plan.clone(),
            Some(_) => return Err(invalid("everyone has the free plan already").into()),
            None => return Err(Error::NotFound("plan")),
        };
        // Nobody should keep paying for what they now have for life. Done first:
        // if it fails, they're still charged but nothing says otherwise.
        let standing = self.standing(user, now).await?;
        if let Some((subscription, interval)) = standing.subscription
            && expires_at.is_none()
            && interval != Interval::Once
            && !subscription.cancel_at_period_end
        {
            self.set_renewal(user, false, now).await?;
        }
        let grant = Grant {
            id: Uuid::now_v7(),
            user,
            plan: plan.id,
            note: note.trim().to_owned(),
            granted_by: by,
            granted_at: now,
            expires_at,
        };
        Ok(self.store.add_grant(&grant).await?)
    }

    pub async fn revoke_grant(&self, id: Uuid, now: DateTime<Utc>) -> Result<()> {
        found(self.store.revoke_grant(id, now).await?, "grant")
    }
}

fn found(found: bool, what: &'static str) -> Result<()> {
    if found { Ok(()) } else { Err(Error::NotFound(what)) }
}
