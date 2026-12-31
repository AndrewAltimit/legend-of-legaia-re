//! The `F12` panel's Tools page: the debug switches that otherwise take a
//! launch flag or an environment variable, and the minigame and game-mode
//! entries that otherwise take a keyboard key, so a controller player and a
//! player with no terminal reach them.
//!
//! Every switch is for this session only, as the browser play page's *Dev
//! menu* box and its battle tools are: nothing here is written to a settings
//! file, so a developer tool cannot come back on by itself on a later start.
//! The browser play page's twins are its dev-menu box, Auto-battle box,
//! *Overworld markers* box, *Original battle speed* box, Minigame list,
//! *Effect outlines* box, two *emulator timing* boxes, Party field, Battle BGM field, Learn spell row,
//! *Start a battle here* button, GameShark box (a file here: a window has
//! no text field), *Export session* button and *Copy report* button.

use super::*;
use legaia_engine_core::world::CdTiming;
use legaia_engine_save_state::WorldSaveState;
use std::path::PathBuf;

/// One row of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ToolRow {
    /// The original game's developer menu (`LEGAIA_DEV_MENU`).
    DevMenu,
    /// The window's diagnostic rows (`F1`).
    Diagnostics,
    /// The wide orbit vantage (`F3`).
    DebugCamera,
    /// Party turns resolve themselves (`--no-player-battle`).
    AutoBattle,
    /// The battle pass on retail's cadence (`LEGAIA_BATTLE_FRAME_CADENCE`).
    BattleCadence,
    /// Voiced field cutscenes paced on PCSX-Redux's CD timing
    /// (`LEGAIA_FIELD_CD_TIMING=pcsx-redux`): the page's *Cutscene
    /// voices: emulator timing* box.
    FieldVoicePacing,
    /// Voiced battle frames paced on PCSX-Redux's CD timing
    /// (`LEGAIA_BATTLE_CD_TIMING=pcsx-redux`): the page's *Battle
    /// voices: emulator timing* box.
    BattleVoicePacing,
    /// The port's overworld markers (`LEGAIA_WORLD_MAP_MARKERS`).
    OverworldMarkers,
    /// A wireframe box around every effect sprite (`LEGAIA_DIAG_FX`).
    EffectOutlines,
    /// The present party (`--party`); picked, then applied.
    Party,
    /// The track a fight plays (`--battle-bgm`); picked, then applied.
    BattleBgm,
    /// Teach a party member a spell (`--learn-spell`); picked, then applied.
    LearnSpell,
    /// Who [`Self::LearnSpell`] teaches: Vahn, Noa or Gala (the page's
    /// *Learn spell* member picker).
    LearnTo,
    /// Raise or clear one story / system flag (`--set-flag`, the page's
    /// *Flag* box); picked, then flipped.
    StoryFlag,
    /// Read and apply a GameShark code file (`--cheat-file`).
    GameShark,
    /// The memory card in port 1: the window's own `memcard1.mcr`, or
    /// another card file in its place; picked, then inserted. The page's
    /// port-1 card swap.
    MemoryCardOne,
    /// The memory card in port 2 (`--card`, or a card file dropped on the
    /// window); picked, then inserted.
    MemoryCard,
    /// The expansion pack the game plays with (`--expansion`, or a pack
    /// dropped on the window); picked, then loaded in place.
    ExpansionPack,
    /// Write the running game as an `.lgsf` file in the saves folder: the
    /// page's *Export session* button.
    ExportSession,
    /// Put a bug report on the clipboard: the page's *Copy report* button.
    CopyReport,
    /// Arm a fight from the scene's own encounter table (`--battle first`).
    StartBattle,
    /// Leave the running game for the title card: the page's *Back to
    /// title*. Two presses, as Esc takes two to quit.
    BackToTitle,
    BackToLauncher,
    /// A press of the window key that enters a minigame or a mode.
    Enter(KeyCode),
}

impl ToolRow {
    /// Whether the original game runs with this switch on. A switch is drawn
    /// in the settings page's "differs from the original" ink only when it
    /// differs: *Original battle speed* is on in the original, so its default On is
    /// plain and its Off is marked.
    const fn original_on(self) -> bool {
        matches!(self, ToolRow::BattleCadence)
    }
}

/// The rows: control, label, one line of help.
pub(super) const TOOL_ROWS: [(ToolRow, &str, &str); 31] = [
    (
        ToolRow::DevMenu,
        "Developer menu",
        "The debug menu left in the original game. Square on its list opens the records.",
    ),
    (
        ToolRow::Diagnostics,
        "Diagnostics",
        "Shows scene, frame, model and camera details on the screen. Key: F1.",
    ),
    (
        ToolRow::DebugCamera,
        "Debug camera",
        "A free camera you turn around the scene with the mouse. Key: F3.",
    ),
    (
        ToolRow::AutoBattle,
        "Auto-battle",
        "Your party attacks the first living monster by itself, from the next round on.",
    ),
    (
        ToolRow::BattleCadence,
        "Original battle speed",
        "On: battles run at the original's speed. Off: they advance on every display frame.",
    ),
    (
        ToolRow::FieldVoicePacing,
        "Cutscene voices: emulator timing",
        "Voice timing in cutscenes. On: as in the PCSX-Redux emulator. Off: as on a console.",
    ),
    (
        ToolRow::BattleVoicePacing,
        "Battle voices: emulator timing",
        "Voice timing in battle. On: as in the PCSX-Redux emulator. Off: as on a console.",
    ),
    (
        ToolRow::OverworldMarkers,
        "Overworld markers",
        "Shows a marker over each place on the world map. Not in the original game.",
    ),
    (
        ToolRow::EffectOutlines,
        "Effect outlines",
        "Draws a box around every effect, so you can see one whose picture is missing.",
    ),
    (
        ToolRow::Party,
        "Party",
        "Who is in the party, in battle order. Cross applies it. New members join at their first level.",
    ),
    (
        ToolRow::BattleBgm,
        "Battle music",
        "The music for battles. Cross applies it from the next battle on.",
    ),
    (
        ToolRow::LearnSpell,
        "Teach a spell",
        "Cross teaches this Seru spell to the character chosen in Teach to.",
    ),
    (
        ToolRow::LearnTo,
        "Teach to",
        "The character who learns the spell in Teach a spell.",
    ),
    (
        ToolRow::StoryFlag,
        "Story flag",
        "A story flag by number. Square moves on by 0x40. Cross sets or clears it.",
    ),
    (
        ToolRow::GameShark,
        "GameShark file",
        "Cross applies the codes in legaia-codes.txt in the settings folder, or in --cheat-file.",
    ),
    (
        ToolRow::MemoryCardOne,
        "Memory card 1",
        "The card in slot 1: the game's own card or another card file. Cross inserts it.",
    ),
    (
        ToolRow::MemoryCard,
        "Memory card 2",
        "The card in slot 2: one used before, or one in the saves folder. Cross inserts it.",
    ),
    (
        ToolRow::ExpansionPack,
        "Expansion pack",
        "Cross loads this installed pack in place of the current one. None turns the pack off.",
    ),
    (
        ToolRow::ExportSession,
        "Export session",
        "Cross saves the running game to an .lgsf file in the saves folder.",
    ),
    (
        ToolRow::CopyReport,
        "Copy report",
        "Cross copies details for a bug report: version, system, scene and settings. No game data.",
    ),
    (
        ToolRow::StartBattle,
        "Start a battle here",
        "Cross starts the first random battle this scene has.",
    ),
    (
        ToolRow::BackToTitle,
        "Back to title",
        "Press Cross twice to go to the title screen.",
    ),
    (
        ToolRow::BackToLauncher,
        "Back to launcher",
        "Press Cross twice to close the game and open the launcher.",
    ),
    (
        ToolRow::Enter(KeyCode::KeyL),
        "Fishing",
        "Starts fishing. Key: Ctrl+L.",
    ),
    (
        ToolRow::Enter(KeyCode::KeyO),
        "Slot machine",
        "Starts the casino's slot machine. Key: Ctrl+O.",
    ),
    (
        ToolRow::Enter(KeyCode::KeyB),
        "Baka Fighter",
        "Starts a Baka Fighter duel. Key: Ctrl+B.",
    ),
    (
        ToolRow::Enter(KeyCode::KeyM),
        "Muscle Dome",
        "Starts the Muscle Dome contest. Key: Ctrl+M.",
    ),
    (
        ToolRow::Enter(KeyCode::KeyK),
        "Dance",
        "Starts the dance minigame. Key: Ctrl+K.",
    ),
    (
        ToolRow::Enter(KeyCode::KeyU),
        "Dance how-to",
        "The dance tutorial, where the Disco King shows each step. Key: Ctrl+U.",
    ),
    (
        ToolRow::Enter(KeyCode::Backquote),
        "Game modes",
        "Extra games that are not in the original: the expansion pack's, or practice games. Key: `.",
    ),
    (
        ToolRow::Enter(KeyCode::Backslash),
        "Trading cards",
        "The expansion pack's cards: binder, boosters and deck. Needs a pack with cards. Key: \\.",
    ),
];

/// The other CD timing a voice-pacing row flips to: PCSX-Redux's, or back
/// to a console's.
fn flip_cd_timing(t: CdTiming) -> CdTiming {
    if t == CdTiming::PcsxRedux {
        CdTiming::Console
    } else {
        CdTiming::PcsxRedux
    }
}

/// The page's rows.
pub(super) const TOOL_COUNT: usize = TOOL_ROWS.len();

/// The story-flag row's range: the shared bank's `0x200` bytes (`DAT_80085758`,
/// the indices `--set-flag` and the page's *Flag* box take).
const STORY_FLAG_COUNT: usize = 0x1000;
/// The story-flag row's Square step.
const STORY_FLAG_STEP: usize = 0x40;

/// How many rows the plate shows at once; the list scrolls under the cursor.
/// As many as the Scenes page, so with its two note lines the plate is the
/// panel's one [`LIST_PLATE`](super::settings_panel::LIST_PLATE) and does
/// not shrink under the reader when Tab flips to it.
const SHOWN: usize = super::settings_panel::SHOWN_ROWS;

/// The party rows' picks, in the `--party` spec form.
///
/// Terra is left out on purpose. Retail never lists her in the field party:
/// she is the AI companion the party-table rebuild `FUN_801DE190` appends,
/// last, to the *battle* table while system flag `0x13` is up
/// (`0x801DE204..0x801DE220`; `World`'s battle entry does the same off the
/// field list, `field_loop::AI_COMPANION_SYSTEM_FLAG`). A pick that seated her
/// in the field list would be a party retail cannot reach - her as a field
/// leader, or ahead of a member the companion always follows. The play page's
/// free-text party field and `--party` take `terra` and seat her that same
/// way, as the companion (`party_spec::split_ai_companion`).
/// Who *Teach a spell* teaches, by roster slot (the page's member picker,
/// `LegaiaRuntime::learn_spell`'s `roster_slot`).
const LEARN_TO: [&str; 3] = ["Vahn", "Noa", "Gala"];

const PARTY_PICKS: [&str; 7] = [
    "vahn",
    "vahn,noa",
    "vahn,noa,gala",
    "noa,vahn,gala",
    "gala,noa,vahn",
    "noa",
    "gala",
];

/// A party pick as the row and its note show it: the names as the game
/// spells them (`vahn,noa` reads `Vahn, Noa`), not the `--party` spec.
fn party_label(spec: &str) -> String {
    spec.split(',')
        .map(|name| {
            let mut c = name.trim().chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The spell picks: the player Seru block the Cheats page's Seru grant covers.
const SPELL_PICKS: std::ops::RangeInclusive<u8> = legaia_engine_cheats::cheats::SERU_SPELL_IDS;

/// The most card files the memory-card row offers.
const CARD_PICKS_MAX: usize = 32;
/// The most characters of a card's file name the row shows.
const CARD_LABEL_CHARS: usize = 24;
/// What the memory-card row shows for an empty port.
const NO_CARD: &str = "No card";
/// The port-1 row's value for the window's own card.
const OWN_CARD: &str = "Own card";

/// The card files the memory-card row steps through: the mounted one, then
/// the ones the launcher remembers, then every card file in `folders`, by
/// name. Each file once, only files that are there now, never port 1's own
/// card (mounting it twice would let two ports write one file), at most
/// [`CARD_PICKS_MAX`].
pub(super) fn card_picks(
    mounted: Option<&Path>,
    remembered: &[PathBuf],
    folders: &[PathBuf],
    port_one: Option<&Path>,
) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for dir in folders {
        let Ok(read) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut here: Vec<PathBuf> = read
            .flatten()
            .map(|e| e.path())
            .filter(|p| crate::launcher::is_card_file(p))
            .collect();
        here.sort();
        found.extend(here);
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for p in mounted
        .into_iter()
        .map(Path::to_path_buf)
        .chain(remembered.iter().cloned())
        .chain(found)
    {
        if Some(p.as_path()) != port_one && p.is_file() && !out.contains(&p) {
            out.push(p);
        }
    }
    out.truncate(CARD_PICKS_MAX);
    out
}

/// A card pick as its row shows it: the file's name, cut in the middle when
/// it is long so both its start and its extension stay.
fn card_label(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= CARD_LABEL_CHARS {
        return name;
    }
    let keep = CARD_LABEL_CHARS - 3;
    let head: String = chars[..keep - keep / 2].iter().collect();
    let tail: String = chars[chars.len() - keep / 2..].iter().collect();
    format!("{head}...{tail}")
}

/// The file a Cross on the GameShark row reads when `--cheat-file` named none.
const DEFAULT_CODES_FILE: &str = "legaia-codes.txt";

/// A battle-music pick: the default theme, no swap, or one battle-bank track.
fn bgm_pick(i: usize) -> Option<u16> {
    match i {
        0 => None,
        1 => Some(0),
        i => Some(legaia_engine_system::music_labels::BATTLE_BANK_BGM_IDS[i - 2]),
    }
}
const BGM_PICKS: usize = 2 + legaia_engine_system::music_labels::BATTLE_BANK_BGM_IDS.len();

/// The most session files the export row numbers before it asks for room.
const SESSION_FILES_MAX: u32 = 999;
/// The file the report row writes when no clipboard takes the text.
const REPORT_FILE: &str = "legaia-report.txt";

/// The session file name for `scene` and number `n`: the scene's label
/// reduced to file-safe characters, so a pack scene's name cannot leave the
/// folder.
fn session_file_name(scene: &str, n: u32) -> String {
    let label: String = scene
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(24)
        .collect();
    let label = if label.is_empty() { "game" } else { &label };
    format!("session_{label}_{n:03}.lgsf")
}

/// Write `bytes` as the next unused session file for `scene` in `dir`
/// (created when missing): never over a file that is there.
pub(super) fn write_session_file(dir: &Path, scene: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for n in 1..=SESSION_FILES_MAX {
        let path = dir.join(session_file_name(scene, n));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut f) => {
                use std::io::Write;
                return f
                    .write_all(bytes)
                    .map(|()| path.clone())
                    .map_err(|e| format!("{}: {e}", path.display()));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Err("The saves folder has too many session files. Move some out.".to_string())
}

/// The system clipboard, opened on the report row's first press.
#[derive(Default)]
struct HeldClipboard(crate::desktop::Clipboard);

impl std::fmt::Debug for HeldClipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("clipboard")
    }
}

impl Clone for HeldClipboard {
    /// A copy of the page holds no clipboard; it opens its own.
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// The cursor, each picker's position and the last row's message.
#[derive(Debug, Clone, Default)]
pub(super) struct ToolsPage {
    pub(super) cursor: usize,
    party: usize,
    bgm: usize,
    spell: usize,
    /// The roster slot *Teach a spell* teaches ([`LEARN_TO`]).
    learn_to: usize,
    /// The story-flag row's index.
    flag: usize,
    /// The memory-card row's pick: `0` is the empty port, `n` is
    /// `cards[n - 1]`.
    card: usize,
    /// The port-1 row's pick: `0` is the window's own card, `n` is
    /// `cards[n - 1]`.
    card1: usize,
    /// The window's own port-1 card file, noted on the first listing so it
    /// is still known while another card stands in port 1.
    own_card: Option<PathBuf>,
    /// The card files the memory-card row steps through, listed on the
    /// row's first press ([`card_picks`]); `None` until then.
    cards: Option<Vec<PathBuf>>,
    /// The expansion-pack row's pick into `packs`.
    pack: usize,
    /// The packs the row steps through (`(path, label)`), listed on its
    /// first step; `None` until then.
    packs: Option<Vec<(PathBuf, String)>>,
    /// What the last press did, or why it did nothing.
    note: Option<String>,
    /// The report row's clipboard.
    clipboard: HeldClipboard,
}

impl ToolsPage {
    /// Forget the listed packs, so the next step lists them again (a pack
    /// went in by a drop).
    pub(super) fn forget_packs(&mut self) {
        self.packs = None;
    }

    /// What the last press did, or why it did nothing.
    pub(super) fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    /// Move the cursor by `d` rows, wrapping, and drop the last note.
    pub(super) fn move_cursor(&mut self, d: i32) {
        self.cursor = (self.cursor as i32 + d).rem_euclid(TOOL_COUNT as i32) as usize;
        self.note = None;
    }

    /// Left / Right on a picker row; `false` on any other row.
    fn pick(&mut self, row: ToolRow, dir: i8) -> bool {
        let (at, n) = match row {
            ToolRow::Party => (&mut self.party, PARTY_PICKS.len()),
            ToolRow::BattleBgm => (&mut self.bgm, BGM_PICKS),
            ToolRow::LearnSpell => (&mut self.spell, SPELL_PICKS.count()),
            ToolRow::LearnTo => (&mut self.learn_to, LEARN_TO.len()),
            ToolRow::StoryFlag => (&mut self.flag, STORY_FLAG_COUNT),
            _ => return false,
        };
        *at = (*at as i32 + i32::from(dir)).rem_euclid(n as i32) as usize;
        self.note = None;
        true
    }

    /// The first row the plate shows, keeping the cursor on it.
    pub(super) fn first_shown(&self) -> usize {
        (self.cursor + 1).saturating_sub(SHOWN)
    }
}

const X0: i32 = 10;
const Y0: i32 = super::settings_panel::Y0;
const WIDTH: i32 = 300;
const ROW_H: i32 = super::settings_panel::ROW_H;
const HELP_H: i32 = 12;
const NOTE_LINES: usize = 2;
const CONTROLS: &str = "Arrows change  Enter use  Esc close";
/// [`CONTROLS`] on a controller (`settings_panel::pad_controls`).
const PAD_CONTROLS: &str = "D-pad change  {cross} use  {circle} close";
/// The page `Tab` (or `R1`) flips to, named in the heading's flip hint
/// (`PlayWindowApp::flip_hint`).
const FLIP_TO: &str = "Keys";
/// The expansion-pack row with no pack to name.
const NO_PACK: &str = "None";
/// What a refused minigame press says.
const REFUSED: &str = "This does not work here. Go to a town, a dungeon or the world map first.";
/// The note the first *Back to title* press leaves; a second press with it
/// still up leaves the game. What becomes of the game in progress follows it
/// (`quit_note`).
const TITLE_ARMED: &str = "Press Cross again to go to the title screen.";
/// The same for *Back to launcher*.
const LAUNCHER_ARMED: &str = "Press Cross again to close the game and open the launcher.";
/// *Back to title* where the saves folder refuses the copy of the game.
const NOT_KEPT: &str =
    "The game could not write to the saves folder, so nothing was closed. Save first.";
/// *Back to launcher* in a game started from a terminal or another program.
const NO_LAUNCHER: &str =
    "This game was not started from the launcher, so it cannot go back to it.";

/// A row's value column.
enum ToolValue {
    Switch(bool),
    Pick(String),
    Press(&'static str),
}

impl PlayWindowApp {
    /// What the row's value column shows.
    fn tool_value(&self, row: ToolRow) -> ToolValue {
        let world = &self.session.host.world;
        let page = &self.tools_page;
        ToolValue::Switch(match row {
            ToolRow::DevMenu => self.dev_menu_on,
            ToolRow::Diagnostics => self.diag_rows,
            ToolRow::DebugCamera => self.field_debug_camera,
            ToolRow::AutoBattle => !world.battle.player_driven,
            ToolRow::BattleCadence => world.toggles.battle_sm_frame_cadence,
            ToolRow::FieldVoicePacing => world.toggles.field_cd_timing == CdTiming::PcsxRedux,
            ToolRow::BattleVoicePacing => world.toggles.battle_cd_timing == CdTiming::PcsxRedux,
            ToolRow::OverworldMarkers => world.toggles.overworld_marker_overlay,
            ToolRow::EffectOutlines => self.fx_outline,
            ToolRow::Party => return ToolValue::Pick(party_label(PARTY_PICKS[page.party])),
            ToolRow::BattleBgm => return ToolValue::Pick(bgm_pick_label(page.bgm)),
            ToolRow::LearnTo => return ToolValue::Pick(LEARN_TO[page.learn_to].to_string()),
            ToolRow::LearnSpell => {
                let id = SPELL_PICKS.clone().nth(page.spell).unwrap_or(0x81);
                return ToolValue::Pick(spell_pick_label(world, id));
            }
            ToolRow::StoryFlag => {
                let id = page.flag as u16;
                let on = world.system_flag_test(id);
                return ToolValue::Pick(format!(
                    "0x{id:03X}: {}",
                    if on { "set" } else { "clear" }
                ));
            }
            ToolRow::GameShark => return ToolValue::Press("Cross: apply"),
            ToolRow::MemoryCardOne => {
                // Before the first press the row names what port 1 holds.
                let picked = match &page.cards {
                    Some(cards) => page
                        .card1
                        .checked_sub(1)
                        .and_then(|i| cards.get(i))
                        .cloned(),
                    None => self
                        .port1_card
                        .as_ref()
                        .and_then(|c| c.path.clone())
                        .filter(|p| {
                            p.file_name() != Some(crate::launcher::PORT_ONE_CARD_FILE.as_ref())
                        }),
                };
                return ToolValue::Pick(match picked {
                    Some(path) => card_label(&path),
                    None => OWN_CARD.to_string(),
                });
            }
            ToolRow::MemoryCard => {
                // Before the first press the row names what port 2 holds.
                let picked = match &page.cards {
                    Some(cards) => page.card.checked_sub(1).and_then(|i| cards.get(i)).cloned(),
                    None => self.card.as_ref().and_then(|c| c.path.clone()),
                };
                return ToolValue::Pick(match picked {
                    Some(path) => card_label(&path),
                    None => match (&page.cards, &self.card) {
                        (None, Some(card)) => card.label.clone(),
                        _ => NO_CARD.to_string(),
                    },
                });
            }
            ToolRow::ExpansionPack => {
                // Before the first step the row names the pack playing.
                return ToolValue::Pick(match &page.packs {
                    Some(packs) => packs
                        .get(page.pack)
                        .map_or_else(|| NO_PACK.to_string(), |(_, l)| l.clone()),
                    None => world.expansion.pack.as_ref().map_or_else(
                        || NO_PACK.to_string(),
                        |p| p.manifest.short_label().to_string(),
                    ),
                });
            }
            ToolRow::ExportSession => return ToolValue::Press("Cross: write"),
            ToolRow::CopyReport => return ToolValue::Press("Cross: copy"),
            ToolRow::StartBattle => return ToolValue::Press("Cross: start"),
            ToolRow::BackToTitle | ToolRow::BackToLauncher => {
                return ToolValue::Press("Cross: leave");
            }
            ToolRow::Enter(_) => return ToolValue::Press("Cross: start"),
        })
    }

    /// Left / Right on the page: a picker steps, a switch flips, an entry
    /// row does nothing.
    pub(super) fn tools_change(&mut self, dir: i8) {
        let (row, _, _) = TOOL_ROWS[self.tools_page.cursor];
        if matches!(row, ToolRow::MemoryCard | ToolRow::MemoryCardOne) {
            self.list_cards();
            let page = &mut self.tools_page;
            let n = page.cards.as_ref().map_or(0, Vec::len) as i32 + 1;
            let pick = if row == ToolRow::MemoryCard {
                &mut page.card
            } else {
                &mut page.card1
            };
            *pick = (*pick as i32 + i32::from(dir)).rem_euclid(n) as usize;
            page.note = (n == 1).then(|| {
                "No other card files found. Put one in the saves folder, or drop it on this window."
                    .to_string()
            });
            return;
        }
        if row == ToolRow::ExpansionPack {
            self.list_packs();
            let page = &mut self.tools_page;
            let n = page.packs.as_ref().map_or(0, Vec::len) as i32;
            if n == 0 {
                page.note =
                    Some("No packs installed. Drop a pack on the window to load it.".into());
                return;
            }
            // One pick past the packs is `None`: the game as it shipped, the
            // page's *Disable* button.
            page.pack = (page.pack as i32 + i32::from(dir)).rem_euclid(n + 1) as usize;
            page.note = None;
            return;
        }
        if self.tools_page.pick(row, dir) {
            return;
        }
        if !matches!(
            row,
            ToolRow::Enter(_)
                | ToolRow::GameShark
                | ToolRow::StartBattle
                | ToolRow::BackToTitle
                | ToolRow::BackToLauncher
                | ToolRow::MemoryCard
                | ToolRow::MemoryCardOne
                | ToolRow::ExpansionPack
                | ToolRow::ExportSession
                | ToolRow::CopyReport
        ) {
            self.tools_apply();
        }
    }

    /// Square on the focused row: the story-flag row's index a long step
    /// on (`0x40`, wrapping), so a flag far from the start is a few presses
    /// away rather than hundreds.
    pub(super) fn tools_square(&mut self) {
        let (row, _, _) = TOOL_ROWS[self.tools_page.cursor];
        if row == ToolRow::StoryFlag {
            let page = &mut self.tools_page;
            page.flag = (page.flag + STORY_FLAG_STEP) % STORY_FLAG_COUNT;
            page.note = None;
        }
    }

    /// Cross / Enter on the focused row.
    pub(super) fn tools_apply(&mut self) {
        let (row, _, _) = TOOL_ROWS[self.tools_page.cursor];
        let armed = |line: &str| {
            let note = self.tools_page.note.as_deref();
            note.is_some_and(|n| n.starts_with(line))
        };
        let (title_armed, launcher_armed) = (armed(TITLE_ARMED), armed(LAUNCHER_ARMED));
        self.tools_page.note = None;
        match row {
            ToolRow::DevMenu => self.set_dev_menu(!self.dev_menu_on),
            ToolRow::Diagnostics => self.diag_rows ^= true,
            ToolRow::DebugCamera => self.field_debug_camera ^= true,
            ToolRow::AutoBattle => {
                let driven = !self.session.host.world.battle.player_driven;
                self.session.host.world.battle.player_driven = driven;
                self.field_live_opts.player_battle = driven;
            }
            ToolRow::BattleCadence => {
                let toggles = &mut self.session.host.world.toggles;
                let on = !toggles.battle_sm_frame_cadence;
                toggles.battle_sm_frame_cadence = on;
                if let Some(sw) = self.launch_switches.as_mut() {
                    sw.battle_frame_cadence = on;
                }
            }
            ToolRow::FieldVoicePacing => {
                let t = &mut self.session.host.world.toggles.field_cd_timing;
                *t = flip_cd_timing(*t);
            }
            ToolRow::BattleVoicePacing => {
                let t = &mut self.session.host.world.toggles.battle_cd_timing;
                *t = flip_cd_timing(*t);
            }
            ToolRow::OverworldMarkers => {
                if self.retail_session() {
                    self.tools_page.note = Some("No enhancements is on, so this stays off.".into());
                    return;
                }
                let toggles = &mut self.session.host.world.toggles;
                let on = !toggles.overworld_marker_overlay;
                toggles.overworld_marker_overlay = on;
                if let Some(sw) = self.launch_switches.as_mut() {
                    sw.world_map_markers = on;
                }
            }
            ToolRow::EffectOutlines => self.fx_outline ^= true,
            ToolRow::Party => {
                let spec = PARTY_PICKS[self.tools_page.party];
                self.tools_page.note = Some(match self.session.seat_party_spec(spec) {
                    Ok(_) => format!("Party: {}.", party_label(spec)),
                    Err(e) => e,
                });
            }
            ToolRow::BattleBgm => {
                let pick = bgm_pick(self.tools_page.bgm);
                self.field_live_opts.battle_bgm = pick;
                let track = self.field_live_opts.to_live_loop_opts().battle_bgm;
                self.session.host.world.set_battle_bgm(track);
                self.tools_page.note = Some(format!(
                    "From the next fight: {}.",
                    bgm_pick_label(self.tools_page.bgm)
                ));
            }
            ToolRow::LearnSpell => {
                let id = SPELL_PICKS
                    .clone()
                    .nth(self.tools_page.spell)
                    .unwrap_or(0x81);
                let world = &mut self.session.host.world;
                let label = spell_pick_label(world, id);
                let slot = self.tools_page.learn_to;
                let who = LEARN_TO[slot];
                self.tools_page.note = Some(match world.party.roster.members.get_mut(slot) {
                    Some(record) => {
                        legaia_engine_battle::magic_xp::learn_spell_prepend(record, id);
                        format!("{who} learned {label}.")
                    }
                    None => format!("{who} is not in this game yet."),
                });
            }
            // A picker only: Teach a spell does the teaching.
            ToolRow::LearnTo => {
                self.tools_page.note = Some(format!(
                    "Teach a spell now teaches {}.",
                    LEARN_TO[self.tools_page.learn_to]
                ));
            }
            ToolRow::StoryFlag => {
                let id = self.tools_page.flag as u16;
                let world = &mut self.session.host.world;
                let on = !world.system_flag_test(id);
                if on {
                    world.system_flag_set(id);
                } else {
                    world.system_flag_clear(id);
                }
                self.tools_page.note = Some(format!(
                    "Flag 0x{id:03X} is now {}.",
                    if on { "set" } else { "clear" }
                ));
            }
            ToolRow::GameShark => {
                let path = self.cheat_file.clone().or_else(|| {
                    crate::launcher::settings_path()
                        .and_then(|p| p.parent().map(|d| d.join(DEFAULT_CODES_FILE)))
                });
                self.tools_page.note = Some(match path {
                    Some(path) => self.apply_codes_file(&path),
                    None => format!(
                        "There is no settings folder on this system to read {DEFAULT_CODES_FILE} from."
                    ),
                });
            }
            ToolRow::MemoryCardOne => {
                self.list_cards();
                let page = &self.tools_page;
                let pick = page
                    .card1
                    .checked_sub(1)
                    .and_then(|i| page.cards.as_ref()?.get(i))
                    .cloned();
                let own = self.tools_page.own_card.clone();
                let note = self.mount_port_one_card(pick.as_deref(), own.as_deref());
                self.tools_page.note = Some(note);
            }
            ToolRow::MemoryCard => {
                self.list_cards();
                let page = &self.tools_page;
                let pick = page
                    .card
                    .checked_sub(1)
                    .and_then(|i| page.cards.as_ref()?.get(i))
                    .cloned();
                self.tools_page.note = Some(match pick {
                    Some(path) => match self.mount_port_two(&path) {
                        Ok(name) => format!("Memory card 2: {name}. The save screen shows it."),
                        Err(name) => format!("{name} is not a memory card the game can read."),
                    },
                    None => {
                        self.card = None;
                        "Memory card 2 taken out.".to_string()
                    }
                });
            }
            ToolRow::ExpansionPack => {
                self.list_packs();
                let pick = self
                    .tools_page
                    .packs
                    .as_ref()
                    .and_then(|p| p.get(self.tools_page.pack))
                    .map(|(path, _)| path.clone());
                self.tools_page.note = Some(match pick {
                    Some(path) => {
                        let notice = self.switch_expansion_pack(&path);
                        if notice.starts_with("Pack loaded") {
                            self.hotkey_help = false;
                            self.show_notice(notice.clone());
                        }
                        notice
                    }
                    None if self
                        .tools_page
                        .packs
                        .as_ref()
                        .is_some_and(|p| !p.is_empty()) =>
                    {
                        let notice = self.disable_expansion_pack();
                        if notice.starts_with("Pack off") {
                            self.show_notice(notice.clone());
                        }
                        notice
                    }
                    None => "No packs installed. Drop a pack on the window to load it.".into(),
                });
            }
            ToolRow::ExportSession => {
                self.tools_page.note = Some(match self.export_session() {
                    Ok(path) => format!(
                        "Wrote {} in the saves folder.",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    Err(e) => e,
                });
            }
            ToolRow::CopyReport => {
                let report = self.session_report();
                self.tools_page.note = Some(self.hand_over_report(&report));
            }
            ToolRow::StartBattle => {
                let world = &mut self.session.host.world;
                if !matches!(world.mode, SceneMode::Field | SceneMode::WorldMap) {
                    self.tools_page.note = Some(REFUSED.into());
                    return;
                }
                if world.force_battle_here().is_some() {
                    self.hotkey_help = false;
                } else {
                    self.tools_page.note = Some("This scene has no random battles.".into());
                }
            }
            ToolRow::BackToTitle => {
                // Where a dropped save would be refused (a fight, a movie, an
                // open menu, a room) the title is refused too: the title is
                // where a save is picked, and a room's peers would part.
                let situation = self.quick_save_situation();
                if let Some(why) =
                    legaia_engine_session::quick_save::dropped_save_refusal(&situation)
                {
                    let mut c = why.chars();
                    let first = c.next().map(|f| f.to_uppercase().collect::<String>());
                    self.tools_page.note =
                        Some(format!("{}{}.", first.unwrap_or_default(), c.as_str()));
                } else if !matches!(self.boot_ui, BootUiState::Inactive) {
                    self.tools_page.note = Some("You are already at the title screen.".into());
                } else if !title_armed {
                    self.tools_page.note = Some(self.leaving_note(TITLE_ARMED));
                } else if !self.leave_game() {
                    self.tools_page.note = Some(NOT_KEPT.into());
                } else {
                    self.hotkey_help = false;
                    self.reopen_title();
                }
            }
            ToolRow::BackToLauncher => {
                if !self.from_launcher {
                    self.tools_page.note = Some(NO_LAUNCHER.into());
                } else if launcher_armed {
                    self.to_launcher = true;
                } else {
                    self.tools_page.note = Some(self.leaving_note(LAUNCHER_ARMED));
                }
            }
            ToolRow::Enter(key) => {
                let refusal = self.session.host.world.host_launch_refusal();
                if let Some(why) = refusal.filter(|_| !self.leaves_running_game(key)) {
                    self.tools_page.note = Some(why.into());
                    return;
                }
                // The row presses its key's chord (`PlayWindowApp::chord`).
                let held = std::mem::replace(&mut self.ctrl_held, true);
                let entered = self.minigame_key(key, ElementState::Pressed);
                self.ctrl_held = held;
                if entered {
                    self.hotkey_help = false;
                } else {
                    self.tools_page.note = Some(REFUSED.into());
                }
            }
        }
    }

    /// `armed`, and what becomes of the game in progress.
    fn leaving_note(&self, armed: &str) -> String {
        match self.quit_note() {
            Some(note) => format!("{armed} {note}."),
            None => armed.into(),
        }
    }

    /// Write the running game as an `.lgsf` session file in the saves
    /// folder, with the resume trailer the save screen's files carry: the
    /// page's `export_save`, by the same refusal and the same writer.
    pub(super) fn export_session(&mut self) -> Result<PathBuf, String> {
        if !self.session.host.world.host_save_allowed() {
            return Err("A battle is starting - export once it is over.".into());
        }
        let resume = self.session.current_resume();
        let bytes = self
            .session
            .host
            .world
            .save_full()
            .write_with_resume(&resume);
        let dir = self.menu_runtime.save_dir.clone();
        write_session_file(&dir, &resume.scene, &bytes)
    }

    /// What a player pastes into a bug report while the game runs: the
    /// launcher's failure report ([`legaia_app_theme::game_exit::report_text`])
    /// with the running session in place of how the game ended. It names the
    /// scene and the settings, never the disc's bytes or the save's.
    pub(super) fn session_report(&self) -> String {
        use legaia_app_theme::game_exit;
        let world = &self.session.host.world;
        let scene = self.session.current_resume().scene;
        let headline = format!(
            "Copied while playing: scene {}, mode {:?}, frame {}",
            if scene.is_empty() { "(none)" } else { &scene },
            world.mode,
            world.frame
        );
        let (w, h) = (self.win.renderer.as_ref()).map_or((0, 0), |r| r.presented_size());
        let log_text = self.session_log_text();
        let mut detail = vec![format!(
            "window {w}x{h}{}",
            if self.win.is_fullscreen() {
                ", fullscreen"
            } else {
                ""
            }
        )];
        if let Some(r) = self.win.renderer.as_ref() {
            detail.push(format!("graphics card: {}", r.adapter_line()));
        }
        let held = self.quality_words();
        detail.push(format!(
            "display {} Hz, automatic quality: {}",
            (self.win.refresh_hz()).map_or("?".to_string(), |hz| format!("{hz:.0}")),
            match (self.options_state.auto_quality, held.as_str()) {
                (false, _) => "off",
                (true, "") => "nothing turned down",
                (true, held) => held,
            }
        ));
        detail.push(format!(
            "controller: {}",
            match self.last_pad {
                Some(style) => format!("{style:?}"),
                None => "keyboard last".to_string(),
            }
        ));
        detail.push(format!(
            "not at the original's values: {}",
            match world.toggles.retail_deviations() {
                d if d.is_empty() => "nothing".to_string(),
                d => d.join(", "),
            }
        ));
        if let Some(sw) = self.launch_switches.as_ref() {
            detail.push(format!("switches: {sw:?}"));
        }
        detail.push(format!("options: {:?}", self.options_state));
        if let Some(pack) = world.expansion.pack.as_deref() {
            detail.push(format!("expansion pack: {}", pack.manifest.id));
        }
        if self.netplay.is_some() {
            detail.push("in a multiplayer room".to_string());
        }
        game_exit::report_text(
            "legaia-engine play-window",
            legaia_release_version::VERSION,
            &headline,
            Some(&detail.join("\n")),
            log_text.as_deref(),
            game_exit::home_folder().as_deref(),
        )
    }

    /// The log of this run, when the launcher is keeping one: its game log
    /// in the working directory, written to since this window started (an
    /// older file is some earlier run's).
    fn session_log_text(&self) -> Option<String> {
        let path = std::env::current_dir()
            .ok()?
            .join(crate::launcher::GAME_LOG);
        let written = std::fs::metadata(&path).ok()?.modified().ok()?;
        let started = std::time::SystemTime::now().checked_sub(self.started_at.elapsed())?;
        (written >= started)
            .then(|| std::fs::read_to_string(&path).ok())
            .flatten()
    }

    /// Put `report` on the clipboard, or in a file beside the saves when no
    /// clipboard takes it (a scripted capture never touches the player's).
    fn hand_over_report(&mut self, report: &str) -> String {
        if !self.scripted_run() && self.tools_page.clipboard.0.set_text(report).is_ok() {
            return "Report copied. Paste it into your bug report.".to_string();
        }
        let path = self.menu_runtime.save_dir.join(REPORT_FILE);
        let wrote = std::fs::create_dir_all(&self.menu_runtime.save_dir)
            .and_then(|()| std::fs::write(&path, report));
        match wrote {
            Ok(()) => {
                format!("No clipboard here, so the report is in {REPORT_FILE} in the saves folder.")
            }
            Err(e) => format!("The report could not be copied or written: {e}"),
        }
    }

    /// List the expansion-pack row's picks on its first step: the launcher's
    /// remembered pack, then every pack installed or shipped
    /// (`launcher::discover_packs` over `launcher::pack_dirs`), each once, the
    /// cursor on the pack playing now.
    fn list_packs(&mut self) {
        if self.tools_page.packs.is_some() {
            return;
        }
        let mut packs: Vec<(PathBuf, String)> = Vec::new();
        let remembered = crate::launcher::settings_path()
            .and_then(|f| crate::launcher::LauncherSettings::load(&f).ok())
            .and_then(|s| s.expansion);
        if let Some(path) = remembered.and_then(|p| crate::launcher::expansion_pack_path(&p)) {
            packs.push((path.clone(), card_label(&path)));
        }
        for info in crate::launcher::discover_packs(&crate::launcher::pack_dirs())
            .into_iter()
            .flatten()
        {
            if !packs.iter().any(|(p, _)| *p == info.path) {
                packs.push((info.path, info.short_name));
            }
        }
        let playing = self.pack_reload.as_ref().and_then(|r| r.pack_path());
        // With no pack playing the pick starts on `None`, one past the packs.
        self.tools_page.pack = match playing {
            Some(p) => packs.iter().position(|(q, _)| *q == p).unwrap_or(0),
            None if self.session.host.world.expansion.pack.is_none() => packs.len(),
            None => 0,
        };
        self.tools_page.packs = Some(packs);
    }

    /// List the memory-card row's picks on its first press, with the cursor
    /// on the card port 2 holds now.
    fn list_cards(&mut self) {
        if self.tools_page.cards.is_some() {
            return;
        }
        let mounted = self.card.as_ref().and_then(|c| c.path.clone());
        let in_port_one = self.port1_card.as_ref().and_then(|c| c.path.clone());
        if self.tools_page.own_card.is_none() {
            self.tools_page.own_card = in_port_one
                .clone()
                .filter(|p| p.file_name() == Some(crate::launcher::PORT_ONE_CARD_FILE.as_ref()));
        }
        let port_one = self.tools_page.own_card.clone();
        let remembered: Vec<PathBuf> = crate::launcher::settings_path()
            .and_then(|f| crate::launcher::LauncherSettings::load(&f).ok())
            .map(|s| s.card.into_iter().chain(s.recent_cards).collect())
            .unwrap_or_default();
        // The saves folder: where port 1's own card lives.
        let folders: Vec<PathBuf> = port_one
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .into_iter()
            .collect();
        let mut cards = card_picks(
            mounted.as_deref(),
            &remembered,
            &folders,
            port_one.as_deref(),
        );
        // A card already standing in for port 1's own stays on the list.
        if let Some(p) = in_port_one
            .as_ref()
            .filter(|p| Some(*p) != port_one.as_ref())
            && !cards.contains(p)
        {
            cards.insert(0, p.clone());
        }
        self.tools_page.card = mounted
            .and_then(|m| cards.iter().position(|p| *p == m))
            .map_or(0, |i| i + 1);
        self.tools_page.card1 = in_port_one
            .filter(|p| Some(p) != port_one.as_ref())
            .and_then(|m| cards.iter().position(|p| *p == m))
            .map_or(0, |i| i + 1);
        self.tools_page.cards = Some(cards);
    }

    /// Read a code file and apply it the way the page's GameShark box does.
    fn apply_codes_file(&mut self, path: &Path) -> String {
        use legaia_engine_cheats::cheat_applier::{CheatTextFormat, apply_text};
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => return format!("{}: {e}", path.display()),
        };
        let world = &mut self.session.host.world;
        match apply_text(world, &text, CheatTextFormat::for_path(path, &text), false) {
            Ok(report) => report.summary(),
            Err(e) => format!("These codes could not be read: {e}"),
        }
    }

    /// The Tools page's draws, in stage pixels.
    pub(super) fn tools_stage_draws(&self) -> Vec<TextDraw> {
        let heading = self.chrome().heading;
        let key_ink = self.chrome().key;
        let text = self.chrome().text;
        let changed = self.chrome().changed;
        let height = super::settings_panel::plate_height(SHOWN, NOTE_LINES);
        let mut out = Vec::new();
        self.push_scrim(
            &mut out,
            (X0, Y0),
            (WIDTH as u32, height as u32),
            super::settings_panel::PANEL_SCRIM,
        );
        let width = |s: &str| self.font.layout_ascii(s).advance_x as i32;
        let put = |out: &mut Vec<TextDraw>, s: &str, at: (i32, i32), color: [f32; 4]| {
            out.extend(legaia_engine_ui::text_draws_for(
                &self.font.layout_ascii(s),
                at,
                color,
            ));
        };
        let left = X0 + 6;
        let right = X0 + WIDTH - 6;
        put(
            &mut out,
            &self.panel_title(super::settings_panel::PanelPage::Tools),
            (left, Y0 + 1),
            heading,
        );
        let flip = self.flip_hint(if self.panel_has_keys() {
            FLIP_TO
        } else {
            "Settings"
        });
        put(&mut out, &flip, (right - width(&flip), Y0 + 1), text);
        let mut y = Y0 + super::settings_panel::HEAD_H;
        let first = self.tools_page.first_shown();
        // The scroll bar on the plate's edge, as the settings page draws it:
        // without it nothing says the minigame rows sit under the last one
        // shown.
        if let Some((thumb_y, thumb_h)) =
            scroll_thumb(SHOWN, TOOL_COUNT, first, SHOWN as i32 * ROW_H)
            && let Some(src) = self.battle_hud_solid_src()
        {
            let x = X0 + WIDTH - 3;
            out.push(TextDraw {
                dst: (x, y, 1, (SHOWN as i32 * ROW_H) as u32),
                src,
                color: self.chrome().rule,
            });
            out.push(TextDraw {
                dst: (x, y + thumb_y, 1, thumb_h as u32),
                src,
                color: text,
            });
        }
        for (i, (row, label, _)) in TOOL_ROWS.iter().enumerate().skip(first).take(SHOWN) {
            let focused = i == self.tools_page.cursor;
            if focused {
                self.push_focus_row(&mut out, (X0, y), (WIDTH, ROW_H));
            }
            put(&mut out, label, (left, y - 2), text);
            let value = self.tool_value(*row);
            let shown = match (&value, focused) {
                (ToolValue::Switch(on), true) => format!("< {} >", if *on { "On" } else { "Off" }),
                (ToolValue::Switch(on), false) => if *on { "On" } else { "Off" }.to_string(),
                (ToolValue::Pick(v), true) => format!("< {v} >"),
                (ToolValue::Pick(v), false) => v.clone(),
                (ToolValue::Press(v), true) => self.panel_words(v),
                (ToolValue::Press(_), false) => String::new(),
            };
            let ink = match (&value, focused) {
                (ToolValue::Switch(on), _) if *on != row.original_on() => changed,
                (_, true) => key_ink,
                _ => text,
            };
            if focused {
                self.panel_value_w.set(if shown.starts_with('<') {
                    width(&shown)
                } else {
                    0
                });
            }
            put(&mut out, &shown, (right - width(&shown), y - 2), ink);
            y += ROW_H;
        }
        y += super::settings_panel::ROWS_GAP;
        let note = self
            .tools_page
            .note
            .as_deref()
            .unwrap_or(TOOL_ROWS[self.tools_page.cursor].2);
        for line in super::settings_panel::wrap_lines(&self.panel_words(note), WIDTH - 12, &width)
            .iter()
            .take(NOTE_LINES)
        {
            put(&mut out, line, (left, y), text);
            y += HELP_H;
        }
        put(
            &mut out,
            &self.panel_controls(CONTROLS, PAD_CONTROLS),
            (left, super::settings_panel::controls_y(Y0, height)),
            heading,
        );
        out
    }
}

/// The scroll bar's thumb for a list of `total` rows showing `shown` from
/// row `first`, on a track `track_h` pixels tall: its offset down the track
/// and its height. `None` when every row shows.
fn scroll_thumb(shown: usize, total: usize, first: usize, track_h: i32) -> Option<(i32, i32)> {
    if total <= shown || shown == 0 {
        return None;
    }
    let thumb_h = (track_h * shown as i32 / total as i32).max(6);
    let max = (total - shown) as i32;
    let at = (first as i32).min(max);
    Some(((track_h - thumb_h) * at / max, thumb_h))
}

/// A battle-music pick's words.
fn bgm_pick_label(i: usize) -> String {
    match bgm_pick(i) {
        None => "Standard theme".into(),
        Some(0) => "Field track plays on".into(),
        Some(id) => legaia_engine_system::music_labels::label_for_bgm_id(id)
            .map(|l| shorten_label(&l, BGM_LABEL_CHARS))
            .unwrap_or_else(|| format!("Track {id}")),
    }
}

/// The most characters a battle-music pick shows beside its row name on
/// the plate; a longer track label is cut at a word and marked `...`.
const BGM_LABEL_CHARS: usize = 26;

/// `label` cut to at most `max` characters at a word boundary, with `...`
/// standing for the rest; a label that fits is returned whole.
fn shorten_label(label: &str, max: usize) -> String {
    if label.chars().count() <= max {
        return label.to_string();
    }
    let budget = max.saturating_sub(3);
    let mut out = String::new();
    for word in label.split(' ') {
        let next = if out.is_empty() {
            word.to_string()
        } else {
            format!("{out} {word}")
        };
        if next.chars().count() > budget {
            break;
        }
        out = next;
    }
    if out.is_empty() {
        out = label.chars().take(budget).collect();
    }
    format!("{out}...")
}

/// A spell pick's name off the disc's table, else its id.
fn spell_pick_label(world: &legaia_engine_core::world::World, id: u8) -> String {
    world
        .menu
        .text
        .as_ref()
        .and_then(|t| t.spell_names.as_ref())
        .and_then(|n| n.name(id))
        .filter(|s| !s.is_empty())
        .map_or_else(|| format!("Spell {id:#04x}"), str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The play page's control for a Tools row: the element id, and for a
    /// row the page offers as one `<option>` of a picker, that option's
    /// value. Exhaustive, so a new row cannot land without naming its page
    /// twin (or saying here why it has none).
    fn page_twin(row: ToolRow) -> (&'static str, Option<&'static str>) {
        match row {
            ToolRow::DevMenu => ("play-dev-menu", None),
            ToolRow::Diagnostics => ("play-diag-rows", None),
            ToolRow::DebugCamera => ("play-debug-camera", None),
            ToolRow::AutoBattle => ("play-auto-battle", None),
            ToolRow::BattleCadence => ("play-battle-frame-cadence", None),
            ToolRow::FieldVoicePacing => ("play-field-pcsx-cd-timing", None),
            ToolRow::BattleVoicePacing => ("play-battle-pcsx-cd-timing", None),
            ToolRow::OverworldMarkers => ("play-world-map-markers", None),
            ToolRow::EffectOutlines => ("play-fx-outline", None),
            ToolRow::Party => ("play-party-apply", None),
            ToolRow::BattleBgm => ("play-battle-bgm", None),
            ToolRow::LearnSpell => ("play-learn-apply", None),
            ToolRow::LearnTo => ("play-learn-slot", None),
            ToolRow::StoryFlag => ("play-flag-set", None),
            // The page takes pasted codes where the window reads a file.
            ToolRow::GameShark => ("play-cheat-codes-apply", None),
            // Both ports are the page's card rack.
            ToolRow::MemoryCardOne | ToolRow::MemoryCard => ("play-card-rack", None),
            ToolRow::ExpansionPack => ("expansion-library", None),
            ToolRow::ExportSession => ("save-export", None),
            ToolRow::CopyReport => ("play-copy-report", None),
            ToolRow::StartBattle => ("play-force-battle", None),
            ToolRow::BackToTitle => ("play-back-to-title", None),
            // The page is its own launcher: the settings and the disc sit
            // round the picture, and the title is the way out of a game.
            ToolRow::BackToLauncher => ("play-title-bar", None),
            ToolRow::Enter(KeyCode::KeyL) => ("play-mg-warp", Some("0")),
            ToolRow::Enter(KeyCode::KeyO) => ("play-mg-warp", Some("3")),
            ToolRow::Enter(KeyCode::KeyB) => ("play-mg-warp", Some("4")),
            ToolRow::Enter(KeyCode::KeyM) => ("play-mg-warp", Some("5")),
            ToolRow::Enter(KeyCode::KeyK) => ("play-mg-warp", Some("6")),
            ToolRow::Enter(KeyCode::KeyU) => ("play-mg-warp", Some("howto")),
            ToolRow::Enter(KeyCode::Backquote) => ("play-pack-mode", Some("picker")),
            ToolRow::Enter(KeyCode::Backslash) => ("play-cards", None),
            ToolRow::Enter(other) => panic!("Tools row for {other:?} names no play page twin"),
        }
    }

    /// Every row of the `F12` Tools page is a control on the play page, so
    /// the window's in-game tools and the page's stay one set
    /// (`docs/subsystems/browser-host.md`, platform drift). The launcher's
    /// rows have the same check (`every_launcher_row_has_a_play_page_twin`).
    #[test]
    fn every_tool_row_has_a_play_page_twin() {
        let page = include_str!("../../../../site/_content/play.html");
        for (row, label, _) in TOOL_ROWS {
            let (id, option) = page_twin(row);
            let at = page
                .find(&format!("id=\"{id}\""))
                .unwrap_or_else(|| panic!("{label}: the play page has no #{id}"));
            if let Some(value) = option {
                let end = page[at..].find("</select>").map_or(page.len(), |n| at + n);
                assert!(
                    page[at..end].contains(&format!("<option value=\"{value}\"")),
                    "{label}: #{id} offers no option {value:?}"
                );
            }
        }
    }

    /// The story-flag row picks over the whole bank, wrapping both ways.
    #[test]
    fn the_story_flag_pick_wraps_over_the_bank() {
        let mut page = ToolsPage::default();
        assert!(page.pick(ToolRow::StoryFlag, -1));
        assert_eq!(page.flag, STORY_FLAG_COUNT - 1);
        assert!(page.pick(ToolRow::StoryFlag, 1));
        assert_eq!(page.flag, 0);
        assert!(
            TOOL_ROWS.iter().any(|(r, _, _)| *r == ToolRow::StoryFlag),
            "the row is listed"
        );
    }

    #[test]
    fn the_scroll_thumb_spans_the_track_from_first_row_to_last() {
        let track = SHOWN as i32 * ROW_H;
        // A list that fits draws no bar.
        assert_eq!(scroll_thumb(SHOWN, SHOWN, 0, track), None);
        let (top, h) = scroll_thumb(SHOWN, TOOL_COUNT, 0, track).expect("the page scrolls");
        assert_eq!(top, 0);
        assert!(h >= 6 && h < track);
        // At the last page the thumb ends on the track's end.
        let (bottom, h2) =
            scroll_thumb(SHOWN, TOOL_COUNT, TOOL_COUNT - SHOWN, track).expect("the page scrolls");
        assert_eq!(h2, h);
        assert_eq!(bottom + h, track);
        // Every cursor position's first row keeps the thumb on the track.
        let mut p = ToolsPage::default();
        for _ in 0..TOOL_COUNT {
            let (y, h) = scroll_thumb(SHOWN, TOOL_COUNT, p.first_shown(), track).unwrap();
            assert!(y >= 0 && y + h <= track);
            p.move_cursor(1);
        }
    }

    /// The memory-card row offers the mounted card, the launcher's, then the
    /// saves folder's: each file once, never port 1's own, never a file that
    /// is gone or is not a card container by name.
    #[test]
    fn the_card_row_lists_mounted_then_remembered_then_folder_cards() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| {
            let p = dir.path().join(name);
            std::fs::write(&p, b"x").unwrap();
            p
        };
        let port_one = file("memcard1.mcr");
        let (b, a) = (file("b.mcd"), file("a.gme"));
        file("notes.txt");
        let other = tempfile::tempdir().unwrap();
        let remembered_card = other.path().join("epsxe000.mcr");
        std::fs::write(&remembered_card, b"x").unwrap();
        let gone = other.path().join("gone.mcr");

        let picks = card_picks(
            Some(&b),
            &[gone, remembered_card.clone(), b.clone(), port_one.clone()],
            &[dir.path().to_path_buf()],
            Some(&port_one),
        );
        assert_eq!(picks, vec![b, remembered_card, a]);
        // Nothing mounted, nothing remembered, no folder: an empty list,
        // which the row shows as the empty port alone.
        assert!(card_picks(None, &[], &[], None).is_empty());
    }

    #[test]
    fn a_long_card_name_keeps_its_start_and_its_extension() {
        assert_eq!(card_label(Path::new("/x/epsxe000.mcr")), "epsxe000.mcr");
        let long = card_label(Path::new("/x/Legend of Legaia (USA) playthrough two.mcr"));
        assert_eq!(long.chars().count(), CARD_LABEL_CHARS);
        assert!(
            long.starts_with("Legend of") && long.ends_with(".mcr"),
            "{long}"
        );
    }

    #[test]
    fn the_cursor_wraps_and_a_move_clears_the_refusal() {
        let mut p = ToolsPage {
            note: Some(REFUSED.into()),
            ..Default::default()
        };
        p.move_cursor(-1);
        assert_eq!(p.cursor, TOOL_COUNT - 1);
        assert_eq!(p.note, None);
        p.move_cursor(1);
        assert_eq!(p.cursor, 0);
    }

    /// The page stays on the stage with the row count it carries.
    #[test]
    fn a_session_file_never_lands_on_another() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let a = write_session_file(&saves, "town01", b"one").unwrap();
        let b = write_session_file(&saves, "town01", b"two").unwrap();
        assert_eq!(a.file_name().unwrap(), "session_town01_001.lgsf");
        assert_eq!(b.file_name().unwrap(), "session_town01_002.lgsf");
        assert_eq!(std::fs::read(&a).unwrap(), b"one");
        assert_eq!(std::fs::read(&b).unwrap(), b"two");
        // A scene label is reduced to file-safe characters; none is "game".
        let c = write_session_file(&saves, "../../etc/x y", b"3").unwrap();
        assert_eq!(c.parent().unwrap(), saves);
        assert_eq!(c.file_name().unwrap(), "session_etcxy_001.lgsf");
        let d = write_session_file(&saves, "", b"4").unwrap();
        assert_eq!(d.file_name().unwrap(), "session_game_001.lgsf");
    }

    #[test]
    fn the_plate_fits_the_stage() {
        let h = super::super::settings_panel::plate_height(SHOWN, NOTE_LINES);
        assert!(Y0 + h <= legaia_engine_ui::BOOT_UI_STAGE_H as i32, "{h}");
        // The panel's one plate: Tab between pages does not resize it.
        assert_eq!(h, super::super::settings_panel::LIST_PLATE.3);
    }

    /// A pick steps inside its list and leaves other rows alone.
    #[test]
    fn a_party_pick_reads_as_names() {
        assert_eq!(party_label("vahn"), "Vahn");
        assert_eq!(party_label("noa,vahn,gala"), "Noa, Vahn, Gala");
    }

    #[test]
    fn a_pick_wraps_its_own_list() {
        let mut p = ToolsPage::default();
        assert!(p.pick(ToolRow::Party, -1));
        assert_eq!(p.party, PARTY_PICKS.len() - 1);
        assert!(p.pick(ToolRow::BattleBgm, 1));
        assert_eq!(p.bgm, 1);
        assert_eq!(bgm_pick(p.bgm), Some(0));
        assert!(!p.pick(ToolRow::AutoBattle, 1));
    }

    /// The title row sits among the press rows, and the U key's how-to
    /// dance has a row as the other minigame keys do.
    #[test]
    fn the_title_and_how_to_rows_are_listed() {
        let rows: Vec<ToolRow> = TOOL_ROWS.iter().map(|r| r.0).collect();
        assert!(rows.contains(&ToolRow::BackToTitle));
        assert!(rows.contains(&ToolRow::Enter(KeyCode::KeyU)));
    }

    /// The window of shown rows always holds the cursor.
    #[test]
    fn the_cursor_stays_on_the_plate() {
        let mut p = ToolsPage::default();
        for _ in 0..TOOL_COUNT {
            let first = p.first_shown();
            assert!(p.cursor >= first && p.cursor < first + SHOWN);
            p.move_cursor(1);
        }
    }

    /// A track label too long for the plate is cut at a word, with `...`.
    #[test]
    fn a_long_track_label_is_cut_at_a_word() {
        assert_eq!(shorten_label("M12 - Short", 26), "M12 - Short");
        assert_eq!(
            shorten_label("M47B - Another flying castle escape", 26),
            "M47B - Another flying..."
        );
        assert!(
            shorten_label("M47B - Another flying castle escape", 26)
                .chars()
                .count()
                <= 26
        );
    }

    /// Every help line and the controls line fit the plate, in the disc's
    /// dialog font the window letters them in.
    #[test]
    fn every_note_and_the_controls_fit_the_plate() {
        let font = std::env::var_os("LEGAIA_DISC_BIN")
            .and_then(|p| crate::launcher::disc_font(std::path::Path::new(&p)));
        if let Some(font) = font {
            let width = |s: &str| font.layout_ascii(s).advance_x as i32;
            for (_, label, help) in TOOL_ROWS {
                for table in super::super::settings_panel::widest_word_tables() {
                    let help = super::super::settings_panel::device_words(help, &table);
                    let lines = super::super::settings_panel::wrap_lines(&help, WIDTH - 12, &width);
                    assert!(lines.len() <= NOTE_LINES, "{label}: {lines:?}");
                }
                assert!(width(label) + width("< Off >") <= WIDTH - 12, "{label}");
            }
            for i in 0..BGM_PICKS {
                let v = bgm_pick_label(i);
                assert!(
                    width("Battle music") + width(&format!("< {v} >")) <= WIDTH - 12,
                    "{v}"
                );
            }
            for p in PARTY_PICKS {
                let v = party_label(p);
                assert!(
                    width("Party") + width(&format!("< {v} >")) <= WIDTH - 12,
                    "{v}"
                );
            }
            let lines = super::super::settings_panel::wrap_lines(REFUSED, WIDTH - 12, &width);
            assert!(lines.len() <= NOTE_LINES, "{lines:?}");
            assert!(width(CONTROLS) <= WIDTH - 12, "{}", width(CONTROLS));
            let [a, b] = super::super::settings_panel::WIDEST_PAD_LABELS;
            let pad = super::super::settings_panel::pad_controls(PAD_CONTROLS, a, b);
            assert!(width(&pad) <= WIDTH - 12, "{pad}: {}", width(&pad));
        }
    }
}
