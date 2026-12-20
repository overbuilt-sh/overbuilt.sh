//! Why a task needs attention, and how pressing that is.

use chrono::{Duration, NaiveDate};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    Overdue,
    DueToday,
    Reminder,
    DueSoon,
    Assigned,
    Commented,
    Urgent,
    HighPriority,
}

impl Reason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Overdue => "overdue",
            Self::DueToday => "due_today",
            Self::Reminder => "reminder",
            Self::DueSoon => "due_soon",
            Self::Assigned => "assigned",
            Self::Commented => "commented",
            Self::Urgent => "urgent",
            Self::HighPriority => "high_priority",
        }
    }

    fn weight(self) -> i32 {
        match self {
            Self::Overdue => 100,
            Self::DueToday => 80,
            Self::Reminder => 70,
            Self::Urgent => 60,
            Self::DueSoon => 40,
            Self::Assigned => 35,
            Self::Commented => 30,
            Self::HighPriority => 20,
        }
    }
}

/// What's known about one of the person's open tasks.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub due_date: Option<NaiveDate>,
    pub urgent: bool,
    pub high_priority: bool,
    /// Its reminder has gone out.
    pub reminded: bool,
    /// Someone else assigned it to them, and they haven't seen it yet.
    pub newly_assigned: bool,
    /// Comments they haven't read.
    pub unread_comments: bool,
    pub snoozed: bool,
}

/// How many days ahead "due soon" looks.
pub const SOON_DAYS: i64 = 2;

/// Why the task needs attention, most pressing first. Empty: it doesn't, now.
pub fn reasons(facts: &Facts, today: NaiveDate) -> Vec<Reason> {
    if facts.snoozed {
        return Vec::new();
    }
    let mut reasons = Vec::new();
    if let Some(due) = facts.due_date {
        if due < today {
            reasons.push(Reason::Overdue);
        } else if due == today {
            reasons.push(Reason::DueToday);
        } else if due <= today + Duration::days(SOON_DAYS) {
            reasons.push(Reason::DueSoon);
        }
    }
    if facts.reminded {
        reasons.push(Reason::Reminder);
    }
    if facts.newly_assigned {
        reasons.push(Reason::Assigned);
    }
    if facts.unread_comments {
        reasons.push(Reason::Commented);
    }
    if facts.urgent {
        reasons.push(Reason::Urgent);
    } else if facts.high_priority {
        reasons.push(Reason::HighPriority);
    }
    reasons.sort_by_key(|reason| -reason.weight());
    reasons
}

/// Orders tasks: the sum of their reasons' weights, highest first.
pub fn score(reasons: &[Reason]) -> i32 {
    reasons.iter().map(|reason| reason.weight()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 3, 10).unwrap()
    }

    #[test]
    fn due_dates_rank_by_how_late_they_are() {
        let due = |days: i64| Facts {
            due_date: Some(today() + Duration::days(days)),
            ..Facts::default()
        };
        assert_eq!(reasons(&due(-1), today()), [Reason::Overdue]);
        assert_eq!(reasons(&due(0), today()), [Reason::DueToday]);
        assert_eq!(reasons(&due(2), today()), [Reason::DueSoon]);
        assert!(reasons(&due(3), today()).is_empty());
    }

    #[test]
    fn snoozed_tasks_wait() {
        let facts = Facts {
            due_date: Some(today()),
            urgent: true,
            snoozed: true,
            ..Facts::default()
        };
        assert!(reasons(&facts, today()).is_empty());
    }

    #[test]
    fn the_most_pressing_reason_comes_first() {
        let facts = Facts {
            high_priority: true,
            reminded: true,
            unread_comments: true,
            due_date: Some(today()),
            ..Facts::default()
        };
        let found = reasons(&facts, today());
        assert_eq!(found, [Reason::DueToday, Reason::Reminder, Reason::Commented, Reason::HighPriority]);
        assert!(score(&found) > score(&[Reason::Overdue]));
    }

    #[test]
    fn an_unremarkable_task_needs_nothing() {
        assert!(reasons(&Facts::default(), today()).is_empty());
    }
}
