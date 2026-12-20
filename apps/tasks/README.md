# tasks

tasks.overbuilt.sh: projects and to-dos you can share. It talks to the [tasks service](../../services/tasks) under `/tasks/v1`, and to identity for sign-in.

```bash
make api                 # every service on :7080
make web-dev APP=tasks   # http://localhost:5174 (API_PROXY=http://localhost:7180 to use another server)
```

## Features

Each is a directory in `src/features/`:

- `home`: what needs your attention, filed by reason (overdue, due today, reminders, new for you, high priority, coming up), plus invitations to accept or decline.
- `inbox`: your private project, where tasks land by default.
- `projects`: the sidebar list with open counts, each project's tasks and activity, creating, editing, archiving and deleting, and sharing by email.
- `upcoming`: open tasks with a due date, day by day.
- `search` and `tags`: across every project.
- `notifications`: the bell in the chrome and the page that marks them read.
- `task`: a task on its own page at `/tasks/:id`, where emailed links point.
- `api-explorer`: the tasks API, derived from its OpenAPI documents.

Lists open a task in a side panel with `?task=<id>`, so Back closes it and the address can be shared. `src/components` holds what the features share (task rows, quick add, the task detail), and `src/lib` the pure logic, with unit tests: dates, grouping, quick-add parsing and the API normalizers.

## Quick add

Type a task and press Enter. A few tokens set details as you type:

| Token | Sets |
| --- | --- |
| `#design` | a tag |
| `!urgent`, `!high`, `!medium`, `!low` (or `!1`–`!4`) | the priority |
| `@today`, `@tomorrow`, `@fri`, `@nextweek`, `@2027-01-15` | the due date |

Anything it doesn't understand stays in the title.
