//! Task use cases. Access goes through projects: the actor must be a member of
//! the task's project, and their credential must grant the permission on it.

use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, NaiveDate, Utc};
use futures_util::future::BoxFuture;

pub use super::domain::{Claim, Length, Link, Priority, Status, Task};
use super::domain::{MAX_BLOCKERS, notes, tags, title};
use crate::contexts::feed::application::{Activity, Feed, Notification, NotificationKind};
use crate::contexts::people::application::{People, Step};
use crate::contexts::projects::application::{ProjectView, Projects};
use crate::kernel::{Actor, ClaimId, Error, Permission, ProjectId, Result, TaskId, UserId, invalid};

/// A task with counts of what hangs off it.
#[derive(Debug, Clone)]
pub struct TaskView {
    pub task: Task,
    pub subtask_count: i64,
    pub subtasks_done: i64,
    pub comment_count: i64,
    /// The tasks it's blocked by that are still open.
    pub open_blockers: Vec<TaskId>,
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

/// Who is changing a task, as far as claims go.
#[derive(Debug, Clone, Copy)]
pub enum Holder {
    /// A person, who isn't held to claims.
    Person,
    /// An app, with the claim it says it holds.
    App(Option<ClaimId>),
}

impl Holder {
    fn of(actor: &Actor) -> Self {
        match actor.agent {
            None => Self::Person,
            Some(_) => Self::App(actor.claim),
        }
    }
}

pub trait TaskStore: Send + Sync {
    fn insert<'a>(&'a self, task: &'a Task) -> BoxFuture<'a, anyhow::Result<()>>;
    fn task(&self, id: TaskId) -> BoxFuture<'_, anyhow::Result<Option<Task>>>;
    fn view(&self, id: TaskId) -> BoxFuture<'_, anyhow::Result<Option<TaskView>>>;
    /// Saves everything but the claim, unless a claim keeps `holder` out (false).
    /// Saving with a claim renews it, and closing the task ends it.
    fn save<'a>(&'a self, task: &'a Task, holder: Holder) -> BoxFuture<'a, anyhow::Result<bool>>;
    /// Deletes it, unless a claim on it or on a subtask keeps `holder` out (false).
    fn delete(&self, id: TaskId, holder: Holder, now: DateTime<Utc>) -> BoxFuture<'_, anyhow::Result<bool>>;
    /// Gives an open task this claim and moves it to in progress, unless another
    /// claim is live or an open task blocks it (false). One atomic step, so only one of two can win.
    fn claim<'a>(&'a self, id: TaskId, claim: &'a Claim) -> BoxFuture<'a, anyhow::Result<bool>>;
    /// Restarts a claim's clock, changing how long it lasts if `length` says so,
    /// or else never shortening it. False if the task no longer has that claim.
    fn renew(&self, id: TaskId, claim: ClaimId, length: Option<Length>, now: DateTime<Utc>) -> BoxFuture<'_, anyhow::Result<bool>>;
    /// Ends the claim (that one, or any), putting the task back to do if claiming
    /// it is what started it. False if there was none.
    fn release(&self, id: TaskId, claim: Option<ClaimId>, now: DateTime<Utc>) -> BoxFuture<'_, anyhow::Result<bool>>;
    fn list<'a>(&'a self, query: &'a TaskQuery) -> BoxFuture<'a, anyhow::Result<Vec<TaskView>>>;
    /// Every task this one is blocked by, open or closed.
    fn blockers(&self, id: TaskId) -> BoxFuture<'_, anyhow::Result<Vec<TaskView>>>;
    /// The tasks this one blocks.
    fn blocking(&self, id: TaskId) -> BoxFuture<'_, anyhow::Result<Vec<TaskView>>>;
    /// Replaces what the task is blocked by. False, changing nothing, if that
    /// would leave tasks blocking each other in a circle.
    fn set_blockers<'a>(&'a self, task: &'a Task, blockers: &'a [TaskId]) -> BoxFuture<'a, anyhow::Result<bool>>;
    /// Takes a moved task's subtasks along, and drops dependencies on tasks left behind.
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
    pub blocked_by: Vec<TaskId>,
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
    pub blocked_by: Vec<TaskView>,
    pub blocks: Vec<TaskView>,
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
            task.set_status(Status::parse(status)?, actor.user, now);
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
        // Checked first, so a bad one doesn't leave a task behind. Nothing waits
        // on a new task yet, so it can't close a circle.
        let blockers = self.check_blockers(&task, &new.blocked_by).await?;
        self.store.insert(&task).await?;
        if !blockers.is_empty() {
            self.store.set_blockers(&task, &blockers).await?;
        }
        self.people.reached(actor, Step::Added).await?;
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
        self.view(task.id).await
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
        Ok(TaskDetail {
            view,
            subtasks,
            blocked_by: self.store.blockers(id).await?,
            blocks: self.store.blocking(id).await?,
            project,
        })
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
            task.set_status(Status::parse(status)?, actor.user, now);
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
        self.save(actor, &task).await?;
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
        self.save(actor, &task).await?;
        self.view(id).await
    }

    pub async fn set_links(&self, actor: &Actor, id: TaskId, links: Vec<Link>) -> Result<TaskView> {
        let mut task = self.access(actor, id, Permission::TasksEdit).await?;
        task.set_links(links)?;
        task.updated_at = Utc::now();
        self.save(actor, &task).await?;
        self.view(id).await
    }

    /// Replaces the tasks that must be closed before this one can start.
    pub async fn set_blockers(&self, actor: &Actor, id: TaskId, blockers: &[TaskId]) -> Result<TaskView> {
        let mut task = self.access(actor, id, Permission::TasksEdit).await?;
        let blockers = self.check_blockers(&task, blockers).await?;
        let was = self.store.blockers(id).await?;
        let now = Utc::now();
        task.updated_at = now;
        // Also makes sure no claim keeps the actor out.
        self.save(actor, &task).await?;
        if !self.store.set_blockers(&task, &blockers).await? {
            return Err(invalid("those tasks would block each other in a circle, so none could start"));
        }
        let mut log = Vec::new();
        for view in &was {
            if !blockers.contains(&view.task.id) {
                log.push(format!("“{}” is no longer blocked by “{}”", task.title, view.task.title));
            }
        }
        for view in self.store.blockers(id).await? {
            if !was.iter().any(|old| old.task.id == view.task.id) {
                log.push(format!("“{}” is blocked by “{}”", task.title, view.task.title));
            }
        }
        for summary in log {
            let summary = format!("noted that {summary}");
            self.feed
                .record(Activity::new(task.project, Some(id), actor.user, "task.blockers", summary, now))
                .await?;
        }
        self.view(id).await
    }

    /// The blockers without repeats, if `task` can have them.
    async fn check_blockers(&self, task: &Task, blockers: &[TaskId]) -> Result<Vec<TaskId>> {
        let mut checked: Vec<TaskId> = Vec::new();
        for id in blockers {
            if checked.contains(id) {
                continue;
            }
            if *id == task.id {
                return Err(invalid("a task can't block itself"));
            }
            // Says the same for a task that's elsewhere as for one that doesn't exist.
            let blocker = self.store.task(*id).await?.filter(|blocker| blocker.project == task.project);
            let Some(blocker) = blocker else {
                return Err(invalid("a task can only be blocked by tasks in its own project"));
            };
            if task.parent == Some(blocker.id) || blocker.parent == Some(task.id) {
                return Err(invalid("a task and its own subtask can't block each other"));
            }
            checked.push(*id);
        }
        if checked.len() > MAX_BLOCKERS {
            return Err(invalid(format!("a task is blocked by at most {MAX_BLOCKERS} others")));
        }
        Ok(checked)
    }

    pub async fn delete(&self, actor: &Actor, id: TaskId) -> Result<()> {
        let task = self.access(actor, id, Permission::TasksEdit).await?;
        if !self.store.delete(id, Holder::of(actor), Utc::now()).await? {
            let refused = self.refused(actor, id).await;
            // Its own claim is fine, so it's a subtask's.
            return Err(match refused {
                Error::Conflict(_) => refused,
                _ => Error::Conflict("another app is working on one of its subtasks, so it can't be deleted now".into()),
            });
        }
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

    /// Claims the task for the app that's acting, or extends the claim it holds.
    pub async fn claim(&self, actor: &Actor, id: TaskId, length: Option<Length>) -> Result<(ClaimId, TaskView)> {
        let Some(agent) = &actor.agent else {
            return Err(invalid("claims are for connected apps; assign the task to yourself instead"));
        };
        let task = self.access(actor, id, Permission::TasksEdit).await?;
        if !task.status.is_open() {
            return Err(invalid(format!("the task is already {}", task.status.as_str())));
        }
        let now = Utc::now();
        if let Some(held) = actor.claim {
            if !self.store.renew(id, held, length, now).await? {
                return Err(self.refused(actor, id).await);
            }
            return Ok((held, self.view(id).await?));
        }
        let claim = Claim::new(actor.user, agent, length.unwrap_or(Length::DEFAULT), now);
        if !self.store.claim(id, &claim).await? {
            let open: Vec<String> = self
                .store
                .blockers(id)
                .await?
                .into_iter()
                .filter(|view| view.task.status.is_open())
                .map(|view| format!("“{}” ({})", view.task.title, view.task.id))
                .collect();
            if !open.is_empty() && task.live_claim(now).is_none() {
                return Err(Error::Conflict(format!(
                    "this task is blocked until these are done: {}. Work on one of those or on something else. \
                     If the user says it needn't wait, take them out of its blocked_by first.",
                    open.join(", ")
                )));
            }
            return Err(self.refused(actor, id).await);
        }
        self.people.reached(actor, Step::Claimed(id)).await?;
        self.feed
            .record(Activity::new(
                task.project,
                Some(id),
                actor.user,
                "task.claimed",
                format!("started “{}” with {agent}", task.title),
                now,
            ))
            .await?;
        Ok((claim.id, self.view(id).await?))
    }

    /// Ends a claim: an app its own, a person whichever there is. Fine if it's
    /// already over.
    pub async fn release(&self, actor: &Actor, id: TaskId) -> Result<TaskView> {
        let task = self.access(actor, id, Permission::TasksEdit).await?;
        if actor.agent.is_some() && actor.claim.is_none() {
            return Err(invalid("say which claim to release: the id claiming the task returned"));
        }
        let now = Utc::now();
        let held = if actor.agent.is_some() { actor.claim } else { None };
        if self.store.release(id, held, now).await?
            && let Some(claim) = task.live_claim(now)
        {
            let summary = match &actor.agent {
                Some(agent) => format!("released “{}” from {agent}", task.title),
                None => format!("took “{}” back from {}", task.title, claim.agent),
            };
            self.feed
                .record(Activity::new(task.project, Some(id), actor.user, "task.released", summary, now))
                .await?;
        }
        self.view(id).await
    }

    /// Keeps the claim an app holds going while it works on the task in ways that
    /// don't change it, such as commenting.
    pub async fn keep_claim(&self, actor: &Actor, id: TaskId) -> Result<()> {
        if let (Some(_), Some(claim)) = (&actor.agent, actor.claim) {
            self.store.renew(id, claim, None, Utc::now()).await?;
        }
        Ok(())
    }

    async fn save(&self, actor: &Actor, task: &Task) -> Result<()> {
        if self.store.save(task, Holder::of(actor)).await? {
            Ok(())
        } else {
            Err(self.refused(actor, task.id).await)
        }
    }

    /// Why a claim kept the actor out, in words an AI app can act on.
    async fn refused(&self, actor: &Actor, id: TaskId) -> Error {
        let task = match self.store.task(id).await {
            Ok(Some(task)) => task,
            Ok(None) => return Error::NotFound("task"),
            Err(error) => return error.into(),
        };
        if !task.status.is_open() && actor.claim.is_some() {
            return Error::Conflict(format!("the claim has ended: the task is {}", task.status.as_str()));
        }
        let now = Utc::now();
        match (task.live_claim(now), actor.claim) {
            (Some(claim), held) if held != Some(claim.id) => {
                let person = match self.people.one(claim.user).await {
                    Ok(person) => person.display_name,
                    Err(error) => return error,
                };
                let until = claim.expires_at.map_or_else(
                    || "it's done, with no time limit".to_owned(),
                    |end| {
                        let left = ((end - now).num_seconds() + 59) / 60;
                        format!("{} UTC, {left} min from now unless it's renewed", end.format("%H:%M"))
                    },
                );
                let ended = if held.is_some() { "your claim has ended, and " } else { "" };
                Error::Conflict(format!(
                    "{ended}{} (for {person}) has claimed this task until {until}. \
                     Work on something else, or comment on it; {person} can release it on the website.",
                    claim.agent,
                ))
            }
            (_, Some(held)) if task.claim.as_ref().is_none_or(|claim| claim.id != held) => {
                Error::Conflict("this claim has ended: it was released, or ran out. Claim the task again before going on.".into())
            }
            // It was in the way a moment ago.
            _ => Error::Invalid("the task just changed; try again".into()),
        }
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
