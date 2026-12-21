//! Project use cases. Every one takes the acting person and checks both their
//! membership (not a member: not found) and their credential's grants.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use futures_util::future::BoxFuture;

pub use super::domain::{Color, Invitation, Membership, Project, Role};
use crate::contexts::feed::application::{Activity, Feed};
use crate::contexts::people::application::People;
use crate::kernel::{Actor, Error, InvitationId, Permission, ProjectId, Result, UserId, invalid};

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
}

/// A project as one member sees it.
#[derive(Debug, Clone)]
pub struct ProjectView {
    pub project: Project,
    pub role: Role,
    pub member_count: i64,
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
        let owner = Membership {
            project: inbox.id,
            user: actor.user,
            role: Role::Owner,
            joined_at: now,
        };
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
        self.views(projects).await
    }

    pub async fn view(&self, project: Project, role: Role) -> Result<ProjectView> {
        Ok(self.views(vec![(project, role)]).await?.remove(0))
    }

    async fn views(&self, projects: Vec<(Project, Role)>) -> Result<Vec<ProjectView>> {
        let ids: Vec<ProjectId> = projects.iter().map(|(project, _)| project.id).collect();
        let counts = self.store.member_counts(&ids).await?;
        Ok(projects
            .into_iter()
            .map(|(project, role)| {
                let member_count = counts.get(&project.id).copied().unwrap_or(1);
                ProjectView {
                    project,
                    role,
                    member_count,
                }
            })
            .collect())
    }

    pub async fn create(&self, actor: &Actor, name: &str, description: &str, color: Option<&str>) -> Result<ProjectView> {
        actor.require_everywhere(Permission::ProjectsEdit)?;
        let now = Utc::now();
        let color = color.map(Color::parse).transpose()?.unwrap_or(Color::Blue);
        let project = Project::create(actor.user, name, description, color, now)?;
        let owner = Membership {
            project: project.id,
            user: actor.user,
            role: Role::Owner,
            joined_at: now,
        };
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
        Ok(ProjectView {
            project,
            role: Role::Owner,
            member_count: 1,
        })
    }

    pub async fn detail(&self, actor: &Actor, id: ProjectId) -> Result<ProjectDetail> {
        let (project, role) = self.access(actor, id, Permission::ProjectsRead).await?;
        let members = self.store.members(id).await?;
        let invitations = if role == Role::Owner {
            self.store.project_invitations(id).await?
        } else {
            Vec::new()
        };
        let member_count = i64::try_from(members.len()).unwrap_or(i64::MAX);
        Ok(ProjectDetail {
            view: ProjectView {
                project,
                role,
                member_count,
            },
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
        self.view(project, role).await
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
        let invitation = Invitation::new(id, email, actor.user, now)?;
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
        let message = kit::mail::Template::new(format!("{} invited you to {}", actor.display_name, project.name))
            .text(format!(
                "{} ({}) invited you to the project “{}” on Overbuilt Tasks.",
                actor.display_name, actor.email, project.name
            ))
            .text("Sign in with this email address to accept. If you don't have an account yet, signing up with it works too.")
            .button("View the invitation", format!("{}/invitations", self.app_url))
            .note("If you don't know them, you can ignore this email.")
            .message(
                invitation.email.clone(),
                format!("{} invited you to “{}” on Overbuilt Tasks", actor.display_name, project.name),
            );
        if let Err(error) = self.mailer.send(message).await {
            // The invitation stands; they'll see it when they sign in.
            tracing::warn!(%error, "couldn't email an invitation");
        }
        Ok(invitation)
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
        let membership = Membership {
            project: invitation.project,
            user: actor.user,
            role: Role::Member,
            joined_at: now,
        };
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
        self.view(project, role).await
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
}
