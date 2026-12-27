//! `modes.toml`: instances of the port's own game modes a pack defines - a
//! poker table, a card-duel opponent, a golf course, a race track, a
//! prop-hunt arena. The rules live in `legaia_engine_modes`; a pack only
//! picks the numbers and the layout.
//!
//! ```toml
//! [[poker]]
//! id = "sunken-table"
//! seats = 4
//! buy_in = 1000
//! small_blind = 10
//! big_blind = 20
//! currency = "coins"
//! ai_tier = "regular"
//!
//! [[golf]]
//! id = "rim-elm-links"
//! [[golf.holes]]
//! par = 2
//! rows = ["#####", "#T.O#", "#####"]
//! ```
//!
//! Golf hole tile legend (one character per tile): `.` fairway, `,` rough,
//! `s` sand, `w` water, `#` wall, space out of bounds, `T` tee (fairway),
//! `O` cup (fairway), and `^` `v` `<` `>` fairway sloping downhill that way.
//!
//! A course or a track may instead name a pack map (`map = "<id>"`): the
//! game is then played in the 3D field scene the map builds. A golf hole on
//! a map takes its walls and heights from the map's tiles and its surfaces
//! from [`GolfCourse::surfaces`]; a race on a map takes its centerline from
//! [`RaceTrack::waypoints`], in map tiles.
//!
//! ```toml
//! [[golf]]
//! id = "tower-links"
//! map = "tower_green"
//! surfaces = { "," = "rough", "s" = "sand", "w" = "water" }
//! [[golf.holes]]
//! par = 3
//! tee = [2, 2]
//! cup = [9, 5]
//! ```

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::audio::SoundRef;
use crate::refs::DiscRef;

/// The `modes.toml` section.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct ModeSection {
    pub poker: Vec<PokerTable>,
    pub card_duels: Vec<CardDuel>,
    pub golf: Vec<GolfCourse>,
    pub races: Vec<RaceTrack>,
    pub prop_hunt: Vec<PropHuntArena>,
    /// Party nights: playlists of short rounds of the instances above.
    pub party_nights: Vec<PartyNight>,
}

impl ModeSection {
    /// Whether some instance of any mode has id `id`: what a map's `mode`
    /// event, a dialogue choice's `mode` and a card reward name.
    pub fn has_instance(&self, id: &str) -> bool {
        self.poker.iter().any(|m| m.id == id)
            || self.card_duels.iter().any(|m| m.id == id)
            || self.golf.iter().any(|m| m.id == id)
            || self.races.iter().any(|m| m.id == id)
            || self.prop_hunt.iter().any(|m| m.id == id)
            || self.party_nights.iter().any(|m| m.id == id)
    }

    /// The party night `id`.
    pub fn party_night(&self, id: &str) -> Option<&PartyNight> {
        self.party_nights.iter().find(|n| n.id == id)
    }
}

/// AI seat strength.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum AiTier {
    Novice,
    #[default]
    Regular,
    Expert,
}

/// What a table's chips are worth.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Currency {
    #[default]
    Gold,
    Coins,
}

/// A Texas Hold'em table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PokerTable {
    pub id: String,
    pub name: String,
    /// Where the table stands (a scene or pack map), for the host.
    pub location: Option<DiscRef>,
    /// Seats at the table including the player, `2..=6`.
    pub seats: u8,
    /// Chips each seat starts with.
    pub buy_in: u32,
    pub small_blind: u32,
    pub big_blind: u32,
    pub currency: Currency,
    /// Currency units per chip.
    pub chip_value: u32,
    pub ai_tier: AiTier,
    /// Stop after this many hands; `None` plays until one seat holds every
    /// chip or the player busts.
    pub max_hands: Option<u32>,
    /// Double the blinds every this many hands.
    pub blind_double_every: Option<u32>,
    /// A pack map (`maps/<id>.toml`) the table is played on, at
    /// [`Self::table`]: the cards and chips are laid on a table in the 3D
    /// field scene with the other seats' NPCs around it. Without a map (or a
    /// table) the game is its 2D screen.
    pub map: Option<String>,
    /// The spawn the map is entered at (its first when empty).
    pub spawn: String,
    /// Where the table stands on [`Self::map`] and who sits at it.
    pub table: Option<PokerTableLayout>,
}

/// A poker table on a pack map.
///
/// ```toml
/// [poker.table]
/// tile = [9, 8]
/// facing = 4
/// players = [{ npc = "gambler", think = 3, fold = 5, all_in = 4 }]
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PokerTableLayout {
    /// Map-local tile the table is centred over.
    pub tile: [u16; 2],
    /// World units from the tile centre `[x, y, z]`, y up; `y` raises the
    /// whole table.
    pub offset: [i32; 3],
    /// The compass sector (`0..8`) the player looks across the table in.
    pub facing: u8,
    /// The table top's height above the floor, world units.
    pub height: u16,
    /// The felt's half depth (toward the player), world units; its half
    /// width is 1.35 times that.
    pub radius: u16,
    /// Draw the built-in table; off when a prop of the map is the table.
    pub draw_table: bool,
    /// Props of the map (`[[props]]` ids) hidden while the game is seated
    /// on it - the decor table the built-in one stands in for, the chairs
    /// it replaces - and drawn again when the seat closes. Only their draw
    /// goes: collision and a standable top stay.
    pub hide: Vec<String>,
    /// The map NPCs seated in the other seats, in seat order with the
    /// player's seat skipped. A seat with none sits empty-chaired.
    pub players: Vec<DuelSeatNpc>,
    /// Map NPCs watching from where they stand.
    pub spectators: Vec<DuelSeatNpc>,
    /// The seat of a chair the stage draws for a seated NPC (`sit`), world
    /// units above the floor.
    pub chair_height: u16,
    /// The felt sampled from the scene's own VRAM instead of the built-in
    /// green.
    pub surface: Option<DuelSurface>,
    /// Retail sound cue ids: `deal` a card, `place` chips, `flip` a board
    /// card, `win` / `lose` a pot.
    pub sfx: DuelSfx,
}

impl Default for PokerTableLayout {
    fn default() -> Self {
        Self {
            tile: [0, 0],
            offset: [0, 0, 0],
            facing: 0,
            height: 64,
            radius: 130,
            draw_table: true,
            hide: Vec::new(),
            players: Vec::new(),
            spectators: Vec::new(),
            chair_height: DEFAULT_CHAIR_HEIGHT,
            surface: None,
            sfx: DuelSfx::default(),
        }
    }
}

impl Default for PokerTable {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            location: None,
            seats: 4,
            buy_in: 1000,
            small_blind: 10,
            big_blind: 20,
            currency: Currency::Gold,
            chip_value: 1,
            ai_tier: AiTier::Regular,
            max_hands: None,
            blind_double_every: None,
            map: None,
            spawn: String::new(),
            table: None,
        }
    }
}

/// A trading-card duel opponent.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct CardDuel {
    pub id: String,
    pub name: String,
    /// The opponent's five cards (`cards.toml` ids).
    pub deck: Vec<String>,
    pub ai_tier: AiTier,
    /// Grid cells carry elements that strengthen matching cards.
    pub elemental_cells: bool,
    /// Captured cards capture onward once.
    pub chain: bool,
    /// The winner takes one card from the loser's deck.
    pub stakes: bool,
    /// Booster granted to the player on a win.
    pub win_booster: Option<String>,
    /// A pack map (`maps/<id>.toml`) the duel is played on, at
    /// [`Self::table`]: the board and cards are laid on a table in the 3D
    /// field scene, with the opponent seated across it. Without a map (or a
    /// table) the duel is its 2D screen.
    pub map: Option<String>,
    /// The spawn the map is entered at (its first when empty).
    pub spawn: String,
    /// Where the table stands on [`Self::map`] and who sits at it.
    pub table: Option<DuelTable>,
}

/// A Grid Duel's table on a pack map.
///
/// ```toml
/// [card_duels.table]
/// tile = [4, 9]                 # the map tile the board sits over
/// offset = [0, 0, 32]           # world units from the tile centre, y up
/// facing = 4                    # compass sector the player looks across
/// height = 64                   # the table top above the floor
/// opponent = { npc = "warden", think = 2, win = 5, lose = 6 }
/// spectators = [{ npc = "gambler", cheer = 3, slump = 4 }]
/// sfx = { place = { kind = "sfx", id = 32 }, flip = { kind = "sound", id = "card_flip" } }
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct DuelTable {
    /// Map-local tile the board is centred over.
    pub tile: [u16; 2],
    /// World units from the tile centre `[x, y, z]`, y up; `y` raises the
    /// whole table.
    pub offset: [i32; 3],
    /// The compass sector (`0..8`, a spawn's `facing` table) the player
    /// looks in across the board, toward the opponent's seat.
    pub facing: u8,
    /// The table top's height above the floor, world units.
    pub height: u16,
    /// The board's side, world units.
    pub board: u16,
    /// How far each seat sits from the board's centre, world units.
    pub seat_distance: u16,
    /// Draw a table under the board (a wooden top on four legs). Leave it
    /// off when a prop of the map already is the table.
    pub draw_table: bool,
    /// Props of the map (`[[props]]` ids) hidden while the duel is seated
    /// on it, drawn again when the seat closes ([`PokerTableLayout::hide`]).
    pub hide: Vec<String>,
    /// The map NPC seated across the board.
    pub opponent: Option<DuelSeatNpc>,
    /// Map NPCs watching from where they stand: each turns to the table and
    /// reacts to big moves and the result.
    pub spectators: Vec<DuelSeatNpc>,
    /// The seat of the chair the stage draws for a seated opponent
    /// ([`DuelSeatNpc::sit`]), world units above the floor.
    pub chair_height: u16,
    /// The board's playing surface sampled from the scene's own VRAM (a
    /// floor or cloth texture of the base scene), instead of the built-in
    /// felt.
    pub surface: Option<DuelSurface>,
    /// Retail sound cue ids the table plays.
    pub sfx: DuelSfx,
}

impl Default for DuelTable {
    fn default() -> Self {
        Self {
            tile: [0, 0],
            offset: [0, 0, 0],
            facing: 0,
            height: 64,
            board: 132,
            seat_distance: 120,
            draw_table: true,
            hide: Vec::new(),
            opponent: None,
            spectators: Vec::new(),
            chair_height: DEFAULT_CHAIR_HEIGHT,
            surface: None,
            sfx: DuelSfx::default(),
        }
    }
}

/// A table chair's seat height when the table names none, world units: the
/// hip height of the retail townsfolk's seated clips.
pub const DEFAULT_CHAIR_HEIGHT: u16 = 34;

/// A map NPC at a duel or poker table and the clips it reacts with (records of the
/// base scene's ANM bundle, the [`crate::map::NpcDef::clip`] numbering).
/// A clip left out keeps the NPC's idle.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct DuelSeatNpc {
    /// The map NPC id (`[[npcs]]` of the duel's map).
    pub npc: String,
    /// The name the table's banners and results card give the seat
    /// ("The Warden's Second"); empty keeps "Rival" / "Seat N".
    pub name: String,
    /// Played while the opponent thinks (the opponent only).
    pub think: Option<u8>,
    /// Played on a big capture by this NPC's side and on its win (a
    /// spectator cheers for the player).
    pub cheer: Option<u8>,
    /// Played on a big loss and on its defeat.
    pub slump: Option<u8>,
    /// Poker: played as the seat folds.
    pub fold: Option<u8>,
    /// Poker: played while the seat is all in.
    pub all_in: Option<u8>,
    /// Sit at the table: the stage draws a chair at this NPC's seat and
    /// the NPC plays this clip (a `seated` clip of the posture table,
    /// `crate::npc_postures`) in place of its idle while the game is
    /// seated. Left out, the NPC stands at its seat. A reaction clip still
    /// plays over it, so a seated NPC's reactions should be seated clips
    /// too. A spectator has no chair and never sits.
    pub sit: Option<u8>,
}

/// A duel table's playing surface: one texture rectangle of the map's base
/// scene VRAM, tiled once per board cell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct DuelSurface {
    /// GP0 texpage word (TSB) of the texture.
    pub tpage: u16,
    /// GP0 CLUT word (CBA).
    pub clut: u16,
    /// `[u, v, w, h]` inside the page.
    pub uv: [u8; 4],
}

/// The sounds a duel or poker table plays: retail cues
/// (`{ kind = "sfx", id = N }`, `docs/formats/sfx-table.md` ids) or the
/// pack's own (`{ kind = "sound", id = "..." }`, `audio.toml`). Each
/// defaults to a menu cue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct DuelSfx {
    /// A card dealt or lifted from the hand.
    pub deal: SoundRef,
    /// A card laid on a cell; chips pushed out.
    pub place: SoundRef,
    /// A captured card turning over; a board card turned up.
    pub flip: SoundRef,
    /// The player won.
    pub win: SoundRef,
    /// The player lost or drew.
    pub lose: SoundRef,
}

impl Default for DuelSfx {
    fn default() -> Self {
        // The menu cursor, confirm and cancel cues (`menu_cues`).
        let cue = |id| SoundRef::Sfx { id };
        Self {
            deal: cue(0x21),
            place: cue(0x20),
            flip: cue(0x21),
            win: cue(0x20),
            lose: cue(0x37),
        }
    }
}

/// A mini-golf course.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct GolfCourse {
    pub id: String,
    pub name: String,
    /// The scene or pack map the host stages the course in.
    pub location: Option<DiscRef>,
    /// A pack map (`maps/<id>.toml`) the course is played on, in 3D. Every
    /// hole then takes its layout from the map's tiles ([`GolfHole::tee`],
    /// [`GolfHole::cup`], [`GolfHole::area`]) instead of `rows`.
    pub map: Option<String>,
    /// The spawn the map is entered at (its first when empty).
    pub spawn: String,
    /// Map legend character -> the surface its tiles play as. A character
    /// not listed falls back on its style's `label` (one naming rough,
    /// sand, bunker, water, pond or lava plays as that), else fairway.
    pub surfaces: BTreeMap<String, GolfSurface>,
    /// On a map course: the map NPC ids (`[[npcs]]`) that stand in as the
    /// other seats' golfers, in seat order with the player's seat skipped.
    /// A seat with none draws as a stand-in figure.
    pub bodies: Vec<String>,
    /// The other golfers' names in a round played offline, in seat order; a
    /// seat without one reads as its number.
    pub rivals: Vec<String>,
    /// How well the rival of a round played alone golfs.
    pub ai_tier: AiTier,
    pub holes: Vec<GolfHole>,
}

/// What a map tile plays as on a golf hole.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum GolfSurface {
    #[default]
    Fairway,
    Rough,
    Sand,
    Water,
    Wall,
    /// Out of bounds: a penalty stroke, like water.
    Out,
}

/// One hole as a tile grid, or as a region of the course's map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct GolfHole {
    pub par: u8,
    /// One string per tile row (legend in the module docs).
    pub rows: Vec<String>,
    /// Optional per-tile height digits `0..=9`, same shape as `rows`; the
    /// ball rolls downhill along the height gradient.
    pub heights: Vec<String>,
    /// Strokes before a player picks up; `0` = `par + 5`.
    pub max_strokes: u8,
    /// On a map course: the tee's map tile `[column, row]`.
    pub tee: Option<[u16; 2]>,
    /// On a map course: the cup's map tile.
    pub cup: Option<[u16; 2]>,
    /// On a map course: the inclusive map-tile rectangle
    /// `[col0, row0, col1, row1]` the hole plays in; the whole map when
    /// left out. Everything outside it is out of bounds.
    pub area: Option<[u16; 4]>,
}

impl Default for GolfHole {
    fn default() -> Self {
        Self {
            par: 3,
            rows: Vec::new(),
            heights: Vec::new(),
            max_strokes: 0,
            tee: None,
            cup: None,
            area: None,
        }
    }
}

/// A checkpoint race: a closed circuit run for laps, or a sprint run once
/// from start to finish through checkpoint gates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct RaceTrack {
    pub id: String,
    pub name: String,
    pub location: Option<DiscRef>,
    /// A pack map the race runs on, in 3D; the centerline is then
    /// [`Self::waypoints`].
    pub map: Option<String>,
    /// A kingdom overworld the race runs on, in 3D ([`OVERWORLD_SCENES`]):
    /// the racers run over the scene's own ground and the centerline is
    /// [`Self::waypoints`] in the overworld's 128-unit tiles. Exclusive with
    /// [`Self::map`].
    pub scene: Option<String>,
    /// The spawn the map is entered at (its first when empty).
    pub spawn: String,
    /// The course's shape: a closed circuit run for [`Self::laps`], or a
    /// sprint from the first waypoint to the last.
    pub course: RaceCourse,
    pub laps: u8,
    /// Centerline points in world units, in driving order; on a circuit the
    /// last joins the first. Each is a checkpoint.
    pub points: Vec<[i32; 2]>,
    /// On a map or overworld race: the centerline as tiles `[column, row]`
    /// (each tile's centre), in driving order. Each is a checkpoint gate.
    pub waypoints: Vec<[u16; 2]>,
    /// Half the track width in world units (in race units on a map or
    /// overworld race, where one unit is two field world units).
    pub half_width: u32,
    /// Segment indices (`points[i] -> points[i+1]`) carrying a boost pad.
    pub boost_segments: Vec<u16>,
    /// Power-ups lying on and beside the course.
    pub pickups: Vec<RacePickup>,
    /// On a map race: the map NPC ids (`[[npcs]]`) that drive the other
    /// seats' racers, in seat order with the player's seat skipped; each
    /// runs its `walk_clip` while it moves. A seat with none draws as a
    /// stand-in figure.
    pub bodies: Vec<String>,
    /// The AI racers' names, in seat order with the player's seat skipped;
    /// a seat past the list takes a stock name.
    pub rivals: Vec<String>,
    pub racers: u8,
    pub ai_tier: AiTier,
}

impl Default for RaceTrack {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            location: None,
            map: None,
            scene: None,
            spawn: String::new(),
            course: RaceCourse::Circuit,
            laps: 3,
            points: Vec::new(),
            waypoints: Vec::new(),
            half_width: 64,
            boost_segments: Vec::new(),
            pickups: Vec::new(),
            bodies: Vec::new(),
            rivals: Vec::new(),
            racers: 4,
            ai_tier: AiTier::Regular,
        }
    }
}

/// The scenes a race may name as its `scene`: the three kingdom overworlds
/// (`docs/subsystems/world-map.md`).
pub const OVERWORLD_SCENES: [&str; 3] = ["map01", "map02", "map03"];

/// A race course's shape.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RaceCourse {
    /// A closed loop run for laps; passing the first point closes a lap.
    #[default]
    Circuit,
    /// One run from the first point to the last; laps do not apply.
    Sprint,
}

/// A power-up lying on the course. A racer holding nothing takes it by
/// driving over it and uses it with Triangle; it comes back
/// [`Self::respawn`] frames later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct RacePickup {
    pub kind: RacePickupKind,
    /// Where it lies: a tile `[column, row]` (its centre) on a map or
    /// overworld race, world units on a board race.
    pub at: [i32; 2],
    /// Frames until it comes back once taken; `0` = 600 (ten seconds).
    pub respawn: u32,
}

impl Default for RacePickup {
    fn default() -> Self {
        Self {
            kind: RacePickupKind::Boost,
            at: [0, 0],
            respawn: 0,
        }
    }
}

/// What a power-up does when used.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RacePickupKind {
    /// A long burst at boost speed.
    #[default]
    Boost,
    /// A leap: no bumps while airborne, and the track edge lets the racer
    /// run a full track width wide to cut a corner or reach a pickup off
    /// the course.
    Hop,
    /// Bumps cost no speed, and the next slow aimed at the racer is
    /// blocked, for ten seconds.
    Shield,
    /// Every rival runs slowed for two seconds (a shielded one loses its
    /// shield instead).
    Slow,
}

impl RacePickupKind {
    /// The power-up's name on the HUD.
    pub fn label(self) -> &'static str {
        match self {
            Self::Boost => "Boost",
            Self::Hop => "Hop",
            Self::Shield => "Shield",
            Self::Slow => "Slow",
        }
    }
}

/// A prop a hider may become.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PropDef {
    pub id: String,
    /// The disc mesh the host draws for it.
    pub mesh: Option<DiscRef>,
    /// Footprint radius in world units.
    pub radius: u32,
}

/// A static decoy prop placed in the arena.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct DecoyPlacement {
    pub prop: String,
    pub x: i32,
    pub y: i32,
}

/// A prop-hunt arena and its round rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PropHuntArena {
    pub id: String,
    pub name: String,
    /// The scene or pack map the round plays in.
    pub location: Option<DiscRef>,
    pub props: Vec<PropDef>,
    pub decoys: Vec<DecoyPlacement>,
    /// Arena rectangle `[x0, y0, x1, y1]` in world units.
    pub bounds: [i32; 4],
    /// Solid rectangles inside the arena.
    pub blockers: Vec<[i32; 4]>,
    pub rounds: u8,
    pub hunters: u8,
    pub players: u8,
    /// Frames hiders get before hunters are released.
    pub hide_frames: u32,
    /// Frames the hunt lasts.
    pub round_frames: u32,
    pub hunter_health: u32,
    /// Health a hunter loses inspecting a decoy.
    pub miss_penalty: u32,
    pub ai_tier: AiTier,
    /// The other players' names offline, in seat order; a seat without one
    /// reads as its number.
    pub rivals: Vec<String>,
}

impl Default for PropHuntArena {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            location: None,
            props: Vec::new(),
            decoys: Vec::new(),
            bounds: [0, 0, 2048, 2048],
            blockers: Vec::new(),
            rounds: 3,
            hunters: 1,
            players: 4,
            hide_frames: 30 * 60,
            round_frames: 180 * 60,
            hunter_health: 100,
            miss_penalty: 10,
            ai_tier: AiTier::Regular,
            rivals: Vec::new(),
        }
    }
}

/// A party night: an ordered (or shuffled) playlist of short rounds, each
/// a variant of one of this section's instances, scored by placement into
/// one points table, with prizes for the top places.
///
/// ```toml
/// [[party_nights]]
/// id = "game-night"
/// name = "Game Night"
/// points = [10, 6, 4, 2]
/// double_final = true
/// [[party_nights.rounds]]
/// mode = "windmill-links"
/// holes = [1]
/// [[party_nights.rounds]]
/// mode = "mist-lantern-table"
/// hands = 3
/// stack = 300
/// [[party_nights.prizes]]
/// place = 1
/// gold = 500
/// boosters = ["mistborn"]
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PartyNight {
    pub id: String,
    pub name: String,
    /// Where the night is hosted (a scene or pack map), for the host.
    pub location: Option<DiscRef>,
    /// Play the rounds in file order, or shuffled by the night's seed.
    pub order: PartyOrder,
    pub rounds: Vec<PartyRound>,
    /// Points by placement, first place first; a place past the end scores
    /// nothing. Tied seats share a place and its points.
    pub points: Vec<u32>,
    /// Catch-up: before every round after the first, the player in last
    /// place picks which of the remaining rounds comes next.
    pub last_place_picks: bool,
    /// Catch-up: the last round scores double.
    pub double_final: bool,
    /// Seats in a night played alone (the player and AI rivals), `2..=6`.
    pub players: u8,
    /// The AI rivals' names in a night played alone, in seat order.
    pub rivals: Vec<String>,
    /// How hard the rivals play.
    pub ai_tier: AiTier,
    pub prizes: Vec<PartyPrize>,
    /// Where the podium stands in the world at the end of the night: a
    /// pack map's tile, with the rivals' bodies. Without it (or off that
    /// map) the podium is the party card's flat one.
    pub podium: Option<PartyPodium>,
}

/// A party night's podium in the world: three blocks on a pack map,
/// 2nd / 1st / 3rd left to right as the camera sees them, with the top
/// three's party leaders standing on them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PartyPodium {
    /// The pack map the podium stands on.
    pub map: String,
    /// The first-place block's map-local tile.
    pub tile: [u16; 2],
    /// The compass sector (`0..8`) the podium faces: the camera looks
    /// back along it, and the figures face it.
    pub facing: u8,
    /// The map NPCs that stand in for the AI rivals, in rival order. A
    /// rival with none draws as a stand-in figure in its seat colour.
    pub bodies: Vec<String>,
}

impl Default for PartyNight {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            location: None,
            order: PartyOrder::Fixed,
            rounds: Vec::new(),
            points: vec![10, 6, 4, 2],
            last_place_picks: false,
            double_final: true,
            players: 4,
            rivals: Vec::new(),
            ai_tier: AiTier::Regular,
            prizes: Vec::new(),
            podium: None,
        }
    }
}

/// How a party night orders its rounds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PartyOrder {
    #[default]
    Fixed,
    Shuffle,
}

/// One round of a party night: instance `mode`, cut short. A knob that does
/// not fit the instance's kind is a validation error.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PartyRound {
    /// The instance (`[[poker]]`, `[[card_duels]]`, `[[golf]]`, `[[races]]`
    /// or `[[prop_hunt]]` id).
    pub mode: String,
    /// The round's title; the instance's name when empty.
    pub name: String,
    /// Poker: hands dealt.
    pub hands: Option<u32>,
    /// Poker: the stack every seat starts with.
    pub stack: Option<u32>,
    /// Golf: the holes played, 1-based, in order; every hole when empty.
    pub holes: Vec<u8>,
    /// Race: laps.
    pub laps: Option<u8>,
    /// Prop hunt: rounds (each player hunts at most once).
    pub rounds: Option<u8>,
    /// The round scores double.
    pub double: bool,
    /// A wager round: every player stakes this percentage (`0..=50`) of
    /// their points into a pot the round's winners split.
    pub wager: u8,
}

/// What a final place wins. Each player's own game grants its own prize.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PartyPrize {
    /// 1-based final place; tied players share it.
    pub place: u8,
    pub gold: u32,
    pub coins: u32,
    /// `cards.toml` booster ids, one pack each.
    pub boosters: Vec<String>,
    /// `cards.toml` card ids, one copy each.
    pub cards: Vec<String>,
}

/// The kind of instance `id` names in `s`, as the party rules read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InstanceKind {
    Poker,
    Duel,
    Golf { holes: usize },
    Race,
    PropHunt,
}

fn instance_kind(s: &ModeSection, id: &str) -> Option<InstanceKind> {
    if s.poker.iter().any(|m| m.id == id) {
        Some(InstanceKind::Poker)
    } else if s.card_duels.iter().any(|m| m.id == id) {
        Some(InstanceKind::Duel)
    } else if let Some(c) = s.golf.iter().find(|m| m.id == id) {
        Some(InstanceKind::Golf {
            holes: c.holes.len(),
        })
    } else if s.races.iter().any(|m| m.id == id) {
        Some(InstanceKind::Race)
    } else if s.prop_hunt.iter().any(|m| m.id == id) {
        Some(InstanceKind::PropHunt)
    } else {
        None
    }
}

/// A party night's podium: its map, tile, facing and body NPCs.
fn check_podium(pd: &PartyPodium, at: &str, cx: &mut crate::validate::Checker<'_>) {
    let Some(map) = cx.pack().maps.get(&pd.map) else {
        cx.error(
            &format!("{at}.map"),
            format!("the pack has no map {:?}", pd.map),
        );
        return;
    };
    if let Ok(g) = map.tile_grid()
        && (usize::from(pd.tile[0]) >= g.width || usize::from(pd.tile[1]) >= g.height)
    {
        cx.error(
            &format!("{at}.tile"),
            format!("tile {:?} is off map {:?}", pd.tile, pd.map),
        );
    }
    if pd.facing >= 8 {
        cx.error(&format!("{at}.facing"), "a compass sector is 0..8");
    }
    let missing: Vec<String> = pd
        .bodies
        .iter()
        .filter(|b| !map.npcs.iter().any(|m| &m.id == *b))
        .cloned()
        .collect();
    for (k, b) in missing.iter().enumerate() {
        cx.error(
            &format!("{at}.bodies[{k}]"),
            format!("map {:?} has no NPC {b:?}", pd.map),
        );
    }
}

/// A centerline's points in race units: tile centres at two world units a
/// race unit on a map or overworld race, the raw points on a board race.
fn race_line(r: &RaceTrack) -> Vec<[i64; 2]> {
    let centre = |c: u16| (i64::from(c) * 128 + 64) / 2;
    if r.map.is_some() || r.scene.is_some() {
        r.waypoints
            .iter()
            .map(|w| [centre(w[0]), centre(w[1])])
            .collect()
    } else {
        r.points
            .iter()
            .map(|p| [i64::from(p[0]), i64::from(p[1])])
            .collect()
    }
}

/// The distance from `p` to the segment `a -> b`, race units.
fn segment_distance(p: [i64; 2], a: [i64; 2], b: [i64; 2]) -> f64 {
    let (ax, ay) = ((b[0] - a[0]) as f64, (b[1] - a[1]) as f64);
    let (px, py) = ((p[0] - a[0]) as f64, (p[1] - a[1]) as f64);
    let len = ax * ax + ay * ay;
    let t = if len == 0.0 {
        0.0
    } else {
        ((px * ax + py * ay) / len).clamp(0.0, 1.0)
    };
    ((px - ax * t).powi(2) + (py - ay * t).powi(2)).sqrt()
}

/// `modes.toml`'s races: where each runs, its centerline, boost pads and
/// power-ups.
fn check_races(modes: &ModeSection, cx: &mut crate::validate::Checker<'_>) {
    for (i, r) in modes.races.iter().enumerate() {
        let at = format!("races[{i}]");
        if r.map.is_some() && r.scene.is_some() {
            cx.error(
                &at,
                "a race runs on a pack map or an overworld scene, not both",
            );
        }
        if let Some(scene) = &r.scene {
            if OVERWORLD_SCENES.contains(&scene.as_str()) {
                cx.disc_ref(
                    &format!("{at}.scene"),
                    &DiscRef::Scene {
                        name: scene.clone(),
                    },
                );
            } else {
                cx.error(
                    &format!("{at}.scene"),
                    format!(
                        "{scene:?} is not a kingdom overworld (one of {})",
                        OVERWORLD_SCENES.join(", ")
                    ),
                );
            }
            if !r.bodies.is_empty() {
                cx.warning(
                    &format!("{at}.bodies"),
                    "an overworld race has no map NPCs; its rivals draw as stand-ins",
                );
            }
            for (k, w) in r.waypoints.iter().enumerate() {
                if w[0] >= 128 || w[1] >= 128 {
                    cx.error(
                        &format!("{at}.waypoints[{k}]"),
                        format!("tile {w:?} is off the 128 x 128 overworld"),
                    );
                }
            }
        }
        let on_ground = r.map.is_some() || r.scene.is_some();
        // The ground's tile grid: the overworld's, or the pack map's.
        let grid = match &r.map {
            Some(m) => cx
                .pack()
                .maps
                .get(m)
                .and_then(|d| d.tile_grid().ok())
                .map(|g| (g.width as i32, g.height as i32)),
            None => r.scene.as_ref().map(|_| (128, 128)),
        };
        if on_ground && !r.points.is_empty() {
            cx.warning(
                &format!("{at}.points"),
                "a map or overworld race takes its centerline from `waypoints`",
            );
        }
        let line = race_line(r);
        let sprint = r.course == RaceCourse::Sprint;
        let need = if sprint { 2 } else { 3 };
        let field = if on_ground { "waypoints" } else { "points" };
        if line.len() < need {
            cx.error(
                &format!("{at}.{field}"),
                format!(
                    "a {} needs at least {need} points",
                    if sprint { "sprint" } else { "circuit" }
                ),
            );
            continue;
        }
        let segments = if sprint { line.len() - 1 } else { line.len() };
        for k in 0..segments {
            if line[k] == line[(k + 1) % line.len()] {
                cx.error(
                    &format!("{at}.{field}[{k}]"),
                    "two consecutive points coincide",
                );
            }
        }
        if r.half_width < 20 {
            cx.error(
                &format!("{at}.half_width"),
                "a track is at least 20 units each side of its line",
            );
        }
        if !(1..=8).contains(&r.racers) {
            cx.error(&format!("{at}.racers"), "a race seats 1..=8 racers");
        }
        if r.rivals.len() + 1 > usize::from(r.racers.max(1)) {
            cx.warning(
                &format!("{at}.rivals"),
                "more rival names than the race seats AI racers",
            );
        }
        for (k, &b) in r.boost_segments.iter().enumerate() {
            if usize::from(b) >= segments {
                cx.error(
                    &format!("{at}.boost_segments[{k}]"),
                    format!("the course has segments 0..{segments}"),
                );
            }
        }
        for (k, p) in r.pickups.iter().enumerate() {
            let pos = if on_ground {
                let (w, h) = grid.unwrap_or((i32::MAX, i32::MAX));
                if p.at[0] < 0 || p.at[1] < 0 || p.at[0] >= w || p.at[1] >= h {
                    cx.error(
                        &format!("{at}.pickups[{k}].at"),
                        format!("tile {:?} is off the map", p.at),
                    );
                    continue;
                }
                [
                    (i64::from(p.at[0]) * 128 + 64) / 2,
                    (i64::from(p.at[1]) * 128 + 64) / 2,
                ]
            } else {
                [i64::from(p.at[0]), i64::from(p.at[1])]
            };
            let off = (0..segments)
                .map(|s| segment_distance(pos, line[s], line[(s + 1) % line.len()]))
                .fold(f64::INFINITY, f64::min);
            // A hop lets a racer run a full track width past the edge.
            if off > f64::from(r.half_width) * 2.0 {
                cx.warning(
                    &format!("{at}.pickups[{k}].at"),
                    "lies beyond a hop's reach of the course; no racer can take it",
                );
            }
        }
    }
}

/// `modes.toml`'s rules: the party nights. (Instance ids are the section's
/// own, hyphenated ones included, so they are checked here rather than
/// declared as pack-wide content ids.)
impl crate::validate::SectionRules for ModeSection {
    fn check(&self, cx: &mut crate::validate::Checker<'_>) {
        crate::validate::check_duel_tables(self, cx);
        check_races(self, cx);
        let mut seen = std::collections::BTreeSet::new();
        for (i, n) in self.party_nights.iter().enumerate() {
            let at = format!("party_nights[{i}]");
            if n.id.is_empty() || !seen.insert(n.id.as_str()) {
                cx.error(
                    &at,
                    format!("party night id {:?} is empty or repeated", n.id),
                );
            }
            if instance_kind(self, &n.id).is_some() {
                cx.error(
                    &format!("{at}.id"),
                    format!("{:?} is already a mode instance's id", n.id),
                );
            }
            if let Some(r) = &n.location {
                cx.disc_ref(&format!("{at}.location"), r);
            }
            if n.rounds.is_empty() {
                cx.error(
                    &format!("{at}.rounds"),
                    "a party night plays at least one round",
                );
            }
            if n.points.iter().all(|&p| p == 0) {
                cx.warning(&format!("{at}.points"), "no place scores any points");
            }
            if !(2..=6).contains(&n.players) {
                cx.error(&format!("{at}.players"), "a night seats 2..=6 players");
            }
            if let Some(pd) = &n.podium {
                check_podium(pd, &format!("{at}.podium"), cx);
            }
            if n.rivals.len() + 1 > usize::from(n.players.max(2)) {
                cx.warning(
                    &format!("{at}.rivals"),
                    "more rival names than a night played alone seats",
                );
            }
            for (j, r) in n.rounds.iter().enumerate() {
                let at = format!("{at}.rounds[{j}]");
                let Some(kind) = instance_kind(self, &r.mode) else {
                    cx.error(
                        &format!("{at}.mode"),
                        format!(
                            "no poker, duel, golf, race or prop hunt instance {:?}",
                            r.mode
                        ),
                    );
                    continue;
                };
                let mut misfit = |field: &str, set: bool, fits: bool| {
                    if set && !fits {
                        cx.error(
                            &format!("{at}.{field}"),
                            format!("`{field}` does not apply to instance {:?}", r.mode),
                        );
                    }
                };
                let poker = kind == InstanceKind::Poker;
                misfit("hands", r.hands.is_some(), poker);
                misfit("stack", r.stack.is_some(), poker);
                misfit(
                    "holes",
                    !r.holes.is_empty(),
                    matches!(kind, InstanceKind::Golf { .. }),
                );
                misfit("laps", r.laps.is_some(), kind == InstanceKind::Race);
                misfit("rounds", r.rounds.is_some(), kind == InstanceKind::PropHunt);
                let sprint = self
                    .races
                    .iter()
                    .any(|t| t.id == r.mode && t.course == RaceCourse::Sprint);
                if r.laps.is_some() && sprint {
                    cx.warning(
                        &format!("{at}.laps"),
                        format!("{:?} is a sprint, run once; `laps` does nothing", r.mode),
                    );
                }
                if let InstanceKind::Golf { holes } = kind {
                    for (k, &h) in r.holes.iter().enumerate() {
                        if h == 0 || usize::from(h) > holes {
                            cx.error(
                                &format!("{at}.holes[{k}]"),
                                format!("hole {h}: {:?} has holes 1..={holes}", r.mode),
                            );
                        }
                    }
                }
                if r.hands == Some(0)
                    || r.stack == Some(0)
                    || r.laps == Some(0)
                    || r.rounds == Some(0)
                {
                    cx.error(
                        &at,
                        "a round's hands, stack, laps and rounds are at least 1",
                    );
                }
                if r.wager > 50 {
                    cx.error(&format!("{at}.wager"), "a wager stakes 0..=50 percent");
                }
            }
            for (j, p) in n.prizes.iter().enumerate() {
                let at = format!("{at}.prizes[{j}]");
                if p.place == 0 {
                    cx.error(&format!("{at}.place"), "places count from 1");
                }
                let cards = &cx.pack().cards;
                let missing_boosters: Vec<String> = p
                    .boosters
                    .iter()
                    .filter(|b| cards.booster(b).is_none())
                    .cloned()
                    .collect();
                let missing_cards: Vec<String> = p
                    .cards
                    .iter()
                    .filter(|c| cards.card(c).is_none())
                    .cloned()
                    .collect();
                for b in missing_boosters {
                    cx.error(&format!("{at}.boosters"), format!("no booster {b:?}"));
                }
                for c in missing_cards {
                    cx.error(&format!("{at}.cards"), format!("no card {c:?}"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_partial_instances_with_defaults() {
        let text = r#"
[[poker]]
id = "sunken-table"
seats = 4
currency = "coins"

[[golf]]
id = "links"
[[golf.holes]]
par = 2
rows = ['#####', '#T.O#', '#####']

[[races]]
id = "loop"
points = [[0, 0], [1000, 0], [1000, 1000]]

[[prop_hunt]]
id = "yard"
props = [{ id = "barrel", radius = 32 }]
"#;
        let s: ModeSection = toml::from_str(text).unwrap();
        assert_eq!(s.poker[0].big_blind, 20);
        assert_eq!(s.poker[0].currency, Currency::Coins);
        assert_eq!(s.golf[0].holes[0].rows.len(), 3);
        assert_eq!(s.races[0].laps, 3);
        assert_eq!(s.prop_hunt[0].props[0].radius, 32);
        assert_eq!(s.prop_hunt[0].hunter_health, 100);
    }

    #[test]
    fn parses_map_courses_and_tracks() {
        let text = r#"
[[golf]]
id = "green"
map = "tower_green"
surfaces = { "," = "rough", "~" = "water" }
[[golf.holes]]
par = 3
tee = [2, 2]
cup = [9, 5]
area = [1, 1, 10, 6]

[[races]]
id = "ring"
map = "tower_ring"
waypoints = [[2, 2], [12, 2], [12, 10], [2, 10]]
"#;
        let s: ModeSection = toml::from_str(text).unwrap();
        let g = &s.golf[0];
        assert_eq!(g.map.as_deref(), Some("tower_green"));
        assert_eq!(g.surfaces.get("~"), Some(&GolfSurface::Water));
        assert_eq!(g.holes[0].cup, Some([9, 5]));
        assert_eq!(g.holes[0].area, Some([1, 1, 10, 6]));
        assert!(g.holes[0].rows.is_empty());
        assert_eq!(s.races[0].waypoints.len(), 4);
        assert_eq!(s.races[0].map.as_deref(), Some("tower_ring"));
    }

    #[test]
    fn parses_a_party_night_with_defaults() {
        let text = r#"
[[party_nights]]
id = "night"
[[party_nights.rounds]]
mode = "links"
holes = [2]
[[party_nights.rounds]]
mode = "table"
hands = 3
stack = 300
wager = 25
[[party_nights.prizes]]
place = 1
gold = 500
boosters = ["b"]
"#;
        let s: ModeSection = toml::from_str(text).unwrap();
        let n = s.party_night("night").unwrap();
        assert_eq!(n.points, vec![10, 6, 4, 2]);
        assert!(n.double_final && !n.last_place_picks);
        assert_eq!(n.order, PartyOrder::Fixed);
        assert_eq!(n.rounds[0].holes, vec![2]);
        assert_eq!(n.rounds[1].wager, 25);
        assert_eq!(n.prizes[0].boosters, vec!["b"]);
        assert!(s.has_instance("night"));
    }
}
