use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, bail};
use futures_util::future::BoxFuture;
use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};
use sqlx::PgPool;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::application::{ObjectStore, Served, Upload, UploadStore};
use crate::kernel::{TaskId, UploadId, UserId};

/// A private Cloudflare R2 bucket (any S3-compatible store), read and written
/// with signed URLs that expire.
pub struct R2Store {
    bucket: Bucket,
    credentials: Credentials,
    http: reqwest::Client,
}

impl R2Store {
    pub fn new(endpoint: &str, bucket: &str, access_key_id: &str, secret_access_key: &str) -> anyhow::Result<Self> {
        let endpoint = endpoint.parse().context("R2_ENDPOINT isn't a URL")?;
        Ok(Self {
            bucket: Bucket::new(endpoint, UrlStyle::Path, bucket.to_owned(), "auto").context("R2 bucket")?,
            credentials: Credentials::new(access_key_id, secret_access_key),
            http: reqwest::Client::builder().timeout(Duration::from_secs(30)).build()?,
        })
    }
}

impl ObjectStore for R2Store {
    fn put<'a>(&'a self, key: &'a str, content_type: &'a str, data: Vec<u8>) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            let url = self.bucket.put_object(Some(&self.credentials), key).sign(Duration::from_secs(60));
            let response = self
                .http
                .put(url)
                .header("content-type", content_type)
                .header("cache-control", "private, max-age=31536000, immutable")
                .body(data)
                .send()
                .await
                .context("storing the upload")?;
            if !response.status().is_success() {
                let status = response.status();
                let body = response.text().await.unwrap_or_default();
                bail!("storing the upload failed: {status} {}", body.chars().take(300).collect::<String>());
            }
            Ok(())
        })
    }

    fn serve<'a>(&'a self, upload: &'a Upload) -> BoxFuture<'a, anyhow::Result<Served>> {
        let mut action = self.bucket.get_object(Some(&self.credentials), &upload.key);
        // R2 answers with these instead of what's stored, so a file that isn't
        // an image always downloads.
        let content_type = if upload.image().is_some() {
            upload.content_type.as_str()
        } else {
            "application/octet-stream"
        };
        action.query_mut().insert("response-content-type", content_type.to_owned());
        action.query_mut().insert("response-content-disposition", upload.disposition());
        // Long enough for a page to load it, short enough that a copied link
        // soon stops working.
        let url = action.sign(Duration::from_secs(600));
        Box::pin(async move { Ok(Served::Redirect(url.into())) })
    }
}

/// A directory, for running locally and in tests.
pub struct LocalStore {
    pub dir: PathBuf,
}

impl ObjectStore for LocalStore {
    fn put<'a>(&'a self, key: &'a str, _content_type: &'a str, data: Vec<u8>) -> BoxFuture<'a, anyhow::Result<()>> {
        let path = self.dir.join(key);
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&path, data)
            })
            .await?
            .context("storing the upload")
        })
    }

    fn serve<'a>(&'a self, upload: &'a Upload) -> BoxFuture<'a, anyhow::Result<Served>> {
        let path = self.dir.join(&upload.key);
        Box::pin(async move {
            let data = tokio::task::spawn_blocking(move || std::fs::read(path))
                .await?
                .context("reading the upload")?;
            Ok(Served::Bytes(data))
        })
    }
}

/// Stands in when production has no R2 keys: every upload fails, loudly.
pub struct Unconfigured;

impl ObjectStore for Unconfigured {
    fn put<'a>(&'a self, _key: &'a str, _content_type: &'a str, _data: Vec<u8>) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async { bail!("uploads need R2_ACCESS_KEY_ID, R2_SECRET_ACCESS_KEY and R2_ENDPOINT") })
    }

    fn serve<'a>(&'a self, _upload: &'a Upload) -> BoxFuture<'a, anyhow::Result<Served>> {
        Box::pin(async { bail!("uploads need R2_ACCESS_KEY_ID, R2_SECRET_ACCESS_KEY and R2_ENDPOINT") })
    }
}

pub struct PgUploads {
    db: PgPool,
}

impl PgUploads {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

impl UploadStore for PgUploads {
    fn insert<'a>(&'a self, upload: &'a Upload) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            sqlx::query(
                "INSERT INTO uploads (id, owner_id, task_id, key, name, content_type, bytes, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            )
            .bind(upload.id.as_uuid())
            .bind(upload.owner.as_uuid())
            .bind(upload.task.as_uuid())
            .bind(&upload.key)
            .bind(&upload.name)
            .bind(&upload.content_type)
            .bind(i64::try_from(upload.bytes)?)
            .bind(upload.created_at)
            .execute(&self.db)
            .await?;
            Ok(())
        })
    }

    fn upload(&self, id: UploadId) -> BoxFuture<'_, anyhow::Result<Option<Upload>>> {
        type Row = (Uuid, Uuid, Uuid, String, String, String, i64, DateTime<Utc>);
        Box::pin(async move {
            let row: Option<Row> =
                sqlx::query_as("SELECT id, owner_id, task_id, key, name, content_type, bytes, created_at FROM uploads WHERE id = $1")
                    .bind(id.as_uuid())
                    .fetch_optional(&self.db)
                    .await?;
            row.map(|(id, owner, task, key, name, content_type, bytes, created_at)| {
                Ok(Upload {
                    id: UploadId::from_uuid(id),
                    owner: UserId::from_uuid(owner),
                    task: TaskId::from_uuid(task),
                    key,
                    name,
                    content_type,
                    bytes: usize::try_from(bytes)?,
                    created_at,
                })
            })
            .transpose()
        })
    }
}
