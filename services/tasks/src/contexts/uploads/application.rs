use std::sync::Arc;

use std::time::Duration;

use chrono::{DateTime, Utc};
use futures_util::future::BoxFuture;

pub use super::domain::{KEEP_UNUSED_SECS, MAX_BYTES, Upload};
use crate::contexts::tasks::application::Tasks;
use crate::kernel::{Actor, Error, Permission, Result, TaskId, UploadId};

/// How to hand a stored file to someone allowed to see it.
pub enum Served {
    /// To a short-lived signed URL (R2), so the bytes don't pass through the api.
    Redirect(String),
    /// The bytes themselves (the local store).
    Bytes(Vec<u8>),
}

/// Where uploaded files are kept: a private R2 bucket in production, a
/// directory locally. Nothing in it is public.
pub trait ObjectStore: Send + Sync {
    fn put<'a>(&'a self, key: &'a str, content_type: &'a str, data: Vec<u8>) -> BoxFuture<'a, anyhow::Result<()>>;
    /// Hands out a stored file, with the type and Content-Disposition to send it with.
    fn serve<'a>(&'a self, upload: &'a Upload) -> BoxFuture<'a, anyhow::Result<Served>>;
    /// Removes a stored file; one already gone is fine.
    fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, anyhow::Result<()>>;
}

pub trait UploadStore: Send + Sync {
    fn insert<'a>(&'a self, upload: &'a Upload) -> BoxFuture<'a, anyhow::Result<()>>;
    fn upload(&self, id: UploadId) -> BoxFuture<'_, anyhow::Result<Option<Upload>>>;
    /// Marks files that stopped being used (in neither their task's notes nor
    /// its comments, or the task is gone) as unused since `now`, and unmarks
    /// files used again.
    fn mark_unused(&self, now: DateTime<Utc>) -> BoxFuture<'_, anyhow::Result<()>>;
    /// Up to `limit` files unused since `before` or earlier: their ids and keys.
    fn unused_since(&self, before: DateTime<Utc>, limit: i64) -> BoxFuture<'_, anyhow::Result<Vec<(UploadId, String)>>>;
    fn delete(&self, id: UploadId) -> BoxFuture<'_, anyhow::Result<()>>;
}

pub struct Uploads {
    objects: Arc<dyn ObjectStore>,
    records: Arc<dyn UploadStore>,
    tasks: Arc<Tasks>,
    /// Where clients reach the api, for image URLs.
    api_url: String,
    /// How long a file may go unused before it's deleted.
    keep_unused: Duration,
}

impl Uploads {
    pub fn new(objects: Arc<dyn ObjectStore>, records: Arc<dyn UploadStore>, tasks: Arc<Tasks>, api_url: &str) -> Self {
        Self {
            objects,
            records,
            tasks,
            api_url: api_url.trim_end_matches('/').to_owned(),
            keep_unused: Duration::from_secs(KEEP_UNUSED_SECS),
        }
    }

    pub fn keeping_unused_for(mut self, keep_unused: Duration) -> Self {
        self.keep_unused = keep_unused;
        self
    }

    /// Deletes files that have gone unused for `keep_unused`: removed from
    /// the notes and comments they were added to, never saved in them, or on
    /// a task that was deleted. Returns how many went.
    pub async fn sweep(&self, now: DateTime<Utc>) -> anyhow::Result<usize> {
        const BATCH: i64 = 200;
        self.records.mark_unused(now).await?;
        let before = now - chrono::Duration::from_std(self.keep_unused)?;
        let mut deleted = 0;
        loop {
            let batch = self.records.unused_since(before, BATCH).await?;
            for (id, key) in &batch {
                // The file first: a record left behind is retried next time,
                // while a file without its record would never be found again.
                self.objects.delete(key).await?;
                self.records.delete(*id).await?;
                deleted += 1;
            }
            if batch.len() < usize::try_from(BATCH)? {
                return Ok(deleted);
            }
        }
    }

    pub async fn run_sweeps(self: Arc<Self>, every: Duration) {
        let mut interval = tokio::time::interval(every);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            match self.sweep(Utc::now()).await {
                Ok(0) => {}
                Ok(deleted) => tracing::info!(deleted, "deleted unused uploads"),
                Err(error) => tracing::error!(%error, "deleting unused uploads failed"),
            }
        }
    }

    /// Stores a file for a task's notes or comments. Whoever may edit the
    /// task, or comment on it, may add one.
    pub async fn upload(&self, actor: &Actor, task: TaskId, name: &str, declared_type: &str, data: Vec<u8>) -> Result<Upload> {
        if self.tasks.access(actor, task, Permission::TasksEdit).await.is_err() {
            self.tasks.access(actor, task, Permission::CommentsEdit).await?;
        }
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|error| anyhow::anyhow!("no randomness for a file name: {error}"))?;
        let upload = Upload::new(actor.user, task, name, declared_type, &data, random, Utc::now())?;
        self.objects.put(&upload.key, &upload.content_type, data).await?;
        self.records.insert(&upload).await?;
        Ok(upload)
    }

    /// A file, for someone who can see its task (its notes or its comments).
    /// Anyone else is told it doesn't exist.
    pub async fn open(&self, actor: &Actor, id: UploadId) -> Result<(Upload, Served)> {
        let upload = self.records.upload(id).await?.ok_or(Error::NotFound("file"))?;
        let may_see = self.tasks.access(actor, upload.task, Permission::TasksRead).await.is_ok()
            || self.tasks.access(actor, upload.task, Permission::CommentsRead).await.is_ok();
        if !may_see {
            return Err(Error::NotFound("file"));
        }
        let served = self.objects.serve(&upload).await?;
        Ok((upload, served))
    }

    pub fn url(&self, upload: &Upload) -> String {
        format!("{}/tasks/v1/uploads/{}", self.api_url, upload.id)
    }
}
