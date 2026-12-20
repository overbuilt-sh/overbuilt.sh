//! API tokens, scoped like Cloudflare's: a token holds policies, each granting
//! permissions on all resources or on listed ones.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::kernel::UserId;
use crate::kernel::secret::{self, SecretHash};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TokenError {
    #[error("{0}")]
    Invalid(String),
}

fn invalid(message: impl Into<String>) -> TokenError {
    TokenError::Invalid(message.into())
}

/// Something a token can be allowed to do. Ids are `<service>.<resource>.<action>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionDef {
    pub id: &'static str,
    pub service: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

/// Every permission there is. A service adds its own here when it starts
/// checking them.
pub const CATALOG: &[PermissionDef] = &[
    PermissionDef {
        id: "identity.profile.read",
        service: "identity",
        name: "Profile: read",
        description: "See your name and email.",
    },
    PermissionDef {
        id: "tasks.projects.read",
        service: "tasks",
        name: "Projects: read",
        description: "See projects and who's in them.",
    },
    PermissionDef {
        id: "tasks.projects.edit",
        service: "tasks",
        name: "Projects: edit",
        description: "Create, rename, archive and share projects.",
    },
    PermissionDef {
        id: "tasks.tasks.read",
        service: "tasks",
        name: "Tasks: read",
        description: "See tasks, subtasks, tags and links.",
    },
    PermissionDef {
        id: "tasks.tasks.edit",
        service: "tasks",
        name: "Tasks: edit",
        description: "Create, change, complete and delete tasks.",
    },
    PermissionDef {
        id: "tasks.comments.read",
        service: "tasks",
        name: "Comments: read",
        description: "See comments and activity.",
    },
    PermissionDef {
        id: "tasks.comments.edit",
        service: "tasks",
        name: "Comments: edit",
        description: "Comment on tasks.",
    },
];

/// What a policy applies to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resources {
    All,
    /// Ids such as `tasks.project:0193...`.
    Only(Vec<String>),
}

impl Resources {
    pub const ALL: &'static str = "*";

    pub fn parse(raw: &[String]) -> Result<Self, TokenError> {
        if raw.is_empty() {
            return Err(invalid("a policy needs at least one resource, or \"*\" for all"));
        }
        if raw.iter().any(|resource| resource == Self::ALL) {
            return if raw.len() == 1 {
                Ok(Self::All)
            } else {
                Err(invalid("\"*\" means every resource, so it must be the only one"))
            };
        }
        let mut ids = Vec::with_capacity(raw.len());
        for resource in raw {
            if !valid_resource_id(resource) {
                return Err(invalid(format!("{resource:?} isn't a resource id like \"tasks.project:<id>\"")));
            }
            if !ids.contains(resource) {
                ids.push(resource.clone());
            }
        }
        Ok(Self::Only(ids))
    }

    pub fn to_strings(&self) -> Vec<String> {
        match self {
            Self::All => vec![Self::ALL.to_owned()],
            Self::Only(ids) => ids.clone(),
        }
    }
}

/// `<service>.<type>:<id>`, lower-case names and a plain id.
fn valid_resource_id(raw: &str) -> bool {
    let Some((kind, id)) = raw.split_once(':') else {
        return false;
    };
    let Some((service, resource_type)) = kind.split_once('.') else {
        return false;
    };
    let name = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    raw.len() <= 200
        && name(service)
        && name(resource_type)
        && !id.is_empty()
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    pub permissions: Vec<String>,
    pub resources: Resources,
}

impl Policy {
    pub fn new(permissions: &[String], resources: &[String]) -> Result<Self, TokenError> {
        if permissions.is_empty() {
            return Err(invalid("a policy needs at least one permission"));
        }
        let mut granted = Vec::with_capacity(permissions.len());
        for permission in permissions {
            if !CATALOG.iter().any(|def| def.id == permission) {
                return Err(invalid(format!("there's no permission called {permission:?}")));
            }
            if !granted.contains(permission) {
                granted.push(permission.clone());
            }
        }
        Ok(Self {
            permissions: granted,
            resources: Resources::parse(resources)?,
        })
    }

    /// Whether this policy grants `permission` on `resource`.
    pub fn allows(&self, permission: &str, resource: &str) -> bool {
        self.permissions.iter().any(|granted| granted == permission)
            && match &self.resources {
                Resources::All => true,
                Resources::Only(ids) => ids.iter().any(|id| id == resource),
            }
    }
}

#[derive(Debug, Clone)]
pub struct ApiToken {
    pub id: Uuid,
    pub user_id: UserId,
    pub name: String,
    pub prefix: String,
    pub token_hash: SecretHash,
    pub policies: Vec<Policy>,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    /// Set when an app holds it through OAuth; such tokens come and go with the
    /// app's grant and aren't listed among the user's own.
    pub grant_id: Option<Uuid>,
}

impl ApiToken {
    pub const NAME_MAX_CHARS: usize = 80;
    pub const MAX_POLICIES: usize = 20;
    /// How much of the secret is kept in the clear to recognize it by.
    const PREFIX_CHARS: usize = 12;

    /// A new token and its secret, which is shown to the user once.
    pub fn issue(
        user_id: UserId,
        name: &str,
        policies: Vec<Policy>,
        expires_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Result<(Self, String), TokenError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > Self::NAME_MAX_CHARS {
            return Err(invalid(format!("a token name is 1 to {} characters", Self::NAME_MAX_CHARS)));
        }
        if policies.is_empty() || policies.len() > Self::MAX_POLICIES {
            return Err(invalid(format!("a token has 1 to {} policies", Self::MAX_POLICIES)));
        }
        if expires_at.is_some_and(|expiry| expiry <= now) {
            return Err(invalid("the expiry must be in the future"));
        }
        let secret = secret::token(secret::API_TOKEN_PREFIX);
        let token = Self {
            id: Uuid::now_v7(),
            user_id,
            name: name.to_owned(),
            prefix: secret.chars().take(Self::PREFIX_CHARS).collect(),
            token_hash: SecretHash::of(&secret),
            policies,
            created_at: now,
            expires_at,
            last_used_at: None,
            revoked_at: None,
            grant_id: None,
        };
        Ok((token, secret))
    }

    /// A short-lived token for an app the user connected with OAuth.
    pub fn issue_for_grant(
        user_id: UserId,
        app_name: &str,
        policies: Vec<Policy>,
        grant_id: Uuid,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<(Self, String), TokenError> {
        let name: String = app_name.trim().chars().take(Self::NAME_MAX_CHARS).collect();
        let name = if name.is_empty() { "OAuth app".to_owned() } else { name };
        let (mut token, secret) = Self::issue(user_id, &name, policies, Some(expires_at), now)?;
        token.grant_id = Some(grant_id);
        Ok((token, secret))
    }

    pub fn is_active(&self, now: DateTime<Utc>) -> bool {
        self.revoked_at.is_none() && self.expires_at.is_none_or(|expiry| now < expiry)
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn policies_name_real_permissions_and_resources() {
        assert!(Policy::new(&strings(&["tasks.tasks.read"]), &strings(&["*"])).is_ok());
        assert!(Policy::new(&strings(&["tasks.tasks.fly"]), &strings(&["*"])).is_err());
        assert!(Policy::new(&strings(&[]), &strings(&["*"])).is_err());
        assert!(Policy::new(&strings(&["tasks.tasks.read"]), &strings(&["*", "tasks.project:abc"])).is_err());
        assert!(Policy::new(&strings(&["tasks.tasks.read"]), &strings(&["project abc"])).is_err());
        assert!(Policy::new(&strings(&["tasks.tasks.read"]), &strings(&["tasks.project:0193-ab_c"])).is_ok());
    }

    #[test]
    fn a_policy_allows_only_its_permissions_on_its_resources() {
        let policy = Policy::new(&strings(&["tasks.tasks.read", "tasks.tasks.read"]), &strings(&["tasks.project:a"])).unwrap();
        assert_eq!(policy.permissions.len(), 1);
        assert!(policy.allows("tasks.tasks.read", "tasks.project:a"));
        assert!(!policy.allows("tasks.tasks.read", "tasks.project:b"));
        assert!(!policy.allows("tasks.tasks.edit", "tasks.project:a"));
        let everything = Policy::new(&strings(&["tasks.tasks.edit"]), &strings(&["*"])).unwrap();
        assert!(everything.allows("tasks.tasks.edit", "tasks.project:anything"));
    }

    #[test]
    fn tokens_are_named_scoped_and_expire_in_the_future() {
        let now = Utc::now();
        let policy = Policy::new(&strings(&["tasks.tasks.read"]), &strings(&["*"])).unwrap();
        let (token, secret) = ApiToken::issue(UserId::generate(), " CI ", vec![policy.clone()], None, now).unwrap();
        assert_eq!(token.name, "CI");
        assert!(secret.starts_with("obt_") && secret.starts_with(&token.prefix) && token.token_hash.matches(&secret));
        assert!(ApiToken::issue(UserId::generate(), "", vec![policy.clone()], None, now).is_err());
        assert!(ApiToken::issue(UserId::generate(), "CI", vec![], None, now).is_err());
        assert!(ApiToken::issue(UserId::generate(), "CI", vec![policy.clone()], Some(now - Duration::hours(1)), now).is_err());
        let (expiring, _) = ApiToken::issue(UserId::generate(), "CI", vec![policy], Some(now + Duration::hours(1)), now).unwrap();
        assert!(expiring.is_active(now) && !expiring.is_active(now + Duration::hours(2)));
    }
}
