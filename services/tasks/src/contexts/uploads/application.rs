use std::sync::Arc;

use chrono::Utc;
use futures_util::future::BoxFuture;

pub use super::domain::{MAX_BYTES, Upload};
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
}

pub trait UploadStore: Send + Sync {
    fn insert<'a>(&'a self, upload: &'a Upload) -> BoxFuture<'a, anyhow::Result<()>>;
    fn upload(&self, id: UploadId) -> BoxFuture<'_, anyhow::Result<Option<Upload>>>;
}

pub struct Uploads {
    objects: Arc<dyn ObjectStore>,
    records: Arc<dyn UploadStore>,
    tasks: Arc<Tasks>,
    /// Where clients reach the api, for image URLs.
    api_url: String,
}

impl Uploads {
    pub fn new(objects: Arc<dyn ObjectStore>, records: Arc<dyn UploadStore>, tasks: Arc<Tasks>, api_url: &str) -> Self {
        Self {
            objects,
            records,
            tasks,
            api_url: api_url.trim_end_matches('/').to_owned(),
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
