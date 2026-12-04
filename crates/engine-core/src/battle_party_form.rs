//! A party member's **battle form**: the `World` adapter.
//!
//! The build itself - the player-file assembly, the PROT 1204 fallback, the
//! band pixels and palette, the art bank - is
//! [`legaia_engine_battle::battle_party_form`], which names no `World`.
//! This module is the half that does: it reads each present member's roster
//! slot and equipment off the world, builds every form over the disc index
//! ([`ProtFormDisc`]), and installs the clips, art bank and art records on
//! the actors.
//!
//! Building and installing the forms is the engine's battle-entry duty, not
//! a host's: [`install_party_battle_forms`], run once per fight by
//! `SceneHost::ensure_battle_party_forms` from `SceneHost::tick`, so a
//! headless session fights with the same clips and arts a windowed one does.
//!
//! The native window and the browser play page each once carried the whole
//! build ladder, and the copies had drifted: a missing idle stream fell back
//! to PROT 1204 on the native window and kept the assembled mesh (with no
//! pose source) on the page, and only the native window overlaid the
//! character's battle palette on a fallback mesh. The one copy keeps the
//! native window's choices; the hosts keep only what differs by renderer
//! (the VRAM replay, the GPU mesh upload and the per-frame posing).

use std::sync::Arc;

use legaia_actor_formats::monster_archive::MonsterAnimation;
use legaia_engine_battle::battle_party_form::{
    BattlePartyForms, PartyBattleForm, PartyFormDisc, PartyFormKey, PartyFormMemo,
    PartyFormSources, VramSink, art_character,
};
use legaia_engine_scene::scene::ProtIndex;

/// The engine's disc index as the battle-form build's disc reader.
pub struct ProtFormDisc<'a>(pub &'a ProtIndex);

impl PartyFormDisc for ProtFormDisc<'_> {
    fn entry(&self, prot: u32) -> Result<Arc<Vec<u8>>, String> {
        self.0.entry_bytes(prot).map_err(|e| format!("{e:#}"))
    }
}

/// Build every present member's battle form and install it on its actor -
/// the battle-entry duty every session owes, windowed or headless. The
/// VRAM writes are recorded, not applied; a renderer replays them.
///
/// This is the injection point for a session that holds a [`World`] but no
/// [`legaia_engine_scene_host::scene_host::SceneHost`] (and so no disc index): it calls this itself
/// after [`crate::world::World::enter_battle`]. A world with no disc behind
/// it has no player files to assemble, and its party fights with no clips
/// and no arts.
///
/// [`World`]: crate::world::World
pub fn install_party_battle_forms(
    index: &ProtIndex,
    world: &mut crate::world::World,
) -> BattlePartyForms {
    install_party_battle_forms_memo(index, world, &mut PartyFormMemo::default())
}

/// [`install_party_battle_forms`] over a host's memo of finished builds: a
/// member in the same clothes as a recent fight installs that build, and its
/// VRAM writes replay in the log as the build made them.
pub fn install_party_battle_forms_memo(
    index: &ProtIndex,
    world: &mut crate::world::World,
    memo: &mut PartyFormMemo,
) -> BattlePartyForms {
    let mut out = BattlePartyForms {
        battle_serial: world.battle.entry_serial,
        ..Default::default()
    };
    // The monsters' side-band pages ride the same replayed log: retail
    // streams them on each monster turn, and the module casts sample them.
    crate::battle_sideband_textures::record_monster_sideband_textures(
        index,
        world,
        &mut out.vram_writes,
    );
    let party_count = usize::from(world.party.party_count).min(3);
    if party_count == 0 {
        return out;
    }
    let Some(sources) = memo.sources(&ProtFormDisc(index)) else {
        log::warn!("battle party: PROT 1204 fallback pack unavailable; no battle forms");
        return out;
    };
    for member in 0..party_count {
        let key = party_form_key(world, member);
        if let Some(mut form) = memo.form(&ProtFormDisc(index), &sources, &mut out.vram_writes, key)
        {
            world.install_party_battle_form(&mut form);
            out.forms.push(form);
        }
    }
    out
}

/// What member `member`'s battle form is built from, off the world's roster:
/// the occupying character's roster slot and its equipped item ids (from the
/// canonical roster record; an absent or zeroed record assembles the
/// all-default, unequipped sections).
pub fn party_form_key(world: &crate::world::World, member: usize) -> PartyFormKey {
    let cslot = world.party_roster_slot(member);
    // The record's bytes, with an expansion pack item's borrowed look in a
    // slot it fills (the record's own bytes without a pack).
    let equipped: [u8; 5] = world
        .party
        .roster
        .members
        .get(cslot)
        .map(|_| {
            let s = world.member_look_equipment(cslot);
            [s[0], s[1], s[2], s[3], s[4]]
        })
        .unwrap_or_default();
    PartyFormKey {
        member,
        cslot,
        equipped,
    }
}

/// Build member `member`'s battle form off the world's roster
/// ([`party_form_key`]), through
/// [`legaia_engine_battle::battle_party_form::build_party_battle_form`].
pub fn build_party_battle_form(
    index: &ProtIndex,
    world: &crate::world::World,
    sources: &PartyFormSources,
    vram: &mut impl VramSink,
    member: usize,
) -> Option<PartyBattleForm> {
    let key = party_form_key(world, member);
    legaia_engine_battle::battle_party_form::build_party_battle_form(
        &ProtFormDisc(index),
        sources,
        vram,
        key.member,
        key.cslot,
        &key.equipped,
    )
}

impl crate::world::World {
    /// Install a party member's battle form on its actor: the idle clip,
    /// the action-clip set, the art bank, and the art records the live arts
    /// input tokenizes (a fallback form has none).
    ///
    /// Called by [`install_party_battle_forms`] at battle entry, for every
    /// session; the facial animator's registration
    /// ([`PartyBattleForm::face_tracks`]) stays with the host that owns the
    /// band's live VRAM.
    pub fn install_party_battle_form(&mut self, form: &mut PartyBattleForm) {
        let member = form.member;
        if let Some(anim) = &form.idle
            && let Some(player) = legaia_engine_battle::battle_anim::MonsterAnimPlayer::new(anim)
        {
            self.set_actor_battle_animation(member, player);
        }
        if let Some(clips) = form.action_clips.take() {
            self.set_actor_battle_action_clips(member, clips);
        }
        // The lanes the scan stamped into those clips' heads address this
        // table; a fallback form's is empty.
        self.set_actor_battle_clip_morphs(member, form.clip_morphs.clone());
        // The loader seats the idle at its drawn phase with the fight; the
        // action SM's later idle requests keep it ([`World::seat_battle_setup_idle`]).
        self.seat_battle_setup_idle(member);
        let bank = std::mem::take(&mut form.art_bank);
        if !bank.is_empty() {
            self.set_actor_battle_art_bank(member, bank);
        }
        if let Some(character) = art_character(form.cslot) {
            self.install_art_bank_records(character, &form.art_records);
            self.expansion_extend_art_bank(member, character);
        }
        // The seat's model table, fresh per fight (retail registers the
        // node and snapshots the pairs at every battle load). The draw set
        // starts as the idle stream's channels until the first pose.
        let triangles = legaia_engine_battle::battle_party_form::object_triangle_counts(
            &form.tmd,
            &form.tmd_bytes,
        );
        log::info!(
            "battle body: party member {member} (roster {}), {} triangles over {} objects",
            form.cslot,
            triangles.iter().map(|&t| u32::from(t)).sum::<u32>(),
            triangles.len()
        );
        if let Some(a) = self.actors.get_mut(member) {
            a.battle_object_triangles = Some(triangles.into());
            a.battle_model_table = form.model_table.clone();
            a.battle_drawn_objects = form
                .model_table
                .as_ref()
                .map(|t| t.drawn_objects(usize::from(t.idle_parts)));
        }
    }

    /// Install a monster's battle form on its actor: the texture slot its
    /// mesh was relocated into (the posed rebuild re-applies it) and the
    /// archive idle clip, unless one is already playing. The archive-order action clips are the engine's own
    /// to stage (`SceneHost::tick`), so none is installed here.
    pub fn install_monster_battle_form(
        &mut self,
        actor: usize,
        tex_slot: u8,
        idle: Option<&MonsterAnimation>,
    ) {
        if let Some(a) = self.actors.get_mut(actor) {
            a.battle_tex_slot = Some(tex_slot);
        }
        // The scene host seats the idle the tick the battle is up
        // (`SceneHost::install_battle_monster_action_clips`); a render build
        // that lands later does not restart a loop already playing, or the
        // host's run of a fight drifts a tick from a headless one.
        if self
            .actors
            .get(actor)
            .is_some_and(|a| a.battle_animation.is_none())
            && let Some(anim) = idle
            && let Some(player) = legaia_engine_battle::battle_anim::MonsterAnimPlayer::new(anim)
        {
            self.set_actor_battle_animation(actor, player);
        }
    }
}
