use std::sync::Arc;

use contracts::tasks::v1::server::{
    Projects as ProjectsApi, ProjectsAcceptInvitationServerError, ProjectsCancelInvitationServerError, ProjectsCreateProjectServerError,
    ProjectsDeclineInvitationServerError, ProjectsDeleteProjectServerError, ProjectsGetProjectServerError, ProjectsInviteServerError,
    ProjectsListInvitationsServerError, ProjectsListProjectsServerError, ProjectsRemoveMemberServerError, ProjectsUpdateProjectServerError,
    RequestContext, projects_router,
};
use contracts::tasks::v1::types::{
    Accepted, CreateProject, Invitation as InvitationDto, InvitationList, InvitationRef, Invite, ListInvitationsRequest,
    ListProjectsRequest, Member as MemberDto, MemberRef, Project as ProjectDto, ProjectDetail as ProjectDetailDto,
    ProjectId as ProjectIdRequest, ProjectList, UpdateProject,
};

use super::application::{Invitation, Project, ProjectChanges, ProjectView};
use crate::App;
use crate::http::{failures, id, person, timestamp};
use crate::kernel::{InvitationId, ProjectId, Result, UserId};

failures!(
    ProjectsListProjectsServerError,
    ProjectsCreateProjectServerError,
    ProjectsGetProjectServerError,
    ProjectsUpdateProjectServerError,
    ProjectsDeleteProjectServerError,
    ProjectsInviteServerError,
    ProjectsCancelInvitationServerError,
    ProjectsRemoveMemberServerError,
    ProjectsListInvitationsServerError,
    ProjectsAcceptInvitationServerError,
    ProjectsDeclineInvitationServerError,
);

pub fn router(app: Arc<App>) -> axum::Router {
    projects_router(Arc::new(Http { app }))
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
        color: project.color.as_str().to_owned(),
        is_inbox: project.is_inbox(),
        role: view.role.as_str().to_owned(),
        member_count: i32::try_from(view.member_count).unwrap_or(i32::MAX),
        open_task_count: i32::try_from(open_task_count).unwrap_or(i32::MAX),
        archived: project.archived_at.is_some(),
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
        let detail = self.app.projects.detail(&actor, project_id(&request.id)?).await?;
        let people = self.app.people.many(detail.members.iter().map(|member| member.user)).await?;
        let members = detail
            .members
            .iter()
            .map(|member| MemberDto {
                person: people.get(&member.user).map(|found| Box::new(person(found))),
                role: member.role.as_str().to_owned(),
                joined_at: timestamp(member.joined_at),
            })
            .collect();
        let named: Vec<(Invitation, String)> = detail
            .invitations
            .iter()
            .map(|invitation| (invitation.clone(), detail.view.project.name.clone()))
            .collect();
        Ok(ProjectDetailDto {
            project: Some(Box::new(one_project(&self.app, &detail.view).await?)),
            members,
            invitations: invitation_dtos(&self.app, &named).await?,
        })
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
        let project = project_id(&request.id)?;
        let user = id(&request.user_id, UserId::parse, "member")?;
        self.app.projects.remove_member(&actor, project, user).await?;
        self.app.tasks.unassign(project, user).await?;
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
