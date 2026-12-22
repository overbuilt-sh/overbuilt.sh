//! Totals for whoever runs the platform: counts, never who or what.

use chrono::NaiveDate;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayCount {
    pub day: NaiveDate,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Totals {
    pub projects: i64,
    pub shared_projects: i64,
    pub workspaces: i64,
    pub tasks: i64,
    pub completed_tasks: i64,
    pub comments: i64,
    pub files: i64,
    pub file_bytes: i64,
    pub added: Vec<DayCount>,
    pub completed: Vec<DayCount>,
}
