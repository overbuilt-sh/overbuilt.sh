//! Plans and who has them. A plan comes from a paid subscription, run by Whop,
//! or from a grant. Plans, prices and discounts are rows, so they change
//! without a deploy; Whop is told the price at checkout and keeps no copy of ours.

pub mod application;
pub mod domain;
pub mod infrastructure;
mod interface;

pub use interface::router;
