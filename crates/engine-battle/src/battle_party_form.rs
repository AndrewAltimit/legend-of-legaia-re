//! A party member's **battle form**: the `World`-free build half.
//!
//! Retail's battle loader assembles each member's mesh from the character's
//! player battle file (extraction PROT `863 + char_slot`): the equipment-id
//! sections are spliced into one TMD, relocated into the present-party
//! ordinal's runtime texture band, posed from the file's own idle stream, and
//! the band's pixels and palette come off the same file
//! ([`legaia_actor_formats::battle_char_assembly`], `docs/formats/character-mesh.md`).
//! The port keeps the static PROT 1204 pack (posed from PROT 1203) as a
//! per-member fallback when the file does not assemble.
//!
//! This module is that ladder over a disc reader ([`PartyFormDisc`]) and a
//! VRAM sink ([`VramSink`]), given the member's roster slot and equipment:
//! [`build_party_battle_form`] builds one form, [`PartyBattleForm`] carries
//! what a host draws. Reading the roster off a `World`, building every
//! present member and installing the clips, art bank and art records on the
//! actors is the engine's battle-entry duty
//! (`legaia_engine_core::battle_party_form::install_party_battle_forms`).
//! Its VRAM writes are recorded ([`VramWriteLog`]) for a renderer to replay.
//!
//! The rule that decides content versus placement is retail's, live-verified
//! for all four characters: the **character** picks the content (player file,
//! palette, art bank), the party **ordinal** picks the runtime band
//! (`relocate_tsb_cba` x = `0x200 + i*0x80`, CLUT row `481 + i`).

use legaia_actor_formats::battle_char_assembly as bca;
use legaia_actor_formats::face_anim::FaceTracks;
use legaia_actor_formats::monster_archive::MonsterAnimation;

use std::sync::Arc;

/// Extraction PROT of Vahn's player battle file; character `c` is `+ c`.
pub const PLAYER_BATTLE_FILE_BASE: u32 = 863;
/// `readef.DAT` (extraction PROT 894): the per-character `"ME"` art archives.
pub const READEF_PROT_INDEX: u32 = 894;
/// PROT 1203: the rest-pose banks for the PROT 1204 fallback meshes.
pub const FALLBACK_POSE_PROT_INDEX: u32 = 1203;
/// First PROT 1203 record of each character's bank (Vahn / Noa / Gala); the
/// first record is that character's idle rest pose, bone `i` driving 1204
/// object `i`. Terra has no bank.
const FALLBACK_POSE_BANKS: [usize; 3] = [0, 9, 18];

/// The disc reads a battle-form build makes: one whole PROT entry by its
/// extraction index (the player battle files, `readef.DAT`, the PROT
/// 1203 / 1204 / 1205 fallback set). The engine's disc index implements it
/// through `legaia_engine_core::battle_party_form::ProtFormDisc`; the error
/// is only ever logged.
pub trait PartyFormDisc {
    fn entry(&self, prot: u32) -> Result<Arc<Vec<u8>>, String>;
}

/// One rigid transform per TMD object: `(translation, rotation)`.
pub type BonePose = ([i16; 3], [i16; 3]);

/// The per-battle sources every member draws from: the PROT 1204 fallback
/// pack and the PROT 1203 rest-pose banks.
pub struct PartyFormSources {
    pub pack: legaia_actor_formats::battle_char_pack::BattleCharPack,
    pub fallback_poses: Option<legaia_actor_formats::player_anm::PlayerAnmBundle>,
}

impl PartyFormSources {
    /// Parse the fallback pack and its rest poses. `None` when the pack does
    /// not parse.
    ///
    /// Nothing is uploaded here. The pack's eight atlases are the Baka
    /// Fighter's: retail's battle loader never reads PROT 1205, and their
    /// declared rects are not free in a battle - atlas 7 sits at
    /// `(448, 256)`, monster texture slot 2's page
    /// (`monster_archive::monster_page_origin(2)`), so uploading them at
    /// every battle entry wrote Baka Fighter art over the third enemy. A
    /// member that really falls back uploads all eight then
    /// ([`build_party_battle_form`]).
    pub fn load(disc: &impl PartyFormDisc) -> Option<Self> {
        let mesh = disc
            .entry(legaia_actor_formats::battle_char_pack::PROT_ENTRY_INDEX)
            .ok()?;
        let atlas = disc
            .entry(legaia_actor_formats::battle_char_pack::ATLAS_PROT_ENTRY_INDEX)
            .ok()?;
        let pack = legaia_actor_formats::battle_char_pack::parse(&mesh, &atlas).ok()?;
        let fallback_poses = disc.entry(FALLBACK_POSE_PROT_INDEX).ok().and_then(|raw| {
            [6usize, 3, 5, 7].iter().find_map(|&dc| {
                legaia_actor_formats::player_anm::find_in_entry(&raw, dc)
                    .into_iter()
                    .next()
            })
        });
        Some(Self {
            pack,
            fallback_poses,
        })
    }
}

/// Where a battle-form build writes its band pixels, palettes and fallback
/// atlases: a live [`psx_tim::Vram`], or a [`VramWriteLog`] that records
/// them for a renderer to replay into its own battle VRAM. The build only
/// ever writes - it never reads VRAM back - so a log is a complete record.
pub trait VramSink {
    fn upload_tim(&mut self, tim: &psx_tim::Tim);
    fn write_block(&mut self, fb_x: u16, fb_y: u16, w_words: u16, h: u16, bytes: &[u8]);
    fn write_clut_row(&mut self, fb_x: u16, fb_y: u16, bytes: &[u8]);
}

impl VramSink for psx_tim::Vram {
    fn upload_tim(&mut self, tim: &psx_tim::Tim) {
        psx_tim::Vram::upload_tim(self, tim);
    }
    fn write_block(&mut self, fb_x: u16, fb_y: u16, w_words: u16, h: u16, bytes: &[u8]) {
        psx_tim::Vram::write_block(self, fb_x, fb_y, w_words, h, bytes);
    }
    fn write_clut_row(&mut self, fb_x: u16, fb_y: u16, bytes: &[u8]) {
        psx_tim::Vram::write_clut_row(self, fb_x, fb_y, bytes);
    }
}

/// One recorded VRAM write.
#[derive(Debug, Clone)]
enum VramWrite {
    Tim(psx_tim::Tim),
    Block {
        fb_x: u16,
        fb_y: u16,
        w_words: u16,
        h: u16,
        bytes: Vec<u8>,
    },
    ClutRow {
        fb_x: u16,
        fb_y: u16,
        bytes: Vec<u8>,
    },
}

/// The VRAM writes of a party battle-form build, in order, for a renderer
/// to [`replay`](Self::replay) into the battle VRAM it composes (stage,
/// monster pages, then these). A headless session never replays it.
#[derive(Debug, Clone, Default)]
pub struct VramWriteLog {
    /// Shared, so a memoised build's log appends without copying its pixels
    /// ([`PartyFormMemo`]).
    writes: Vec<Arc<VramWrite>>,
}

impl VramWriteLog {
    /// Apply every recorded write to `vram`, in recording order.
    pub fn replay(&self, vram: &mut psx_tim::Vram) {
        for w in &self.writes {
            match &**w {
                VramWrite::Tim(t) => vram.upload_tim(t),
                VramWrite::Block {
                    fb_x,
                    fb_y,
                    w_words,
                    h,
                    bytes,
                } => vram.write_block(*fb_x, *fb_y, *w_words, *h, bytes),
                VramWrite::ClutRow { fb_x, fb_y, bytes } => {
                    vram.write_clut_row(*fb_x, *fb_y, bytes)
                }
            }
        }
    }

    /// Record every write of `other` after this log's own, in order.
    pub fn append(&mut self, other: &VramWriteLog) {
        self.writes.extend(other.writes.iter().cloned());
    }

    /// Number of recorded writes.
    pub fn len(&self) -> usize {
        self.writes.len()
    }

    /// `true` when nothing was recorded.
    pub fn is_empty(&self) -> bool {
        self.writes.is_empty()
    }
}

impl VramSink for VramWriteLog {
    fn upload_tim(&mut self, tim: &psx_tim::Tim) {
        self.writes.push(Arc::new(VramWrite::Tim(tim.clone())));
    }
    fn write_block(&mut self, fb_x: u16, fb_y: u16, w_words: u16, h: u16, bytes: &[u8]) {
        self.writes.push(Arc::new(VramWrite::Block {
            fb_x,
            fb_y,
            w_words,
            h,
            bytes: bytes.to_vec(),
        }));
    }
    fn write_clut_row(&mut self, fb_x: u16, fb_y: u16, bytes: &[u8]) {
        self.writes.push(Arc::new(VramWrite::ClutRow {
            fb_x,
            fb_y,
            bytes: bytes.to_vec(),
        }));
    }
}

/// A battle's whole party form set, built and installed once per fight by
/// the engine (`legaia_engine_core::battle_party_form::install_party_battle_forms`,
/// run by `SceneHost::ensure_battle_party_forms`) and kept for the renderers: the forms carry the meshes, rest poses and face
/// tracks a host draws, [`Self::vram_writes`] the pixels it samples. By the
/// time a host reads this, the clips, art bank and art records have already
/// been moved onto the actors.
#[derive(Debug, Clone, Default)]
pub struct BattlePartyForms {
    /// The battle entry serial (`World::battle.entry_serial`) of the fight
    /// these belong to.
    pub battle_serial: u32,
    pub forms: Vec<PartyBattleForm>,
    pub vram_writes: VramWriteLog,
}

/// What a battle-form build reads besides the disc: the present-party
/// ordinal (the band), the roster slot (the content) and the five equipment
/// bytes the assembly splices. [`build_party_battle_form`] is a pure function
/// of these and the disc, and writes VRAM only through its sink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartyFormKey {
    pub member: usize,
    pub cslot: usize,
    pub equipped: [u8; 5],
}

/// One finished build: the form as built, the VRAM writes it made, in order.
type MemoisedForm = Option<Arc<(PartyBattleForm, VramWriteLog)>>;

/// How many builds a memo holds: a full party's, and as many again for the
/// party or the equipment it had last.
const PARTY_FORM_MEMO_CAP: usize = 6;

/// Finished battle-form builds over one disc, keyed on [`PartyFormKey`], so a
/// fight in the same clothes does not decode the player files again. A hit
/// hands back the build's form and replays its recorded writes, in the order
/// the build made them.
///
/// [`Self::verify`] rebuilds behind every hit and panics on a difference.
#[derive(Default)]
pub struct PartyFormMemo {
    /// Set by whoever seats the memo, from `WorldToggles::battle_memo_verify`.
    pub verify: bool,
    sources: Option<Option<Arc<PartyFormSources>>>,
    /// Oldest first.
    forms: Vec<(PartyFormKey, MemoisedForm)>,
}

impl PartyFormMemo {
    /// The fallback pack and rest poses, parsed once.
    pub fn sources(&mut self, disc: &impl PartyFormDisc) -> Option<Arc<PartyFormSources>> {
        self.sources
            .get_or_insert_with(|| PartyFormSources::load(disc).map(Arc::new))
            .clone()
    }

    /// The build for `key`, from the memo or from the disc. Its form is the
    /// caller's to install; `vram` takes the build's writes either way.
    pub fn form(
        &mut self,
        disc: &impl PartyFormDisc,
        sources: &PartyFormSources,
        vram: &mut VramWriteLog,
        key: PartyFormKey,
    ) -> Option<PartyBattleForm> {
        let built = self.built(disc, sources, key)?;
        vram.append(&built.1);
        Some(built.0.clone())
    }

    /// Have the build for `key` ready, as a later [`Self::form`] asks for it.
    /// Nothing else observes this.
    pub fn prepare(
        &mut self,
        disc: &impl PartyFormDisc,
        sources: &PartyFormSources,
        key: PartyFormKey,
    ) {
        let _ = self.built(disc, sources, key);
    }

    fn built(
        &mut self,
        disc: &impl PartyFormDisc,
        sources: &PartyFormSources,
        key: PartyFormKey,
    ) -> MemoisedForm {
        if let Some((_, built)) = self.forms.iter().find(|(k, _)| *k == key) {
            if self.verify {
                let fresh = build_logged(disc, sources, key);
                assert_eq!(
                    format!("{:?}", fresh.as_deref()),
                    format!("{:?}", built.as_deref()),
                    "memoised battle form differs from a fresh build: {key:?}"
                );
            }
            return built.clone();
        }
        let built = build_logged(disc, sources, key);
        if self.forms.len() == PARTY_FORM_MEMO_CAP {
            self.forms.remove(0);
        }
        self.forms.push((key, built.clone()));
        built
    }
}

fn build_logged(
    disc: &impl PartyFormDisc,
    sources: &PartyFormSources,
    key: PartyFormKey,
) -> MemoisedForm {
    let mut log = VramWriteLog::default();
    let form = build_party_battle_form(
        disc,
        sources,
        &mut log,
        key.member,
        key.cslot,
        &key.equipped,
    )?;
    Some(Arc::new((form, log)))
}

/// Everything one party member's battle form carries, once its pixels and
/// palette are in the battle VRAM.
#[derive(Debug, Clone)]
pub struct PartyBattleForm {
    /// Present-party ordinal (the actor slot and the texture band).
    pub member: usize,
    /// Roster slot of the occupying character (the content).
    pub cslot: usize,
    /// `true` for the retail assembly, `false` for the PROT 1204 fallback.
    pub assembled: bool,
    pub tmd: legaia_tmd::Tmd,
    pub tmd_bytes: Vec<u8>,
    /// The per-object idle clip (assembled forms only), expanded so channel
    /// `i` drives TMD object `i`.
    pub idle: Option<MonsterAnimation>,
    /// The static rest pose: frame 0 of [`Self::idle`] for an assembled
    /// form, the PROT 1203 bank's idle record for a fallback. Empty when
    /// neither exists (a Terra fallback renders unposed).
    pub rest_pose: Vec<BonePose>,
    /// Every action-stream slot plus the equipment-spliced swings
    /// (`0xC..=0xF`); `None` on a fallback.
    pub action_clips: Option<Arc<Vec<Option<MonsterAnimation>>>>,
    /// The art-animation bank (record[0] `+0x58`); empty on a fallback.
    pub art_bank: Arc<Vec<Option<MonsterAnimation>>>,
    /// The bank's records - the arts the queue-builder matches. Empty on a
    /// fallback.
    pub art_records: Arc<Vec<bca::ArtAnimRecord>>,
    /// Per-action face tracks, present only when the facial animator can
    /// run: an assembled form whose band holds the real texture-pool pixels
    /// (the face-frame strip the stamps copy from), for characters `0..=2`
    /// on bands `0..=2` - the retail animator skips Terra.
    pub face_tracks: Option<Vec<Option<FaceTracks>>>,
    /// The art bank records' embedded-entry face tracks.
    pub art_face_tracks: Vec<Option<FaceTracks>>,
    /// The member's clip morphs, addressed by the 1-based lane index the
    /// load scan stamps into an entry's `+0x04` / `+0x08`
    /// ([`legaia_actor_formats::battle_char_assembly::party_clip_morphs`]):
    /// the equipment sections' per-vertex delta records, which the draw
    /// blends onto the assembled mesh while the entry that names them plays.
    pub clip_morphs: Arc<Vec<Option<legaia_actor_formats::monster_archive::ClipMorph>>>,
    /// The seat's per-channel model table as `FUN_800513F0` registers it:
    /// identity over the assembled objects plus the two attach pairs and the
    /// pinned ordinal the mesh-variant swap reads. `None` on a fallback form,
    /// for Terra (the swap skips her seat), and for an assembly with fewer
    /// than two variants.
    pub model_table: Option<crate::battle_attach_swap::BattleModelTable>,
}

/// Build member `member`'s battle form: the retail assembly out of the
/// occupying character's (roster slot `cslot`) player file with the
/// `equipped` item ids spliced in, or the PROT 1204 fallback. Writes the
/// band pixels (texture pools + record[0] image blocks at the pinned
/// `FUN_80052FA0` placement, or the 1204 atlas pair when that decode fails)
/// and the character's battle palette into `vram`. `None` when neither path
/// yields a mesh.
///
/// The assembled path requires the idle stream: the assembled TMD is a set
/// of object-local pieces, so without a pose source it would draw every
/// limb at the origin, and the fallback's known-correct rest pose is the
/// better picture.
pub fn build_party_battle_form(
    disc: &impl PartyFormDisc,
    sources: &PartyFormSources,
    vram: &mut impl VramSink,
    member: usize,
    cslot: usize,
    equipped: &[u8; 5],
) -> Option<PartyBattleForm> {
    let raw = disc
        .entry(PLAYER_BATTLE_FILE_BASE + cslot as u32)
        .map_err(|e| log::warn!("battle party {cslot}: player file: {e:#}"))
        .ok();
    let (form, band_palette) = raw
        .as_deref()
        .and_then(|raw| assemble(disc, sources, vram, raw, equipped, member, cslot))
        .or_else(|| fallback(sources, vram, member, cslot).map(|f| (f, false)))?;
    // A real band already carries retail's palette: each upload block is
    // `[CLUT struct][pixels]` and `FUN_80053B9C` writes both, for record[0]
    // and the five *equipped* sections. The collector below reads the
    // sections' `id = 0` defaults instead, so running it over a real band
    // repaints every equipped piece (the Ra-Seru armour sets) with the
    // unequipped colours. It stays for the fallback pictures only.
    if !band_palette && let Some(raw) = raw.as_deref() {
        overlay_battle_palette(vram, raw, cslot, &form);
    }
    Some(form)
}

fn assemble(
    disc: &impl PartyFormDisc,
    sources: &PartyFormSources,
    vram: &mut impl VramSink,
    raw: &[u8],
    equipped: &[u8; 5],
    member: usize,
    cslot: usize,
) -> Option<(PartyBattleForm, bool)> {
    let warn = |what: &str, e: &dyn std::fmt::Display| {
        log::warn!("battle party {cslot}: {what}: {e:#} (PROT 1204 fallback)");
    };
    let file_pack = legaia_actor_formats::battle_data_pack::parse(raw)
        .map_err(|e| warn("player-file pack", &e))
        .ok()?;
    let mut asm = bca::assemble_character(raw, &file_pack, equipped)
        .map_err(|e| warn("mesh assembly", &e))
        .ok()?;
    bca::relocate_tsb_cba(&mut asm.tmd, member as u8)
        .map_err(|e| warn("TSB/CBA relocation", &e))
        .ok()?;
    let tmd = legaia_tmd::parse(&asm.tmd)
        .map_err(|e| warn("assembled TMD parse", &e))
        .ok()?;
    let idle = match bca::idle_battle_animation(raw) {
        Ok(Some(anim)) => bca::expand_animation_for_objects(&anim, &asm.anm_bones),
        Ok(None) => {
            log::warn!("battle party {cslot}: no idle stream (PROT 1204 fallback)");
            return None;
        }
        Err(e) => {
            warn("idle-stream decode", &e);
            return None;
        }
    };

    // Band pixels. A failed pool decode degrades to the 1204 atlas pair
    // (content = the CHARACTER's pair, destination = the MEMBER's band).
    let uploads = bca::character_texture_uploads(raw, &file_pack, equipped, member as u8)
        .unwrap_or_else(|e| {
            log::warn!("battle party {cslot}: texture-pool decode: {e:#}");
            Vec::new()
        });
    let real_band = !uploads.is_empty();
    if real_band {
        for u in &uploads {
            vram.write_block(u.fb_x(), u.fb_y(), u.rect.w, u.rect.h, &u.pixels);
            if !u.clut.is_empty() {
                vram.write_clut_row(u.clut_x, u.clut_row(), &u.clut_bytes());
            }
        }
    } else {
        for half in 0..2usize {
            if let Some(atlas) = sources.pack.atlases.get(cslot * 2 + half)
                && let Ok(tim) = psx_tim::parse(&atlas.tim_bytes)
            {
                let img = &tim.image;
                vram.write_block(
                    512 + (member * 2 + half) as u16 * 64,
                    256,
                    img.fb_w,
                    img.h,
                    &img.data,
                );
            }
        }
    }

    // Record[0] action streams, then the equipment-spliced swings on
    // `0xC..=0xF`; the face tracks follow the same keys.
    let mut clips: Vec<Option<MonsterAnimation>> = vec![None; bca::ACTION_SLOT_COUNT];
    let mut faces: Vec<Option<FaceTracks>> = vec![None; bca::ACTION_SLOT_COUNT];
    match legaia_actor_formats::face_anim::battle_face_tracks(raw) {
        Ok(t) => faces = t,
        Err(e) => log::warn!("battle party {cslot}: face-track decode: {e:#}"),
    }
    match bca::battle_animations(raw) {
        Ok(anims) => {
            for a in &anims {
                if let Some(slot) = clips.get_mut(a.action_id as usize) {
                    *slot = Some(bca::expand_animation_for_objects(a, &asm.anm_bones));
                }
            }
        }
        Err(e) => log::warn!("battle party {cslot}: action-stream decode: {e:#}"),
    }
    match bca::swing_battle_animations(raw, &file_pack, equipped) {
        Ok(swings) => {
            for s in &swings {
                if let Some(slot) = clips.get_mut(s.slot as usize) {
                    *slot = Some(bca::expand_animation_for_objects(&s.anim, &asm.anm_bones));
                }
                if let Some(face) = faces.get_mut(s.slot as usize) {
                    *face = s.face;
                }
            }
        }
        Err(e) => log::warn!("battle party {cslot}: swing decode: {e:#}"),
    }
    let (mut art_bank, art_face_tracks, art_records) = art_bank(disc, raw, cslot, &asm.anm_bones);
    // The load scan's morph links (`FUN_80052FA0`): each equipment
    // section's records, copied into the `+0x04` / `+0x08` lanes of the
    // entries whose key they carry. The lanes are stamped into the clips'
    // entry heads as the 1-based table index a monster's entry carries.
    let clip_morphs = match bca::party_clip_morphs(raw, &file_pack, equipped) {
        Ok(links) => {
            for (slot, lanes) in links.slot_lanes.iter().enumerate() {
                if let Some(Some(clip)) = clips.get_mut(slot) {
                    bca::PartyClipMorphs::stamp(&mut clip.effect_script, *lanes);
                }
            }
            for (k, lanes) in links.art_lanes.iter().enumerate() {
                if let Some(Some(clip)) = art_bank.get_mut(k) {
                    bca::PartyClipMorphs::stamp(&mut clip.effect_script, *lanes);
                }
            }
            links.table
        }
        Err(e) => {
            log::warn!("battle party {cslot}: clip-morph scan: {e:#}");
            Vec::new()
        }
    };

    let rest_pose = idle
        .frames
        .first()
        .map(|f0| {
            f0.iter()
                .map(|p| ([p.tx, p.ty, p.tz], [p.rx as i16, p.ry as i16, p.rz as i16]))
                .collect()
        })
        .unwrap_or_default();
    // The registration snapshot (`FUN_800513F0` `0x80051614..0x800516BC`)
    // and the per-channel model table it indexes. Retail runs the swap for
    // party render slots whose character is not Terra (`FUN_80047430`
    // `0x80047FD8`: `li v0,0x3; beq s6,v0`).
    let model_table = (cslot != 3)
        .then(|| {
            crate::battle_attach_swap::AttachPairs::from_assembly(
                asm.bone_tags.len(),
                &asm.attach_bones,
                asm.pinned_pair,
            )
        })
        .flatten()
        .map(|pairs| {
            crate::battle_attach_swap::BattleModelTable::new(
                asm.bone_tags.len(),
                pairs,
                idle.variant_track.stream_parts,
            )
        });
    let face_tracks = (real_band
        && cslot < legaia_actor_formats::face_anim::FACE_CHAR_COUNT
        && member < legaia_actor_formats::face_anim::FACE_SLOT_COUNT)
        .then_some(faces);
    let form = PartyBattleForm {
        member,
        cslot,
        assembled: true,
        tmd,
        tmd_bytes: asm.tmd,
        idle: Some(idle),
        rest_pose,
        action_clips: Some(Arc::new(clips)),
        art_bank: Arc::new(art_bank),
        art_records: Arc::new(art_records),
        face_tracks,
        art_face_tracks,
        model_table,
        clip_morphs: Arc::new(clip_morphs),
    };
    Some((form, real_band))
}

/// The static PROT 1204 slot, posed from its PROT 1203 bank.
/// The PROT 1204 mesh for a member that does not assemble. Its prims sample
/// the pack's Baka Fighter atlases at their declared rects, so those go into
/// the battle VRAM here, and only here - the one path that draws them.
fn fallback(
    sources: &PartyFormSources,
    vram: &mut impl VramSink,
    member: usize,
    cslot: usize,
) -> Option<PartyBattleForm> {
    let slot = sources.pack.slot(cslot)?;
    let tmd = legaia_tmd::parse(&slot.tmd_bytes).ok()?;
    for a in &sources.pack.atlases {
        if let Ok(tim) = psx_tim::parse(&a.tim_bytes) {
            vram.upload_tim(&tim);
        }
    }
    let rest_pose = match (&sources.fallback_poses, FALLBACK_POSE_BANKS.get(cslot)) {
        (Some(b), Some(&rec)) => (0..tmd.objects.len())
            .map(|o| match b.bone_transform(rec, 0, o) {
                Some(t) => (
                    [t.t_x as i16, t.t_y as i16, t.t_z as i16],
                    [t.r_x as i16, t.r_y as i16, t.r_z as i16],
                ),
                None => ([0; 3], [0; 3]),
            })
            .collect(),
        _ => Vec::new(),
    };
    Some(PartyBattleForm {
        member,
        cslot,
        assembled: false,
        tmd,
        tmd_bytes: slot.tmd_bytes.clone(),
        idle: None,
        rest_pose,
        action_clips: None,
        art_bank: Arc::default(),
        art_records: Arc::default(),
        face_tracks: None,
        art_face_tracks: Vec::new(),
        model_table: None,
        clip_morphs: Arc::default(),
    })
}

/// Overlay the character's battle palette onto every CLUT row the form's
/// mesh samples: Vahn by the byte-exact record parse, the others through
/// the equipment-robust collector over the sampled columns.
fn overlay_battle_palette(
    vram: &mut impl VramSink,
    raw: &[u8],
    cslot: usize,
    form: &PartyBattleForm,
) {
    // Posing moves no CBA, so the unposed mesh names the same rows.
    let vmesh = legaia_tmd::mesh::tmd_to_vram_mesh(&form.tmd, &form.tmd_bytes);
    let mut rows: Vec<u16> = vmesh.cba_tsb.iter().map(|c| (c[0] >> 6) & 0x1FF).collect();
    rows.sort_unstable();
    rows.dedup();
    let mut cols: Vec<u16> = vmesh.cba_tsb.iter().map(|c| (c[0] & 0x3F) * 16).collect();
    cols.sort_unstable();
    cols.dedup();
    let pal = match cslot {
        0 => legaia_actor_formats::battle_char_palette::find_record0(raw).and_then(|rec0| {
            legaia_actor_formats::battle_char_palette::parse_record(raw, rec0).ok()
        }),
        1..=3 => legaia_actor_formats::battle_char_palette::collect_palette(raw, 0, &cols).ok(),
        _ => None,
    };
    let Some(pal) = pal else { return };
    for &row in &rows {
        for band in &pal.bands {
            let bytes: Vec<u8> = band
                .vram_words()
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect();
            vram.write_clut_row(band.base, row, &bytes);
        }
    }
}

/// One character's art-animation bank (commit-ready clips), the records'
/// embedded-entry face tracks, and the records themselves. Each record's
/// stream resolves through the character's `readef.DAT` `"ME"` archive
/// (main slot `3*char+1`, base slot `3*char+2` for `rate_alt == 0xFF`);
/// failures degrade per record or to an empty bank.
type ArtBank = (
    Vec<Option<MonsterAnimation>>,
    Vec<Option<FaceTracks>>,
    Vec<bca::ArtAnimRecord>,
);

fn art_bank(disc: &impl PartyFormDisc, raw: &[u8], cslot: usize, anm_bones: &[u8]) -> ArtBank {
    let record0 = match bca::decode_record0(raw) {
        Ok(r) => r,
        Err(e) => {
            log::warn!("battle party {cslot}: record[0] decode for art bank: {e:#}");
            return (Vec::new(), Vec::new(), Vec::new());
        }
    };
    let records = match bca::art_animation_bank(&record0) {
        Ok(r) => r,
        Err(e) => {
            log::warn!("battle party {cslot}: art-bank parse: {e:#}");
            return (Vec::new(), Vec::new(), Vec::new());
        }
    };
    let faces: Vec<Option<FaceTracks>> = records.iter().map(|r| r.face).collect();
    let readef = match disc.entry(READEF_PROT_INDEX) {
        Ok(b) => b,
        Err(e) => {
            log::warn!("battle party: readef.DAT (PROT {READEF_PROT_INDEX}) read: {e:#}");
            return (Vec::new(), faces, records);
        }
    };
    let main = bca::art_me_archive(&readef, cslot, false);
    let base = bca::art_me_archive(&readef, cslot, true);
    let mut bank = vec![None; records.len()];
    for rec in &records {
        let archive = if rec.uses_base_archive() {
            &base
        } else {
            &main
        };
        let Ok(archive) = archive else { continue };
        match bca::art_animation(rec, archive) {
            Ok(anim) => bank[rec.index] = Some(bca::expand_animation_for_objects(&anim, anm_bones)),
            Err(e) => log::warn!(
                "battle party {cslot}: art record {} stream: {e:#}",
                rec.index
            ),
        }
    }
    (bank, faces, records)
}

/// Triangles per TMD object of a battle form's mesh (a quad counts two), in
/// object order: what the draw tick's after-image walk `FUN_80049348` re-runs
/// per ghost through the body's object draw `FUN_80048A08` (`jal 0x80048A08`
/// at `0x8004950C`), for the objects the seat draws.
pub fn object_triangle_counts(tmd: &legaia_tmd::Tmd, raw: &[u8]) -> Vec<u16> {
    tmd.objects
        .iter()
        .map(|o| {
            let n: usize = legaia_tmd::legaia_prims::iter_groups_lenient(
                raw,
                o.primitives_byte_offset,
                o.primitives_byte_size,
            )
            .iter()
            .flat_map(|g| &g.prims)
            .map(|p| match p.vertex_indices().len() {
                3 => 1,
                4 => 2,
                _ => 0,
            })
            .sum();
            u16::try_from(n).unwrap_or(u16::MAX)
        })
        .collect()
}

/// The Tactical-Arts character whose records a roster slot's bank carries
/// (Vahn / Noa / Gala; Terra has no arts).
pub fn art_character(cslot: usize) -> Option<legaia_art::Character> {
    [
        legaia_art::Character::Vahn,
        legaia_art::Character::Noa,
        legaia_art::Character::Gala,
    ]
    .get(cslot)
    .copied()
}

/// The battle texture slot each seated monster's pool is uploaded into, by
/// retail's loader rule: `slots[i]` belongs to `ids[i]`.
///
/// The loader `FUN_800542C8` walks monster ids upward and, for each id, the
/// formation seats; only the first seat naming the id uploads its texture
/// pool, through `FUN_80055468(pool, tmd, wide, s7)` (`jal 0x80054820`,
/// `andi a3,s7,0xff` in its delay slot), and a later seat with the same id
/// copies that seat's pointer and uploads nothing (`0x80054454..0x800544F0`).
/// The slot `s7` starts at `0` (`clear s6; move s7,s6` at `0x800543C4`) and
/// steps to the uploader's return, `slot + 1` (`addiu v0,s1,0x1` at
/// `0x80055658`). So a monster's slot is the rank of its id among the
/// formation's distinct ids, ascending - not its seat: a formation
/// `[Pump Bat, Pump Bat, Worm]` puts the Worm (id `34`) in slot `0` and both
/// Pump Bats (id `46`) in slot `1`, which leaves slot `2` - the one a summon
/// creature's pool always overwrites (`FUN_801F19EC`, `li a3,0x2` at
/// `0x801F1D14`) - to the third distinct species.
///
/// REF: FUN_800542C8 (the slot counter `s7`, `0x800543C4..0x800549F0`)
pub fn monster_texture_slots(ids: &[u16]) -> Vec<u8> {
    let mut distinct: Vec<u16> = ids.to_vec();
    distinct.sort_unstable();
    distinct.dedup();
    ids.iter()
        .map(|id| distinct.binary_search(id).map_or(0, |rank| rank as u8))
        .collect()
}

/// How many of the battle texture slots a set of monster binds consumed:
/// one past the highest slot bound. A mid-battle summon's creature texture
/// goes into this slot next. Repeated species share a slot, so this is not
/// the number of monsters.
pub fn monster_tex_slots_used(bound_slots: impl IntoIterator<Item = u8>) -> u8 {
    bound_slots
        .into_iter()
        .map(|s| s.saturating_add(1))
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_slots_rank_distinct_ids_ascending() {
        // Rikuroa's formation 3: two Pump Bats (46) then a Worm (34).
        assert_eq!(monster_texture_slots(&[46, 46, 34]), vec![1, 1, 0]);
        // Seated order never matters, only the ids.
        assert_eq!(monster_texture_slots(&[34, 46, 46]), vec![0, 1, 1]);
        assert_eq!(monster_texture_slots(&[90, 12, 55, 12]), vec![2, 0, 1, 0]);
        assert_eq!(monster_texture_slots(&[]), Vec::<u8>::new());
    }

    #[test]
    fn repeated_species_share_their_slot() {
        assert_eq!(monster_tex_slots_used([0, 1, 1, 1]), 2);
        assert_eq!(monster_tex_slots_used([]), 0);
        assert_eq!(monster_tex_slots_used([3]), 4);
    }
}
