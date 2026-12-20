//! The dance's **sprite parts**: the rating banners (`Miss!`, `Good!`,
//! `Cool!`, `Great!!`, `Fever!!!`), their stars and the song-end countdown,
//! each a move-VM part running a program out of the overlay's rodata.
//!
//! `FUN_801d3fd0(x, y, sprite, program)` seats one through the shared spawn
//! `FUN_80021B04`, stamps the widget id into `+0x50` and the pair `<< 3` into
//! `+0x14` / `+0x16`. From then on the part is `FUN_80021DF4`'s: each game
//! frame steps its velocity, its scale `+0x72` and its brightness `+0x78` by
//! the rates the program set, runs the program, and clamps the two levels. The
//! program's op `0x20 2` is the overlay's sprite hook `FUN_801D387C`, whose
//! case 2 emits the widget twice at the part's place, scale and brightness -
//! so a part is on screen only on the frames its program calls it.
//!
//! The three banner programs fade in over two frames, hold, and fade out over
//! fifteen. `Miss!` sinks two pixels a tick and shrinks; the others rise and
//! grow, their two stars moving outward.

use legaia_engine_effects::part_motion::{clamp_levels, motion_block};
use legaia_engine_vm::move_vm::{
    ActorState, ActorTickOutcome, MoveHost, actor_tick, decrement_wait_timer,
};

use super::{DanceEvent, SpritePartEmit, SpritePartFrame, sprite_part_emit};

/// `Miss!`'s program (`a3` at `0x801D2110`).
const MISS_PROGRAM_VA: u32 = 0x801D_4A30;
/// `Good!` / `Cool!` / `Great!!` / `Fever!!!`'s program (`0x801D4100`,
/// `0x801D21C4`, `0x801D2200`, `0x801D223C`).
const BANNER_PROGRAM_VA: u32 = 0x801D_4A90;
/// The left star's program (`0x801D4118`, `0x801D2278`).
const STAR_LEFT_PROGRAM_VA: u32 = 0x801D_4AF4;
/// The right star's program (`0x801D412C`, `0x801D2290`).
const STAR_RIGHT_PROGRAM_VA: u32 = 0x801D_4B58;

/// Widget ids of the banners and the star.
const MISS_WIDGET: u16 = 0x0A;
const GOOD_WIDGET: u16 = 0x0B;
const STAR_WIDGET: u16 = 0x16;
/// The landed groovy move's banner by lane, with the offset its two stars
/// stand at either side of the centre (`s8` at `0x801D21A0`, `0x801D21DC`,
/// `0x801D2218`): `Cool!`, `Great!!`, `Fever!!!`.
const GROOVY_BANNERS: [(u16, i16); 3] = [(0x13, 0x38), (0x14, 0x50), (0x15, 0x58)];
/// The `Good!` stars' offset (`0x801D4104`, `0x801D411C`).
const GOOD_STAR_OFFSET: i16 = 0x38;

/// The seat every rating but `Miss!` takes.
const RATING_SEAT: (i16, i16) = (0xA0, 0x90);
const MISS_SEAT: (i16, i16) = (0xA0, 0x80);
/// The spawn's `a3`, the scale `+0x72` starts from.
const SPAWN_SCALE: u16 = 0x1000;

/// The game-speed rate byte `DAT_1F80037D`.
const RATE_BYTE: u32 = 8;
/// Most opcodes one tick runs (a guard against a malformed program only).
const TICK_BUDGET: usize = 64;
/// Most halfwords read for one program, which ends on its `0x0008` retire.
const PROGRAM_WORDS: usize = 64;

/// The rating banners' move programs, read out of the as-loaded dance overlay.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BannerPrograms {
    pub miss: Vec<u16>,
    pub banner: Vec<u16>,
    pub star_left: Vec<u16>,
    pub star_right: Vec<u16>,
}

impl BannerPrograms {
    /// `None` when the image is too short to hold them.
    pub fn from_overlay(overlay: &[u8]) -> Option<Self> {
        Some(Self {
            miss: program_at(overlay, MISS_PROGRAM_VA)?,
            banner: program_at(overlay, BANNER_PROGRAM_VA)?,
            star_left: program_at(overlay, STAR_LEFT_PROGRAM_VA)?,
            star_right: program_at(overlay, STAR_RIGHT_PROGRAM_VA)?,
        })
    }
}

/// The words of the program at `va`, a window that covers its retire.
fn program_at(overlay: &[u8], va: u32) -> Option<Vec<u16>> {
    let base = legaia_minigame_formats::dance_chart::DANCE_OVERLAY_BASE_VA;
    let off = va.checked_sub(base)? as usize;
    let bytes = overlay.get(off..off + PROGRAM_WORDS * 2)?;
    Some(
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect(),
    )
}

/// What a part's hook emitted on the last frame it ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PartDraw {
    emit: SpritePartEmit,
    fade: u8,
    scale: u16,
}

/// The move-VM host one part runs under: the sprite hook and the cue word.
struct PartHost {
    sprite: u16,
    drawn: Option<PartDraw>,
    cue: Option<u16>,
}

impl MoveHost for PartHost {
    fn ext_20(&mut self, state: &mut ActorState, arg0: i16, _arg1: i16) {
        self.drawn = Some(PartDraw {
            emit: sprite_part_emit(arg0 as u32, state.world_x, state.world_y, self.sprite),
            fade: super::sprite_part_fade_weight(state.field_78),
            scale: state.field_72,
        });
    }
    fn global_write_1d(&mut self, value: u16) {
        self.cue = Some(value);
    }
}

/// One sprite part in flight.
#[derive(Debug, Clone)]
pub struct MovePart {
    sprite: u16,
    words: Vec<u16>,
    state: ActorState,
    drawn: Option<PartDraw>,
    retired: bool,
}

impl MovePart {
    /// Seat a part at screen pixel `(x, y)` on `words`.
    ///
    /// The seater runs the new part's program once itself (`jal 0x80023070`
    /// at `0x80021DC0`), ahead of the frame's part tick, so the setup ops and
    /// the first `WAIT` are the spawn's.
    ///
    /// PORT: FUN_801d3fd0
    pub fn spawn((x, y): (i16, i16), sprite: u16, words: &[u16]) -> Self {
        let mut state = ActorState::new();
        state.pc = 2;
        state.wait_timer = -1;
        state.field_72 = SPAWN_SCALE;
        let mut part = Self {
            sprite,
            words: words.to_vec(),
            state,
            drawn: None,
            retired: false,
        };
        part.run();
        part.state.world_x = x << 3;
        part.state.world_y = y << 3;
        part
    }

    /// Run the program to its next wait; returns the cue it stored.
    fn run(&mut self) -> Option<u16> {
        let mut host = PartHost {
            sprite: self.sprite,
            drawn: None,
            cue: None,
        };
        let r = actor_tick(&mut host, &mut self.state, &self.words, TICK_BUDGET);
        self.retired = !matches!(r, ActorTickOutcome::Waiting | ActorTickOutcome::WaitSeeded);
        self.drawn = host.drawn.filter(|_| !self.retired);
        host.cue
    }

    /// One pass of the part tick on frame step `dt`: the motion block, the
    /// program, the level clamps. Returns the cue the program stored.
    ///
    /// REF: FUN_80021DF4
    pub fn tick(&mut self, dt: u32) -> Option<u16> {
        let delta = (dt * RATE_BYTE) as u16;
        motion_block(&mut self.state, delta);
        decrement_wait_timer(&mut self.state, delta);
        let cue = self.run();
        clamp_levels(&mut self.state);
        cue
    }

    /// The widget `+0x50`, the place `+0x14` / `+0x16` and the scale `+0x72`
    /// as they stand, and the program: what the differential compares.
    #[doc(hidden)]
    pub fn probe(&self) -> (u16, (i16, i16), u16, &[u16]) {
        let st = &self.state;
        let at = (st.world_x, st.world_y);
        (self.sprite, at, st.field_72, &self.words)
    }

    /// The program reached its retire.
    pub fn retired(&self) -> bool {
        self.retired
    }

    /// This frame's draw, `None` on a frame the program did not call the hook.
    pub fn frame(&self, index: usize) -> Option<SpritePartFrame> {
        self.drawn.map(|d| SpritePartFrame {
            index,
            emit: d.emit,
            fade: d.fade,
            scale: d.scale,
            sprite: self.sprite,
        })
    }
}

/// The parts `FUN_801d1af4` seats for the human's award, in spawn order: the
/// `Miss!` banner, `Good!` with its stars, or a landed groovy move's banner by
/// `lane` with its stars. `weight` is the press's accuracy, which the `Good!`
/// stars take for their starting scale (`FUN_801d40dc`, `sh s0,0x72(v0)`).
/// Nothing for an award that raises no banner.
///
/// PORT: FUN_801d1af4 (the dancer-0 banner arm, `0x801D20F0..0x801D2290`)
/// PORT: FUN_801d40dc (the `Good!` banner and its two stars)
pub fn award_banner_parts(programs: &BannerPrograms, ev: DanceEvent, lane: u32) -> Vec<MovePart> {
    let (cx, cy) = RATING_SEAT;
    let rated = |sprite: u16, off: i16, star_scale: Option<u16>| {
        let mut parts = vec![
            MovePart::spawn(RATING_SEAT, sprite, &programs.banner),
            MovePart::spawn((cx - off, cy), STAR_WIDGET, &programs.star_left),
            MovePart::spawn((cx + off, cy), STAR_WIDGET, &programs.star_right),
        ];
        if let Some(scale) = star_scale {
            for star in &mut parts[1..] {
                star.state.field_72 = scale;
            }
        }
        parts
    };
    match ev {
        DanceEvent::Miss => vec![MovePart::spawn(MISS_SEAT, MISS_WIDGET, &programs.miss)],
        DanceEvent::Sequence { weight, .. } => {
            rated(GOOD_WIDGET, GOOD_STAR_OFFSET, Some(weight as u16))
        }
        DanceEvent::Groovy { landed: true, .. } => GROOVY_BANNERS
            .get(lane as usize)
            .map(|&(sprite, off)| rated(sprite, off, None))
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

