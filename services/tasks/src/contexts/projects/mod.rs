//! Projects: lists of tasks, each with members. Everyone has a private inbox;
//! other projects can be shared by inviting people by email. Workspaces group
//! projects, and sharing a workspace shares every project in it.

pub mod application;
pub mod domain;
pub mod infrastructure;
mod interface;

pub use interface::{
    delete_workspace, invitation_dtos, named, project_detail_dto, project_dtos, remove_project_member, remove_workspace_member, router,
    workspace_detail_dto, workspace_dto, workspace_invitation_dtos,
};
