//! One running mode of any kind, for a host that seats one session at a
//! time.
//!
//! The play hosts do not care which rules engine is running: they enter a
//! mode instance by id, tick it with the pad, draw its view and settle its
//! results. [`ActiveMode`] is that seam, an enum over the five sessions
//! with the same [`ModeSession`] surface, plus what a screen needs beyond
//! the session's own view (the golf hole's tiles, the race track, the prop
//! hunt arena, the duel's card names).
//!
//! Instances come from a pack's `modes.toml` / `cards.toml`, or from the
//! built-in set ([`builtin_sections`]) a host offers when no pack is
//! active, so every mode can be played and tested without one.

use std::collections::BTreeMap;

use legaia_expansion_format::cards::{CardSection, RewardSource};
use legaia_expansion_format::map::MapDef;
use legaia_expansion_format::modes::ModeSection;

use crate::cards::CardBook;
use crate::cards::duel::{DuelConfig, DuelEvent, DuelSession, DuelView};
use crate::cards::table::DuelTableFrame;
use crate::golf::course::Course;
use crate::golf::{GolfConfig, GolfEvent, GolfSession, GolfView};
use crate::map_frame::MapFrame;
use crate::poker::table::PokerTableFrame;
use crate::poker::{Action, PokerConfig, PokerEvent, PokerSession, PokerView};
use crate::prop_hunt::{Arena, HuntEvent, HuntView, PropHuntConfig, PropHuntSession};
use crate::racing::{RaceConfig, RaceEvent, RaceSession, RaceView, Track};
use crate::session::{AiTier, ModeResults, ModeRng, ModeSession, PadWord, Reward, SeatKind};

/// Which rules engine an instance runs.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum ModeKind {
    Poker,
    CardDuel,
    Golf,
    Race,
    PropHunt,
}

impl ModeKind {
    pub const ALL: [Self; 5] = [
        Self::Poker,
        Self::CardDuel,
        Self::Golf,
        Self::Race,
        Self::PropHunt,
    ];

    /// The kind as a player reads it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Poker => "Poker",
            Self::CardDuel => "Grid Duel",
            Self::Golf => "Golf",
            Self::Race => "Race",
            Self::PropHunt => "Prop Hunt",
        }
    }

    /// One line on what the kind is played as, for the mode picker's
    /// focused row.
    pub fn blurb(self) -> &'static str {
        match self {
            Self::Poker => "Texas Hold'em at a table of players.",
            Self::CardDuel => "A card battle on a 3x3 grid: a higher side takes the card it faces.",
            Self::Golf => "Mini-golf: sink the ball in the fewest strokes.",
            Self::Race => "A race through the course's checkpoints.",
            Self::PropHunt => "Hiders take the shape of a prop in the scene; seekers find them.",
        }
    }
}

/// One playable instance of a section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeEntry {
    pub id: String,
    pub name: String,
    pub kind: ModeKind,
}

/// Every instance in `section`, in file order, poker first.
pub fn entries(section: &ModeSection) -> Vec<ModeEntry> {
    let mut out = Vec::new();
    let mut push = |id: &str, name: &str, kind| {
        out.push(ModeEntry {
            id: id.to_string(),
            name: if name.is_empty() { id } else { name }.to_string(),
            kind,
        })
    };
    for t in &section.poker {
        push(&t.id, &t.name, ModeKind::Poker);
    }
    for d in &section.card_duels {
        push(&d.id, &d.name, ModeKind::CardDuel);
    }
    for c in &section.golf {
        push(&c.id, &c.name, ModeKind::Golf);
    }
    for r in &section.races {
        push(&r.id, &r.name, ModeKind::Race);
    }
    for a in &section.prop_hunt {
        push(&a.id, &a.name, ModeKind::PropHunt);
    }
    out
}

/// The pack map instance `id` is played on and the spawn it is entered at,
/// when it names one (a golf course or a race with `map = "<id>"`).
pub fn instance_map(section: &ModeSection, id: &str) -> Option<(String, String)> {
    if let Some(c) = section.golf.iter().find(|c| c.id == id) {
        return c.map.clone().map(|m| (m, c.spawn.clone()));
    }
    if let Some(t) = section.poker.iter().find(|t| t.id == id) {
        return t
            .table
            .as_ref()
            .and(t.map.clone())
            .map(|m| (m, t.spawn.clone()));
    }
    if let Some(d) = section.card_duels.iter().find(|d| d.id == id) {
        return d
            .table
            .as_ref()
            .and(d.map.clone())
            .map(|m| (m, d.spawn.clone()));
    }
    let r = section.races.iter().find(|r| r.id == id)?;
    r.map.clone().map(|m| (m, r.spawn.clone()))
}

/// The retail scene instance `id` is played on, when it is a race run on a
/// kingdom overworld (`scene = "map01"`).
pub fn instance_scene(section: &ModeSection, id: &str) -> Option<String> {
    let r = section.races.iter().find(|r| r.id == id)?;
    r.scene.clone().filter(|_| r.map.is_none())
}

const BUILTIN_MODES: &str = include_str!("../builtin/modes.toml");
const BUILTIN_CARDS: &str = include_str!("../builtin/cards.toml");

/// The built-in mode and card sections: one practice instance of every
/// kind, offered while no pack is active. Parsed once.
pub fn builtin_sections() -> &'static (ModeSection, CardSection) {
    static BUILTIN: std::sync::OnceLock<(ModeSection, CardSection)> = std::sync::OnceLock::new();
    BUILTIN.get_or_init(parse_builtin)
}

fn parse_builtin() -> (ModeSection, CardSection) {
    let mut files = legaia_expansion_format::PackFiles::new();
    files.insert(
        "pack.toml".into(),
        b"id = \"builtin\"\nname = \"Built-in modes\"\nversion = \"1.0.0\"\n".to_vec(),
    );
    files.insert("modes.toml".into(), BUILTIN_MODES.as_bytes().to_vec());
    files.insert("cards.toml".into(), BUILTIN_CARDS.as_bytes().to_vec());
    let pack = legaia_expansion_format::ExpansionPack::from_files(&files)
        .expect("the built-in mode files parse");
    (pack.modes, pack.cards)
}

/// Why an instance could not be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildError {
    /// No instance has this id.
    UnknownInstance(String),
    /// The instance's data is unusable; the message names the problem.
    Invalid(String),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownInstance(id) => write!(f, "no mode instance `{id}`"),
            Self::Invalid(m) => f.write_str(m),
        }
    }
}

/// Host choices an instance does not carry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BuildOptions {
    /// The player's duel deck. `None` takes the first five cards of the
    /// card section (the starter deck until a collection supplies one).
    pub player_deck: Option<Vec<String>>,
    /// AI opponents on a golf round; empty for one rival at the course's own
    /// `ai_tier`.
    pub golf_ai: Vec<AiTier>,
}

/// The session behind an [`ActiveMode`].
#[derive(Debug, Clone)]
pub enum ModeRunner {
    Poker(Box<PokerSession>),
    Duel(Box<DuelSession>),
    Golf(Box<GolfSession>),
    Race(Box<RaceSession>),
    PropHunt(Box<PropHuntSession>),
}

/// A running instance: the session plus the labels its screen shows.
#[derive(Debug, Clone)]
pub struct ActiveMode {
    pub id: String,
    pub name: String,
    pub runner: ModeRunner,
    /// Card id -> card name, for the duel's hands.
    pub card_names: BTreeMap<String, String>,
    /// The seat this machine's player sits in: the one the screens draw as
    /// "You" and the one [`Self::settle`] settles for. `0` offline; a
    /// networked session seats each peer where the room put it.
    pub local_seat: usize,
    /// Each seat's player name, by seat (a networked session's room names;
    /// empty offline, and an empty name reads as the seat number).
    pub seat_names: Vec<String>,
    /// This machine's player holds no seat and watches the table (a party
    /// night's players outside a Grid Duel match, a late joiner): no seat
    /// is "You", and [`Self::local_seat`] only picks the side drawn near.
    pub watching: bool,
    /// A view received from a hosting peer, drawn in place of the local
    /// session's (a host-authoritative guest holds the session only for its
    /// labels; see [`Self::set_remote_view`]).
    remote_view: Option<ModeView>,
    /// The hosting peer's results, once its session ended.
    remote_results: Option<ModeResults>,
    book: CardBook,
    /// A race's placement on its pack map (golf keeps one per hole).
    race_frame: Option<MapFrame>,
    /// A duel's table on its pack map.
    duel_table: Option<DuelTableFrame>,
    /// A poker table on its pack map.
    poker_table: Option<PokerTableFrame>,
    /// The names the instance gives its AI seats (`rivals`), by
    /// seat; read under [`Self::seat_names`].
    rival_names: Vec<String>,
}

/// A view of whichever session is running. A per-frame snapshot, built
/// and dropped by the draw, so the duel's larger variant is not boxed.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeView {
    Poker(PokerView),
    Duel(DuelView),
    Golf(GolfView),
    Race(RaceView),
    PropHunt(HuntView),
}

/// What a finished instance hands the host: the session's results plus the
/// pack's mode-source card rewards for a win.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settlement {
    pub results: ModeResults,
    /// The local seat's place.
    pub place: u8,
    /// Whether that place wins the game: first, and for a duel alone there,
    /// since a draw takes no prize.
    pub won: bool,
}

impl ActiveMode {
    /// Build instance `id` of `modes`, with `cards` supplying the duel's
    /// card book and the mode rewards.
    pub fn build(
        modes: &ModeSection,
        cards: &CardSection,
        id: &str,
        seed: u64,
        opts: &BuildOptions,
    ) -> Result<Self, BuildError> {
        Self::build_with_maps(modes, cards, &BTreeMap::new(), id, seed, opts)
    }

    /// [`Self::build`] with the pack's maps, which a golf course or a race
    /// played on a map ([`instance_map`]) is laid out from. Without its map
    /// such an instance is refused.
    pub fn build_with_maps(
        modes: &ModeSection,
        cards: &CardSection,
        maps: &BTreeMap<String, MapDef>,
        id: &str,
        seed: u64,
        opts: &BuildOptions,
    ) -> Result<Self, BuildError> {
        let book = CardBook::new(cards.clone());
        let mut race_frame = None;
        let mut rival_names = Vec::new();
        let mut duel_table = None;
        let mut poker_table = None;
        let invalid = |e: &dyn std::fmt::Debug| BuildError::Invalid(format!("{id}: {e:?}"));
        let (name, runner) = if let Some(t) = modes.poker.iter().find(|t| t.id == id) {
            let cfg = PokerConfig::from_table(t, seed);
            if let Some(map) = &t.map {
                poker_table = PokerTableFrame::from_table(t, maps.get(map), map, cfg.seats.len())
                    .map_err(|e| invalid(&e))?;
            }
            (&t.name, ModeRunner::Poker(Box::new(PokerSession::new(cfg))))
        } else if let Some(d) = modes.card_duels.iter().find(|d| d.id == id) {
            let deck = match &opts.player_deck {
                Some(deck) => deck.clone(),
                None => cards.cards.iter().take(5).map(|c| c.id.clone()).collect(),
            };
            let cfg = DuelConfig::from_duel(d, &book, &deck, seed).map_err(|e| invalid(&e))?;
            if let Some(map) = &d.map {
                duel_table =
                    DuelTableFrame::from_duel(d, maps.get(map), map).map_err(|e| invalid(&e))?;
            }
            (&d.name, ModeRunner::Duel(Box::new(DuelSession::new(cfg))))
        } else if let Some(c) = modes.golf.iter().find(|c| c.id == id) {
            let own = [c.ai_tier.into()];
            let ai = match opts.golf_ai.as_slice() {
                [] => &own[..],
                seated => seated,
            };
            let cfg = match &c.map {
                Some(_) => GolfConfig::from_map_course(c, maps, ai, seed),
                None => GolfConfig::from_course(c, ai, seed),
            }
            .map_err(|e| invalid(&e))?;
            rival_names = seat_rivals(&c.rivals);
            (&c.name, ModeRunner::Golf(Box::new(GolfSession::new(cfg))))
        } else if let Some(r) = modes.races.iter().find(|r| r.id == id) {
            let cfg = match (&r.map, &r.scene) {
                (None, Some(scene)) => {
                    let (cfg, frame) =
                        RaceConfig::from_scene(r, scene, seed).map_err(|e| invalid(&e))?;
                    race_frame = Some(frame);
                    cfg
                }
                (Some(map), _) => {
                    let def = maps.get(map).ok_or_else(|| {
                        BuildError::Invalid(format!("{id}: the pack has no map `{map}`"))
                    })?;
                    let (cfg, frame) =
                        RaceConfig::from_map(r, def, map, seed).map_err(|e| invalid(&e))?;
                    race_frame = Some(frame);
                    cfg
                }
                (None, None) => RaceConfig::from_def(r, seed).map_err(|e| invalid(&e))?,
            };
            rival_names = (0..cfg.seats.len())
                .map(|s| {
                    if s == 0 {
                        String::new()
                    } else {
                        crate::racing::rival_name(r, s)
                    }
                })
                .collect();
            (&r.name, ModeRunner::Race(Box::new(RaceSession::new(cfg))))
        } else if let Some(a) = modes.prop_hunt.iter().find(|a| a.id == id) {
            let cfg = PropHuntConfig::from_arena(a, seed).map_err(|e| invalid(&e))?;
            rival_names = seat_rivals(&a.rivals);
            (
                &a.name,
                ModeRunner::PropHunt(Box::new(PropHuntSession::new(cfg))),
            )
        } else {
            return Err(BuildError::UnknownInstance(id.to_string()));
        };
        let card_names = cards
            .cards
            .iter()
            .map(|c| (c.id.clone(), c.name.clone()))
            .collect();
        Ok(Self {
            id: id.to_string(),
            name: if name.is_empty() { id } else { name }.to_string(),
            runner,
            card_names,
            local_seat: 0,
            seat_names: Vec::new(),
            watching: false,
            remote_view: None,
            remote_results: None,
            book,
            race_frame,
            duel_table,
            poker_table,
            rival_names,
        })
    }

    /// Where the session is played on its pack map (or, for a race run on
    /// an overworld, its retail scene - [`MapFrame::scene`]): the golf hole
    /// in play, or the race track. `None` for an instance with no map, which
    /// a host draws as its top-down screen.
    pub fn map_frame(&self) -> Option<&MapFrame> {
        match &self.runner {
            ModeRunner::Golf(s) => s.frame(),
            ModeRunner::Race(_) => self.race_frame.as_ref(),
            ModeRunner::Duel(_) => self.duel_table.as_ref().map(|t| &t.frame),
            ModeRunner::Poker(_) => self.poker_table.as_ref().map(|t| &t.frame),
            _ => None,
        }
    }

    /// A duel's table on its pack map, when it is played at one.
    pub fn duel_table(&self) -> Option<&DuelTableFrame> {
        self.duel_table.as_ref()
    }

    /// A poker table on its pack map, when the game is played at one.
    pub fn poker_table(&self) -> Option<&PokerTableFrame> {
        self.poker_table.as_ref()
    }

    /// The card book the duel's hands come from (names, art).
    pub fn book(&self) -> &CardBook {
        &self.book
    }

    pub fn kind(&self) -> ModeKind {
        match &self.runner {
            ModeRunner::Poker(_) => ModeKind::Poker,
            ModeRunner::Duel(_) => ModeKind::CardDuel,
            ModeRunner::Golf(_) => ModeKind::Golf,
            ModeRunner::Race(_) => ModeKind::Race,
            ModeRunner::PropHunt(_) => ModeKind::PropHunt,
        }
    }

    /// Advance one frame; returns this tick's events as log lines.
    pub fn tick(&mut self, pads: &[PadWord]) -> Vec<String> {
        let me = self.viewer_seat();
        self.tick_for(pads, &[me]).pop().unwrap_or_default()
    }

    /// Advance one frame; returns this tick's events as log lines once per
    /// seat in `viewers`, each worded for that seat ("You" where it is the
    /// viewer) - a hosting peer words its guests' logs this way.
    pub fn tick_for(&mut self, pads: &[PadWord], viewers: &[usize]) -> Vec<Vec<String>> {
        fn lines<E>(
            ev: &[E],
            viewers: &[usize],
            names: &[String],
            f: impl Fn(&E, &Namer<'_>) -> Option<String>,
        ) -> Vec<Vec<String>> {
            viewers
                .iter()
                .map(|&me| {
                    let n = Namer { me, names };
                    ev.iter().filter_map(|e| f(e, &n)).collect()
                })
                .collect()
        }
        let names = &self.log_names();
        match &mut self.runner {
            ModeRunner::Poker(s) => lines(&s.tick(pads), viewers, names, poker_line),
            ModeRunner::Duel(s) => lines(&s.tick(pads), viewers, names, |e, n| {
                duel_line(e, &self.card_names, n)
            }),
            ModeRunner::Golf(s) => lines(&s.tick(pads), viewers, names, golf_line),
            ModeRunner::Race(s) => lines(&s.tick(pads), viewers, names, race_line),
            ModeRunner::PropHunt(s) => lines(&s.tick(pads), viewers, names, hunt_line),
        }
    }

    /// [`Self::tick_for`] for prop hunt with host-authored positions
    /// ([`PropHuntSession::tick_with_positions`]); any other mode ignores
    /// `positions`.
    pub fn tick_for_positions(
        &mut self,
        pads: &[PadWord],
        positions: &[Option<crate::fixed::Vec2>],
        viewers: &[usize],
    ) -> Vec<Vec<String>> {
        let names = &self.log_names();
        match &mut self.runner {
            ModeRunner::PropHunt(s) => {
                let ev = s.tick_with_positions(pads, positions);
                viewers
                    .iter()
                    .map(|&me| {
                        let n = Namer { me, names };
                        ev.iter().filter_map(|e| hunt_line(e, &n)).collect()
                    })
                    .collect()
            }
            _ => self.tick_for(pads, viewers),
        }
    }

    /// [`Self::tick`] for prop hunt with host-authored positions
    /// ([`PropHuntSession::tick_with_positions`]); any other mode ticks
    /// normally and ignores `positions`.
    pub fn tick_with_positions(
        &mut self,
        pads: &[PadWord],
        positions: &[Option<crate::fixed::Vec2>],
    ) -> Vec<String> {
        let me = self.viewer_seat();
        let names = &self.log_names();
        match &mut self.runner {
            ModeRunner::PropHunt(s) => {
                let n = Namer { me, names };
                s.tick_with_positions(pads, positions)
                    .iter()
                    .filter_map(|e| hunt_line(e, &n))
                    .collect()
            }
            _ => self.tick(pads),
        }
    }

    /// Seats in the session.
    pub fn seats(&self) -> usize {
        match &self.runner {
            ModeRunner::Poker(s) => s.seats(),
            ModeRunner::Duel(s) => s.seats(),
            ModeRunner::Golf(s) => s.seats(),
            ModeRunner::Race(s) => s.seats(),
            ModeRunner::PropHunt(s) => s.seats(),
        }
    }

    /// Who drives `seat`.
    pub fn seat_kind(&self, seat: usize) -> SeatKind {
        match &self.runner {
            ModeRunner::Poker(s) => s.seat_kind(seat),
            ModeRunner::Duel(s) => s.seat_kind(seat),
            ModeRunner::Golf(s) => s.seat_kind(seat),
            ModeRunner::Race(s) => s.seat_kind(seat),
            ModeRunner::PropHunt(s) => s.seat_kind(seat),
        }
    }

    /// Hand `seat` to a human or the AI from the next tick on.
    pub fn set_seat_kind(&mut self, seat: usize, kind: SeatKind) {
        match &mut self.runner {
            ModeRunner::Poker(s) => s.set_seat_kind(seat, kind),
            ModeRunner::Duel(s) => s.set_seat_kind(seat, kind),
            ModeRunner::Golf(s) => s.set_seat_kind(seat, kind),
            ModeRunner::Race(s) => s.set_seat_kind(seat, kind),
            ModeRunner::PropHunt(s) => s.set_seat_kind(seat, kind),
        }
    }

    /// Draw `view` in place of the session's own (a host-authoritative
    /// guest's copy of the host's table), and finish with `results` once the
    /// host's session has; `None` returns to the session's own.
    pub fn set_remote_view(&mut self, view: Option<ModeView>, results: Option<ModeResults>) {
        self.remote_results = view.as_ref().and(results);
        self.remote_view = view;
    }

    /// Whether the drawn view is a hosting peer's.
    pub fn has_remote_view(&self) -> bool {
        self.remote_view.is_some()
    }

    /// Seat `seat` as this machine's player reads it: "You" for
    /// [`Self::local_seat`] (unless [`Self::watching`]), else the seat's
    /// player name, else the name a table gives its NPC, else the name the
    /// instance gives the seat (a race's rivals), else "Seat N".
    pub fn seat_name(&self, seat: usize) -> String {
        self.seat_label(seat, &format!("Seat {}", seat + 1))
    }

    /// Each seat's name for a log line, before "You" is worded in: the seat's
    /// player, else the name a table or the instance gives its AI seat;
    /// empty for a seat with neither.
    pub fn log_names(&self) -> Vec<String> {
        (0..self.seats())
            .map(|seat| {
                let player = self.seat_names.get(seat).filter(|n| !n.is_empty());
                let table = || {
                    let t = self.poker_table.as_ref()?;
                    Some(&t.player_for(seat)?.name)
                };
                let opponent = || {
                    let t = self.duel_table.as_ref().filter(|_| seat != 0)?;
                    Some(&t.opponent.as_ref()?.name)
                };
                player
                    .or_else(table)
                    .or_else(opponent)
                    .or_else(|| self.rival_names.get(seat))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect()
    }

    /// The seat this machine's log lines are worded for: the local seat, or
    /// none (`usize::MAX`) for a watcher.
    pub fn viewer_seat(&self) -> usize {
        if self.watching {
            usize::MAX
        } else {
            self.local_seat
        }
    }

    /// Whether `seat` is this machine's player's.
    pub fn is_you(&self, seat: usize) -> bool {
        !self.watching && seat == self.local_seat
    }

    /// [`Self::seat_name`] with `fallback` for a seat with no name (the
    /// duel's "Rival").
    pub fn seat_label(&self, seat: usize, fallback: &str) -> String {
        if self.is_you(seat) {
            return "You".to_string();
        }
        let player = self.seat_names.get(seat).filter(|n| !n.is_empty());
        if seat != self.local_seat && player.is_none() {
            if let Some(t) = &self.poker_table {
                return t.seat_name(seat, self.local_seat);
            }
            if let Some(n) = self
                .duel_table
                .as_ref()
                .and_then(|t| t.opponent.as_ref())
                .filter(|n| !n.name.is_empty())
            {
                return n.name.clone();
            }
        }
        match player {
            Some(n) => n.clone(),
            None => match self.rival_names.get(seat) {
                Some(n) if !n.is_empty() && seat != self.local_seat => n.clone(),
                _ => fallback.to_string(),
            },
        }
    }

    pub fn view(&self) -> ModeView {
        if let Some(v) = &self.remote_view {
            return v.clone();
        }
        match &self.runner {
            ModeRunner::Poker(s) => ModeView::Poker(s.view()),
            ModeRunner::Duel(s) => ModeView::Duel(s.view()),
            ModeRunner::Golf(s) => ModeView::Golf(s.view()),
            ModeRunner::Race(s) => ModeView::Race(s.view()),
            ModeRunner::PropHunt(s) => ModeView::PropHunt(s.view()),
        }
    }

    /// The seat a turn-based table waits on: the poker seat to bet, the
    /// Grid Duel seat to pick (or to take its spoils). `None` between turns
    /// and for a real-time mode.
    pub fn waiting_on(&self) -> Option<usize> {
        use crate::cards::duel::DuelPhase;
        match self.view() {
            ModeView::Poker(v) => match v.phase {
                crate::poker::Phase::Betting(_) => v.to_act,
                _ => None,
            },
            ModeView::Duel(v) => match v.phase {
                DuelPhase::PickCard { seat } | DuelPhase::PickCell { seat, .. } => Some(seat),
                DuelPhase::Spoils { winner } => Some(winner),
                DuelPhase::Finished => None,
            },
            _ => None,
        }
    }

    pub fn is_finished(&self) -> bool {
        if self.remote_view.is_some() {
            return self.remote_results.is_some();
        }
        match &self.runner {
            ModeRunner::Poker(s) => s.is_finished(),
            ModeRunner::Duel(s) => s.is_finished(),
            ModeRunner::Golf(s) => s.is_finished(),
            ModeRunner::Race(s) => s.is_finished(),
            ModeRunner::PropHunt(s) => s.is_finished(),
        }
    }

    pub fn results(&self) -> Option<ModeResults> {
        if self.remote_view.is_some() {
            return self.remote_results.clone();
        }
        match &self.runner {
            ModeRunner::Poker(s) => s.results(),
            ModeRunner::Duel(s) => s.results(),
            ModeRunner::Golf(s) => s.results(),
            ModeRunner::Race(s) => s.results(),
            ModeRunner::PropHunt(s) => s.results(),
        }
    }

    pub fn state_hash(&self) -> u64 {
        match &self.runner {
            ModeRunner::Poker(s) => s.state_hash(),
            ModeRunner::Duel(s) => s.state_hash(),
            ModeRunner::Golf(s) => s.state_hash(),
            ModeRunner::Race(s) => s.state_hash(),
            ModeRunner::PropHunt(s) => s.state_hash(),
        }
    }

    /// The finished session's settlement: its results, plus a win's
    /// mode-source reward rules from the card section rolled on `rng`
    /// (granted to [`Self::local_seat`]). `None` before the session ends.
    pub fn settle(&self, rng: &mut ModeRng) -> Option<Settlement> {
        let mut results = self.results()?;
        let me = self.local_seat;
        let place = results
            .placements
            .iter()
            .find(|p| p.seat == me)
            .map_or(u8::MAX, |p| p.place);
        let firsts = results.placements.iter().filter(|p| p.place == 1);
        let won = place == 1 && (self.kind() != ModeKind::CardDuel || firsts.count() == 1);
        if won {
            let source = RewardSource::Mode {
                id: self.id.clone(),
            };
            for g in self.book.roll_rewards(&source, rng) {
                results.rewards.push(match g {
                    crate::cards::CardGrant::Booster(booster) => {
                        Reward::Booster { seat: me, booster }
                    }
                    crate::cards::CardGrant::Card(card) => Reward::Card { seat: me, card },
                });
            }
        }
        Some(Settlement {
            results,
            place,
            won,
        })
    }

    /// The golf hole in play.
    pub fn golf_course(&self) -> Option<&Course> {
        match &self.runner {
            ModeRunner::Golf(s) => Some(s.course()),
            _ => None,
        }
    }

    /// The race track.
    pub fn race_track(&self) -> Option<&Track> {
        match &self.runner {
            ModeRunner::Race(s) => Some(s.track()),
            _ => None,
        }
    }

    /// The prop hunt arena.
    pub fn hunt_arena(&self) -> Option<&Arena> {
        match &self.runner {
            ModeRunner::PropHunt(s) => Some(s.arena()),
            _ => None,
        }
    }

    /// Each prop kind's radius in world units, by prop index.
    pub fn hunt_prop_radii(&self) -> Vec<i32> {
        match &self.runner {
            ModeRunner::PropHunt(s) => s.prop_radii(),
            _ => Vec::new(),
        }
    }

    /// A card's display name (its id when the book has none).
    pub fn card_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.card_names.get(id).map_or(id, String::as_str)
    }

    /// How this instance is played, for a player who has not met it: what
    /// wins and what the buttons do, one screen line each (at most
    /// [`RULE_CHARS`] characters, buttons by their PlayStation names).
    pub fn rules(&self) -> Vec<String> {
        let hands: String;
        let mut out: Vec<&str> = Vec::new();
        match &self.runner {
            ModeRunner::Poker(s) => {
                out.extend([
                    "Best five cards of your two and the table's",
                    "five take the pot. Fold a hand you doubt.",
                    "Left/Right: pick fold, call, raise, all-in.",
                    "Up/Down: size the raise. Cross: do it.",
                ]);
                if let Some(n) = s.max_hands() {
                    hands = format!("Most chips after {n} hands wins.");
                    out.push(&hands);
                }
            }
            ModeRunner::Duel(s) => {
                out.extend([
                    "Take turns laying cards on a 3x3 board.",
                    "Where two cards touch, the higher side wins",
                    "and turns the other card to its colour.",
                ]);
                let cfg = s.config();
                if cfg.elemental_cells {
                    out.push("A marked cell: +1 to its element, -1 to others.");
                }
                if cfg.chain {
                    out.push("A card you turn can turn its neighbours too.");
                }
                out.push("Most cards at the end wins, hand included.");
                if cfg.stakes {
                    out.push("Stakes: the winner takes one of the loser's.");
                }
            }
            ModeRunner::Golf(_) => out.extend([
                "Sink the ball in the fewest strokes.",
                "Left/Right: aim. Hold Square for fine aim.",
                "Cross: start the meter, Cross again: strike.",
                "Water or off the course: +1 and play again.",
                "Sand and long grass slow the ball.",
            ]),
            ModeRunner::Race(_) => out.extend([
                "Pass every gate in order. First home wins.",
                "Cross: gas. Square: brake. Left/Right: steer.",
                "R1: boost, once the gauge is full.",
                "Run over a gem to take it, Triangle to use it.",
            ]),
            ModeRunner::PropHunt(_) => out.extend([
                "Hiders stand as props, hunters look for them.",
                "Hider: pick a prop, walk off, then keep still.",
                "Triangle taunts: a few points, but it is heard.",
                "Hunter: Cross checks the nearest prop. A wrong",
                "one costs health. Sides change every round.",
            ]),
        }
        out.into_iter().map(str::to_string).collect()
    }

    /// The poker table directly, for a host that collects actions without
    /// the pad menu.
    pub fn poker_mut(&mut self) -> Option<&mut PokerSession> {
        match &mut self.runner {
            ModeRunner::Poker(s) => Some(s),
            _ => None,
        }
    }
}

/// An instance's rival names by seat: the player's own seat has none.
fn seat_rivals(rivals: &[String]) -> Vec<String> {
    std::iter::once(String::new())
        .chain(rivals.iter().cloned())
        .collect()
}

/// The longest line [`ActiveMode::rules`] gives.
pub const RULE_CHARS: usize = 47;

/// A poker hand category as a player reads it.
pub fn category_label(c: crate::poker::hand::Category) -> &'static str {
    use crate::poker::hand::Category as C;
    match c {
        C::HighCard => "High card",
        C::Pair => "Pair",
        C::TwoPair => "Two pair",
        C::Trips => "Three of a kind",
        C::Straight => "Straight",
        C::Flush => "Flush",
        C::FullHouse => "Full house",
        C::Quads => "Four of a kind",
        C::StraightFlush => "Straight flush",
    }
}

/// How a mode's placement score reads ("chips", "strokes").
pub fn score_unit(kind: ModeKind) -> &'static str {
    match kind {
        ModeKind::Poker => "chips",
        ModeKind::CardDuel => "cards",
        ModeKind::Golf => "strokes",
        ModeKind::Race => "frames",
        ModeKind::PropHunt => "points",
    }
}

/// Seat `seat` as a player reads it: "You" for seat 0.
pub fn seat_name(seat: usize) -> String {
    seat_name_for(seat, 0)
}

/// Seat `seat` as the player in seat `me` reads it.
pub fn seat_name_for(seat: usize, me: usize) -> String {
    if seat == me {
        "You".to_string()
    } else {
        format!("Seat {}", seat + 1)
    }
}

/// How a log line names a seat for the player reading it: "You" for the
/// reader's own seat (`me`; `usize::MAX` for a watcher), else the seat's
/// player name when the session has one, else "Seat N".
#[derive(Debug, Clone, Copy)]
pub struct Namer<'a> {
    pub me: usize,
    pub names: &'a [String],
}

impl Namer<'_> {
    pub fn name(&self, seat: usize) -> String {
        if seat == self.me {
            return "You".to_string();
        }
        match self.names.get(seat) {
            Some(n) if !n.is_empty() => n.clone(),
            _ => seat_name_for(seat, usize::MAX),
        }
    }

    /// The seats named together with their verb: "You win", "Ivo wins",
    /// "You and Ivo win".
    pub fn list(&self, seats: &[usize], verb: &str) -> String {
        let plain = seats.len() > 1 || seats == [self.me];
        let verb = match (plain, verb) {
            (true, "be") => "are".to_string(),
            (false, "be") => "is".to_string(),
            (true, _) => verb.to_string(),
            (false, _) => format!("{verb}s"),
        };
        let names: Vec<String> = seats.iter().map(|&s| self.name(s)).collect();
        match names.split_last() {
            Some((last, rest)) if !rest.is_empty() => {
                format!("{} and {last} {verb}", rest.join(", "))
            }
            _ => format!("{} {verb}", names.concat()),
        }
    }
}

fn poker_line(e: &PokerEvent, n: &Namer<'_>) -> Option<String> {
    Some(match e {
        PokerEvent::HandStarted { hand, .. } => format!("Hand {hand}"),
        PokerEvent::Acted { seat, action } => {
            let who = n.name(*seat);
            match action {
                Action::Fold => format!("{who}: fold"),
                Action::Check => format!("{who}: check"),
                Action::Call => format!("{who}: call"),
                Action::RaiseTo(n) => format!("{who}: raise to {n}"),
                Action::AllIn => format!("{who}: all in"),
            }
        }
        PokerEvent::PotAwarded {
            winners,
            amount,
            hand,
            ..
        } => {
            let win = n.list(winners, "win");
            match hand {
                Some(h) => format!("{win} {amount} ({})", category_label(h.category())),
                None => format!("{win} {amount}"),
            }
        }
        PokerEvent::SeatBusted { seat } => format!("{} busted", n.name(*seat)),
        PokerEvent::Finished => "Table closed".to_string(),
        PokerEvent::BlindPosted { .. } | PokerEvent::Dealt { .. } => return None,
    })
}

fn duel_line(e: &DuelEvent, names: &BTreeMap<String, String>, n: &Namer<'_>) -> Option<String> {
    Some(match e {
        DuelEvent::Captured { by, chained, .. } => {
            let what = if *chained { "chain capture" } else { "capture" };
            format!("{}: {what}", n.name(*by))
        }
        DuelEvent::GameOver { scores } => format!("Final {} - {}", scores[0], scores[1]),
        DuelEvent::SpoilTaken { seat, card } => {
            let card = names.get(card).map_or(card.as_str(), String::as_str);
            format!("{} {card}", n.list(&[*seat], "take"))
        }
        DuelEvent::Placed { .. } => return None,
    })
}

fn golf_line(e: &GolfEvent, n: &Namer<'_>) -> Option<String> {
    Some(match e {
        GolfEvent::HoleStarted { hole } => format!("Hole {}", hole + 1),
        GolfEvent::Hazard { seat } => format!("{}: hazard, +1 stroke", n.name(*seat)),
        GolfEvent::Holed { seat, strokes } => {
            format!("{}: holed in {strokes}", n.name(*seat))
        }
        GolfEvent::PickedUp { seat } => format!("{}: picked up", n.name(*seat)),
        GolfEvent::Finished => "Round over".to_string(),
        GolfEvent::Struck { .. } | GolfEvent::WallHit { .. } | GolfEvent::HoleFinished { .. } => {
            return None;
        }
    })
}

fn race_line(e: &RaceEvent, n: &Namer<'_>) -> Option<String> {
    Some(match e {
        RaceEvent::Go => "Go!".to_string(),
        RaceEvent::Lap { seat, lap } => format!("{}: lap {}", n.name(*seat), lap + 1),
        RaceEvent::Finished { seat, place, .. } => {
            format!("{} finished #{place}", n.name(*seat))
        }
        RaceEvent::Used {
            seat,
            kind: crate::racing::PowerKind::Slow,
        } => format!("{} slowed the field", n.name(*seat)),
        RaceEvent::Blocked { seat, .. } => format!("{}: shield held", n.name(*seat)),
        RaceEvent::RaceOver => "Race over".to_string(),
        _ => return None,
    })
}

fn hunt_line(e: &HuntEvent, n: &Namer<'_>) -> Option<String> {
    Some(match e {
        HuntEvent::RoundStarted { round, hunters } => {
            format!("Round {}: {}", round + 1, n.list(hunters, "hunt"))
        }
        HuntEvent::HuntersReleased => "Hunters released".to_string(),
        HuntEvent::Found { hunter, hider } => {
            format!("{} found {}", n.name(*hunter), n.name(*hider))
        }
        HuntEvent::Missed { hunter, health, .. } => {
            format!("{}: just a prop, {health} health left", n.name(*hunter))
        }
        HuntEvent::HunterOut { seat } => format!("{} out", n.list(&[*seat], "be")),
        HuntEvent::Taunt { seat, .. } => n.list(&[*seat], "taunt"),
        HuntEvent::RoundOver { hunters_won } => if *hunters_won {
            "Hunters win the round"
        } else {
            "Hiders win the round"
        }
        .to_string(),
        HuntEvent::Finished => "Match over".to_string(),
        HuntEvent::PropChosen { .. } => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_lines_take_the_verb_their_seats_ask_for() {
        let names = ["", "Ivo", "Sable"].map(String::from);
        let n = Namer {
            me: 0,
            names: &names,
        };
        assert_eq!(n.list(&[0], "win"), "You win");
        assert_eq!(n.list(&[1], "win"), "Ivo wins");
        assert_eq!(n.list(&[0, 1, 2], "hunt"), "You, Ivo and Sable hunt");
        assert_eq!(n.list(&[0], "be"), "You are");
        assert_eq!(n.list(&[2], "be"), "Sable is");
    }

    #[test]
    fn builtin_offers_every_kind_and_builds() {
        let (modes, cards) = builtin_sections();
        let list = entries(modes);
        let kinds: Vec<ModeKind> = list.iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds,
            vec![
                ModeKind::Poker,
                ModeKind::CardDuel,
                ModeKind::Golf,
                ModeKind::Race,
                ModeKind::PropHunt
            ]
        );
        for e in &list {
            let m = ActiveMode::build(modes, cards, &e.id, 7, &BuildOptions::default())
                .unwrap_or_else(|err| panic!("{err}"));
            assert_eq!(m.kind(), e.kind);
            assert!(!m.is_finished());
        }
        assert_eq!(
            ActiveMode::build(modes, cards, "nope", 0, &BuildOptions::default()).unwrap_err(),
            BuildError::UnknownInstance("nope".into())
        );
    }

    #[test]
    fn a_won_mode_rolls_its_reward_rules() {
        let (modes, cards) = builtin_sections();
        let mut m =
            ActiveMode::build(modes, cards, "builtin-golf", 3, &BuildOptions::default()).unwrap();
        assert!(m.settle(&mut ModeRng::new(0)).is_none());
        // Strike every shot straight at full power from the player's pad;
        // the AI seat plays itself.
        let mut frames = 0;
        while !m.is_finished() && frames < 60 * 60 * 20 {
            let press = if frames % 8 == 0 {
                legaia_engine_system::pad::PadButton::Cross.mask()
            } else {
                0
            };
            m.tick(&[press]);
            frames += 1;
        }
        let s = m.settle(&mut ModeRng::new(0)).expect("the round ends");
        assert_eq!(s.results.placements.len(), 2);
        let booster = Reward::Booster {
            seat: 0,
            booster: "builtin-booster".into(),
        };
        assert_eq!(s.won, s.results.rewards.contains(&booster));
    }
}
