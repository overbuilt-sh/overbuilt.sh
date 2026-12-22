//! Totals for whoever runs the platform: counts, never who or what.

use chrono::NaiveDate;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayCount {
    pub day: NaiveDate,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Totals {
    pub users: i64,
    pub verified_users: i64,
    pub active_today: i64,
    pub active_this_week: i64,
    pub waitlist: i64,
    pub connected_apps: i64,
    pub signups: Vec<DayCount>,
    pub waitlist_joins: Vec<DayCount>,
}
