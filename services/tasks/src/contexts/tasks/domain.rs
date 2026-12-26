//! A task: something to do, in a project, perhaps a subtask of another.

use chrono::{DateTime, Duration, NaiveDate, Utc};

use crate::kernel::{ClaimId, ProjectId, Result, TaskId, UserId, invalid};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Todo,
    InProgress,
    Waiting,
    Done,
    Cancelled,
}

impl Status {
    pub const ALL: [Self; 5] = [Self::Todo, Self::InProgress, Self::Waiting, Self::Done, Self::Cancelled];
    pub const OPEN: [Self; 3] = [Self::Todo, Self::InProgress, Self::Waiting];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Waiting => "waiting",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Todo => "To do",
            Self::InProgress => "In progress",
            Self::Waiting => "Waiting",
            Self::Done => "Done",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == raw.trim())
            .ok_or_else(|| invalid(format!("{raw:?} isn't a status: use todo, in_progress, waiting, done or cancelled")))
    }

    pub fn is_open(self) -> bool {
        Self::OPEN.contains(&self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    None,
    Low,
    Medium,
    High,
    Urgent,
}

impl Priority {
    pub const ALL: [Self; 5] = [Self::None, Self::Low, Self::Medium, Self::High, Self::Urgent];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Urgent => "urgent",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|priority| priority.as_str() == raw.trim())
            .ok_or_else(|| invalid(format!("{raw:?} isn't a priority: use none, low, medium, high or urgent")))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Link {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

impl Link {
    pub fn new(url: &str, title: Option<&str>) -> Result<Self> {
        let url = url.trim();
        let scheme_ok = url.starts_with("https://") || url.starts_with("http://");
        if !scheme_ok
            || url.len() > 2000
            || url.chars().any(char::is_whitespace)
            || url.split_once("://").is_none_or(|(_, rest)| rest.is_empty())
        {
            return Err(invalid(format!("{url:?} isn't an http(s) link")));
        }
        let title = title
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .map(|title| title.chars().take(200).collect());
        Ok(Self {
            url: url.to_owned(),
            title,
        })
    }
}

pub const MAX_TAGS: usize = 20;
pub const MAX_LINKS: usize = 20;
pub const MAX_BLOCKERS: usize = 20;

/// Lower-case, trimmed, deduplicated tags of letters, digits, "-" and "_".
pub fn tags(raw: &[String]) -> Result<Vec<String>> {
    let mut tags: Vec<String> = Vec::new();
    for tag in raw {
        let tag = tag.trim().trim_start_matches('#').to_lowercase().replace(' ', "-");
        if tag.is_empty() || tag.chars().count() > 32 || !tag.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') {
            return Err(invalid(format!("{tag:?} isn't a tag: up to 32 letters, digits, \"-\" or \"_\"")));
        }
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    if tags.len() > MAX_TAGS {
        return Err(invalid(format!("a task has at most {MAX_TAGS} tags")));
    }
    Ok(tags)
}

pub fn title(raw: &str) -> Result<String> {
    let title = raw.trim();
    match title.chars().count() {
        0 => Err(invalid("a task needs a title")),
        n if n > 500 => Err(invalid("a title is at most 500 characters")),
        _ => Ok(title.to_owned()),
    }
}

pub fn notes(raw: &str) -> Result<String> {
    if raw.chars().count() > 20_000 {
        Err(invalid("notes are at most 20,000 characters"))
    } else {
        Ok(raw.trim_end().to_owned())
    }
}

/// How long a claim lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    /// This many minutes from each use.
    Minutes(i32),
    /// Until the task is closed or the claim released, however long that takes.
    UntilDone,
}

impl Length {
    pub const DEFAULT: Self = Self::Minutes(15);
    pub const MAX_MINUTES: i32 = 6 * 60;

    /// What an app asked for, if it did.
    pub fn asked(minutes: Option<i32>, until_done: bool) -> Result<Option<Self>> {
        match minutes {
            Some(_) if until_done => Err(invalid("give either minutes or until_done, not both")),
            None if until_done => Ok(Some(Self::UntilDone)),
            None => Ok(None),
            Some(minutes) if (1..=Self::MAX_MINUTES).contains(&minutes) => Ok(Some(Self::Minutes(minutes))),
            Some(_) => Err(invalid(format!(
                "a claim lasts 1 to {} minutes (6 hours); for longer, use until_done",
                Self::MAX_MINUTES
            ))),
        }
    }

    pub fn minutes(self) -> Option<i32> {
        match self {
            Self::Minutes(minutes) => Some(minutes),
            Self::UntilDone => None,
        }
    }

    pub fn from(self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        self.minutes().map(|minutes| now + Duration::minutes(minutes.into()))
    }
}

/// An app's hold on a task while it works on it. Only the holder knows the id,
/// which tells apart two windows of the same app signed in as the same person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub id: ClaimId,
    /// Who the app acts for.
    pub user: UserId,
    /// The app's name.
    pub agent: String,
    pub length: Length,
    pub claimed_at: DateTime<Utc>,
    /// None when it lasts until the task is done.
    pub expires_at: Option<DateTime<Utc>>,
}

impl Claim {
    pub fn new(user: UserId, agent: &str, length: Length, now: DateTime<Utc>) -> Self {
        Self {
            id: ClaimId::generate(),
            user,
            agent: agent.to_owned(),
            length,
            claimed_at: now,
            expires_at: length.from(now),
        }
    }

    pub fn is_live(&self, now: DateTime<Utc>) -> bool {
        self.expires_at.is_none_or(|end| end > now)
    }
}

#[derive(Debug, Clone)]
pub struct Task {
    pub id: TaskId,
    pub project: ProjectId,
    pub parent: Option<TaskId>,
    pub title: String,
    pub notes: String,
    pub status: Status,
    pub priority: Priority,
    pub due_date: Option<NaiveDate>,
    pub tags: Vec<String>,
    pub links: Vec<Link>,
    pub assignee: Option<UserId>,
    pub assigned_by: Option<UserId>,
    pub assigned_at: Option<DateTime<Utc>>,
    pub created_by: UserId,
    pub reminder_at: Option<DateTime<Utc>>,
    /// When the current reminder went out.
    pub reminded_at: Option<DateTime<Utc>>,
    pub snoozed_until: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    /// Who closed it; unknown for some tasks closed before this was kept.
    pub completed_by: Option<UserId>,
    /// The last claim on it, which may have expired: see [`Task::live_claim`].
    pub claim: Option<Claim>,
    pub position: f64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Task {
    pub fn new(
        project: ProjectId,
        parent: Option<TaskId>,
        title: &str,
        created_by: UserId,
        position: f64,
        now: DateTime<Utc>,
    ) -> Result<Self> {
        Ok(Self {
            id: TaskId::generate(),
            project,
            parent,
            title: self::title(title)?,
            notes: String::new(),
            status: Status::Todo,
            priority: Priority::None,
            due_date: None,
            tags: Vec::new(),
            links: Vec::new(),
            assignee: None,
            assigned_by: None,
            assigned_at: None,
            created_by,
            reminder_at: None,
            reminded_at: None,
            snoozed_until: None,
            completed_at: None,
            completed_by: None,
            claim: None,
            position,
            created_at: now,
            updated_at: now,
        })
    }

    /// Done and cancelled tasks are closed; closing records when and by whom.
    pub fn set_status(&mut self, status: Status, by: UserId, now: DateTime<Utc>) {
        if status == self.status {
            return;
        }
        self.completed_at = if status.is_open() { None } else { Some(now) };
        self.completed_by = self.completed_at.map(|_| by);
        self.status = status;
    }

    pub fn assign(&mut self, assignee: Option<UserId>, by: UserId, now: DateTime<Utc>) {
        if assignee == self.assignee {
            return;
        }
        self.assignee = assignee;
        self.assigned_by = assignee.map(|_| by);
        self.assigned_at = assignee.map(|_| now);
    }

    /// A new reminder time goes out again, even if the last one already did.
    pub fn set_reminder(&mut self, at: Option<DateTime<Utc>>) {
        if at != self.reminder_at {
            self.reminder_at = at;
            self.reminded_at = None;
        }
    }

    pub fn set_links(&mut self, links: Vec<Link>) -> Result<()> {
        if links.len() > MAX_LINKS {
            return Err(invalid(format!("a task has at most {MAX_LINKS} links")));
        }
        self.links = links;
        Ok(())
    }

    /// Whose task it is: the assignee, or with none, whoever created it.
    pub fn owner(&self) -> UserId {
        self.assignee.unwrap_or(self.created_by)
    }

    pub fn live_claim(&self, now: DateTime<Utc>) -> Option<&Claim> {
        self.claim.as_ref().filter(|claim| claim.is_live(now))
    }

    pub fn is_snoozed(&self, now: DateTime<Utc>) -> bool {
        self.snoozed_until.is_some_and(|until| until > now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claims_last_up_to_six_hours_or_until_done() {
        let now = Utc::now();
        assert_eq!(Length::asked(None, false).unwrap(), None);
        assert_eq!(Length::asked(Some(360), false).unwrap(), Some(Length::Minutes(360)));
        assert_eq!(Length::asked(None, true).unwrap(), Some(Length::UntilDone));
        for (minutes, until_done) in [(361, false), (0, false), (15, true)] {
            assert!(Length::asked(Some(minutes), until_done).is_err());
        }
        let claim = |length| Claim::new(UserId::generate(), "Codex", length, now);
        let end = now + Duration::minutes(15);
        assert_eq!(claim(Length::DEFAULT).expires_at, Some(end));
        assert!(claim(Length::DEFAULT).is_live(now) && !claim(Length::DEFAULT).is_live(end));
        assert!(claim(Length::UntilDone).is_live(now + Duration::days(365)));
    }

    fn task() -> Task {
        Task::new(
            ProjectId::generate(),
            None,
            "Write the launch post",
            UserId::generate(),
            1.0,
            Utc::now(),
        )
        .unwrap()
    }

    #[test]
    fn closing_records_when_and_reopening_clears_it() {
        let now = Utc::now();
        let mut task = task();
        let by = UserId::generate();
        task.set_status(Status::Done, by, now);
        assert_eq!(task.completed_by, Some(by));
        assert_eq!(task.completed_at, Some(now));
        task.set_status(Status::Cancelled, by, now + Duration::hours(1));
        assert_eq!(task.completed_at, Some(now + Duration::hours(1)));
        task.set_status(Status::InProgress, by, now);
        assert_eq!((task.completed_at, task.completed_by), (None, None));
    }

    #[test]
    fn a_task_belongs_to_its_assignee_or_creator() {
        let now = Utc::now();
        let mut task = task();
        assert_eq!(task.owner(), task.created_by);
        let ada = UserId::generate();
        task.assign(Some(ada), task.created_by, now);
        assert_eq!((task.owner(), task.assigned_at), (ada, Some(now)));
        task.assign(None, ada, now);
        assert_eq!((task.owner(), task.assigned_by), (task.created_by, None));
    }

    #[test]
    fn a_new_reminder_time_rearms_it() {
        let now = Utc::now();
        let mut task = task();
        task.set_reminder(Some(now));
        task.reminded_at = Some(now);
        task.set_reminder(Some(now));
        assert!(task.reminded_at.is_some());
        task.set_reminder(Some(now + Duration::hours(1)));
        assert!(task.reminded_at.is_none());
    }

    #[test]
    fn tags_are_normalized() {
        let raw = ["  Launch ", "#urgent", "launch", "big push"].map(String::from);
        assert_eq!(tags(&raw).unwrap(), ["launch", "urgent", "big-push"]);
        assert!(tags(&["no!".into()]).is_err());
        assert!(tags(&(0..21).map(|n| format!("t{n}")).collect::<Vec<_>>()).is_err());
    }

    #[test]
    fn links_are_web_addresses() {
        assert!(Link::new("https://overbuilt.sh", Some(" Home ")).is_ok_and(|link| link.title.as_deref() == Some("Home")));
        for bad in ["javascript:alert(1)", "ftp://x", "https://", "https://a b"] {
            assert!(Link::new(bad, None).is_err(), "{bad}");
        }
    }

    #[test]
    fn statuses_and_priorities_parse() {
        assert_eq!(Status::parse("in_progress").unwrap(), Status::InProgress);
        assert!(Status::parse("doing").is_err());
        assert!(Priority::Urgent > Priority::High);
        assert!(Priority::parse("meh").is_err());
    }
}
