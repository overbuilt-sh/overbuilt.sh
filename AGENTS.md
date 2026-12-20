# AGENTS.md

Guidance for coding agents working in this repository. `CLAUDE.md` imports this file.

## What this is

The Overbuilt monorepo: Rust backends in `services/`, their APIs as TypeSpec in `contracts/`, and frontends built from features in `apps/` on shared packages in `packages/`. Infrastructure lives in its own repository, `overbuilt-sh/infrastructure`.

## Commands

```bash
make help                     # every target
make dev SERVICE=tasks        # Postgres, contracts, migrations, then the service (reloads with cargo-watch)
make test                     # every test; SERVICE=tasks for one service
make check                    # what CI runs: onkt check, fmt, tsp format, clippy -D warnings, tests
make contracts                # regenerate gen/ from contracts/ (dev/test/check do this for you)
make migrate SERVICE=tasks
make new-service NAME=billing # scaffold a service and its contract from templates/service
make image SERVICE=tasks      # arm64 container image
make db / db-down / db-shell SERVICE=tasks
make web-dev APP=accounts     # a frontend's dev server, APIs proxied to the local services
make web-check                # typecheck, test and build every frontend package (CI runs this)
make web-build                # static builds into apps/<app>/dist
```

Local Postgres runs on port 5440 (`compose.yaml`). Each service has its own database and login role, both named after the service, created by `make db`.

## Contracts

- `contracts/<service>/v1/*.tsp` is the only source of truth for an API. onekit (`onkt`, pinned in `package.json`) generates the Rust Axum traits and models, TypeScript clients and OpenAPI documents into `gen/`.
- **Nothing generated is committed.** `gen/` is gitignored; `make` targets, CI and the Dockerfile generate it. Never commit generated code or hand-edit it.
- Interfaces have no `@route`: the path comes from the directory, so `contracts/tasks/v1` serves under `/tasks/v1` and routes can't collide across services.
- Give each bounded context its own TypeSpec interface. Each gets its own generated trait and router, which that context's `interface` layer implements.
- CI fails a pull request that breaks an API compared with `main` (`onkt compat`). Prefer adding a `v2`, or adding fields and routes. For a deliberate break, such as an API nothing uses yet, label the pull request `breaking-api` and say why in its description.
- The `contracts` crate includes `gen/rust`; it fails to build with a clear message if `make contracts` hasn't run.

## Services are domain-driven

A service implements `kit::Service` (name, port, migrations, router) and is split into bounded contexts:

```
services/<service>/src/
├── main.rs                 # kit::run::<Service>()
├── lib.rs                  # the Service impl; merges each context's router
└── contexts/<context>/
    ├── domain              # entities, value objects, invariants: pure Rust
    ├── application         # use cases + ports (traits) they need
    ├── infrastructure      # adapters implementing the ports (sqlx, HTTP clients)
    └── interface           # implements the generated contract trait; maps to/from the domain
```

Each layer is a `.rs` file or a directory. The rules, enforced by each service's `tests/architecture.rs` (`kit_test::assert_architecture`):

- `domain` uses no I/O or framework crates (`sqlx`, `axum`, `contracts`, `kit`, `tokio`, `reqwest`, `tower`) and nothing from the other layers.
- `application` uses no `sqlx`, `axum`, `contracts`, `reqwest` or `tower`, and can't reach `infrastructure` or `interface`.
- Contexts reach each other only through `contexts::<other>::application`.
- Generated contract types stop at `interface`.

Keep invariants in the domain, so a value that exists is valid. Validation in the contract is for the edge; the domain checks again.

## kit

`crates/kit` is everything services share: configuration (`<SERVICE>_<SETTING>`, then `<SETTING>`), logging (`RUST_LOG`; pretty locally, JSON in production), the HTTP server with `/healthz`, `/readyz` (checks the database), request IDs, tracing, panic recovery, timeout and body limit, graceful shutdown, the Postgres pool, and the `serve` / `migrate` / `healthcheck` CLI.

`APP_ENV=local` (or `development`/`dev`) means local; anything else, including unset, is production. **`serve` never runs migrations**: deploys run `<service> migrate` first, and migrations should only add, since they run while the old version is still serving.

If two services need the same code, it goes in `kit`. Services never depend on each other.

## Frontends

pnpm workspace packages, React 19, TypeScript strict, Vite, vitest. Dependencies are pinned once in the `catalog:` of `pnpm-workspace.yaml`; keep them few, and look up current versions rather than guessing.

```
packages/ui/          @overbuilt/ui: tokens (CSS custom properties, light/dark), base styles, icons, primitives
packages/runtime/     @overbuilt/runtime: defineFeature/createApp, router, useQuery/useMutation, session, schema-driven UI
apps/<app>/src/
├── main.tsx          createApp({ name, features, shell }).mount()
├── api.ts            the generated clients this app uses, built with createClient()
├── shell/            the app's chrome: layouts, nav, user menu
└── features/<name>/  one directory per feature: its pages, state, API calls and styles
```

- **Organize by feature, never by page.** A feature is `defineFeature({ id, routes, nav, auth, layout, slots })`; it owns its UI, state and API calls. An app is the list in `features/index.ts`. Features don't import each other; shared UI goes in `packages/ui`, shared behavior in `packages/runtime`.
- **No UI libraries.** Build on `@overbuilt/ui`; add a primitive there (accessible, keyboard-friendly, both themes) rather than styling one-offs. Plain CSS with the tokens; class names are `ob-*` in the design system and feature-prefixed in apps.
- **Generated code stays generated.** Import clients as `@contracts/<service>/v1/client` and OpenAPI documents through the `@openapi` alias with `import.meta.glob`; both resolve into `gen/`. Build every client with `createClient(XClient)`, which applies `VITE_API_URL` and `credentials: "include"`; never `new XClient(...)` or bare `fetch` to an API.
- **APIs are same-origin in development** (the Vite proxy) and on `VITE_API_URL` in production. Sign-in redirects go through `signInUrl()`, and `?return_to=` is honoured only for localhost and `*.overbuilt.sh` (`isAllowedReturnTo`).
- **Schema-driven first.** `featuresFromOpenApi(docs, options)` derives a feature per contract interface: list GETs become tables, POST/PATCH forms built from the JSON schema, DELETE `/{id}` row actions. Use `overrides` (by operation id: `false` or a component) and hand-written features (reusing a derived feature's id replaces it) where the generic UI isn't enough.
- Query keys start with the service: `["identity", "tokens"]` for hand-written features; derived views use `["api", "identity", ...]`, and their mutations invalidate both.
- Every screen needs loading, empty and error states, labels and focus handling, and no horizontal scroll at 390px.

## Tests

- Unit tests sit beside the code, especially in `domain`.
- `tests/api.rs` drives the real router over HTTP with `kit_test::TestApp::spawn::<Service>()`, which gives each test a fresh migrated database (dropped afterwards) in the Postgres at `TEST_DATABASE_URL` (default `localhost:5440`, started by `make test`).
- Frontend unit tests are `*.test.ts` beside the code (vitest), especially for pure logic such as the schema-to-form mapping.
- Run the tests for everything you touched before calling a change done.

## Style

- Rust 2024, `rustfmt.toml` (`max_width = 140`), `cargo clippy -- -D warnings`.
- Write comments and docs in plain, direct prose. Explain why, not what the next line does.
