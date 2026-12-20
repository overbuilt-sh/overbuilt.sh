//! Projects: lists of tasks, each with members. Everyone has a private inbox;
//! other projects can be shared by inviting people by email.

pub mod application;
pub mod domain;
pub mod infrastructure;
mod interface;

pub use interface::{invitation_dtos, named, project_dtos, router};
