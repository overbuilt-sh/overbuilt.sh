use chrono::{DateTime, Utc};

use crate::kernel::{InvitationId, ProjectId, Result, UserId, invalid};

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
}

impl Color {
    pub const ALL: [Self; 10] = [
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

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gray => "gray",
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Amber => "amber",
            Self::Green => "green",
            Self::Teal => "teal",
            Self::Blue => "blue",
            Self::Indigo => "indigo",
            Self::Violet => "violet",
            Self::Pink => "pink",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        Self::ALL.into_iter().find(|color| color.as_str() == raw.trim()).ok_or_else(|| {
            invalid(format!(
                "{raw:?} isn't a color: use one of {}",
                Self::ALL.map(Self::as_str).join(", ")
            ))
        })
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

    /// The inbox is private and permanent.
    pub fn not_inbox(&self, what: &str) -> Result<()> {
        if self.is_inbox() {
            Err(invalid(format!("the inbox can't be {what}")))
        } else {
            Ok(())
        }
    }

    fn valid_name(raw: &str) -> Result<String> {
        let name = raw.trim();
        match name.chars().count() {
            0 => Err(invalid("a project needs a name")),
            n if n > Self::NAME_MAX_CHARS => Err(invalid(format!("a project name is at most {} characters", Self::NAME_MAX_CHARS))),
            _ => Ok(name.to_owned()),
        }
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

#[derive(Debug, Clone)]
pub struct Membership {
    pub project: ProjectId,
    pub user: UserId,
    pub role: Role,
    pub joined_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct Invitation {
    pub id: InvitationId,
    pub project: ProjectId,
    pub email: String,
    pub invited_by: UserId,
    pub created_at: DateTime<Utc>,
}

impl Invitation {
    pub fn new(project: ProjectId, email: &str, invited_by: UserId, now: DateTime<Utc>) -> Result<Self> {
        Ok(Self {
            id: InvitationId::generate(),
            project,
            email: normalize_email(email)?,
            invited_by,
            created_at: now,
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
    fn colors_and_invitations_are_checked() {
        assert!(Color::parse("teal").is_ok() && Color::parse("plaid").is_err());
        let invitation = Invitation::new(ProjectId::generate(), " Ada@Example.com ", UserId::generate(), Utc::now()).unwrap();
        assert_eq!(invitation.email, "ada@example.com");
        assert!(invitation.is_for("ADA@example.com"));
        assert!(Invitation::new(ProjectId::generate(), "nope", UserId::generate(), Utc::now()).is_err());
    }
}
