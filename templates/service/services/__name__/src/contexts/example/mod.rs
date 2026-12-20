//! The template's example context: every layer, as small as it gets. Delete it once
//! the service has a real context.
//!
//! A context with storage adds `infrastructure/` with adapters for the ports its
//! `application` declares, and wires them in `router`.

mod application;
mod domain;
mod interface;

use std::sync::Arc;

pub fn router(_context: &kit::Context) -> axum::Router {
    interface::router(Arc::new(application::Greeter))
}
