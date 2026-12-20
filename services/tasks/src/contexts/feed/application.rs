use std::sync::Arc;

use chrono::{DateTime, Utc};
use futures_util::future::BoxFuture;

pub use super::domain::{Activity, Logged, Notification, NotificationKind, shorten};
use crate::kernel::{NotificationId, ProjectId, Result, TaskId, UserId};

pub trait FeedStore: Send + Sync {
    fn record<'a>(&'a self, activity: &'a Activity) -> BoxFuture<'a, anyhow::Result<()>>;
    fn for_project(&self, project: ProjectId, limit: i64) -> BoxFuture<'_, anyhow::Result<Vec<Logged>>>;
    fn for_task(&self, task: TaskId, limit: i64) -> BoxFuture<'_, anyhow::Result<Vec<Logged>>>;
    fn notify<'a>(&'a self, notifications: &'a [Notification]) -> BoxFuture<'a, anyhow::Result<()>>;
    fn notifications(&self, user: UserId, limit: i64) -> BoxFuture<'_, anyhow::Result<Vec<Notification>>>;
    fn unread_count(&self, user: UserId) -> BoxFuture<'_, anyhow::Result<i64>>;
    /// Tasks with unread notifications for the user, by kind.
    fn unread_tasks(&self, user: UserId) -> BoxFuture<'_, anyhow::Result<Vec<(TaskId, String)>>>;
    /// Marks these (or, with none, all) of the user's notifications read.
    fn mark_read<'a>(&'a self, user: UserId, ids: &'a [NotificationId], now: DateTime<Utc>) -> BoxFuture<'a, anyhow::Result<()>>;
}

pub struct Feed {
    store: Arc<dyn FeedStore>,
}

impl Feed {
    const LOG_LIMIT: i64 = 200;
    const NOTIFICATION_LIMIT: i64 = 100;

    pub fn new(store: Arc<dyn FeedStore>) -> Self {
        Self { store }
    }

    pub async fn record(&self, activity: Activity) -> Result<()> {
        Ok(self.store.record(&activity).await?)
    }

    /// Callers check the actor may see the project or task.
    pub async fn project_log(&self, project: ProjectId) -> Result<Vec<Logged>> {
        Ok(self.store.for_project(project, Self::LOG_LIMIT).await?)
    }

    pub async fn task_log(&self, task: TaskId) -> Result<Vec<Logged>> {
        Ok(self.store.for_task(task, Self::LOG_LIMIT).await?)
    }

    /// Notifies each person, except the one who caused it.
    pub async fn notify(&self, notifications: Vec<Notification>) -> Result<()> {
        let notifications: Vec<Notification> = notifications
            .into_iter()
            .filter(|notification| notification.actor != Some(notification.user))
            .collect();
        if notifications.is_empty() {
            return Ok(());
        }
        Ok(self.store.notify(&notifications).await?)
    }

    pub async fn notifications(&self, user: UserId) -> Result<(Vec<Notification>, i64)> {
        let notifications = self.store.notifications(user, Self::NOTIFICATION_LIMIT).await?;
        let unread = self.store.unread_count(user).await?;
        Ok((notifications, unread))
    }

    pub async fn unread_count(&self, user: UserId) -> Result<i64> {
        Ok(self.store.unread_count(user).await?)
    }

    pub async fn unread_tasks(&self, user: UserId) -> Result<Vec<(TaskId, String)>> {
        Ok(self.store.unread_tasks(user).await?)
    }

    pub async fn mark_read(&self, user: UserId, ids: &[NotificationId], now: DateTime<Utc>) -> Result<()> {
        Ok(self.store.mark_read(user, ids, now).await?)
    }
}
