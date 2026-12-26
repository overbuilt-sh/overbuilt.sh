use chrono::{DateTime, Duration, Utc};

use crate::kernel::{InvitationId, ProjectId, Result, UserId, WorkspaceId, invalid};

/// A project's color: one of the palette's, or any other as `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Gray,
    Red,
    Orange,
    Amber,
    Green,
    Teal,
    Blue,
    Indigo,
    Violet,
    Pink,
    Custom([u8; 3]),
}

impl Color {
    pub const PALETTE: [Self; 10] = [
        Self::Gray,
        Self::Red,
        Self::Orange,
        Self::Amber,
        Self::Green,
        Self::Teal,
        Self::Blue,
        Self::Indigo,
        Self::Violet,
        Self::Pink,
    ];

    /// The palette name, or `#rrggbb` (lower case) for a custom color.
    pub fn name(self) -> String {
        match self {
            Self::Gray => "gray".into(),
            Self::Red => "red".into(),
            Self::Orange => "orange".into(),
            Self::Amber => "amber".into(),
            Self::Green => "green".into(),
            Self::Teal => "teal".into(),
            Self::Blue => "blue".into(),
            Self::Indigo => "indigo".into(),
            Self::Violet => "violet".into(),
            Self::Pink => "pink".into(),
            Self::Custom([r, g, b]) => format!("#{r:02x}{g:02x}{b:02x}"),
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        let raw = raw.trim();
        if let Some(found) = Self::PALETTE.into_iter().find(|color| color.name() == raw) {
            return Ok(found);
        }
        let hex = raw
            .strip_prefix('#')
            .filter(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()));
        match hex.and_then(|hex| u32::from_str_radix(hex, 16).ok()) {
            Some(rgb) => {
                let [_, r, g, b] = rgb.to_be_bytes();
                Ok(Self::Custom([r, g, b]))
            }
            None => Err(invalid(format!(
                "{raw:?} isn't a color: use #rrggbb or one of {}",
                Self::PALETTE.map(Self::name).join(", ")
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Owner,
    Member,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Member => "member",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "owner" => Some(Self::Owner),
            "member" => Some(Self::Member),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub description: String,
    pub color: Color,
    pub owner: UserId,
    /// Set when this is someone's private inbox.
    pub inbox_of: Option<UserId>,
    /// The workspace it's grouped in. Its members can see and work in it.
    pub workspace: Option<WorkspaceId>,
    pub archived_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl Project {
    pub const NAME_MAX_CHARS: usize = 80;
    pub const DESCRIPTION_MAX_CHARS: usize = 2000;

    pub fn create(owner: UserId, name: &str, description: &str, color: Color, now: DateTime<Utc>) -> Result<Self> {
        Ok(Self {
            id: ProjectId::generate(),
            name: Self::valid_name(name)?,
            description: Self::valid_description(description)?,
            color,
            owner,
            inbox_of: None,
            workspace: None,
            archived_at: None,
            created_at: now,
        })
    }

    pub fn inbox(owner: UserId, now: DateTime<Utc>) -> Self {
        Self {
            id: ProjectId::generate(),
            name: "Inbox".into(),
            description: String::new(),
            color: Color::Gray,
            owner,
            inbox_of: Some(owner),
            workspace: None,
            archived_at: None,
            created_at: now,
        }
    }

    pub fn is_inbox(&self) -> bool {
        self.inbox_of.is_some()
    }

    pub fn rename(&mut self, name: &str) -> Result<()> {
        self.not_inbox("renamed")?;
        self.name = Self::valid_name(name)?;
        Ok(())
    }

    pub fn describe(&mut self, description: &str) -> Result<()> {
        self.description = Self::valid_description(description)?;
        Ok(())
    }

    pub fn set_archived(&mut self, archived: bool, now: DateTime<Utc>) -> Result<()> {
        self.not_inbox("archived")?;
        self.archived_at = if archived { self.archived_at.or(Some(now)) } else { None };
        Ok(())
    }

    /// Groups the project in a workspace, or (None) moves it back to the top level.
    pub fn move_to(&mut self, workspace: Option<WorkspaceId>) -> Result<()> {
        self.not_inbox("put in a workspace")?;
        self.workspace = workspace;
        Ok(())
    }

    /// The inbox is private and permanent.
    pub fn not_inbox(&self, what: &str) -> Result<()> {
        if self.is_inbox() {
            Err(invalid(format!("the inbox can't be {what}")))
        } else {
            Ok(())
        }
    }

    fn valid_name(raw: &str) -> Result<String> {
        valid_name(raw, "project", Self::NAME_MAX_CHARS)
    }

    fn valid_description(raw: &str) -> Result<String> {
        let description = raw.trim();
        if description.chars().count() > Self::DESCRIPTION_MAX_CHARS {
            return Err(invalid(format!(
                "a description is at most {} characters",
                Self::DESCRIPTION_MAX_CHARS
            )));
        }
        Ok(description.to_owned())
    }
}

fn valid_name(raw: &str, what: &str, max: usize) -> Result<String> {
    let name = raw.trim();
    match name.chars().count() {
        0 => Err(invalid(format!("a {what} needs a name"))),
        n if n > max => Err(invalid(format!("a {what} name is at most {max} characters"))),
        _ => Ok(name.to_owned()),
    }
}

#[derive(Debug, Clone)]
pub struct Membership {
    pub project: ProjectId,
    pub user: UserId,
    pub role: Role,
    pub joined_at: DateTime<Utc>,
    /// They're in the project because they're in its workspace, not invited to it.
    pub via_workspace: bool,
}

impl Membership {
    pub fn direct(project: ProjectId, user: UserId, role: Role, joined_at: DateTime<Utc>) -> Self {
        Self {
            project,
            user,
            role,
            joined_at,
            via_workspace: false,
        }
    }
}

/// A named group of projects. Sharing it shares every project inside.
#[derive(Debug, Clone)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
    pub owner: UserId,
    pub created_at: DateTime<Utc>,
}

impl Workspace {
    pub const NAME_MAX_CHARS: usize = 80;

    pub fn create(owner: UserId, name: &str, now: DateTime<Utc>) -> Result<Self> {
        Ok(Self {
            id: WorkspaceId::generate(),
            name: valid_name(name, "workspace", Self::NAME_MAX_CHARS)?,
            owner,
            created_at: now,
        })
    }

    pub fn rename(&mut self, name: &str) -> Result<()> {
        self.name = valid_name(name, "workspace", Self::NAME_MAX_CHARS)?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct WorkspaceMember {
    pub workspace: WorkspaceId,
    pub user: UserId,
    pub role: Role,
    pub joined_at: DateTime<Utc>,
}

/// Which kind of invitation an id is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvitationKind {
    Project,
    Workspace,
}

/// How long to wait before emailing the same invitation again.
pub const RESEND_AFTER: Duration = Duration::minutes(1);

#[derive(Debug, Clone)]
pub struct WorkspaceInvitation {
    pub id: InvitationId,
    pub workspace: WorkspaceId,
    pub email: String,
    pub invited_by: UserId,
    pub created_at: DateTime<Utc>,
    /// When it was last emailed, or that was tried.
    pub emailed_at: DateTime<Utc>,
    /// The last email didn't go out.
    pub email_failed: bool,
}

impl WorkspaceInvitation {
    pub fn new(workspace: WorkspaceId, email: &str, invited_by: UserId, now: DateTime<Utc>) -> Result<Self> {
        Ok(Self {
            id: InvitationId::generate(),
            workspace,
            email: normalize_email(email)?,
            invited_by,
            created_at: now,
            emailed_at: now,
            email_failed: false,
        })
    }

    pub fn is_for(&self, email: &str) -> bool {
        normalize_email(email).is_ok_and(|email| email == self.email)
    }
}

#[derive(Debug, Clone)]
pub struct Invitation {
    pub id: InvitationId,
    pub project: ProjectId,
    pub email: String,
    pub invited_by: UserId,
    pub created_at: DateTime<Utc>,
    /// When it was last emailed, or that was tried.
    pub emailed_at: DateTime<Utc>,
    /// The last email didn't go out.
    pub email_failed: bool,
}

impl Invitation {
    pub fn new(project: ProjectId, email: &str, invited_by: UserId, now: DateTime<Utc>) -> Result<Self> {
        Ok(Self {
            id: InvitationId::generate(),
            project,
            email: normalize_email(email)?,
            invited_by,
            created_at: now,
            emailed_at: now,
            email_failed: false,
        })
    }

    pub fn is_for(&self, email: &str) -> bool {
        normalize_email(email).is_ok_and(|email| email == self.email)
    }
}

/// Trimmed and lower-cased, as identity stores addresses.
pub fn normalize_email(raw: &str) -> Result<String> {
    let email = raw.trim().to_lowercase();
    let valid = email.len() <= 254
        && email
            .split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.') && !domain.contains('@'))
        && !email.chars().any(char::is_whitespace);
    if valid {
        Ok(email)
    } else {
        Err(invalid("that's not a valid email address"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_palette_names_or_hex() {
        assert_eq!(Color::parse(" teal ").unwrap(), Color::Teal);
        assert_eq!(Color::parse("#3B82F6").unwrap(), Color::Custom([0x3b, 0x82, 0xf6]));
        assert_eq!(Color::parse("#3B82F6").unwrap().name(), "#3b82f6");
        for bad in ["", "#", "#fff", "#3b82f6aa", "3b82f6", "#gg0000", "#+1+2+3", "purple", "#éé00"] {
            assert!(Color::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_inbox_is_permanent() {
        let now = Utc::now();
        let mut inbox = Project::inbox(UserId::generate(), now);
        assert!(inbox.rename("Mine").is_err());
        assert!(inbox.set_archived(true, now).is_err());
        assert!(inbox.describe("fine").is_ok());
    }

    #[test]
    fn projects_need_a_short_name() {
        let now = Utc::now();
        assert!(Project::create(UserId::generate(), "  ", "", Color::Blue, now).is_err());
        assert!(Project::create(UserId::generate(), &"x".repeat(81), "", Color::Blue, now).is_err());
        let project = Project::create(UserId::generate(), " Launch ", "", Color::Blue, now).unwrap();
        assert_eq!(project.name, "Launch");
    }

    #[test]
    fn archiving_keeps_the_first_time() {
        let now = Utc::now();
        let mut project = Project::create(UserId::generate(), "Launch", "", Color::Blue, now).unwrap();
        project.set_archived(true, now).unwrap();
        project.set_archived(true, now + chrono::Duration::days(1)).unwrap();
        assert_eq!(project.archived_at, Some(now));
        project.set_archived(false, now).unwrap();
        assert_eq!(project.archived_at, None);
    }

    #[test]
    fn workspaces_need_a_name_and_the_inbox_stays_out() {
        let now = Utc::now();
        assert!(Workspace::create(UserId::generate(), " ", now).is_err());
        let workspace = Workspace::create(UserId::generate(), " Acme ", now).unwrap();
        assert_eq!(workspace.name, "Acme");
        let mut inbox = Project::inbox(UserId::generate(), now);
        assert!(inbox.move_to(Some(workspace.id)).is_err());
        let mut project = Project::create(UserId::generate(), "Launch", "", Color::Blue, now).unwrap();
        project.move_to(Some(workspace.id)).unwrap();
        assert_eq!(project.workspace, Some(workspace.id));
    }

    #[test]
    fn colors_and_invitations_are_checked() {
        assert!(Color::parse("teal").is_ok() && Color::parse("plaid").is_err());
        let invitation = Invitation::new(ProjectId::generate(), " Ada@Example.com ", UserId::generate(), Utc::now()).unwrap();
        assert_eq!(invitation.email, "ada@example.com");
        assert!(invitation.is_for("ADA@example.com"));
        assert!(Invitation::new(ProjectId::generate(), "nope", UserId::generate(), Utc::now()).is_err());
    }
}
