SHELL := /bin/sh

SERVICE ?=
NAME ?=
APP ?=

DB_PORT := 5440
TEST_DATABASE_URL ?= postgres://postgres:postgres@localhost:$(DB_PORT)/postgres
SERVICE_UPPER = $(shell printf '%s' '$(SERVICE)' | tr '[:lower:]' '[:upper:]')
# The service's local settings: its own database and role, created by `make db`,
# plus local secrets from the gitignored .env (e.g. RESEND_API_KEY). Only
# `dev` and `run` load .env, so tests never use real secrets or send real email.
SERVICE_ENV = if [ -f .env ]; then set -a; . ./.env; set +a; fi; APP_ENV=local $(SERVICE_UPPER)_DATABASE_URL=postgres://$(SERVICE):$(SERVICE)@localhost:$(DB_PORT)/$(SERVICE)
# Every service, for the api binary that runs them all in one process.
SERVICES := $(notdir $(patsubst %/Cargo.toml,%,$(wildcard services/*/Cargo.toml)))
API_ENV = if [ -f .env ]; then set -a; . ./.env; set +a; fi; APP_ENV=local API_URL=http://localhost:7080 \
	$(foreach s,$(SERVICES),$(shell printf '%s' '$(s)' | tr '[:lower:]' '[:upper:]')_DATABASE_URL=postgres://$(s):$(s)@localhost:$(DB_PORT)/$(s))
# `make test SERVICE=x` tests one service; plain `make test` tests everything.
CARGO_SCOPE = $(if $(SERVICE),-p $(SERVICE),--workspace)

CONTRACT_SOURCES := $(shell find contracts -name '*.tsp' 2>/dev/null) onkt.toml

.DEFAULT_GOAL := help
.PHONY: cdn-sync help install contracts contracts-check db db-down db-shell dev run migrate api test check fmt lint new-service image clean require-service \
	web-dev web-check web-build web-test require-app

help: ## Show the targets
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN { FS = ":.*## " } { printf "  %-16s %s\n", $$1, $$2 }'

node_modules/.modules.yaml: package.json pnpm-lock.yaml
	pnpm install --frozen-lockfile
	@touch $@

install: node_modules/.modules.yaml ## Install the TypeSpec and onekit toolchain

gen/.stamp: node_modules/.modules.yaml $(CONTRACT_SOURCES)
	pnpm exec onkt build
	@touch $@

contracts: gen/.stamp ## Generate Rust, TypeScript and OpenAPI from contracts/ into gen/ (gitignored)

contracts-check: install ## Validate the TypeSpec without generating
	pnpm exec onkt check

db: ## Start local Postgres and create a database per service
	docker compose up -d --wait postgres
	./scripts/db-ensure.sh

db-down: ## Stop local Postgres (data is kept)
	docker compose down

db-shell: require-service ## psql into a service's database: make db-shell SERVICE=tasks
	docker compose exec postgres psql -U postgres $(SERVICE)

require-service:
	@test -n "$(SERVICE)" || { echo "set SERVICE, e.g. make $(MAKECMDGOALS) SERVICE=tasks"; exit 2; }
	@test -f services/$(SERVICE)/Cargo.toml || { echo "no service named $(SERVICE) in services/"; exit 2; }

migrate: require-service contracts db ## Apply a service's migrations: make migrate SERVICE=tasks
	$(SERVICE_ENV) cargo run -q -p $(SERVICE) -- migrate

dev: migrate ## Run a service locally, reloading on change if cargo-watch is installed: make dev SERVICE=tasks
	@if command -v cargo-watch >/dev/null 2>&1; then \
		$(SERVICE_ENV) cargo watch -w crates -w services/$(SERVICE) -w gen/rust -x 'run -p $(SERVICE) -- serve'; \
	else \
		echo "(install cargo-watch to reload on change: cargo install cargo-watch)"; \
		$(SERVICE_ENV) cargo run -p $(SERVICE) -- serve; \
	fi

run: migrate ## Run a service once, without reloading: make run SERVICE=tasks
	$(SERVICE_ENV) cargo run -p $(SERVICE) -- serve

api: contracts db ## Run every service in one process on :7080, as api.overbuilt.sh does, after migrating them all
	$(API_ENV) cargo run -q -p api -- migrate
	$(API_ENV) cargo run -p api -- serve

test: contracts db ## Run tests (all, or one with SERVICE=x)
	TEST_DATABASE_URL=$(TEST_DATABASE_URL) cargo test $(CARGO_SCOPE)

fmt: install ## Format Rust and TypeSpec
	cargo fmt --all
	pnpm exec tsp format "contracts/**/*.tsp"

lint: contracts ## Check formatting and clippy, warnings as errors
	cargo fmt --all --check
	pnpm exec tsp format --check "contracts/**/*.tsp"
	cargo clippy --workspace --all-targets -- -D warnings

check: contracts-check lint test web-check ## Everything CI runs

# Frontends: pnpm workspace packages in packages/ (shared) and apps/ (deployable).
# They import the generated TypeScript clients and OpenAPI documents from gen/,
# so every target generates contracts first.

require-app:
	@test -n "$(APP)" || { echo "set APP, e.g. make $(MAKECMDGOALS) APP=sso"; exit 2; }
	@test -f apps/$(APP)/package.json || { echo "no app named $(APP) in apps/"; exit 2; }

web-dev: require-app contracts ## Run a frontend's dev server (APIs proxied to :7080, or API_PROXY): make web-dev APP=tasks
	pnpm --filter ./apps/$(APP) dev

web-test: contracts ## Run every frontend package's unit tests
	pnpm -r --if-present test

web-check: contracts ## Typecheck, test and build every frontend package
	pnpm -r --if-present typecheck
	pnpm -r --if-present test
	pnpm -r --if-present build

web-build: contracts ## Build every app as a static site into apps/<app>/dist (set VITE_API_URL and friends for production)
	pnpm --filter "./apps/*" build

cdn-sync: ## Publish cdn/ to https://cdn.overbuilt.sh (needs R2_ACCESS_KEY_ID, R2_SECRET_ACCESS_KEY and R2_ENDPOINT; CI does this on merge)
	./scripts/cdn-sync.sh

new-service: ## Scaffold a service from templates/service: make new-service NAME=billing
	@./scripts/new-service.sh "$(NAME)"

image: ## Build an arm64 image: make image SERVICE=tasks, or SERVICE=api for every service in one
	@test -n "$(SERVICE)" || { echo "set SERVICE, e.g. make image SERVICE=api"; exit 2; }
	docker build --platform linux/arm64 --build-arg SERVICE=$(SERVICE) -t overbuilt/$(SERVICE):dev .

clean: ## Remove build output and generated code
	cargo clean
	rm -rf gen .onekit
