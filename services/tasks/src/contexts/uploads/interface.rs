//! `POST /tasks/v1/uploads?task_id=…&name=…` takes a file as the raw request
//! body (not JSON, so it isn't in the TypeSpec contract), typed by its
//! Content-Type, and answers with its URL and Markdown.
//! `GET /tasks/v1/uploads/{id}` hands it to people who can see that task,
//! with their session cookie (as an <img> on *.overbuilt.sh) or a token.
//!
//! Only images are ever shown inline. Anything else downloads, and when the
//! api sends the bytes itself (locally) it's sandboxed, so an uploaded HTML or
//! SVG file can't run as a page on the api's origin.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::json;

use super::application::{MAX_BYTES, Served, Upload};
use crate::App;
use crate::contexts::tasks::task_id;
use crate::http::id;
use crate::kernel::{Error, UploadId};

pub const PATH: &str = "/tasks/v1/uploads";

pub fn router(app: Arc<App>) -> axum::Router {
    axum::Router::new()
        // Room for the largest file plus a little.
        .route(PATH, post(upload).layer(DefaultBodyLimit::max(MAX_BYTES + 64 * 1024)))
        .route(&format!("{PATH}/{{id}}"), get(open))
        .with_state(app)
}

fn failure(error: Error) -> Response {
    let status = match &error {
        Error::Unauthenticated => StatusCode::UNAUTHORIZED,
        Error::Forbidden(_) => StatusCode::FORBIDDEN,
        Error::Conflict(_) => StatusCode::CONFLICT,
        Error::NotFound(_) => StatusCode::NOT_FOUND,
        Error::Invalid(_) => StatusCode::BAD_REQUEST,
        Error::Internal(cause) => {
            let message = crate::http::log_internal(cause);
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "message": message }))).into_response();
        }
    };
    (status, Json(json!({ "message": error.to_string() }))).into_response()
}

async fn upload(State(app): State<Arc<App>>, Query(query): Query<HashMap<String, String>>, headers: HeaderMap, body: Bytes) -> Response {
    let result = async {
        let actor = app.actor(&headers).await?;
        let task = task_id(query.get("task_id").map_or("", String::as_str))?;
        let name = query.get("name").map_or("file", String::as_str);
        let declared = headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        app.uploads.upload(&actor, task, name, declared, body.to_vec()).await
    }
    .await;
    match result {
        Ok(upload) => (StatusCode::CREATED, Json(upload_json(&app, &upload))).into_response(),
        Err(error) => failure(error),
    }
}

pub fn upload_json(app: &App, upload: &Upload) -> serde_json::Value {
    let url = app.uploads.url(upload);
    json!({
        "id": upload.id.to_string(),
        "name": upload.name,
        "content_type": upload.content_type,
        "bytes": upload.bytes,
        "image": upload.image().is_some(),
        "markdown": upload.markdown(&url),
        "url": url,
    })
}

async fn open(State(app): State<Arc<App>>, Path(raw): Path<String>, headers: HeaderMap) -> Response {
    let result = async {
        let actor = app.actor(&headers).await?;
        app.uploads.open(&actor, id(&raw, UploadId::parse, "file")?).await
    }
    .await;
    // Browsers may keep it for a few minutes, but only for this person.
    let cache = (header::CACHE_CONTROL, "private, max-age=300");
    match result {
        Ok((_, Served::Redirect(url))) => (StatusCode::FOUND, [(header::LOCATION, url.as_str()), cache]).into_response(),
        Ok((upload, Served::Bytes(data))) => {
            let content_type = if upload.image().is_some() {
                upload.content_type.as_str()
            } else {
                "application/octet-stream"
            };
            let disposition = upload.disposition();
            let headers = [
                (header::CONTENT_TYPE, content_type),
                (header::CONTENT_DISPOSITION, disposition.as_str()),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (header::CONTENT_SECURITY_POLICY, "sandbox; default-src 'none'"),
                cache,
            ];
            (headers, data).into_response()
        }
        Err(error) => failure(error),
    }
}
