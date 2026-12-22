<p align="center"><img src="docs/brand/overbuilt-wordmark.png" alt="Overbuilt" width="420"></p>

# overbuilt.sh

Small, deliberately overbuilt projects, in one repository.

| Service | What | API |
| --- | --- | --- |
| [`identity`](services/identity) | Accounts for every app: sign-in, sessions, scoped API tokens, OAuth for MCP clients | `/identity/v1` |
| [`tasks`](services/tasks) | A multi-user task app, with an MCP server so AI assistants can use it too | `/tasks/v1` |

In production every service runs in one process, [`crates/api`](crates/api), at `api.overbuilt.sh`. Each keeps its own routes, settings, database and migrations, and they call each other over HTTP, so any of them can move out to a process of its own.

| App | Where | What |
| --- | --- | --- |
| [`sso`](apps/sso) | sso.overbuilt.sh (dev: `localhost:5173`) | Sign-in, profile, sessions, API tokens, app launcher |
| [`tasks`](apps/tasks) | tasks.overbuilt.sh (dev: `localhost:5174`) | Projects, tasks, sharing, comments, reminders, and what needs your attention |

## Layout

```
contracts/<service>/v1/   TypeSpec: the source of truth for every API (onekit)
services/<service>/       Rust backends, one per directory, domain-driven
crates/api                the api binary: every service in one process (api.overbuilt.sh)
crates/kit                what every service shares: config, server, telemetry, database, CLI
crates/kit-test           test helpers: a database per test, the service in-process, the architecture check
crates/contracts          the onekit-generated Rust, included from gen/ (not committed)
templates/service/        what `make new-service` copies
packages/ui               @overbuilt/ui: design tokens, base styles, icons and React primitives
packages/runtime          @overbuilt/runtime: features, router, data hooks, session
packages/shell            @overbuilt/shell: the chrome every app shares (nav, app switcher, user menu)
apps/<app>/               frontends (Vite + React), each a list of features
docs/brand/               the logo: mark and wordmark, as SVG and PNG (in code: OverbuiltMark, OverbuiltWordmark)
```

## Getting started

You need Docker, Rust 1.100+, Node.js 26 and pnpm 12.

```bash
make install
make api                      # every service on :7080, after migrating them all
make web-dev APP=sso     # http://localhost:5173
make web-dev APP=tasks        # http://localhost:5174
make web-check                # typecheck, test and build every frontend package
```

Both apps proxy the APIs (`/identity`, `/tasks/v1`, `/.well-known`) to `:7080`; set `API_PROXY` to use another server. The session cookie is host-only on localhost, so signing in on :5173 signs you in on :5174 too. `make dev SERVICE=tasks` runs one service alone, reloading on change.

Without a Resend key in `.env`, emails (sign-in codes and links, invitations, reminders) are printed to the log. With one, they're really sent, so use addresses you own.

To try the MCP server, add `http://localhost:7080/tasks/v1/mcp` to an MCP client. It signs you in through the SSO app with OAuth.

## Deploying

Merging to `main` deploys ([`.github/workflows/deploy.yaml`](.github/workflows/deploy.yaml)):

- **API** (`api.overbuilt.sh`): the image is built on arm, pushed to ECR as `overbuilt-api:<sha>`, and the ECS service `api` on cluster `overbuilt` is moved onto a task definition revision using it. Each task first creates any missing service databases, then runs `migrate`, then `serve`. A Cloudflare Tunnel connects once the api is healthy. If the new task doesn't come up, ECS rolls back and the job fails.
- **Frontends**: each app is built and published to Cloudflare Pages (`overbuilt-sso` → `sso.overbuilt.sh`, `overbuilt-tasks` → `tasks.overbuilt.sh`).
- **Release**: a GitHub release, `vX.Y.Z`, with generated notes.

The infrastructure (ECS, RDS, ECR, secrets, DNS) is in the `infrastructure` repo, `modules/overbuilt`. The API's settings are in [`crates/api/README.md`](crates/api/README.md). `RESEND_API_KEY` and `TUNNEL_TOKEN` live in the `overbuilt/api/env` secret. The repo's deploy secrets are `AWS_ACCESS_KEY_ID`/`AWS_SECRET_ACCESS_KEY` (the `overbuilt-deploy` user), `CLOUDFLARE_API_TOKEN` (Pages only) and `CLOUDFLARE_ACCOUNT_ID`.

### Building a frontend

Each app builds to a static site in `apps/<app>/dist` (`make web-build`), ready for Cloudflare Pages: `public/_redirects` sends every path to `index.html` for client-side routing. Every API is served from one origin, so set these at build time:

| Variable | Production | Unset (development) |
| --- | --- | --- |
| `VITE_API_URL` | `https://api.overbuilt.sh` | same origin, through the Vite proxy |
| `VITE_SSO_URL` | `https://sso.overbuilt.sh` | `http://localhost:5173` |
| `VITE_TASKS_URL` | `https://tasks.overbuilt.sh` | `http://localhost:5174` |

The session cookie is set on `.overbuilt.sh`, so `api.overbuilt.sh` receives it from every app; requests are sent with `credentials: "include"` and the API answers credentialed CORS for `*.overbuilt.sh`.

`make help` lists everything; [`AGENTS.md`](AGENTS.md) explains how the pieces fit.

## Licence

[AGPL-3.0](LICENSE): use it, change it and host it, and if you run a modified version for others, share your changes with them. The Overbuilt name, logo and fonts [aren't included](TRADEMARKS.md).

[Contributing](CONTRIBUTING.md) · [Reporting a security problem](SECURITY.md)
