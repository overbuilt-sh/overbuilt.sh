use std::collections::HashSet;
use std::sync::Arc;

use chrono::Utc;
use futures_util::future::BoxFuture;

pub use super::domain::Comment;
use crate::contexts::feed::application::{Activity, Feed, Logged, Notification, NotificationKind, shorten};
use crate::contexts::projects::application::Projects;
use crate::contexts::tasks::application::Tasks;
use crate::kernel::{Actor, CommentId, Error, Permission, ProjectId, Result, TaskId, UserId};

pub trait CommentStore: Send + Sync {
    fn insert<'a>(&'a self, comment: &'a Comment) -> BoxFuture<'a, anyhow::Result<()>>;
    fn comment(&self, id: CommentId) -> BoxFuture<'_, anyhow::Result<Option<Comment>>>;
    fn for_task(&self, task: TaskId) -> BoxFuture<'_, anyhow::Result<Vec<Comment>>>;
    fn save<'a>(&'a self, comment: &'a Comment) -> BoxFuture<'a, anyhow::Result<()>>;
    fn delete(&self, id: CommentId) -> BoxFuture<'_, anyhow::Result<()>>;
}

pub struct Comments {
    store: Arc<dyn CommentStore>,
    tasks: Arc<Tasks>,
    projects: Arc<Projects>,
    feed: Arc<Feed>,
}

impl Comments {
    pub fn new(store: Arc<dyn CommentStore>, tasks: Arc<Tasks>, projects: Arc<Projects>, feed: Arc<Feed>) -> Self {
        Self {
            store,
            tasks,
            projects,
            feed,
        }
    }

    pub async fn list(&self, actor: &Actor, task: TaskId) -> Result<Vec<Comment>> {
        self.tasks.access(actor, task, Permission::CommentsRead).await?;
        Ok(self.store.for_task(task).await?)
    }

    pub async fn add(&self, actor: &Actor, task_id: TaskId, body: &str) -> Result<Comment> {
        let task = self.tasks.access(actor, task_id, Permission::CommentsEdit).await?;
        let now = Utc::now();
        let comment = Comment::new(task_id, actor.user, body, now)?;
        let earlier = self.store.for_task(task_id).await?;
        self.store.insert(&comment).await?;
        self.tasks.keep_claim(actor, task_id).await?;
        self.feed
            .record(Activity::new(
                task.project,
                Some(task_id),
                actor.user,
                "comment.added",
                format!("commented on “{}”", task.title),
                now,
            ))
            .await?;

        // Everyone involved who is still a member: assignee, creator, earlier commenters.
        let members: HashSet<UserId> = self
            .projects
            .members(task.project)
            .await?
            .into_iter()
            .map(|member| member.user)
            .collect();
        let mut involved: Vec<UserId> = Vec::new();
        for user in task
            .assignee
            .into_iter()
            .chain([task.created_by])
            .chain(earlier.iter().map(|comment| comment.author))
        {
            if members.contains(&user) && !involved.contains(&user) {
                involved.push(user);
            }
        }
        let title = format!("{} commented on “{}”", actor.display_name, task.title);
        let body = shorten(&comment.body, Notification::BODY_MAX_CHARS);
        let notifications = involved
            .into_iter()
            .map(|user| {
                Notification::new(
                    user,
                    NotificationKind::Comment,
                    &title,
                    &body,
                    Some(task_id),
                    Some(task.project),
                    Some(actor.user),
                    now,
                )
            })
            .collect();
        self.feed.notify(notifications).await?;
        Ok(comment)
    }

    pub async fn edit(&self, actor: &Actor, id: CommentId, body: &str) -> Result<Comment> {
        let mut comment = self.own(actor, id).await?;
        comment.edit(body, Utc::now())?;
        self.store.save(&comment).await?;
        Ok(comment)
    }

    pub async fn delete(&self, actor: &Actor, id: CommentId) -> Result<()> {
        self.own(actor, id).await?;
        Ok(self.store.delete(id).await?)
    }

    /// The actor's own comment, on a task they may still comment on.
    async fn own(&self, actor: &Actor, id: CommentId) -> Result<Comment> {
        let comment = self.store.comment(id).await?.ok_or(Error::NotFound("comment"))?;
        self.tasks
            .access(actor, comment.task, Permission::CommentsEdit)
            .await
            .map_err(|error| match error {
                Error::NotFound(_) => Error::NotFound("comment"),
                other => other,
            })?;
        if comment.author != actor.user {
            return Err(Error::Forbidden("only the author can change a comment".into()));
        }
        Ok(comment)
    }

    pub async fn task_activity(&self, actor: &Actor, task: TaskId) -> Result<Vec<Logged>> {
        self.tasks.access(actor, task, Permission::TasksRead).await?;
        self.feed.task_log(task).await
    }

    pub async fn project_activity(&self, actor: &Actor, project: ProjectId) -> Result<Vec<Logged>> {
        self.projects.access(actor, project, Permission::ProjectsRead).await?;
        self.feed.project_log(project).await
    }
}
