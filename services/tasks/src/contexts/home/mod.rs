//! The home view: what needs the person's attention now, their notifications,
//! and the worker that sends reminders when they come due.

pub mod application;
pub mod domain;
mod interface;

pub use interface::{notification_list, router};
