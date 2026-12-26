use std::sync::Arc;

use contracts::tasks::v1::server::{
    Projects as ProjectsApi, ProjectsAcceptInvitationServerError, ProjectsCancelInvitationServerError, ProjectsCreateProjectServerError,
    ProjectsDeclineInvitationServerError, ProjectsDeleteProjectServerError, ProjectsGetProjectServerError, ProjectsInviteServerError,
    ProjectsListInvitationsServerError, ProjectsListProjectsServerError, ProjectsRemoveMemberServerError,
    ProjectsResendInvitationServerError, ProjectsUpdateProjectServerError, RequestContext, Workspaces as WorkspacesApi,
    WorkspacesAcceptWorkspaceInvitationServerError, WorkspacesCancelWorkspaceInvitationServerError, WorkspacesCreateWorkspaceServerError,
    WorkspacesDeclineWorkspaceInvitationServerError, WorkspacesDeleteWorkspaceServerError, WorkspacesGetWorkspaceServerError,
    WorkspacesInviteToWorkspaceServerError, WorkspacesListWorkspaceInvitationsServerError, WorkspacesListWorkspacesServerError,
    WorkspacesRemoveWorkspaceMemberServerError, WorkspacesResendWorkspaceInvitationServerError, WorkspacesUpdateWorkspaceServerError,
    projects_router, workspaces_router,
};
use contracts::tasks::v1::types::{
    Accepted, CreateProject, CreateWorkspace, Invitation as InvitationDto, InvitationList, InvitationRef, Invite, ListInvitationsRequest,
    ListProjectsRequest, ListWorkspaceInvitationsRequest, ListWorkspacesRequest, Member as MemberDto, MemberRef, Project as ProjectDto,
    ProjectDetail as ProjectDetailDto, ProjectId as ProjectIdRequest, ProjectList, UpdateProject, UpdateWorkspace,
    Workspace as WorkspaceDto, WorkspaceDetail as WorkspaceDetailDto, WorkspaceId as WorkspaceIdRequest,
    WorkspaceInvitation as WorkspaceInvitationDto, WorkspaceInvitationList, WorkspaceList, WorkspaceMember as WorkspaceMemberDto,
};

use super::application::{Invitation, Project, ProjectChanges, ProjectView, Workspace, WorkspaceInvitation, WorkspaceView};
use crate::App;
use crate::http::{failures, id, person, timestamp};
use crate::kernel::{Actor, InvitationId, ProjectId, Result, UserId, WorkspaceId};

failures!(
    ProjectsListProjectsServerError,
    ProjectsCreateProjectServerError,
    ProjectsGetProjectServerError,
    ProjectsUpdateProjectServerError,
    ProjectsDeleteProjectServerError,
    ProjectsInviteServerError,
    ProjectsResendInvitationServerError,
    ProjectsCancelInvitationServerError,
    ProjectsRemoveMemberServerError,
    ProjectsListInvitationsServerError,
    ProjectsAcceptInvitationServerError,
    ProjectsDeclineInvitationServerError,
    WorkspacesListWorkspacesServerError,
    WorkspacesCreateWorkspaceServerError,
    WorkspacesGetWorkspaceServerError,
    WorkspacesUpdateWorkspaceServerError,
    WorkspacesDeleteWorkspaceServerError,
    WorkspacesInviteToWorkspaceServerError,
    WorkspacesCancelWorkspaceInvitationServerError,
    WorkspacesRemoveWorkspaceMemberServerError,
    WorkspacesResendWorkspaceInvitationServerError,
    WorkspacesListWorkspaceInvitationsServerError,
    WorkspacesAcceptWorkspaceInvitationServerError,
    WorkspacesDeclineWorkspaceInvitationServerError,
);

pub fn router(app: Arc<App>) -> axum::Router {
    let http = Arc::new(Http { app });
    projects_router(http.clone()).merge(workspaces_router(http))
}

struct Http {
    app: Arc<App>,
}

fn project_dto(view: &ProjectView, open_task_count: i64) -> ProjectDto {
    let project = &view.project;
    ProjectDto {
        id: project.id.to_string(),
        name: project.name.clone(),
        description: project.description.clone(),
        color: project.color.name(),
        is_inbox: project.is_inbox(),
        role: view.role.as_str().to_owned(),
        member_count: i32::try_from(view.member_count).unwrap_or(i32::MAX),
        open_task_count: i32::try_from(open_task_count).unwrap_or(i32::MAX),
        archived: project.archived_at.is_some(),
        workspace_id: view.workspace.map(|id| id.to_string()),
        created_at: timestamp(project.created_at),
    }
}

/// Projects with their open task counts.
pub async fn project_dtos(app: &App, views: &[ProjectView]) -> Result<Vec<ProjectDto>> {
    let ids: Vec<ProjectId> = views.iter().map(|view| view.project.id).collect();
    let counts = app.tasks.open_counts(&ids).await?;
    Ok(views
        .iter()
        .map(|view| project_dto(view, counts.get(&view.project.id).copied().unwrap_or(0)))
        .collect())
}

async fn one_project(app: &App, view: &ProjectView) -> Result<ProjectDto> {
    Ok(project_dtos(app, std::slice::from_ref(view)).await?.remove(0))
}

/// Invitations, each with its project's name.
pub async fn invitation_dtos(app: &App, invitations: &[(Invitation, String)]) -> Result<Vec<InvitationDto>> {
    let people = app
        .people
        .many(invitations.iter().map(|(invitation, _)| invitation.invited_by))
        .await?;
    Ok(invitations
        .iter()
        .map(|(invitation, project_name)| InvitationDto {
            id: invitation.id.to_string(),
            project_id: invitation.project.to_string(),
            project_name: project_name.clone(),
            email: invitation.email.clone(),
            invited_by: people.get(&invitation.invited_by).map(|inviter| Box::new(person(inviter))),
            created_at: timestamp(invitation.created_at),
            emailed_at: timestamp(invitation.emailed_at),
            email_failed: invitation.email_failed,
        })
        .collect())
}

/// Invitations with their projects, named.
pub fn named(invitations: Vec<(Invitation, Project)>) -> Vec<(Invitation, String)> {
    invitations
        .into_iter()
        .map(|(invitation, project)| (invitation, project.name))
        .collect()
}

fn project_id(raw: &str) -> Result<ProjectId> {
    id(raw, ProjectId::parse, "project")
}

fn workspace_id(raw: &str) -> Result<WorkspaceId> {
    id(raw, WorkspaceId::parse, "workspace")
}

/// A project with its members and pending invitations.
pub async fn project_detail_dto(app: &App, actor: &Actor, id: ProjectId) -> Result<ProjectDetailDto> {
    let detail = app.projects.detail(actor, id).await?;
    let people = app.people.many(detail.members.iter().map(|member| member.user)).await?;
    let members = detail
        .members
        .iter()
        .map(|member| MemberDto {
            person: people.get(&member.user).map(|found| Box::new(person(found))),
            role: member.role.as_str().to_owned(),
            via_workspace: member.via_workspace.then_some(true),
            joined_at: timestamp(member.joined_at),
        })
        .collect();
    let named: Vec<(Invitation, String)> = detail
        .invitations
        .iter()
        .map(|invitation| (invitation.clone(), detail.view.project.name.clone()))
        .collect();
    Ok(ProjectDetailDto {
        project: Some(Box::new(one_project(app, &detail.view).await?)),
        members,
        invitations: invitation_dtos(app, &named).await?,
    })
}

/// Removes someone from a project (or lets them leave), unassigning them from its tasks.
pub async fn remove_project_member(app: &App, actor: &Actor, project: ProjectId, user: UserId) -> Result<()> {
    app.projects.remove_member(actor, project, user).await?;
    app.tasks.unassign(project, user).await?;
    Ok(())
}

/// A workspace with its members and pending invitations (the latter only for its owner to act on).
pub async fn workspace_detail_dto(app: &App, actor: &Actor, id: WorkspaceId) -> Result<WorkspaceDetailDto> {
    let detail = app.projects.workspace_detail(actor, id).await?;
    let people = app.people.many(detail.members.iter().map(|member| member.user)).await?;
    let members = detail
        .members
        .iter()
        .map(|member| WorkspaceMemberDto {
            person: people.get(&member.user).map(|found| Box::new(person(found))),
            role: member.role.as_str().to_owned(),
            joined_at: timestamp(member.joined_at),
        })
        .collect();
    let invitations: Vec<(WorkspaceInvitation, Workspace)> = detail
        .invitations
        .iter()
        .map(|invitation| (invitation.clone(), detail.view.workspace.clone()))
        .collect();
    Ok(WorkspaceDetailDto {
        workspace: Some(Box::new(workspace_dto(&detail.view))),
        members,
        invitations: workspace_invitation_dtos(app, &invitations).await?,
    })
}

/// Removes someone from a workspace (or lets them leave). They lose its
/// projects unless they were invited to one directly, so their assignments
/// in those go too, as when someone leaves a project.
pub async fn remove_workspace_member(app: &App, actor: &Actor, workspace: WorkspaceId, user: UserId) -> Result<()> {
    app.projects.remove_workspace_member(actor, workspace, user).await?;
    for project in app.projects.workspace_projects(workspace).await? {
        if !app.projects.is_member(project, user).await? {
            app.tasks.unassign(project, user).await?;
        }
    }
    Ok(())
}

/// Deletes a workspace; its projects move back to the top level. Members lose
/// access to them (unless they were invited to one), so their assignments
/// there go too, as when someone leaves a project.
pub async fn delete_workspace(app: &App, actor: &Actor, id: WorkspaceId) -> Result<()> {
    let projects = app.projects.workspace_projects(id).await?;
    let members = app.projects.workspace_detail(actor, id).await?.members;
    app.projects.delete_workspace(actor, id).await?;
    for project in projects {
        for member in &members {
            if !app.projects.is_member(project, member.user).await? {
                app.tasks.unassign(project, member.user).await?;
            }
        }
    }
    Ok(())
}

pub fn workspace_dto(view: &WorkspaceView) -> WorkspaceDto {
    WorkspaceDto {
        id: view.workspace.id.to_string(),
        name: view.workspace.name.clone(),
        role: view.role.as_str().to_owned(),
        member_count: i32::try_from(view.member_count).unwrap_or(i32::MAX),
        created_at: timestamp(view.workspace.created_at),
    }
}

pub async fn workspace_invitation_dtos(app: &App, invitations: &[(WorkspaceInvitation, Workspace)]) -> Result<Vec<WorkspaceInvitationDto>> {
    let people = app
        .people
        .many(invitations.iter().map(|(invitation, _)| invitation.invited_by))
        .await?;
    Ok(invitations
        .iter()
        .map(|(invitation, workspace)| WorkspaceInvitationDto {
            id: invitation.id.to_string(),
            workspace_id: workspace.id.to_string(),
            workspace_name: workspace.name.clone(),
            email: invitation.email.clone(),
            invited_by: people.get(&invitation.invited_by).map(|inviter| Box::new(person(inviter))),
            created_at: timestamp(invitation.created_at),
            emailed_at: timestamp(invitation.emailed_at),
            email_failed: invitation.email_failed,
        })
        .collect())
}

impl ProjectsApi for Http {
    async fn list_projects(
        &self,
        context: RequestContext,
        request: ListProjectsRequest,
    ) -> Result<ProjectList, ProjectsListProjectsServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let views = self.app.projects.list(&actor, request.include_archived.unwrap_or(false)).await?;
        Ok(ProjectList {
            projects: project_dtos(&self.app, &views).await?,
        })
    }

    async fn create_project(
        &self,
        context: RequestContext,
        request: CreateProject,
    ) -> Result<ProjectDto, ProjectsCreateProjectServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let view = self
            .app
            .projects
            .create(
                &actor,
                &request.name,
                request.description.as_deref().unwrap_or_default(),
                request.color.as_deref(),
                request.workspace_id.as_deref().map(workspace_id).transpose()?,
            )
            .await?;
        Ok(one_project(&self.app, &view).await?)
    }

    async fn get_project(
        &self,
        context: RequestContext,
        request: ProjectIdRequest,
    ) -> Result<ProjectDetailDto, ProjectsGetProjectServerError> {
        let actor = self.app.actor(&context.headers).await?;
        Ok(project_detail_dto(&self.app, &actor, project_id(&request.id)?).await?)
    }

    async fn update_project(
        &self,
        context: RequestContext,
        request: UpdateProject,
    ) -> Result<ProjectDto, ProjectsUpdateProjectServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let changes = ProjectChanges {
            name: request.name,
            description: request.description,
            color: request.color,
            archived: request.archived,
            workspace: match request.workspace_id.as_deref() {
                None => None,
                Some("") => Some(None),
                Some(raw) => Some(Some(workspace_id(raw)?)),
            },
        };
        let view = self.app.projects.update(&actor, project_id(&request.id)?, changes).await?;
        Ok(one_project(&self.app, &view).await?)
    }

    async fn delete_project(
        &self,
        context: RequestContext,
        request: ProjectIdRequest,
    ) -> Result<Accepted, ProjectsDeleteProjectServerError> {
        let actor = self.app.actor(&context.headers).await?;
        self.app.projects.delete(&actor, project_id(&request.id)?).await?;
        Ok(Accepted { accepted: true })
    }

    async fn invite(&self, context: RequestContext, request: Invite) -> Result<InvitationDto, ProjectsInviteServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let project = project_id(&request.id)?;
        let invitation = self.app.projects.invite(&actor, project, &request.email).await?;
        let name = self.app.projects.detail(&actor, project).await?.view.project.name;
        Ok(invitation_dtos(&self.app, &[(invitation, name)]).await?.remove(0))
    }

    async fn resend_invitation(
        &self,
        context: RequestContext,
        request: InvitationRef,
    ) -> Result<InvitationDto, ProjectsResendInvitationServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let project = project_id(&request.id)?;
        let invitation = id(&request.invitation_id, InvitationId::parse, "invitation")?;
        let invitation = self.app.projects.resend_invitation(&actor, project, invitation).await?;
        let name = self.app.projects.name(project).await?;
        Ok(invitation_dtos(&self.app, &[(invitation, name)]).await?.remove(0))
    }

    async fn cancel_invitation(
        &self,
        context: RequestContext,
        request: InvitationRef,
    ) -> Result<Accepted, ProjectsCancelInvitationServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let invitation = id(&request.invitation_id, InvitationId::parse, "invitation")?;
        self.app
            .projects
            .cancel_invitation(&actor, project_id(&request.id)?, invitation)
            .await?;
        Ok(Accepted { accepted: true })
    }

    async fn remove_member(&self, context: RequestContext, request: MemberRef) -> Result<Accepted, ProjectsRemoveMemberServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let user = id(&request.user_id, UserId::parse, "member")?;
        remove_project_member(&self.app, &actor, project_id(&request.id)?, user).await?;
        Ok(Accepted { accepted: true })
    }

    async fn list_invitations(
        &self,
        context: RequestContext,
        _request: ListInvitationsRequest,
    ) -> Result<InvitationList, ProjectsListInvitationsServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let invitations = named(self.app.projects.invitations_for(&actor).await?);
        Ok(InvitationList {
            invitations: invitation_dtos(&self.app, &invitations).await?,
        })
    }

    async fn accept_invitation(
        &self,
        context: RequestContext,
        request: ProjectIdRequest,
    ) -> Result<ProjectDto, ProjectsAcceptInvitationServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let view = self
            .app
            .projects
            .accept(&actor, id(&request.id, InvitationId::parse, "invitation")?)
            .await?;
        Ok(one_project(&self.app, &view).await?)
    }

    async fn decline_invitation(
        &self,
        context: RequestContext,
        request: ProjectIdRequest,
    ) -> Result<Accepted, ProjectsDeclineInvitationServerError> {
        let actor = self.app.actor(&context.headers).await?;
        self.app
            .projects
            .decline(&actor, id(&request.id, InvitationId::parse, "invitation")?)
            .await?;
        Ok(Accepted { accepted: true })
    }
}

impl WorkspacesApi for Http {
    async fn list_workspaces(
        &self,
        context: RequestContext,
        _request: ListWorkspacesRequest,
    ) -> Result<WorkspaceList, WorkspacesListWorkspacesServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let views = self.app.projects.workspaces(&actor).await?;
        Ok(WorkspaceList {
            workspaces: views.iter().map(workspace_dto).collect(),
        })
    }

    async fn create_workspace(
        &self,
        context: RequestContext,
        request: CreateWorkspace,
    ) -> Result<WorkspaceDto, WorkspacesCreateWorkspaceServerError> {
        let actor = self.app.actor(&context.headers).await?;
        Ok(workspace_dto(&self.app.projects.create_workspace(&actor, &request.name).await?))
    }

    async fn get_workspace(
        &self,
        context: RequestContext,
        request: WorkspaceIdRequest,
    ) -> Result<WorkspaceDetailDto, WorkspacesGetWorkspaceServerError> {
        let actor = self.app.actor(&context.headers).await?;
        Ok(workspace_detail_dto(&self.app, &actor, workspace_id(&request.id)?).await?)
    }

    async fn update_workspace(
        &self,
        context: RequestContext,
        request: UpdateWorkspace,
    ) -> Result<WorkspaceDto, WorkspacesUpdateWorkspaceServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let id = workspace_id(&request.id)?;
        let view = match request.name.as_deref() {
            Some(name) => self.app.projects.rename_workspace(&actor, id, name).await?,
            None => self.app.projects.workspace_detail(&actor, id).await?.view,
        };
        Ok(workspace_dto(&view))
    }

    async fn delete_workspace(
        &self,
        context: RequestContext,
        request: WorkspaceIdRequest,
    ) -> Result<Accepted, WorkspacesDeleteWorkspaceServerError> {
        let actor = self.app.actor(&context.headers).await?;
        delete_workspace(&self.app, &actor, workspace_id(&request.id)?).await?;
        Ok(Accepted { accepted: true })
    }

    async fn invite_to_workspace(
        &self,
        context: RequestContext,
        request: Invite,
    ) -> Result<WorkspaceInvitationDto, WorkspacesInviteToWorkspaceServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let id = workspace_id(&request.id)?;
        let invitation = self.app.projects.invite_to_workspace(&actor, id, &request.email).await?;
        let workspace = self.app.projects.workspace_detail(&actor, id).await?.view.workspace;
        Ok(workspace_invitation_dtos(&self.app, &[(invitation, workspace)]).await?.remove(0))
    }

    async fn resend_workspace_invitation(
        &self,
        context: RequestContext,
        request: InvitationRef,
    ) -> Result<WorkspaceInvitationDto, WorkspacesResendWorkspaceInvitationServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let workspace = workspace_id(&request.id)?;
        let invitation = id(&request.invitation_id, InvitationId::parse, "invitation")?;
        let invitation = self.app.projects.resend_workspace_invitation(&actor, workspace, invitation).await?;
        let workspace = self.app.projects.workspace_detail(&actor, workspace).await?.view.workspace;
        Ok(workspace_invitation_dtos(&self.app, &[(invitation, workspace)]).await?.remove(0))
    }

    async fn cancel_workspace_invitation(
        &self,
        context: RequestContext,
        request: InvitationRef,
    ) -> Result<Accepted, WorkspacesCancelWorkspaceInvitationServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let invitation = id(&request.invitation_id, InvitationId::parse, "invitation")?;
        self.app
            .projects
            .cancel_workspace_invitation(&actor, workspace_id(&request.id)?, invitation)
            .await?;
        Ok(Accepted { accepted: true })
    }

    async fn remove_workspace_member(
        &self,
        context: RequestContext,
        request: MemberRef,
    ) -> Result<Accepted, WorkspacesRemoveWorkspaceMemberServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let user = id(&request.user_id, UserId::parse, "member")?;
        remove_workspace_member(&self.app, &actor, workspace_id(&request.id)?, user).await?;
        Ok(Accepted { accepted: true })
    }

    async fn list_workspace_invitations(
        &self,
        context: RequestContext,
        _request: ListWorkspaceInvitationsRequest,
    ) -> Result<WorkspaceInvitationList, WorkspacesListWorkspaceInvitationsServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let invitations = self.app.projects.workspace_invitations_for(&actor).await?;
        Ok(WorkspaceInvitationList {
            invitations: workspace_invitation_dtos(&self.app, &invitations).await?,
        })
    }

    async fn accept_workspace_invitation(
        &self,
        context: RequestContext,
        request: WorkspaceIdRequest,
    ) -> Result<WorkspaceDto, WorkspacesAcceptWorkspaceInvitationServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let view = self
            .app
            .projects
            .accept_workspace_invitation(&actor, id(&request.id, InvitationId::parse, "invitation")?)
            .await?;
        Ok(workspace_dto(&view))
    }

    async fn decline_workspace_invitation(
        &self,
        context: RequestContext,
        request: WorkspaceIdRequest,
    ) -> Result<Accepted, WorkspacesDeclineWorkspaceInvitationServerError> {
        let actor = self.app.actor(&context.headers).await?;
        self.app
            .projects
            .decline_workspace_invitation(&actor, id(&request.id, InvitationId::parse, "invitation")?)
            .await?;
        Ok(Accepted { accepted: true })
    }
}
