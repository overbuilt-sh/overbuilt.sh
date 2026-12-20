use tracing_subscriber::EnvFilter;

use crate::Config;
use crate::config::LogFormat;

/// Logs to stdout: readable locally, JSON in production. `RUST_LOG` overrides the
/// default of `info` everywhere and `debug` for the service itself.
pub fn init(config: &Config) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(format!("info,{}=debug", config.service)));
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    // A second init (tests) is harmless, so its error is ignored.
    let _ = match config.log_format {
        LogFormat::Pretty => builder.compact().try_init(),
        LogFormat::Json => builder.json().flatten_event(true).try_init(),
    };
}
