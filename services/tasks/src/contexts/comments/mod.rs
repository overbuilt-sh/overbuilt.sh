//! Discussion on tasks. Commenting notifies the people involved in the task.

pub mod application;
pub mod domain;
pub mod infrastructure;
mod interface;

pub use interface::{activity_dtos, comment_dto, comment_dtos, router};
