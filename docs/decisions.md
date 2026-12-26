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

## Identity (sso.overbuilt.sh)

One account for every Overbuilt app, in its own `identity` service.

- **Sign-in:** email + password (with verification and reset) and magic link /
  email code. Google sign-in is built but disabled at launch.
- **Email:** Resend.
- **Tokens:** personal API tokens with Cloudflare-style scoped permissions, and
  OAuth 2.1 for MCP clients. Apps verify tokens issued by `identity`; they don't
  store passwords or sessions themselves.
- **Sessions:** opaque tokens in an HttpOnly `ob_session` cookie on
  `.overbuilt.sh`, 30 days sliding. Frontends proxy their APIs same-origin.
  Services check credentials with `POST /identity/v1/introspect` (cached for 5
  seconds) rather than self-contained JWTs, so revoking a session, token or
  connected app takes effect within seconds.
- **Emailed codes:** signing in with an emailed code creates the account if the
  address has none, so there's no separate passwordless sign-up.

## Plans and payments

- **In `identity`:** a plan belongs to an account and covers every app. Other
  services ask `POST /identity/v1/entitlements` what someone's plans unlock, with
  a key the platform makes up at start, and check names such as `webhooks`,
  never plan ids.
- **Plans, prices and discounts are rows**, changed at sso.overbuilt.sh/admin/plans
  by whoever is in `billing_admins`. The home page and the plan page read them.
  To change a price, add one and stop selling the old; subscribers keep theirs.
- **Whop takes the money** and doesn't hold our prices: each checkout tells it
  what to charge. Its webhooks only say which membership to read back.
- **Grants** give a plan without paying, for life or until a date.
- **Unpublished plans show nowhere**, so Pro ships dark and launches whole.

## Frontend

- **Organized by feature, not by page.** A feature owns its UI, state and API
  calls and declares where it mounts; an app is a list of features.
- **Every screen is designed.** Features are written by hand on `packages/ui`.
  An early generator that built generic tables and forms from each contract
  was dropped (Dec 2026): no app used it, and generic screens weren't what we
  wanted to ship. The contracts still generate the typed clients.
- **No UI library.** Our own primitives and theme in `packages/ui`, visually close
  to shadcn (neutral palette, subtle borders, light and dark via CSS variables),
  with accessibility built in.
- **Static sites on Cloudflare Pages, APIs on one origin.** Each app
  (sso.overbuilt.sh, tasks.overbuilt.sh, ...) is a plain SPA build; every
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

## Tasks

- **A normal multi-user task app**, with an MCP server; not built around agents.
  Anyone can sign up.
- **Fixed statuses:** `todo`, `in_progress`, `waiting`, `done`, `cancelled`. No
  custom workflows.
- **Reminders** arrive both in the app and by email.
- **Invitations** can go to any email address; whoever signs in with it can accept.
- **Inbox:** each person has a private inbox project, where tasks go by default.
- **Subtasks** are one level deep.
- **MCP clients** connect with OAuth. Their tokens are API tokens with the same
  Cloudflare-style policies, chosen on a consent page.

## Testing services together

A service's API tests may run another service in-process (tasks' tests run
identity) through a dev-dependency. Each gets its own test database. Production
code still never depends on another service; they talk over HTTP.

Each test app and its pool run on a runtime of their own. That lets teardown close
connections cleanly instead of leaving a handshake half-done, which would make
`DROP DATABASE` wait out Postgres's one-minute authentication timeout.

## Hosting (later)

See `overbuilt-sh/infrastructure` PR #11: one EC2 `t4g.large` running Coolify,
100 GB gp3, Cloudflare Tunnel, images built in CI.
