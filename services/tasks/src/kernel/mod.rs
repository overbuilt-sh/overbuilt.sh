//! The shared kernel: ids, who is acting and what they may do, and the errors
//! every context answers with. Pure, like a domain.

use std::fmt;

use uuid::Uuid;

macro_rules! id {
    ($($name:ident),+ $(,)?) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(Uuid);

        #[allow(dead_code)]
        impl $name {
            pub fn generate() -> Self {
                Self(Uuid::now_v7())
            }

            pub fn from_uuid(id: Uuid) -> Self {
                Self(id)
            }

            pub fn parse(raw: &str) -> Option<Self> {
                Uuid::parse_str(raw.trim()).ok().map(Self)
            }

            pub fn as_uuid(self) -> Uuid {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(formatter)
            }
        }
    )+};
}

id!(
    UserId,
    ProjectId,
    WorkspaceId,
    TaskId,
    CommentId,
    InvitationId,
    NotificationId,
    UploadId,
    ClaimId
);

/// What an API token can be allowed to do in tasks. Sessions may do all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    ProjectsRead,
    ProjectsEdit,
    TasksRead,
    TasksEdit,
    CommentsRead,
    CommentsEdit,
}

impl Permission {
    pub const ALL: [Self; 6] = [
        Self::ProjectsRead,
        Self::ProjectsEdit,
        Self::TasksRead,
        Self::TasksEdit,
        Self::CommentsRead,
        Self::CommentsEdit,
    ];

    /// The id identity's permission catalog knows it by.
    pub fn id(self) -> &'static str {
        match self {
            Self::ProjectsRead => "tasks.projects.read",
            Self::ProjectsEdit => "tasks.projects.edit",
            Self::TasksRead => "tasks.tasks.read",
            Self::TasksEdit => "tasks.tasks.edit",
            Self::CommentsRead => "tasks.comments.read",
            Self::CommentsEdit => "tasks.comments.edit",
        }
    }
}

/// The projects a permission is granted on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grant {
    All,
    Only(Vec<ProjectId>),
}

impl Grant {
    pub fn includes(&self, project: ProjectId) -> bool {
        match self {
            Self::All => true,
            Self::Only(projects) => projects.contains(&project),
        }
    }
}

/// Who is acting, and what their credential lets them do.
#[derive(Debug, Clone)]
pub struct Actor {
    pub user: UserId,
    pub email: String,
    pub email_verified: bool,
    pub display_name: String,
    /// The app acting for them, by name; none when they're here themselves.
    pub agent: Option<String>,
    /// The claim on a task the app says it holds.
    pub claim: Option<ClaimId>,
    grants: Vec<(Permission, Grant)>,
}

impl Actor {
    /// `grant` says what each permission covers: `Grant::All` for a session.
    pub fn new(user: UserId, email: String, email_verified: bool, display_name: String, grant: impl Fn(Permission) -> Grant) -> Self {
        let grants = Permission::ALL
            .into_iter()
            .map(|permission| (permission, grant(permission)))
            .collect();
        Self {
            user,
            email,
            email_verified,
            display_name,
            agent: None,
            claim: None,
            grants,
        }
    }

    /// Acting through an app, rather than in person.
    pub fn through(mut self, agent: Option<String>) -> Self {
        self.agent = agent;
        self
    }

    pub fn holding(mut self, claim: Option<ClaimId>) -> Self {
        self.claim = claim;
        self
    }

    pub fn grant(&self, permission: Permission) -> &Grant {
        static NOTHING: Grant = Grant::Only(Vec::new());
        self.grants
            .iter()
            .find(|(granted, _)| *granted == permission)
            .map_or(&NOTHING, |(_, grant)| grant)
    }

    pub fn may(&self, permission: Permission, project: ProjectId) -> bool {
        self.grant(permission).includes(project)
    }

    pub fn may_everywhere(&self, permission: Permission) -> bool {
        *self.grant(permission) == Grant::All
    }

    /// Ok when the credential grants `permission` on `project`.
    pub fn require(&self, permission: Permission, project: ProjectId) -> Result<()> {
        if self.may(permission, project) {
            Ok(())
        } else {
            Err(Error::Forbidden(format!("this token doesn't grant {}", permission.id())))
        }
    }

    /// Ok when the credential grants `permission` on every project, as creating
    /// one needs: a token limited to some projects can't make new ones.
    pub fn require_everywhere(&self, permission: Permission) -> Result<()> {
        if self.may_everywhere(permission) {
            Ok(())
        } else {
            Err(Error::Forbidden(format!("this needs {} on every project", permission.id())))
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// No valid credential.
    #[error("sign in first")]
    Unauthenticated,
    /// No such thing, or not one the actor may see.
    #[error("{0} not found")]
    NotFound(&'static str),
    /// The actor can see it, but their credential or role doesn't allow this.
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    Invalid(String),
    /// Someone else has the task.
    #[error("{0}")]
    Conflict(String),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

pub fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grants_limit_what_an_actor_may_do() {
        let (a, b) = (ProjectId::generate(), ProjectId::generate());
        let actor = Actor::new(
            UserId::generate(),
            "ada@example.com".into(),
            true,
            "Ada".into(),
            |permission| match permission {
                Permission::TasksRead => Grant::All,
                Permission::TasksEdit => Grant::Only(vec![a]),
                _ => Grant::Only(vec![]),
            },
        );
        assert!(actor.may(Permission::TasksRead, b));
        assert!(actor.may(Permission::TasksEdit, a) && !actor.may(Permission::TasksEdit, b));
        assert!(actor.require(Permission::CommentsRead, a).is_err());
        assert!(actor.require_everywhere(Permission::TasksRead).is_ok());
        assert!(actor.require_everywhere(Permission::TasksEdit).is_err());
    }

    #[test]
    fn ids_parse_and_print() {
        let id = TaskId::generate();
        assert_eq!(TaskId::parse(&id.to_string()), Some(id));
        assert_eq!(TaskId::parse("nope"), None);
    }
}
