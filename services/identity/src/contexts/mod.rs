//! The service's bounded contexts. Each one owns its model, use cases, tables and
//! routes, and reaches another only through that context's `application`.
//!
//! - `accounts`: users, sign-up, passwords, and emailed proofs (verification,
//!   sign-in codes and links, password resets).
//! - `sessions`: signed-in browsers and devices, and the sign-in routes.
//! - `tokens`: scoped API tokens and the permission catalog.

pub mod accounts;
pub mod sessions;
pub mod tokens;
