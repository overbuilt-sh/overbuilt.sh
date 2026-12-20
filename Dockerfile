# syntax=docker/dockerfile:1
# One image per service (docker build --build-arg SERVICE=tasks .), or the whole
# platform in one (SERVICE=api: every service, as api.overbuilt.sh runs them).
# The image runs `serve`; run `<service> migrate` as the deploy's pre-start step.

# Generate the contracts. Only the root toolchain is installed, so frontends in
# packages/ and apps/ don't affect backend builds.
FROM node:26-alpine AS contracts
WORKDIR /src
RUN npm install -g pnpm@12.29.0
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile --filter overbuilt
COPY onkt.toml ./
COPY contracts ./contracts
RUN pnpm exec onkt build

FROM rust:1.100-slim AS build
ARG SERVICE
WORKDIR /src
COPY . .
COPY --from=contracts /src/gen ./gen
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    test -n "$SERVICE" && \
    cargo build --release --locked -p "$SERVICE" && \
    mkdir -p /out && cp "target/release/$SERVICE" /out/service

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /out/service /usr/local/bin/service
ENV APP_ENV=production
HEALTHCHECK --interval=10s --timeout=5s --start-period=5s CMD ["/usr/local/bin/service", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/service"]
CMD ["serve"]
