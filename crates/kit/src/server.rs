use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use axum::Router;
use axum::extract::State;
use axum::http::{HeaderName, HeaderValue, Method, Request, StatusCode, header};
use axum::routing::get;
use sqlx::PgPool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tower::ServiceBuilder;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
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

/// The service's routes plus `/healthz`, `/readyz` and the shared middleware.
pub async fn app<S: Service>(context: Context) -> Result<Router> {
    let routes = S::router(context.clone()).await?;
    Ok(with_middleware(routes.merge(health(vec![context.db.clone()])), &context.config))
}

/// `/healthz` (the process is up) and `/readyz` (every database answers).
pub fn health(databases: Vec<PgPool>) -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/readyz", get(ready))
        .with_state(databases)
}

/// The middleware every server gets: request IDs, tracing, panic recovery, a
/// timeout, a body size limit, and CORS when `cors_origins` is set.
pub fn with_middleware(router: Router, config: &Config) -> Router {
    let router = router.layer(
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
            .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, config.request_timeout))
            .layer(RequestBodyLimitLayer::new(config.body_limit_bytes)),
    );
    if config.cors_origins.is_empty() {
        router
    } else {
        router.layer(cors(&config.cors_origins))
    }
}

/// Credentialed CORS for the listed origins. `https://*.example.com` matches
/// any subdomain of example.com over https, but not example.com itself.
fn cors(origins: &[String]) -> CorsLayer {
    let origins: Vec<String> = origins.to_vec();
    CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _| {
            origin
                .to_str()
                .is_ok_and(|origin| origins.iter().any(|allowed| origin_matches(allowed, origin)))
        }))
        .allow_credentials(true)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::PATCH, Method::DELETE])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION, REQUEST_ID])
        .expose_headers([REQUEST_ID])
        .max_age(Duration::from_secs(3600))
}

fn origin_matches(allowed: &str, origin: &str) -> bool {
    match allowed.split_once("://*.") {
        Some((scheme, domain)) => origin
            .strip_prefix(scheme)
            .and_then(|rest| rest.strip_prefix("://"))
            .and_then(|host| host.strip_suffix(domain))
            .is_some_and(|sub| sub.ends_with('.') && sub.len() > 1 && !sub[..sub.len() - 1].contains(['/', ':'])),
        None => allowed == origin,
    }
}

/// Ready when every database answers.
async fn ready(State(databases): State<Vec<PgPool>>) -> (StatusCode, &'static str) {
    for db in &databases {
        if let Err(error) = sqlx::query("SELECT 1").execute(db).await {
            tracing::warn!(%error, "not ready: database unavailable");
            return (StatusCode::SERVICE_UNAVAILABLE, "database unavailable");
        }
    }
    (StatusCode::OK, "ok")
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
    serve_router(listener, app, S::NAME, &config).await
}

/// Serves `app` on `listener` until Ctrl-C or SIGTERM.
pub async fn serve_router(listener: TcpListener, app: Router, name: &str, config: &Config) -> Result<()> {
    tracing::info!(service = name, addr = %listener.local_addr()?, environment = ?config.environment, "listening");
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

#[cfg(test)]
mod tests {
    use super::origin_matches;

    #[test]
    fn wildcard_origins_match_subdomains_only() {
        let allowed = "https://*.overbuilt.sh";
        assert!(origin_matches(allowed, "https://tasks.overbuilt.sh"));
        assert!(origin_matches(allowed, "https://a.b.overbuilt.sh"));
        assert!(!origin_matches(allowed, "https://overbuilt.sh"));
        assert!(!origin_matches(allowed, "http://tasks.overbuilt.sh"));
        assert!(!origin_matches(allowed, "https://evil-overbuilt.sh"));
        assert!(!origin_matches(allowed, "https://overbuilt.sh.evil.com"));
        assert!(origin_matches("http://localhost:5173", "http://localhost:5173"));
        assert!(!origin_matches("http://localhost:5173", "http://localhost:5174"));
    }
}
