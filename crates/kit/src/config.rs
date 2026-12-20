use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use anyhow::{Context as _, Result, bail};

/// Where the service runs. Read from `APP_ENV`; anything other than `local`,
/// `development` or `dev` is production, so a missing variable fails safe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    Local,
    Production,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    Pretty,
    Json,
}

/// Settings every service has. A setting is read from `<NAME>_<SETTING>` first,
/// then from `<SETTING>`, so one environment can hold several services.
#[derive(Debug, Clone)]
pub struct Config {
    pub service: &'static str,
    pub environment: Environment,
    pub addr: SocketAddr,
    pub database_url: String,
    pub database_max_connections: u32,
    pub log_format: LogFormat,
    pub request_timeout: Duration,
    pub body_limit_bytes: usize,
}

impl Config {
    pub fn load(service: &'static str, default_port: u16) -> Result<Self> {
        let prefix = service.to_ascii_uppercase();
        let var = |name: &str| {
            std::env::var(format!("{prefix}_{name}"))
                .or_else(|_| std::env::var(name))
                .ok()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let number = |name: &str| -> Result<Option<u64>> {
            var(name)
                .map(|value| value.parse().with_context(|| format!("{prefix}_{name} must be a number")))
                .transpose()
        };

        let environment = match var("APP_ENV").as_deref() {
            Some("local" | "development" | "dev") => Environment::Local,
            _ => Environment::Production,
        };
        let port = match number("PORT")? {
            Some(port) => u16::try_from(port).context("PORT is out of range")?,
            None => default_port,
        };
        let host = match var("HOST") {
            Some(host) => host.parse().with_context(|| format!("{prefix}_HOST is not an IP address"))?,
            None if environment == Environment::Local => IpAddr::V4(Ipv4Addr::LOCALHOST),
            None => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        };
        let log_format = match var("LOG_FORMAT").as_deref() {
            Some("json") => LogFormat::Json,
            Some("pretty") => LogFormat::Pretty,
            Some(other) => bail!("LOG_FORMAT must be json or pretty, not {other}"),
            None if environment == Environment::Local => LogFormat::Pretty,
            None => LogFormat::Json,
        };

        Ok(Self {
            service,
            environment,
            addr: SocketAddr::new(host, port),
            database_url: var("DATABASE_URL").with_context(|| format!("{prefix}_DATABASE_URL is required"))?,
            database_max_connections: u32::try_from(number("DATABASE_MAX_CONNECTIONS")?.unwrap_or(10))?,
            log_format,
            request_timeout: Duration::from_secs(number("REQUEST_TIMEOUT_SECS")?.unwrap_or(30)),
            body_limit_bytes: usize::try_from(number("BODY_LIMIT_BYTES")?.unwrap_or(1024 * 1024))?,
        })
    }

    /// A service-specific setting, read like the shared ones: `<NAME>_<SETTING>`,
    /// then `<SETTING>`. Empty values count as unset.
    pub fn setting(&self, name: &str) -> Option<String> {
        let prefix = self.service.to_ascii_uppercase();
        std::env::var(format!("{prefix}_{name}"))
            .or_else(|_| std::env::var(name))
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    }

    /// Settings for tests: local, an OS-assigned port, and the given database.
    pub fn for_test(service: &'static str, database_url: String) -> Self {
        Self {
            service,
            environment: Environment::Local,
            addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            database_url,
            database_max_connections: 5,
            log_format: LogFormat::Pretty,
            request_timeout: Duration::from_secs(30),
            body_limit_bytes: 1024 * 1024,
        }
    }
}
