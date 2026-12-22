# tasks

A multi-user task app (tasks.overbuilt.sh), with an MCP server so AI assistants can use it too.

- **Organizing:** projects, plus a private inbox each; tasks with subtasks (one level), tags, links and Markdown notes.
- **Planning:** due dates, five priorities, and statuses `todo`, `in_progress`, `waiting`, `done` and `cancelled`.
- **Timing:** reminders by notification and email, and snoozing.
- **Sharing:** projects shared by emailed invitation to any address, comments, an activity log and notifications.
- **Home view:** what needs the person's attention now, and why.

The API is defined in [`contracts/tasks/v1`](../../contracts/tasks/v1) and served under `/tasks/v1`; the MCP server is at `POST /tasks/v1/mcp`.

## Contexts

Dependencies point down this list, always through the other context's `application`:

- `mcp`: the Model Context Protocol server. An interface only; its tools call the other contexts' use cases.
- `home`: the attention view (overdue, due today, reminder, urgent, due soon, newly assigned, commented on, high priority; snoozed tasks wait), notifications, and the worker that sends due reminders every 30 s.
- `comments`: comments on tasks, which notify the assignee, creator and earlier commenters, and the activity log's API.
- `tasks`: tasks, subtasks, tags, links, reminders and snoozing.
- `projects`: projects, members (owner or member), invitations, and everyone's inbox, created on first use.
- `feed`: the activity log and notifications.
- `people`: the names and addresses of people tasks has seen, refreshed from each request's identity.

`src/kernel` holds ids, errors and the request's `Actor`; `src/http.rs` maps errors to responses.

## Who may do what

People sign in with identity. Each request's cookie or bearer token is checked with identity's `POST /identity/v1/introspect` (see `kit::auth`).

- Not a member of the project: 404, so its existence doesn't leak.
- A token whose policies don't grant the action: 403.
- Permissions: `tasks.projects.read|edit`, `tasks.tasks.read|edit`, `tasks.comments.read|edit`.
- Resources: `*`, or `tasks.project:<id>`.
- Creating projects and answering invitations need the permission on every project.
- Only a project's owner renames, archives or deletes it, or removes other members. Only a comment's author edits or deletes it.

## MCP

Stateless Streamable HTTP: each `POST` carries one JSON-RPC message and gets a JSON answer. There are no sessions and no server-sent stream.

- **Signing in:** without a credential it answers 401 with `WWW-Authenticate: Bearer resource_metadata=…`. That points to `/.well-known/oauth-protected-resource/tasks/v1/mcp` (RFC 9728), which names identity as the authorization server.
- **Tools:**
  - reading: `whoami`, `what_needs_attention`, `list_projects`, `list_tasks`, `get_task`, `list_tags`;
  - changing: `create_project`, `create_task`, `update_task`, `complete_task`, `delete_task`, `add_comment`;
  - working on a task: `claim_task`, `release_task`.
- **Errors:** what the model can act on (not found, not allowed, invalid) comes back as a tool result with `isError: true`.

## Claims

So two AI apps don't work on the same task, an app claims it first (`claim_task`, or `POST /tasks/v1/tasks/{id}/claim`).

- The first claim wins, decided by one conditional `UPDATE` on the task's row. It gets a claim id, and the task moves to in progress. Anyone else is told who has it and until when.
- While it's live, changes by any API token without that id get a 409. Reading and commenting stay open to all. People on the website aren't held to claims, and can release them.
- A claim lasts 15 minutes from its last use, or up to 6 hours if the app asks. With `until_done` it has no end: only closing the task, releasing the claim or a person taking it back ends it. There's no cleanup job: an expired claim just stops counting.
- Only the claim call returns the id. It's what tells apart two windows of the same app. HTTP callers send it as `Overbuilt-Claim`; MCP tools take `claim_id`.
- Closing the task ends its claim. Releasing it moves the task back to do, if claiming it is what started it.

## Configuration

Every setting is read from `TASKS_<SETTING>`, then `<SETTING>`.

| Variable | Default | |
| --- | --- | --- |
| `TASKS_DATABASE_URL` | required | Postgres |
| `TASKS_PORT` | `7101` | Listen port |
| `TASKS_APP_URL` | `http://localhost:5174` locally, else required | The tasks web app; emailed links point here |
| `IDENTITY_URL` | the platform's URL, else `http://127.0.0.1:7100` locally | Where to check credentials |
| `API_URL` | `http://localhost:7101` locally, else required | Where clients reach the API, for MCP metadata |
| `OAUTH_ISSUER` | `API_URL` (identity's port locally) | The OAuth authorization server MCP clients are sent to |
| `RESEND_API_KEY` | required outside local | Email; logged instead when unset locally |
| `TASKS_MAIL_FROM` | `Overbuilt Tasks <tasks@overbuilt.sh>` | Sender |
| `TASKS_REMINDER_INTERVAL_MS` | `30000` | How often due reminders are sent |
| `APP_ENV` | production | `local` for development |

## Develop

```bash
make dev SERVICE=identity   # tasks needs identity to sign people in
make dev SERVICE=tasks      # Postgres, contracts, migrations, then the server on :7101
make test SERVICE=tasks
```

The API tests run identity beside tasks, each on its own test database, the way they run in production. That's why `identity` is a dev-dependency here. Services never depend on each other otherwise.
