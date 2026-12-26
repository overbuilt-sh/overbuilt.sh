use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::kernel::UserId;

/// The plan everyone has.
pub const FREE: &str = "free";
pub const MIN_CENTS: i32 = 100;
pub const MAX_CENTS: i32 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Invalid(pub String);

pub fn invalid(message: impl Into<String>) -> Invalid {
    Invalid(message.into())
}

/// What someone gets: `entitlements` are the names other services check.
#[derive(Debug, Clone)]
pub struct Plan {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub highlights: Vec<String>,
    pub entitlements: Vec<String>,
    /// Order on the pricing page; a higher plan includes more.
    pub position: i32,
    pub published: bool,
}

impl Plan {
    pub fn check(&self) -> Result<(), Invalid> {
        check_id(&self.id)?;
        check_text("name", &self.name, 40)?;
        check_text("tagline", &self.tagline, 200)?;
        if self.highlights.len() > 20 {
            return Err(invalid("a plan has at most 20 highlights"));
        }
        for highlight in &self.highlights {
            check_text("highlight", highlight, 120)?;
        }
        for entitlement in &self.entitlements {
            check_id(entitlement)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interval {
    Month,
    Year,
    /// Paid once, kept for good.
    Once,
}

impl Interval {
    pub fn parse(raw: &str) -> Result<Self, Invalid> {
        match raw {
            "month" => Ok(Self::Month),
            "year" => Ok(Self::Year),
            "once" => Ok(Self::Once),
            _ => Err(invalid("interval is month, year or once")),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Month => "month",
            Self::Year => "year",
            Self::Once => "once",
        }
    }
}

/// One way to pay for a plan, in US dollars.
#[derive(Debug, Clone)]
pub struct Price {
    pub id: String,
    pub plan: String,
    pub amount_cents: i32,
    pub interval: Interval,
    pub published: bool,
}

impl Price {
    pub fn check(&self) -> Result<(), Invalid> {
        check_id(&self.id)?;
        if !(MIN_CENTS..=MAX_CENTS).contains(&self.amount_cents) {
            return Err(invalid("a price is between $1 and $10,000"));
        }
        Ok(())
    }
}

/// While it runs, new subscribers pay less, for as long as they stay.
#[derive(Debug, Clone)]
pub struct Discount {
    pub id: Uuid,
    pub price: String,
    pub percent_off: i32,
    pub label: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
}

impl Discount {
    pub fn check(&self) -> Result<(), Invalid> {
        if !(1..=95).contains(&self.percent_off) {
            return Err(invalid("a discount is between 1% and 95%"));
        }
        if self.ends_at.is_some_and(|end| end <= self.starts_at) {
            return Err(invalid("a discount ends after it starts"));
        }
        check_text("label", &self.label, 60)
    }

    pub fn runs(&self, now: DateTime<Utc>) -> bool {
        self.starts_at <= now && self.ends_at.is_none_or(|end| end > now)
    }

    /// To the nearest cent, and never less than can be charged.
    pub fn apply(&self, amount_cents: i32) -> i32 {
        let left = (i64::from(amount_cents) * i64::from(100 - self.percent_off) + 50) / 100;
        i32::try_from(left).unwrap_or(amount_cents).max(MIN_CENTS)
    }
}

/// The best discount running on a price.
pub fn best<'a>(discounts: &'a [Discount], price: &str, now: DateTime<Utc>) -> Option<&'a Discount> {
    discounts
        .iter()
        .filter(|discount| discount.price == price && discount.runs(now))
        .max_by_key(|discount| discount.percent_off)
}

/// A paid plan, as Whop last described it.
#[derive(Debug, Clone)]
pub struct Subscription {
    pub membership: String,
    pub user: UserId,
    pub price: String,
    pub status: String,
    /// What each renewal costs them.
    pub amount_cents: Option<i32>,
    pub current_period_end: Option<DateTime<Utc>>,
    pub cancel_at_period_end: bool,
    /// Where they change their card and see receipts.
    pub manage_url: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Subscription {
    /// Whether it gives the plan. A failed renewal doesn't take it away while
    /// Whop is still retrying; `completed` is a price paid once.
    pub fn is_live(&self) -> bool {
        matches!(self.status.as_str(), "active" | "trialing" | "past_due" | "completed")
    }
}

/// A plan someone has without paying.
#[derive(Debug, Clone)]
pub struct Grant {
    pub id: Uuid,
    pub user: UserId,
    pub plan: String,
    pub note: String,
    pub granted_by: UserId,
    pub granted_at: DateTime<Utc>,
    /// None is for life.
    pub expires_at: Option<DateTime<Utc>>,
}

fn check_id(id: &str) -> Result<(), Invalid> {
    let good = (2..=40).contains(&id.len())
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !id.starts_with('_');
    if good {
        Ok(())
    } else {
        Err(invalid("ids are 2 to 40 lower-case letters, digits and underscores"))
    }
}

fn check_text(what: &str, text: &str, max: usize) -> Result<(), Invalid> {
    if text.trim().is_empty() || text.chars().count() > max {
        return Err(invalid(format!("a {what} is 1 to {max} characters")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;

    fn discount(percent_off: i32, starts_in: i64, ends_in: Option<i64>) -> Discount {
        let now = Utc::now();
        Discount {
            id: Uuid::nil(),
            price: "pro_monthly".into(),
            percent_off,
            label: "Launch".into(),
            starts_at: now + Duration::hours(starts_in),
            ends_at: ends_in.map(|hours| now + Duration::hours(hours)),
        }
    }

    #[test]
    fn discounts_round_to_the_cent_and_stay_chargeable() {
        assert_eq!(discount(50, 0, None).apply(500), 250);
        assert_eq!(discount(33, 0, None).apply(500), 335);
        assert_eq!(discount(95, 0, None).apply(500), MIN_CENTS);
    }

    #[test]
    fn the_best_running_discount_wins() {
        let all = [
            discount(20, -1, None),
            discount(40, -1, Some(1)),
            discount(60, 1, None),
            discount(80, -3, Some(-1)),
        ];
        assert_eq!(best(&all, "pro_monthly", Utc::now()).unwrap().percent_off, 40);
        assert!(best(&all, "pro_yearly", Utc::now()).is_none());
    }
}
