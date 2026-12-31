//! Saves on a European disc, through the play window's own save screen and
//! the title's Continue, with a fresh window between the two:
//!
//! - a save made on the disc and continued there;
//! - a card saved on the USA disc, continued on the European one and saved
//!   over there;
//! - a card saved on the European disc, continued on the USA one and saved
//!   over there.
//!
//! Each compares the whole party record, the items, the gold, the story
//! flags, the scene and the names, accented letters included. The block must
//! also be the one the console of that release writes: its file name (read
//! off the disc's own menu program), its title and its 1/50 s play clock.
//!
//! `LEGAIA_PAL_DISC_BIN` names a French, German, Italian or Spanish image and
//! `LEGAIA_DISC_BIN` the USA one. Skips and passes when either is absent.
//! Nothing here prints disc text.

use std::path::{Path, PathBuf};

use legaia_engine_save_state::WorldSaveState;
use legaia_engine_scene::scene::ProtIndex;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;
use legaia_save::SaveFile;
use legaia_save::card::{self, SaveNaming};
use legaia_save::emu::MountedCard;

use crate::native_new_game_save_continue::{
    PadLog, mask, new_game_to_free_roam, relaunch_and_continue, save_into_block_one, scratch_dir,
};

/// The pause menu's Save row.
const SAVE_ROW: u8 = 6;
/// A name in the discs' one byte a letter: `é`, `ü`, `ñ`, `à`, `ß`.
const ACCENTED: &str = "\u{82}\u{81}\u{A4}\u{85}\u{E1}";
/// The play clock the save is made with: 12:34:05.
const PLAY_SECONDS: u32 = 45_245;

struct Discs {
    usa: PathBuf,
    pal: PathBuf,
}

fn discs() -> Option<Discs> {
    let at = |k: &str| {
        let p = std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_file());
        if p.is_none() {
            eprintln!("[skip] {k} unset (disc-gated)");
        }
        p
    };
    Some(Discs {
        usa: at("LEGAIA_DISC_BIN")?,
        pal: at("LEGAIA_PAL_DISC_BIN")?,
    })
}

/// What a save has to bring back.
#[derive(Debug, PartialEq)]
pub(crate) struct Carried {
    scene: String,
    party: Vec<Vec<u8>>,
    active: Vec<u8>,
    names: Vec<String>,
    gold: i32,
    items: Vec<(u8, u8)>,
    story_flags: Vec<u8>,
}

/// The bits of story byte `i` a Continue itself decides: system flag `0x16`,
/// which the scene loader raises for the first scene after the title and clears
/// for every later one.
/// The system bank starts at byte `0x158`, highest bit first.
fn by_loading(i: usize) -> u8 {
    if i == 0x158 + 0x16 / 8 {
        0x80 >> (0x16 % 8)
    } else {
        0
    }
}

impl Carried {
    pub(crate) fn of(sf: &SaveFile, scene: &str) -> Self {
        Self {
            scene: scene.to_string(),
            party: sf.party.members.iter().map(|m| m.raw.to_vec()).collect(),
            active: sf.ext_v2.active_party.clone(),
            names: sf.party.members.iter().map(|m| m.name()).collect(),
            gold: sf.ext.money,
            items: sf.ext.inventory.clone(),
            story_flags: sf.ext.story_flag_bits.clone(),
        }
    }

    pub(crate) fn live(w: &mut HeadlessPlayWindow) -> Self {
        let world = &mut w.session_mut().host.world;
        let sf = world.save_full();
        Self::of(&sf, &world.active_scene_label)
    }

    /// Field by field, so a failure names the field and not its bytes.
    pub(crate) fn assert_same(&self, want: &Self, what: &str) {
        assert_eq!(self.scene, want.scene, "{what}: scene");
        assert_eq!(self.active, want.active, "{what}: party members");
        assert!(self.names == want.names, "{what}: names");
        assert_eq!(self.party.len(), want.party.len(), "{what}: records");
        for (i, (a, b)) in self.party.iter().zip(&want.party).enumerate() {
            let off = a.iter().zip(b).position(|(x, y)| x != y);
            assert_eq!(off, None, "{what}: record {i} differs");
        }
        assert_eq!(self.gold, want.gold, "{what}: gold");
        // The world keeps its bag by id, the block in the order it was filled.
        let sorted = |items: &[(u8, u8)]| {
            let mut items = items.to_vec();
            items.sort_unstable();
            items
        };
        assert_eq!(sorted(&self.items), sorted(&want.items), "{what}: items");
        let flag = self
            .story_flags
            .iter()
            .zip(&want.story_flags)
            .enumerate()
            .position(|(i, (a, b))| a & !by_loading(i) != b & !by_loading(i));
        assert_eq!(flag, None, "{what}: story flags differ at this byte");
    }
}

/// A New Game walked to free roam, then given three party members with
/// accented names, a bag, gold, story flags and a play clock of its own.
fn a_game(disc: &Path, dir: &Path) -> HeadlessPlayWindow {
    let mut w = HeadlessPlayWindow::open_boot_ui_in(disc, "town01", None, dir).expect("window");
    new_game_to_free_roam(&mut w, &mut PadLog::default());
    let world = &mut w.session_mut().host.world;
    let mut sf = world.save_full();
    let lead = sf.party.members[0].clone();
    for name in ["No\u{84}", "G\u{A0}la"] {
        let mut m = lead.clone();
        m.set_name(name);
        sf.party.members.push(m);
    }
    sf.party.members[0].set_name(ACCENTED);
    sf.ext_v2.active_party = vec![0, 1, 2];
    sf.ext.money = 1_234_567;
    sf.ext.inventory = vec![(0x77, 9), (0x78, 42), (0x7D, 99)];
    sf.ext.item_slots = sf.ext.inventory.clone();
    for (i, b) in sf.ext.story_flag_bits.iter_mut().enumerate().skip(0x1C0) {
        *b |= (i as u8).wrapping_mul(37);
    }
    world.load_full(sf);
    world.clock.play_time_seconds = PLAY_SECONDS;
    w
}

/// Save through the pause menu's Save row into port 1's first cell.
fn save(w: &mut HeadlessPlayWindow, dir: &Path) -> Carried {
    w.session_mut().host.world.toggles.save_anywhere = true;
    let mut log = PadLog::default();
    // The card's own clock tells the write apart from one already there.
    let card = dir.join("memcard1.mcr");
    if card.is_file() {
        std::fs::rename(&card, dir.join("kept.mcr")).expect("set the old image aside");
    }
    let mut f = 0u32;
    while w.save_select_phase().is_none() {
        assert!(f < 2000, "the pause menu's Save row never opened");
        let menu = w.session().field_menu.as_ref().map(|m| m.cursor());
        let pad = match menu {
            _ if f % 8 >= 2 => 0,
            _ if !w.session().field_menu_is_open() => mask(PadButton::Start),
            Some(c) if c < SAVE_ROW => mask(PadButton::Down),
            _ => mask(PadButton::Cross),
        };
        log.frame(w, pad);
        f += 1;
    }
    let carried = Carried::live(w);
    save_into_block_one(w, &mut log, &card);
    carried
}

fn mounted(dir: &Path) -> MountedCard {
    MountedCard::open(&dir.join("memcard1.mcr")).expect("the card mounts")
}

/// The save-file names the disc's own menu program holds, in file order.
fn names_in_the_menu_program(index: &ProtIndex) -> Vec<Vec<u8>> {
    let entry = index.entry_bytes_own(899).expect("the menu program");
    entry
        .windows(16)
        .filter(|w| w[0] == b'B' && &w[12..] == b"PRO-")
        .map(<[u8]>::to_vec)
        .collect()
}

/// The card's save is filed, titled and clocked as `w`'s release does it.
fn assert_the_consoles_block(w: &HeadlessPlayWindow, dir: &Path) {
    let index = &w.session().host.index;
    let version = index.disc_version().expect("a known release");
    let naming = SaveNaming::for_serial(&version.serial());
    let theirs = names_in_the_menu_program(index);
    assert_eq!(
        theirs,
        [naming.own, naming.own, naming.old].map(|n| n.as_bytes().to_vec()),
        "{version:?}: the menu program's own three literals"
    );

    let card = mounted(dir);
    let block = card.block_of_save_number(0).expect("save number 0");
    assert!(
        card.file_name(block)
            .starts_with(naming.filename(0).as_bytes())
    );
    let sc = card.sc_block(block).unwrap();
    assert!(card::sc_block_checksum_valid(sc));

    // The title is the menu program's template, digits apart.
    let menu = index.entry_bytes_own(899).unwrap();
    let title = &sc[card::RETAIL_TITLE_OFFSET..][..card::RETAIL_TITLE_TEMPLATE_LEN];
    let digits = card::RETAIL_TITLE_DIGIT_OFFSETS
        .iter()
        .chain(&card::RETAIL_TITLE_TIME_DIGIT_OFFSETS);
    let mut bare = title.to_vec();
    digits.for_each(|&o| bare[o] = card::SAVE_TITLE_DIGIT_BASE);
    assert!(
        menu.windows(bare.len()).any(|w| w == bare),
        "{version:?}: the title is not the disc's"
    );
    let time =
        card::RETAIL_TITLE_TIME_DIGIT_OFFSETS.map(|o| title[o] - card::SAVE_TITLE_DIGIT_BASE);
    assert_eq!(time, [1, 2, 3, 4], "{version:?}: the title's 12:34");

    let hz = if version.is_pal() { 50 } else { 60 };
    let ticks = card::read_retail_play_counter(sc).unwrap();
    assert!(
        (PLAY_SECONDS * hz..(PLAY_SECONDS + 60) * hz).contains(&ticks),
        "{version:?}: {ticks} ticks is not 12:34:05 at {hz} Hz"
    );
    // The load screen's own reading of the block.
    let mut card = card;
    card.name_for(&version.serial());
    let cell = &legaia_engine_menus::save_select::card_block_snapshots(&card)[0];
    assert!(cell.present && !cell.damaged);
    assert_eq!(cell.play_time_seconds / 60, PLAY_SECONDS / 60);
}

/// Continue the card in `dir` on `disc`, check it brought `want`, then save
/// over it there and continue once more.
fn continue_and_save_over(disc: &Path, dir: &Path, want: &Carried, what: &str) {
    let mut w = relaunch_and_continue(disc, dir);
    Carried::live(&mut w).assert_same(want, what);
    w.session_mut().host.world.clock.play_time_seconds = PLAY_SECONDS;
    let again = save(&mut w, dir);
    assert_the_consoles_block(&w, dir);
    let card = mounted(dir);
    let saves = (1..=15).filter(|&b| card.save_number_of_block(b).is_some());
    assert_eq!(saves.count(), 1, "{what}: one file, saved over in place");
    drop(w);
    let mut w = relaunch_and_continue(disc, dir);
    Carried::live(&mut w).assert_same(&again, what);
}

/// The windows of one leg are held by value and take more stack than a test thread's 2 MiB, so
/// it runs on one of the main thread's size.
const STACK: usize = 8 << 20;

/// Save on `first`, continue on `then`.
fn leg(first: &Path, then: &Path, tag: &str) {
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(s, || play_leg(first, then, tag))
            .expect("a thread for the leg")
            .join()
            .unwrap_or_else(|e| std::panic::resume_unwind(e));
    });
}

fn play_leg(first: &Path, then: &Path, tag: &str) {
    let dir = scratch_dir(tag);
    let mut w = a_game(first, &dir);
    let saved = save(&mut w, &dir);
    assert!(saved.names[0] == ACCENTED && saved.party.len() == 3);
    assert_the_consoles_block(&w, &dir);
    drop(w);
    // What the file itself holds, before any scene entry touches the world.
    let (sf, resume) = mounted(&dir).save_numbered(0).expect("the save reads");
    Carried::of(&sf, &resume.scene).assert_same(&saved, "the card");
    continue_and_save_over(then, &dir, &saved, tag);
}

#[test]
fn pal_save_continues_on_its_own_disc() {
    if let Some(d) = discs() {
        leg(&d.pal, &d.pal, "pal-to-pal");
    }
}

#[test]
fn pal_disc_continues_a_usa_card() {
    if let Some(d) = discs() {
        leg(&d.usa, &d.pal, "usa-to-pal");
    }
}

#[test]
fn usa_disc_continues_a_pal_card() {
    if let Some(d) = discs() {
        leg(&d.pal, &d.usa, "pal-to-usa");
    }
}
