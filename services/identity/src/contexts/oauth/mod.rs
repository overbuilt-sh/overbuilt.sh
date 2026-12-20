//! OAuth 2.1 for apps acting for a user, such as MCP clients: dynamic client
//! registration, PKCE, consent on the accounts app, rotating refresh tokens, and
//! the user's list of connected apps. Access tokens are API tokens tied to the
//! app's grant, so services check them like any other.

pub mod application;
pub mod domain;
pub mod infrastructure;
mod interface;

pub use interface::router;
