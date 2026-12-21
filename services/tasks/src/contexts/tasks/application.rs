//! Task use cases. Access goes through projects: the actor must be a member of
//! the task's project, and their credential must grant the permission on it.

use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, NaiveDate, Utc};
use futures_util::future::BoxFuture;

pub use super::domain::{Link, Priority, Status, Task};
use super::domain::{notes, tags, title};
use crate::contexts::feed::application::{Activity, Feed, Notification, NotificationKind};
use crate::contexts::people::application::People;
use crate::contexts::projects::application::{ProjectView, Projects};
use crate::kernel::{Actor, Error, Permission, ProjectId, Result, TaskId, UserId, invalid};

/// A task with counts of what hangs off it.
#[derive(Debug, Clone)]
pub struct TaskView {
    pub task: Task,
    pub subtask_count: i64,
    pub subtasks_done: i64,
    pub comment_count: i64,
}

/// Which tasks to list. `projects` is already limited to what the actor may see.
#[derive(Debug, Clone, Default)]
pub struct TaskQuery {
    pub projects: Vec<ProjectId>,
    /// Subtasks of this task; otherwise only top-level tasks.
    pub parent: Option<TaskId>,
    pub statuses: Vec<Status>,
    pub tag: Option<String>,
    pub assignee: Option<UserId>,
    pub text: Option<String>,
    pub due_before: Option<NaiveDate>,
    pub limit: i64,
    /// Order by position (one project's list), rather than by urgency.
    pub by_position: bool,
}

pub trait TaskStore: Send + Sync {
    fn insert<'a>(&'a self, task: &'a Task) -> BoxFuture<'a, anyhow::Result<()>>;
    fn task(&self, id: TaskId) -> BoxFuture<'_, anyhow::Result<Option<Task>>>;
    fn view(&self, id: TaskId) -> BoxFuture<'_, anyhow::Result<Option<TaskView>>>;
    fn save<'a>(&'a self, task: &'a Task) -> BoxFuture<'a, anyhow::Result<()>>;
    fn delete(&self, id: TaskId) -> BoxFuture<'_, anyhow::Result<()>>;
    fn list<'a>(&'a self, query: &'a TaskQuery) -> BoxFuture<'a, anyhow::Result<Vec<TaskView>>>;
    fn move_subtasks(&self, parent: TaskId, project: ProjectId) -> BoxFuture<'_, anyhow::Result<()>>;
    fn next_position(&self, project: ProjectId, parent: Option<TaskId>) -> BoxFuture<'_, anyhow::Result<f64>>;
    fn open_counts<'a>(&'a self, projects: &'a [ProjectId]) -> BoxFuture<'a, anyhow::Result<HashMap<ProjectId, i64>>>;
    fn tags<'a>(&'a self, projects: &'a [ProjectId]) -> BoxFuture<'a, anyhow::Result<Vec<(String, i64)>>>;
    fn unassign(&self, project: ProjectId, user: UserId) -> BoxFuture<'_, anyhow::Result<()>>;
    /// Open tasks that are the user's: assigned to them, or unassigned and theirs.
    fn owned_open<'a>(&'a self, user: UserId, projects: &'a [ProjectId]) -> BoxFuture<'a, anyhow::Result<Vec<TaskView>>>;
    /// Open tasks whose reminder time has come and hasn't gone out, claimed so
    /// no other worker sends them too.
    fn claim_due_reminders(&self, now: DateTime<Utc>, limit: i64) -> BoxFuture<'_, anyhow::Result<Vec<Task>>>;
}

/// A new task, as asked for. Unchecked.
#[derive(Debug, Default)]
pub struct NewTask {
    pub project: Option<ProjectId>,
    pub parent: Option<TaskId>,
    pub title: String,
    pub notes: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub tags: Vec<String>,
    pub links: Vec<Link>,
    pub assignee: Option<UserId>,
    pub reminder_at: Option<DateTime<Utc>>,
}

/// Changes to a task: `None` leaves a field; `Some(None)` clears an optional one.
#[derive(Debug, Default)]
pub struct TaskChanges {
    pub title: Option<String>,
    pub notes: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub due_date: Option<Option<NaiveDate>>,
    pub assignee: Option<Option<UserId>>,
    pub reminder_at: Option<Option<DateTime<Utc>>>,
    pub snoozed_until: Option<Option<DateTime<Utc>>>,
    pub project: Option<ProjectId>,
    pub position: Option<f64>,
}

pub struct TaskDetail {
    pub view: TaskView,
    pub subtasks: Vec<TaskView>,
    pub project: ProjectView,
}

pub struct Tasks {
    store: Arc<dyn TaskStore>,
    projects: Arc<Projects>,
    people: Arc<People>,
    feed: Arc<Feed>,
}

impl Tasks {
    pub const DEFAULT_LIMIT: i64 = 200;
    pub const MAX_LIMIT: i64 = 500;

    pub fn new(store: Arc<dyn TaskStore>, projects: Arc<Projects>, people: Arc<People>, feed: Arc<Feed>) -> Self {
        Self {
            store,
            projects,
            people,
            feed,
        }
    }

    /// The task, if the actor may use `permission` on its project.
    pub async fn access(&self, actor: &Actor, id: TaskId, permission: Permission) -> Result<Task> {
        let task = self.store.task(id).await?.ok_or(Error::NotFound("task"))?;
        self.projects
            .access(actor, task.project, permission)
            .await
            .map_err(|error| match error {
                Error::NotFound(_) => Error::NotFound("task"),
                other => other,
            })?;
        Ok(task)
    }

    pub async fn list(&self, actor: &Actor, mut query: TaskQuery, project: Option<ProjectId>) -> Result<Vec<TaskView>> {
        if let Some(project) = project {
            self.projects.access(actor, project, Permission::TasksRead).await?;
            query.projects = vec![project];
            query.by_position = true;
        } else {
            query.projects = self
                .projects
                .visible(actor, Permission::TasksRead)
                .await?
                .into_iter()
                .map(|(project, _)| project.id)
                .collect();
        }
        if let Some(parent) = query.parent {
            let parent = self.access(actor, parent, Permission::TasksRead).await?;
            query.projects.retain(|project| *project == parent.project);
            query.by_position = true;
        }
        if query.statuses.is_empty() {
            query.statuses = Status::OPEN.to_vec();
        }
        query.limit = if query.limit <= 0 {
            Self::DEFAULT_LIMIT
        } else {
            query.limit.min(Self::MAX_LIMIT)
        };
        if query.projects.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self.store.list(&query).await?)
    }

    pub async fn create(&self, actor: &Actor, new: NewTask) -> Result<TaskView> {
        let now = Utc::now();
        let (project, parent) = match new.parent {
            Some(parent) => {
                let parent = self.access(actor, parent, Permission::TasksEdit).await?;
                if parent.parent.is_some() {
                    return Err(invalid("subtasks can't have subtasks"));
                }
                if new.project.is_some_and(|project| project != parent.project) {
                    return Err(invalid("a subtask is in its parent's project"));
                }
                (parent.project, Some(parent.id))
            }
            None => (
                match new.project {
                    Some(project) => project,
                    None => self.projects.inbox(actor).await?,
                },
                None,
            ),
        };
        let (project_record, _) = self.projects.access(actor, project, Permission::TasksEdit).await?;
        if project_record.archived_at.is_some() {
            return Err(invalid("the project is archived"));
        }
        let position = self.store.next_position(project, parent).await?;
        let mut task = Task::new(project, parent, &new.title, actor.user, position, now)?;
        if let Some(notes) = &new.notes {
            task.notes = self::notes(notes)?;
        }
        if let Some(status) = &new.status {
            task.set_status(Status::parse(status)?, now);
        }
        if let Some(priority) = &new.priority {
            task.priority = Priority::parse(priority)?;
        }
        task.due_date = new.due_date;
        task.tags = tags(&new.tags)?;
        task.set_links(new.links)?;
        task.set_reminder(new.reminder_at);
        if let Some(assignee) = new.assignee {
            self.check_member(project, assignee).await?;
            task.assign(Some(assignee), actor.user, now);
        }
        self.store.insert(&task).await?;
        let what = if parent.is_some() { "added the subtask" } else { "created" };
        self.feed
            .record(Activity::new(
                project,
                Some(task.id),
                actor.user,
                "task.created",
                format!("{what} “{}”", task.title),
                now,
            ))
            .await?;
        if task.assignee.is_some() {
            self.notify_assigned(actor, &task, &project_record.name, now).await?;
        }
        Ok(TaskView {
            task,
            subtask_count: 0,
            subtasks_done: 0,
            comment_count: 0,
        })
    }

    pub async fn detail(&self, actor: &Actor, id: TaskId) -> Result<TaskDetail> {
        let task = self.access(actor, id, Permission::TasksRead).await?;
        let view = self.store.view(id).await?.ok_or(Error::NotFound("task"))?;
        let subtasks = self
            .store
            .list(&TaskQuery {
                projects: vec![task.project],
                parent: Some(id),
                statuses: Status::ALL.to_vec(),
                limit: Self::MAX_LIMIT,
                by_position: true,
                ..TaskQuery::default()
            })
            .await?;
        let (project, role) = self.projects.access(actor, task.project, Permission::TasksRead).await?;
        let project = self.projects.view(actor.user, project, role).await?;
        Ok(TaskDetail { view, subtasks, project })
    }

    pub async fn view(&self, id: TaskId) -> Result<TaskView> {
        self.store.view(id).await?.ok_or(Error::NotFound("task"))
    }

    pub async fn update(&self, actor: &Actor, id: TaskId, changes: TaskChanges) -> Result<TaskView> {
        let mut task = self.access(actor, id, Permission::TasksEdit).await?;
        let now = Utc::now();
        let mut log: Vec<(&'static str, String)> = Vec::new();
        let was = task.clone();

        if let Some(title) = &changes.title {
            task.title = self::title(title)?;
            if task.title != was.title {
                log.push(("task.renamed", format!("renamed “{}” to “{}”", was.title, task.title)));
            }
        }
        if let Some(notes) = &changes.notes {
            task.notes = self::notes(notes)?;
            if task.notes != was.notes {
                log.push(("task.notes", format!("edited the notes of “{}”", task.title)));
            }
        }
        if let Some(status) = &changes.status {
            task.set_status(Status::parse(status)?, now);
            if task.status != was.status {
                let summary = match task.status {
                    Status::Done => format!("completed “{}”", task.title),
                    Status::Cancelled => format!("cancelled “{}”", task.title),
                    status if !was.status.is_open() => format!("reopened “{}” as {}", task.title, status.label()),
                    status => format!("moved “{}” to {}", task.title, status.label()),
                };
                log.push(("task.status", summary));
            }
        }
        if let Some(priority) = &changes.priority {
            task.priority = Priority::parse(priority)?;
            if task.priority != was.priority {
                log.push((
                    "task.priority",
                    format!("set the priority of “{}” to {}", task.title, task.priority.as_str()),
                ));
            }
        }
        if let Some(due) = changes.due_date {
            task.due_date = due;
            if task.due_date != was.due_date {
                let summary = match due {
                    Some(date) => format!("set “{}” due {}", task.title, date.format("%b %-d, %Y")),
                    None => format!("removed the due date of “{}”", task.title),
                };
                log.push(("task.due", summary));
            }
        }
        if let Some(reminder) = changes.reminder_at {
            task.set_reminder(reminder);
        }
        if let Some(snooze) = changes.snoozed_until {
            task.snoozed_until = snooze;
        }
        if let Some(position) = changes.position {
            if !position.is_finite() {
                return Err(invalid("position must be a number"));
            }
            task.position = position;
        }
        let mut project_name = None;
        if let Some(project) = changes.project.filter(|project| *project != task.project) {
            if task.parent.is_some() {
                return Err(invalid("a subtask moves with its parent"));
            }
            let (target, _) = self.projects.access(actor, project, Permission::TasksEdit).await?;
            if target.archived_at.is_some() {
                return Err(invalid("the project is archived"));
            }
            task.project = project;
            task.position = self.store.next_position(project, None).await?;
            // An assignee who isn't in the new project can't keep it.
            if let Some(assignee) = task.assignee
                && self.check_member(project, assignee).await.is_err()
            {
                task.assign(None, actor.user, now);
            }
            log.push(("task.moved", format!("moved “{}” to {}", task.title, target.name)));
            project_name = Some(target.name);
        }
        if let Some(assignee) = changes.assignee {
            if let Some(user) = assignee {
                self.check_member(task.project, user).await?;
            }
            task.assign(assignee, actor.user, now);
            if task.assignee != was.assignee {
                let summary = match task.assignee {
                    Some(user) if user == actor.user => format!("took “{}”", task.title),
                    Some(user) => format!("assigned “{}” to {}", task.title, self.people.one(user).await?.display_name),
                    None => format!("unassigned “{}”", task.title),
                };
                log.push(("task.assigned", summary));
            }
        }

        task.updated_at = now;
        self.store.save(&task).await?;
        if task.project != was.project {
            self.store.move_subtasks(task.id, task.project).await?;
        }
        for (kind, summary) in log {
            self.feed
                .record(Activity::new(task.project, Some(task.id), actor.user, kind, summary, now))
                .await?;
        }
        if task.assignee.is_some() && task.assignee != was.assignee {
            let name = match project_name {
                Some(name) => name,
                None => self.projects.access(actor, task.project, Permission::TasksRead).await?.0.name,
            };
            self.notify_assigned(actor, &task, &name, now).await?;
        }
        self.view(id).await
    }

    pub async fn set_tags(&self, actor: &Actor, id: TaskId, raw: &[String]) -> Result<TaskView> {
        let mut task = self.access(actor, id, Permission::TasksEdit).await?;
        task.tags = tags(raw)?;
        task.updated_at = Utc::now();
        self.store.save(&task).await?;
        self.view(id).await
    }

    pub async fn set_links(&self, actor: &Actor, id: TaskId, links: Vec<Link>) -> Result<TaskView> {
        let mut task = self.access(actor, id, Permission::TasksEdit).await?;
        task.set_links(links)?;
        task.updated_at = Utc::now();
        self.store.save(&task).await?;
        self.view(id).await
    }

    pub async fn delete(&self, actor: &Actor, id: TaskId) -> Result<()> {
        let task = self.access(actor, id, Permission::TasksEdit).await?;
        self.store.delete(id).await?;
        let summary = format!("deleted “{}”", task.title);
        self.feed
            .record(Activity::new(
                task.project,
                Some(task.id),
                actor.user,
                "task.deleted",
                summary,
                Utc::now(),
            ))
            .await
    }

    /// Tags in use on the tasks the actor can see, with how many open tasks have each.
    pub async fn tags(&self, actor: &Actor) -> Result<Vec<(String, i64)>> {
        let projects: Vec<ProjectId> = self
            .projects
            .visible(actor, Permission::TasksRead)
            .await?
            .into_iter()
            .map(|(project, _)| project.id)
            .collect();
        if projects.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self.store.tags(&projects).await?)
    }

    pub async fn open_counts(&self, projects: &[ProjectId]) -> Result<HashMap<ProjectId, i64>> {
        if projects.is_empty() {
            return Ok(HashMap::new());
        }
        Ok(self.store.open_counts(projects).await?)
    }

    /// After someone leaves a project, their tasks there are nobody's.
    pub async fn unassign(&self, project: ProjectId, user: UserId) -> Result<()> {
        Ok(self.store.unassign(project, user).await?)
    }

    /// Open tasks that are the actor's, in projects they may read tasks in.
    pub async fn owned_open(&self, actor: &Actor) -> Result<Vec<TaskView>> {
        let projects: Vec<ProjectId> = self
            .projects
            .visible(actor, Permission::TasksRead)
            .await?
            .into_iter()
            .map(|(project, _)| project.id)
            .collect();
        Ok(self.store.owned_open(actor.user, &projects).await?)
    }

    pub async fn claim_due_reminders(&self, now: DateTime<Utc>, limit: i64) -> Result<Vec<Task>> {
        Ok(self.store.claim_due_reminders(now, limit).await?)
    }

    async fn check_member(&self, project: ProjectId, user: UserId) -> Result<()> {
        if self.projects.members(project).await?.iter().any(|member| member.user == user) {
            Ok(())
        } else {
            Err(invalid("only a member of the project can be assigned"))
        }
    }

    async fn notify_assigned(&self, actor: &Actor, task: &Task, project_name: &str, now: DateTime<Utc>) -> Result<()> {
        let Some(assignee) = task.assignee else {
            return Ok(());
        };
        let notification = Notification::new(
            assignee,
            NotificationKind::Assigned,
            &format!("{} assigned you “{}”", actor.display_name, task.title),
            project_name,
            Some(task.id),
            Some(task.project),
            Some(actor.user),
            now,
        );
        self.feed.notify(vec![notification]).await
    }
}
