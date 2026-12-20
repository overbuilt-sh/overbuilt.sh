# overbuilt.sh

Small, deliberately overbuilt projects, in one repository.

| Service | What | API |
| --- | --- | --- |
| [`identity`](services/identity) | Accounts for every app: sign-in, sessions, scoped API tokens | `/identity/v1` |
| [`tasks`](services/tasks) | A to-do app, with an MCP server so AI agents can use it too | `/tasks/v1` |

| App | Where | What |
| --- | --- | --- |
| [`accounts`](apps/accounts) | accounts.overbuilt.sh (dev: `localhost:5173`) | Sign-in, profile, sessions, API tokens, app launcher |
| [`tasks`](apps/tasks) | tasks.overbuilt.sh (dev: `localhost:5174`) | Projects, tasks, sharing, comments, reminders, and what needs your attention |

## Layout

```
contracts/<service>/v1/   TypeSpec: the source of truth for every API (onekit)
services/<service>/       Rust backends, one per directory, domain-driven
crates/kit                what every service shares: config, server, telemetry, database, CLI
crates/kit-test           test helpers: a database per test, the service in-process, the architecture check
crates/contracts          the onekit-generated Rust, included from gen/ (not committed)
templates/service/        what `make new-service` copies
packages/ui               @overbuilt/ui: design tokens, base styles, icons and React primitives
packages/runtime          @overbuilt/runtime: features, router, data hooks, session, schema-driven UI
packages/shell            @overbuilt/shell: the chrome every app shares (nav, app switcher, user menu)
apps/<app>/               frontends (Vite + React), each a list of features
```

## Getting started

You need Docker, Rust 1.100+, Node.js 26 and pnpm 12.

```bash
make install
make dev SERVICE=tasks
```

Frontends:

```bash
make api                      # every service in one process on :7080
make web-dev APP=accounts     # http://localhost:5173
make web-dev APP=tasks        # http://localhost:5174
make web-check                # typecheck, test and build every frontend package
```

Both apps proxy the APIs (`/identity`, `/tasks/v1`, `/.well-known`) to `:7080`; set `API_PROXY=http://localhost:7100` to use another server. The session cookie is host-only on localhost, so signing in on :5173 signs you in on :5174 too.

Without a Resend key in `.env`, identity prints emails (sign-in codes and links) to its log.

### Deploying a frontend

Each app builds to a static site in `apps/<app>/dist` (`make web-build`), ready for Cloudflare Pages: `public/_redirects` sends every path to `index.html` for client-side routing. Every API is served from one origin, so set these at build time:

| Variable | Production | Unset (development) |
| --- | --- | --- |
| `VITE_API_URL` | `https://api.overbuilt.sh` | same origin, through the Vite proxy |
| `VITE_ACCOUNTS_URL` | `https://accounts.overbuilt.sh` | `http://localhost:5173` |
| `VITE_TASKS_URL` | `https://tasks.overbuilt.sh` | `http://localhost:5174` |

The session cookie is set on `.overbuilt.sh`, so `api.overbuilt.sh` receives it from every app; requests are sent with `credentials: "include"` and the API answers credentialed CORS for `*.overbuilt.sh`.

`make help` lists everything; [`AGENTS.md`](AGENTS.md) explains how the pieces fit.
