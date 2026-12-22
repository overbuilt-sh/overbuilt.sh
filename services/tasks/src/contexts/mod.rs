//! The service's bounded contexts. Each one owns its model, use cases, tables and
//! routes, and reaches another only through that context's `application`.
//! Dependencies point one way, from the top of this list down:
//!
//! - `mcp`: the Model Context Protocol server, an interface over the others.
//! - `uploads`: files added to tasks, handed only to people who can see them.
//! - `home`: what needs attention, notifications, and sending reminders.
//! - `comments`: discussion on tasks, and the activity log's API.
//! - `tasks`: tasks, subtasks, tags, links, reminders and snoozing.
//! - `projects`: projects and the workspaces grouping them, members and
//!   invitations; everyone's inbox.
//! - `feed`: the activity log and notifications.
//! - `stats`: totals for whoever runs the platform.
//! - `people`: names and addresses of the people tasks has seen.

pub mod comments;
pub mod feed;
pub mod home;
pub mod mcp;
pub mod people;
pub mod projects;
pub mod stats;
pub mod tasks;
pub mod uploads;
