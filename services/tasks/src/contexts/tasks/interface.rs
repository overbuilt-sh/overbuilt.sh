use std::sync::Arc;

use chrono::Utc;
use contracts::tasks::v1::server::{
    RequestContext, Tasks as TasksApi, TasksClaimTaskServerError, TasksCreateTaskServerError, TasksDeleteTaskServerError,
    TasksGetTaskServerError, TasksListTagsServerError, TasksListTasksServerError, TasksReleaseTaskServerError, TasksSetBlockersServerError,
    TasksSetLinksServerError, TasksSetTagsServerError, TasksUpdateTaskServerError, tasks_router,
};
use contracts::tasks::v1::types::{
    Accepted, Claim as ClaimDto, ClaimTask, ClaimedTask, CreateTask, Link as LinkDto, ListTagsRequest, ListTasksRequest, SetBlockers,
    SetLinks, SetTags, Tag, TagList, Task as TaskDto, TaskDetail as TaskDetailDto, TaskId as TaskIdRequest, TaskList, UpdateTask,
};

use super::application::{Length, Link, NewTask, Status, TaskChanges, TaskQuery, TaskView};
use crate::App;
use crate::contexts::projects::project_dtos;
use crate::http::{failures, id, parse_date, parse_timestamp, person, timestamp};
use crate::kernel::{Actor, ProjectId, Result, TaskId, UserId};

failures!(
    TasksListTasksServerError,
    TasksCreateTaskServerError,
    TasksGetTaskServerError,
    TasksUpdateTaskServerError,
    TasksSetTagsServerError,
    TasksSetLinksServerError,
    TasksSetBlockersServerError,
    TasksClaimTaskServerError,
    TasksReleaseTaskServerError,
    TasksDeleteTaskServerError,
    TasksListTagsServerError,
);

pub fn router(app: Arc<App>) -> axum::Router {
    tasks_router(Arc::new(Http { app }))
}

struct Http {
    app: Arc<App>,
}

/// Tasks as the API shows them, with the people they mention.
pub async fn task_dtos(app: &App, views: &[TaskView]) -> Result<Vec<TaskDto>> {
    let now = Utc::now();
    let mentioned: Vec<UserId> = views
        .iter()
        .flat_map(|view: &TaskView| {
            [
                Some(view.task.created_by),
                view.task.assignee,
                view.task.completed_by,
                view.task.live_claim(now).map(|claim| claim.user),
            ]
        })
        .flatten()
        .collect();
    let people = app.people.many(mentioned).await?;
    let found = |user: UserId| people.get(&user).map(|found| Box::new(person(found)));
    Ok(views
        .iter()
        .map(|view| {
            let task = &view.task;
            TaskDto {
                id: task.id.to_string(),
                project_id: task.project.to_string(),
                parent_id: Some(task.parent.map(|parent| parent.to_string())),
                title: task.title.clone(),
                notes: task.notes.clone(),
                status: task.status.as_str().to_owned(),
                priority: task.priority.as_str().to_owned(),
                due_date: Some(task.due_date.map(|date| date.format("%Y-%m-%d").to_string())),
                tags: task.tags.clone(),
                links: task
                    .links
                    .iter()
                    .map(|link| LinkDto {
                        url: link.url.clone(),
                        title: link.title.clone(),
                    })
                    .collect(),
                assignee: Some(task.assignee.and_then(found)),
                // Never its id: that's what lets an app act on the claim.
                claim: Some(task.live_claim(now).map(|claim| {
                    Box::new(ClaimDto {
                        app: claim.agent.clone(),
                        person: found(claim.user),
                        claimed_at: timestamp(claim.claimed_at),
                        expires_at: Some(claim.expires_at.map(timestamp)),
                    })
                })),
                created_by: found(task.created_by),
                reminder_at: Some(task.reminder_at.map(timestamp)),
                snoozed_until: Some(task.snoozed_until.map(timestamp)),
                completed_at: Some(task.completed_at.map(timestamp)),
                completed_by: Some(task.completed_by.and_then(found)),
                subtask_count: i32::try_from(view.subtask_count).unwrap_or(i32::MAX),
                subtasks_done: i32::try_from(view.subtasks_done).unwrap_or(i32::MAX),
                comment_count: i32::try_from(view.comment_count).unwrap_or(i32::MAX),
                open_blockers: view.open_blockers.iter().map(ToString::to_string).collect(),
                position: task.position,
                created_at: timestamp(task.created_at),
                updated_at: timestamp(task.updated_at),
            }
        })
        .collect())
}

async fn one_task(app: &App, view: &TaskView) -> Result<TaskDto> {
    Ok(task_dtos(app, std::slice::from_ref(view)).await?.remove(0))
}

/// Claims a task, or extends the claim the actor holds.
pub async fn claim(app: &App, actor: &Actor, task: TaskId, minutes: Option<i32>, until_done: bool) -> Result<ClaimedTask> {
    let (claim, view) = app.tasks.claim(actor, task, Length::asked(minutes, until_done)?).await?;
    let expires_at = view.task.claim.as_ref().and_then(|claim| claim.expires_at);
    Ok(ClaimedTask {
        claim_id: claim.to_string(),
        expires_at: Some(expires_at.map(timestamp)),
        task: Some(Box::new(one_task(app, &view).await?)),
    })
}

pub fn task_id(raw: &str) -> Result<TaskId> {
    id(raw, TaskId::parse, "task")
}

pub fn task_ids(raw: &[String]) -> Result<Vec<TaskId>> {
    raw.iter().map(|raw| task_id(raw)).collect()
}

fn links(links: Vec<LinkDto>) -> Result<Vec<Link>> {
    links.into_iter().map(|link| Link::new(&link.url, link.title.as_deref())).collect()
}

/// The list filters, as the API and MCP take them.
pub struct ListFilters {
    pub project: Option<String>,
    pub parent: Option<String>,
    pub status: Option<String>,
    pub tag: Option<String>,
    pub assignee: Option<String>,
    pub text: Option<String>,
    pub due_before: Option<String>,
    pub limit: Option<i64>,
}

/// Lists tasks for the actor by the API's filters.
pub async fn list(app: &App, actor: &Actor, filters: ListFilters) -> Result<Vec<TaskView>> {
    let project = filters
        .project
        .as_deref()
        .map(|raw| id(raw, ProjectId::parse, "project"))
        .transpose()?;
    let statuses = match filters.status.as_deref().map(str::trim).filter(|raw| !raw.is_empty()) {
        Some("all") => Status::ALL.to_vec(),
        Some(raw) => raw.split(',').map(Status::parse).collect::<Result<Vec<_>>>()?,
        None => Vec::new(),
    };
    let assignee = match filters.assignee.as_deref().map(str::trim) {
        Some("me") => Some(actor.user),
        Some(raw) if !raw.is_empty() => Some(id(raw, UserId::parse, "assignee")?),
        _ => None,
    };
    let query = TaskQuery {
        parent: filters.parent.as_deref().map(task_id).transpose()?,
        statuses,
        tag: filters.tag.filter(|tag| !tag.trim().is_empty()),
        assignee,
        text: filters.text,
        due_before: filters.due_before.as_deref().map(|raw| parse_date(raw, "due_before")).transpose()?,
        limit: filters.limit.unwrap_or(0),
        ..TaskQuery::default()
    };
    app.tasks.list(actor, query, project).await
}

/// A new task from the API's fields.
#[allow(clippy::too_many_arguments)]
pub fn new_task(
    project: Option<String>,
    parent: Option<String>,
    title: String,
    notes: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    due_date: Option<String>,
    tags: Vec<String>,
    links: Vec<Link>,
    assignee: Option<String>,
    reminder_at: Option<String>,
) -> Result<NewTask> {
    Ok(NewTask {
        project: project.as_deref().map(|raw| id(raw, ProjectId::parse, "project")).transpose()?,
        parent: parent.as_deref().map(task_id).transpose()?,
        title,
        notes,
        status,
        priority,
        due_date: due_date.as_deref().map(|raw| parse_date(raw, "due_date")).transpose()?,
        tags,
        links,
        assignee: assignee.as_deref().map(|raw| id(raw, UserId::parse, "assignee")).transpose()?,
        reminder_at: reminder_at.as_deref().map(|raw| parse_timestamp(raw, "reminder_at")).transpose()?,
        blocked_by: Vec::new(),
    })
}

impl TasksApi for Http {
    async fn list_tasks(&self, context: RequestContext, request: ListTasksRequest) -> Result<TaskList, TasksListTasksServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let filters = ListFilters {
            project: request.project_id,
            parent: request.parent_id,
            status: request.status,
            tag: request.tag,
            assignee: request.assignee,
            text: request.q,
            due_before: request.due_before,
            limit: request.limit.map(i64::from),
        };
        let views = list(&self.app, &actor, filters).await?;
        Ok(TaskList {
            tasks: task_dtos(&self.app, &views).await?,
        })
    }

    async fn create_task(&self, context: RequestContext, request: CreateTask) -> Result<TaskDto, TasksCreateTaskServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let new = new_task(
            request.project_id,
            request.parent_id,
            request.title,
            request.notes,
            request.status,
            request.priority,
            request.due_date,
            request.tags,
            links(request.links)?,
            request.assignee_id,
            request.reminder_at,
        )?;
        let view = self.app.tasks.create(&actor, new).await?;
        Ok(one_task(&self.app, &view).await?)
    }

    async fn get_task(&self, context: RequestContext, request: TaskIdRequest) -> Result<TaskDetailDto, TasksGetTaskServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let detail = self.app.tasks.detail(&actor, task_id(&request.id)?).await?;
        Ok(TaskDetailDto {
            task: Some(Box::new(one_task(&self.app, &detail.view).await?)),
            subtasks: task_dtos(&self.app, &detail.subtasks).await?,
            blocked_by: task_dtos(&self.app, &detail.blocked_by).await?,
            blocks: task_dtos(&self.app, &detail.blocks).await?,
            project: project_dtos(&self.app, std::slice::from_ref(&detail.project))
                .await?
                .pop()
                .map(Box::new),
        })
    }

    async fn update_task(&self, context: RequestContext, request: UpdateTask) -> Result<TaskDto, TasksUpdateTaskServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let changes = TaskChanges {
            title: request.title,
            notes: request.notes,
            status: request.status,
            priority: request.priority,
            due_date: request
                .due_date
                .map(|due| due.as_deref().map(|raw| parse_date(raw, "due_date")).transpose())
                .transpose()?,
            assignee: request
                .assignee_id
                .map(|user| user.as_deref().map(|raw| id(raw, UserId::parse, "assignee")).transpose())
                .transpose()?,
            reminder_at: request
                .reminder_at
                .map(|at| at.as_deref().map(|raw| parse_timestamp(raw, "reminder_at")).transpose())
                .transpose()?,
            snoozed_until: request
                .snoozed_until
                .map(|at| at.as_deref().map(|raw| parse_timestamp(raw, "snoozed_until")).transpose())
                .transpose()?,
            project: request
                .project_id
                .as_deref()
                .map(|raw| id(raw, ProjectId::parse, "project"))
                .transpose()?,
            position: request.position,
        };
        let view = self.app.tasks.update(&actor, task_id(&request.id)?, changes).await?;
        Ok(one_task(&self.app, &view).await?)
    }

    async fn set_tags(&self, context: RequestContext, request: SetTags) -> Result<TaskDto, TasksSetTagsServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let view = self.app.tasks.set_tags(&actor, task_id(&request.id)?, &request.tags).await?;
        Ok(one_task(&self.app, &view).await?)
    }

    async fn set_links(&self, context: RequestContext, request: SetLinks) -> Result<TaskDto, TasksSetLinksServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let view = self
            .app
            .tasks
            .set_links(&actor, task_id(&request.id)?, links(request.links)?)
            .await?;
        Ok(one_task(&self.app, &view).await?)
    }

    async fn set_blockers(&self, context: RequestContext, request: SetBlockers) -> Result<TaskDto, TasksSetBlockersServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let blockers = task_ids(&request.task_ids)?;
        let view = self.app.tasks.set_blockers(&actor, task_id(&request.id)?, &blockers).await?;
        Ok(one_task(&self.app, &view).await?)
    }

    async fn claim_task(&self, context: RequestContext, request: ClaimTask) -> Result<ClaimedTask, TasksClaimTaskServerError> {
        let actor = self.app.actor(&context.headers).await?;
        Ok(claim(
            &self.app,
            &actor,
            task_id(&request.id)?,
            request.minutes,
            request.until_done.unwrap_or(false),
        )
        .await?)
    }

    async fn release_task(&self, context: RequestContext, request: TaskIdRequest) -> Result<TaskDto, TasksReleaseTaskServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let view = self.app.tasks.release(&actor, task_id(&request.id)?).await?;
        Ok(one_task(&self.app, &view).await?)
    }

    async fn delete_task(&self, context: RequestContext, request: TaskIdRequest) -> Result<Accepted, TasksDeleteTaskServerError> {
        let actor = self.app.actor(&context.headers).await?;
        self.app.tasks.delete(&actor, task_id(&request.id)?).await?;
        Ok(Accepted { accepted: true })
    }

    async fn list_tags(&self, context: RequestContext, _request: ListTagsRequest) -> Result<TagList, TasksListTagsServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let tags = self.app.tasks.tags(&actor).await?;
        Ok(TagList {
            tags: tags
                .into_iter()
                .map(|(name, count)| Tag {
                    name,
                    open_count: i32::try_from(count).unwrap_or(i32::MAX),
                })
                .collect(),
        })
    }
}
