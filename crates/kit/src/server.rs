use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use axum::Router;
use axum::extract::State;
use axum::http::{HeaderName, Request, StatusCode};
use axum::routing::get;
use sqlx::PgPool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tower::ServiceBuilder;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::{Config, Service, db};

const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

/// What a service's contexts get to build their routers: settings and the pool.
#[derive(Clone)]
pub struct Context {
    pub config: Config,
    pub db: PgPool,
}

/// The service's routes plus `/healthz`, `/readyz` and the shared middleware:
/// request IDs, tracing, panic recovery, a timeout and a body size limit.
pub async fn app<S: Service>(context: Context) -> Result<Router> {
    let routes = S::router(context.clone()).await?;
    let health = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/readyz", get(ready))
        .with_state(context.db.clone());

    Ok(routes.merge(health).layer(
        ServiceBuilder::new()
            .layer(SetRequestIdLayer::new(REQUEST_ID, MakeRequestUuid))
            .layer(TraceLayer::new_for_http().make_span_with(|request: &Request<_>| {
                let request_id = request
                    .headers()
                    .get(REQUEST_ID)
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or_default();
                tracing::info_span!("request", method = %request.method(), path = %request.uri().path(), request_id)
            }))
            .layer(PropagateRequestIdLayer::new(REQUEST_ID))
            .layer(CatchPanicLayer::new())
            .layer(TimeoutLayer::with_status_code(
                StatusCode::REQUEST_TIMEOUT,
                context.config.request_timeout,
            ))
            .layer(RequestBodyLimitLayer::new(context.config.body_limit_bytes)),
    ))
}

/// Ready when the database answers.
async fn ready(State(db): State<PgPool>) -> (StatusCode, &'static str) {
    match sqlx::query("SELECT 1").execute(&db).await {
        Ok(_) => (StatusCode::OK, "ok"),
        Err(error) => {
            tracing::warn!(%error, "not ready: database unavailable");
            (StatusCode::SERVICE_UNAVAILABLE, "database unavailable")
        }
    }
}

pub async fn serve<S: Service>(config: Config) -> Result<()> {
    let db = db::connect(&config).await?;
    let listener = TcpListener::bind(config.addr)
        .await
        .with_context(|| format!("could not listen on {}", config.addr))?;
    let app = app::<S>(Context {
        config: config.clone(),
        db,
    })
    .await?;
    tracing::info!(service = S::NAME, addr = %listener.local_addr()?, environment = ?config.environment, "listening");
    axum::serve(listener, app).with_graceful_shutdown(shutdown_signal()).await?;
    tracing::info!("stopped");
    Ok(())
}

/// Resolves on Ctrl-C or SIGTERM (what Docker and Coolify send on redeploy), so
/// in-flight requests finish before the process exits.
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutting down");
}

/// `GET /healthz` on the local port with a bare HTTP/1.1 request, so container
/// images need no curl.
pub async fn healthcheck(config: &Config) -> Result<()> {
    let addr = std::net::SocketAddr::new(std::net::Ipv4Addr::LOCALHOST.into(), config.addr.port());
    let exchange = async {
        let mut stream = TcpStream::connect(addr).await?;
        stream
            .write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await?;
        let mut response = Vec::new();
        stream.read_to_end(&mut response).await?;
        anyhow::Ok(response)
    };
    let response = tokio::time::timeout(Duration::from_secs(3), exchange)
        .await
        .context("health check timed out")??;
    if !response.starts_with(b"HTTP/1.1 200") {
        bail!(
            "unhealthy: {}",
            String::from_utf8_lossy(&response).lines().next().unwrap_or_default()
        );
    }
    Ok(())
}
