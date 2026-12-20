use chrono::{DateTime, Utc};

use crate::kernel::{CommentId, Result, TaskId, UserId, invalid};

#[derive(Debug, Clone)]
pub struct Comment {
    pub id: CommentId,
    pub task: TaskId,
    pub author: UserId,
    /// Markdown.
    pub body: String,
    pub created_at: DateTime<Utc>,
    pub edited_at: Option<DateTime<Utc>>,
}

impl Comment {
    pub const MAX_CHARS: usize = 10_000;

    pub fn new(task: TaskId, author: UserId, body: &str, now: DateTime<Utc>) -> Result<Self> {
        Ok(Self {
            id: CommentId::generate(),
            task,
            author,
            body: Self::valid(body)?,
            created_at: now,
            edited_at: None,
        })
    }

    pub fn edit(&mut self, body: &str, now: DateTime<Utc>) -> Result<()> {
        let body = Self::valid(body)?;
        if body != self.body {
            self.body = body;
            self.edited_at = Some(now);
        }
        Ok(())
    }

    fn valid(raw: &str) -> Result<String> {
        let body = raw.trim();
        match body.chars().count() {
            0 => Err(invalid("a comment can't be empty")),
            n if n > Self::MAX_CHARS => Err(invalid(format!("a comment is at most {} characters", Self::MAX_CHARS))),
            _ => Ok(body.to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_are_recorded_only_when_the_text_changes() {
        let now = Utc::now();
        let mut comment = Comment::new(TaskId::generate(), UserId::generate(), " Looks good ", now).unwrap();
        assert_eq!(comment.body, "Looks good");
        comment.edit("Looks good", now).unwrap();
        assert_eq!(comment.edited_at, None);
        comment.edit("Looks great", now).unwrap();
        assert_eq!(comment.edited_at, Some(now));
        assert!(comment.edit("   ", now).is_err());
    }
}
