# overbuilt.sh

Small, deliberately overbuilt projects, in one repository.

| Service | What | API |
| --- | --- | --- |
| [`identity`](services/identity) | Accounts for every app: sign-in, sessions, scoped API tokens | `/identity/v1` |
| [`tasks`](services/tasks) | A to-do app, with an MCP server so AI agents can use it too | `/tasks/v1` |

## Layout

```
contracts/<service>/v1/   TypeSpec: the source of truth for every API (onekit)
services/<service>/       Rust backends, one per directory, domain-driven
crates/kit                what every service shares: config, server, telemetry, database, CLI
crates/kit-test           test helpers: a database per test, the service in-process, the architecture check
crates/contracts          the onekit-generated Rust, included from gen/ (not committed)
templates/service/        what `make new-service` copies
packages/  apps/          frontends, built from features (coming)
```

## Getting started

You need Docker, Rust 1.100+, Node.js 26 and pnpm 12.

```bash
make install
make dev SERVICE=tasks
```

`make help` lists everything; [`AGENTS.md`](AGENTS.md) explains how the pieces fit.
