//! `legaia-engine-shell` - the top-level engine driver crate.
//!
//! Houses the `legaia-engine` program ([`app`]; the binary is its `main`) and the native play window over the
//! shared game session (`legaia_engine_session::native::NativeSession`).
//!
//! The parity oracles and the retail comparison corpus live in
//! `legaia-parity`, which the binary's trace subcommands drive.

pub mod app;
#[cfg(feature = "test-control")]
pub mod control;
pub mod cutscene_av;
mod desktop;
pub mod host_setup;
pub mod launcher;
pub mod platform;
pub mod replay;
pub mod scenarios;
pub mod touch_host;
pub mod window;
pub mod window_placement;
pub mod xa_clip;
