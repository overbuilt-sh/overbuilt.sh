//! api.overbuilt.sh: every service in one process, on one port. Each keeps its
//! own routes (`/identity/v1`, `/tasks/v1`), settings, database and migrations,
//! and they still talk to each other over HTTP, here to this same process. Any
//! of them can move back out to a process of its own without code changes.
//!
//! `api migrate` applies every service's migrations; `api serve` (the default)
//! serves them all.

// Not 7000: macOS AirPlay Receiver listens there.
fn main() -> anyhow::Result<()> {
    kit::Platform::new("api", 7080)
        .with::<identity::Identity>()
        .with::<tasks::Tasks>()
        .run()
}
