//! The native host's file-system policy: a session over the cpal output,
//! opened from an extracted tree or a disc image on disk, with the CD-XA
//! banks read off that image.
//!
//! Everything else in this crate is host-neutral and builds for `wasm32`;
//! this module is compiled for native targets only. The browser host builds
//! its session with [`BootSession::from_host`] over bytes it already holds
//! and stages the same banks through [`crate::xa_banks`].

use std::path::Path;

use anyhow::{Context, Result};
use legaia_engine_audio::{AudioOut, AudioSink};
use legaia_engine_scene_host::scene_host::SceneHost;

use crate::audio_director::AudioDirector;
use crate::session::{BootConfig, BootSession};

mod xa_disc;

pub use xa_disc::{
    XaDiscSource, read_arts_shout_bank, read_arts_shout_bank_with, read_battle_xa_clip_bank,
    read_battle_xa_clip_bank_with, read_xa_channel_span,
};

/// The session over the native cpal output.
pub type NativeSession = BootSession<AudioOut>;

/// The audio director over the native cpal output.
pub type NativeAudioDirector = AudioDirector<AudioOut>;

/// Source of PROT.DAT + CDNAME.TXT bytes for a [`BootSession::open*`]
/// call. Internal - public construction is via the typed entry points
/// [`BootSession::open`] and [`BootSession::open_disc`].
enum SceneSource<'a> {
    Extracted(&'a Path),
    Disc(&'a Path),
    /// A disc image whose boot files a pack's `party.toml` rewrites in
    /// memory first.
    PartyDisc(
        &'a Path,
        &'a legaia_expansion_format::party::PartySection,
        Option<&'a Path>,
    ),
}

impl SceneSource<'_> {
    /// The disc image on the file system, when the source is one.
    fn disc_path(&self) -> Option<&Path> {
        match self {
            SceneSource::Disc(p) | SceneSource::PartyDisc(p, _, _) => Some(p),
            SceneSource::Extracted(_) => None,
        }
    }
}

/// The native constructors: a session over the cpal output.
impl BootSession<AudioOut> {
    /// Open an extracted disc tree and load the configured scene. Errors if
    /// the directory isn't an extracted PROT or the scene name isn't in
    /// CDNAME.TXT.
    pub fn open(extracted_root: &Path, cfg: &BootConfig) -> Result<Self> {
        Self::open_with_source(SceneSource::Extracted(extracted_root), cfg, || {
            Ok(AudioOut::new_or_wait())
        })
    }

    /// Open the engine straight from a `.bin` disc image. The disc is walked
    /// once to extract `PROT.DAT` and `CDNAME.TXT`; no on-disk extraction
    /// step is required.
    pub fn open_disc(disc_bin: &Path, cfg: &BootConfig) -> Result<Self> {
        Self::open_with_source(SceneSource::Disc(disc_bin), cfg, || {
            Ok(AudioOut::new_or_wait())
        })
    }

    /// [`Self::open`] over a device-less output ([`AudioOut::detached`]) when
    /// `cfg.enable_audio` is set - the headless drivers that measure what the
    /// director does (the audio state sweep) without a sound device.
    pub fn open_extracted_detached_audio(extracted_root: &Path, cfg: &BootConfig) -> Result<Self> {
        Self::open_with_source(SceneSource::Extracted(extracted_root), cfg, || {
            Ok(AudioOut::detached(legaia_engine_audio::SPU_INTERNAL_RATE))
        })
    }

    /// [`Self::open_disc`] over a device-less output
    /// ([`AudioOut::detached`]) when `cfg.enable_audio` is set: the director
    /// stages and routes as it does over a device, and nothing is heard.
    pub fn open_disc_detached_audio(disc_bin: &Path, cfg: &BootConfig) -> Result<Self> {
        Self::open_with_source(SceneSource::Disc(disc_bin), cfg, || {
            Ok(AudioOut::detached(legaia_engine_audio::SPU_INTERNAL_RATE))
        })
    }

    /// [`Self::open_disc`] with a pack's `party.toml` applied to the boot
    /// files ([`crate::party_override`]); an inactive section is a plain
    /// [`Self::open_disc`]. `detached` opens the device-less output; `cache`
    /// is the [`crate::party_override::PartyCache`] root, `None` to run the
    /// pass every time.
    pub fn open_disc_with_party(
        disc_bin: &Path,
        cfg: &BootConfig,
        party: &legaia_expansion_format::party::PartySection,
        detached: bool,
        cache: Option<&Path>,
    ) -> Result<Self> {
        let open = move || {
            Ok(if detached {
                AudioOut::detached(legaia_engine_audio::SPU_INTERNAL_RATE)
            } else {
                AudioOut::new_or_wait()
            })
        };
        if !party.is_active() {
            return Self::open_with_source(SceneSource::Disc(disc_bin), cfg, open);
        }
        Self::open_with_source(SceneSource::PartyDisc(disc_bin, party, cache), cfg, open)
    }
}

impl<S: AudioSink> BootSession<S> {
    /// `open_audio` opens the host's output; it runs only when
    /// `cfg.enable_audio` is set.
    fn open_with_source(
        source: SceneSource<'_>,
        cfg: &BootConfig,
        open_audio: impl FnOnce() -> Result<S>,
    ) -> Result<Self> {
        // A party boot replaces both (feature `party-override`).
        #[cfg_attr(not(feature = "party-override"), allow(unused_mut))]
        let mut scus = read_scus(&source);
        #[cfg_attr(not(feature = "party-override"), allow(unused_mut))]
        let mut xa_overlay: Option<crate::party_override::XaOverlay> = None;
        let host = match source {
            SceneSource::Extracted(root) => SceneHost::open_extracted(root)
                .with_context(|| format!("open extracted dir {}", root.display()))?,
            SceneSource::Disc(path) => SceneHost::open_disc(path)
                .with_context(|| format!("open disc image {}", path.display()))?,
            #[cfg(not(feature = "party-override"))]
            SceneSource::PartyDisc(path, party, cache) => {
                let _ = cache;
                anyhow::bail!(
                    "party.toml ({}) over {}: this build has no party pass (feature `party-override`)",
                    party.summary().map(|s| s.line).unwrap_or_default(),
                    path.display()
                )
            }
            #[cfg(feature = "party-override")]
            SceneSource::PartyDisc(path, party, cache) => {
                let t = std::time::Instant::now();
                let (boot, cached) = match cache {
                    Some(root) => crate::party_override::PartyCache {
                        root: root.to_path_buf(),
                    }
                    .get_or_apply_path(path, party)?,
                    None => {
                        let image = std::fs::read(path)
                            .with_context(|| format!("read disc image {}", path.display()))?;
                        (
                            crate::party_override::apply_party_image(image, party)?,
                            false,
                        )
                    }
                };
                log::info!(
                    "party.toml: {} in {} ms ({} XA file(s) rewritten)",
                    if cached { "cached pass" } else { "pass" },
                    t.elapsed().as_millis(),
                    boot.xa.files.len()
                );
                for n in &boot.notes {
                    log::info!("party.toml: {n}");
                }
                scus = Some(boot.scus);
                xa_overlay = Some(boot.xa);
                SceneHost::from_prot_bytes(boot.prot, boot.cdname.as_deref())?
            }
        };
        #[allow(unused_mut)]
        let mut session = Self::from_host(host, scus.as_deref(), cfg, open_audio)?;
        // A party boot stages its shouts against its own (rewritten) executable.
        let scus_for_xa = xa_overlay.as_ref().and(scus);
        apply_env_world_toggles(&mut session.host.world.toggles);
        // Demux + decode the arts-voice shout banks (XA2/XA4/XA6) and the
        // SCUS cue tables. Disc-image boots only (channel demux needs the
        // raw CD-XA subheaders). Best-effort - an absent bank leaves arts
        // silent.
        if let (Some(path), Some(director)) = (source.disc_path(), session.bgm.as_mut()) {
            let shouts = match scus_for_xa.as_deref() {
                Some(exe) => xa_disc::read_arts_shout_bank_with(path, exe, xa_overlay.as_ref()),
                None => read_arts_shout_bank(path),
            };
            match shouts {
                Some(bank) => director.set_shout_bank(bank),
                None => log::warn!("arts-voice shout bank not staged"),
            }
            // The battle's one-shot clips (`XA27` stings, `XA30` grunts) -
            // the melee kernel's two sound sites.
            match xa_disc::read_battle_xa_clip_bank_with(path, xa_overlay.as_ref()) {
                Some(bank) => director.set_xa_clip_bank(bank),
                None => log::warn!("battle CD-XA clip bank not staged"),
            }
            // The cast voices (fifteen files) are not decoded here: the
            // director stages one channel span from the disc the first time
            // a cast names it.
            let n = director.set_xa_lazy_source_with(path, xa_overlay.as_ref());
            if n == 0 {
                log::warn!("no XA<n>.XA files resolved; cast voices stay silent");
            }
        }
        Ok(session)
    }
}

/// `LEGAIA_BATTLE_FRAME_CADENCE`: `Some(true)` set and not `0`,
/// `Some(false)` set to `0`, `None` unset.
pub fn env_battle_frame_cadence() -> Option<bool> {
    battle_frame_cadence_switch(std::env::var_os("LEGAIA_BATTLE_FRAME_CADENCE").as_deref())
}

/// The value of a `LEGAIA_BATTLE_FRAME_CADENCE` switch: on unless it reads
/// `0`, no opinion when unset.
pub fn battle_frame_cadence_switch(v: Option<&std::ffi::OsStr>) -> Option<bool> {
    v.map(|v| v != "0")
}

/// Whether a native session's battles run on retail's battle-frame cadence:
/// `LEGAIA_BATTLE_FRAME_CADENCE` when set, the engine's single default
/// ([`legaia_engine_core::world::DEFAULT_BATTLE_SM_FRAME_CADENCE`]) otherwise.
/// The retail comparison reads it to know which clock its replays run on.
pub fn battle_frame_cadence_on() -> bool {
    env_battle_frame_cadence().unwrap_or(legaia_engine_core::world::DEFAULT_BATTLE_SM_FRAME_CADENCE)
}

/// `LEGAIA_FIELD_CD_TIMING`: which machine's CD response time a voiced
/// field frame reads (`WorldToggles::field_cd_timing`) - `pcsx-redux`,
/// `console` or `mednafen`, no opinion when unset or anything else.
pub fn env_field_cd_timing() -> Option<legaia_engine_core::world::CdTiming> {
    match std::env::var("LEGAIA_FIELD_CD_TIMING")
        .as_deref()
        .map(str::trim)
    {
        Ok("console") => Some(legaia_engine_core::world::CdTiming::Console),
        Ok("pcsx-redux") => Some(legaia_engine_core::world::CdTiming::PcsxRedux),
        Ok("mednafen") => Some(legaia_engine_core::world::CdTiming::Mednafen),
        _ => None,
    }
}

/// `LEGAIA_BATTLE_CD_TIMING`: which machine's CD response time a voiced
/// battle frame reads (`WorldToggles::battle_cd_timing`) - `pcsx-redux`,
/// `console` or `mednafen`, no opinion when unset or anything else.
pub fn env_battle_cd_timing() -> Option<legaia_engine_core::world::CdTiming> {
    match std::env::var("LEGAIA_BATTLE_CD_TIMING")
        .as_deref()
        .map(str::trim)
    {
        Ok("console") => Some(legaia_engine_core::world::CdTiming::Console),
        Ok("pcsx-redux") => Some(legaia_engine_core::world::CdTiming::PcsxRedux),
        Ok("mednafen") => Some(legaia_engine_core::world::CdTiming::Mednafen),
        _ => None,
    }
}

/// The CD timing a native player's session runs on, field and battle:
/// [`legaia_engine_core::world::play_cd_timing`], a console's both, with
/// `LEGAIA_FIELD_CD_TIMING` / `LEGAIA_BATTLE_CD_TIMING` over each. A
/// comparison child sets both to `pcsx-redux`, the recordings' timing. Seat
/// it with `PlayCdTiming::apply`.
pub fn play_cd_timing() -> legaia_engine_core::world::PlayCdTiming {
    let base = legaia_engine_core::world::play_cd_timing();
    legaia_engine_core::world::PlayCdTiming {
        field: env_field_cd_timing().unwrap_or(base.field),
        battle: env_battle_cd_timing().unwrap_or(base.battle),
    }
}

/// An on/off environment switch: on when set to anything but `0` (the
/// docs' `=1`), off when unset or `0`. These used to raise on any value, so
/// `LEGAIA_SMART_MONSTERS=0` turned the switch on.
pub fn env_switch(v: Option<&std::ffi::OsStr>) -> bool {
    v.is_some_and(|v| v != "0")
}

/// `LEGAIA_ARTS_SAVED_LIST`: [`env_switch`].
pub fn env_arts_saved_list() -> bool {
    env_switch(std::env::var_os("LEGAIA_ARTS_SAVED_LIST").as_deref())
}

/// `LEGAIA_SMART_MONSTERS`: [`env_switch`].
pub fn env_smart_monsters() -> bool {
    env_switch(std::env::var_os("LEGAIA_SMART_MONSTERS").as_deref())
}

/// `LEGAIA_WORLD_MAP_MARKERS`: [`env_switch`].
pub fn env_world_map_markers() -> bool {
    env_switch(std::env::var_os("LEGAIA_WORLD_MAP_MARKERS").as_deref())
}

/// Apply the gameplay switches a native session takes from the process
/// environment. The engine itself reads no environment for a gameplay
/// switch (a `wasm32` build has none, so a switch read there could never be
/// thrown in the browser); this is the native host's half, and the play
/// page's twins are `set_battle_frame_cadence` / `set_arts_saved_list` /
/// `set_smart_monsters` / `set_world_map_markers`, applied together by its
/// `apply_page_toggles`.
/// Every native session open applies it, so a corpus run's child processes
/// inherit the switch. An unset variable leaves the toggle as the world
/// built it; `LEGAIA_BATTLE_FRAME_CADENCE` sets the cadence either way
/// (`0` lowers it), `LEGAIA_ARTS_SAVED_LIST`, `LEGAIA_SMART_MONSTERS` and
/// `LEGAIA_WORLD_MAP_MARKERS` only raise theirs.
pub fn apply_env_world_toggles(toggles: &mut legaia_engine_core::world::WorldToggles) {
    if let Some(on) = env_battle_frame_cadence() {
        toggles.battle_sm_frame_cadence = on;
    }
    // The opening's `rand()` order (`WorldToggles::battle_opening_rand_order`).
    if std::env::var("LEGAIA_BATTLE_OPENING_RAND_ORDER").is_ok_and(|v| v.trim() == "0") {
        toggles.battle_opening_rand_order = false;
    }
    // The field's battle pre-stage (`WorldToggles::field_battle_prestage`).
    if std::env::var("LEGAIA_FIELD_BATTLE_PRESTAGE").is_ok_and(|v| v.trim() == "0") {
        toggles.field_battle_prestage = false;
    }
    // The idle commit's keyframe-0 draw
    // (`WorldToggles::battle_idle_commit_first_keyframe`).
    if std::env::var("LEGAIA_BATTLE_IDLE_COMMIT_KEYFRAME").is_ok_and(|v| v.trim() == "0") {
        toggles.battle_idle_commit_first_keyframe = false;
    }
    // The turn seed's pass-cadence side-band stage
    // (`WorldToggles::battle_sideband_turn_passes`).
    if let Ok(v) = std::env::var("LEGAIA_BATTLE_SIDEBAND_PASSES") {
        toggles.battle_sideband_turn_passes = v.trim() == "1";
    }
    if std::env::var("LEGAIA_BATTLE_PARTY_STEP").is_ok_and(|v| v.trim() == "0") {
        toggles.battle_party_cost_step = false;
    }
    // Opt-in: price each battle frame's GPU wait off the drawn table
    // (`WorldToggles::battle_gpu_cost_step`).
    if std::env::var("LEGAIA_BATTLE_GPU_COST").is_ok_and(|v| v.trim() == "1") {
        toggles.battle_gpu_cost_step = true;
    }
    // Opt-in: the same `max(cpu, gpu)` over a field frame
    // (`WorldToggles::field_gpu_cost_step`), and mednafen's GPU rules in
    // place of DuckStation's costs for either step
    // (`WorldToggles::gpu_cost_timing`).
    if std::env::var("LEGAIA_FIELD_GPU_COST").is_ok_and(|v| v.trim() == "1") {
        toggles.field_gpu_cost_step = true;
    }
    // The effect walk priced off the census's frame, or off the push's own
    // (`WorldToggles::battle_walker_census_frame`).
    if let Ok(v) = std::env::var("LEGAIA_BATTLE_WALKER_CENSUS_FRAME") {
        toggles.battle_walker_census_frame = v.trim() == "1";
    }
    // A hit's spark burst ahead of the effect-pool walker, or in the tail
    // (`WorldToggles::battle_burst_spawn_order`).
    if let Ok(v) = std::env::var("LEGAIA_BATTLE_BURST_SPAWN_ORDER") {
        toggles.battle_burst_spawn_order = v.trim() == "1";
    }
    // On by default: the R3000's own clock over a census-priced battle frame
    // on a console's or Mednafen's timing
    // (`WorldToggles::battle_console_frame_cost`).
    if std::env::var("LEGAIA_BATTLE_CONSOLE_FRAME_COST").is_ok_and(|v| v.trim() == "0") {
        toggles.battle_console_frame_cost = false;
    }
    // The battle bodies' GPU price on the census's linked packets
    // (`WorldToggles::battle_gpu_census_bodies`).
    if let Ok(v) = std::env::var("LEGAIA_BATTLE_GPU_CENSUS_BODIES") {
        toggles.battle_gpu_census_bodies = v.trim() == "1";
    }
    if std::env::var("LEGAIA_GPU_COST_TIMING").is_ok_and(|v| v.trim() == "mednafen") {
        toggles.gpu_cost_timing = legaia_engine_system::gpu_draw_cost::GpuTiming::Mednafen;
    }
    // Opt-in: price the effect pool on the retail walker's branches
    // (`WorldToggles::battle_effect_walk_cost`).
    if std::env::var("LEGAIA_BATTLE_WALK_COST").is_ok_and(|v| v.trim() == "1") {
        toggles.battle_effect_walk_cost = true;
    }
    // A module line's polled frames over the census's work, in thousandths
    // (`WorldToggles::battle_module_line_ratio_milli`).
    if let Some(r) = std::env::var("LEGAIA_BATTLE_MODULE_LINE_RATIO")
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|r| (1000..=6000).contains(r))
    {
        toggles.battle_module_line_ratio_milli = r;
    }
    // An arts shout's polled frames over the census's work, in thousandths
    // (`WorldToggles::battle_arts_shout_ratio_milli`).
    if let Some(r) = std::env::var("LEGAIA_BATTLE_ARTS_SHOUT_RATIO")
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|r| (1000..=6000).contains(r))
    {
        toggles.battle_arts_shout_ratio_milli = r;
    }
    // The battle frame-cost model's two halves, on by default, either way
    // over it: each frame spans what retail's `VSync` law gives its cost
    // (`WorldToggles::battle_frame_span_law`), and its work is priced off
    // the primitives it links (`WorldToggles::battle_poly_frame_cost`).
    for (var, slot) in [
        (
            "LEGAIA_BATTLE_FRAME_SPAN",
            &mut toggles.battle_frame_span_law,
        ),
        ("LEGAIA_FIELD_FRAME_SPAN", &mut toggles.field_frame_span_law),
        (
            "LEGAIA_BATTLE_POLY_COST",
            &mut toggles.battle_poly_frame_cost,
        ),
        (
            "LEGAIA_BATTLE_SURFACE_COST",
            &mut toggles.battle_surface_frame_cost,
        ),
        (
            "LEGAIA_BATTLE_ME_DECODE",
            &mut toggles.battle_me_decode_cost,
        ),
        (
            "LEGAIA_BATTLE_ARTS_SHOUT_CD",
            &mut toggles.battle_arts_shout_cd,
        ),
        (
            "LEGAIA_BATTLE_POLLED_LEAF",
            &mut toggles.battle_polled_leaf_cost,
        ),
        // The derived per-unit frame cost: the field's
        // (`WorldToggles::derived_frame_cost`, on by default) and the
        // battle's (`WorldToggles::battle_derived_frame_cost`, off).
        ("LEGAIA_DERIVED_FRAME_COST", &mut toggles.derived_frame_cost),
        // The census on the leaves' own cull rules alone
        // (`WorldToggles::battle_census_retail_culls`).
        (
            "LEGAIA_CENSUS_RETAIL_CULLS",
            &mut toggles.battle_census_retail_culls,
        ),
        (
            "LEGAIA_BATTLE_FLOOR_WALK",
            &mut toggles.battle_floor_walk_whole,
        ),
        ("LEGAIA_BATTLE_LEAF_PARTY", &mut toggles.battle_leaf_party),
        (
            "LEGAIA_BATTLE_ARTS_SHOUT_WINDOW",
            &mut toggles.battle_arts_shout_window,
        ),
        (
            "LEGAIA_BATTLE_LEAF_GRID_WALK",
            &mut toggles.battle_leaf_grid_walk,
        ),
        (
            "LEGAIA_BATTLE_LEAF_TRAIL_SWEEP",
            &mut toggles.battle_leaf_trail_sweep,
        ),
        ("LEGAIA_BATTLE_LEAF_WALKER", &mut toggles.battle_leaf_walker),
        (
            "LEGAIA_BATTLE_LEAF_SHATTER",
            &mut toggles.battle_leaf_shatter,
        ),
        ("LEGAIA_BATTLE_LEAF_BANK2", &mut toggles.battle_leaf_bank2),
        (
            "LEGAIA_BATTLE_SUMMON_OWN_COST",
            &mut toggles.battle_summon_own_cost,
        ),
        (
            "LEGAIA_BATTLE_ARM_STEP_FLOOR",
            &mut toggles.battle_arm_step_floor,
        ),
        (
            "LEGAIA_BATTLE_FUNNEL_CLIP_SEEK",
            &mut toggles.battle_funnel_clip_seek,
        ),
        (
            "LEGAIA_BATTLE_CLIP_FRAME_COST",
            &mut toggles.battle_clip_frame_cost,
        ),
        (
            "LEGAIA_BATTLE_CAPTURE_BAND_COST",
            &mut toggles.battle_capture_band_cost,
        ),
        (
            "LEGAIA_BATTLE_SUMMON_BAND_COST",
            &mut toggles.battle_summon_band_cost,
        ),
        (
            "LEGAIA_BATTLE_SUMMON_BAND_CONSOLE",
            &mut toggles.battle_summon_band_console,
        ),
        ("LEGAIA_BATTLE_LEAF_PATHS", &mut toggles.battle_leaf_paths),
        ("LEGAIA_BATTLE_LEAF_HUD", &mut toggles.battle_leaf_hud),
        (
            "LEGAIA_BATTLE_LEAF_PART_WALK",
            &mut toggles.battle_leaf_part_walk,
        ),
        ("LEGAIA_BATTLE_LEAF_BUILDS", &mut toggles.battle_leaf_builds),
        (
            "LEGAIA_BATTLE_ESCAPE_EXIT_TABLE",
            &mut toggles.battle_escape_exit_table,
        ),
        (
            "LEGAIA_BATTLE_LEAF_REGROUNDED",
            &mut toggles.battle_leaf_regrounded,
        ),
        (
            "LEGAIA_BATTLE_FAR_ARM_PARTS",
            &mut toggles.battle_far_arm_parts,
        ),
        (
            "LEGAIA_BATTLE_DERIVED_FRAME_COST",
            &mut toggles.battle_derived_frame_cost,
        ),
        (
            "LEGAIA_BATTLE_GROUNDED_FRAME_COST",
            &mut toggles.battle_grounded_frame_cost,
        ),
        // The side-band slot's sectors in the frames they land in
        // (`WorldToggles::battle_sideband_sector_cost`).
        (
            "LEGAIA_BATTLE_SIDEBAND_SECTOR_COST",
            &mut toggles.battle_sideband_sector_cost,
        ),
        // The score calc of the blanks a battle frame spans
        // (`WorldToggles::battle_score_blank_cost`).
        (
            "LEGAIA_BATTLE_SCORE_BLANK_COST",
            &mut toggles.battle_score_blank_cost,
        ),
        // The score calc of the blank a battle frame opens on
        // (`WorldToggles::battle_score_opening_blank`).
        (
            "LEGAIA_BATTLE_SCORE_OPENING_BLANK",
            &mut toggles.battle_score_opening_blank,
        ),
        // The selector's seek commands on the pass that sends them
        // (`WorldToggles::battle_selector_seek_cost`).
        (
            "LEGAIA_BATTLE_SELECTOR_SEEK_COST",
            &mut toggles.battle_selector_seek_cost,
        ),
        // The apply of a changed audio level
        // (`WorldToggles::battle_level_change_cost`).
        (
            "LEGAIA_BATTLE_LEVEL_CHANGE_COST",
            &mut toggles.battle_level_change_cost,
        ),
        // A summon's drive on PCSX-Redux's own seek times
        // (`WorldToggles::battle_pcsx_cast_drive`).
        (
            "LEGAIA_BATTLE_PCSX_CAST_DRIVE",
            &mut toggles.battle_pcsx_cast_drive,
        ),
        // The console clock's twin as a census frame's whole price
        // (`WorldToggles::battle_console_twin_cost`).
        (
            "LEGAIA_BATTLE_CONSOLE_TWIN",
            &mut toggles.battle_console_twin_cost,
        ),
        // The summon opening's states priced on the census on the console
        // clock (`WorldToggles::battle_summon_opening_census`).
        (
            "LEGAIA_BATTLE_SUMMON_OPENING_CENSUS",
            &mut toggles.battle_summon_opening_census,
        ),
        (
            "LEGAIA_FIELD_COST_PLACED_WALK",
            &mut toggles.field_cost_placed_walk,
        ),
        // A field frame priced off its own draw
        // (`WorldToggles::field_cost_own_draw`).
        (
            "LEGAIA_FIELD_COST_OWN_DRAW",
            &mut toggles.field_cost_own_draw,
        ),
        // The re-price reads the view the camera's tick left
        // (`WorldToggles::field_cost_frame_view`).
        (
            "LEGAIA_FIELD_COST_FRAME_VIEW",
            &mut toggles.field_cost_frame_view,
        ),
        // A field build keeps the last scene's VRAM where it uploads nothing
        // (`WorldToggles::field_vram_carry`).
        ("LEGAIA_FIELD_VRAM_CARRY", &mut toggles.field_vram_carry),
        // Decoration primitives priced by their leaf outcome
        // (`WorldToggles::field_cost_prim_outcomes`).
        (
            "LEGAIA_H_DECO_OUTCOMES",
            &mut toggles.field_cost_prim_outcomes,
        ),
        // Decoration leaves, out-of-box cells and floor-sample scans priced
        // by their own path (`WorldToggles::field_cost_exact_paths`).
        (
            "LEGAIA_FIELD_COST_EXACT_PATHS",
            &mut toggles.field_cost_exact_paths,
        ),
        // A kingdom overworld's ground, sweep and leaf bank priced by path
        // (`WorldToggles::field_cost_overworld_paths`).
        (
            "LEGAIA_FIELD_COST_OVERWORLD_PATHS",
            &mut toggles.field_cost_overworld_paths,
        ),
        // The actor tick passes by what each entry runs
        // (`WorldToggles::field_cost_tick_paths`).
        (
            "LEGAIA_FIELD_COST_TICK_PATHS",
            &mut toggles.field_cost_tick_paths,
        ),
        // The field party HUD's panel in its frame's price
        // (`WorldToggles::field_cost_hud`).
        ("LEGAIA_FIELD_COST_HUD", &mut toggles.field_cost_hud),
        // The dialogue reading box in its frames' price
        // (`WorldToggles::field_cost_box`).
        ("LEGAIA_FIELD_COST_BOX", &mut toggles.field_cost_box),
        // The narration crawl's roller in its frames' price
        // (`WorldToggles::field_cost_crawl`).
        ("LEGAIA_FIELD_COST_CRAWL", &mut toggles.field_cost_crawl),
        // The score's opening-vblank burst holding its frame
        // (`WorldToggles::field_cost_score_opening`).
        (
            "LEGAIA_FIELD_COST_SCORE_OPENING",
            &mut toggles.field_cost_score_opening,
        ),
        // A streaming CD read's sector interrupts in its frames' price
        // (`WorldToggles::field_cost_cd_sectors`).
        (
            "LEGAIA_FIELD_COST_CD_SECTORS",
            &mut toggles.field_cost_cd_sectors,
        ),
        // The score calc's volume / pan changes and bends in their frames'
        // price (`WorldToggles::field_cost_score_events`).
        (
            "LEGAIA_FIELD_COST_SCORE_EVENTS",
            &mut toggles.field_cost_score_events,
        ),
        // Field clones priced as draws of their source's body
        // (`WorldToggles::field_cost_clones`).
        ("LEGAIA_FIELD_COST_CLONES", &mut toggles.field_cost_clones),
        // Shattering placement models priced through the shatter renderer
        // (`WorldToggles::field_cost_shatter`).
        ("LEGAIA_FIELD_COST_SHATTER", &mut toggles.field_cost_shatter),
        // Tinted models priced on the depth-cued leaves
        // (`WorldToggles::field_cost_tint_bank`).
        (
            "LEGAIA_FIELD_COST_TINT_BANK",
            &mut toggles.field_cost_tint_bank,
        ),
        // Placed primitives priced by their leaf outcome
        // (`WorldToggles::field_cost_placed_outcomes`).
        (
            "LEGAIA_FIELD_COST_PLACED_OUTCOMES",
            &mut toggles.field_cost_placed_outcomes,
        ),
        // A model's depth-cued primitives priced by their leaf outcome
        // (`WorldToggles::field_cost_actor_outcomes`).
        (
            "LEGAIA_FIELD_COST_ACTOR_OUTCOMES",
            &mut toggles.field_cost_actor_outcomes,
        ),
        // Model objects priced by the draw's path
        // (`WorldToggles::field_cost_object_paths`).
        (
            "LEGAIA_FIELD_COST_OBJECT_PATHS",
            &mut toggles.field_cost_object_paths,
        ),
        // The field ripple's band emitter priced
        // (`WorldToggles::field_cost_ripple`).
        ("LEGAIA_FIELD_COST_RIPPLE", &mut toggles.field_cost_ripple),
        // The VRAM scrollers priced by whether they fired
        // (`WorldToggles::field_cost_scroll_fire`).
        (
            "LEGAIA_FIELD_COST_SCROLL_FIRE",
            &mut toggles.field_cost_scroll_fire,
        ),
        // The swap poller's stage-6 re-attach priced
        // (`WorldToggles::field_cost_bgm_reattach`).
        (
            "LEGAIA_FIELD_COST_BGM_REATTACH",
            &mut toggles.field_cost_bgm_reattach,
        ),
        // The pager's calls on the game frames
        // (`WorldToggles::pager_frame_phase`).
        ("LEGAIA_PAGER_FRAME_PHASE", &mut toggles.pager_frame_phase),
        // The `4C 61` cross-fades' jobs priced
        // (`WorldToggles::field_cost_clut_fades`).
        (
            "LEGAIA_FIELD_COST_CLUT_FADES",
            &mut toggles.field_cost_clut_fades,
        ),
        // A cross-fade's first frame priced at the stepper's set-up arm
        // (`WorldToggles::field_cost_clut_fade_arm`).
        (
            "LEGAIA_FIELD_COST_CLUT_FADE_ARM",
            &mut toggles.field_cost_clut_fade_arm,
        ),
        // A frame's interrupts by the vblanks it spans
        // (`WorldToggles::field_cost_irq_count`).
        (
            "LEGAIA_FIELD_COST_IRQ_COUNT",
            &mut toggles.field_cost_irq_count,
        ),
        // The vblanks counted from the frame's `VSync` return
        // (`WorldToggles::field_cost_vsync_return`).
        (
            "LEGAIA_FIELD_COST_VSYNC_RETURN",
            &mut toggles.field_cost_vsync_return,
        ),
        // A clip-arm model's quads priced apart
        // (`WorldToggles::field_cost_clip_quads`).
        (
            "LEGAIA_FIELD_COST_CLIP_QUADS",
            &mut toggles.field_cost_clip_quads,
        ),
        // The score's note-ons in the vblanks a frame spans
        // (`WorldToggles::field_cost_score_notes`).
        (
            "LEGAIA_FIELD_COST_SCORE_NOTES",
            &mut toggles.field_cost_score_notes,
        ),
        // The score's volume fade in the vblanks a frame spans
        // (`WorldToggles::field_cost_score_fade`).
        (
            "LEGAIA_FIELD_COST_SCORE_FADE",
            &mut toggles.field_cost_score_fade,
        ),
        // Sprite parts priced by the walk's near reject and sheets
        // (`WorldToggles::field_cost_sprite_near`).
        (
            "LEGAIA_FIELD_COST_SPRITE_NEAR",
            &mut toggles.field_cost_sprite_near,
        ),
        // The scripted-scene programs' part stages seated
        // (`WorldToggles::program_parts`).
        ("LEGAIA_PROGRAM_PARTS", &mut toggles.program_parts),
        // Default-arm parts priced by shape, matrix and leaf bank
        // (`WorldToggles::field_cost_default_arm_paths`).
        (
            "LEGAIA_FIELD_COST_DEFAULT_ARM_PATHS",
            &mut toggles.field_cost_default_arm_paths,
        ),
        // Halted ambient parts freed where the walk reaches them
        // (`WorldToggles::part_teardown_walk`).
        ("LEGAIA_PART_TEARDOWN_WALK", &mut toggles.part_teardown_walk),
        // Sprite parts' ticks priced by their move-VM passes
        // (`WorldToggles::field_cost_sprite_vm`).
        (
            "LEGAIA_FIELD_COST_SPRITE_VM",
            &mut toggles.field_cost_sprite_vm,
        ),
        // Default-arm parts' ticks priced the same way
        // (`WorldToggles::field_cost_default_arm_vm`).
        (
            "LEGAIA_FIELD_COST_DEFAULT_ARM_VM",
            &mut toggles.field_cost_default_arm_vm,
        ),
        // Default-arm column parts priced by the static arm's paths
        // (`WorldToggles::field_cost_static_arm_paths`).
        (
            "LEGAIA_FIELD_COST_STATIC_ARM_PATHS",
            &mut toggles.field_cost_static_arm_paths,
        ),
        // Placed objects priced off their actors' live scale and colour word
        // (`WorldToggles::field_cost_placed_live`).
        (
            "LEGAIA_FIELD_COST_PLACED_LIVE",
            &mut toggles.field_cost_placed_live,
        ),
        // The CLUT-walk actors' list entries
        // (`WorldToggles::field_cost_clut_walk`).
        (
            "LEGAIA_FIELD_COST_CLUT_WALK",
            &mut toggles.field_cost_clut_walk,
        ),
        // Plain parts' ticks by their passes, children charged at the spawn
        // (`WorldToggles::field_cost_plain_part_vm`).
        (
            "LEGAIA_FIELD_COST_PLAIN_PART_VM",
            &mut toggles.field_cost_plain_part_vm,
        ),
        // The option picker's window beside the dialogue box
        // (`WorldToggles::field_cost_picker`).
        ("LEGAIA_FIELD_COST_PICKER", &mut toggles.field_cost_picker),
        // The score's flush priced a voice a keyed tone
        // (`WorldToggles::field_cost_score_flush_voices`).
        (
            "LEGAIA_FIELD_COST_SCORE_FLUSH_VOICES",
            &mut toggles.field_cost_score_flush_voices,
        ),
        // The work outside the passes at its measured figure
        // (`WorldToggles::field_cost_other_measured`).
        (
            "LEGAIA_FIELD_COST_OTHER_MEASURED",
            &mut toggles.field_cost_other_measured,
        ),
        // The passes counted block by block
        // (`WorldToggles::field_cost_counted_paths`).
        (
            "LEGAIA_FIELD_COST_COUNTED_PATHS",
            &mut toggles.field_cost_counted_paths,
        ),
        // The price on the recompiler's clock
        // (`WorldToggles::field_cost_recompiler_core`).
        (
            "LEGAIA_FIELD_COST_RECOMPILER_CORE",
            &mut toggles.field_cost_recompiler_core,
        ),
        // A console's CPU and GPU over a field frame on its timing
        // (`WorldToggles::field_console_frame_cost`).
        (
            "LEGAIA_FIELD_CONSOLE_FRAME_COST",
            &mut toggles.field_console_frame_cost,
        ),
        // A field frame's length counted from the `VSync` return
        // (`WorldToggles::field_cost_wall_from_return`).
        (
            "LEGAIA_FIELD_COST_WALL_FROM_RETURN",
            &mut toggles.field_cost_wall_from_return,
        ),
        // A kingdom overworld's frames priced
        // (`WorldToggles::world_map_frame_cost`).
        (
            "LEGAIA_WORLD_MAP_FRAME_COST",
            &mut toggles.world_map_frame_cost,
        ),
        // The fishing venue's frame step off its frame cost
        // (`WorldToggles::fishing_frame_cost`).
        ("LEGAIA_FISHING_FRAME_COST", &mut toggles.fishing_frame_cost),
    ] {
        match std::env::var(var).as_deref().map(str::trim) {
            Ok("1") => *slot = true,
            Ok("0") => *slot = false,
            _ => {}
        }
    }
    // The field frame step off the frame-cost model
    // (`WorldToggles::field_frame_cost`), either way over the default.
    match std::env::var("LEGAIA_FIELD_FRAME_COST")
        .as_deref()
        .map(str::trim)
    {
        Ok("1") => toggles.field_frame_cost = true,
        Ok("0") => toggles.field_frame_cost = false,
        _ => {}
    }
    // Diagnostic: the polygon cost reads the window's drawn table, not the
    // census (`WorldToggles::battle_poly_window_count`).
    if std::env::var("LEGAIA_BATTLE_POLY_SOURCE").is_ok_and(|v| v.trim() == "window") {
        toggles.battle_poly_window_count = true;
    }
    // Which machine's CD response time the battle frame step reads
    // (`WorldToggles::battle_cd_timing`): `console` opts in to a console's,
    // `pcsx-redux` names the default.
    if let Some(t) = env_battle_cd_timing() {
        toggles.battle_cd_timing = t;
    }
    if let Some(t) = env_field_cd_timing() {
        toggles.field_cd_timing = t;
    }
    if env_arts_saved_list() {
        toggles.arts_saved_list = true;
    }
    // Opt-in, not retail: a monster's single-target attack goes to the
    // lowest-HP living party member instead of a uniform random pick. The
    // RNG stream is unchanged. The page's twin is `set_smart_monsters`.
    if env_smart_monsters() {
        toggles.smarter_monster_targeting = true;
    }
    // The overworld's per-placement entity markers, a port debug overlay
    // (retail draws nothing over a town entrance). The page's twin is
    // `set_world_map_markers`.
    if env_world_map_markers() {
        toggles.overworld_marker_overlay = true;
    }
}

/// Read the raw `SCUS_942.54` bytes from a boot source. Returns `None`
/// (not an error) when the executable isn't reachable.
fn read_scus(source: &SceneSource<'_>) -> Option<Vec<u8>> {
    use legaia_engine_scene::vfs::Vfs;
    match source {
        SceneSource::Extracted(root) => legaia_engine_scene::vfs::DirVfs::new(*root)
            .ok()?
            .read("SCUS_942.54")
            .ok(),
        SceneSource::Disc(path) | SceneSource::PartyDisc(path, _, _) => {
            legaia_engine_scene::vfs::DiscVfs::open(path)
                .ok()?
                .read("SCUS_942.54")
                .ok()
        }
    }
}

#[cfg(test)]
mod cadence_switch_tests {
    use super::battle_frame_cadence_switch;
    use std::ffi::OsStr;

    /// The switch sets the cadence both ways, and its absence defers to the
    /// engine's default.
    #[test]
    fn the_cadence_switch_raises_and_lowers() {
        assert_eq!(battle_frame_cadence_switch(None), None);
        assert_eq!(
            battle_frame_cadence_switch(Some(OsStr::new("0"))),
            Some(false)
        );
        assert_eq!(
            battle_frame_cadence_switch(Some(OsStr::new("1"))),
            Some(true)
        );
        let mut t = legaia_engine_core::world::WorldToggles::new();
        assert_eq!(
            t.battle_sm_frame_cadence,
            legaia_engine_core::world::DEFAULT_BATTLE_SM_FRAME_CADENCE
        );
        t.battle_sm_frame_cadence = true;
        if let Some(on) = battle_frame_cadence_switch(Some(OsStr::new("0"))) {
            t.battle_sm_frame_cadence = on;
        }
        assert!(!t.battle_sm_frame_cadence);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `=1` (or any other value) turns a switch on and `=0` off, as
    /// `LEGAIA_BATTLE_FRAME_CADENCE` already read.
    #[test]
    fn an_env_switch_reads_zero_as_off() {
        use std::ffi::OsStr;
        assert!(!env_switch(None));
        assert!(!env_switch(Some(OsStr::new("0"))));
        assert!(env_switch(Some(OsStr::new("1"))));
        assert!(env_switch(Some(OsStr::new("yes"))));
    }
}
