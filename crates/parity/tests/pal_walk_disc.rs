//! Disc-gated: every chest, pick-up, counter and paid talk of the game, opened
//! on a PAL disc and on the USA disc side by side.
//!
//! Each scene is entered live and every placement that speaks is touched, as a
//! player's button does, and paged through. What the touch gives, charges and
//! sells is the USA disc's, box for box; what it says is the disc's own
//! language, with a drawn glyph for every letter.
//!
//! `LEGAIA_PAL_DISC_BIN` names a French, German, Italian or Spanish image and
//! `LEGAIA_DISC_BIN` the USA one; the tests skip and pass without them.
//! Failures name scenes, slots and glyph bytes, never disc text.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;
use legaia_patcher::chest::SceneChests;
use legaia_prot::DiscVersion;

const GOLD: i32 = 500_000;

fn disc(var: &str) -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os(var).filter(|v| !v.is_empty())?);
    if !p.is_file() {
        eprintln!("[skip] {var} is not a file");
        return None;
    }
    Some(p)
}

/// Both discs, or `None` with the skip printed.
fn discs() -> Option<(PathBuf, PathBuf)> {
    let (Some(usa), Some(pal)) = (disc("LEGAIA_DISC_BIN"), disc("LEGAIA_PAL_DISC_BIN")) else {
        eprintln!("[skip] LEGAIA_DISC_BIN or LEGAIA_PAL_DISC_BIN unset");
        return None;
    };
    Some((usa, pal))
}

fn open(disc: &std::path::Path) -> NativeSession {
    let cfg = BootConfig {
        scene: "town01".into(),
        enable_audio: false,
    };
    let mut s = NativeSession::open_disc(disc, &cfg).expect("open the disc");
    s.host.world.toggles.use_vm_dialogue = true;
    s
}

const OPTS: FieldLiveOpts = FieldLiveOpts {
    live_loop: false,
    player_battle: false,
    battle_bgm: None,
};

/// What one touch did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Outcome {
    /// Items gained (or taken), by id.
    items: BTreeMap<u8, i32>,
    gold: i32,
    /// The counter's rows, `(item, price)`.
    shop: Option<Vec<(u8, u32)>>,
    prizes: bool,
}

type Answers = BTreeMap<u8, Option<(u64, Outcome)>>;

/// What one scene's touches did and said, by placement slot.
#[derive(Default)]
struct SceneWalk {
    outcomes: BTreeMap<u8, Vec<Outcome>>,
    texts: BTreeMap<u8, Vec<Vec<u8>>>,
    /// The placements that can give an item, each with the story state it
    /// first gave it in and what the touch did (`None`: in none of
    /// [`STATES`]).
    gifts: Answers,
    /// The placements that can open a counter, likewise.
    counters: Answers,
    /// Every counter's rows as the scene writes them, `(item, price)`.
    stock: Vec<Vec<(u8, u32)>>,
}

/// Story states a give record is tried in.
const STATES: u64 = 12;

/// A whole disc's walk.
struct DiscWalk {
    version: DiscVersion,
    scenes: BTreeMap<String, SceneWalk>,
    font: legaia_font::Font,
    /// Name and description of every item, in font bytes.
    items: Vec<[Vec<u8>; 2]>,
    /// Every give op's item, by archive entry.
    sites: Vec<(u32, Vec<u8>)>,
}

/// Sessions a disc's scenes are shared out over.
const SHARES: usize = 2;

/// Every `SHARES`th scene from the `share`th on, in a session of its own.
fn walk_share(
    disc: &std::path::Path,
    share: usize,
) -> (NativeSession, BTreeMap<String, SceneWalk>) {
    let mut s = open(disc);
    let mut names = s.host.index.cdname_scene_names();
    names.sort();
    names.dedup();
    let mut scenes = BTreeMap::new();
    for name in names.into_iter().skip(share).step_by(SHARES) {
        if let Some(w) = walk(&mut s, &name) {
            scenes.insert(name, w);
        }
    }
    (s, scenes)
}

fn walk_disc(disc: &std::path::Path) -> DiscWalk {
    let (mut s, scenes) = std::thread::scope(|t| {
        let rest: Vec<_> = (1..SHARES)
            .map(|n| t.spawn(move || walk_share(disc, n).1))
            .collect();
        let (s, mut scenes) = walk_share(disc, 0);
        for r in rest {
            scenes.extend(r.join().expect("a share of the walk"));
        }
        (s, scenes)
    });
    let mut sites = Vec::new();
    for i in 0..s.host.index.entries().len() as u32 {
        let e = s.host.index.entry_bytes(i).expect("entry");
        for c in SceneChests::locate(&e, 0)
            .into_iter()
            .chain(SceneChests::locate_streaming_mans(&e, 0))
        {
            sites.push((i, c.current_items()));
        }
    }
    let text = s.host.world.menu.text.as_ref().expect("the menu's tables");
    let names = text.item_names.as_ref().expect("the item table");
    let bytes = |t: Option<&str>| legaia_font::text_bytes(t.unwrap_or_default());
    let items = (0..=0xFF)
        .map(|id| [bytes(names.name(id)), bytes(names.desc(id))])
        .collect();
    DiscWalk {
        version: s.host.index.disc_version().expect("the disc's build"),
        scenes,
        font: s.dialog_font.take().expect("the disc's font"),
        items,
        sites,
    }
}

fn enter(s: &mut NativeSession, scene: &str) -> bool {
    if s.enter_scene_live(scene, &OPTS).is_err() {
        return false;
    }
    for _ in 0..30 {
        s.host.world.set_pad(0);
        let _ = s.tick();
    }
    true
}

fn touch(s: &mut NativeSession, slot: u8, second: bool, texts: &mut Vec<Vec<u8>>) -> Outcome {
    let scene = s.host.scene.as_ref().map(|c| c.name.clone());
    let w = &mut s.host.world;
    w.party.money = GOLD;
    let bag: BTreeMap<u8, i32> = w
        .party
        .inventory
        .iter()
        .map(|(&i, &n)| (i, i32::from(n)))
        .collect();
    let mut out = Outcome::default();
    let mut started = false;
    w.trigger_field_interact(0, slot);
    for f in 0..4_000 {
        let w = &mut s.host.world;
        let menu = w
            .dialog
            .inline
            .as_ref()
            .and_then(|d| d.panel.as_ref())
            .is_some_and(|p| p.menu_active() && p.picker_cursor() == 0);
        w.set_pad(match f % 4 {
            0 if second && menu => PadButton::Down.mask(),
            0 => PadButton::Cross.mask(),
            _ => 0,
        });
        let _ = s.tick();
        let w = &mut s.host.world;
        if let Some(shop) = w.take_pending_field_shop() {
            out.shop = Some(
                shop.inventory
                    .items
                    .iter()
                    .map(|i| (i.item_id, i.price))
                    .collect(),
            );
            w.finish_field_shop();
        }
        if w.take_pending_prize_exchange().is_some() {
            out.prizes = true;
            // An open exchange holds every later counter shut.
            w.finish_prize_exchange();
        }
        if let Some(panel) = w.dialog.inline.as_ref().and_then(|d| d.panel.as_ref()) {
            let mut page = panel.page_bytes();
            for label in panel.picker_labels() {
                page.extend(label);
            }
            // The typewriter adds to the page: keep its longest form.
            match texts.last_mut() {
                Some(last) if page.starts_with(last) => *last = page,
                Some(last) if last.starts_with(&page) => {}
                _ => texts.push(page),
            }
        }
        let live =
            w.dialog.inline.is_some() || w.dialog.current.is_some() || w.cutscene_timeline_active();
        started |= live;
        if (started && !live)
            || w.mode != SceneMode::Field
            || s.host.scene.as_ref().map(|c| &c.name) != scene.as_ref()
        {
            break;
        }
    }
    for _ in 0..10 {
        s.host.world.set_pad(0);
        let _ = s.tick();
    }
    let w = &s.host.world;
    for (&id, &n) in &w.party.inventory {
        let d = i32::from(n) - bag.get(&id).copied().unwrap_or(0);
        if d != 0 {
            out.items.insert(id, d);
        }
    }
    for (&id, &n) in &bag {
        if !w.party.inventory.contains_key(&id) {
            out.items.insert(id, -n);
        }
    }
    out.gold = w.party.money - GOLD;
    out
}

/// Seat story state `seed` ([`story`]) and its bag: empty, or on every second
/// pair of seeds one of everything.
fn seat(s: &mut NativeSession, seed: u64) {
    let w = &mut s.host.world;
    w.flags.system_flags = story(seed, 0x200);
    w.party.inventory.clear();
    if seed & 2 != 0 {
        for id in 1..=0xFFu8 {
            w.party.inventory.insert(id, 1);
        }
    }
}

/// Whether the player is held by something the last touch started, or gone.
fn held(s: &NativeSession, scene: &str) -> bool {
    let w = &s.host.world;
    s.host.scene.as_ref().is_none_or(|c| c.name != scene)
        || w.mode != SceneMode::Field
        || w.dialog.inline.is_some()
        || w.cutscene_timeline_active()
        || w.script_context_engages_player()
        || w.scene_change_in_flight()
}

/// What a player sees of the game: the scene and its mode, where the lead
/// stands and the page that is up.
fn view(s: &NativeSession) -> (Option<String>, u8, [i32; 3], Vec<u8>) {
    let w = &s.host.world;
    let lead = w.player_actor_slot.and_then(|p| w.actors.get(p as usize));
    let panel = w.dialog.inline.as_ref().and_then(|d| d.panel.as_ref());
    (
        s.host.scene.as_ref().map(|c| c.name.clone()),
        w.mode as u8,
        lead.map_or([0; 3], |a| {
            let m = &a.move_state;
            [m.world_x, m.world_y, m.world_z].map(i32::from)
        }),
        panel.map(|p| p.page_bytes()).unwrap_or_default(),
    )
}

/// Field frames without a view not seen before after which a script is taken
/// to go round in circles. The longest quiet stretch of an opening that does
/// let go is 3732 frames (`koin3`).
const STUCK: u32 = 4_500;
/// Frames the player stands free in another scene before it is his to stay in.
const ELSEWHERE: u32 = 600;

/// Press through what the scene's entry started, as a player would, until the
/// pad is his. `false` when something still holds it, or it led elsewhere.
fn settle(s: &mut NativeSession, scene: &str) -> bool {
    let mut seen = BTreeSet::new();
    let (mut quiet, mut away) = (0, 0);
    for f in 0..12_000 {
        if !held(s, scene) {
            break;
        }
        // A dance or a fight runs for thousands of frames under one view.
        if s.host.world.mode == SceneMode::Field {
            quiet = if seen.insert(view(s)) { 0 } else { quiet + 1 };
        }
        let here = s.host.scene.as_ref().map(|c| c.name.clone());
        let free = here.is_some_and(|n| n != scene && !held(s, &n));
        away = if free { away + 1 } else { 0 };
        if quiet > STUCK || away > ELSEWHERE {
            break;
        }
        let press = f % 4 == 0;
        s.host
            .world
            .set_pad(if press { PadButton::Cross.mask() } else { 0 });
        let _ = s.tick();
    }
    !held(s, scene)
}

/// One touch of `slot` as the first thing done in the scene, in story state
/// `seed`, once the scene's opening script has let go of the player. A
/// placement the story keeps off the map answers too: what is asked of it is
/// what its record does.
///
/// `shut` holds the states whose opening never let go: the same script in the
/// same state does not for the next placement either.
fn solo(
    s: &mut NativeSession,
    scene: &str,
    slot: u8,
    seed: u64,
    shut: &mut BTreeSet<u64>,
) -> Outcome {
    if shut.contains(&seed) {
        return Outcome::default();
    }
    seat(s, seed);
    if !enter(s, scene) || !settle(s, scene) {
        shut.insert(seed);
        return Outcome::default();
    }
    touch(s, slot, seed & 1 != 0, &mut Vec::new())
}

/// A placement the talk probe can reach: not retired, nor parked in the
/// off-map hide box.
fn reachable(s: &NativeSession, slot: u8) -> bool {
    let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
    let w = &s.host.world;
    !w.field_placement_retired(slot) && w.npcs.positions.get(&slot) != Some(&(hide, hide))
}

/// The placements of `man` whose record spans one of `offsets`.
fn slots_holding(man: &[u8], offsets: &[usize]) -> Vec<u8> {
    let parsed = legaia_scene_formats::man_section::parse(man).expect("the MAN");
    let span = |r| {
        legaia_engine_field::man_field_scripts::partition_record_span(&parsed, man, 1, r)
            .map(|(at, _, len)| at..at + len)
    };
    (0..parsed.partitions[1].len())
        .filter(|&r| span(r).is_some_and(|s| offsets.iter().any(|o| s.contains(o))))
        .map(|r| r as u8)
        .collect()
}

/// The placements of the scene in place whose record can give an item (op
/// `0x39`), and those whose record opens a counter (op `0x49`).
fn givers_and_sellers(s: &NativeSession) -> (BTreeSet<u8>, BTreeSet<u8>) {
    let (mut give, mut sell) = (BTreeSet::new(), BTreeSet::new());
    let prices = s.host.world.shops.item_shop_data.as_ref();
    let priced = prices.expect("the price table").sellable_mask();
    for e in &s.host.scene.as_ref().expect("a scene").entries {
        for c in SceneChests::locate(&e.bytes, 0)
            .into_iter()
            .chain(SceneChests::locate_streaming_mans(&e.bytes, 0))
        {
            give.extend(slots_holding(&c.decoded, &c.sites));
        }
        if let Some(c) = legaia_scene_formats::shop_stock::locate(&e.bytes, Some(&priced)) {
            let at: Vec<usize> = c.records.iter().map(|r| r.count_off).collect();
            sell.extend(slots_holding(&c.decoded, &at));
        }
    }
    (give, sell)
}

/// Touch every speaking placement of `scene` three times, on a new game's
/// story state. `None` for a label that is no scene, or has no map of its own
/// (a data block): entered, it leaves the last scene's placements standing.
fn walk(s: &mut NativeSession, scene: &str) -> Option<SceneWalk> {
    seat(s, 0);
    if !enter(s, scene) {
        return None;
    }
    let own = s.host.scene.as_ref()?.field_man_payload(&s.host.index);
    own.expect("the scene's MAN")?;
    let mut slots: Vec<u8> = s.host.world.npcs.dialog_prologue.keys().copied().collect();
    slots.sort_unstable();
    let mut out = SceneWalk::default();
    for slot in slots {
        // A talk that left the scene, staged a fight or left a script running
        // is walked away from: the next one starts in the scene again.
        if !settle(s, scene) && !(enter(s, scene) && settle(s, scene)) {
            break;
        }
        let texts = out.texts.entry(slot).or_default();
        let mut outcomes = Vec::new();
        for _ in 0..3 {
            if held(s, scene) || !reachable(s, slot) {
                break;
            }
            outcomes.push(touch(s, slot, false, texts));
        }
        out.outcomes.insert(slot, outcomes);
    }
    out.stock = s
        .host
        .world
        .shops
        .scene_shops
        .iter()
        .map(|c| {
            c.inventory
                .items
                .iter()
                .map(|i| (i.item_id, i.price))
                .collect()
        })
        .collect();
    let (give, sell) = givers_and_sellers(s);
    let mut shut = BTreeSet::new();
    let mut first = |slot, does: fn(&Outcome) -> bool| {
        let seen = out
            .outcomes
            .get(&slot)
            .into_iter()
            .flatten()
            .find(|o| does(o));
        seen.map(|o| (0, o.clone())).or_else(|| {
            (0..STATES).find_map(|n| {
                let o = solo(s, scene, slot, n, &mut shut);
                does(&o).then_some((n, o))
            })
        })
    };
    out.gifts = give
        .into_iter()
        .map(|slot| (slot, first(slot, |o| !o.items.is_empty())))
        .collect();
    out.counters = sell
        .into_iter()
        .map(|slot| (slot, first(slot, |o| o.shop.is_some())))
        .collect();
    Some(out)
}

/// Letters of `text` the face has no drawing of: an empty cell, or the boxed
/// hex number the font page fills an unused one with.
fn missing_letters(font: &legaia_font::Font, pad: u32, text: &[u8]) -> BTreeSet<u8> {
    let (aw, _) = font.atlas_dimensions();
    let rgba = font.atlas_rgba();
    let cell = |c: u8| -> Vec<bool> {
        let i = u32::from(c - 0x20);
        let x0 = i % legaia_font::COLS * legaia_font::GLYPH_W;
        let y0 = i / legaia_font::COLS * legaia_font::GLYPH_H + font.face_atlas_y(pad);
        (0..legaia_font::GLYPH_H * legaia_font::GLYPH_W)
            .map(|p| {
                let (x, y) = (p % legaia_font::GLYPH_W, p / legaia_font::GLYPH_W);
                rgba[(((y0 + y) * aw + x0 + x) * 4 + 3) as usize] != 0
            })
            .collect()
    };
    // What the sixteen cells `F0..FF`, unused on every disc, share: the box.
    let mut frame = cell(0xF0);
    for c in 0xF1..=0xFF {
        for (f, on) in frame.iter_mut().zip(cell(c)) {
            *f &= on;
        }
    }
    assert!(frame.iter().filter(|&&f| f).count() > 8, "no box in F0..FF");
    text.iter()
        .copied()
        .filter(|&c| c > 0x20)
        .filter(|&c| {
            let ink = cell(c);
            !ink.contains(&true) || frame.iter().zip(&ink).all(|(&f, &i)| !f || i)
        })
        .collect()
}

/// A story state: one flag in two raised, by `seed` (`0` raises none). A
/// chest's "taken" flag is down in half of them, and so is each flag a
/// placement waits on.
fn story(seed: u64, len: usize) -> Vec<u8> {
    let mut x = seed;
    (0..len)
        .map(|_| {
            if seed == 0 {
                return 0;
            }
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) as u8
        })
        .collect()
}

/// The letters of `texts`, without spaces and without escape pairs
/// (`0xC0..0xD0` and an operand: a colour, a pad button).
fn letters<'a>(texts: impl Iterator<Item = &'a Vec<u8>>) -> Vec<u8> {
    let mut out = BTreeSet::new();
    for t in texts {
        let mut it = t.iter();
        while let Some(&b) = it.next() {
            match b {
                0xC0..0xD0 => drop(it.next()),
                0x21.. => drop(out.insert(b)),
                _ => {}
            }
        }
    }
    out.into_iter().collect()
}

/// What `outcomes` changed, each thing once: how often a placement answers in
/// three tries turns on where its walk has taken it.
fn effects(outcomes: &[Outcome]) -> Vec<&Outcome> {
    let mut out: Vec<&Outcome> = Vec::new();
    for o in outcomes {
        if *o != Outcome::default() && !out.contains(&o) {
            out.push(o);
        }
    }
    out
}

/// Every placement that speaks, touched on both discs. The give records' items
/// are also compared as written, over the whole archive.
#[test]
fn chests_counters_and_talks_answer_as_on_the_usa_disc() {
    let Some((usa, pal)) = discs() else { return };
    let (usa, pal) = std::thread::scope(|t| {
        let a = t.spawn(|| walk_disc(&usa));
        let b = t.spawn(|| walk_disc(&pal));
        (
            a.join().expect("the USA walk"),
            b.join().expect("the PAL walk"),
        )
    });
    assert_eq!(usa.sites, pal.sites, "the items the give ops name");
    assert!(usa.scenes.keys().eq(pal.scenes.keys()), "scenes entered");
    let mut wrong = Vec::new();
    let mut tried = [(0, Vec::new()), (0, Vec::new())];
    let (mut paid, mut pages, mut alike) = (0, 0, 0);
    for (name, a) in &usa.scenes {
        let b = &pal.scenes[name];
        assert!(a.texts.keys().eq(b.texts.keys()), "{name}: touched");
        for (slot, o) in &a.outcomes {
            let (o, p) = (effects(o), effects(&b.outcomes[slot]));
            paid += o.iter().filter(|o| o.gold < 0).count();
            if o != p {
                wrong.push(format!("{name} P1[{slot}]: {o:?} on USA, {p:?} here"));
            }
        }
        if a.stock != b.stock {
            wrong.push(format!(
                "{name}: stock {:?} on USA, {:?} here",
                a.stock, b.stock
            ));
        }
        let kinds = [(&a.gifts, &b.gifts), (&a.counters, &b.counters)];
        for ((x, y), (all, silent)) in kinds.into_iter().zip(&mut tried) {
            assert!(x.keys().eq(y.keys()), "{name}: placements");
            for (slot, g) in x {
                *all += 1;
                if g.is_none() {
                    silent.push(format!("{name} P1[{slot}]"));
                }
                if y[slot] != *g {
                    let p = &y[slot];
                    wrong.push(format!("{name} P1[{slot}] {g:?} on USA, {p:?} here"));
                }
            }
        }
        for (slot, said) in &b.texts {
            let english: BTreeSet<&Vec<u8>> = a.texts[slot].iter().collect();
            pages += said.len();
            alike += said.iter().filter(|t| english.contains(t)).count();
        }
    }
    let [(givers, no_gift), (sellers, no_counter)] = tried;
    eprintln!(
        "[ran] {} scenes: {} of {givers} givers gave, {} of {sellers} sellers sold, {paid} paid \
         talks; {pages} pages, {alike} as on USA; silent in the states tried: gifts {no_gift:?}, \
         counters {no_counter:?}",
        usa.scenes.len(),
        givers - no_gift.len(),
        sellers - no_counter.len()
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
    // A new game's story and a handful of random ones reach every chest; what
    // is left are gifts the story leads up to.
    assert!(givers - no_gift.len() >= 290 && sellers - no_counter.len() >= 20 && paid >= 10);
    // Growls and names stay as they are; the rest is translated.
    assert!(alike * 50 < pages, "{alike} of {pages} pages as on USA");
    let named_alike = usa.items.iter().zip(&pal.items);
    let named_alike = named_alike.filter(|(a, b)| !a[1].is_empty() && a[1] == b[1]);
    assert!(
        named_alike.count() < 13,
        "item descriptions left in English"
    );
    let talks = pal.scenes.iter().flat_map(|(name, s)| {
        let said = s.texts.iter();
        said.map(move |(slot, t)| (1, format!("{name} P1[{slot}]"), t.iter()))
    });
    let items = pal.items.iter().enumerate();
    let items = items.map(|(id, t)| (0, format!("item {id:#04x}"), t.iter()));
    let mut missing: BTreeMap<u8, BTreeSet<String>> = BTreeMap::new();
    for (pad, place, texts) in talks.chain(items) {
        for c in missing_letters(&pal.font, pad, &letters(texts)) {
            missing.entry(c).or_default().insert(place.clone());
        }
    }
    // What the discs write without a drawing, as the console shows it: `@`, an
    // empty cell without width on every disc, where the French talks have the
    // price's `G`; and two letters of the PAL code page whose cells hold the
    // unused box, `D7` (I circumflex) and `F8` (degree).
    let known: &[u8] = match pal.version {
        DiscVersion::France => &[b'@', 0xD7],
        DiscVersion::Italy => &[0xF8],
        _ => &[],
    };
    missing.retain(|c, _| !known.contains(c));
    assert!(
        missing.is_empty(),
        "letters with no drawing: {missing:02x?}"
    );
}
