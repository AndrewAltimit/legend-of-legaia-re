//! The modding SDK: a mod project is a directory of text files a person or
//! a coding agent edits, and this crate builds it into the expansion-pack
//! format the engine loads.
//!
//! A project is an expansion pack's own source tree (`pack.toml`, the
//! section TOML files, `maps/`, `assets/`) plus two kinds of source-only
//! file the bundle never carries: event scripts (`events/*.event`, the
//! readable form of `cutscenes.toml`, [`event`]) and `mod.toml`, the
//! project's SDK settings ([`config`]). [`build::build`] compiles the
//! scripts, applies their hooks, validates the result and reports every
//! problem against the file and line it was written on, so the
//! validate-edit loop works the same on a hand-written TOML key and on a
//! script line.
//!
//! The command line is `legaia-mod` (`src/bin/legaia-mod.rs`); the guide is
//! `docs/guides/modding-sdk.md`.

pub mod build;
pub mod config;
pub mod diag;
pub mod event;
pub mod locate;
pub mod project;
pub mod reference;
#[cfg(feature = "cli")]
pub mod run;
pub mod schema;
pub mod templates;
pub mod unpack;
