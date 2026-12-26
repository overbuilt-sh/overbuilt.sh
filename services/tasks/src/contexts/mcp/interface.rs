//! A Model Context Protocol server over the Streamable HTTP transport, stateless:
//! every `POST /tasks/v1/mcp` carries one JSON-RPC message and gets a JSON
//! answer. Tools call the same use cases as the HTTP API, as the person whose
//! token it is, within that token's policies.
//!
//! Without a credential it answers 401 with a `WWW-Authenticate` header naming
//! the protected-resource metadata, which tells clients where to get a token
//! (identity's OAuth server).

use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use kit::Environment;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::App;
use crate::contexts::comments::{activity_dtos, comment_dto, comment_dtos};
use crate::contexts::home::notification_list;
use crate::contexts::projects::application::ProjectChanges;
use crate::contexts::projects::{
    delete_workspace, invitation_dtos, named, project_detail_dto, project_dtos, remove_project_member, remove_workspace_member,
    workspace_detail_dto, workspace_dto, workspace_invitation_dtos,
};
use crate::contexts::tasks::application::{Link, TaskChanges};
use crate::contexts::tasks::{ListFilters, claim, list, new_task, task_dtos, task_id, task_ids};
use crate::contexts::uploads::upload_json;
use crate::http::{claim_id as parse_claim_id, id, parse_date, parse_timestamp};
use crate::kernel::{Actor, CommentId, Error, InvitationId, NotificationId, ProjectId, UserId, WorkspaceId};

const PATH: &str = "/tasks/v1/mcp";
const METADATA_PATH: &str = "/.well-known/oauth-protected-resource/tasks/v1/mcp";
const PROTOCOL_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

/// Permissions a token for the MCP server is asked for by default.
const SCOPES: [&str; 6] = [
    "tasks.projects.read",
    "tasks.projects.edit",
    "tasks.tasks.read",
    "tasks.tasks.edit",
    "tasks.comments.read",
    "tasks.comments.edit",
];

struct Mcp {
    app: Arc<App>,
    /// Where this server is, as clients reach it.
    resource: String,
    /// The OAuth authorization server: identity.
    issuer: String,
}

pub fn router(app: Arc<App>, config: &kit::Config) -> anyhow::Result<axum::Router> {
    let local = config.environment == Environment::Local;
    let api_url = match config.setting("API_URL") {
        Some(url) => url,
        None if local => "http://localhost:7101".into(),
        None => anyhow::bail!("API_URL (where clients reach the API, e.g. https://api.overbuilt.sh) is required"),
    };
    let issuer = config.setting("OAUTH_ISSUER").unwrap_or_else(|| {
        if local && config.setting("API_URL").is_none() {
            "http://localhost:7100".into()
        } else {
            api_url.clone()
        }
    });
    let mcp = Arc::new(Mcp {
        app,
        resource: format!("{}{PATH}", api_url.trim_end_matches('/')),
        issuer: issuer.trim_end_matches('/').to_owned(),
    });
    Ok(axum::Router::new()
        .route(PATH, get(no_stream).post(handle).delete(no_session))
        .route(METADATA_PATH, get(metadata))
        .with_state(mcp))
}

/// RFC 9728 protected-resource metadata.
async fn metadata(State(mcp): State<Arc<Mcp>>) -> Json<Value> {
    Json(json!({
        "resource": mcp.resource,
        "authorization_servers": [mcp.issuer],
        "scopes_supported": SCOPES,
        "bearer_methods_supported": ["header"],
        "resource_name": "Overbuilt Tasks",
    }))
}

/// This server never streams; clients fall back to plain POSTs.
async fn no_stream() -> StatusCode {
    StatusCode::METHOD_NOT_ALLOWED
}

/// There are no sessions to end.
async fn no_session() -> StatusCode {
    StatusCode::METHOD_NOT_ALLOWED
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    id: Option<Value>,
    method: Option<String>,
    #[serde(default)]
    params: Value,
}

fn rpc_result(id: Value, result: Value) -> Response {
    Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response()
}

fn rpc_error(id: Value, code: i64, message: impl Into<String>) -> Response {
    Json(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message.into() } })).into_response()
}

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const INTERNAL_ERROR: i64 = -32603;

async fn handle(State(mcp): State<Arc<Mcp>>, headers: HeaderMap, body: Bytes) -> Response {
    let actor = match mcp.app.actor(&headers).await {
        Ok(actor) => actor,
        Err(Error::Unauthenticated) => return mcp.unauthorized(),
        Err(error) => return rpc_error(Value::Null, INTERNAL_ERROR, crate::http::log_internal(error)),
    };
    let message: Message = match serde_json::from_slice(&body) {
        Ok(message) => message,
        Err(error) => return rpc_error(Value::Null, PARSE_ERROR, format!("not a JSON-RPC message: {error}")),
    };
    let Some(method) = message.method else {
        // A response or something else for us to accept and ignore.
        return StatusCode::ACCEPTED.into_response();
    };
    let Some(id) = message.id else {
        // Notifications (e.g. notifications/initialized) need no answer.
        return StatusCode::ACCEPTED.into_response();
    };
    match method.as_str() {
        "initialize" => rpc_result(id, initialize(&message.params)),
        "ping" => rpc_result(id, json!({})),
        "tools/list" => rpc_result(id, json!({ "tools": tools() })),
        "tools/call" => {
            let Some(name) = message.params.get("name").and_then(Value::as_str) else {
                return rpc_error(id, INVALID_PARAMS, "tools/call needs a tool name");
            };
            let arguments = message.params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match mcp.call(&actor, name, arguments).await {
                Ok(result) => rpc_result(id, tool_result(&result, false)),
                Err(ToolError::UnknownTool) => rpc_error(id, INVALID_PARAMS, format!("there's no tool called {name}")),
                Err(ToolError::Arguments(message)) => rpc_error(id, INVALID_PARAMS, message),
                Err(ToolError::Failed(Error::Internal(cause))) => rpc_error(id, INTERNAL_ERROR, crate::http::log_internal(cause)),
                // What the model can act on (not found, not allowed, invalid) is a tool result.
                Err(ToolError::Failed(error)) => rpc_result(id, tool_result(&json!({ "error": error.to_string() }), true)),
            }
        }
        "resources/list" => rpc_result(id, json!({ "resources": [] })),
        "prompts/list" => rpc_result(id, json!({ "prompts": [] })),
        _ if method.is_empty() => rpc_error(id, INVALID_REQUEST, "missing method"),
        _ => rpc_error(id, METHOD_NOT_FOUND, format!("no method {method}")),
    }
}

impl Mcp {
    fn unauthorized(&self) -> Response {
        let base = self.resource.trim_end_matches(PATH);
        let challenge = format!(r#"Bearer resource_metadata="{base}{METADATA_PATH}", scope="{}""#, SCOPES.join(" "));
        let mut response = (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "message": "sign in first: send an Overbuilt API or OAuth token as a bearer token" })),
        )
            .into_response();
        if let Ok(value) = HeaderValue::from_str(&challenge) {
            response.headers_mut().insert(header::WWW_AUTHENTICATE, value);
        }
        response
    }
}

fn initialize(params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or_default();
    let version = PROTOCOL_VERSIONS
        .into_iter()
        .find(|version| *version == asked)
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "overbuilt-tasks", "title": "Overbuilt Tasks", "version": env!("CARGO_PKG_VERSION") },
        "instructions": "Overbuilt Tasks: the user's projects and tasks. Start with what_needs_attention, or list_workspaces and list_projects to see how the user's work is organized. \
            \n\nWorkspaces group projects, e.g. one per company, client or team. A project is either in one workspace or at the top level. \
            Everyone in a workspace can see and work in all of its projects, including ones added later, so putting a project in a workspace shares it with them. \
            A project shared with someone on its own shows at their top level. \
            When the user names a workspace, create projects there (create_project with workspace_id) and file existing ones with move_project; create_workspace makes a new one. \
            get_workspace lists its members; its owner can invite_to_workspace by email, resend_workspace_invitation, cancel_workspace_invitation and remove_workspace_member, rename_workspace and delete_workspace. \
            A project's owner can delete_project, which deletes its tasks too; confirm deletions with the user first. \
            get_project lists a project's members, whose ids are what assignee_id takes; invite_to_project shares a single project. \
            Invitations the user received are in list_invitations (accept_invitation, decline_invitation); notifications in list_notifications; history in get_activity. \
            Only a project's owner can move it, and only into a workspace they're in. \
            \n\nBefore you start working on a task yourself, claim_task it, so another assistant doesn't start on it too. The first claim wins: if the task is taken, pick another. \
            Keep the claim_id it returns and pass it to every update_task, add_comment, complete_task and delete_task on that task; each one restarts the claim's clock. \
            A claim runs out after 15 minutes without use; for slower work ask for up to 360 minutes, or for until_done when you can't tell how long it will take. \
            complete_task ends a claim, and so does release_task if you stop without finishing: never leave an until_done claim behind, as it doesn't run out by itself. \
            A task's claim says which app has it and until when; leave those alone. Just adding, organizing or editing tasks for the user needs no claim. \
            \n\nWhen a task can't start until others are done, say so with blocked_by, on create_task or update_task; do this when you break work into tasks that build on each other. \
            A task with open_blockers can't be claimed yet: work on one of those or on something else. Completing the last one frees it. \
            \n\nTasks without a project go to the user's inbox. Notes and comments are GitHub-flavored Markdown; to include an image or attach any other file, upload_file it and put the Markdown it returns in them. Statuses: todo, in_progress, waiting, done, cancelled. \
            Priorities: none, low, medium, high, urgent. Dates are YYYY-MM-DD; times are RFC 3339 in UTC.",
    })
}

fn tool_result(value: &Value, is_error: bool) -> Value {
    let text = serde_json::to_string_pretty(value).unwrap_or_default();
    let mut result = json!({ "content": [{ "type": "text", "text": text }], "isError": is_error });
    if value.is_object() {
        result["structuredContent"] = value.clone();
    }
    result
}

enum ToolError {
    UnknownTool,
    Arguments(String),
    Failed(Error),
}

impl From<Error> for ToolError {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

fn args<T: DeserializeOwned>(arguments: Value) -> Result<T, ToolError> {
    serde_json::from_value(arguments).map_err(|error| ToolError::Arguments(format!("invalid arguments: {error}")))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListProjectsArgs {
    #[serde(default)]
    include_archived: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateProjectArgs {
    name: String,
    description: Option<String>,
    color: Option<String>,
    workspace_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateWorkspaceArgs {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceArgs {
    workspace_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenameWorkspaceArgs {
    workspace_id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InviteArgs {
    workspace_id: String,
    email: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceMemberArgs {
    workspace_id: String,
    user_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceInvitationArgs {
    workspace_id: String,
    invitation_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectArgs {
    project_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateProjectArgs {
    project_id: String,
    name: Option<String>,
    description: Option<String>,
    color: Option<String>,
    archived: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectInviteArgs {
    project_id: String,
    email: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectInvitationArgs {
    project_id: String,
    invitation_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectMemberArgs {
    project_id: String,
    user_id: String,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum InvitationKind {
    Project,
    Workspace,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RespondArgs {
    invitation_id: String,
    kind: InvitationKind,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditCommentArgs {
    comment_id: String,
    body: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommentRefArgs {
    comment_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActivityArgs {
    task_id: Option<String>,
    project_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkReadArgs {
    notification_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArgs {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UploadFileArgs {
    task_id: String,
    name: String,
    data_base64: String,
    content_type: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveProjectArgs {
    project_id: String,
    /// None (null) moves it back to the top level.
    workspace_id: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ListTasksArgs {
    project_id: Option<String>,
    parent_id: Option<String>,
    status: Option<String>,
    tag: Option<String>,
    assignee: Option<String>,
    query: Option<String>,
    due_before: Option<String>,
    limit: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskArgs {
    task_id: String,
}

/// A task to change, with the claim held on it, if any.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimableArgs {
    task_id: String,
    claim_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimTaskArgs {
    task_id: String,
    minutes: Option<i32>,
    #[serde(default)]
    until_done: bool,
    claim_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleaseTaskArgs {
    task_id: String,
    claim_id: String,
}

/// The actor, holding the claim a tool was given, if it was.
fn holding(actor: &Actor, claim_id: Option<String>) -> Result<Actor, Error> {
    let claim = claim_id.as_deref().map(parse_claim_id).transpose()?;
    Ok(actor.clone().holding(claim.or(actor.claim)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkArgs {
    url: String,
    title: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateTaskArgs {
    title: String,
    project_id: Option<String>,
    parent_id: Option<String>,
    notes: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    due_date: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    links: Vec<LinkArgs>,
    assignee_id: Option<String>,
    reminder_at: Option<String>,
    #[serde(default)]
    blocked_by: Vec<String>,
}

/// `Some(None)` when the field is present and null, to clear it.
fn present<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateTaskArgs {
    task_id: String,
    claim_id: Option<String>,
    title: Option<String>,
    notes: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    #[serde(default, deserialize_with = "present")]
    due_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    assignee_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    reminder_at: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    snoozed_until: Option<Option<String>>,
    project_id: Option<String>,
    tags: Option<Vec<String>>,
    links: Option<Vec<LinkArgs>>,
    blocked_by: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommentArgs {
    task_id: String,
    claim_id: Option<String>,
    body: String,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct AttentionArgs {
    today: Option<String>,
}

fn links(links: Vec<LinkArgs>) -> Result<Vec<Link>, Error> {
    links.into_iter().map(|link| Link::new(&link.url, link.title.as_deref())).collect()
}

fn to_json<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

impl Mcp {
    async fn call(&self, actor: &Actor, name: &str, arguments: Value) -> Result<Value, ToolError> {
        let app = &*self.app;
        let arguments = if arguments.is_null() { json!({}) } else { arguments };
        Ok(match name {
            "whoami" => json!({ "user_id": actor.user.to_string(), "display_name": actor.display_name, "email": actor.email }),
            "list_projects" => {
                let ListProjectsArgs { include_archived } = args(arguments)?;
                let views = app.projects.list(actor, include_archived).await?;
                json!({ "projects": to_json(&project_dtos(app, &views).await?) })
            }
            "create_project" => {
                let CreateProjectArgs {
                    name,
                    description,
                    color,
                    workspace_id,
                } = args(arguments)?;
                let workspace = workspace_id
                    .as_deref()
                    .map(|raw| id(raw, WorkspaceId::parse, "workspace"))
                    .transpose()?;
                let view = app
                    .projects
                    .create(
                        actor,
                        &name,
                        description.as_deref().unwrap_or_default(),
                        color.as_deref(),
                        workspace,
                    )
                    .await?;
                to_json(&project_dtos(app, &[view]).await?.remove(0))
            }
            "list_workspaces" => {
                let views = app.projects.workspaces(actor).await?;
                json!({ "workspaces": views.iter().map(|view| to_json(&workspace_dto(view))).collect::<Vec<_>>() })
            }
            "create_workspace" => {
                let CreateWorkspaceArgs { name } = args(arguments)?;
                to_json(&workspace_dto(&app.projects.create_workspace(actor, &name).await?))
            }
            "get_workspace" => {
                let WorkspaceArgs { workspace_id } = args(arguments)?;
                let workspace = id(&workspace_id, WorkspaceId::parse, "workspace")?;
                to_json(&workspace_detail_dto(app, actor, workspace).await?)
            }
            "rename_workspace" => {
                let RenameWorkspaceArgs { workspace_id, name } = args(arguments)?;
                let workspace = id(&workspace_id, WorkspaceId::parse, "workspace")?;
                to_json(&workspace_dto(&app.projects.rename_workspace(actor, workspace, &name).await?))
            }
            "invite_to_workspace" => {
                let InviteArgs { workspace_id, email } = args(arguments)?;
                let workspace = id(&workspace_id, WorkspaceId::parse, "workspace")?;
                app.projects.invite_to_workspace(actor, workspace, &email).await?;
                // The detail shows the new invitation among the pending ones.
                to_json(&workspace_detail_dto(app, actor, workspace).await?)
            }
            "resend_workspace_invitation" => {
                let WorkspaceInvitationArgs {
                    workspace_id,
                    invitation_id,
                } = args(arguments)?;
                let workspace = id(&workspace_id, WorkspaceId::parse, "workspace")?;
                let invitation = id(&invitation_id, InvitationId::parse, "invitation")?;
                app.projects.resend_workspace_invitation(actor, workspace, invitation).await?;
                to_json(&workspace_detail_dto(app, actor, workspace).await?)
            }
            "cancel_workspace_invitation" => {
                let WorkspaceInvitationArgs {
                    workspace_id,
                    invitation_id,
                } = args(arguments)?;
                let workspace = id(&workspace_id, WorkspaceId::parse, "workspace")?;
                let invitation = id(&invitation_id, InvitationId::parse, "invitation")?;
                app.projects.cancel_workspace_invitation(actor, workspace, invitation).await?;
                json!({ "cancelled": true })
            }
            "remove_workspace_member" => {
                let WorkspaceMemberArgs { workspace_id, user_id } = args(arguments)?;
                let workspace = id(&workspace_id, WorkspaceId::parse, "workspace")?;
                let user = id(&user_id, UserId::parse, "member")?;
                remove_workspace_member(app, actor, workspace, user).await?;
                json!({ "removed": true })
            }
            "delete_project" => {
                let ProjectArgs { project_id } = args(arguments)?;
                app.projects.delete(actor, id(&project_id, ProjectId::parse, "project")?).await?;
                json!({ "deleted": true })
            }
            "delete_workspace" => {
                let WorkspaceArgs { workspace_id } = args(arguments)?;
                delete_workspace(app, actor, id(&workspace_id, WorkspaceId::parse, "workspace")?).await?;
                json!({ "deleted": true })
            }
            "get_project" => {
                let ProjectArgs { project_id } = args(arguments)?;
                to_json(&project_detail_dto(app, actor, id(&project_id, ProjectId::parse, "project")?).await?)
            }
            "update_project" => {
                let UpdateProjectArgs {
                    project_id,
                    name,
                    description,
                    color,
                    archived,
                } = args(arguments)?;
                let changes = ProjectChanges {
                    name,
                    description,
                    color,
                    archived,
                    ..ProjectChanges::default()
                };
                let view = app
                    .projects
                    .update(actor, id(&project_id, ProjectId::parse, "project")?, changes)
                    .await?;
                to_json(&project_dtos(app, &[view]).await?.remove(0))
            }
            "invite_to_project" => {
                let ProjectInviteArgs { project_id, email } = args(arguments)?;
                let project = id(&project_id, ProjectId::parse, "project")?;
                app.projects.invite(actor, project, &email).await?;
                // The detail shows the new invitation among the pending ones.
                to_json(&project_detail_dto(app, actor, project).await?)
            }
            "resend_project_invitation" => {
                let ProjectInvitationArgs { project_id, invitation_id } = args(arguments)?;
                let project = id(&project_id, ProjectId::parse, "project")?;
                let invitation = id(&invitation_id, InvitationId::parse, "invitation")?;
                app.projects.resend_invitation(actor, project, invitation).await?;
                to_json(&project_detail_dto(app, actor, project).await?)
            }
            "cancel_project_invitation" => {
                let ProjectInvitationArgs { project_id, invitation_id } = args(arguments)?;
                let project = id(&project_id, ProjectId::parse, "project")?;
                let invitation = id(&invitation_id, InvitationId::parse, "invitation")?;
                app.projects.cancel_invitation(actor, project, invitation).await?;
                json!({ "cancelled": true })
            }
            "remove_project_member" => {
                let ProjectMemberArgs { project_id, user_id } = args(arguments)?;
                let project = id(&project_id, ProjectId::parse, "project")?;
                remove_project_member(app, actor, project, id(&user_id, UserId::parse, "member")?).await?;
                json!({ "removed": true })
            }
            "list_invitations" => {
                let NoArgs {} = args(arguments)?;
                let projects = named(app.projects.invitations_for(actor).await?);
                let workspaces = app.projects.workspace_invitations_for(actor).await?;
                json!({
                    "projects": to_json(&invitation_dtos(app, &projects).await?),
                    "workspaces": to_json(&workspace_invitation_dtos(app, &workspaces).await?),
                })
            }
            "accept_invitation" => {
                let RespondArgs { invitation_id, kind } = args(arguments)?;
                let invitation = id(&invitation_id, InvitationId::parse, "invitation")?;
                match kind {
                    InvitationKind::Project => {
                        let view = app.projects.accept(actor, invitation).await?;
                        json!({ "project": to_json(&project_dtos(app, &[view]).await?.remove(0)) })
                    }
                    InvitationKind::Workspace => {
                        let view = app.projects.accept_workspace_invitation(actor, invitation).await?;
                        json!({ "workspace": to_json(&workspace_dto(&view)) })
                    }
                }
            }
            "decline_invitation" => {
                let RespondArgs { invitation_id, kind } = args(arguments)?;
                let invitation = id(&invitation_id, InvitationId::parse, "invitation")?;
                match kind {
                    InvitationKind::Project => app.projects.decline(actor, invitation).await?,
                    InvitationKind::Workspace => app.projects.decline_workspace_invitation(actor, invitation).await?,
                }
                json!({ "declined": true })
            }
            "upload_file" => {
                use base64::Engine;
                let UploadFileArgs {
                    task_id: task,
                    name,
                    data_base64,
                    content_type,
                } = args(arguments)?;
                // A data: URL carries its own type: data:<type>;base64,<data>
                let (header, encoded) = data_base64.rsplit_once(',').unwrap_or(("", data_base64.as_str()));
                let from_url = header
                    .strip_prefix("data:")
                    .and_then(|rest| rest.split(';').next())
                    .unwrap_or_default();
                let declared = content_type.as_deref().unwrap_or(from_url);
                let encoded: String = encoded.split_whitespace().collect();
                let data = base64::engine::general_purpose::STANDARD
                    .decode(encoded)
                    .map_err(|_| ToolError::Arguments("data_base64 isn't base64".into()))?;
                let upload = app.uploads.upload(actor, task_id(&task)?, &name, declared, data).await?;
                upload_json(app, &upload)
            }
            "edit_comment" => {
                let EditCommentArgs { comment_id, body } = args(arguments)?;
                let comment = app
                    .comments
                    .edit(actor, id(&comment_id, CommentId::parse, "comment")?, &body)
                    .await?;
                to_json(&comment_dtos(app, &[comment]).await?.remove(0))
            }
            "delete_comment" => {
                let CommentRefArgs { comment_id } = args(arguments)?;
                app.comments.delete(actor, id(&comment_id, CommentId::parse, "comment")?).await?;
                json!({ "deleted": true })
            }
            "get_activity" => {
                let ActivityArgs { task_id: task, project_id } = args(arguments)?;
                let entries = match (task, project_id) {
                    (Some(raw), None) => app.comments.task_activity(actor, task_id(&raw)?).await?,
                    (None, Some(raw)) => app.comments.project_activity(actor, id(&raw, ProjectId::parse, "project")?).await?,
                    _ => return Err(ToolError::Failed(Error::Invalid("give either task_id or project_id".into()))),
                };
                json!({ "activity": to_json(&activity_dtos(app, &entries).await?) })
            }
            "list_notifications" => {
                let NoArgs {} = args(arguments)?;
                to_json(&notification_list(app, actor).await?)
            }
            "mark_notifications_read" => {
                let MarkReadArgs { notification_ids } = args(arguments)?;
                let ids = notification_ids
                    .iter()
                    .map(|raw| id(raw, NotificationId::parse, "notification"))
                    .collect::<Result<Vec<_>, _>>()?;
                app.home.mark_read(actor, &ids).await?;
                json!({ "marked": ids.len() })
            }
            "move_project" => {
                let MoveProjectArgs { project_id, workspace_id } = args(arguments)?;
                let project = id(&project_id, ProjectId::parse, "project")?;
                let workspace = workspace_id
                    .as_deref()
                    .map(|raw| id(raw, WorkspaceId::parse, "workspace"))
                    .transpose()?;
                let changes = ProjectChanges {
                    workspace: Some(workspace),
                    ..ProjectChanges::default()
                };
                let view = app.projects.update(actor, project, changes).await?;
                to_json(&project_dtos(app, &[view]).await?.remove(0))
            }
            "list_tasks" => {
                let a: ListTasksArgs = args(arguments)?;
                let filters = ListFilters {
                    project: a.project_id,
                    parent: a.parent_id,
                    status: a.status,
                    tag: a.tag,
                    assignee: a.assignee,
                    text: a.query,
                    due_before: a.due_before,
                    limit: a.limit,
                };
                let views = list(app, actor, filters).await?;
                json!({ "tasks": to_json(&task_dtos(app, &views).await?) })
            }
            "get_task" => {
                let TaskArgs { task_id: raw } = args(arguments)?;
                let detail = app.tasks.detail(actor, task_id(&raw)?).await?;
                let mut result = json!({
                    "task": to_json(&task_dtos(app, std::slice::from_ref(&detail.view)).await?.remove(0)),
                    "subtasks": to_json(&task_dtos(app, &detail.subtasks).await?),
                    "blocked_by": to_json(&task_dtos(app, &detail.blocked_by).await?),
                    "blocks": to_json(&task_dtos(app, &detail.blocks).await?),
                    "project": { "id": detail.project.project.id.to_string(), "name": detail.project.project.name },
                });
                // Comments, if the token may read them.
                if let Ok(comments) = app.comments.list(actor, detail.view.task.id).await {
                    let people = app.people.many(comments.iter().map(|comment| comment.author)).await?;
                    result["comments"] = to_json(
                        &comments
                            .iter()
                            .map(|comment| comment_dto(comment, &people[&comment.author]))
                            .collect::<Vec<_>>(),
                    );
                }
                result
            }
            "create_task" => {
                let a: CreateTaskArgs = args(arguments)?;
                let mut new = new_task(
                    a.project_id,
                    a.parent_id,
                    a.title,
                    a.notes,
                    a.status,
                    a.priority,
                    a.due_date,
                    a.tags,
                    links(a.links)?,
                    a.assignee_id,
                    a.reminder_at,
                )?;
                new.blocked_by = task_ids(&a.blocked_by)?;
                let view = app.tasks.create(actor, new).await?;
                to_json(&task_dtos(app, &[view]).await?.remove(0))
            }
            "update_task" => {
                let a: UpdateTaskArgs = args(arguments)?;
                let actor = &holding(actor, a.claim_id)?;
                let id_ = task_id(&a.task_id)?;
                let changes = TaskChanges {
                    title: a.title,
                    notes: a.notes,
                    status: a.status,
                    priority: a.priority,
                    due_date: a
                        .due_date
                        .map(|due| due.as_deref().map(|raw| parse_date(raw, "due_date")).transpose())
                        .transpose()?,
                    assignee: a
                        .assignee_id
                        .map(|user| user.as_deref().map(|raw| id(raw, UserId::parse, "assignee")).transpose())
                        .transpose()?,
                    reminder_at: a
                        .reminder_at
                        .map(|at| at.as_deref().map(|raw| parse_timestamp(raw, "reminder_at")).transpose())
                        .transpose()?,
                    snoozed_until: a
                        .snoozed_until
                        .map(|at| at.as_deref().map(|raw| parse_timestamp(raw, "snoozed_until")).transpose())
                        .transpose()?,
                    project: a
                        .project_id
                        .as_deref()
                        .map(|raw| id(raw, ProjectId::parse, "project"))
                        .transpose()?,
                    position: None,
                };
                // The rest goes last: closing the task ends the claim the others need.
                if let Some(tags) = a.tags {
                    app.tasks.set_tags(actor, id_, &tags).await?;
                }
                if let Some(new_links) = a.links {
                    app.tasks.set_links(actor, id_, links(new_links)?).await?;
                }
                if let Some(blockers) = a.blocked_by {
                    app.tasks.set_blockers(actor, id_, &task_ids(&blockers)?).await?;
                }
                let view = app.tasks.update(actor, id_, changes).await?;
                to_json(&task_dtos(app, &[view]).await?.remove(0))
            }
            "claim_task" => {
                let ClaimTaskArgs {
                    task_id: raw,
                    minutes,
                    until_done,
                    claim_id,
                } = args(arguments)?;
                to_json(&claim(app, &holding(actor, claim_id)?, task_id(&raw)?, minutes, until_done).await?)
            }
            "release_task" => {
                let ReleaseTaskArgs { task_id: raw, claim_id } = args(arguments)?;
                let view = app.tasks.release(&holding(actor, Some(claim_id))?, task_id(&raw)?).await?;
                to_json(&task_dtos(app, &[view]).await?.remove(0))
            }
            "complete_task" => {
                let ClaimableArgs { task_id: raw, claim_id } = args(arguments)?;
                let actor = &holding(actor, claim_id)?;
                let changes = TaskChanges {
                    status: Some("done".into()),
                    ..TaskChanges::default()
                };
                let view = app.tasks.update(actor, task_id(&raw)?, changes).await?;
                to_json(&task_dtos(app, &[view]).await?.remove(0))
            }
            "delete_task" => {
                let ClaimableArgs { task_id: raw, claim_id } = args(arguments)?;
                let actor = &holding(actor, claim_id)?;
                app.tasks.delete(actor, task_id(&raw)?).await?;
                json!({ "deleted": true })
            }
            "add_comment" => {
                let CommentArgs {
                    task_id: raw,
                    claim_id,
                    body,
                } = args(arguments)?;
                let comment = app.comments.add(&holding(actor, claim_id)?, task_id(&raw)?, &body).await?;
                to_json(&comment_dto(&comment, &app.people.one(actor.user).await?))
            }
            "list_tags" => {
                let tags = app.tasks.tags(actor).await?;
                json!({ "tags": tags.into_iter().map(|(name, open_count)| json!({ "name": name, "open_count": open_count })).collect::<Vec<_>>() })
            }
            "what_needs_attention" => {
                let AttentionArgs { today } = args(arguments)?;
                let today = today.as_deref().map(|raw| parse_date(raw, "today")).transpose()?;
                let attention = app.home.attention(actor, today).await?;
                let views: Vec<_> = attention.items.iter().map(|(view, _)| view.clone()).collect();
                let tasks = task_dtos(app, &views).await?;
                let items: Vec<Value> = tasks
                    .into_iter()
                    .zip(&attention.items)
                    .map(|(task, (_, reasons))| json!({ "task": to_json(&task), "reasons": reasons.iter().map(|reason| reason.as_str()).collect::<Vec<_>>() }))
                    .collect();
                json!({
                    "items": items,
                    "pending_invitations": attention.invitations.len(),
                    "unread_notifications": attention.unread_notifications,
                })
            }
            _ => return Err(ToolError::UnknownTool),
        })
    }
}

/// The tools, with JSON Schemas for their arguments.
fn tools() -> Value {
    let id = |what: &str| json!({ "type": "string", "description": format!("The {what}'s id.") });
    let status = json!({ "type": "string", "enum": ["todo", "in_progress", "waiting", "done", "cancelled"] });
    let priority = json!({ "type": "string", "enum": ["none", "low", "medium", "high", "urgent"] });
    let date = |description: &str| json!({ "type": "string", "format": "date", "description": description });
    let time = |description: &str| json!({ "type": "string", "format": "date-time", "description": description });
    let nullable = |schema: Value| json!({ "anyOf": [schema, { "type": "null" }] });
    let tags = json!({ "type": "array", "items": { "type": "string" }, "maxItems": 20, "description": "Lower-case words; letters, digits, - and _." });
    let links = json!({
        "type": "array", "maxItems": 20,
        "items": { "type": "object", "properties": { "url": { "type": "string" }, "title": { "type": "string" } }, "required": ["url"] },
    });
    let blocked_by = json!({ "type": "array", "items": { "type": "string" }, "maxItems": 20,
        "description": "Ids of tasks in the same project that must be done before this one can start." });
    let claim_id =
        json!({ "type": "string", "description": "Your claim on the task, from claim_task. Needed while you hold one; also renews it." });
    let read = json!({ "readOnlyHint": true, "openWorldHint": false });
    let write = json!({ "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false });
    // What the app renders, so agents can write notes and comments that read well there.
    let markdown = |max: u32| {
        json!({ "type": "string", "maxLength": max,
            "description": "GitHub-flavored Markdown: headings, bold, italic, ~~strikethrough~~, links, `code`, code blocks, quotes, lists, - [ ] checklists and tables. Images show only when uploaded with upload_file." })
    };
    let color = json!({ "type": "string",
        "description": "A palette name (gray, red, orange, amber, green, teal, blue, indigo, violet, pink) or any color as #rrggbb.",
        "anyOf": [
            { "enum": ["gray", "red", "orange", "amber", "green", "teal", "blue", "indigo", "violet", "pink"] },
            { "pattern": "^#[0-9a-fA-F]{6}$" },
        ] });
    let object = |properties: Value, required: &[&str]| json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false });
    json!([
        { "name": "whoami", "title": "Who am I", "description": "The signed-in person's name, email and id.",
          "inputSchema": object(json!({}), &[]), "annotations": read },
        { "name": "what_needs_attention", "title": "What needs attention",
          "description": "The user's open tasks that need attention now (overdue, due today or soon, reminded, newly assigned, commented on, urgent), most pressing first, with the reasons.",
          "inputSchema": object(json!({ "today": date("The user's local date, so \"today\" is theirs.") }), &[]), "annotations": read },
        { "name": "list_projects", "title": "List projects",
          "description": "The user's projects, inbox first, with open task counts. workspace_id says which workspace a project is grouped in.",
          "inputSchema": object(json!({ "include_archived": { "type": "boolean" } }), &[]), "annotations": read },
        { "name": "create_project", "title": "Create a project", "description": "Creates a project owned by the user, at the top level or in one of their workspaces.",
          "inputSchema": object(json!({
              "name": { "type": "string", "maxLength": 80 }, "description": { "type": "string" },
              "color": color.clone(),
              "workspace_id": { "type": "string", "description": "Create it in this workspace." },
          }), &["name"]), "annotations": write },
        { "name": "list_workspaces", "title": "List workspaces",
          "description": "The user's workspaces: named groups of projects. Everyone in a workspace can see and work in its projects.",
          "inputSchema": object(json!({}), &[]), "annotations": read },
        { "name": "create_workspace", "title": "Create a workspace", "description": "Creates a workspace owned by the user, to group projects in.",
          "inputSchema": object(json!({ "name": { "type": "string", "maxLength": 80 } }), &["name"]), "annotations": write },
        { "name": "get_workspace", "title": "Get a workspace",
          "description": "A workspace with its members (name, email, role) and, for its owner, pending invitations.",
          "inputSchema": object(json!({ "workspace_id": id("workspace") }), &["workspace_id"]), "annotations": read },
        { "name": "rename_workspace", "title": "Rename a workspace", "description": "Renames a workspace. Only its owner can.",
          "inputSchema": object(json!({ "workspace_id": id("workspace"), "name": { "type": "string", "maxLength": 80 } }), &["workspace_id", "name"]),
          "annotations": write },
        { "name": "invite_to_workspace", "title": "Invite someone to a workspace",
          "description": "Emails an invitation to join a workspace, giving access to every project in it once accepted. Only the workspace's owner can invite. Confirm the address with the user first.",
          "inputSchema": object(json!({ "workspace_id": id("workspace"), "email": { "type": "string", "format": "email", "maxLength": 254 } }), &["workspace_id", "email"]),
          "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": true } },
        { "name": "resend_workspace_invitation", "title": "Resend a workspace invitation",
          "description": "Emails a pending invitation again (ids from get_workspace), at most once a minute. If email_failed is true on it, the last email didn't go out: check the address with the user.",
          "inputSchema": object(json!({ "workspace_id": id("workspace"), "invitation_id": id("invitation") }), &["workspace_id", "invitation_id"]),
          "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": true } },
        { "name": "cancel_workspace_invitation", "title": "Cancel a workspace invitation", "description": "Withdraws a pending invitation (ids from get_workspace).",
          "inputSchema": object(json!({ "workspace_id": id("workspace"), "invitation_id": id("invitation") }), &["workspace_id", "invitation_id"]),
          "annotations": write },
        { "name": "remove_workspace_member", "title": "Remove someone from a workspace",
          "description": "The owner removes a member; anyone else can pass their own id (from whoami) to leave. They lose access to its projects unless one was shared with them directly, and are unassigned from tasks there.",
          "inputSchema": object(json!({ "workspace_id": id("workspace"), "user_id": id("member") }), &["workspace_id", "user_id"]),
          "annotations": { "readOnlyHint": false, "destructiveHint": true, "openWorldHint": false } },
        { "name": "get_project", "title": "Get a project",
          "description": "A project with its members (ids, names, emails, roles; use a member's id as a task's assignee_id) and, for its owner, pending invitations.",
          "inputSchema": object(json!({ "project_id": id("project") }), &["project_id"]), "annotations": read },
        { "name": "update_project", "title": "Update a project",
          "description": "Renames a project, or changes its description or color, or archives it (archived: true) or restores it (false). Fields left out stay. Only its owner can archive it.",
          "inputSchema": object(json!({
              "project_id": id("project"), "name": { "type": "string", "maxLength": 80 }, "description": { "type": "string" },
              "color": color.clone(), "archived": { "type": "boolean" },
          }), &["project_id"]), "annotations": write },
        { "name": "invite_to_project", "title": "Invite someone to a project",
          "description": "Emails an invitation to work in one project. Confirm the address with the user first. To share several projects, prefer a workspace.",
          "inputSchema": object(json!({ "project_id": id("project"), "email": { "type": "string", "format": "email", "maxLength": 254 } }), &["project_id", "email"]),
          "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": true } },
        { "name": "resend_project_invitation", "title": "Resend a project invitation",
          "description": "Emails a pending invitation again (ids from get_project), at most once a minute. If email_failed is true on it, the last email didn't go out: check the address with the user.",
          "inputSchema": object(json!({ "project_id": id("project"), "invitation_id": id("invitation") }), &["project_id", "invitation_id"]),
          "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": true } },
        { "name": "cancel_project_invitation", "title": "Cancel a project invitation", "description": "Withdraws a pending invitation (ids from get_project).",
          "inputSchema": object(json!({ "project_id": id("project"), "invitation_id": id("invitation") }), &["project_id", "invitation_id"]),
          "annotations": write },
        { "name": "remove_project_member", "title": "Remove someone from a project",
          "description": "The owner removes a member; anyone else can pass their own id (from whoami) to leave. They're unassigned from its tasks. People there through a workspace leave the workspace instead.",
          "inputSchema": object(json!({ "project_id": id("project"), "user_id": id("member") }), &["project_id", "user_id"]),
          "annotations": { "readOnlyHint": false, "destructiveHint": true, "openWorldHint": false } },
        { "name": "list_invitations", "title": "List my invitations", "description": "Invitations the user has received and not answered, to projects and to workspaces.",
          "inputSchema": object(json!({}), &[]), "annotations": read },
        { "name": "accept_invitation", "title": "Accept an invitation", "description": "Joins the project or workspace the invitation is for.",
          "inputSchema": object(json!({ "invitation_id": id("invitation"), "kind": { "type": "string", "enum": ["project", "workspace"] } }), &["invitation_id", "kind"]),
          "annotations": write },
        { "name": "decline_invitation", "title": "Decline an invitation", "description": "Turns an invitation down.",
          "inputSchema": object(json!({ "invitation_id": id("invitation"), "kind": { "type": "string", "enum": ["project", "workspace"] } }), &["invitation_id", "kind"]),
          "annotations": write },
        { "name": "delete_project", "title": "Delete a project",
          "description": "Deletes a project with all its tasks, subtasks and comments, for good. Only its owner can; the inbox can't be deleted. Confirm with the user first, naming the project.",
          "inputSchema": object(json!({ "project_id": id("project") }), &["project_id"]),
          "annotations": { "readOnlyHint": false, "destructiveHint": true, "openWorldHint": false } },
        { "name": "delete_workspace", "title": "Delete a workspace",
          "description": "Deletes a workspace. Its projects aren't deleted: they move back to the top level, and members lose access to them unless shared directly. Only its owner can. Confirm with the user first.",
          "inputSchema": object(json!({ "workspace_id": id("workspace") }), &["workspace_id"]),
          "annotations": { "readOnlyHint": false, "destructiveHint": true, "openWorldHint": false } },
        { "name": "move_project", "title": "Move a project to a workspace",
          "description": "Puts a project the user owns in one of their workspaces, which shares it with everyone there. A null workspace_id moves it back to the top level.",
          "inputSchema": object(json!({ "project_id": id("project"), "workspace_id": nullable(id("workspace")) }), &["project_id", "workspace_id"]),
          "annotations": write },
        { "name": "list_tasks", "title": "List tasks",
          "description": "Tasks the user can see. Without a project, across all projects, most urgent first. Open tasks only unless status says otherwise (\"all\", or comma-separated statuses).",
          "inputSchema": object(json!({
              "project_id": id("project"), "parent_id": { "type": "string", "description": "List this task's subtasks." },
              "status": { "type": "string" }, "tag": { "type": "string" },
              "assignee": { "type": "string", "description": "\"me\" or a user id." },
              "query": { "type": "string", "description": "Words to find in titles and notes." },
              "due_before": date("Due on or before this date."), "limit": { "type": "integer", "minimum": 1, "maximum": 500 },
          }), &[]), "annotations": read },
        { "name": "get_task", "title": "Get a task", "description": "A task with its subtasks, project, comments, the tasks it's blocked_by and those it blocks.",
          "inputSchema": object(json!({ "task_id": id("task") }), &["task_id"]), "annotations": read },
        { "name": "create_task", "title": "Create a task", "description": "Creates a task, in the user's inbox unless a project or parent task is given.",
          "inputSchema": object(json!({
              "title": { "type": "string", "maxLength": 500 }, "project_id": id("project"),
              "parent_id": { "type": "string", "description": "Make it a subtask of this task." },
              "notes": markdown(20000), "status": status, "priority": priority,
              "due_date": date("When it's due."), "tags": tags, "links": links,
              "assignee_id": { "type": "string", "description": "A member of the project." },
              "reminder_at": time("When to remind the task's owner."), "blocked_by": blocked_by,
          }), &["title"]), "annotations": write },
        { "name": "update_task", "title": "Update a task",
          "description": "Changes a task. Fields left out stay; null clears due_date, assignee_id, reminder_at or snoozed_until. tags, links and blocked_by replace the lists.",
          "inputSchema": object(json!({
              "task_id": id("task"), "claim_id": claim_id, "title": { "type": "string" }, "notes": markdown(20000), "status": status, "priority": priority,
              "due_date": nullable(date("When it's due.")), "assignee_id": nullable(json!({ "type": "string" })),
              "reminder_at": nullable(time("When to remind.")), "snoozed_until": nullable(time("Hide it from attention until then.")),
              "project_id": id("project to move it to"), "tags": tags, "links": links, "blocked_by": blocked_by,
          }), &["task_id"]), "annotations": write },
        { "name": "claim_task", "title": "Claim a task",
          "description": "Call this before you start working on a task: it moves the task to in_progress and keeps other assistants from changing it until the claim runs out. Only one claim can win; if someone else has the task you're told who and until when, so pick another. A task with open_blockers can't be claimed until they're done. Returns a claim_id to pass to later calls on the task. With a claim_id you already hold, extends that claim instead.",
          "inputSchema": object(json!({
              "task_id": id("task"),
              "minutes": { "type": "integer", "minimum": 1, "maximum": 360, "description": "How long the claim lasts without being used. 15 unless you say otherwise; ask for more before slow work such as a long build." },
              "until_done": { "type": "boolean", "description": "Keep the claim with no time limit, until you complete or release the task. For long work of unknown length; it won't free itself if you stop, so always finish with complete_task or release_task. Instead of minutes." },
              "claim_id": { "type": "string", "description": "Only to extend a claim you hold, or change how long it lasts." },
          }), &["task_id"]), "annotations": write },
        { "name": "release_task", "title": "Release a task",
          "description": "Gives up your claim on a task you're not finishing, so someone else can take it. If claiming it is what started it, it goes back to todo. Completing a task releases it by itself.",
          "inputSchema": object(json!({ "task_id": id("task"), "claim_id": { "type": "string", "description": "Your claim, from claim_task." } }), &["task_id", "claim_id"]),
          "annotations": write },
        { "name": "complete_task", "title": "Complete a task", "description": "Marks a task done, which ends your claim on it.",
          "inputSchema": object(json!({ "task_id": id("task"), "claim_id": claim_id }), &["task_id"]), "annotations": write },
        { "name": "delete_task", "title": "Delete a task", "description": "Deletes a task and its subtasks for good.",
          "inputSchema": object(json!({ "task_id": id("task"), "claim_id": claim_id }), &["task_id"]),
          "annotations": { "readOnlyHint": false, "destructiveHint": true, "openWorldHint": false } },
        { "name": "upload_file", "title": "Upload a file",
          "description": "Adds a file of any type (up to 25 MB) to a task and returns a Markdown snippet to put in that task's notes or a comment on it: PNG, JPEG, GIF and WebP images show inline, anything else is a download link. Only people who can see the task can get the file. Put the Markdown in the task's notes or a comment: files used in neither for a day are deleted.",
          "inputSchema": object(json!({
              "task_id": id("task"),
              "name": { "type": "string", "minLength": 1, "maxLength": 200, "description": "The file's name, with its extension, e.g. \"Q1 plan.pdf\"." },
              "data_base64": { "type": "string", "description": "The file, base64-encoded (a data: URL works too)." },
              "content_type": { "type": "string", "maxLength": 100, "description": "Its MIME type, e.g. application/pdf. Optional; images are recognized by their contents." },
          }), &["task_id", "name", "data_base64"]),
          "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": true } },
        { "name": "edit_comment", "title": "Edit a comment", "description": "Replaces the text of one of the user's own comments (ids from get_task).",
          "inputSchema": object(json!({ "comment_id": id("comment"), "body": markdown(10000) }), &["comment_id", "body"]), "annotations": write },
        { "name": "delete_comment", "title": "Delete a comment", "description": "Deletes one of the user's own comments.",
          "inputSchema": object(json!({ "comment_id": id("comment") }), &["comment_id"]),
          "annotations": { "readOnlyHint": false, "destructiveHint": true, "openWorldHint": false } },
        { "name": "get_activity", "title": "Get activity",
          "description": "What happened on a task or in a project, newest first: who created, changed, completed, assigned or commented, and when. Give task_id or project_id.",
          "inputSchema": object(json!({ "task_id": id("task"), "project_id": id("project") }), &[]), "annotations": read },
        { "name": "list_notifications", "title": "List notifications",
          "description": "The user's recent notifications (assignments, comments, mentions, invitations), newest first, with the unread count.",
          "inputSchema": object(json!({}), &[]), "annotations": read },
        { "name": "mark_notifications_read", "title": "Mark notifications read",
          "inputSchema": object(json!({ "notification_ids": { "type": "array", "items": { "type": "string" }, "maxItems": 200 } }), &["notification_ids"]),
          "description": "Marks notifications as read (ids from list_notifications).", "annotations": write },
        { "name": "add_comment", "title": "Comment on a task", "description": "Adds a comment (Markdown) as the user. People involved in the task are notified.",
          "inputSchema": object(json!({ "task_id": id("task"), "claim_id": claim_id, "body": markdown(10000) }), &["task_id", "body"]), "annotations": write },
        { "name": "list_tags", "title": "List tags", "description": "Tags in use, with how many open tasks have each.",
          "inputSchema": object(json!({}), &[]), "annotations": read },
    ])
}
