# Decisions

What we've decided and why, newest first within each section. Change this file
when a decision changes.

## Tasks (tasks.overbuilt.sh)

A to-do app for anyone, with an MCP server so AI agents can use it too. Agents are
just another client of the same operations, not a separate model.

- **Public sign-up.** Anyone can create an account.
- **Organizing:** projects (lists), tags, subtasks, and an inbox for tasks with no
  project.
- **A task has:** title, notes (Markdown), status beyond done (e.g. todo, in
  progress, waiting, in review, done), priority, due date, snooze/reminders, and
  links (PRs, issues, docs).
- **Sharing:** projects can be shared by invitation. Members see the project's
  tasks, can be assigned and can comment. Tasks outside a shared project stay
  private.
- **History:** every task keeps comments (from people or agents) and an automatic
  activity log of changes.
- **Home view, "What needs my attention?":** overdue, due today, in progress and
  waiting-on-me, ordered by priority; snoozed tasks hidden.
- **MCP permissions work like Cloudflare API tokens:** a token is built from
  permissions (resource + level, e.g. *Tasks: read*, *Tasks: edit*), optionally
  limited to specific projects, with an optional expiry. MCP clients that use
  OAuth get the same scopes through a consent screen.

## Identity (accounts.overbuilt.sh)

One account for every Overbuilt app, in its own `identity` service.

- **Sign-in:** email + password (with verification and reset) and magic link /
  email code. Google sign-in is built but disabled at launch.
- **Email:** Resend.
- **Tokens:** personal API tokens with Cloudflare-style scoped permissions, and
  OAuth 2.1 for MCP clients. Apps verify tokens issued by `identity`; they don't
  store passwords or sessions themselves.
- **Sessions:** opaque tokens in an HttpOnly `ob_session` cookie on
  `.overbuilt.sh`, 30 days sliding. Frontends proxy their APIs same-origin.
  Services check credentials with `POST /identity/v1/introspect` (cached briefly)
  rather than self-contained JWTs, so revoking takes effect at once.
- **Emailed codes:** signing in with an emailed code creates the account if the
  address has none, so there's no separate passwordless sign-up.

## Frontend

- **Organized by feature, not by page.** A feature owns its UI, state and API
  calls and declares where it mounts; an app is a list of features.
- **Schema-driven first:** `packages/runtime` derives default features from each
  service's contract; hand-written features replace or extend them. AI-generated
  UI can be layered on later.
- **No UI library.** Our own primitives and theme in `packages/ui`, visually close
  to shadcn (neutral palette, subtle borders, light and dark via CSS variables),
  with accessibility built in.
- **Static sites on Cloudflare Pages, APIs on one origin.** Each app
  (accounts.overbuilt.sh, tasks.overbuilt.sh, ...) is a plain SPA build; every
  service is served from `https://api.overbuilt.sh/<service>/v1`. Calls are
  cross-origin but same-site: the session cookie is on `.overbuilt.sh` with
  `SameSite=Lax`, clients send `credentials: "include"`, and the API answers
  credentialed CORS for `*.overbuilt.sh`. The API origin is `VITE_API_URL` at
  build time; unset, it's same-origin through the Vite dev proxy.
- **Our own router and data hooks**, small enough to read in one sitting, rather
  than react-router and TanStack Query.

## Backend

- **One monorepo** (`overbuilt.sh`); infrastructure stays in its own repository.
- **Rust services, domain-driven:** bounded contexts with `domain`, `application`,
  `infrastructure` and `interface` layers, enforced by an architecture test.
- **Contracts in TypeSpec with onekit.** Generated code is never committed.
- **One binary and image per service**, sharing `crates/kit`. One Postgres, with a
  database and role per service.

## Hosting (later)

See `overbuilt-sh/infrastructure` PR #11: one EC2 `t4g.large` running Coolify,
100 GB gp3, Cloudflare Tunnel, images built in CI.
