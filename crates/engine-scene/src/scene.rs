//! Scene-loading shell: PROT-resident asset indexing + per-CDNAME-block
//! bundle resolution + BGM lookup that mirrors the runtime field-VM
//! `0x35` opcode chain in [`docs/subsystems/script-vm.md`].
//!
//! Built on top of `legaia-prot` (TOC walker + CDNAME map) and the asset
//! categorizer (`legaia-disc-audit::categorize`). Engines call:
//!
//! 1. [`ProtIndex::open_extracted`] once at startup.
//! 2. [`Scene::load`] when the scene name changes (resolves the CDNAME block
//!    and lazy-classifies every entry).
//! 3. [`Scene::find_bgm`] to resolve a BGM ID inside the active scene to a
//!    PROT entry (the BGM is the SEQ-shaped streaming container).
//!
//! See [`docs/subsystems/asset-loader.md`] for the per-mode layout the
//! retail engine uses.
//!
//! No Sony bytes - this is plumbing over the format crates.
//!
//! The scene *host* that ticks a loaded scene against a `World` is
//! `legaia_engine_scene_host::scene_host`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use legaia_disc_audit::categorize::{Class, classify_class};
use legaia_prot::Region;
use legaia_prot::archive::{Archive, Entry};
use legaia_prot::cdname;

mod cutscene;
mod effect_textures;
mod prot_index;
mod resolvers;
mod scene_ty;
mod title_vram;

pub use cutscene::*;
pub use effect_textures::*;
pub use prot_index::*;
pub use resolvers::*;
pub use scene_ty::*;
pub use title_vram::*;

#[cfg(test)]
mod tests;
