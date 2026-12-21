//! Battle **command-chip cluster** - the framed chips a party member's
//! command menu puts up, shared by every host that draws it.
//!
//! Retail's battle command UI is not a list. It is a cluster of plate
//! chips seated around a D-pad glyph, and every rect, seat and palette
//! below is packet-pinned in
//! [`crate::battle_chrome`](../../engine-vm) out of a mednafen
//! battle save state's libgpu ordering table - a RAM image *is* the
//! frame's display list, so the seats are read out of the queued packet
//! words rather than measured off a screenshot. See
//! `docs/subsystems/battle.md` § battle-screen chrome.
//!
//! ## What the pins say
//!
//! * A chip is one **blue plate run** (`battle_chrome::PLATE_BLUE`): an
//!   8x20 left cap, 16x20 body tiles filling the interior with the final
//!   tile **clipped** to the remainder, and an 8x20 right cap. Total
//!   width is `interior + 16`.
//! * **One shared interior width per cluster** - a chip is sized to the
//!   cluster, not to its own label - and labels are **left-aligned** at
//!   the interior's left edge, four rows down.
//! * The **per-actor diamond** is centred `(228, 70)` with `dx = 44`,
//!   `dy = 32` and interior `48`, which seats its four plates at
//!   `(196, 28)` / `(152, 60)` / `(240, 60)` / `(196, 92)`.
//! * The round-level **`Begin | Run` pair** is centred `(160, 92)` with
//!   `dx = 38` and interior `36` - identical for a solo party and a trio.
//! * A **D-pad glyph** sits at the cluster centre: texels `(0, 112)`,
//!   16x16 through sub-palette 7, drawn 15x15.
//! * An **unavailable command still draws its chip**, carrying a single
//!   `-` glyph in place of the label.
//!
//! One law derives all of it from disc data: each surface is a record of
//! the screen-element placement table at `0x80076C10`, and
//! `pen = (rec.x, rec.y - 2)`, `plate = (rec.x - 8, rec.y - 6)` sized
//! `(rec.w + 16, 20)`.
//!
//! ## The three clusters are four phases
//!
//! Retail runs the clusters in **different phases** and their pinned
//! rects overlap, so it can never show two at once. Which phase a frame
//! is in is [`ChipPhase`], and each one names the seats its chips take:
//!
//! | Retail `ctx[+0x06]` | [`ChipPhase`] | Cluster | Chips |
//! |---|---|---|---|
//! | `0x1E` | `RoundPrompt` | [`CLUSTER_TOP_LEVEL`] | `Begin` \| `Run` |
//! | `0x28` | `CommandRing` | [`CLUSTER_COMMAND`] | `Item` / `Attack` / magic / `Spirit` |
//! | `0x78` | `AttackMode` | [`CLUSTER_COMMAND`] | `Auto` \| `Command` |
//! | `0x6E` | `CommitConfirm` | [`CLUSTER_COMMIT_CONFIRM`] | `Begin` \| `Reselect` |
//!
//! The ring's four arms are the placement table's records `8..=11` in up /
//! left / right / down order, and the attack-mode pair re-uses the same
//! diamond's left and right arms (records `85` / `84`). Every seat here
//! is pinned - there is no invented row.
//!
//! ## The selection cue is the plate, not a tint
//!
//! Every chip packet carries the neutral colour `0x808080` and every label
//! the one glyph palette, highlighted or not - the `koru_strip_forced` and
//! `v0_1_battle_command_submenu` display lists hold `Begin` and `Run`, and
//! all four ring arms, on CLUT `0x7FC4` at `0x808080`. What marks a chip is
//! its **frame style**: with the Battle Command option on its cross-button
//! value (`_DAT_800846C8 != 0`), the menu SM's pre-dispatch block stamps the
//! highlighted arm's text actor `+0x1D = 2` and every other arm `1`
//! (`0x801D0850..0x801D089C` for the Left arm, one block per direction).
//! That byte indexes the widget table: record `1` is the blue plate run
//! (tile-set 3, sub-palette 4) and record `2` the carved-gold one (tile-set
//! 4, sub-palette 12, the row the actor plaque wears). On the option's
//! default, the directional buttons, nothing is highlighted and every chip
//! is blue. [`BattleCommandMenuFrame::cursor`] is that highlight.
//!
//! Geometry is mirrored from `battle_chrome` as literals. The old
//! crate-graph excuse for the copy ("`engine-ui` sits below `engine-vm`")
//! is false - this crate depends on `legaia-engine-vm` and imports it
//! elsewhere - so the mirror is wiring debt, not a constraint;
//! `engine-shell`'s HUD tests pin the two sets equal, which is the only
//! thing that keeps the copy honest until the literals read the kernel.

use crate::{SpriteDraw, TextDraw};
use legaia_ui_formats::title_pak;

// --------------------------------------------------------------- geometry

/// Width of a plate run's left / right cap.
pub const PLATE_CAP_W: i32 = 8;
/// Height of every plate on the battle screen.
pub const PLATE_H: i32 = 20;
/// Width of one body tile; the last tile of a run is clipped to fit.
pub const PLATE_BODY_W: i32 = 16;
/// Rows from a chip's plate top down to its label pen.
pub const CHIP_LABEL_DY: i32 = 4;
/// Screen size the 16x16 D-pad glyph is drawn at.
pub const DPAD_DRAW: u32 = 15;

/// Which arm of a cluster a chip takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipSeat {
    Up,
    Left,
    Right,
    Down,
}

/// A cluster of command chips around a D-pad glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChipCluster {
    /// Screen centre - also the D-pad glyph's centre.
    pub centre: (i32, i32),
    /// Centre-to-chip-centre distance along the horizontal arms.
    pub dx: i32,
    /// Centre-to-chip-centre distance along the vertical arms; `0` when
    /// the cluster has none.
    pub dy: i32,
    /// Interior width every chip in the cluster is built at.
    pub interior_w: i32,
}

/// The per-actor command diamond (`battle_chrome::CLUSTER_COMMAND`).
pub const CLUSTER_COMMAND: ChipCluster = ChipCluster {
    centre: (228, 70),
    dx: 44,
    dy: 32,
    interior_w: 48,
};

/// The round-open `Begin | Run` prompt (`battle_chrome::CLUSTER_TOP_LEVEL`).
///
/// Retail's own labels for the pair are static `SCUS_942.54` rodata the
/// placement records point at before the battle overlay is even loaded
/// (`legaia_ui_formats::battle_ui_strings::{SCUS_BEGIN, SCUS_RUN}`), which is
/// the disc-side proof that this cluster is the round prompt and not a
/// second command row.
pub const CLUSTER_TOP_LEVEL: ChipCluster = ChipCluster {
    centre: (160, 92),
    dx: 38,
    dy: 0,
    interior_w: 36,
};

/// The party-wide commit-confirm `Begin | Reselect` pair
/// (`battle_chrome::CLUSTER_COMMIT_CONFIRM`): the round prompt's centre and
/// D-pad seat, with the wider `48` interior of placement records `0x10` /
/// `0x13`.
pub const CLUSTER_COMMIT_CONFIRM: ChipCluster = ChipCluster {
    centre: (160, 92),
    dx: 44,
    dy: 0,
    interior_w: 48,
};

impl ChipCluster {
    /// On-screen width of one of this cluster's plates.
    pub const fn plate_width(&self) -> i32 {
        self.interior_w + 2 * PLATE_CAP_W
    }

    /// Top-left corner of the plate at `seat`.
    pub const fn plate_origin(&self, seat: ChipSeat) -> (i32, i32) {
        let half = self.plate_width() / 2;
        let (dx, dy) = match seat {
            ChipSeat::Up => (0, -self.dy),
            ChipSeat::Left => (-self.dx, 0),
            ChipSeat::Right => (self.dx, 0),
            ChipSeat::Down => (0, self.dy),
        };
        (self.centre.0 + dx - half, self.centre.1 + dy - PLATE_H / 2)
    }

    /// Label pen for the chip at `seat`: the interior's left edge, four
    /// rows down. Labels are left-aligned in the interior, not centred.
    pub const fn label_seat(&self, seat: ChipSeat) -> (i32, i32) {
        let (x, y) = self.plate_origin(seat);
        (x + PLATE_CAP_W, y + CHIP_LABEL_DY)
    }

    /// The anchor retail's command flow passes the D-pad glyph leaf for this
    /// cluster: eight left of the centre, four above it. The round prompt's
    /// `(160, 92)` gives `(0x98, 0x58)`, the ring's `(228, 70)` `(0xDC, 0x42)`.
    pub const fn dpad_anchor(&self) -> (i16, i16) {
        ((self.centre.0 - 8) as i16, (self.centre.1 - 4) as i16)
    }

    /// The D-pad glyph's drawn rect: the span of the quad
    /// `legaia_engine_battle_vm::battle_party_panel::dpad_glyph` builds at
    /// [`Self::dpad_anchor`].
    pub fn dpad_rect(&self) -> (i32, i32, u32, u32) {
        let (ax, ay) = self.dpad_anchor();
        let q = legaia_engine_battle_vm::battle_party_panel::dpad_glyph(ax, ay);
        let (x0, y0) = q.xy[0];
        let (x1, y1) = q.xy[3];
        (
            i32::from(x0),
            i32::from(y0),
            (x1 - x0) as u32,
            (y1 - y0) as u32,
        )
    }
}

// ---------------------------------------------------------------- seating

/// Which cluster + arm one chip takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandSeat {
    /// A seat on the packet-pinned per-actor diamond.
    Diamond(ChipSeat),
    /// A seat on the pinned round-prompt pair ([`CLUSTER_TOP_LEVEL`]).
    TopLevel(ChipSeat),
    /// A seat on the pinned commit-confirm pair ([`CLUSTER_COMMIT_CONFIRM`]).
    Commit(ChipSeat),
}

impl CommandSeat {
    /// The cluster this seat belongs to.
    pub const fn cluster(self) -> ChipCluster {
        match self {
            Self::Diamond(_) => CLUSTER_COMMAND,
            Self::TopLevel(_) => CLUSTER_TOP_LEVEL,
            Self::Commit(_) => CLUSTER_COMMIT_CONFIRM,
        }
    }

    /// The arm within the cluster.
    pub const fn seat(self) -> ChipSeat {
        match self {
            Self::Diamond(s) | Self::TopLevel(s) | Self::Commit(s) => s,
        }
    }

    /// Plate top-left of this seat.
    pub const fn plate_origin(self) -> (i32, i32) {
        self.cluster().plate_origin(self.seat())
    }

    /// Label pen of this seat.
    pub const fn label_seat(self) -> (i32, i32) {
        self.cluster().label_seat(self.seat())
    }
}

/// Seat of each entry of `battle_input::BattleCommand::MENU`, in that
/// order (`Item`, `Attack`, magic, `Spirit`) - the diamond's up, left,
/// right and down arms, which is the order the placement table's records
/// `8..=11` sit in.
pub const MENU_SEATS: [CommandSeat; 4] = [
    CommandSeat::Diamond(ChipSeat::Up),
    CommandSeat::Diamond(ChipSeat::Left),
    CommandSeat::Diamond(ChipSeat::Right),
    CommandSeat::Diamond(ChipSeat::Down),
];

/// Seat of each entry of `battle_input::RoundChoice::PROMPT` (`Begin`,
/// `Run`) - the round prompt's pinned left / right pair.
pub const ROUND_PROMPT_SEATS: [CommandSeat; 2] = [
    CommandSeat::TopLevel(ChipSeat::Left),
    CommandSeat::TopLevel(ChipSeat::Right),
];

/// Seat of each entry of `battle_input::CommitChoice::PROMPT` (`Begin`,
/// `Reselect`) - the commit-confirm pair's left / right chips.
pub const COMMIT_CONFIRM_SEATS: [CommandSeat; 2] = [
    CommandSeat::Commit(ChipSeat::Left),
    CommandSeat::Commit(ChipSeat::Right),
];

/// Seat of each entry of `battle_input::AttackMode::PROMPT` (`Auto`,
/// `Command`) - the diamond's own left / right arms, which is where the
/// placement records `85` / `84` put them.
pub const ATTACK_MODE_SEATS: [CommandSeat; 2] = [
    CommandSeat::Diamond(ChipSeat::Left),
    CommandSeat::Diamond(ChipSeat::Right),
];

/// Which selection surface a frame is drawing - the port's mirror of
/// retail's flow byte `ctx[+0x06]` for the three states that put chips up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChipPhase {
    /// Retail `0x1E` - the round-open `Begin | Run` prompt.
    RoundPrompt,
    /// Retail `0x28` - the four-arm command ring.
    #[default]
    CommandRing,
    /// Retail `0x78` - the `Auto | Command` attack-mode prompt.
    AttackMode,
    /// Retail `0x6E` - the party-wide `Begin | Reselect` commit confirm.
    CommitConfirm,
}

impl ChipPhase {
    /// The seats this phase's chips take, in chip order.
    pub const fn seats(self) -> &'static [CommandSeat] {
        match self {
            Self::RoundPrompt => &ROUND_PROMPT_SEATS,
            Self::CommandRing => &MENU_SEATS,
            Self::AttackMode => &ATTACK_MODE_SEATS,
            Self::CommitConfirm => &COMMIT_CONFIRM_SEATS,
        }
    }

    /// The cluster whose centre carries this phase's D-pad glyph.
    /// Retail draws it every frame of all four states - at `(152, 84)` for
    /// the round prompt (`801d102c`) and the commit confirm (`801d3024`), and
    /// `(220, 62)` for the ring and the attack-mode prompt (`801d1188` /
    /// `801d16e8`).
    pub const fn cluster(self) -> ChipCluster {
        match self {
            Self::RoundPrompt => CLUSTER_TOP_LEVEL,
            Self::CommandRing | Self::AttackMode => CLUSTER_COMMAND,
            Self::CommitConfirm => CLUSTER_COMMIT_CONFIRM,
        }
    }
}

// ------------------------------------------------------------ atlas rects

/// Where the chip pieces sit in a host's sprite atlas.
///
/// The plate 3-slice is the battle chrome's own blue row; the D-pad glyph
/// is the same `(0, 112)` cell the arts-input screen draws
/// ([`title_pak::OVERLAY_SYSTEM_UI_ARTS_DPAD`]), which is why both
/// clusters can share one baked atlas cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandChipAtlas {
    pub plate_cap_l: (u32, u32, u32, u32),
    pub plate_body: (u32, u32, u32, u32),
    pub plate_cap_r: (u32, u32, u32, u32),
    pub dpad: (u32, u32, u32, u32),
    /// The highlighted chip's plate 3-slice (left cap, body, right cap):
    /// widget record `2`'s carved-gold run. `None` on a host whose atlas
    /// carries no gold row - the highlighted chip then stays blue.
    pub highlight: Option<PlateRun>,
}

/// One plate run's atlas cells: left cap, body tile, right cap.
pub type PlateRun = [(u32, u32, u32, u32); 3];

impl CommandChipAtlas {
    /// The pieces at their natural system-UI sheet coordinates, which is
    /// also where `engine-core`'s baked atlas seats every one of them but
    /// the gold row (the bake re-seats it; hosts hand theirs to
    /// [`Self::from_battle_chrome`]).
    pub const SHEET: Self = Self {
        plate_cap_l: title_pak::OVERLAY_SYSTEM_UI_BATTLE_PLATE_CAP_L,
        plate_body: title_pak::OVERLAY_SYSTEM_UI_BATTLE_PLATE_BODY,
        plate_cap_r: title_pak::OVERLAY_SYSTEM_UI_BATTLE_PLATE_CAP_R,
        dpad: title_pak::OVERLAY_SYSTEM_UI_ARTS_DPAD,
        highlight: Some([
            title_pak::OVERLAY_SYSTEM_UI_TAB_CAP_L,
            title_pak::OVERLAY_SYSTEM_UI_TAB_BODY,
            title_pak::OVERLAY_SYSTEM_UI_TAB_CAP_R,
        ]),
    };

    /// The pieces as a [`crate::BattleChromeRects`] carries them, keeping
    /// the shared D-pad cell, with the host's gold plate run for the
    /// highlighted chip.
    pub fn from_battle_chrome(r: &crate::BattleChromeRects, highlight: Option<PlateRun>) -> Self {
        Self {
            plate_cap_l: r.plate_cap_l,
            plate_body: r.plate_body,
            plate_cap_r: r.plate_cap_r,
            dpad: title_pak::OVERLAY_SYSTEM_UI_ARTS_DPAD,
            highlight,
        }
    }

    /// The plate run a chip draws: the gold run under the highlight when
    /// the atlas has one, the blue run otherwise.
    fn run(&self, highlighted: bool) -> PlateRun {
        match self.highlight {
            Some(gold) if highlighted => gold,
            _ => [self.plate_cap_l, self.plate_body, self.plate_cap_r],
        }
    }
}

// ------------------------------------------------------------------ frame

/// One chip of the command menu.
#[derive(Clone, Copy, Debug)]
pub struct CommandChipView<'a> {
    /// The command's menu label.
    pub label: &'a str,
    /// `false` draws the chip with a single `-` in place of the label -
    /// retail keeps the plate and drops the word.
    pub enabled: bool,
}

/// Borrow a host's owned `(label, enabled)` chip list as the views the
/// cluster builders take. The labels are owned because the ring's element
/// chip is the member's Ra-Seru name off the disc (or `-`), not a fixed
/// word (`engine-battle-hud::battle_command_chips`).
pub fn command_chip_views(chips: &[(String, bool)]) -> Vec<CommandChipView<'_>> {
    chips
        .iter()
        .map(|(label, enabled)| CommandChipView {
            label: label.as_str(),
            enabled: *enabled,
        })
        .collect()
}

/// Everything the cluster draws from. Hosts project their live command
/// session into this; `chips` is in the order the phase's own chip list
/// carries and is seated by [`ChipPhase::seats`].
#[derive(Clone, Copy, Debug)]
pub struct BattleCommandMenuFrame<'a> {
    pub chips: &'a [CommandChipView<'a>],
    /// Index of the **highlighted** chip - the arm retail's cross-button
    /// command entry has stamped frame style `2` (the gold plate). `None`
    /// under the directional-buttons entry, where no arm is highlighted
    /// and a direction press commits its arm outright.
    pub cursor: Option<usize>,
    /// Which selection surface these chips belong to.
    pub phase: ChipPhase,
    /// Each chip's offset from its seat this frame, in chip order - the
    /// open glide of a cluster whose records spawn at seat A
    /// (`engine-battle-hud::battle_chip_offsets`: the round prompt's
    /// `Begin` and `Run` unfold from the cluster centre). Zero at rest.
    pub offsets: [(i32, i32); 4],
    /// Chips the frame does not draw: a cluster leaving the screen on a
    /// sub-draw step whose list re-raises only some of its arms
    /// (`engine-battle-hud::battle_leaving_command_chips` - the arm the
    /// player chose goes to the breadcrumb trail as another record, and the
    /// handle reset took the rest). All `false` for a cluster at rest.
    pub hidden: [bool; 4],
    /// Draw the D-pad glyph. The menu SM leaves before its state arm - the
    /// glyph's emitter - while any widget glide is in flight, so a cluster
    /// still unfolding shows none
    /// (`engine-battle-hud::battle_chip_dpad_visible`).
    pub dpad: bool,
}

impl BattleCommandMenuFrame<'_> {
    /// Whether chip `i` is left out of this frame ([`Self::hidden`]).
    pub fn chip_hidden(&self, i: usize) -> bool {
        self.hidden.get(i).copied().unwrap_or(false)
    }
}

/// Modulation colour of every chip plate and of the D-pad glyph: the
/// packets' own `0x808080`, the texel unchanged. Highlighted, idle and
/// unavailable chips all carry it.
pub const CHIP_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
/// Label ink of every chip, the `-` of an unavailable command included:
/// one glyph palette for the whole cluster - the font's tier-7 CLUT, whose
/// ink reads `(206, 206, 206)` on retail's screen
/// (`v0_1_battle_command_submenu`'s `Item` / `Attack` / `Spirit`), the
/// battle strip's [`READOUT_NORMAL`](crate::READOUT_NORMAL).
pub const LABEL_INK: [f32; 4] = crate::READOUT_NORMAL;

// --------------------------------------------------------------- builders

/// Compose one plate run: a left cap at `x`, body tiles filling
/// `interior_w` with the **last tile clipped** to the remainder, and a
/// closing right cap. The clipped final tile is the retail behaviour, not
/// a rounding of it.
pub fn plate_run(
    atlas: &CommandChipAtlas,
    x: i32,
    y: i32,
    interior_w: i32,
    color: [f32; 4],
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    plate_run_of(
        atlas.run(false),
        (x, y),
        interior_w,
        color,
        stage_origin,
        stage_scale,
    )
}

/// [`plate_run`] over an explicit cap / body / cap triple.
fn plate_run_of(
    [cap_l, body, cap_r]: PlateRun,
    (x, y): (i32, i32),
    interior_w: i32,
    color: [f32; 4],
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    let scale = stage_scale.max(1);
    let mut out = Vec::new();
    let mut blit = |src: (u32, u32, u32, u32), bx: i32, w: i32| {
        out.push(SpriteDraw {
            dst: (
                stage_origin.0 + bx * scale as i32,
                stage_origin.1 + y * scale as i32,
                w as u32 * scale,
                PLATE_H as u32 * scale,
            ),
            src: (src.0, src.1, w as u32, PLATE_H as u32),
            color,
        });
    };
    blit(cap_l, x, PLATE_CAP_W);
    let interior_x = x + PLATE_CAP_W;
    let mut done = 0;
    while done < interior_w {
        let w = PLATE_BODY_W.min(interior_w - done);
        blit(body, interior_x + done, w);
        done += w;
    }
    blit(cap_r, interior_x + interior_w, PLATE_CAP_W);
    out
}

/// Every chip of the cluster as one piece for the widescreen UI layout, its
/// plate and its label: `draws` are the cluster's sprites and labels as
/// built and `runs` the runs the two builders pushed over it, plates first
/// ([`chip_plate_runs`], [`battle_command_chip_text`]). `off` is how far each
/// chip's off-stage seat stands from its seat, `0` for a chip with none;
/// `flight` a chip on the stage the whole way, by its index and the offset
/// it set out from (the chosen arm's, back from the breadcrumb trail).
///
/// The draws are named by their run and not by where they stand: two chips'
/// rows cross while one slides, and a draw taken by the nearer chip tore the
/// other's plate for the frames they did.
pub fn chip_glides(
    frame: &BattleCommandMenuFrame<'_>,
    off: [i32; 4],
    flight: Option<(usize, (i32, i32))>,
    draws: &[TextDraw],
    runs: &crate::hud_stack::StackRuns,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<crate::ui_layout::Glide> {
    use crate::ui_layout::{Glide, SideSlide, glide_members};
    let s = stage_scale.max(1) as i32;
    let width = frame.phase.cluster().plate_width();
    let shown: Vec<usize> = (0..frame.chips.len().min(frame.phase.seats().len()))
        .filter(|&i| !frame.chip_hidden(i))
        .collect();
    let n = shown.len();
    let of_run = |r: usize| {
        runs.get(r)
            .and_then(|r| draws.get(r.start as usize..r.end as usize))
            .unwrap_or_default()
    };
    shown
        .iter()
        .enumerate()
        .filter_map(|(at, &i)| {
            let (x, y) = frame.phase.seats().get(i)?.plate_origin();
            let (dx, dy) = frame.offsets.get(i).copied().unwrap_or((0, 0));
            // The plates run from the last chip to the first; a host with no
            // atlas has only the labels.
            let (plate, label) = if runs.len() < 2 * n {
                (&[][..], of_run(at))
            } else {
                (of_run(n - 1 - at), of_run(n + at))
            };
            let own = || plate.iter().chain(label);
            let members = glide_members(own());
            let seat = |(ox, oy): (i32, i32)| [x + ox, y + oy, width, PLATE_H];
            if let Some((_, from)) = flight.filter(|f| f.0 == i) {
                return Some(Glide {
                    drawn: seat((dx, dy)),
                    from: seat(from),
                    to: seat((0, 0)),
                    members,
                    side: None,
                });
            }
            // The columns the chip takes at rest, a label past its plate
            // included.
            let columns = own().fold([x, x + width], |[l, r], d| {
                let x0 = d.dst.0 - stage_origin.0;
                [
                    l.min(x0.div_euclid(s) - dx),
                    r.max((x0 + d.dst.2 as i32 + s - 1).div_euclid(s) - dx),
                ]
            });
            let side = off
                .get(i)
                .filter(|o| **o != 0)
                .and_then(|&off| SideSlide::new(columns, dx, off));
            Some(Glide::sliding(seat((0, 0)), members, side))
        })
        .collect()
}

/// The command cluster's sprite half: one plate run per chip, plus the
/// D-pad glyph at the centre of each cluster that has a chip on it.
///
/// `stage_origin` / `stage_scale` follow the same convention as the rest
/// of this crate's chrome builders: stage pixels on the canonical 320x240
/// stage, multiplied out to the surface.
pub fn battle_command_chip_sprites(
    atlas: &CommandChipAtlas,
    frame: &BattleCommandMenuFrame<'_>,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    let scale = stage_scale.max(1);
    let mut out: Vec<SpriteDraw> = Vec::new();
    let seats = frame.phase.seats();
    let mut any = false;
    // The later chip is drawn first ([`chip_plate_rect`]): an earlier
    // chip's plate lands over it where the two overlap.
    for (i, _) in frame.chips.iter().enumerate().rev() {
        let Some(seat) = seats.get(i).copied().filter(|_| !frame.chip_hidden(i)) else {
            continue;
        };
        any = true;
        // Frame style 2 (gold) on the highlighted arm, 1 (blue) on the rest.
        let (px, py) = seat.plate_origin();
        let (dx, dy) = frame.offsets.get(i).copied().unwrap_or((0, 0));
        out.extend(plate_run_of(
            atlas.run(frame.cursor == Some(i)),
            (px + dx, py + dy),
            seat.cluster().interior_w,
            CHIP_COLOR,
            stage_origin,
            stage_scale,
        ));
    }
    // The D-pad glyph sits at the centre of whichever cluster this
    // phase is drawing - retail draws exactly one, every frame of all
    // three selection states.
    if any && frame.dpad {
        let (dx, dy, dw, dh) = frame.phase.cluster().dpad_rect();
        out.push(SpriteDraw {
            dst: (
                stage_origin.0 + dx * scale as i32,
                stage_origin.1 + dy * scale as i32,
                dw * scale,
                dh * scale,
            ),
            // The leaf's quad runs its UVs `0..16` over fifteen pixels, so
            // the whole sixteen-texel cell is squeezed into the seat. The
            // mednafen command-menu frames agree with that squeeze to three
            // pixels of the glyph; a 15x15 one-to-one crop costs eighty.
            src: atlas.dpad,
            // Under the PCSX-Redux instrument that emulator's walk reads the
            // cell's top-left 15x15 texels one to one
            // (`ui_tint::ALPHA_WALKED_QUAD`, the text shader's `sprite_uv`).
            color: [
                CHIP_COLOR[0],
                CHIP_COLOR[1],
                CHIP_COLOR[2],
                legaia_render_kernels::ui_tint::ALPHA_WALKED_QUAD,
            ],
        });
    }
    out
}

/// Seat of the red cross-out X over the command ring's Ra-Seru chip: the
/// anchor retail's phase-`0x28` arm passes `FUN_801DBC30` (`0xF8`, `0x42`
/// at `0x801D12D4` / `0x801D12F0`) - the right arm's placement record, so
/// `plate + (8, 6)` of [`MENU_SEATS`]`[2]`. The Curse plate
/// (`FUN_801DBEC4(0xF8, 0x42)` at `0x801D135C`) takes the same anchor.
pub const RASERU_MARK_ANCHOR: (i16, i16) = (0xF8, 0x42);

/// Seat of the Rot stamp over the ring's Attack chip: `FUN_801DBD04(0xA0,
/// 0x42)` at `0x801D1328` - the left arm's record, `plate + (8, 6)` of
/// [`MENU_SEATS`]`[1]`.
pub const ATTACK_MARK_ANCHOR: (i16, i16) = (0xA0, 0x42);

/// Seat of the cross-out X over the ring's Item chip: `FUN_801DBC30(0xCC,
/// 0x22)` at `0x801D12D4` - the top arm's record, `plate + (8, 6)` of
/// [`MENU_SEATS`]`[0]`.
pub const ITEM_MARK_ANCHOR: (i16, i16) = (0xCC, 0x22);

/// Which marks the command ring wears this frame - one type from
/// `engine-vm`, so `engine-core`'s `battle_hud::battle_ring_marks` hands it to
/// this builder with no per-host copy.
use legaia_engine_battle_vm::battle_party_panel::RingMarks;

/// One ring mark from a [`legaia_engine_battle_vm::battle_party_panel::StripQuad`]:
/// the quad's screen span (inclusive corners, so `x1 - x0 + 1` wide), drawn
/// from the whole atlas cell `src` - the stretch the quad's texel span
/// implies is the stretch the sprite's `dst / src` ratio reproduces.
pub fn mark_sprite(
    src: (u32, u32, u32, u32),
    q: legaia_engine_battle_vm::battle_party_panel::StripQuad,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> SpriteDraw {
    let scale = stage_scale.max(1);
    let (x0, y0) = (i32::from(q.xy[0].0), i32::from(q.xy[0].1));
    let w = (i32::from(q.xy[1].0) - x0 + 1).max(1) as u32;
    let h = (i32::from(q.xy[2].1) - y0 + 1).max(1) as u32;
    SpriteDraw {
        dst: (
            stage_origin.0 + x0 * scale as i32,
            stage_origin.1 + y0 * scale as i32,
            w * scale,
            h * scale,
        ),
        src,
        color: CHIP_COLOR,
    }
}

/// The red cross-out X at chip anchor `anchor`, as one sprite out of the
/// host's chrome atlas (`src` = [`crate::BattleChromeRects::cross_out`]).
///
/// The quad's screen and texel spans are
/// `legaia_engine_battle_vm::battle_party_panel::cross_out_mark`'s - the port of
/// `FUN_801DBC30` - so the mark is drawn 1:1 over `x-8 ..= x+0x37`,
/// `y-4 ..= y+0xB`. It rides the chip sprites' list and draws after them, so
/// it lands on top of the plate on both hosts.
pub fn cross_out_mark_sprite(
    src: (u32, u32, u32, u32),
    anchor: (i16, i16),
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> SpriteDraw {
    let q = legaia_engine_battle_vm::battle_party_panel::cross_out_mark(anchor.0, anchor.1);
    let mut s = mark_sprite(src, q, stage_origin, stage_scale);
    // A 1:1 blit: never sample past the cell.
    let scale = stage_scale.max(1);
    let (w, h) = (s.dst.2 / scale, s.dst.3 / scale);
    s.src = (src.0, src.1, w.min(src.2), h.min(src.3));
    s
}

/// The Rot stamp over the ring's Attack chip (`FUN_801DBD04`): the 32x24
/// cell `src` ([`crate::BattleChromeRects::rot_stamp`]) stretched over the
/// chip's 64x16 span, as retail's quad stretches its texels.
pub fn rot_stamp_sprite(
    src: (u32, u32, u32, u32),
    anchor: (i16, i16),
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> SpriteDraw {
    let q = legaia_engine_battle_vm::battle_party_panel::rot_stamp_on_chip(anchor.0, anchor.1);
    mark_sprite(src, q, stage_origin, stage_scale)
}

/// The Curse plate over the ring's Magic chip (`FUN_801DBEC4`): the 64x16
/// cell `src` ([`crate::BattleChromeRects::curse_plate`]) drawn 1:1.
pub fn curse_plate_sprite(
    src: (u32, u32, u32, u32),
    anchor: (i16, i16),
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> SpriteDraw {
    let q = legaia_engine_battle_vm::battle_party_panel::curse_plate_on_chip(anchor.0, anchor.1);
    mark_sprite(src, q, stage_origin, stage_scale)
}

/// The command menu's sprite half for one frame, marks included: the chip
/// plates and D-pad glyph ([`battle_command_chip_sprites`]) and then every
/// mark `marks` raises, after them, so each lands on top of its plate.
///
/// Both play hosts draw the menu through this one call - the native window's
/// battle chrome pass (`window/hud.rs`) and the browser play page's
/// (`play_battle.rs`) - and both pass `engine-core`'s
/// `battle_hud::battle_ring_marks`. The marks are four tests in retail's
/// phase-`0x28` arm (see [`RingMarks`]), each posting one quad through
/// `FUN_8003D2C4(*0x1F8003F4, prim)` - the ordering table's base entry (the
/// emitters' `lw a0, 0xE0(a0)` off `0x1F800314`). That linker is a head
/// insert: it swaps the entry's 24-bit next pointer into the prim and points
/// the entry at the prim, each word keeping its own top byte
/// (`0x8003D2CC..0x8003D2F4`). So the GPU walks the **last** posted mark
/// **first**, and the sprites here are pushed in the reverse of
/// retail's call order - Curse, Rot, then the two crosses - which keeps the
/// Ra-Seru X on top of the Curse plate that shares its anchor. That the marks
/// land over the plates is the port's order; the plates are text actors on a
/// different entry, and their relative order is not pinned here. A host whose
/// atlas skipped a mark's bake (its rect `None`) draws the plates and no
/// mark.
///
/// `highlight_plate` is the host atlas's carved-gold plate run (the
/// `tab_*` cells), which the highlighted chip wears
/// ([`CommandChipAtlas::highlight`]).
pub fn battle_command_menu_sprites(
    rects: &crate::BattleChromeRects,
    highlight_plate: Option<PlateRun>,
    frame: &BattleCommandMenuFrame<'_>,
    marks: RingMarks,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    let mut out = battle_command_chip_sprites(
        &CommandChipAtlas::from_battle_chrome(rects, highlight_plate),
        frame,
        stage_origin,
        stage_scale,
    );
    if marks.magic_cursed
        && let Some(src) = rects.curse_plate
    {
        out.push(curse_plate_sprite(
            src,
            RASERU_MARK_ANCHOR,
            stage_origin,
            stage_scale,
        ));
    }
    if marks.attack_rotted
        && let Some(src) = rects.rot_stamp
    {
        out.push(rot_stamp_sprite(
            src,
            ATTACK_MARK_ANCHOR,
            stage_origin,
            stage_scale,
        ));
    }
    if let Some(src) = rects.cross_out {
        for (on, anchor) in [
            (marks.raseru_forbidden, RASERU_MARK_ANCHOR),
            (marks.item_forbidden, ITEM_MARK_ANCHOR),
        ] {
            if on {
                out.push(cross_out_mark_sprite(
                    src,
                    anchor,
                    stage_origin,
                    stage_scale,
                ));
            }
        }
    }
    out
}

/// Chip `i`'s plate this frame in stage pixels, `(x0, y0, x1, y1)` with the
/// far edges exclusive: its seat's plate run moved by the chip's glide
/// offset.
///
/// The chips are text actors that queue their plate and then their label
/// into one ordering-table slot, chip by chip, and the later chip walks
/// first. `gaza2_card_first_menu`'s table, taken while `Begin` and `Run`
/// unfold from the cluster centre, holds `Run`'s plate pieces and glyphs
/// ahead of `Begin`'s: `Begin`'s plate covers the left of `Run`'s, label
/// and all. So the plates are drawn last chip first, and each label is cut
/// where an earlier chip's plate lies over it ([`battle_command_chip_text`]).
/// Apart, the chips never overlap and the order shows nowhere.
pub fn chip_plate_rect(
    frame: &BattleCommandMenuFrame<'_>,
    i: usize,
) -> Option<(i32, i32, i32, i32)> {
    let seat = frame
        .phase
        .seats()
        .get(i)
        .copied()
        .filter(|_| !frame.chip_hidden(i))?;
    let (px, py) = seat.plate_origin();
    let (dx, dy) = frame.offsets.get(i).copied().unwrap_or((0, 0));
    let w = seat.cluster().interior_w + 2 * PLATE_CAP_W;
    Some((px + dx, py + dy, px + dx + w, py + dy + PLATE_H))
}

/// Cut a glyph cell `(x, y, w, h)` (stage pixels) and its atlas source
/// against the plates drawn over it: a plate spanning the cell's rows hides
/// the columns it covers. Returns the visible span, or `None` when a plate
/// hides it whole. A plate standing inside the cell's columns leaves both
/// ends showing; the glyph is kept whole then, as no unfolding cluster puts
/// a plate there.
fn clip_glyph_under(
    mut cell: (i32, i32, i32, i32),
    mut src_x: u32,
    over: &[(i32, i32, i32, i32)],
) -> Option<((i32, i32, i32, i32), u32)> {
    for &(x0, y0, x1, y1) in over {
        let (cx, cy, cw, ch) = cell;
        if y0 > cy || y1 < cy + ch || x1 <= cx || x0 >= cx + cw {
            continue;
        }
        if x0 <= cx && x1 >= cx + cw {
            return None;
        }
        if x0 <= cx {
            let cut = x1 - cx;
            cell = (cx + cut, cy, cw - cut, ch);
            src_x += cut as u32;
        } else if x1 >= cx + cw {
            cell = (cx, cy, x0 - cx, ch);
        }
    }
    Some((cell, src_x))
}

/// Each chip's plate in the cluster's sprite list ([`battle_command_chip_sprites`],
/// built at index `at` of its own list) as a [`crate::hud_stack::StackRun`]
/// of the chip's `keys` entry. The glyph and the marks drawn after the plates
/// go with the last.
pub fn chip_plate_runs(
    out: &mut crate::hud_stack::StackRuns,
    frame: &BattleCommandMenuFrame<'_>,
    keys: [u8; 4],
    at: usize,
) {
    let tiles = (frame.phase.cluster().interior_w + PLATE_BODY_W - 1) / PLATE_BODY_W;
    let n = 2 + tiles as usize;
    let mut from = at;
    for i in (0..frame.chips.len().min(frame.phase.seats().len())).rev() {
        if frame.chip_hidden(i) {
            continue;
        }
        out.push(crate::hud_stack::StackRun::new(
            keys.get(i).copied().unwrap_or(u8::MAX),
            true,
            from..from + n,
        ));
        from += n;
    }
}

/// The command cluster's text half: each chip's label left-aligned in its
/// interior, or a single `-` when the command cannot be chosen, cut where
/// an earlier chip's plate lies over it ([`chip_plate_rect`]). Each label is
/// pushed onto `runs` as one of its `keys` entry, the list starting at index
/// `at` of its own.
pub fn battle_command_chip_text(
    font: &legaia_font::Font,
    frame: &BattleCommandMenuFrame<'_>,
    keys: [u8; 4],
    runs: &mut crate::hud_stack::StackRuns,
    at: usize,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<TextDraw> {
    let scale = stage_scale.max(1) as i32;
    let mut out: Vec<TextDraw> = Vec::new();
    let seats = frame.phase.seats();
    for (i, chip) in frame.chips.iter().enumerate() {
        let Some(seat) = seats.get(i).copied().filter(|_| !frame.chip_hidden(i)) else {
            continue;
        };
        let ink = LABEL_INK;
        let text = if chip.enabled { chip.label } else { "-" };
        let layout = font.layout_ascii(text);
        let (lx, ly) = seat.label_seat();
        let (dx, dy) = frame.offsets.get(i).copied().unwrap_or((0, 0));
        let from = out.len();
        let over: Vec<_> = (0..i).filter_map(|j| chip_plate_rect(frame, j)).collect();
        for g in &layout.glyphs {
            let cell = (
                lx + dx + g.dst_x,
                ly + dy + g.dst_y,
                g.width as i32,
                g.height as i32,
            );
            let Some(((cx, cy, cw, ch), src_x)) = clip_glyph_under(cell, g.atlas_x, &over) else {
                continue;
            };
            out.push(TextDraw {
                dst: (
                    stage_origin.0 + cx * scale,
                    stage_origin.1 + cy * scale,
                    cw as u32 * scale as u32,
                    ch as u32 * scale as u32,
                ),
                src: (src_x, g.atlas_y, cw as u32, ch as u32),
                color: ink,
            });
        }
        runs.push(crate::hud_stack::StackRun::new(
            keys.get(i).copied().unwrap_or(u8::MAX),
            false,
            at + from..at + out.len(),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chip_text(
        font: &legaia_font::Font,
        frame: &BattleCommandMenuFrame<'_>,
        origin: (i32, i32),
        scale: u32,
    ) -> Vec<TextDraw> {
        battle_command_chip_text(
            font,
            frame,
            [0; 4],
            &mut Default::default(),
            0,
            origin,
            scale,
        )
    }

    fn chips(n: usize) -> Vec<CommandChipView<'static>> {
        const LABELS: [&str; 4] = ["Item", "Attack", "Meta", "Spirit"];
        (0..n)
            .map(|i| CommandChipView {
                label: LABELS[i % LABELS.len()],
                enabled: true,
            })
            .collect()
    }

    fn ring<'a>(chips: &'a [CommandChipView<'a>], cursor: usize) -> BattleCommandMenuFrame<'a> {
        BattleCommandMenuFrame {
            chips,
            cursor: Some(cursor),
            phase: ChipPhase::CommandRing,
            offsets: [(0, 0); 4],
            hidden: [false; 4],
            dpad: true,
        }
    }

    /// Every seat of the per-actor diamond, against the packet-pinned
    /// values `crate::battle_chrome` carries.
    #[test]
    fn command_diamond_reproduces_the_submenu_capture() {
        let c = CLUSTER_COMMAND;
        assert_eq!(c.plate_origin(ChipSeat::Up), (196, 28));
        assert_eq!(c.plate_origin(ChipSeat::Left), (152, 60));
        assert_eq!(c.plate_origin(ChipSeat::Right), (240, 60));
        assert_eq!(c.plate_origin(ChipSeat::Down), (196, 92));
        assert_eq!(c.label_seat(ChipSeat::Up), (204, 32));
        assert_eq!(c.label_seat(ChipSeat::Left), (160, 64));
        assert_eq!(c.label_seat(ChipSeat::Down), (204, 96));
        assert_eq!(c.dpad_rect(), (220, 62, 15, 15));
        assert_eq!(c.plate_width(), 64);
    }

    #[test]
    fn the_raseru_mark_sits_on_the_right_arm_record() {
        let (px, py) = MENU_SEATS[2].plate_origin();
        assert_eq!(
            (px + 8, py + 6),
            (
                i32::from(RASERU_MARK_ANCHOR.0),
                i32::from(RASERU_MARK_ANCHOR.1)
            )
        );
        let s = cross_out_mark_sprite((0, 48, 64, 16), RASERU_MARK_ANCHOR, (0, 0), 1);
        assert_eq!(s.dst, (240, 62, 64, 16), "x-8..=x+0x37, y-4..=y+0xB");
        assert_eq!(s.src, (0, 48, 64, 16));
    }

    /// The one menu builder both hosts call: the plates alone without the
    /// bit, the plates plus the X - last, so on top - with it, and no X from
    /// a host whose atlas has no cross-out cell.
    #[test]
    fn the_menu_builder_appends_the_cross_out_only_under_the_bit() {
        let c = chips(4);
        let frame = ring(&c, 0);
        let baked = crate::BattleChromeRects {
            cross_out: Some((0, 96, 64, 16)),
            ..Default::default()
        };
        let plates = battle_command_chip_sprites(
            &CommandChipAtlas::from_battle_chrome(&baked, None),
            &frame,
            (5, 9),
            3,
        );
        let dbg = |v: &[SpriteDraw]| format!("{v:?}");
        let raseru = RingMarks {
            raseru_forbidden: true,
            ..Default::default()
        };
        let off =
            battle_command_menu_sprites(&baked, None, &frame, RingMarks::default(), (5, 9), 3);
        assert_eq!(dbg(&off), dbg(&plates), "no bit, no mark");
        let on = battle_command_menu_sprites(&baked, None, &frame, raseru, (5, 9), 3);
        assert_eq!(on.len(), plates.len() + 1);
        assert_eq!(dbg(&on[..plates.len()]), dbg(&plates));
        let mark = cross_out_mark_sprite((0, 96, 64, 16), RASERU_MARK_ANCHOR, (5, 9), 3);
        assert_eq!(dbg(&on[plates.len()..]), dbg(&[mark]), "the X draws last");
        let unbaked = crate::BattleChromeRects::default();
        let bare = battle_command_menu_sprites(&unbaked, None, &frame, raseru, (5, 9), 3);
        assert_eq!(bare.len(), plates.len(), "no atlas cell, no mark");
    }

    /// The other two anchors are the other arms' records, `plate + (8, 6)`.
    #[test]
    fn every_mark_anchor_sits_on_its_arm_record() {
        for (seat, anchor) in [
            (0, ITEM_MARK_ANCHOR),
            (1, ATTACK_MARK_ANCHOR),
            (2, RASERU_MARK_ANCHOR),
        ] {
            let (px, py) = MENU_SEATS[seat].plate_origin();
            assert_eq!(
                (px + 8, py + 6),
                (i32::from(anchor.0), i32::from(anchor.1)),
                "seat {seat}"
            );
        }
    }

    /// The Rot stamp squeezes its 32x24 cell into the chip's 64x16 span and
    /// the Curse plate is a 1:1 64x16 blit - both over `x-8 ..= x+0x37`.
    #[test]
    fn status_marks_cover_their_chip_span() {
        let rot = rot_stamp_sprite((64, 64, 32, 24), ATTACK_MARK_ANCHOR, (0, 0), 1);
        assert_eq!(rot.dst, (0x98, 0x3E, 64, 16));
        assert_eq!(rot.src, (64, 64, 32, 24));
        let curse = curse_plate_sprite((0, 64, 64, 16), RASERU_MARK_ANCHOR, (0, 0), 2);
        assert_eq!(curse.dst, (0xF0 * 2, 0x3E * 2, 128, 32));
        assert_eq!(curse.src, (0, 64, 64, 16));
    }

    /// Retail posts Rot then Curse onto one head-linked ordering-table
    /// entry, so the builder paints them Curse first, and the crosses after
    /// both; a mark whose cell was not baked is skipped on its own.
    #[test]
    fn status_marks_paint_in_reverse_post_order() {
        let c = chips(4);
        let frame = ring(&c, 0);
        let rects = crate::BattleChromeRects {
            cross_out: Some((0, 48, 64, 16)),
            rot_stamp: Some((64, 64, 32, 24)),
            curse_plate: Some((0, 64, 64, 16)),
            ..Default::default()
        };
        let all = RingMarks {
            item_forbidden: true,
            raseru_forbidden: true,
            attack_rotted: true,
            magic_cursed: true,
        };
        let plates =
            battle_command_menu_sprites(&rects, None, &frame, RingMarks::default(), (0, 0), 1);
        let on = battle_command_menu_sprites(&rects, None, &frame, all, (0, 0), 1);
        let srcs: Vec<_> = on[plates.len()..]
            .iter()
            .map(|s| (s.src.0, s.src.1, s.dst.0))
            .collect();
        assert_eq!(
            srcs,
            vec![(0, 64, 0xF0), (64, 64, 0x98), (0, 48, 0xF0), (0, 48, 0xC4)],
        );
        let no_rot = crate::BattleChromeRects {
            rot_stamp: None,
            ..rects
        };
        let rotted = RingMarks {
            attack_rotted: true,
            ..Default::default()
        };
        let bare = battle_command_menu_sprites(&no_rot, None, &frame, rotted, (0, 0), 1);
        assert_eq!(bare.len(), plates.len(), "no Rot cell, no stamp");
    }

    /// Each cluster hands the D-pad leaf the anchor retail's command flow
    /// passes it, and the drawn rect is that leaf's quad.
    #[test]
    fn the_dpad_glyph_is_the_leafs_quad_at_retails_anchor() {
        use legaia_engine_battle_vm::battle_party_panel::{
            DPAD_ANCHOR_PROMPT, DPAD_ANCHOR_RING, dpad_glyph,
        };
        for (c, anchor) in [
            (CLUSTER_TOP_LEVEL, DPAD_ANCHOR_PROMPT),
            (CLUSTER_COMMIT_CONFIRM, DPAD_ANCHOR_PROMPT),
            (CLUSTER_COMMAND, DPAD_ANCHOR_RING),
        ] {
            assert_eq!(c.dpad_anchor(), anchor);
            let q = dpad_glyph(anchor.0, anchor.1);
            let (x, y, w, h) = c.dpad_rect();
            assert_eq!((x as i16, y as i16), q.xy[0]);
            assert_eq!((x as i16 + w as i16, y as i16 + h as i16), q.xy[3]);
        }
    }

    #[test]
    fn top_level_pair_reproduces_the_begin_run_capture() {
        let c = CLUSTER_TOP_LEVEL;
        assert_eq!(c.plate_origin(ChipSeat::Left), (96, 82));
        assert_eq!(c.plate_origin(ChipSeat::Right), (172, 82));
        assert_eq!(c.label_seat(ChipSeat::Left), (104, 86));
        assert_eq!(c.label_seat(ChipSeat::Right), (180, 86));
        assert_eq!(c.dpad_rect(), (152, 84, 15, 15));
    }

    /// The 3-slice: full body tiles then a clipped remainder, caps at the
    /// ends. Both captured runs.
    #[test]
    fn plate_runs_clip_their_final_body_tile() {
        let seats = |run: &[SpriteDraw]| -> Vec<(i32, u32, u32)> {
            run.iter().map(|d| (d.dst.0, d.src.0, d.dst.2)).collect()
        };
        let a = plate_run(&CommandChipAtlas::SHEET, 196, 28, 48, [1.0; 4], (0, 0), 1);
        assert_eq!(
            seats(&a),
            vec![
                (196, 208, 8),
                (204, 192, 16),
                (220, 192, 16),
                (236, 192, 16),
                (252, 216, 8),
            ]
        );
        let b = plate_run(&CommandChipAtlas::SHEET, 96, 82, 36, [1.0; 4], (0, 0), 1);
        assert_eq!(
            seats(&b),
            vec![
                (96, 208, 8),
                (104, 192, 16),
                (120, 192, 16),
                (136, 192, 4),
                (140, 216, 8),
            ]
        );
    }

    /// Retail's two clusters overlap, which is what says they are two
    /// **phases** rather than two rows of one menu: no frame can draw both.
    /// That overlap is the whole reason the port stopped inventing a third
    /// row for the commands the diamond has no arm for.
    #[test]
    fn the_two_pinned_clusters_overlap_which_is_why_they_are_phases() {
        let overlaps = |a: (i32, i32), aw: i32, b: (i32, i32), bw: i32| {
            a.0 < b.0 + bw && b.0 < a.0 + aw && a.1 < b.1 + PLATE_H && b.1 < a.1 + PLATE_H
        };
        let down = CLUSTER_COMMAND.plate_origin(ChipSeat::Down);
        let dw = CLUSTER_COMMAND.plate_width();
        assert!(overlaps(
            down,
            dw,
            CLUSTER_TOP_LEVEL.plate_origin(ChipSeat::Right),
            CLUSTER_TOP_LEVEL.plate_width(),
        ));
        // Every seat any phase can draw stays inside the 320x240 stage.
        for phase in [
            ChipPhase::RoundPrompt,
            ChipPhase::CommandRing,
            ChipPhase::AttackMode,
        ] {
            for seat in phase.seats() {
                let (x, y) = seat.plate_origin();
                let w = seat.cluster().plate_width();
                assert!(x >= 0 && x + w <= 320, "{seat:?} left the stage");
                assert!(y >= 0 && y + PLATE_H <= 240, "{seat:?} left the stage");
            }
        }
    }

    /// Each phase seats its chips on pinned arms only, one chip per seat.
    #[test]
    fn every_phase_seats_its_chips_on_pinned_arms() {
        for phase in [
            ChipPhase::RoundPrompt,
            ChipPhase::CommandRing,
            ChipPhase::AttackMode,
        ] {
            let seats = phase.seats();
            let mut seen: Vec<(i32, i32)> = seats.iter().map(|s| s.plate_origin()).collect();
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), seats.len(), "{phase:?} seats a chip twice");
        }
        // The ring is the diamond's four arms in up / left / right / down
        // order - the placement table's records 8..=11.
        assert_eq!(MENU_SEATS[0], CommandSeat::Diamond(ChipSeat::Up)); // Item
        assert_eq!(MENU_SEATS[1], CommandSeat::Diamond(ChipSeat::Left)); // Attack
        assert_eq!(MENU_SEATS[2], CommandSeat::Diamond(ChipSeat::Right)); // magic
        assert_eq!(MENU_SEATS[3], CommandSeat::Diamond(ChipSeat::Down)); // Spirit
        // The round prompt is the pinned pair, `Begin` left and `Run` right.
        assert_eq!(ROUND_PROMPT_SEATS[0].plate_origin(), (96, 82));
        assert_eq!(ROUND_PROMPT_SEATS[1].plate_origin(), (172, 82));
        // The attack-mode pair re-uses the ring's own left / right arms.
        assert_eq!(ATTACK_MODE_SEATS[0], MENU_SEATS[1]);
        assert_eq!(ATTACK_MODE_SEATS[1], MENU_SEATS[2]);
    }

    /// Each phase draws its own D-pad glyph, at its own cluster
    /// centre - `(152, 84)` for the round prompt, `(220, 62)` for the two
    /// that sit on the diamond.
    #[test]
    fn one_plate_run_per_chip_plus_one_glyph_per_phase() {
        let expect = [
            (ChipPhase::RoundPrompt, 2usize, (152, 84, 15, 15)),
            (ChipPhase::CommandRing, 4, (220, 62, 15, 15)),
            (ChipPhase::AttackMode, 2, (220, 62, 15, 15)),
        ];
        for (phase, n, glyph) in expect {
            let all = chips(n);
            let sprites = battle_command_chip_sprites(
                &CommandChipAtlas::SHEET,
                &BattleCommandMenuFrame {
                    chips: &all,
                    cursor: Some(0),
                    phase,
                    offsets: [(0, 0); 4],
                    hidden: [false; 4],
                    dpad: true,
                },
                (0, 0),
                1,
            );
            // Every chip is a 5-piece plate run (cap + 3 body + cap for the
            // 48-wide diamond interior, cap + 2 body + a clipped tile + cap
            // for the 36-wide prompt), plus the single glyph.
            assert_eq!(sprites.len(), n * 5 + 1, "{phase:?}");
            let g = sprites.last().unwrap();
            assert_eq!(g.src, title_pak::OVERLAY_SYSTEM_UI_ARTS_DPAD);
            assert_eq!(g.dst, glyph, "{phase:?} glyph drifted");
        }
    }

    /// A frame with no chips draws nothing at all - not even a lone glyph.
    #[test]
    fn an_empty_frame_draws_nothing() {
        let sprites = battle_command_chip_sprites(
            &CommandChipAtlas::SHEET,
            &BattleCommandMenuFrame {
                chips: &[],
                cursor: None,
                phase: ChipPhase::CommandRing,
                offsets: [(0, 0); 4],
                hidden: [false; 4],
                dpad: true,
            },
            (0, 0),
            1,
        );
        assert!(sprites.is_empty());
    }

    /// The pinned law: an unavailable command keeps its chip and draws a
    /// single `-` where the word would go. Retail's own `-` is the fifth
    /// slot of the Ra-Seru label run, so this is the disc's rule.
    #[test]
    fn an_unavailable_command_keeps_its_chip_and_draws_a_dash() {
        let font = legaia_font::Font::placeholder();
        let mut all = chips(4);
        all[3].enabled = false;
        let frame = ring(&all, 0);
        // The plate is still there.
        let sprites = battle_command_chip_sprites(&CommandChipAtlas::SHEET, &frame, (0, 0), 1);
        assert_eq!(sprites.len(), 4 * 5 + 1);
        let down_plate = CLUSTER_COMMAND.plate_origin(ChipSeat::Down);
        assert!(sprites.iter().any(|s| s.dst.1 == down_plate.1));
        // ... and its label is one glyph wide.
        let dash = font.layout_ascii("-").glyphs.len();
        let word = font.layout_ascii("Spirit").glyphs.len();
        let with = chip_text(&font, &frame, (0, 0), 1).len();
        all[3].enabled = true;
        let without = chip_text(&font, &ring(&all, 0), (0, 0), 1).len();
        assert_eq!(without - with, word - dash);
    }

    #[test]
    fn stage_scale_multiplies_every_seat() {
        let all = chips(4);
        let frame = ring(&all, 2);
        let one = battle_command_chip_sprites(&CommandChipAtlas::SHEET, &frame, (0, 0), 1);
        let two = battle_command_chip_sprites(&CommandChipAtlas::SHEET, &frame, (10, 20), 2);
        assert_eq!(one.len(), two.len());
        for (a, b) in one.iter().zip(two.iter()) {
            assert_eq!(b.dst.0, 10 + a.dst.0 * 2);
            assert_eq!(b.dst.1, 20 + a.dst.1 * 2);
            assert_eq!(b.dst.2, a.dst.2 * 2);
            assert_eq!(b.dst.3, a.dst.3 * 2);
            assert_eq!(b.src, a.src);
        }
    }

    /// The highlight is the plate's frame style, never a tint: every sprite
    /// carries the neutral colour, the highlighted arm samples the gold row
    /// (widget record 2) and the rest the blue one (record 1).
    #[test]
    fn the_highlighted_chip_wears_the_gold_plate_and_nothing_is_tinted() {
        let all = chips(4);
        let sprites =
            battle_command_chip_sprites(&CommandChipAtlas::SHEET, &ring(&all, 0), (0, 0), 1);
        // The D-pad glyph's alpha marks its walked quad; no sprite is tinted.
        assert!(sprites.iter().all(|s| s.color[..3] == CHIP_COLOR[..3]));
        let gold_v = title_pak::OVERLAY_SYSTEM_UI_TAB_BODY.1;
        let gold: Vec<&SpriteDraw> = sprites.iter().filter(|s| s.src.1 == gold_v).collect();
        // The Item chip's five pieces: two caps and three body tiles.
        assert_eq!(gold.len(), 5);
        let item = CLUSTER_COMMAND.plate_origin(ChipSeat::Up);
        assert!(gold.iter().all(|s| s.dst.1 == item.1));
        assert!(gold.iter().any(|s| s.dst.0 == item.0));
    }

    /// An unfolding cluster: each chip's plate and label ride its offset,
    /// and the D-pad glyph is not drawn until the glide lands.
    #[test]
    fn an_unfolding_prompt_offsets_its_chips_and_holds_the_dpad_back() {
        let font = legaia_font::Font::placeholder();
        let all = chips(2);
        let rest = BattleCommandMenuFrame {
            chips: &all,
            cursor: None,
            phase: ChipPhase::RoundPrompt,
            offsets: [(0, 0); 4],
            hidden: [false; 4],
            dpad: true,
        };
        let open = BattleCommandMenuFrame {
            offsets: [(38, 0), (-38, 0), (0, 0), (0, 0)],
            hidden: [false; 4],
            dpad: false,
            ..rest
        };
        let a = battle_command_chip_sprites(&CommandChipAtlas::SHEET, &rest, (0, 0), 2);
        let b = battle_command_chip_sprites(&CommandChipAtlas::SHEET, &open, (0, 0), 2);
        assert_eq!(b.len(), a.len() - 1, "no D-pad glyph while unfolding");
        // Run's five pieces come first (the later chip is drawn first) and
        // move left by 38 stage pixels; Begin's, drawn over them, right.
        for (r, o) in a.iter().zip(&b).take(5) {
            assert_eq!(o.dst.0, r.dst.0 - 38 * 2);
            assert_eq!(o.dst.1, r.dst.1);
        }
        for (r, o) in a.iter().zip(&b).skip(5).take(5) {
            assert_eq!(o.dst.0, r.dst.0 + 38 * 2);
        }
        let ta = chip_text(&font, &rest, (0, 0), 2);
        let tb = chip_text(&font, &open, (0, 0), 2);
        // Folded onto one seat, the second chip's label lies under the
        // first chip's plate but where it runs past the plate's right edge;
        // the first's label moves with its plate.
        let first = font.layout_ascii(all[0].label).glyphs.len();
        assert!(tb.len() < ta.len());
        let (_, _, edge, _) = chip_plate_rect(&open, 0).unwrap();
        assert!(tb[first..].iter().all(|t| t.dst.0 >= edge * 2));
        assert_eq!(tb[0].dst.0, ta[0].dst.0 + 38 * 2);
    }

    /// Part way through the unfold, the first chip's plate covers the left
    /// of the second chip's label: the label is cut at the plate's right
    /// edge and shows only past it (`gaza2_card_first_menu`'s table).
    #[test]
    fn an_earlier_chip_plate_cuts_the_later_chips_label() {
        let font = legaia_font::Font::placeholder();
        let all = chips(2);
        let frame = BattleCommandMenuFrame {
            chips: &all,
            cursor: None,
            phase: ChipPhase::RoundPrompt,
            offsets: [(24, 0), (-24, 0), (0, 0), (0, 0)],
            hidden: [false; 4],
            dpad: false,
        };
        let (_, _, edge, _) = chip_plate_rect(&frame, 0).unwrap();
        let first = font.layout_ascii(all[0].label).glyphs.len();
        let text = chip_text(&font, &frame, (0, 0), 1);
        assert!(text.len() > first, "part of the second label shows");
        for t in &text[first..] {
            assert!(t.dst.0 >= edge, "a glyph left of the covering plate's edge");
            assert!(t.dst.2 > 0);
        }
        // The plates: the second chip's run first, the first chip's over it.
        let sprites = battle_command_chip_sprites(&CommandChipAtlas::SHEET, &frame, (0, 0), 1);
        let (x0, ..) = chip_plate_rect(&frame, 0).unwrap();
        assert_eq!(sprites.last().unwrap().dst.0 + 8, edge);
        assert!(
            sprites
                .iter()
                .skip(sprites.len() / 2)
                .any(|s| s.dst.0 == x0)
        );
    }

    /// The directional-buttons entry highlights nothing: four blue chips,
    /// and an unavailable command's chip is as bright as the rest.
    #[test]
    fn no_highlight_draws_every_chip_blue_at_the_packet_colour() {
        let mut all = chips(4);
        all[2].enabled = false;
        let frame = BattleCommandMenuFrame {
            chips: &all,
            cursor: None,
            phase: ChipPhase::CommandRing,
            offsets: [(0, 0); 4],
            hidden: [false; 4],
            dpad: true,
        };
        let sprites = battle_command_chip_sprites(&CommandChipAtlas::SHEET, &frame, (0, 0), 1);
        let blue_v = title_pak::OVERLAY_SYSTEM_UI_BATTLE_PLATE_BODY.1;
        let plates = sprites.len() - 1; // less the D-pad glyph
        assert_eq!(sprites.iter().filter(|s| s.src.1 == blue_v).count(), plates);
        // The D-pad glyph's alpha marks its walked quad; no sprite is tinted.
        assert!(sprites.iter().all(|s| s.color[..3] == CHIP_COLOR[..3]));
    }
}
