use chrono::{DateTime, Utc};

use crate::kernel::{TaskId, UserId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: UserId,
    pub display_name: String,
    pub email: String,
}

impl Person {
    /// Someone tasks has no record of, e.g. a member who never made a request.
    pub fn unknown(id: UserId) -> Self {
        Self {
            id,
            display_name: "Unknown".into(),
            email: String::new(),
        }
    }
}

/// Something that happens once, on the way to having an app work on your tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// An app connected.
    Connected,
    /// An app added a task.
    Added,
    /// An app started on this task.
    Claimed(TaskId),
}

/// How far someone is in getting started.
#[derive(Debug, Clone, Default)]
pub struct FirstSteps {
    /// The first app they connected, by name.
    pub app: Option<String>,
    pub connected_at: Option<DateTime<Utc>>,
    pub added_at: Option<DateTime<Utc>>,
    pub claimed_at: Option<DateTime<Utc>>,
    pub claimed_task: Option<TaskId>,
    /// They finished or skipped the list.
    pub closed_at: Option<DateTime<Utc>>,
    /// They're here for someone else's project, and have none of their own.
    pub joined: bool,
}
