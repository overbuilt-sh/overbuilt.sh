import "@typespec/http";
import "@onkt/typespec";

using TypeSpec.Http;

/**
 * Tasks, served under /tasks/v1: projects (each person has a private inbox)
 * grouped in workspaces,
 * tasks with subtasks, tags, links, reminders and snoozing, shared projects by
 * invitation, comments, an activity log, notifications, and a home view of what
 * needs attention.
 *
 * Requests are authenticated by identity: the `ob_session` cookie, or an API
 * token as `Authorization: Bearer`. Tokens need the `tasks.*` permission for
 * what they do, on `tasks.project:<id>` or on every project.
 *
 * An app can claim a task while it works on it. Until the claim expires, other
 * apps' changes to the task are refused with 409; the claim's holder sends its id
 * as `Overbuilt-Claim`, which also renews it. People aren't held to claims.
 */
namespace tasks.v1;

@error
model Unauthorized {
  @statusCode _: 401;
  message: string;
}

/** The credential may not do this: an API token without the permission. */
@error
model Forbidden {
  @statusCode _: 403;
  message: string;
}

/** No such thing, or not one the caller can see. */
@error
model NotFound {
  @statusCode _: 404;
  message: string;
}

/** An app has claimed the task, or the claim sent has ended. */
@error
model Conflict {
  @statusCode _: 409;
  message: string;
}

model Accepted {
  accepted: boolean;
}

/** Someone, as tasks knows them. */
model Person {
  id: string;
  display_name: string;
  email: string;
}

// Projects

model Project {
  id: string;
  name: string;
  description: string;

  /** A palette name (gray, red, orange, amber, green, teal, blue, indigo, violet, pink) or a custom color as #rrggbb. */
  color: string;

  /** The caller's private inbox: tasks with no other project. It can't be shared, renamed or deleted. */
  is_inbox: boolean;

  /** The caller's role: "owner" or "member". */
  role: string;

  member_count: int32;
  open_task_count: int32;
  archived: boolean;

  /**
   * The workspace it's grouped in. Absent when it's at the top level, or when
   * it was shared with the caller directly and they aren't in its workspace.
   */
  workspace_id?: string;

  created_at: utcDateTime;
}

model ProjectList {
  projects: Project[];
}

model Member {
  person: Person;

  /** "owner" or "member". */
  role: string;

  /** In the project because they're in its workspace, rather than invited to it. */
  via_workspace?: boolean;

  joined_at: utcDateTime;
}

model Invitation {
  id: string;
  project_id: string;
  project_name: string;
  email: string;
  invited_by: Person;
  created_at: utcDateTime;

  /** When it was last emailed, or that was tried. */
  emailed_at: utcDateTime;

  /** The last email didn't go out. The invitation still stands. */
  email_failed: boolean;
}

model InvitationList {
  invitations: Invitation[];
}

model ProjectDetail {
  project: Project;
  members: Member[];

  /** Invitations not yet answered. Only the owner sees them. */
  invitations: Invitation[];
}

model ListProjectsRequest {
  @query include_archived?: boolean;
}

model CreateProject {
  @minLength(1) @maxLength(80) name: string;
  @maxLength(2000) description?: string;
  color?: string;

  /** Creates it in this workspace (one the caller is in). */
  workspace_id?: string;
}

model ProjectId {
  @path id: string;
}

model UpdateProject {
  @path id: string;
  @minLength(1) @maxLength(80) name?: string;
  @maxLength(2000) description?: string;
  color?: string;
  archived?: boolean;

  /** Moves it into this workspace (one the caller is in), or with "" back to the top level. Only the owner can. */
  workspace_id?: string;
}

model Invite {
  @path id: string;
  @format("email") @maxLength(254) email: string;
}

model InvitationRef {
  @path id: string;
  @path invitation_id: string;
}

model MemberRef {
  @path id: string;
  @path user_id: string;
}

alias Failures = Unauthorized | Forbidden | NotFound | Conflict;

/** Projects, their members, and invitations to share them. */
interface Projects {
  @get @route("/projects") listProjects(...ListProjectsRequest):
    | ProjectList
    | Failures;
  @post @route("/projects") createProject(...CreateProject): Project | Failures;
  @get @route("/projects/{id}") getProject(...ProjectId):
    | ProjectDetail
    | Failures;
  @patch @route("/projects/{id}") updateProject(...UpdateProject):
    | Project
    | Failures;

  /** Deletes the project and its tasks. Only the owner can. */
  @delete @route("/projects/{id}") deleteProject(...ProjectId):
    | Accepted
    | Failures;

  /** Invites someone by email. They see it once signed in with that address, and are emailed. */
  @post @route("/projects/{id}/invitations") invite(...Invite):
    | Invitation
    | Failures;

  /** Emails a pending invitation again, at most once a minute. */
  @post
  @route("/projects/{id}/invitations/{invitation_id}/resend")
  resendInvitation(...InvitationRef): Invitation | Failures;

  @delete
  @route("/projects/{id}/invitations/{invitation_id}")
  cancelInvitation(...InvitationRef): Accepted | Failures;

  /** Removes a member (the owner), or leaves (anyone, for themselves). */
  @delete
  @route("/projects/{id}/members/{user_id}")
  removeMember(...MemberRef): Accepted | Failures;

  /** Invitations to the caller's verified email address. */
  @get @route("/invitations") listInvitations(): InvitationList | Failures;

  @post @route("/invitations/{id}/accept") acceptInvitation(...ProjectId):
    | Project
    | Failures;
  @post @route("/invitations/{id}/decline") declineInvitation(...ProjectId):
    | Accepted
    | Failures;
}

// Workspaces

/** A named group of projects. Its members can see and work in every project inside. */
model Workspace {
  id: string;
  name: string;

  /** The caller's role: "owner" or "member". */
  role: string;

  member_count: int32;
  created_at: utcDateTime;
}

model WorkspaceList {
  workspaces: Workspace[];
}

model WorkspaceMember {
  person: Person;

  /** "owner" or "member". */
  role: string;

  joined_at: utcDateTime;
}

model WorkspaceInvitation {
  id: string;
  workspace_id: string;
  workspace_name: string;
  email: string;
  invited_by: Person;
  created_at: utcDateTime;

  /** When it was last emailed, or that was tried. */
  emailed_at: utcDateTime;

  /** The last email didn't go out. The invitation still stands. */
  email_failed: boolean;
}

model WorkspaceInvitationList {
  invitations: WorkspaceInvitation[];
}

model WorkspaceDetail {
  workspace: Workspace;
  members: WorkspaceMember[];

  /** Invitations not yet answered. Only the owner sees them. */
  invitations: WorkspaceInvitation[];
}

model CreateWorkspace {
  @minLength(1) @maxLength(80) name: string;
}

model WorkspaceId {
  @path id: string;
}

model UpdateWorkspace {
  @path id: string;
  @minLength(1) @maxLength(80) name?: string;
}

/** Workspaces group projects in the sidebar, and sharing one shares every project inside. */
interface Workspaces {
  @get @route("/workspaces") listWorkspaces(): WorkspaceList | Failures;
  @post @route("/workspaces") createWorkspace(...CreateWorkspace):
    | Workspace
    | Failures;
  @get @route("/workspaces/{id}") getWorkspace(...WorkspaceId):
    | WorkspaceDetail
    | Failures;
  @patch @route("/workspaces/{id}") updateWorkspace(...UpdateWorkspace):
    | Workspace
    | Failures;

  /** Deletes the workspace. Its projects stay, back at the top level. Only the owner can. */
  @delete @route("/workspaces/{id}") deleteWorkspace(...WorkspaceId):
    | Accepted
    | Failures;

  /** Invites someone by email to the workspace and every project in it. */
  @post @route("/workspaces/{id}/invitations") inviteToWorkspace(...Invite):
    | WorkspaceInvitation
    | Failures;

  /** Emails a pending invitation again, at most once a minute. */
  @post
  @route("/workspaces/{id}/invitations/{invitation_id}/resend")
  resendWorkspaceInvitation(...InvitationRef): WorkspaceInvitation | Failures;

  @delete
  @route("/workspaces/{id}/invitations/{invitation_id}")
  cancelWorkspaceInvitation(...InvitationRef): Accepted | Failures;

  /** Removes a member (the owner), or leaves (anyone, for themselves). */
  @delete
  @route("/workspaces/{id}/members/{user_id}")
  removeWorkspaceMember(...MemberRef): Accepted | Failures;

  /** Workspace invitations to the caller's verified email address. */
  @get @route("/workspace-invitations") listWorkspaceInvitations():
    | WorkspaceInvitationList
    | Failures;

  @post
  @route("/workspace-invitations/{id}/accept")
  acceptWorkspaceInvitation(...WorkspaceId): Workspace | Failures;

  @post
  @route("/workspace-invitations/{id}/decline")
  declineWorkspaceInvitation(...WorkspaceId): Accepted | Failures;
}

// Tasks

model Link {
  @maxLength(2000) url: string;
  @maxLength(200) title?: string;
}

/** An AI app working on a task. Until it expires, no other app can change the task. */
model Claim {
  /** The app's name, e.g. "Codex". */
  app: string;

  /** Who the app is acting for. */
  person: Person;

  claimed_at: utcDateTime;

  /** Null when it lasts until the task is done or released. */
  expires_at?: utcDateTime | null;
}

model Task {
  id: string;
  project_id: string;
  parent_id?: string | null;
  title: string;

  /** Markdown. */
  notes: string;

  /** "todo", "in_progress", "waiting", "done" or "cancelled". */
  status: string;

  /** "none", "low", "medium", "high" or "urgent". */
  priority: string;

  /** A calendar date, YYYY-MM-DD. */
  due_date?: string | null;

  tags: string[];
  links: Link[];
  assignee?: Person | null;

  /** The app working on it now, if one has claimed it. */
  claim?: Claim | null;

  created_by: Person;
  reminder_at?: utcDateTime | null;
  snoozed_until?: utcDateTime | null;
  completed_at?: utcDateTime | null;

  /** Who completed or cancelled it, when known. */
  completed_by?: Person | null;

  subtask_count: int32;
  subtasks_done: int32;
  comment_count: int32;

  /** Ids of the unfinished tasks it's blocked by. Apps can't claim it until there are none. */
  open_blockers: string[];

  /** Order within the project: lower first. */
  position: float64;

  created_at: utcDateTime;
  updated_at: utcDateTime;
}

model TaskList {
  tasks: Task[];
}

model TaskDetail {
  task: Task;
  subtasks: Task[];

  /** Every task it's blocked by, finished ones last. */
  blocked_by: Task[];

  /** The tasks it blocks. */
  blocks: Task[];

  project: Project;
}

model ListTasksRequest {
  /** Only this project's tasks. Without it, tasks from every project the caller can see. */
  @query project_id?: string;

  /** Subtasks of this task. Without it, only top-level tasks. */
  @query parent_id?: string;

  /** Comma-separated statuses. Defaults to the open ones: todo, in_progress, waiting. */
  @query status?: string;

  @query tag?: string;

  /** "me" for tasks assigned to the caller, or a user id. */
  @query assignee?: string;

  /** Words to find in titles and notes. */
  @query @maxLength(200) q?: string;

  /** Due on or before this date (YYYY-MM-DD). */
  @query due_before?: string;

  @query
  @minValue(1)
  @maxValue(500)
  limit?: int32;
}

model CreateTask {
  /** Defaults to the caller's inbox. */
  project_id?: string;

  /** Makes this a subtask, in the parent's project. */
  parent_id?: string;

  @minLength(1) @maxLength(500) title: string;
  @maxLength(20000) notes?: string;
  status?: string;
  priority?: string;
  due_date?: string;

  /** May be empty. */
  @maxItems(20) tags: string[];

  /** May be empty. */
  @maxItems(20) links: Link[];

  assignee_id?: string;
  reminder_at?: utcDateTime;
}

model TaskId {
  @path id: string;
}

/** Fields left out are unchanged; null clears one. */
model UpdateTask {
  @path id: string;
  @minLength(1) @maxLength(500) title?: string;
  @maxLength(20000) notes?: string;
  status?: string;
  priority?: string;
  due_date?: string | null;
  assignee_id?: string | null;
  reminder_at?: utcDateTime | null;
  snoozed_until?: utcDateTime | null;

  /** Moves the task, and its subtasks, to another project. */
  project_id?: string;

  position?: float64;
}

model ClaimTask {
  @path id: string;

  /** How long the claim lasts without being used: up to 6 hours. Defaults to 15 minutes. */
  @minValue(1)
  @maxValue(360)
  minutes?: int32;

  /** Instead of minutes: no time limit, until the task is closed or the claim released. */
  until_done?: boolean;
}

model ClaimedTask {
  /** Send it as `Overbuilt-Claim` with changes to the task. Only the app that made the claim gets it. */
  claim_id: string;

  /** Null when it lasts until the task is done or released. */
  expires_at?: utcDateTime | null;

  task: Task;
}

model SetTags {
  @path id: string;

  /** Replaces the task's tags. Tags are lower-cased: letters, digits, "-" and "_". */
  @maxItems(20) tags: string[];
}

model SetLinks {
  @path id: string;

  /** Replaces the task's links. */
  @maxItems(20) links: Link[];
}

model SetBlockers {
  @path id: string;

  /** Replaces the tasks that must be done (or cancelled) before this one can start. All in its project, and never in a circle. */
  @maxItems(20) task_ids: string[];
}

model Tag {
  name: string;
  open_count: int32;
}

model TagList {
  tags: Tag[];
}

/** Tasks, subtasks and tags. */
interface Tasks {
  @get @route("/tasks") listTasks(...ListTasksRequest): TaskList | Failures;
  @post @route("/tasks") createTask(...CreateTask): Task | Failures;
  @get @route("/tasks/{id}") getTask(...TaskId): TaskDetail | Failures;
  @patch @route("/tasks/{id}") updateTask(...UpdateTask): Task | Failures;

  @put @route("/tasks/{id}/tags") setTags(...SetTags): Task | Failures;
  @put @route("/tasks/{id}/links") setLinks(...SetLinks): Task | Failures;
  @put @route("/tasks/{id}/blocked-by") setBlockers(...SetBlockers):
    | Task
    | Failures;

  /** Claims the task for the calling app and moves it to in_progress; the first claim wins. With `Overbuilt-Claim`, extends that claim. */
  @post @route("/tasks/{id}/claim") claimTask(...ClaimTask):
    | ClaimedTask
    | Failures;

  /** Ends a claim: an app its own, a person any. */
  @delete @route("/tasks/{id}/claim") releaseTask(...TaskId): Task | Failures;

  /** Deletes the task and its subtasks. */
  @delete @route("/tasks/{id}") deleteTask(...TaskId): Accepted | Failures;

  /** Tags on the tasks the caller can see. */
  @get @route("/tags") listTags(): TagList | Failures;
}

// Comments and activity

model Comment {
  id: string;
  task_id: string;
  author: Person;

  /** Markdown. */
  body: string;

  created_at: utcDateTime;
  edited_at?: utcDateTime | null;
}

model CommentList {
  comments: Comment[];
}

model AddComment {
  @path id: string;
  @minLength(1) @maxLength(10000) body: string;
}

model EditComment {
  @path id: string;
  @minLength(1) @maxLength(10000) body: string;
}

model CommentId {
  @path id: string;
}

model Activity {
  id: string;
  project_id: string;
  task_id?: string | null;
  actor: Person;

  /** What happened, e.g. "task.created", "task.status", "comment.added", "member.joined". */
  kind: string;

  /** A sentence for people, e.g. "moved “Ship it” to Done". */
  summary: string;

  created_at: utcDateTime;
}

model ActivityList {
  activity: Activity[];
}

/** Discussion on tasks, and the log of what changed. */
interface Comments {
  @get @route("/tasks/{id}/comments") listComments(...TaskId):
    | CommentList
    | Failures;
  @post @route("/tasks/{id}/comments") addComment(...AddComment):
    | Comment
    | Failures;

  /** Only the author can edit or delete a comment. */
  @patch @route("/comments/{id}") editComment(...EditComment):
    | Comment
    | Failures;

  @delete @route("/comments/{id}") deleteComment(...CommentId):
    | Accepted
    | Failures;
  @get @route("/tasks/{id}/activity") taskActivity(...TaskId):
    | ActivityList
    | Failures;
  @get @route("/projects/{id}/activity") projectActivity(...ProjectId):
    | ActivityList
    | Failures;
}

// Home

model AttentionItem {
  task: Task;

  /** Why it's here, most pressing first: "overdue", "due_today", "reminder", "due_soon", "assigned", "commented", "urgent", "high_priority". */
  reasons: string[];
}

model Attention {
  items: AttentionItem[];
  invitations: Invitation[];
  unread_notifications: int32;
}

model AttentionRequest {
  /** The caller's local date (YYYY-MM-DD), so "today" is theirs. Defaults to the UTC date. */
  @query today?: string;
}

model Notification {
  id: string;

  /** "reminder", "assigned" or "comment". */
  kind: string;

  title: string;
  body: string;
  task_id?: string | null;
  project_id?: string | null;
  actor?: Person | null;
  read: boolean;
  created_at: utcDateTime;
}

model NotificationList {
  notifications: Notification[];
  unread: int32;
}

model MarkRead {
  /** These notifications, or every one when empty. */
  ids: string[];
}

/** How far the caller is in getting started. A step is filled in when it really happens. */
model FirstSteps {
  /** The first app they connected, by name. */
  app?: string | null;

  connected_at?: utcDateTime | null;

  /** When an app first added a task for them. */
  added_at?: utcDateTime | null;

  /** When an app first started on a task for them, and which one. */
  claimed_at?: utcDateTime | null;

  claimed_task_id?: string | null;

  /** They joined someone else's project and have none of their own. */
  joined: boolean;

  /** They finished or skipped the list. */
  closed: boolean;
}

/** What needs the caller's attention, and their notifications. */
interface Home {
  /** Open tasks that are the caller's (assigned to them, or unassigned and created by them), not snoozed, that are overdue, due soon, reminded, newly assigned, commented on or urgent: most pressing first. */
  @get @route("/attention") attention(...AttentionRequest):
    | Attention
    | Failures;

  @get @route("/notifications") listNotifications():
    | NotificationList
    | Failures;
  @post @route("/notifications/read") markRead(...MarkRead):
    | Accepted
    | Failures;

  @get @route("/first-steps") firstSteps(): FirstSteps | Failures;

  /** Puts the first steps away for good. */
  @post @route("/first-steps/close") closeFirstSteps(): Accepted | Failures;
}
