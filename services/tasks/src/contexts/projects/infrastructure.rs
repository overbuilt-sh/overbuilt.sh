use std::collections::HashMap;

use anyhow::Context as _;
use chrono::{DateTime, Utc};
use futures_util::future::BoxFuture;
use sqlx::PgPool;
use uuid::Uuid;

use super::application::{
    Color, Invitation, InvitationKind, Membership, Project, ProjectStore, RESEND_AFTER, Role, Workspace, WorkspaceInvitation,
    WorkspaceMember,
};
use crate::kernel::{InvitationId, ProjectId, UserId, WorkspaceId};

pub struct PgProjects {
    db: PgPool,
}

impl PgProjects {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

#[derive(sqlx::FromRow)]
struct ProjectRow {
    id: Uuid,
    name: String,
    description: String,
    color: String,
    owner_id: Uuid,
    inbox_of: Option<Uuid>,
    workspace_id: Option<Uuid>,
    archived_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl ProjectRow {
    fn into_project(self) -> anyhow::Result<Project> {
        Ok(Project {
            id: ProjectId::from_uuid(self.id),
            name: self.name,
            description: self.description,
            color: Color::parse(&self.color).ok().context("stored color is unknown")?,
            owner: UserId::from_uuid(self.owner_id),
            inbox_of: self.inbox_of.map(UserId::from_uuid),
            workspace: self.workspace_id.map(WorkspaceId::from_uuid),
            archived_at: self.archived_at,
            created_at: self.created_at,
        })
    }
}

fn role(raw: &str) -> anyhow::Result<Role> {
    Role::parse(raw).context("stored role is unknown")
}

type InvitationRow = (Uuid, Uuid, String, Uuid, DateTime<Utc>, Option<DateTime<Utc>>, bool);

fn invitation((id, project, email, invited_by, created_at, emailed_at, email_failed): InvitationRow) -> Invitation {
    Invitation {
        id: InvitationId::from_uuid(id),
        project: ProjectId::from_uuid(project),
        email,
        invited_by: UserId::from_uuid(invited_by),
        created_at,
        emailed_at: emailed_at.unwrap_or(created_at),
        email_failed,
    }
}

const PROJECT: &str =
    "SELECT p.id, p.name, p.description, p.color, p.owner_id, p.inbox_of, p.workspace_id, p.archived_at, p.created_at FROM projects p";

/// Everyone in a project: its members, then (as members) everyone in its
/// workspace. `pref` ranks a direct membership first when someone is both.
const ACCESS: &str = "SELECT m.project_id, m.user_id, m.role, m.joined_at, false AS via_workspace, 0 AS pref FROM memberships m
     UNION ALL
     SELECT p.id, w.user_id, 'member', w.joined_at, true, 1 FROM projects p JOIN workspace_members w ON w.workspace_id = p.workspace_id";
fn invitations_table(kind: InvitationKind) -> &'static str {
    match kind {
        InvitationKind::Project => "invitations",
        InvitationKind::Workspace => "workspace_invitations",
    }
}

const INVITATION: &str = "SELECT id, project_id, email, invited_by, created_at, emailed_at, email_failed FROM invitations";

async fn insert_project(transaction: &mut sqlx::PgConnection, project: &Project, owner: &Membership) -> anyhow::Result<bool> {
    let inserted = sqlx::query(
        "INSERT INTO projects (id, name, description, color, owner_id, inbox_of, workspace_id, archived_at, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9) ON CONFLICT (inbox_of) DO NOTHING",
    )
    .bind(project.id.as_uuid())
    .bind(&project.name)
    .bind(&project.description)
    .bind(project.color.name())
    .bind(project.owner.as_uuid())
    .bind(project.inbox_of.map(UserId::as_uuid))
    .bind(project.workspace.map(WorkspaceId::as_uuid))
    .bind(project.archived_at)
    .bind(project.created_at)
    .execute(&mut *transaction)
    .await?;
    if inserted.rows_affected() == 0 {
        return Ok(false);
    }
    sqlx::query("INSERT INTO memberships (project_id, user_id, role, joined_at) VALUES ($1, $2, $3, $4)")
        .bind(owner.project.as_uuid())
        .bind(owner.user.as_uuid())
        .bind(owner.role.as_str())
        .bind(owner.joined_at)
        .execute(&mut *transaction)
        .await?;
    Ok(true)
}

impl ProjectStore for PgProjects {
    fn insert<'a>(&'a self, project: &'a Project, owner: &'a Membership) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            let mut transaction = self.db.begin().await?;
            insert_project(&mut transaction, project, owner).await?;
            transaction.commit().await?;
            Ok(())
        })
    }

    fn ensure_inbox<'a>(&'a self, inbox: &'a Project, owner: &'a Membership) -> BoxFuture<'a, anyhow::Result<ProjectId>> {
        Box::pin(async move {
            let mut transaction = self.db.begin().await?;
            insert_project(&mut transaction, inbox, owner).await?;
            transaction.commit().await?;
            let (id,): (Uuid,) = sqlx::query_as("SELECT id FROM projects WHERE inbox_of = $1")
                .bind(owner.user.as_uuid())
                .fetch_one(&self.db)
                .await?;
            Ok(ProjectId::from_uuid(id))
        })
    }

    fn project(&self, id: ProjectId) -> BoxFuture<'_, anyhow::Result<Option<Project>>> {
        Box::pin(async move {
            let row: Option<ProjectRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{PROJECT} WHERE p.id = $1")))
                .bind(id.as_uuid())
                .fetch_optional(&self.db)
                .await?;
            row.map(ProjectRow::into_project).transpose()
        })
    }

    fn save<'a>(&'a self, project: &'a Project, now: DateTime<Utc>) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query(
                "UPDATE projects SET name = $2, description = $3, color = $4, archived_at = $5, workspace_id = $6, updated_at = $7 WHERE id = $1",
            )
            .bind(project.id.as_uuid())
            .bind(&project.name)
            .bind(&project.description)
            .bind(project.color.name())
            .bind(project.archived_at)
            .bind(project.workspace.map(WorkspaceId::as_uuid))
            .bind(now)
                .execute(&self.db)
                .await?;
            Ok(())
        })
    }

    fn delete(&self, id: ProjectId) -> BoxFuture<'_, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query("DELETE FROM projects WHERE id = $1")
                .bind(id.as_uuid())
                .execute(&self.db)
                .await?;
            Ok(())
        })
    }

    fn role(&self, project: ProjectId, user: UserId) -> BoxFuture<'_, anyhow::Result<Option<Role>>> {
        Box::pin(async move {
            let row: Option<(String,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT role FROM ({ACCESS}) a WHERE a.project_id = $1 AND a.user_id = $2 ORDER BY pref LIMIT 1"
            )))
            .bind(project.as_uuid())
            .bind(user.as_uuid())
            .fetch_optional(&self.db)
            .await?;
            row.map(|(raw,)| role(&raw)).transpose()
        })
    }

    fn memberships_of(&self, user: UserId) -> BoxFuture<'_, anyhow::Result<Vec<(Project, Role)>>> {
        Box::pin(async move {
            #[derive(sqlx::FromRow)]
            struct Row {
                #[sqlx(flatten)]
                project: ProjectRow,
                role: String,
            }
            let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(
                PROJECT.replacen("SELECT ", "SELECT DISTINCT ON (p.id) ", 1).replace(
                    " FROM projects p",
                    &format!(", a.role FROM projects p JOIN ({ACCESS}) a ON a.project_id = p.id"),
                ) + " WHERE a.user_id = $1 ORDER BY p.id, a.pref",
            ))
            .bind(user.as_uuid())
            .fetch_all(&self.db)
            .await?;
            rows.into_iter()
                .map(|row| Ok((row.project.into_project()?, role(&row.role)?)))
                .collect()
        })
    }

    fn members(&self, project: ProjectId) -> BoxFuture<'_, anyhow::Result<Vec<Membership>>> {
        Box::pin(async move {
            let rows: Vec<(Uuid, String, DateTime<Utc>, bool)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT user_id, role, joined_at, via_workspace FROM (
                     SELECT DISTINCT ON (a.user_id) a.* FROM ({ACCESS}) a WHERE a.project_id = $1 ORDER BY a.user_id, a.pref
                 ) m ORDER BY role DESC, joined_at"
            )))
            .bind(project.as_uuid())
            .fetch_all(&self.db)
            .await?;
            rows.into_iter()
                .map(|(user, raw, joined_at, via_workspace)| {
                    Ok(Membership {
                        project,
                        user: UserId::from_uuid(user),
                        role: role(&raw)?,
                        joined_at,
                        via_workspace,
                    })
                })
                .collect()
        })
    }

    fn member_counts<'a>(&'a self, projects: &'a [ProjectId]) -> BoxFuture<'a, anyhow::Result<HashMap<ProjectId, i64>>> {
        Box::pin(async move {
            let ids: Vec<Uuid> = projects.iter().map(|id| id.as_uuid()).collect();
            let rows: Vec<(Uuid, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT project_id, count(DISTINCT user_id) FROM ({ACCESS}) a WHERE project_id = ANY($1) GROUP BY project_id"
            )))
            .bind(&ids)
            .fetch_all(&self.db)
            .await?;
            Ok(rows.into_iter().map(|(id, count)| (ProjectId::from_uuid(id), count)).collect())
        })
    }

    fn add_member<'a>(&'a self, membership: &'a Membership) -> BoxFuture<'a, anyhow::Result<bool>> {
        Box::pin(async move {
            let added = sqlx::query(
                "INSERT INTO memberships (project_id, user_id, role, joined_at) VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
            )
            .bind(membership.project.as_uuid())
            .bind(membership.user.as_uuid())
            .bind(membership.role.as_str())
            .bind(membership.joined_at)
            .execute(&self.db)
            .await?;
            Ok(added.rows_affected() == 1)
        })
    }

    fn remove_member(&self, project: ProjectId, user: UserId) -> BoxFuture<'_, anyhow::Result<bool>> {
        Box::pin(async move {
            let removed = sqlx::query("DELETE FROM memberships WHERE project_id = $1 AND user_id = $2 AND role <> 'owner'")
                .bind(project.as_uuid())
                .bind(user.as_uuid())
                .execute(&self.db)
                .await?;
            Ok(removed.rows_affected() == 1)
        })
    }

    fn insert_invitation<'a>(&'a self, invitation: &'a Invitation) -> BoxFuture<'a, anyhow::Result<bool>> {
        Box::pin(async move {
            let inserted = sqlx::query(
                "INSERT INTO invitations (id, project_id, email, invited_by, created_at, emailed_at) VALUES ($1, $2, $3, $4, $5, $5) ON CONFLICT DO NOTHING",
            )
            .bind(invitation.id.as_uuid())
            .bind(invitation.project.as_uuid())
            .bind(&invitation.email)
            .bind(invitation.invited_by.as_uuid())
            .bind(invitation.created_at)
            .execute(&self.db)
            .await?;
            Ok(inserted.rows_affected() == 1)
        })
    }

    fn invitation(&self, id: InvitationId) -> BoxFuture<'_, anyhow::Result<Option<Invitation>>> {
        Box::pin(async move {
            let row: Option<InvitationRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{INVITATION} WHERE id = $1")))
                .bind(id.as_uuid())
                .fetch_optional(&self.db)
                .await?;
            Ok(row.map(invitation))
        })
    }

    fn project_invitations(&self, project: ProjectId) -> BoxFuture<'_, anyhow::Result<Vec<Invitation>>> {
        Box::pin(async move {
            let rows: Vec<InvitationRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "{INVITATION} WHERE project_id = $1 ORDER BY created_at"
            )))
            .bind(project.as_uuid())
            .fetch_all(&self.db)
            .await?;
            Ok(rows.into_iter().map(invitation).collect())
        })
    }

    fn invitations_to<'a>(&'a self, email: &'a str) -> BoxFuture<'a, anyhow::Result<Vec<Invitation>>> {
        Box::pin(async move {
            let rows: Vec<InvitationRow> =
                sqlx::query_as(sqlx::AssertSqlSafe(format!("{INVITATION} WHERE email = $1 ORDER BY created_at")))
                    .bind(email)
                    .fetch_all(&self.db)
                    .await?;
            Ok(rows.into_iter().map(invitation).collect())
        })
    }

    fn delete_invitation(&self, id: InvitationId) -> BoxFuture<'_, anyhow::Result<bool>> {
        Box::pin(async move {
            let deleted = sqlx::query("DELETE FROM invitations WHERE id = $1")
                .bind(id.as_uuid())
                .execute(&self.db)
                .await?;
            Ok(deleted.rows_affected() == 1)
        })
    }

    fn start_resend(&self, kind: InvitationKind, id: InvitationId, now: DateTime<Utc>) -> BoxFuture<'_, anyhow::Result<bool>> {
        Box::pin(async move {
            let started = sqlx::query(sqlx::AssertSqlSafe(format!(
                "UPDATE {} SET emailed_at = $2 WHERE id = $1 AND (email_failed OR emailed_at IS NULL OR emailed_at <= $3)",
                invitations_table(kind)
            )))
            .bind(id.as_uuid())
            .bind(now)
            .bind(now - RESEND_AFTER)
            .execute(&self.db)
            .await?;
            Ok(started.rows_affected() == 1)
        })
    }

    fn set_email_failed(&self, kind: InvitationKind, id: InvitationId, failed: bool) -> BoxFuture<'_, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "UPDATE {} SET email_failed = $2 WHERE id = $1",
                invitations_table(kind)
            )))
            .bind(id.as_uuid())
            .bind(failed)
            .execute(&self.db)
            .await?;
            Ok(())
        })
    }

    fn insert_workspace<'a>(&'a self, workspace: &'a Workspace, owner: &'a WorkspaceMember) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            let mut transaction = self.db.begin().await?;
            sqlx::query("INSERT INTO workspaces (id, name, owner_id, created_at, updated_at) VALUES ($1, $2, $3, $4, $4)")
                .bind(workspace.id.as_uuid())
                .bind(&workspace.name)
                .bind(workspace.owner.as_uuid())
                .bind(workspace.created_at)
                .execute(&mut *transaction)
                .await?;
            insert_workspace_member(&mut transaction, owner).await?;
            transaction.commit().await?;
            Ok(())
        })
    }

    fn workspace(&self, id: WorkspaceId) -> BoxFuture<'_, anyhow::Result<Option<Workspace>>> {
        Box::pin(async move {
            let row: Option<WorkspaceRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{WORKSPACE} WHERE w.id = $1")))
                .bind(id.as_uuid())
                .fetch_optional(&self.db)
                .await?;
            Ok(row.map(workspace))
        })
    }

    fn save_workspace<'a>(&'a self, workspace: &'a Workspace, now: DateTime<Utc>) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query("UPDATE workspaces SET name = $2, updated_at = $3 WHERE id = $1")
                .bind(workspace.id.as_uuid())
                .bind(&workspace.name)
                .bind(now)
                .execute(&self.db)
                .await?;
            Ok(())
        })
    }

    fn delete_workspace(&self, id: WorkspaceId) -> BoxFuture<'_, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query("DELETE FROM workspaces WHERE id = $1")
                .bind(id.as_uuid())
                .execute(&self.db)
                .await?;
            Ok(())
        })
    }

    fn workspace_role(&self, workspace: WorkspaceId, user: UserId) -> BoxFuture<'_, anyhow::Result<Option<Role>>> {
        Box::pin(async move {
            let row: Option<(String,)> = sqlx::query_as("SELECT role FROM workspace_members WHERE workspace_id = $1 AND user_id = $2")
                .bind(workspace.as_uuid())
                .bind(user.as_uuid())
                .fetch_optional(&self.db)
                .await?;
            row.map(|(raw,)| role(&raw)).transpose()
        })
    }

    fn workspaces_of(&self, user: UserId) -> BoxFuture<'_, anyhow::Result<Vec<(Workspace, Role)>>> {
        Box::pin(async move {
            let rows: Vec<(Uuid, String, Uuid, DateTime<Utc>, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "{} WHERE m.user_id = $1",
                WORKSPACE.replace(
                    " FROM workspaces w",
                    ", m.role FROM workspaces w JOIN workspace_members m ON m.workspace_id = w.id"
                )
            )))
            .bind(user.as_uuid())
            .fetch_all(&self.db)
            .await?;
            rows.into_iter()
                .map(|(id, name, owner, created_at, raw)| Ok((workspace((id, name, owner, created_at)), role(&raw)?)))
                .collect()
        })
    }

    fn workspace_members(&self, workspace: WorkspaceId) -> BoxFuture<'_, anyhow::Result<Vec<WorkspaceMember>>> {
        Box::pin(async move {
            let rows: Vec<(Uuid, String, DateTime<Utc>)> = sqlx::query_as(
                "SELECT user_id, role, joined_at FROM workspace_members WHERE workspace_id = $1 ORDER BY role DESC, joined_at",
            )
            .bind(workspace.as_uuid())
            .fetch_all(&self.db)
            .await?;
            rows.into_iter()
                .map(|(user, raw, joined_at)| {
                    Ok(WorkspaceMember {
                        workspace,
                        user: UserId::from_uuid(user),
                        role: role(&raw)?,
                        joined_at,
                    })
                })
                .collect()
        })
    }

    fn workspace_member_counts<'a>(&'a self, workspaces: &'a [WorkspaceId]) -> BoxFuture<'a, anyhow::Result<HashMap<WorkspaceId, i64>>> {
        Box::pin(async move {
            let ids: Vec<Uuid> = workspaces.iter().map(|id| id.as_uuid()).collect();
            let rows: Vec<(Uuid, i64)> =
                sqlx::query_as("SELECT workspace_id, count(*) FROM workspace_members WHERE workspace_id = ANY($1) GROUP BY workspace_id")
                    .bind(&ids)
                    .fetch_all(&self.db)
                    .await?;
            Ok(rows.into_iter().map(|(id, count)| (WorkspaceId::from_uuid(id), count)).collect())
        })
    }

    fn workspace_projects(&self, workspace: WorkspaceId) -> BoxFuture<'_, anyhow::Result<Vec<ProjectId>>> {
        Box::pin(async move {
            let rows: Vec<(Uuid,)> = sqlx::query_as("SELECT id FROM projects WHERE workspace_id = $1")
                .bind(workspace.as_uuid())
                .fetch_all(&self.db)
                .await?;
            Ok(rows.into_iter().map(|(id,)| ProjectId::from_uuid(id)).collect())
        })
    }

    fn add_workspace_member<'a>(&'a self, member: &'a WorkspaceMember) -> BoxFuture<'a, anyhow::Result<bool>> {
        Box::pin(async move {
            let mut connection = self.db.acquire().await?;
            insert_workspace_member(&mut connection, member).await
        })
    }

    fn remove_workspace_member(&self, workspace: WorkspaceId, user: UserId) -> BoxFuture<'_, anyhow::Result<bool>> {
        Box::pin(async move {
            let removed = sqlx::query("DELETE FROM workspace_members WHERE workspace_id = $1 AND user_id = $2 AND role <> 'owner'")
                .bind(workspace.as_uuid())
                .bind(user.as_uuid())
                .execute(&self.db)
                .await?;
            Ok(removed.rows_affected() == 1)
        })
    }

    fn insert_workspace_invitation<'a>(&'a self, invitation: &'a WorkspaceInvitation) -> BoxFuture<'a, anyhow::Result<bool>> {
        Box::pin(async move {
            let inserted = sqlx::query(
                "INSERT INTO workspace_invitations (id, workspace_id, email, invited_by, created_at, emailed_at) VALUES ($1, $2, $3, $4, $5, $5)
                 ON CONFLICT DO NOTHING",
            )
            .bind(invitation.id.as_uuid())
            .bind(invitation.workspace.as_uuid())
            .bind(&invitation.email)
            .bind(invitation.invited_by.as_uuid())
            .bind(invitation.created_at)
            .execute(&self.db)
            .await?;
            Ok(inserted.rows_affected() == 1)
        })
    }

    fn workspace_invitation(&self, id: InvitationId) -> BoxFuture<'_, anyhow::Result<Option<WorkspaceInvitation>>> {
        Box::pin(async move {
            let row: Option<InvitationRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{WORKSPACE_INVITATION} WHERE id = $1")))
                .bind(id.as_uuid())
                .fetch_optional(&self.db)
                .await?;
            Ok(row.map(workspace_invitation))
        })
    }

    fn workspace_invitations(&self, workspace: WorkspaceId) -> BoxFuture<'_, anyhow::Result<Vec<WorkspaceInvitation>>> {
        Box::pin(async move {
            let rows: Vec<InvitationRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "{WORKSPACE_INVITATION} WHERE workspace_id = $1 ORDER BY created_at"
            )))
            .bind(workspace.as_uuid())
            .fetch_all(&self.db)
            .await?;
            Ok(rows.into_iter().map(workspace_invitation).collect())
        })
    }

    fn workspace_invitations_to<'a>(&'a self, email: &'a str) -> BoxFuture<'a, anyhow::Result<Vec<WorkspaceInvitation>>> {
        Box::pin(async move {
            let rows: Vec<InvitationRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "{WORKSPACE_INVITATION} WHERE email = $1 ORDER BY created_at"
            )))
            .bind(email)
            .fetch_all(&self.db)
            .await?;
            Ok(rows.into_iter().map(workspace_invitation).collect())
        })
    }

    fn delete_workspace_invitation(&self, id: InvitationId) -> BoxFuture<'_, anyhow::Result<bool>> {
        Box::pin(async move {
            let deleted = sqlx::query("DELETE FROM workspace_invitations WHERE id = $1")
                .bind(id.as_uuid())
                .execute(&self.db)
                .await?;
            Ok(deleted.rows_affected() == 1)
        })
    }
}

const WORKSPACE: &str = "SELECT w.id, w.name, w.owner_id, w.created_at FROM workspaces w";
const WORKSPACE_INVITATION: &str =
    "SELECT id, workspace_id, email, invited_by, created_at, emailed_at, email_failed FROM workspace_invitations";

type WorkspaceRow = (Uuid, String, Uuid, DateTime<Utc>);

fn workspace((id, name, owner, created_at): WorkspaceRow) -> Workspace {
    Workspace {
        id: WorkspaceId::from_uuid(id),
        name,
        owner: UserId::from_uuid(owner),
        created_at,
    }
}

fn workspace_invitation((id, workspace, email, invited_by, created_at, emailed_at, email_failed): InvitationRow) -> WorkspaceInvitation {
    WorkspaceInvitation {
        id: InvitationId::from_uuid(id),
        workspace: WorkspaceId::from_uuid(workspace),
        email,
        invited_by: UserId::from_uuid(invited_by),
        created_at,
        emailed_at: emailed_at.unwrap_or(created_at),
        email_failed,
    }
}

async fn insert_workspace_member(connection: &mut sqlx::PgConnection, member: &WorkspaceMember) -> anyhow::Result<bool> {
    let added = sqlx::query(
        "INSERT INTO workspace_members (workspace_id, user_id, role, joined_at) VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
    )
    .bind(member.workspace.as_uuid())
    .bind(member.user.as_uuid())
    .bind(member.role.as_str())
    .bind(member.joined_at)
    .execute(&mut *connection)
    .await?;
    Ok(added.rows_affected() == 1)
}
