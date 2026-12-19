//! Delilas Challenge - apply the Muscle Dome enrollment mod to a disc.
//!
//! Two coordinated halves ship together (the koin1 warp is meaningless without
//! the arena course it warps into, and vice-versa):
//!
//! - [`inject_delilas_dome`] - the code-injection half: a 2-round dome
//!   *course* (Che & Lu double-team, then Gi) installed into the arena overlay
//!   (PROT 0977), a `SCUS_942.54` routine cave + stream-map hook, and the two
//!   slim-clone archive slots the double-team round streams (see
//!   [`legaia_delilas_challenge::dome`]).
//! - the koin1 half: a fourth "who will enter" enrollment option that warps
//!   into the arena requesting that course (see [`legaia_delilas_challenge::enrollment`]).

use super::*;

use legaia_actor_formats::monster_archive;
use legaia_scene_formats::scene_asset_table::encode_size_word;

use legaia_delilas_challenge::dome::{
    ARENA_BASE_VA, ARENA_OVERLAY_PROT_INDEX, BATTLE_OVERLAY_PROT_INDEX, CLONE_IDS,
    DELILAS_PAIR_IDS, DomeInjection, ROUTINE_VA, SEED_HOOK_VA,
};
use legaia_delilas_challenge::enrollment::DelilasSites;

/// Outcome of a Delilas Challenge application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelilasChallengeReport {
    /// PROT entry index of the `koin1` scene bundle that was edited.
    pub entry_idx: usize,
    /// Bytes the decompressed MAN grew by (`0` when already applied).
    pub grown_bytes: usize,
    /// Recompressed stream length.
    pub compressed_len: usize,
    /// Footprint the stream had to fit within.
    pub compressed_budget: usize,
    /// Whether the arena dome course was injected (`false` = already present).
    pub dome_injected: bool,
    /// Whether the MAN was rewritten (`false` = the challenge was already
    /// present, a successful no-op).
    pub changed: bool,
}

/// Build the two slim-clone archive slots for the double-team round: Che
/// (163) and Lu (164) minus their generic-AI castable spell entries -
/// except each sibling's probe-traced special-move choreography entries
/// (`delilas_dome::slim_policy`) - encoded as slots for [`CLONE_IDS`]
/// (190/191). The originals are read from - and never written back to -
/// the user's own disc; see `legaia_actor_formats::monster_archive::slim_castables`
/// for what is dropped and why the fight cannot tell.
fn build_clone_slots(patcher: &DiscPatcher) -> Result<[(u16, Vec<u8>); 2]> {
    let mut out: Vec<(u16, Vec<u8>)> = Vec::with_capacity(2);
    for (&src, &dst) in DELILAS_PAIR_IDS.iter().zip(CLONE_IDS.iter()) {
        let slot = patcher
            .monster_slot(src)
            .with_context(|| format!("read monster slot {src}"))?;
        let size = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
        let block = psx_lzs::decompress(&slot[4..], size)
            .with_context(|| format!("decode monster block {src}"))?;
        let (protected, extra_drop) = legaia_delilas_challenge::dome::slim_policy(src);
        let slim = monster_archive::slim_castables(&block, protected, extra_drop)
            .with_context(|| format!("slim monster block {src}"))?;
        let encoded = monster_archive::encode_slot(&slim.bytes)
            .with_context(|| format!("encode slim clone slot {dst}"))?;
        out.push((dst, encoded));
    }
    Ok(out.try_into().expect("exactly two clone slots"))
}

/// Inject the **Delilas dome course** (the code-hook half): a 2-round Muscle
/// Dome course - Che & Lu together, then Gi - installed into the arena
/// overlay (PROT 0977), a `SCUS_942.54` routine cave + stream-map hook, and
/// the two slim-clone archive slots the double-team round streams. See
/// [`legaia_delilas_challenge::dome`] for the byte-level design.
///
/// Idempotent: if the seed hook is already the injected `j ROUTINE_VA`, the
/// course is present and this is a no-op returning `false`. Fails (without
/// touching the disc) if the build isn't the recognized US layout.
pub fn inject_delilas_dome(patcher: &mut DiscPatcher) -> Result<bool> {
    let scus = patcher
        .read_named_file(SCUS_NAME)
        .context("read SCUS_942.54 for delilas-dome injection")?;
    let overlay = patcher
        .read_entry(ARENA_OVERLAY_PROT_INDEX)
        .context("read arena overlay (0977) for delilas-dome injection")?;
    let battle = patcher
        .read_entry(BATTLE_OVERLAY_PROT_INDEX)
        .context("read battle-action overlay (0898) for delilas-dome injection")?;

    // Idempotency: once applied, the seed hook is our `j ROUTINE_VA`. An
    // already-patched disc may still carry an older cave routine (the one
    // without the stale-course-flag guard); refresh it in place when so.
    let seed_off = (SEED_HOOK_VA - ARENA_BASE_VA) as usize;
    let cur = overlay
        .get(seed_off..seed_off + 4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()));
    if cur == Some(legaia_code_hooks::mips::j(ROUTINE_VA)) {
        let mut refreshed = false;
        if let Some(w) = legaia_delilas_challenge::dome::plan_routine_refresh(&scus)? {
            patcher
                .patch_named_file(SCUS_NAME, w.off as u64, &w.bytes)
                .context("refresh delilas-dome seed routine")?;
            refreshed = true;
        }
        // Older builds seated Che in seat 0, where Lu's Plasma Strike stores
        // through the seat-3 record's `+0x80` word.
        if let Some(writes) = legaia_delilas_challenge::dome::plan_roster_refresh(&scus)? {
            for w in &writes {
                patcher
                    .patch_named_file(SCUS_NAME, w.off as u64, &w.bytes)
                    .context("refresh delilas-dome round-0 seats")?;
            }
            refreshed = true;
        }
        // Older builds hooked the intermission's score read one word late,
        // which paid a roster pointer into the coin tally.
        if let Some(plan) = DomeInjection::plan_display_refresh(&scus, &overlay)? {
            for w in &plan.scus {
                patcher
                    .patch_named_file(SCUS_NAME, w.off as u64, &w.bytes)
                    .context("refresh delilas-dome display override")?;
            }
            for w in &plan.overlay {
                patcher
                    .patch_prot_entry(ARENA_OVERLAY_PROT_INDEX, w.off as u64, &w.bytes)
                    .context("move delilas-dome display hook")?;
            }
            refreshed = true;
        }
        return Ok(refreshed);
    }

    // Plan everything before writing anything: the code plan validates every
    // hook fingerprint, and the clone slots must build from the disc's own
    // archive (they are read from the pristine 163/164 slots).
    let plan = DomeInjection::plan(&scus, &overlay, &battle)?;
    let clones = build_clone_slots(patcher)?;

    // Slim-clone archive slots first (data the hooks will stream), then the
    // SCUS-cave writes + stream hook, then the arena overlay detours.
    for (dst, slot) in &clones {
        patcher
            .patch_monster_slot(*dst, slot)
            .with_context(|| format!("write slim clone slot {dst}"))?;
    }
    for w in &plan.scus {
        patcher
            .patch_named_file(SCUS_NAME, w.off as u64, &w.bytes)
            .with_context(|| format!("write delilas-dome SCUS write at {:#x}", w.off))?;
    }
    for w in &plan.overlay {
        patcher
            .patch_prot_entry(ARENA_OVERLAY_PROT_INDEX, w.off as u64, &w.bytes)
            .with_context(|| format!("write delilas-dome overlay hook at {:#x}", w.off))?;
    }
    for w in &plan.battle {
        patcher
            .patch_prot_entry(BATTLE_OVERLAY_PROT_INDEX, w.off as u64, &w.bytes)
            .with_context(|| format!("write delilas-dome magic-reject mask at {:#x}", w.off))?;
    }
    Ok(true)
}

/// Install the **custom item set alone** (see [`legaia_delilas_challenge::custom_items`]): the
/// three item records + effect machinery in `SCUS_942.54` and the
/// battle-overlay conversion + MP-skip hooks - no reward grant and no arena
/// writes. This is the standalone shape (usable without the Delilas
/// Challenge; the randomizer's random drop / chest / steal pools are how a
/// player obtains the items). Idempotent on the applier jump-table word; an
/// image an older patcher made, with Fury Bloom on Vahn Fist's id, has it moved
/// ([`legaia_delilas_challenge::custom_items::plan_fury_move`]).
pub fn inject_custom_item_set(patcher: &mut DiscPatcher) -> Result<bool> {
    use legaia_delilas_challenge::custom_items::{
        APPLY_JT_VA, CustomItemsInjection, ELIXIR_ARM_VA, ELIXIR_CLASS, plan_fury_move,
    };
    let scus = patcher
        .read_named_file(SCUS_NAME)
        .context("read SCUS_942.54 for custom-items injection")?;
    let jt_off = legaia_game_tables::item_names::file_offset_for_va(
        &scus,
        APPLY_JT_VA + ELIXIR_CLASS as u32 * 4,
    )
    .context("resolve applier jump-table offset")?;
    let cur = scus
        .get(jt_off..jt_off + 4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()));
    if cur == Some(ELIXIR_ARM_VA) {
        let moves = plan_fury_move(&scus)?;
        for w in &moves {
            patcher
                .patch_named_file(SCUS_NAME, w.off as u64, &w.bytes)
                .with_context(|| format!("move Fury Bloom at {:#x}", w.off))?;
        }
        return Ok(!moves.is_empty());
    }
    let battle = patcher
        .read_entry(BATTLE_OVERLAY_PROT_INDEX)
        .context("read battle-action overlay (0898) for custom-items injection")?;
    let plan = CustomItemsInjection::plan_item_set(&scus, &battle)?;
    for w in &plan.scus {
        patcher
            .patch_named_file(SCUS_NAME, w.off as u64, &w.bytes)
            .with_context(|| format!("write custom-items SCUS write at {:#x}", w.off))?;
    }
    for w in &plan.battle {
        patcher
            .patch_prot_entry(BATTLE_OVERLAY_PROT_INDEX, w.off as u64, &w.bytes)
            .with_context(|| format!("write custom-items battle hook at {:#x}", w.off))?;
    }
    Ok(true)
}

/// Install the course-3 reward grant handing out one of each `items` id -
/// the arena-settle hook plus the grant cave
/// ([`legaia_delilas_challenge::custom_items::plan_grant`]). Idempotent on the arena hook word,
/// so whichever grant variant lands first wins a re-run.
fn inject_reward_grant(patcher: &mut DiscPatcher, items: &[u8]) -> Result<bool> {
    use legaia_delilas_challenge::custom_items::{GRANT_HOOK_VA, GRANT_VA, plan_grant};
    let overlay = patcher
        .read_entry(ARENA_OVERLAY_PROT_INDEX)
        .context("read arena overlay (0977) for reward-grant injection")?;
    let hook_off = (GRANT_HOOK_VA - ARENA_BASE_VA) as usize;
    let cur = overlay
        .get(hook_off..hook_off + 4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()));
    if cur == Some(legaia_code_hooks::mips::j(GRANT_VA)) {
        return Ok(false);
    }
    let scus = patcher
        .read_named_file(SCUS_NAME)
        .context("read SCUS_942.54 for reward-grant injection")?;
    let plan = plan_grant(&scus, &overlay, items)?;
    for w in &plan.scus {
        patcher
            .patch_named_file(SCUS_NAME, w.off as u64, &w.bytes)
            .with_context(|| format!("write reward-grant SCUS write at {:#x}", w.off))?;
    }
    for w in &plan.overlay {
        patcher
            .patch_prot_entry(ARENA_OVERLAY_PROT_INDEX, w.off as u64, &w.bytes)
            .with_context(|| format!("write reward-grant hook at {:#x}", w.off))?;
    }
    Ok(true)
}

/// Install the full custom-item reward set: the item set
/// ([`inject_custom_item_set`]) plus the arena-settle grant that hands all
/// three out on a winning course-3 settle. Each half is independently
/// idempotent, so this also completes a partially-applied image (e.g. the
/// item set landed standalone and the Delilas Challenge came later).
pub fn inject_custom_items(patcher: &mut DiscPatcher) -> Result<bool> {
    let set = inject_custom_item_set(patcher)?;
    let grant = inject_reward_grant(
        patcher,
        legaia_delilas_challenge::custom_items::CUSTOM_ITEM_IDS,
    )?;
    Ok(set || grant)
}

/// Install the **Honey fallback** reward - the grant used when the Delilas
/// Challenge ships without the custom items: the same arena-settle grant
/// hook and SCUS cave, but a winning course-3 settle awards one retail
/// Honey alongside the 5000 coins. Idempotent on the arena hook word (which
/// is also why it no-ops when the full custom-item grant is already
/// installed - the hook is shared).
pub fn inject_honey_reward(patcher: &mut DiscPatcher) -> Result<bool> {
    inject_reward_grant(
        patcher,
        &[legaia_delilas_challenge::custom_items::HONEY_ITEM_ID],
    )
}

/// Install the **Delilas Challenge** on the Muscle Dome enrollment menu: a
/// fourth "who will enter" option that warps into the arena and runs the new
/// Delilas dome course (Che & Lu together, then Gi), gated on the Koru death event (story
/// flag `0x378` - the `nilboa2` switch). Losing a dome round returns to the
/// venue (no game over) by the dome's own design.
///
/// Installs both halves: the arena dome course ([`inject_delilas_dome`]) and
/// the koin1 menu + warp (a script edit inside the `koin1` scene bundle; see
/// [`legaia_delilas_challenge::enrollment`]). The koin1 MAN is built (and validated)
/// before either half is written, so an unbuildable edit aborts without
/// touching the disc.
///
/// `custom_items` selects the full-clear reward: `true` installs the three
/// custom items ([`inject_custom_items`] - Nature's Elixir / Ra-Seru Tear /
/// Fury Bloom), `false` the Honey fallback ([`inject_honey_reward`]).
pub fn apply_delilas_challenge(
    patcher: &mut DiscPatcher,
    custom_items: bool,
) -> Result<DelilasChallengeReport> {
    // Resolve the koin1 block through CDNAME (raw #define numbers are raw-TOC
    // indices; extraction = raw - 2) and locate the enrollment script inside
    // it - the same resolution shape `apply_starting_bag` uses for town01.
    let cdname = patcher
        .cdname()
        .context("read CDNAME.TXT for the Muscle Dome scene")?;
    let (raw_start, raw_end) = legaia_prot::cdname::block_range_for_name(&cdname, "koin1")
        .context("CDNAME.TXT has no koin1 block")?;
    let ext_start =
        (raw_start as i64 - legaia_prot::cdname::RAW_TOC_INDEX_OFFSET as i64).max(0) as usize;
    let ext_end =
        (raw_end as i64 - legaia_prot::cdname::RAW_TOC_INDEX_OFFSET as i64).max(0) as usize;

    let mut located = None;
    for ext in ext_start..ext_end.min(patcher.entry_count()) {
        let entry = patcher
            .read_entry(ext)
            .with_context(|| format!("read PROT entry {ext}"))?;
        if let Some(sites) = DelilasSites::locate(&entry, ext) {
            located = Some(sites);
            break;
        }
    }
    let Some(sites) = located else {
        anyhow::bail!("koin1 block carries no Muscle Dome enrollment script");
    };
    let entry_idx = sites.entry_idx;

    if sites.already_applied {
        // The menu is already present; ensure the arena course is too (a
        // re-run over a partially-applied image - which also refreshes an
        // older resident seed routine in place), then report. `changed`
        // reflects whether any bytes were actually rewritten.
        let dome_injected = inject_delilas_dome(patcher)?;
        if custom_items {
            inject_custom_items(patcher)?;
        } else {
            inject_honey_reward(patcher)?;
        }
        return Ok(DelilasChallengeReport {
            entry_idx,
            grown_bytes: 0,
            compressed_len: 0,
            compressed_budget: sites.compressed_budget,
            dome_injected,
            changed: dome_injected,
        });
    }

    // Build (and validate) the grown koin1 MAN first, then recompress under the
    // descriptor boundary (greedy, then the optimal packer - the koin1 MAN is
    // sector-aligned with zero slack, and only the optimal packer fits the
    // grown script back in). Nothing is written if either step fails. The
    // award-ceremony narration announces the actual full-clear reward, so
    // the item list follows the reward toggle.
    let rewards: &[&str] = if custom_items {
        &legaia_delilas_challenge::custom_items::REWARD_ANNOUNCE_NAMES
    } else {
        &[legaia_delilas_challenge::custom_items::HONEY_ANNOUNCE_NAME]
    };
    let (new_man, grown) = sites
        .build(rewards)
        .map_err(|e| anyhow::anyhow!("delilas-challenge build: {e}"))?;
    let Some(stream) = legaia_disc_patch::compress_within(&new_man, sites.compressed_budget) else {
        anyhow::bail!(
            "recompressed koin1 MAN overflows its {}-byte footprint",
            sites.compressed_budget
        );
    };

    // Arena course first (the warp target), then the reward set (custom
    // items or the Honey fallback), then the koin1 menu + warp.
    let dome_injected = inject_delilas_dome(patcher)?;
    if custom_items {
        inject_custom_items(patcher)?;
    } else {
        inject_honey_reward(patcher)?;
    }

    patcher
        .patch_prot_entry(
            entry_idx,
            sites.man_descriptor_off as u64,
            &encode_size_word(0x03, new_man.len() as u32).to_le_bytes(),
        )
        .context("write koin1 MAN size word")?;
    patcher
        .patch_prot_entry(entry_idx, sites.man_offset as u64, &stream)
        .context("write koin1 MAN stream")?;

    Ok(DelilasChallengeReport {
        entry_idx,
        grown_bytes: grown,
        compressed_len: stream.len(),
        compressed_budget: sites.compressed_budget,
        dome_injected,
        changed: true,
    })
}
