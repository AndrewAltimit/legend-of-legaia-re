//! FMV / pre-rendered cutscene helpers.
//!
//! REF: FUN_801cf098 (the play loop, whose dispatch-slot field reads these
//! lookups mirror), FUN_801de840 (the field VM; the `0x4C 0xE2` FMV-trigger
//! handler is the interior region at `0x801e30e4`, not a function of its own).
//!
//! Neither is *ported* here. This module is the table-lookup half only: it
//! resolves an `fmv_id` to a filename, a return scene, a bitstream flavour and
//! the play loop's clear rects. The play loop itself - CD reads, the sector
//! ring, the MDEC feed, frame pacing - is not in this crate.
//!
//! The retail field VM triggers an FMV via opcode `0x4C 0xE2`
//! (handler at `0x801E30E4` in the cutscene-dialogue overlay). The
//! handler writes the s16 operand to `_DAT_8007BA78` (the FMV index)
//! and pokes the next-game-mode global `_DAT_8007B83C` to `0x1A`
//! (game mode 26 = StrInit). The STR/MDEC overlay (PROT 0970) then
//! runs its master dispatch `FUN_801CEA3C`, which resolves the index
//! to a STR file + frame range and starts MDEC + XA playback.
//!
//! ## Authoritative runtime mapping
//!
//! The FMV dispatch table at `0x801D0A6C` is what the master dispatch
//! `FUN_801CEA3C` indexes (selector `sll v0,v0,0x5` at `0x801CEC9C` -
//! **32-byte** slots) before calling the play loop `FUN_801CF098` on
//! the selected record. The table has 23 slots; the NINE retail slots
//! are `fmv_id 0..=8` and dispatch **every movie on the disc** -
//! `MV3.STR` carries four cutscenes as abutting frame-range segments:
//!
//! | `fmv_id` | path resolved | segment / post-play hand-off (`0x801CE8AC` list) |
//! |---------:|---------------|--------------------------------------------------|
//! | 0  | `\MOV\MV1.STR;1` | intro (also the title attract loop); post-play → mode 22 (card init) |
//! | 1  | `\MOV\MV2.STR;1` | trigger `town01` → return scene `town0b` |
//! | 2  | `\MOV\MV3.STR;1` | segment 1 (frames `1..0xE1`); `garmel` → `map01` |
//! | 3  | `\MOV\MV3.STR;1` | segment 2 (`0xE2..0x1A4`); `deroa`/`chitei2` → `chitei2` |
//! | 4  | `\MOV\MV3.STR;1` | segment 3 (`0x1A5..0x27B`); `dohaty` → `map02` |
//! | 5  | `\MOV\MV3.STR;1` | segment 4 (`0x27C..0x36A`); stays in the current scene |
//! | 6  | `\MOV\MV4.STR;1` | `town0d` → `jou` |
//! | 7  | `\MOV\MV5.STR;1` | `uru` → `uru2` |
//! | 8  | `\MOV\MV6.STR;1` | `jouine` → `town0e` |
//! | 9  | `\MOV\MV1A.STR;1` | dev slot (file not on retail disc) |
//! | 10 | `\DATA\MOV15.STR;1` | dev slot (file not on retail disc) |
//! | 11..=22 | `\DATA\MOV.STR;1` | dev multi-window test slots (file not on retail disc) |
//!
//! (An earlier reading used a 64-byte stride, pairing wrong slot
//! halves and concluding `MV2`/`MV5` were unreferenced and slots
//! `5..=11` were cut paths; the disc bytes and the resident RAM
//! capture both encode the 32-byte stride. That reading is
//! superseded - see `docs/formats/str-fmv-table.md`.)
//!
//! The disc-authoritative decoder is
//! `legaia_game_tables::fmv_dispatch::FmvTable` - call paths that hold the
//! PROT 0970 overlay bytes (e.g. the shell's boot-cutscene player)
//! should prefer `FmvTable::engine_path(fmv_id)`, which also carries
//! the per-slot frame range the four `MV3.STR` segments need. The
//! static map below is the disc-free fallback and mirrors the same
//! nine retail slots.
//!
//! ## Post-play return scenes (`0x801CE8AC`)
//!
//! For mid-game slots (`1..=4`, `6..=8`) the master dispatch copies a
//! CDNAME label from the seven-entry list at `0x801CE8AC` into the
//! next-scene name global `0x80084548` (+ a spawn/door word at
//! `0x80084540`), so each FMV returns to a *specific* field scene
//! rather than the trigger scene. Slot 0 hands off to game mode 22
//! (card init) and slot 5 stays in the current scene. See
//! [`fmv_post_play_return_scene`].
//!
//! See [`docs/subsystems/cutscene.md`](../../../../docs/subsystems/cutscene.md)
//! for the full Ghidra-traced provenance.

/// Retail FMV index → STR filename mapping.
///
/// Returns the path the play loop opens for `fmv_id`. The retail
/// index space is `0..=8` (nine retail slots of the 23-slot dispatch
/// table at `0x801D0A6C`, stride `0x20`; the field-VM op `0x4C 0xE2`
/// permits any s16). Slots `9..=22` reference dev-only paths
/// (`MV1A.STR` / `MOV15.STR` / `MOV.STR`) absent from the retail
/// disc.
///
/// Engines that drain a `legaia_engine_field::field_events::FieldEvent::FmvTrigger`
/// event use this helper to resolve the operand to a path that their
/// disc handle can open; ids `2..=5` all resolve to `MV3.STR` (the
/// four frame-range segments - the segment window itself comes from
/// `legaia_game_tables::fmv_dispatch::FmvTable`, which is the preferred
/// resolver when disc bytes are available). A `None` result means the
/// slot points at a cut/missing path; engines should treat it as a
/// no-op (or surface a playback error if they want to surface it).
///
/// Static fallback map pinned to the disc-decoded dispatch table
/// (`FUN_801CEA3C`, table `0x801D0A6C`, stride `0x20`; parser
/// `legaia_game_tables::fmv_dispatch`).
// REF: FUN_801CEA3C
pub fn fmv_index_to_str_filename(fmv_id: i16) -> Option<&'static str> {
    match fmv_id {
        0 => Some("MOV/MV1.STR"),
        1 => Some("MOV/MV2.STR"),
        2..=5 => Some("MOV/MV3.STR"),
        6 => Some("MOV/MV4.STR"),
        7 => Some("MOV/MV5.STR"),
        8 => Some("MOV/MV6.STR"),
        // 9..=22: dev slots (`\MOV\MV1A.STR;1`, `\DATA\MOV15.STR;1`,
        // `\DATA\MOV.STR;1`) - the files don't exist on retail USA.
        // The field VM and debug menu can still write these values;
        // engines should treat them as a no-op.
        _ => None,
    }
}

/// Inverse of [`fmv_index_to_str_filename`]: resolve a `MV*.STR`
/// filename to a retail FMV index that plays it. Case-insensitive on
/// the basename so `mv1.str` and `MOV/MV1.STR` both round-trip.
///
/// Multi-slot files round-trip to the **first** slot that references
/// them (so `MV3.STR` returns `Some(2)` even though slots `3..=5`
/// also play it as later frame-range segments).
///
/// Returns `None` for filenames that no FMV slot references (dev
/// leftovers and arbitrary names).
pub fn str_filename_to_fmv_index(str_filename: &str) -> Option<i16> {
    let trimmed = str_filename
        .rsplit_once('/')
        .map(|(_, name)| name)
        .unwrap_or(str_filename);
    match trimmed.to_ascii_uppercase().as_str() {
        "MV1.STR" => Some(0),
        "MV2.STR" => Some(1),
        "MV3.STR" => Some(2),
        "MV4.STR" => Some(6),
        "MV5.STR" => Some(7),
        "MV6.STR" => Some(8),
        _ => None,
    }
}

/// The post-play return scene the master dispatch (`FUN_801CEA3C`)
/// hands control to after `fmv_id` finishes: a CDNAME label from the
/// seven-entry list at `0x801CE8AC`, written to the next-scene name
/// global `0x80084548` with a spawn/door word at `0x80084540`.
///
/// `None` for the slots without a scene hand-off: `fmv_id 0` (the
/// intro; hands off to game mode 22 / card init), `fmv_id 5` (stays
/// in the current scene) and every dev slot.
pub fn fmv_post_play_return_scene(fmv_id: i16) -> Option<&'static str> {
    match fmv_id {
        1 => Some("town0b"),
        2 => Some("map01"),
        3 => Some("chitei2"),
        4 => Some("map02"),
        6 => Some("jou"),
        7 => Some("uru2"),
        8 => Some("town0e"),
        _ => None,
    }
}

/// Which bitstream decoder the master dispatch selects for an `fmv_id`.
///
/// `FUN_801CEA3C` presets `DAT_801E09FC = 1` (Iki) and clears it only for the
/// two dev slots, so every movie on the retail disc decodes as Iki. Anything
/// reaching for the STRv2/v3 path is decoding a file that isn't shipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FmvBitstream {
    /// The Legaia "Iki" bitstream - LZSS qscale/DC table plus an AC-only
    /// entropy stream. Every retail movie. Decoder: `psx_mdec::MdecDecoder`.
    Iki,
    /// Standard STRv2/v3 VLC with per-block DC deltas; dev slots 9/10 only.
    Strv2,
}

/// What the master dispatch does with control once an FMV finishes playing.
///
/// Retail writes this straight into the mode/scene globals: the next-scene
/// CDNAME label at `0x80084548`, the spawn/door word at `0x80084540` and the
/// next-game-mode byte at `0x8007B83C`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FmvHandoff {
    /// Enter field mode (2) at `scene` with the given spawn/door word. The
    /// mid-game FMVs return to a *specific* scene, not the trigger scene.
    Field {
        /// CDNAME label from the seven-entry list at `0x801CE8AC`.
        scene: &'static str,
        /// Spawn/door word written to `0x80084540`.
        door: u16,
    },
    /// Enter field mode (2) without touching the scene name - resume wherever
    /// the trigger left off. `fmv_id 5` (the last `MV3.STR` segment).
    ResumeField,
    /// Hand off to game mode 22 (card/memory-card init): the intro (`fmv_id 0`)
    /// and dev slot 9. `card_arg` is the `_DAT_8007BB00` selector.
    CardInit {
        /// Value written to `_DAT_8007BB00` (2 for the intro, 1 for slot 9).
        card_arg: u8,
    },
    /// Fall back to game mode 0. Dev slot 10 only.
    ModeZero,
    /// No hand-off encoded for this slot (dev slots 11..=22).
    None,
}

/// Post-play control transfer for `fmv_id`, per the master dispatch's second
/// `switch` (`FUN_801CEA3C`).
///
/// The scene labels come from the list at `0x801CE8AC`; the door words are the
/// literals the dispatch stores alongside them.
// PORT: FUN_801cea3c
pub fn fmv_post_play_handoff(fmv_id: i16) -> FmvHandoff {
    match fmv_id {
        0 => FmvHandoff::CardInit { card_arg: 2 },
        1 => FmvHandoff::Field {
            scene: "town0b",
            door: 0x00C,
        },
        2 => FmvHandoff::Field {
            scene: "map01",
            door: 0x055,
        },
        3 => FmvHandoff::Field {
            scene: "chitei2",
            door: 0x2C1,
        },
        4 => FmvHandoff::Field {
            scene: "map02",
            door: 0x0F4,
        },
        5 => FmvHandoff::ResumeField,
        6 => FmvHandoff::Field {
            scene: "jou",
            door: 0x276,
        },
        7 => FmvHandoff::Field {
            scene: "uru2",
            door: 0x1BC,
        },
        8 => FmvHandoff::Field {
            scene: "town0e",
            door: 0x2E5,
        },
        9 => FmvHandoff::CardInit { card_arg: 1 },
        10 => FmvHandoff::ModeZero,
        _ => FmvHandoff::None,
    }
}

/// Bitstream decoder the master dispatch selects for `fmv_id`.
// REF: FUN_801cea3c
pub fn fmv_bitstream(fmv_id: i16) -> FmvBitstream {
    match fmv_id {
        9 | 10 => FmvBitstream::Strv2,
        _ => FmvBitstream::Iki,
    }
}

/// Whether a pad press aborts playback.
///
/// The play loop only tests the pad when the dispatch armed `DAT_801E09F4`,
/// and the dispatch arms it for `fmv_id 0` alone: the intro/attract movie is
/// skippable, every mid-game FMV plays to its end frame.
// REF: FUN_801cea3c
pub fn fmv_is_skippable(fmv_id: i16) -> bool {
    fmv_id == 0
}

/// The buttons retail's `0x1F0` packed-mask test covers, in the standard PSX
/// layout: Triangle / Circle / Cross / Square / Select.
pub const FMV_SKIP_BUTTONS: [crate::input::PadButton; 5] = [
    crate::input::PadButton::Triangle,
    crate::input::PadButton::Circle,
    crate::input::PadButton::Cross,
    crate::input::PadButton::Square,
    crate::input::PadButton::Select,
];

/// Retail's abort test over a just-pressed PSX pad word: a skippable
/// `fmv_id` and any of [`FMV_SKIP_BUTTONS`].
///
/// Here rather than in a host because it is retail's decision, and only one
/// host was making it - the browser aborted the attract movie on a pad press
/// and the native window played it to its last frame whatever the player did,
/// which is a difference a visitor notices in the first ten seconds.
// REF: FUN_801cea3c
pub fn fmv_skip_edge_hit(fmv_id: i16, edge: u16) -> bool {
    fmv_is_skippable(fmv_id) && fmv_abort_edge(edge)
}

/// The button half of [`fmv_skip_edge_hit`]: `edge` holds a press of one of
/// [`FMV_SKIP_BUTTONS`]. For a movie player with no `fmv_id` to gate on (the
/// native window's preview movie, which its keyboard already skips), so a
/// controller ends it on retail's abort set rather than on a host's own pick.
pub fn fmv_abort_edge(edge: u16) -> bool {
    FMV_SKIP_BUTTONS.iter().any(|b| edge & (*b as u16) != 0)
}

/// Wall-clock seconds a movie's audio cursor may stand still before the
/// picture stops waiting for it and runs on the wall clock instead.
///
/// The cursor reads zero until the output device has consumed a sample, so a
/// short hold keeps the first frames in step with the track; a device that
/// never runs (a suspended browser audio context, a stalled output stream)
/// would otherwise hold frame 0 for the whole movie.
pub const MOVIE_CURSOR_STALL_SECS: f64 = 1.0;

/// How far the picture of a movie runs behind its soundtrack: six vsyncs.
///
/// The drive plays a frame's interleaved XA sectors as it reads them, while
/// the picture needs the whole frame and one more: each pass of the play loop
/// hands frame `n` to the MDEC, waits for frame `n + 1` to arrive and unpacks
/// it, and only then swaps the display to `n`. Recorded off the nine retail
/// movies, every frame first shows `0.099..0.109` s after the sample that
/// lies `n` frame periods into the track.
///
/// REF: FUN_801CF098 (0x801CF2F0..0x801CF4BC)
pub const MOVIE_PICTURE_LAG_SECS: f64 = 6.0 / 60.0;

/// The video frame index due when the soundtrack stands at `pos_secs`, in a
/// movie whose frames last `frame_period_secs`: the picture trails the sound
/// by [`MOVIE_PICTURE_LAG_SECS`]. Not clamped to the frame count: a caller
/// detects the end of the stream by comparing against it.
pub fn movie_frame_at(pos_secs: f64, frame_period_secs: f64) -> usize {
    if frame_period_secs.is_nan() || frame_period_secs <= 0.0 {
        return 0;
    }
    ((pos_secs - MOVIE_PICTURE_LAG_SECS).max(0.0) / frame_period_secs) as usize
}

/// A movie's playback clock: the audio cursor while a track plays, the wall
/// clock otherwise - the one pacing rule both play hosts run an FMV on.
///
/// The audio cursor is the device-paced master clock, so the picture advances
/// exactly as far as the soundtrack has played. A cursor that has not moved
/// for [`MOVIE_CURSOR_STALL_SECS`] of wall time is a device that is not
/// running, from the start or since its headphones were pulled out; the clock
/// then **latches** onto the wall clock for the rest of the movie, going on
/// from the frame it stood on, so a cursor that moves late cannot snap the
/// picture back to its own position. A host that holds the movie itself says
/// so with [`Self::hold`].
///
/// The native window used to hold frame 0 for as long as the cursor sat at
/// zero, while the page carried the stall fallback in its own JavaScript -
/// without the latch, so a late cursor rewound the picture there.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MovieClock {
    on_wall: bool,
    /// Wall seconds the picture has not run for.
    base: f64,
    /// The cursor as last read, and the wall second it last moved at.
    cursor: f64,
    moved_at: f64,
    /// The wall second of the last call.
    seen: f64,
    held: bool,
}

impl MovieClock {
    pub fn new() -> Self {
        Self::default()
    }

    /// The host holds the movie on this frame, sound and picture (*Pause when
    /// not focused*): the wall time up to the next [`Self::position`] is no
    /// playing time and no stall.
    pub fn hold(&mut self) {
        self.held = true;
    }

    /// Playback position in seconds. `audio_secs` is the track's cursor, or
    /// `None` when the movie has no track on an output; `wall_secs` is the
    /// wall time since the picture started.
    pub fn position(&mut self, audio_secs: Option<f64>, wall_secs: f64) -> f64 {
        let wall = wall_secs.max(0.0);
        let gap = wall - std::mem::replace(&mut self.seen, wall);
        let held = std::mem::take(&mut self.held);
        if held {
            self.base += gap;
        }
        // A host that drew no frame for so long (a hidden tab) looked at no
        // cursor either.
        if held || gap >= MOVIE_CURSOR_STALL_SECS {
            self.moved_at += gap;
        }
        if let Some(s) = audio_secs
            && !self.on_wall
        {
            if s != self.cursor {
                self.cursor = s;
                self.moved_at = wall;
            }
            if wall - self.moved_at < MOVIE_CURSOR_STALL_SECS {
                return s.max(0.0);
            }
            self.on_wall = true;
            if s > 0.0 {
                self.base = wall - s;
            }
        }
        (wall - self.base).max(0.0)
    }

    /// The frame due now ([`Self::position`] through [`movie_frame_at`]).
    pub fn due_frame(
        &mut self,
        audio_secs: Option<f64>,
        wall_secs: f64,
        frame_period_secs: f64,
    ) -> usize {
        movie_frame_at(self.position(audio_secs, wall_secs), frame_period_secs)
    }

    /// Whether the clock gave up on the audio cursor.
    pub fn on_wall_clock(&self) -> bool {
        self.on_wall
    }
}

/// One `ClearImage` rect the master dispatch blanks before playback, in VRAM
/// coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FmvBand {
    /// Left edge (always 0 - the rects span the full clear width).
    pub x: u16,
    /// Top edge in VRAM scanlines.
    pub y: u16,
    /// Width (`0x1E0` = 480, the width the dispatch clears).
    pub w: u16,
    /// Height in scanlines.
    pub h: u16,
}

/// Clear width of the dispatch's `ClearImage` rects (`0x1E0`).
const FMV_BAND_W: u16 = 0x1E0;

/// The four rects the master dispatch blanks before calling the play loop.
///
/// The play loop decodes into a double-buffered pair of frame rects (the slot's
/// `(fb_x, fb_y)` and `(fb_x, fb_y + height)`); these rects blank the VRAM
/// strips bracketing each of the two, so nothing of the previous scene shows
/// through at the top or bottom of either buffer. They are **not** a
/// non-overlapping letterbox: the middle pair straddles the seam between the
/// two decode rects and overlaps by four scanlines.
///
/// The wide slot (`fmv_id 3`, which opens on a white flash instead of black)
/// uses a flat 8-scanline rect at each of the four positions.
// REF: FUN_801cea3c
pub fn fmv_clear_rects(fmv_id: i16) -> [FmvBand; 4] {
    let band = |y: u16, h: u16| FmvBand {
        x: 0,
        y,
        w: FMV_BAND_W,
        h,
    };
    if fmv_id == 3 {
        [
            band(0x000, 8),
            band(0x0E8, 8),
            band(0x0F0, 8),
            band(0x1D8, 8),
        ]
    } else {
        [
            band(0x000, 0x0C),
            band(0x0E8, 0x0C),
            band(0x0F0, 0x10),
            band(0x1D8, 0x0C),
        ]
    }
}

/// Retail's "next game mode = StrInit" constant. The handler at
/// `0x801E30E4` writes this byte to the next-game-mode global
/// (`_DAT_8007B83C`) every time it fires; the main mode dispatcher
/// at `0x80017714` then transitions into mode 26 on the next frame.
pub const STR_INIT_GAME_MODE: u8 = 0x1A;

/// Number of FMV slots in the dispatch table at `0x801D0A6C`
/// (9 retail + 14 dev). Matches
/// `legaia_game_tables::fmv_dispatch::FMV_SLOT_COUNT`.
pub const FMV_SLOT_COUNT: usize = 23;

/// PSX-virtual address of the FMV dispatch table base.
pub const FMV_STATE_TABLE_ADDR: u32 = 0x801D_0A6C;

/// Stride (bytes) of one FMV dispatch slot - the `sll v0,v0,0x5`
/// selector at overlay VA `0x801CEC9C` (`FUN_801CEA3C`).
pub const FMV_STATE_SLOT_STRIDE: u32 = 0x20;

/// Pop the top entry of a compact `u16`-counted halfword stack.
///
/// PORT: FUN_8001FA34
/// REF: FUN_801D629C
///
/// The free-slot stack of the field fog-particle pool
/// (`legaia_engine_field::fog_particles::FogPool`): the fog spawner `FUN_801D629C` pops
/// a record index off it (`0x801D648C`), and the per-frame particle update
/// `FUN_8003F3FC` pushes a dead record's index back (`0x8003F800`). `count`
/// is the signed halfword at the pool's `+0` - the index of the top entry -
/// and `table` is the halfword array at the pool's `+4`. The load carries a
/// `+2` displacement (`lh v0,2(v0)` at `0x8001FA54`) on top of an index
/// scaled from `count - 1`, so the routine reads `table[count]`, decrements
/// `count`, and returns the value.
///
/// The paired **push** is [`sprite_stack_push`] at `0x8001FA68`. The two
/// share the convention, not code.
///
/// Underflow is a *signed* test on the pre-decrement count
/// (`bltz v0, 0x8001FA60`), and the target is two instructions past this
/// function's own `jr ra`: a separate `jr ra; li v0,-1` tail. So a stack
/// whose top index is `0` still pops - it reads `table[0]` and leaves `count`
/// at `-1`; only the *next* call returns `-1`.
///
/// Returns `None` for the retail `-1`.
///
/// WIRED: `legaia_engine_field::fog_particles::FogPool::spawn` on both hosts, through
/// `World::tick_cutscene_elements`.
pub fn sprite_stack_pop(count: &mut i16, table: &[i16]) -> Option<i16> {
    if *count < 0 {
        return None;
    }
    let idx = *count as usize;
    *count = count.wrapping_sub(1);
    table.get(idx).copied()
}

/// Push one halfword onto the stack [`sprite_stack_pop`] pops from.
///
/// PORT: FUN_8001FA68
///
/// `count += 1`, then `table[count] = value` (`sh a3,(a1 + count*2)` at
/// `0x8001FA84`). No bound check in retail; the port drops a push past the
/// table's end.
///
/// WIRED: `legaia_engine_field::fog_particles::FogPool::render_step` returns a dead
/// record's slot through this, on both hosts.
pub fn sprite_stack_push(count: &mut i16, table: &mut [i16], value: i16) {
    *count = count.wrapping_add(1);
    if *count >= 0
        && let Some(slot) = table.get_mut(*count as usize)
    {
        *slot = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_movie_clock_follows_the_cursor_and_latches_onto_the_wall_on_a_stall() {
        let period = 1.0 / 15.0;
        let mut c = MovieClock::new();
        // No track: wall clock.
        assert_eq!(c.due_frame(None, 1.11, period), 15);
        // A running cursor rules over the wall.
        assert_eq!(c.due_frame(Some(0.6), 3.0, period), 7);
        // A cursor at zero holds frame 0 inside the stall window...
        let mut c = MovieClock::new();
        assert_eq!(c.due_frame(Some(0.0), 0.5, period), 0);
        assert!(!c.on_wall_clock());
        // ...and past it the wall takes over, for good.
        assert_eq!(c.due_frame(Some(0.0), 1.31, period), 18);
        assert!(c.on_wall_clock());
        assert_eq!(
            c.due_frame(Some(0.1), 1.51, period),
            21,
            "a late cursor must not rewind"
        );
        // Degenerate period.
        assert_eq!(movie_frame_at(5.0, 0.0), 0);
    }

    /// The soundtrack leads: frame `n` waits six vsyncs past its own time.
    #[test]
    fn the_picture_trails_its_soundtrack() {
        let period = 1.0 / 15.0;
        for n in [1usize, 2, 30] {
            let at = n as f64 * period + MOVIE_PICTURE_LAG_SECS;
            assert_eq!(movie_frame_at(at - 0.001, period), n - 1);
            assert_eq!(movie_frame_at(at + 0.001, period), n);
        }
        assert_eq!(movie_frame_at(0.05, period), 0);
    }

    /// Headphones pulled out two seconds into a story movie, which no button
    /// skips: the picture goes on from where it stood, to its end.
    #[test]
    fn a_movie_outlives_its_audio_device() {
        let mut c = MovieClock::new();
        let at = |c: &mut MovieClock, f: u32| {
            let wall = f64::from(f) / 60.0;
            c.position(Some(wall.min(2.0)), wall)
        };
        let mut last = 0.0;
        for f in 0..600 {
            let now = at(&mut c, f);
            assert!(
                (0.0..0.05).contains(&(now - last)),
                "frame {f}: {last} to {now}"
            );
            last = now;
        }
        assert!((8.9..9.1).contains(&last), "{last}");
    }

    /// A movie the host holds stands on its frame however long, with a track
    /// or without, and is no stall; nor is a tab nobody looked at.
    #[test]
    fn a_held_movie_waits() {
        for track in [true, false] {
            let mut c = MovieClock::new();
            let mut played = 0.0;
            for f in 0..1200 {
                let wall = f64::from(f) / 60.0;
                let hold = (120..720).contains(&f);
                if hold {
                    c.hold();
                } else if f > 0 {
                    played += 1.0 / 60.0;
                }
                let pos = c.position(track.then_some(played), wall);
                assert!((pos - played).abs() < 0.02, "{track} {f}: {pos} {played}");
            }
            assert!(!c.on_wall_clock());
        }
        let mut c = MovieClock::new();
        c.position(Some(1.0), 1.0);
        assert_eq!(c.position(Some(1.0), 60.0), 1.0);
        assert_eq!(c.position(Some(1.1), 60.1), 1.1);
    }

    #[test]
    fn fmv_index_round_trip_for_first_slots() {
        // Every retail movie file round-trips through the first slot
        // that references it.
        for (idx, name) in [
            (0, "MV1.STR"),
            (1, "MV2.STR"),
            (2, "MV3.STR"),
            (6, "MV4.STR"),
            (7, "MV5.STR"),
            (8, "MV6.STR"),
        ] {
            let path = fmv_index_to_str_filename(idx).expect("retail slot maps");
            let bare = path.rsplit_once('/').map(|(_, n)| n).unwrap_or(path);
            assert_eq!(bare, name);
            assert_eq!(str_filename_to_fmv_index(bare), Some(idx));
            assert_eq!(str_filename_to_fmv_index(path), Some(idx));
        }
    }

    #[test]
    fn fmv_ids_2_to_5_are_mv3_segments() {
        // Slots 2..=5 share the `\MOV\MV3.STR;1` path pointer; the
        // per-slot frame ranges (`+0x08`/`+0x0C`) carve out four
        // abutting segments.
        for id in 2..=5 {
            assert_eq!(fmv_index_to_str_filename(id), Some("MOV/MV3.STR"));
        }
        // The reverse lookup picks the first slot referencing the file.
        assert_eq!(str_filename_to_fmv_index("MV3.STR"), Some(2));
    }

    #[test]
    fn every_retail_movie_is_dispatched() {
        // The corrected 32-byte-stride table dispatches every movie on
        // the disc - the old "MV2/MV5 unreferenced" reading is retired.
        assert_eq!(str_filename_to_fmv_index("MV2.STR"), Some(1));
        assert_eq!(str_filename_to_fmv_index("MV5.STR"), Some(7));
        assert_eq!(fmv_index_to_str_filename(1), Some("MOV/MV2.STR"));
        assert_eq!(fmv_index_to_str_filename(7), Some("MOV/MV5.STR"));
    }

    #[test]
    fn dev_slots_resolve_to_none() {
        // Slots 9..=22 point at \MOV\MV1A.STR / \DATA\MOV15.STR /
        // \DATA\MOV.STR which don't exist on retail.
        // fmv_index_to_str_filename returns None for them - engines
        // should treat as a no-op.
        for i in 9..=22 {
            assert_eq!(fmv_index_to_str_filename(i), None);
        }
    }

    #[test]
    fn fmv_index_out_of_range_returns_none() {
        assert_eq!(fmv_index_to_str_filename(-1), None);
        assert_eq!(fmv_index_to_str_filename(23), None);
        assert_eq!(fmv_index_to_str_filename(i16::MAX), None);
    }

    #[test]
    fn post_play_return_scenes_match_the_0x801ce8ac_list() {
        // The seven mid-game hand-offs, in fmv_id order.
        let expected = [
            (1, "town0b"),
            (2, "map01"),
            (3, "chitei2"),
            (4, "map02"),
            (6, "jou"),
            (7, "uru2"),
            (8, "town0e"),
        ];
        for (id, scene) in expected {
            assert_eq!(fmv_post_play_return_scene(id), Some(scene));
        }
        // Slot 0 hands off to mode 22 (card init), slot 5 stays put,
        // dev slots have no hand-off.
        assert_eq!(fmv_post_play_return_scene(0), None);
        assert_eq!(fmv_post_play_return_scene(5), None);
        assert_eq!(fmv_post_play_return_scene(9), None);
    }

    #[test]
    fn handoff_agrees_with_the_return_scene_helper() {
        // The two readers of the same dispatch switch must not drift.
        for id in 0..=22i16 {
            match (fmv_post_play_handoff(id), fmv_post_play_return_scene(id)) {
                (FmvHandoff::Field { scene, .. }, Some(expected)) => assert_eq!(scene, expected),
                (FmvHandoff::Field { .. }, None) => panic!("fmv {id}: scene missing"),
                (_, Some(s)) => panic!("fmv {id}: unexpected scene {s} without a field hand-off"),
                _ => {}
            }
        }
    }

    #[test]
    fn handoff_covers_every_non_field_slot() {
        assert_eq!(
            fmv_post_play_handoff(0),
            FmvHandoff::CardInit { card_arg: 2 }
        );
        assert_eq!(fmv_post_play_handoff(5), FmvHandoff::ResumeField);
        assert_eq!(
            fmv_post_play_handoff(9),
            FmvHandoff::CardInit { card_arg: 1 }
        );
        assert_eq!(fmv_post_play_handoff(10), FmvHandoff::ModeZero);
        for id in 11..=22 {
            assert_eq!(fmv_post_play_handoff(id), FmvHandoff::None);
        }
    }

    #[test]
    fn field_handoff_door_words_match_the_dispatch_literals() {
        let doors = [
            (1i16, 0x00Cu16),
            (2, 0x055),
            (3, 0x2C1),
            (4, 0x0F4),
            (6, 0x276),
            (7, 0x1BC),
            (8, 0x2E5),
        ];
        for (id, door) in doors {
            match fmv_post_play_handoff(id) {
                FmvHandoff::Field { door: got, .. } => assert_eq!(got, door, "fmv {id}"),
                other => panic!("fmv {id}: expected a field hand-off, got {other:?}"),
            }
        }
    }

    #[test]
    fn every_retail_slot_decodes_as_iki() {
        for id in 0..=8 {
            assert_eq!(fmv_bitstream(id), FmvBitstream::Iki);
        }
        // The two dev slots are the only STRv2/v3 users, and their files are
        // not on the retail disc.
        assert_eq!(fmv_bitstream(9), FmvBitstream::Strv2);
        assert_eq!(fmv_bitstream(10), FmvBitstream::Strv2);
    }

    #[test]
    fn only_the_intro_is_pad_skippable() {
        assert!(fmv_is_skippable(0));
        for id in 1..=8 {
            assert!(!fmv_is_skippable(id), "mid-game fmv {id} must play out");
        }
    }

    #[test]
    fn clear_rects_span_the_clear_width_and_bracket_both_decode_buffers() {
        for id in [0i16, 1, 3, 8] {
            let rects = fmv_clear_rects(id);
            assert!(rects.iter().all(|b| b.x == 0 && b.w == FMV_BAND_W));
            // Ordered top-down; the pair straddling the buffer seam is allowed
            // to overlap (retail's rects at 0xE8 and 0xF0 do, by 4 lines).
            for pair in rects.windows(2) {
                assert!(pair[0].y <= pair[1].y, "fmv {id}: rects out of order");
            }
            // One rect brackets the top of each decode buffer (0 and 0xF0).
            assert_eq!(rects[0].y, 0x000);
            assert_eq!(rects[2].y, 0x0F0);
        }
        // The wide slot uses the flat 8-scanline rects.
        assert!(fmv_clear_rects(3).iter().all(|b| b.h == 8));
        assert_eq!(fmv_clear_rects(0)[0].h, 0x0C);
        // The seam pair overlaps: 0xE8+0xC = 0xF4 > 0xF0.
        let normal = fmv_clear_rects(0);
        assert!(normal[1].y + normal[1].h > normal[2].y);
    }

    #[test]
    fn str_filename_unknown_returns_none() {
        assert_eq!(str_filename_to_fmv_index("MV7.STR"), None);
        assert_eq!(str_filename_to_fmv_index("MV1A.STR"), None);
        assert_eq!(str_filename_to_fmv_index("garbage"), None);
        assert_eq!(str_filename_to_fmv_index(""), None);
    }

    #[test]
    fn str_filename_case_insensitive() {
        assert_eq!(str_filename_to_fmv_index("mv1.str"), Some(0));
        assert_eq!(str_filename_to_fmv_index("MOV/mv6.STR"), Some(8));
    }

    #[test]
    fn str_init_game_mode_matches_retail() {
        assert_eq!(STR_INIT_GAME_MODE, 26);
    }

    #[test]
    fn fmv_state_table_constants_are_consistent() {
        // The slot for fmv_id N lives at FMV_STATE_TABLE_ADDR + N * 0x20.
        assert_eq!(FMV_STATE_TABLE_ADDR, 0x801D_0A6C);
        assert_eq!(FMV_STATE_SLOT_STRIDE, 0x20);
        assert_eq!(FMV_SLOT_COUNT, 23);
        assert_eq!(
            FMV_SLOT_COUNT,
            legaia_game_tables::fmv_dispatch::FMV_SLOT_COUNT
        );
    }

    #[test]
    fn sprite_stack_pop_reads_the_body_not_the_header() {
        // table[0] is the header halfword; the body is table[1..]. A count
        // of 3 therefore pops table[3], the third body entry.
        let table = [0x1111i16, 10, 20, 30];
        let mut count = 3i16;
        assert_eq!(sprite_stack_pop(&mut count, &table), Some(30));
        assert_eq!(count, 2);
        assert_eq!(sprite_stack_pop(&mut count, &table), Some(20));
        assert_eq!(sprite_stack_pop(&mut count, &table), Some(10));
        assert_eq!(count, 0);
    }

    #[test]
    fn sprite_stack_pop_underflows_one_call_late() {
        // The `bltz` tests the PRE-decrement count, so count == 0 still pops
        // (the header halfword) and only the following call returns -1.
        let table = [0x1111i16, 10];
        let mut count = 0i16;
        assert_eq!(sprite_stack_pop(&mut count, &table), Some(0x1111));
        assert_eq!(count, -1);
        assert_eq!(sprite_stack_pop(&mut count, &table), None);
        assert_eq!(count, -1, "the underflow tail writes nothing back");
    }
}
