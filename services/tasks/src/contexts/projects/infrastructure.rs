use std::collections::HashMap;

use anyhow::Context as _;
use chrono::{DateTime, Utc};
use futures_util::future::BoxFuture;
use sqlx::PgPool;
use uuid::Uuid;

use super::application::{Color, Invitation, Membership, Project, ProjectStore, Role};
use crate::kernel::{InvitationId, ProjectId, UserId};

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
            archived_at: self.archived_at,
            created_at: self.created_at,
        })
    }
}

fn role(raw: &str) -> anyhow::Result<Role> {
    Role::parse(raw).context("stored role is unknown")
}

type InvitationRow = (Uuid, Uuid, String, Uuid, DateTime<Utc>);

fn invitation((id, project, email, invited_by, created_at): InvitationRow) -> Invitation {
    Invitation {
        id: InvitationId::from_uuid(id),
        project: ProjectId::from_uuid(project),
        email,
        invited_by: UserId::from_uuid(invited_by),
        created_at,
    }
}

const PROJECT: &str = "SELECT p.id, p.name, p.description, p.color, p.owner_id, p.inbox_of, p.archived_at, p.created_at FROM projects p";
const INVITATION: &str = "SELECT id, project_id, email, invited_by, created_at FROM invitations";

async fn insert_project(transaction: &mut sqlx::PgConnection, project: &Project, owner: &Membership) -> anyhow::Result<bool> {
    let inserted = sqlx::query(
        "INSERT INTO projects (id, name, description, color, owner_id, inbox_of, archived_at, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8) ON CONFLICT (inbox_of) DO NOTHING",
    )
    .bind(project.id.as_uuid())
    .bind(&project.name)
    .bind(&project.description)
    .bind(project.color.as_str())
    .bind(project.owner.as_uuid())
    .bind(project.inbox_of.map(UserId::as_uuid))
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
            sqlx::query("UPDATE projects SET name = $2, description = $3, color = $4, archived_at = $5, updated_at = $6 WHERE id = $1")
                .bind(project.id.as_uuid())
                .bind(&project.name)
                .bind(&project.description)
                .bind(project.color.as_str())
                .bind(project.archived_at)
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
            let row: Option<(String,)> = sqlx::query_as("SELECT role FROM memberships WHERE project_id = $1 AND user_id = $2")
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
                PROJECT.replace(
                    " FROM projects p",
                    ", m.role FROM projects p JOIN memberships m ON m.project_id = p.id",
                ) + " WHERE m.user_id = $1",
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
            let rows: Vec<(Uuid, String, DateTime<Utc>)> =
                sqlx::query_as("SELECT user_id, role, joined_at FROM memberships WHERE project_id = $1 ORDER BY role DESC, joined_at")
                    .bind(project.as_uuid())
                    .fetch_all(&self.db)
                    .await?;
            rows.into_iter()
                .map(|(user, raw, joined_at)| {
                    Ok(Membership {
                        project,
                        user: UserId::from_uuid(user),
                        role: role(&raw)?,
                        joined_at,
                    })
                })
                .collect()
        })
    }

    fn member_counts<'a>(&'a self, projects: &'a [ProjectId]) -> BoxFuture<'a, anyhow::Result<HashMap<ProjectId, i64>>> {
        Box::pin(async move {
            let ids: Vec<Uuid> = projects.iter().map(|id| id.as_uuid()).collect();
            let rows: Vec<(Uuid, i64)> =
                sqlx::query_as("SELECT project_id, count(*) FROM memberships WHERE project_id = ANY($1) GROUP BY project_id")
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
                "INSERT INTO invitations (id, project_id, email, invited_by, created_at) VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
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
}
