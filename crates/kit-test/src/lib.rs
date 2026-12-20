//! Helpers for service tests.
//!
//! ```ignore
//! let app = kit_test::TestApp::spawn::<Tasks>().await;
//! let response = app.get("/tasks/v1/...").await;
//! ```

mod architecture;

use std::time::Duration;

use kit::{Config, Context, Service};
use sqlx::postgres::PgPoolOptions;
// Test database names are generated here, never user input.
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection, PgPool};

pub use architecture::assert_architecture;

/// The Postgres to create test databases in. `make test` and CI start one.
const DEFAULT_ADMIN_URL: &str = "postgres://postgres:postgres@localhost:5440/postgres";

fn admin_url() -> String {
    std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| DEFAULT_ADMIN_URL.to_owned())
}

/// A database of its own for one test, migrated, and dropped when the value is.
///
/// Its pool lives on a runtime of its own, not the test's. When the test ends,
/// its runtime is blocked in `drop` and can't finish anything in flight. A pool
/// connection caught mid-handshake there would hold up `DROP DATABASE` until
/// Postgres gives up on authenticating it, a minute later. On its own runtime, the
/// pool closes cleanly first.
pub struct TestDb {
    pub pool: PgPool,
    pub url: String,
    name: String,
    runtime: Option<tokio::runtime::Runtime>,
}

impl TestDb {
    pub async fn new<S: Service>() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name(format!("test-{}", S::NAME))
            .enable_all()
            .build()
            .expect("test runtime");
        let admin = admin_url();
        let name = format!("test_{}_{}", S::NAME, uuid::Uuid::now_v7().simple());
        let url = replace_database(&admin, &name);
        let (database, url_) = (name.clone(), url.clone());
        let setup = runtime.spawn(async move {
            let mut connection = PgConnection::connect(&admin)
                .await
                .unwrap_or_else(|error| panic!("can't reach the test Postgres at {admin} ({error}); run `make db`"));
            connection
                .execute(AssertSqlSafe(format!(r#"CREATE DATABASE "{database}""#)))
                .await
                .expect("create the test database");
            let pool = PgPoolOptions::new()
                .max_connections(5)
                .connect(&url_)
                .await
                .expect("connect to the test database");
            S::migrator().run(&pool).await.expect("migrate the test database");
            pool
        });
        let pool = match setup.await {
            Ok(pool) => pool,
            Err(error) => std::panic::resume_unwind(error.into_panic()),
        };
        Self {
            pool,
            url,
            name,
            runtime: Some(runtime),
        }
    }

    /// Runs `future` on this database's runtime, where the service runs too.
    async fn run<T: Send + 'static>(&self, future: impl Future<Output = T> + Send + 'static) -> T {
        let runtime = self.runtime.as_ref().expect("test runtime");
        match runtime.spawn(future).await {
            Ok(value) => value,
            Err(error) => std::panic::resume_unwind(error.into_panic()),
        }
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        let Some(runtime) = self.runtime.take() else { return };
        let (pool, admin, name) = (self.pool.clone(), admin_url(), self.name.clone());
        let handle = runtime.handle().clone();
        // The test's thread may be inside its runtime, where blocking on another is
        // refused; a plain thread may.
        let cleanup = std::thread::spawn(move || {
            handle.block_on(async move {
                let _ = tokio::time::timeout(Duration::from_secs(5), pool.close()).await;
                if let Ok(mut connection) = PgConnection::connect(&admin).await {
                    let _ = connection
                        .execute(AssertSqlSafe(format!(r#"DROP DATABASE IF EXISTS "{name}" WITH (FORCE)"#)))
                        .await;
                }
            });
        });
        let _ = cleanup.join();
        runtime.shutdown_background();
    }
}

fn replace_database(url: &str, database: &str) -> String {
    let (base, query) = url.split_once('?').map_or((url, None), |(base, query)| (base, Some(query)));
    let base = base.rsplit_once('/').map_or(base, |(server, _)| server);
    match query {
        Some(query) => format!("{base}/{database}?{query}"),
        None => format!("{base}/{database}"),
    }
}

/// The service running in-process on a free port, with its own database and the
/// same middleware as production.
pub struct TestApp {
    pub base_url: String,
    pub client: reqwest::Client,
    pub db: TestDb,
}

impl TestApp {
    pub async fn spawn<S: Service>() -> Self {
        Self::spawn_with::<S>(|config| config).await
    }

    /// Like [`spawn`](Self::spawn), with settings changed first, e.g. to point
    /// the service at another test app: `|config| config.with_setting("IDENTITY_URL", url)`.
    pub async fn spawn_with<S: Service>(configure: impl FnOnce(Config) -> Config) -> Self {
        let db = TestDb::new::<S>().await;
        let config = configure(Config::for_test(S::NAME, db.url.clone()));
        let pool = db.pool.clone();
        // The service runs beside its database, on their runtime: its listener and
        // any background work it starts while building its router live there.
        let base_url = db
            .run(async move {
                let listener = tokio::net::TcpListener::bind(config.addr).await.expect("bind a test port");
                let base_url = format!("http://{}", listener.local_addr().expect("local address"));
                let app = kit::server::app::<S>(Context { config, db: pool })
                    .await
                    .expect("build the service");
                tokio::spawn(async move {
                    let _ = axum::serve(listener, app).await;
                });
                base_url
            })
            .await;
        Self {
            base_url,
            client: Self::client(),
            db,
        }
    }

    /// A new HTTP client with its own cookie jar: a second browser or device.
    pub fn client() -> reqwest::Client {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .cookie_store(true)
            .build()
            .expect("HTTP client")
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    pub async fn get(&self, path: &str) -> reqwest::Response {
        self.client.get(self.url(path)).send().await.expect("request")
    }

    pub async fn post<B: serde::Serialize + ?Sized>(&self, path: &str, body: &B) -> reqwest::Response {
        self.client.post(self.url(path)).json(body).send().await.expect("request")
    }
}

#[cfg(test)]
mod tests {
    use super::replace_database;

    #[test]
    fn swaps_only_the_database_name() {
        assert_eq!(replace_database("postgres://u:p@h:5440/postgres", "t1"), "postgres://u:p@h:5440/t1");
        assert_eq!(
            replace_database("postgres://u:p@h/postgres?sslmode=disable", "t1"),
            "postgres://u:p@h/t1?sslmode=disable"
        );
    }
}
