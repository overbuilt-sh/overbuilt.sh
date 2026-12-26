//! Project and workspace use cases. Every one takes the acting person and
//! checks both their membership (not a member: not found) and their
//! credential's grants. Someone is in a project when they were invited to it,
//! or when they're in the workspace it's grouped in.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use futures_util::future::BoxFuture;

pub use super::domain::{
    Color, Invitation, InvitationKind, Membership, Project, RESEND_AFTER, Role, Workspace, WorkspaceInvitation, WorkspaceMember,
};
use crate::contexts::feed::application::{Activity, Feed};
use crate::contexts::people::application::People;
use crate::kernel::{Actor, Error, InvitationId, Permission, ProjectId, Result, UserId, WorkspaceId, invalid};

pub trait ProjectStore: Send + Sync {
    fn insert<'a>(&'a self, project: &'a Project, owner: &'a Membership) -> BoxFuture<'a, anyhow::Result<()>>;
    /// Creates the inbox if the user has none, and returns theirs.
    fn ensure_inbox<'a>(&'a self, inbox: &'a Project, owner: &'a Membership) -> BoxFuture<'a, anyhow::Result<ProjectId>>;
    fn project(&self, id: ProjectId) -> BoxFuture<'_, anyhow::Result<Option<Project>>>;
    fn save<'a>(&'a self, project: &'a Project, now: DateTime<Utc>) -> BoxFuture<'a, anyhow::Result<()>>;
    fn delete(&self, id: ProjectId) -> BoxFuture<'_, anyhow::Result<()>>;
    fn role(&self, project: ProjectId, user: UserId) -> BoxFuture<'_, anyhow::Result<Option<Role>>>;
    fn memberships_of(&self, user: UserId) -> BoxFuture<'_, anyhow::Result<Vec<(Project, Role)>>>;
    fn members(&self, project: ProjectId) -> BoxFuture<'_, anyhow::Result<Vec<Membership>>>;
    fn member_counts<'a>(&'a self, projects: &'a [ProjectId]) -> BoxFuture<'a, anyhow::Result<HashMap<ProjectId, i64>>>;
    /// Adds a member; false if they already were one.
    fn add_member<'a>(&'a self, membership: &'a Membership) -> BoxFuture<'a, anyhow::Result<bool>>;
    fn remove_member(&self, project: ProjectId, user: UserId) -> BoxFuture<'_, anyhow::Result<bool>>;
    /// Saves an invitation; false if that address is already invited.
    fn insert_invitation<'a>(&'a self, invitation: &'a Invitation) -> BoxFuture<'a, anyhow::Result<bool>>;
    fn invitation(&self, id: InvitationId) -> BoxFuture<'_, anyhow::Result<Option<Invitation>>>;
    fn project_invitations(&self, project: ProjectId) -> BoxFuture<'_, anyhow::Result<Vec<Invitation>>>;
    fn invitations_to<'a>(&'a self, email: &'a str) -> BoxFuture<'a, anyhow::Result<Vec<Invitation>>>;
    fn delete_invitation(&self, id: InvitationId) -> BoxFuture<'_, anyhow::Result<bool>>;
    /// Notes that an invitation is being emailed again; false if that was done
    /// less than [`RESEND_AFTER`] ago and went out. One atomic step.
    fn start_resend(&self, kind: InvitationKind, id: InvitationId, now: DateTime<Utc>) -> BoxFuture<'_, anyhow::Result<bool>>;
    fn set_email_failed(&self, kind: InvitationKind, id: InvitationId, failed: bool) -> BoxFuture<'_, anyhow::Result<()>>;

    fn insert_workspace<'a>(&'a self, workspace: &'a Workspace, owner: &'a WorkspaceMember) -> BoxFuture<'a, anyhow::Result<()>>;
    fn workspace(&self, id: WorkspaceId) -> BoxFuture<'_, anyhow::Result<Option<Workspace>>>;
    fn save_workspace<'a>(&'a self, workspace: &'a Workspace, now: DateTime<Utc>) -> BoxFuture<'a, anyhow::Result<()>>;
    /// Deletes the workspace; its projects move back to the top level.
    fn delete_workspace(&self, id: WorkspaceId) -> BoxFuture<'_, anyhow::Result<()>>;
    fn workspace_role(&self, workspace: WorkspaceId, user: UserId) -> BoxFuture<'_, anyhow::Result<Option<Role>>>;
    fn workspaces_of(&self, user: UserId) -> BoxFuture<'_, anyhow::Result<Vec<(Workspace, Role)>>>;
    fn workspace_members(&self, workspace: WorkspaceId) -> BoxFuture<'_, anyhow::Result<Vec<WorkspaceMember>>>;
    fn workspace_member_counts<'a>(&'a self, workspaces: &'a [WorkspaceId]) -> BoxFuture<'a, anyhow::Result<HashMap<WorkspaceId, i64>>>;
    fn workspace_projects(&self, workspace: WorkspaceId) -> BoxFuture<'_, anyhow::Result<Vec<ProjectId>>>;
    /// Adds a member; false if they already were one.
    fn add_workspace_member<'a>(&'a self, member: &'a WorkspaceMember) -> BoxFuture<'a, anyhow::Result<bool>>;
    fn remove_workspace_member(&self, workspace: WorkspaceId, user: UserId) -> BoxFuture<'_, anyhow::Result<bool>>;
    /// Saves an invitation; false if that address is already invited.
    fn insert_workspace_invitation<'a>(&'a self, invitation: &'a WorkspaceInvitation) -> BoxFuture<'a, anyhow::Result<bool>>;
    fn workspace_invitation(&self, id: InvitationId) -> BoxFuture<'_, anyhow::Result<Option<WorkspaceInvitation>>>;
    fn workspace_invitations(&self, workspace: WorkspaceId) -> BoxFuture<'_, anyhow::Result<Vec<WorkspaceInvitation>>>;
    fn workspace_invitations_to<'a>(&'a self, email: &'a str) -> BoxFuture<'a, anyhow::Result<Vec<WorkspaceInvitation>>>;
    fn delete_workspace_invitation(&self, id: InvitationId) -> BoxFuture<'_, anyhow::Result<bool>>;
}

/// A project as one member sees it.
#[derive(Debug, Clone)]
pub struct ProjectView {
    pub project: Project,
    pub role: Role,
    pub member_count: i64,
    /// The workspace it's grouped in, if the viewer is in that workspace too.
    /// Someone it was shared with directly sees it at the top level.
    pub workspace: Option<WorkspaceId>,
}

/// A workspace as one member sees it.
#[derive(Debug, Clone)]
pub struct WorkspaceView {
    pub workspace: Workspace,
    pub role: Role,
    pub member_count: i64,
}

pub struct WorkspaceDetail {
    pub view: WorkspaceView,
    pub members: Vec<WorkspaceMember>,
    /// Only for the owner.
    pub invitations: Vec<WorkspaceInvitation>,
}

pub struct ProjectDetail {
    pub view: ProjectView,
    pub members: Vec<Membership>,
    /// Only for the owner.
    pub invitations: Vec<Invitation>,
}

#[derive(Default)]
pub struct ProjectChanges {
    pub name: Option<String>,
    pub description: Option<String>,
    pub color: Option<String>,
    pub archived: Option<bool>,
    /// Some(None) moves it out of its workspace.
    pub workspace: Option<Option<WorkspaceId>>,
}

pub struct Projects {
    store: Arc<dyn ProjectStore>,
    people: Arc<People>,
    feed: Arc<Feed>,
    mailer: kit::mail::Mailer,
    /// The tasks web app, for links in emails.
    app_url: String,
    inboxes: Mutex<HashMap<UserId, ProjectId>>,
}

impl Projects {
    pub fn new(store: Arc<dyn ProjectStore>, people: Arc<People>, feed: Arc<Feed>, mailer: kit::mail::Mailer, app_url: String) -> Self {
        Self {
            store,
            people,
            feed,
            mailer,
            app_url: app_url.trim_end_matches('/').to_owned(),
            inboxes: Mutex::default(),
        }
    }

    /// The actor's inbox, created on first use.
    pub async fn inbox(&self, actor: &Actor) -> Result<ProjectId> {
        if let Some(id) = self.inboxes.lock().expect("inbox cache lock").get(&actor.user) {
            return Ok(*id);
        }
        let now = Utc::now();
        let inbox = Project::inbox(actor.user, now);
        let owner = Membership::direct(inbox.id, actor.user, Role::Owner, now);
        let id = self.store.ensure_inbox(&inbox, &owner).await?;
        self.inboxes.lock().expect("inbox cache lock").insert(actor.user, id);
        Ok(id)
    }

    /// The project and the actor's role in it, if they're a member and their
    /// credential grants `permission` on it.
    pub async fn access(&self, actor: &Actor, id: ProjectId, permission: Permission) -> Result<(Project, Role)> {
        let role = self.store.role(id, actor.user).await?.ok_or(Error::NotFound("project"))?;
        let project = self.store.project(id).await?.ok_or(Error::NotFound("project"))?;
        actor.require(permission, id)?;
        Ok((project, role))
    }

    /// The projects the actor is in that their credential grants `permission` on.
    pub async fn visible(&self, actor: &Actor, permission: Permission) -> Result<Vec<(Project, Role)>> {
        self.inbox(actor).await?;
        let grant = actor.grant(permission);
        Ok(self
            .store
            .memberships_of(actor.user)
            .await?
            .into_iter()
            .filter(|(project, _)| grant.includes(project.id))
            .collect())
    }

    pub async fn list(&self, actor: &Actor, include_archived: bool) -> Result<Vec<ProjectView>> {
        let mut projects: Vec<(Project, Role)> = self
            .visible(actor, Permission::ProjectsRead)
            .await?
            .into_iter()
            .filter(|(project, _)| include_archived || project.archived_at.is_none())
            .collect();
        // The inbox first, then by name.
        projects.sort_by(|(a, _), (b, _)| {
            b.is_inbox()
                .cmp(&a.is_inbox())
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        self.views(actor.user, projects).await
    }

    pub async fn view(&self, viewer: UserId, project: Project, role: Role) -> Result<ProjectView> {
        Ok(self.views(viewer, vec![(project, role)]).await?.remove(0))
    }

    async fn views(&self, viewer: UserId, projects: Vec<(Project, Role)>) -> Result<Vec<ProjectView>> {
        let ids: Vec<ProjectId> = projects.iter().map(|(project, _)| project.id).collect();
        let counts = self.store.member_counts(&ids).await?;
        let mine: Vec<WorkspaceId> = if projects.iter().any(|(project, _)| project.workspace.is_some()) {
            self.store
                .workspaces_of(viewer)
                .await?
                .into_iter()
                .map(|(workspace, _)| workspace.id)
                .collect()
        } else {
            Vec::new()
        };
        Ok(projects
            .into_iter()
            .map(|(project, role)| {
                let member_count = counts.get(&project.id).copied().unwrap_or(1);
                let workspace = project.workspace.filter(|id| mine.contains(id));
                ProjectView {
                    project,
                    role,
                    member_count,
                    workspace,
                }
            })
            .collect())
    }

    pub async fn create(
        &self,
        actor: &Actor,
        name: &str,
        description: &str,
        color: Option<&str>,
        workspace: Option<WorkspaceId>,
    ) -> Result<ProjectView> {
        actor.require_everywhere(Permission::ProjectsEdit)?;
        let now = Utc::now();
        let color = color.map(Color::parse).transpose()?.unwrap_or(Color::Blue);
        let mut project = Project::create(actor.user, name, description, color, now)?;
        if let Some(workspace) = workspace {
            // Anyone in a workspace can add projects to it.
            self.workspace_access(actor, workspace).await?;
            project.move_to(Some(workspace))?;
        }
        let owner = Membership::direct(project.id, actor.user, Role::Owner, now);
        self.store.insert(&project, &owner).await?;
        self.feed
            .record(Activity::new(
                project.id,
                None,
                actor.user,
                "project.created",
                format!("created the project “{}”", project.name),
                now,
            ))
            .await?;
        self.view(actor.user, project, Role::Owner).await
    }

    pub async fn detail(&self, actor: &Actor, id: ProjectId) -> Result<ProjectDetail> {
        let (project, role) = self.access(actor, id, Permission::ProjectsRead).await?;
        let members = self.store.members(id).await?;
        let invitations = if role == Role::Owner {
            self.store.project_invitations(id).await?
        } else {
            Vec::new()
        };
        let mut view = self.view(actor.user, project, role).await?;
        view.member_count = i64::try_from(members.len()).unwrap_or(i64::MAX);
        Ok(ProjectDetail {
            view,
            members,
            invitations,
        })
    }

    pub async fn update(&self, actor: &Actor, id: ProjectId, changes: ProjectChanges) -> Result<ProjectView> {
        let (mut project, role) = self.access(actor, id, Permission::ProjectsEdit).await?;
        // Members work in a project; its settings are the owner's.
        if role != Role::Owner {
            return Err(Error::Forbidden(
                "only the owner can change a project's name, description, color or archive it".into(),
            ));
        }
        let now = Utc::now();
        let mut log = Vec::new();
        if let Some(name) = changes.name.as_deref().filter(|name| name.trim() != project.name) {
            let old = project.name.clone();
            project.rename(name)?;
            log.push(("project.renamed", format!("renamed the project from “{old}” to “{}”", project.name)));
        }
        if let Some(description) = &changes.description {
            project.describe(description)?;
        }
        if let Some(color) = &changes.color {
            project.color = Color::parse(color)?;
        }
        if let Some(workspace) = changes.workspace.filter(|workspace| *workspace != project.workspace) {
            if let Some(id) = workspace {
                // You can only put a project in a workspace you're in.
                self.workspace_access(actor, id).await?;
            }
            project.move_to(workspace)?;
        }
        if let Some(archived) = changes.archived.filter(|archived| *archived != project.archived_at.is_some()) {
            project.set_archived(archived, now)?;
            log.push(if archived {
                ("project.archived", "archived the project".into())
            } else {
                ("project.restored", "restored the project".into())
            });
        }
        self.store.save(&project, now).await?;
        for (kind, summary) in log {
            self.feed.record(Activity::new(id, None, actor.user, kind, summary, now)).await?;
        }
        self.view(actor.user, project, role).await
    }

    pub async fn delete(&self, actor: &Actor, id: ProjectId) -> Result<()> {
        let (project, role) = self.access(actor, id, Permission::ProjectsEdit).await?;
        project.not_inbox("deleted")?;
        if role != Role::Owner {
            return Err(Error::Forbidden("only the owner can delete a project".into()));
        }
        Ok(self.store.delete(id).await?)
    }

    pub async fn invite(&self, actor: &Actor, id: ProjectId, email: &str) -> Result<Invitation> {
        let (project, role) = self.access(actor, id, Permission::ProjectsEdit).await?;
        project.not_inbox("shared")?;
        if role != Role::Owner {
            return Err(Error::Forbidden("only the owner can invite people".into()));
        }
        let now = Utc::now();
        let mut invitation = Invitation::new(id, email, actor.user, now)?;
        let members = self.store.members(id).await?;
        let people = self.people.many(members.iter().map(|member| member.user)).await?;
        if people.values().any(|person| invitation.is_for(&person.email)) {
            return Err(invalid(format!("{} is already a member", invitation.email)));
        }
        if !self.store.insert_invitation(&invitation).await? {
            return Err(invalid(format!("{} is already invited", invitation.email)));
        }
        self.feed
            .record(Activity::new(
                id,
                None,
                actor.user,
                "member.invited",
                format!("invited {}", invitation.email),
                now,
            ))
            .await?;
        invitation.email_failed = self.email_invitation(actor, &invitation, &project).await?;
        Ok(invitation)
    }

    /// Emails a pending invitation again.
    pub async fn resend_invitation(&self, actor: &Actor, project: ProjectId, id: InvitationId) -> Result<Invitation> {
        let (project, role) = self.access(actor, project, Permission::ProjectsEdit).await?;
        if role != Role::Owner {
            return Err(Error::Forbidden("only the owner can invite people".into()));
        }
        let mut invitation = match self.store.invitation(id).await? {
            Some(found) if found.project == project.id => found,
            _ => return Err(Error::NotFound("invitation")),
        };
        invitation.emailed_at = self.start_resend(InvitationKind::Project, id).await?;
        invitation.email_failed = self.email_invitation(actor, &invitation, &project).await?;
        Ok(invitation)
    }

    async fn email_invitation(&self, actor: &Actor, invitation: &Invitation, project: &Project) -> Result<bool> {
        let what = format!("the project “{}” on Overbuilt Tasks.", project.name);
        self.send_invitation(
            actor,
            InvitationKind::Project,
            invitation.id,
            &invitation.email,
            &project.name,
            &what,
        )
        .await
    }

    async fn start_resend(&self, kind: InvitationKind, id: InvitationId) -> Result<DateTime<Utc>> {
        let now = Utc::now();
        if self.store.start_resend(kind, id, now).await? {
            Ok(now)
        } else {
            Err(invalid("that was just emailed; wait a minute before sending it again"))
        }
    }

    /// Emails an invitation. True if it didn't go out: the invitation stands,
    /// and they'll see it when they sign in, but its sender should know.
    async fn send_invitation(
        &self,
        actor: &Actor,
        kind: InvitationKind,
        id: InvitationId,
        to: &str,
        name: &str,
        what: &str,
    ) -> Result<bool> {
        let message = kit::mail::Template::new(format!("{} invited you to {name}", actor.display_name))
            .text(format!("{} ({}) invited you to {what}", actor.display_name, actor.email))
            .text(format!(
                "Sign in as {to} to accept. If you don't have an account yet, signing up with that address works too."
            ))
            .button("View the invitation", format!("{}/", self.app_url))
            .note("If you don't know them, you can ignore this email.")
            .message(to, format!("{} invited you to “{name}” on Overbuilt Tasks", actor.display_name));
        let failed = match self.mailer.send(message).await {
            Ok(()) => false,
            Err(error) => {
                tracing::warn!(%error, "couldn't email an invitation");
                true
            }
        };
        self.store.set_email_failed(kind, id, failed).await?;
        Ok(failed)
    }

    pub async fn cancel_invitation(&self, actor: &Actor, project: ProjectId, invitation: InvitationId) -> Result<()> {
        let (_, role) = self.access(actor, project, Permission::ProjectsEdit).await?;
        if role != Role::Owner {
            return Err(Error::Forbidden("only the owner can cancel invitations".into()));
        }
        match self.store.invitation(invitation).await? {
            Some(found) if found.project == project => {
                self.store.delete_invitation(invitation).await?;
                Ok(())
            }
            _ => Err(Error::NotFound("invitation")),
        }
    }

    /// Removes a member (the owner can), or leaves (anyone but the owner can).
    pub async fn remove_member(&self, actor: &Actor, project: ProjectId, user: UserId) -> Result<()> {
        let (_, role) = self.access(actor, project, Permission::ProjectsEdit).await?;
        let leaving = user == actor.user;
        if leaving && role == Role::Owner {
            return Err(invalid("the owner can't leave; delete the project instead"));
        }
        if !leaving && role != Role::Owner {
            return Err(Error::Forbidden("only the owner can remove members".into()));
        }
        if !self.store.remove_member(project, user).await? {
            return Err(Error::NotFound("member"));
        }
        let now = Utc::now();
        let summary = if leaving {
            "left the project".to_owned()
        } else {
            format!("removed {}", self.people.one(user).await?.display_name)
        };
        self.feed
            .record(Activity::new(
                project,
                None,
                actor.user,
                if leaving { "member.left" } else { "member.removed" },
                summary,
                now,
            ))
            .await?;
        Ok(())
    }

    /// Invitations to the actor's address, once it's verified, with their projects.
    pub async fn invitations_for(&self, actor: &Actor) -> Result<Vec<(Invitation, Project)>> {
        actor.require_everywhere(Permission::ProjectsRead)?;
        if !actor.email_verified {
            return Ok(Vec::new());
        }
        let mut found = Vec::new();
        for invitation in self.store.invitations_to(&actor.email.to_lowercase()).await? {
            if let Some(project) = self.store.project(invitation.project).await? {
                found.push((invitation, project));
            }
        }
        Ok(found)
    }

    pub async fn accept(&self, actor: &Actor, id: InvitationId) -> Result<ProjectView> {
        actor.require_everywhere(Permission::ProjectsEdit)?;
        let invitation = self.invitation_for(actor, id).await?;
        let now = Utc::now();
        let membership = Membership::direct(invitation.project, actor.user, Role::Member, now);
        if self.store.add_member(&membership).await? {
            self.feed
                .record(Activity::new(
                    invitation.project,
                    None,
                    actor.user,
                    "member.joined",
                    "joined the project",
                    now,
                ))
                .await?;
        }
        self.store.delete_invitation(id).await?;
        let (project, role) = self.access(actor, invitation.project, Permission::ProjectsRead).await?;
        self.view(actor.user, project, role).await
    }

    pub async fn decline(&self, actor: &Actor, id: InvitationId) -> Result<()> {
        actor.require_everywhere(Permission::ProjectsEdit)?;
        self.invitation_for(actor, id).await?;
        self.store.delete_invitation(id).await?;
        Ok(())
    }

    async fn invitation_for(&self, actor: &Actor, id: InvitationId) -> Result<Invitation> {
        self.store
            .invitation(id)
            .await?
            .filter(|invitation| actor.email_verified && invitation.is_for(&actor.email))
            .ok_or(Error::NotFound("invitation"))
    }

    /// A project's name, for messages sent on no one's behalf (reminders).
    pub async fn name(&self, id: ProjectId) -> Result<String> {
        Ok(self.store.project(id).await?.map(|project| project.name).unwrap_or_default())
    }

    /// Everyone in the project, for notifications and assignment checks.
    pub async fn members(&self, project: ProjectId) -> Result<Vec<Membership>> {
        Ok(self.store.members(project).await?)
    }

    /* ---------- Workspaces ---------- */

    /// The workspace and the actor's role in it, if they're in it.
    async fn workspace_access(&self, actor: &Actor, id: WorkspaceId) -> Result<(Workspace, Role)> {
        let role = self
            .store
            .workspace_role(id, actor.user)
            .await?
            .ok_or(Error::NotFound("workspace"))?;
        let workspace = self.store.workspace(id).await?.ok_or(Error::NotFound("workspace"))?;
        Ok((workspace, role))
    }

    async fn owned_workspace(&self, actor: &Actor, id: WorkspaceId, what: &str) -> Result<Workspace> {
        actor.require_everywhere(Permission::ProjectsEdit)?;
        let (workspace, role) = self.workspace_access(actor, id).await?;
        if role != Role::Owner {
            return Err(Error::Forbidden(format!("only the workspace's owner can {what}")));
        }
        Ok(workspace)
    }

    async fn workspace_views(&self, workspaces: Vec<(Workspace, Role)>) -> Result<Vec<WorkspaceView>> {
        let ids: Vec<WorkspaceId> = workspaces.iter().map(|(workspace, _)| workspace.id).collect();
        let counts = self.store.workspace_member_counts(&ids).await?;
        Ok(workspaces
            .into_iter()
            .map(|(workspace, role)| WorkspaceView {
                member_count: counts.get(&workspace.id).copied().unwrap_or(1),
                workspace,
                role,
            })
            .collect())
    }

    /// The actor's workspaces, by name. A token limited to some projects sees none.
    pub async fn workspaces(&self, actor: &Actor) -> Result<Vec<WorkspaceView>> {
        if !actor.may_everywhere(Permission::ProjectsRead) {
            return Ok(Vec::new());
        }
        let mut workspaces = self.store.workspaces_of(actor.user).await?;
        workspaces.sort_by_key(|(a, _)| a.name.to_lowercase());
        self.workspace_views(workspaces).await
    }

    pub async fn create_workspace(&self, actor: &Actor, name: &str) -> Result<WorkspaceView> {
        actor.require_everywhere(Permission::ProjectsEdit)?;
        let now = Utc::now();
        let workspace = Workspace::create(actor.user, name, now)?;
        let owner = WorkspaceMember {
            workspace: workspace.id,
            user: actor.user,
            role: Role::Owner,
            joined_at: now,
        };
        self.store.insert_workspace(&workspace, &owner).await?;
        Ok(WorkspaceView {
            workspace,
            role: Role::Owner,
            member_count: 1,
        })
    }

    pub async fn workspace_detail(&self, actor: &Actor, id: WorkspaceId) -> Result<WorkspaceDetail> {
        actor.require_everywhere(Permission::ProjectsRead)?;
        let (workspace, role) = self.workspace_access(actor, id).await?;
        let members = self.store.workspace_members(id).await?;
        let invitations = if role == Role::Owner {
            self.store.workspace_invitations(id).await?
        } else {
            Vec::new()
        };
        Ok(WorkspaceDetail {
            view: WorkspaceView {
                member_count: i64::try_from(members.len()).unwrap_or(i64::MAX),
                workspace,
                role,
            },
            members,
            invitations,
        })
    }

    pub async fn rename_workspace(&self, actor: &Actor, id: WorkspaceId, name: &str) -> Result<WorkspaceView> {
        let mut workspace = self.owned_workspace(actor, id, "rename it").await?;
        workspace.rename(name)?;
        self.store.save_workspace(&workspace, Utc::now()).await?;
        Ok(self.workspace_views(vec![(workspace, Role::Owner)]).await?.remove(0))
    }

    /// Deletes the workspace. Its projects aren't deleted: they move back to the top level.
    pub async fn delete_workspace(&self, actor: &Actor, id: WorkspaceId) -> Result<()> {
        self.owned_workspace(actor, id, "delete it").await?;
        Ok(self.store.delete_workspace(id).await?)
    }

    /// The projects grouped in a workspace, for cleaning up after someone leaves it.
    pub async fn workspace_projects(&self, id: WorkspaceId) -> Result<Vec<ProjectId>> {
        Ok(self.store.workspace_projects(id).await?)
    }

    pub async fn invite_to_workspace(&self, actor: &Actor, id: WorkspaceId, email: &str) -> Result<WorkspaceInvitation> {
        let workspace = self.owned_workspace(actor, id, "invite people").await?;
        let mut invitation = WorkspaceInvitation::new(id, email, actor.user, Utc::now())?;
        let members = self.store.workspace_members(id).await?;
        let people = self.people.many(members.iter().map(|member| member.user)).await?;
        if people.values().any(|person| invitation.is_for(&person.email)) {
            return Err(invalid(format!("{} is already in this workspace", invitation.email)));
        }
        if !self.store.insert_workspace_invitation(&invitation).await? {
            return Err(invalid(format!("{} is already invited", invitation.email)));
        }
        invitation.email_failed = self.email_workspace_invitation(actor, &invitation, &workspace).await?;
        Ok(invitation)
    }

    /// Emails a pending workspace invitation again.
    pub async fn resend_workspace_invitation(
        &self,
        actor: &Actor,
        workspace: WorkspaceId,
        id: InvitationId,
    ) -> Result<WorkspaceInvitation> {
        let workspace = self.owned_workspace(actor, workspace, "invite people").await?;
        let mut invitation = match self.store.workspace_invitation(id).await? {
            Some(found) if found.workspace == workspace.id => found,
            _ => return Err(Error::NotFound("invitation")),
        };
        invitation.emailed_at = self.start_resend(InvitationKind::Workspace, id).await?;
        invitation.email_failed = self.email_workspace_invitation(actor, &invitation, &workspace).await?;
        Ok(invitation)
    }

    async fn email_workspace_invitation(&self, actor: &Actor, invitation: &WorkspaceInvitation, workspace: &Workspace) -> Result<bool> {
        let what = format!("the workspace “{}” on Overbuilt Tasks, with every project in it.", workspace.name);
        self.send_invitation(
            actor,
            InvitationKind::Workspace,
            invitation.id,
            &invitation.email,
            &workspace.name,
            &what,
        )
        .await
    }

    pub async fn cancel_workspace_invitation(&self, actor: &Actor, workspace: WorkspaceId, invitation: InvitationId) -> Result<()> {
        self.owned_workspace(actor, workspace, "cancel invitations").await?;
        match self.store.workspace_invitation(invitation).await? {
            Some(found) if found.workspace == workspace => {
                self.store.delete_workspace_invitation(invitation).await?;
                Ok(())
            }
            _ => Err(Error::NotFound("invitation")),
        }
    }

    /// Removes a member (the owner can), or leaves (anyone but the owner can).
    pub async fn remove_workspace_member(&self, actor: &Actor, workspace: WorkspaceId, user: UserId) -> Result<()> {
        actor.require_everywhere(Permission::ProjectsEdit)?;
        let (_, role) = self.workspace_access(actor, workspace).await?;
        let leaving = user == actor.user;
        if leaving && role == Role::Owner {
            return Err(invalid("the owner can't leave; delete the workspace instead"));
        }
        if !leaving && role != Role::Owner {
            return Err(Error::Forbidden("only the workspace's owner can remove members".into()));
        }
        if !self.store.remove_workspace_member(workspace, user).await? {
            return Err(Error::NotFound("member"));
        }
        Ok(())
    }

    /// Whether someone can still reach a project, directly or through a workspace.
    pub async fn is_member(&self, project: ProjectId, user: UserId) -> Result<bool> {
        Ok(self.store.role(project, user).await?.is_some())
    }

    /// Workspace invitations to the actor's address, once it's verified.
    pub async fn workspace_invitations_for(&self, actor: &Actor) -> Result<Vec<(WorkspaceInvitation, Workspace)>> {
        actor.require_everywhere(Permission::ProjectsRead)?;
        if !actor.email_verified {
            return Ok(Vec::new());
        }
        let mut found = Vec::new();
        for invitation in self.store.workspace_invitations_to(&actor.email.to_lowercase()).await? {
            if let Some(workspace) = self.store.workspace(invitation.workspace).await? {
                found.push((invitation, workspace));
            }
        }
        Ok(found)
    }

    pub async fn accept_workspace_invitation(&self, actor: &Actor, id: InvitationId) -> Result<WorkspaceView> {
        actor.require_everywhere(Permission::ProjectsEdit)?;
        let invitation = self.workspace_invitation_for(actor, id).await?;
        let member = WorkspaceMember {
            workspace: invitation.workspace,
            user: actor.user,
            role: Role::Member,
            joined_at: Utc::now(),
        };
        self.store.add_workspace_member(&member).await?;
        self.store.delete_workspace_invitation(id).await?;
        let (workspace, role) = self.workspace_access(actor, invitation.workspace).await?;
        Ok(self.workspace_views(vec![(workspace, role)]).await?.remove(0))
    }

    pub async fn decline_workspace_invitation(&self, actor: &Actor, id: InvitationId) -> Result<()> {
        actor.require_everywhere(Permission::ProjectsEdit)?;
        self.workspace_invitation_for(actor, id).await?;
        self.store.delete_workspace_invitation(id).await?;
        Ok(())
    }

    async fn workspace_invitation_for(&self, actor: &Actor, id: InvitationId) -> Result<WorkspaceInvitation> {
        self.store
            .workspace_invitation(id)
            .await?
            .filter(|invitation| actor.email_verified && invitation.is_for(&actor.email))
            .ok_or(Error::NotFound("invitation"))
    }
}
