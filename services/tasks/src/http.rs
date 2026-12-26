//! What every context's HTTP interface shares: turning a request's credential
//! into an [`Actor`], mapping errors onto the generated error types, and
//! converting common values.

use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use contracts::tasks::v1::types::Person as PersonDto;
use kit::auth::{CredentialKind, Principal, Scope};

use crate::App;
use crate::contexts::people::application::{Person, Step};
use crate::kernel::{Actor, ClaimId, Error, Grant, Permission, ProjectId, Result, UserId, invalid};

/// Carries the claim an app holds on the task it's changing.
pub const CLAIM_HEADER: &str = "overbuilt-claim";

impl App {
    /// Who the request is from, and what their credential lets them do.
    pub async fn actor(&self, headers: &axum::http::HeaderMap) -> Result<Actor> {
        let principal = self.auth.authenticate(headers).await?.ok_or(Error::Unauthenticated)?;
        let claim = headers
            .get(CLAIM_HEADER)
            .map(|value| claim_id(value.to_str().unwrap_or_default()))
            .transpose()?;
        let actor = actor(&principal).holding(claim);
        self.people.remember(&actor).await?;
        self.people.reached(&actor, Step::Connected).await?;
        Ok(actor)
    }
}

pub fn actor(principal: &Principal) -> Actor {
    Actor::new(
        UserId::from_uuid(principal.user_id),
        principal.email.clone(),
        principal.email_verified,
        if principal.display_name.is_empty() {
            principal.email.clone()
        } else {
            principal.display_name.clone()
        },
        |permission: Permission| match principal.scope(permission.id()) {
            Scope::All => Grant::All,
            Scope::Only(resources) => Grant::Only(
                resources
                    .iter()
                    .filter_map(|resource| resource.strip_prefix("tasks.project:"))
                    .filter_map(ProjectId::parse)
                    .collect(),
            ),
        },
    )
    .through(match principal.kind {
        CredentialKind::Session => None,
        CredentialKind::ApiToken => Some(agent_name(principal.credential_name.as_deref().unwrap_or_default())),
    })
}

/// An app's name for people: without the server it was set up for, which some
/// add ("Claude Code (overbuilt)").
fn agent_name(raw: &str) -> String {
    let name = raw.trim();
    let name = match name.split_once(" (") {
        Some((name, rest)) if rest.ends_with(')') => name.trim(),
        _ => name,
    };
    if name.is_empty() { "An app".to_owned() } else { name.to_owned() }
}

pub fn claim_id(raw: &str) -> Result<ClaimId> {
    ClaimId::parse(raw).ok_or_else(|| invalid("that isn't a claim id: use the one claiming the task returned"))
}

/// Maps the kernel's errors onto generated error enums, which all have
/// `Unauthorized`, `Forbidden`, `NotFound`, `Conflict`, `InvalidRequest` and `Internal`.
macro_rules! failures {
    ($($error:ident),+ $(,)?) => {$(
        impl From<$crate::kernel::Error> for $error {
            fn from(error: $crate::kernel::Error) -> Self {
                use contracts::tasks::v1::types::{Conflict, Forbidden, NotFound, Unauthorized};
                use $crate::kernel::Error;
                match error {
                    Error::Unauthenticated => Self::Unauthorized(Unauthorized { message: error.to_string() }),
                    Error::Forbidden(message) => Self::Forbidden(Forbidden { message }),
                    Error::NotFound(_) => Self::NotFound(NotFound { message: error.to_string() }),
                    Error::Conflict(message) => Self::Conflict(Conflict { message }),
                    Error::Invalid(message) => Self::InvalidRequest(message),
                    Error::Internal(cause) => Self::Internal($crate::http::log_internal(cause)),
                }
            }
        }
    )+};
}
pub(crate) use failures;

/// Logs the cause of a 500 and returns what the client sees instead.
pub fn log_internal(cause: impl std::fmt::Display) -> String {
    tracing::error!(error = %cause, "request failed");
    "internal server error".to_owned()
}

pub fn timestamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn parse_timestamp(raw: &str, field: &str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw.trim())
        .map(|at| at.with_timezone(&Utc))
        .map_err(|_| invalid(format!("{field} must be a timestamp like 2027-01-31T09:00:00Z")))
}

pub fn parse_date(raw: &str, field: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").map_err(|_| invalid(format!("{field} must be a date like 2027-01-31")))
}

/// An id from a path or body; one that can't be valid is simply not found.
pub fn id<T>(raw: &str, parse: impl Fn(&str) -> Option<T>, what: &'static str) -> Result<T> {
    parse(raw).ok_or(Error::NotFound(what))
}

pub fn person(person: &Person) -> PersonDto {
    PersonDto {
        id: person.id.to_string(),
        display_name: person.display_name.clone(),
        email: person.email.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::agent_name;

    #[test]
    fn apps_are_named_for_people() {
        for (raw, name) in [
            ("Codex", "Codex"),
            ("Claude Code (overbuilt)", "Claude Code"),
            ("  ", "An app"),
            ("(odd)", "(odd)"),
        ] {
            assert_eq!(agent_name(raw), name);
        }
    }
}
