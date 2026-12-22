//! The service's bounded contexts. Each one owns its model, use cases, tables and
//! routes, and reaches another only through that context's `application`.
//!
//! - `accounts`: users, sign-up, passwords, and emailed proofs (verification,
//!   sign-in codes and links, password resets).
//! - `sessions`: signed-in browsers and devices, and the sign-in routes.
//! - `tokens`: scoped API tokens and the permission catalog.
//! - `oauth`: apps acting for a user with their consent (OAuth 2.1), holding
//!   tokens from `tokens`.
//! - `stats`: totals for whoever runs the platform.
//! - `waitlist`: addresses that asked for early access, from the home page.

pub mod accounts;
pub mod oauth;
pub mod sessions;
pub mod stats;
pub mod tokens;
pub mod waitlist;
