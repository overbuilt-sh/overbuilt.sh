//! Files (images shown inline, anything else as a download) added to tasks'
//! notes and comments, kept in a private bucket and handed only to people who
//! can see the task.

pub mod application;
pub mod domain;
pub mod infrastructure;
mod interface;

pub use interface::{router, upload_json};
