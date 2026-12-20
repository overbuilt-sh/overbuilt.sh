use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::kernel::{NotificationId, ProjectId, TaskId, UserId};

/// One entry in a project's log.
#[derive(Debug, Clone)]
pub struct Activity {
    pub id: Uuid,
    pub project: ProjectId,
    pub task: Option<TaskId>,
    pub actor: UserId,
    /// e.g. "task.created", "task.status", "comment.added", "member.joined".
    pub kind: &'static str,
    /// A sentence for people.
    pub summary: String,
    pub at: DateTime<Utc>,
}

impl Activity {
    pub fn new(
        project: ProjectId,
        task: Option<TaskId>,
        actor: UserId,
        kind: &'static str,
        summary: impl Into<String>,
        at: DateTime<Utc>,
    ) -> Self {
        Self {
            id: Uuid::now_v7(),
            project,
            task,
            actor,
            kind,
            summary: summary.into(),
            at,
        }
    }
}

/// A stored entry; its kind is whatever was written.
#[derive(Debug, Clone)]
pub struct Logged {
    pub id: Uuid,
    pub project: ProjectId,
    pub task: Option<TaskId>,
    pub actor: UserId,
    pub kind: String,
    pub summary: String,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationKind {
    Reminder,
    Assigned,
    Comment,
}

impl NotificationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Reminder => "reminder",
            Self::Assigned => "assigned",
            Self::Comment => "comment",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Notification {
    pub id: NotificationId,
    pub user: UserId,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub task: Option<TaskId>,
    pub project: Option<ProjectId>,
    pub actor: Option<UserId>,
    pub created_at: DateTime<Utc>,
    pub read_at: Option<DateTime<Utc>>,
}

impl Notification {
    pub const TITLE_MAX_CHARS: usize = 200;
    pub const BODY_MAX_CHARS: usize = 500;

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        user: UserId,
        kind: NotificationKind,
        title: &str,
        body: &str,
        task: Option<TaskId>,
        project: Option<ProjectId>,
        actor: Option<UserId>,
        now: DateTime<Utc>,
    ) -> Self {
        Self {
            id: NotificationId::generate(),
            user,
            kind: kind.as_str().to_owned(),
            title: shorten(title, Self::TITLE_MAX_CHARS),
            body: shorten(body, Self::BODY_MAX_CHARS),
            task,
            project,
            actor,
            created_at: now,
            read_at: None,
        }
    }
}

/// Cuts text to `max` characters, ending with an ellipsis when cut.
pub fn shorten(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(max.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_shortened() {
        assert_eq!(shorten("  hello ", 10), "hello");
        assert_eq!(shorten("abcdefghijkl", 5), "abcd…");
    }
}
