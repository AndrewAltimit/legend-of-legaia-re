//! The save editor's model: which fields of a retail SC block it shows, the
//! range the game holds each to, the warnings an out-of-range value raises,
//! and the targeted writes an edit makes.
//!
//! Everything here is a pure function of container bytes, so the page keeps
//! the file it loaded and a list of edits, and asks again after each one:
//! [`open`] lists the saves and their fields, [`apply`] writes edits into a
//! copy, [`diff`] says what changed between two copies, and [`export`]
//! re-wraps the result in the format the player asks for.
//!
//! An edit writes its own field's bytes and nothing else, then restamps the
//! block's additive checksum so retail's loader accepts the block. The one
//! exception is the load screen's preview: a party member's level, HP and MP
//! are copied into the block's save summary when the game saves
//! (`legaia_save::card::write_retail_save_summary`), so an edit to one of
//! those also updates the preview's copy - only when the preview agreed with
//! the record before the edit, so a preview that already differed stays as
//! it was. [`diff`] reports both.

use anyhow::{Context, Result, bail};
use legaia_save::card::{
    RETAIL_BLOCK_CHECKSUM_OFFSET, RETAIL_CHAR_RECORD_HEADER_SIZE, RETAIL_CHAR_RECORD_STRIDE,
    RETAIL_COINS_OFFSET, RETAIL_GAME_DATA_OFFSET, RETAIL_GOLD_OFFSET, RETAIL_INVENTORY_OFFSET,
    RETAIL_SUMMARY_COUNT_OFFSET, RETAIL_SUMMARY_HP_CUR_ROW, RETAIL_SUMMARY_IDS_OFFSET,
    RETAIL_SUMMARY_LEVELS_OFFSET, RETAIL_SUMMARY_MEMBERS_MAX, RETAIL_SUMMARY_MP_CUR_ROW,
    legaia_save_number, names_a_legaia_save, read_retail_location_name, read_retail_play_counter,
    read_retail_present_party, read_retail_scene_label, restamp_sc_block_checksum, save_clock_hz,
    sc_block_checksum_valid,
};
use legaia_save::character::{NAME_LEN, NAME_OFFSET};
use legaia_save::coin_repair::{CoinFixKind, RETAIL_COIN_CAP, plan_coin_fix};
use legaia_save::emu::{self, CardView, Format, convert};
use legaia_save::minigame_save::{
    FISHING_POINTS_MAX, POINT_CARD_MAX, RETAIL_FISHING_POINTS_OFFSET, RETAIL_POINT_CARD_OFFSET,
};
use legaia_save::retail_inventory::{ITEM_SLOTS_TOTAL, STACK_CAP};
use serde_json::{Value, json};

/// The releases whose saves the editor opens: product code and the name the
/// page shows. All five write the same block and hold the values to the same
/// maxima; the file name and the play clock's rate differ
/// (`docs/reference/pal-builds.md`).
pub const RELEASES: [(&str, &str); 5] = [
    ("SCUS-94254", "USA"),
    ("SCES-01944", "France"),
    ("SCES-01945", "Germany"),
    ("SCES-01946", "Italy"),
    ("SCES-01947", "Spain"),
];

/// The release a save filed under `name` comes from.
fn release_of(name: &str) -> Option<(&'static str, &'static str)> {
    RELEASES.into_iter().find(|(code, _)| name.contains(code))
}

/// The boot executable of the release with product code `code`:
/// `SCES-01944` is `SCES_019.44`.
fn exe_of(code: &str) -> String {
    format!("{}_{}.{}", &code[..4], &code[5..8], &code[8..])
}

/// The party gold's ceiling: the battle spoils routine saturates the purse at
/// `0x5F5E0FF` (`FUN_8004E568`, `0x8004F0C4..0x8004F0FC`).
pub const GOLD_CAP: i64 = 99_999_999;

/// The cumulative-EXP ceiling a character's total saturates at.
pub const EXP_CAP: i64 = 9_999_999;

/// The party records the editor shows: Vahn, Noa and Gala. The fourth
/// record (the New Game template's Terra) is never a party member.
const EDITABLE_RECORDS: usize = 3;

/// How a field is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    U8,
    U16,
    U32,
    I32,
}

impl Kind {
    fn width(self) -> usize {
        match self {
            Kind::U8 => 1,
            Kind::U16 => 2,
            Kind::U32 | Kind::I32 => 4,
        }
    }
}

/// What a field mirrors into the save summary when it is edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mirror {
    None,
    Level(usize),
    Hp(usize),
    Mp(usize),
}

/// One field of an SC block.
#[derive(Debug, Clone)]
struct Field {
    id: String,
    group: String,
    label: String,
    at: usize,
    kind: Kind,
    min: i64,
    max: i64,
    editable: bool,
    mirror: Mirror,
    /// The item id of an inventory stack's slot, which the page names from
    /// the player's own disc (`crate::names`).
    item: Option<u8>,
}

fn read(sc: &[u8], at: usize, kind: Kind) -> i64 {
    let b = |i: usize| sc[at + i];
    match kind {
        Kind::U8 => i64::from(b(0)),
        Kind::U16 => i64::from(u16::from_le_bytes([b(0), b(1)])),
        Kind::U32 => i64::from(u32::from_le_bytes([b(0), b(1), b(2), b(3)])),
        Kind::I32 => i64::from(i32::from_le_bytes([b(0), b(1), b(2), b(3)])),
    }
}

fn write(sc: &mut [u8], at: usize, kind: Kind, v: i64) {
    match kind {
        Kind::U8 => sc[at] = v as u8,
        Kind::U16 => sc[at..at + 2].copy_from_slice(&(v as u16).to_le_bytes()),
        Kind::U32 => sc[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes()),
        Kind::I32 => sc[at..at + 4].copy_from_slice(&(v as i32).to_le_bytes()),
    }
}

/// SC-block offset of party record `n`.
fn record_base(n: usize) -> usize {
    RETAIL_GAME_DATA_OFFSET + RETAIL_CHAR_RECORD_HEADER_SIZE + n * RETAIL_CHAR_RECORD_STRIDE
}

/// Game text held one `char` a byte, as the letters the font draws: a European
/// disc's accents are single high bytes. `?` for a byte that is no letter.
fn shown(raw: &str) -> String {
    legaia_font::latin::plain_text(raw)
        .chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

/// Record `n`'s display name; empty for a record nothing populated.
fn record_name(sc: &[u8], n: usize) -> String {
    let at = record_base(n) + NAME_OFFSET;
    let raw: String = sc[at..at + NAME_LEN]
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as char)
        .collect();
    shown(&raw)
}

/// One party-record field: id suffix, label, record offset, storage, game
/// range, editable, preview mirror.
type RecordRow = (
    &'static str,
    &'static str,
    usize,
    Kind,
    (i64, i64),
    bool,
    Mirror,
);

/// Every field the editor knows in `sc`.
fn fields(sc: &[u8]) -> Vec<Field> {
    let mut out = Vec::new();
    let mut push = |id: String,
                    group: &str,
                    label: String,
                    at: usize,
                    kind: Kind,
                    (min, max): (i64, i64),
                    editable: bool,
                    mirror: Mirror| {
        out.push(Field {
            id,
            group: group.to_string(),
            label,
            at,
            kind,
            min,
            max,
            editable,
            mirror,
            item: None,
        })
    };
    push(
        "coins".into(),
        "money",
        "Casino coins".into(),
        RETAIL_COINS_OFFSET,
        Kind::U32,
        (0, i64::from(RETAIL_COIN_CAP)),
        true,
        Mirror::None,
    );
    push(
        "gold".into(),
        "money",
        "Gold".into(),
        RETAIL_GOLD_OFFSET,
        Kind::I32,
        (0, GOLD_CAP),
        true,
        Mirror::None,
    );
    push(
        "fishing_points".into(),
        "points",
        "Fishing points".into(),
        RETAIL_FISHING_POINTS_OFFSET,
        Kind::I32,
        (0, i64::from(FISHING_POINTS_MAX)),
        true,
        Mirror::None,
    );
    push(
        "point_card".into(),
        "points",
        "Point Card points".into(),
        RETAIL_POINT_CARD_OFFSET,
        Kind::I32,
        (0, i64::from(POINT_CARD_MAX)),
        true,
        Mirror::None,
    );
    for n in 0..EDITABLE_RECORDS {
        if record_name(sc, n).is_empty() {
            continue;
        }
        let group = format!("char{n}");
        let r = record_base(n);
        let rows: [RecordRow; 15] = [
            (
                "level",
                "Level",
                0x130,
                Kind::U8,
                (1, 99),
                true,
                Mirror::Level(n),
            ),
            (
                "exp",
                "EXP",
                0x0,
                Kind::U32,
                (0, EXP_CAP),
                true,
                Mirror::None,
            ),
            (
                "next",
                "Next level at (EXP)",
                0x4,
                Kind::U32,
                (0, i64::from(u32::MAX)),
                false,
                Mirror::None,
            ),
            ("hp", "HP", 0x106, Kind::U16, (0, 9999), true, Mirror::Hp(n)),
            (
                "hp_max",
                "Max HP (with equipment)",
                0x104,
                Kind::U16,
                (0, 9999),
                false,
                Mirror::None,
            ),
            ("mp", "MP", 0x10A, Kind::U16, (0, 999), true, Mirror::Mp(n)),
            (
                "mp_max",
                "Max MP (with equipment)",
                0x108,
                Kind::U16,
                (0, 999),
                false,
                Mirror::None,
            ),
            (
                "hp_base",
                "Base max HP",
                0x11C,
                Kind::U16,
                (1, 9999),
                true,
                Mirror::None,
            ),
            (
                "mp_base",
                "Base max MP",
                0x11E,
                Kind::U16,
                (0, 999),
                true,
                Mirror::None,
            ),
            (
                "agl",
                "Base AGL",
                0x122,
                Kind::U16,
                (0, 280),
                true,
                Mirror::None,
            ),
            (
                "atk",
                "Base ATK",
                0x124,
                Kind::U16,
                (0, 999),
                true,
                Mirror::None,
            ),
            (
                "udf",
                "Base UDF",
                0x126,
                Kind::U16,
                (0, 999),
                true,
                Mirror::None,
            ),
            (
                "ldf",
                "Base LDF",
                0x128,
                Kind::U16,
                (0, 999),
                true,
                Mirror::None,
            ),
            (
                "spd",
                "Base SPD",
                0x12A,
                Kind::U16,
                (0, 999),
                true,
                Mirror::None,
            ),
            (
                "int",
                "Base INT",
                0x12C,
                Kind::U16,
                (0, 999),
                true,
                Mirror::None,
            ),
        ];
        for (id, label, off, kind, range, editable, mirror) in rows {
            push(
                format!("{group}.{id}"),
                &group,
                label.into(),
                r + off,
                kind,
                range,
                editable,
                mirror,
            );
        }
    }
    for slot in 0..ITEM_SLOTS_TOTAL {
        let at = RETAIL_INVENTORY_OFFSET + 2 * slot;
        let id = sc[at];
        if id == 0 {
            continue;
        }
        // The label is the page's fallback when no disc names the item.
        out.push(Field {
            id: format!("item.{slot}"),
            group: "items".into(),
            label: format!("Slot {slot}: item 0x{id:02X}"),
            at: at + 1,
            kind: Kind::U8,
            min: 1,
            max: i64::from(STACK_CAP),
            editable: true,
            mirror: Mirror::None,
            item: Some(id),
        });
    }
    out
}

/// A warning on a save, and the value the fix writes (`None` for a warning
/// the editor cannot fix).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// The field it is about (`"checksum"` for the block checksum).
    pub field: String,
    /// What is wrong, for the player.
    pub message: String,
    /// The value the one-click fix writes.
    pub fix: Option<i64>,
}

fn warnings(sc: &[u8], fields: &[Field]) -> Vec<Warning> {
    let mut out = Vec::new();
    if !sc_block_checksum_valid(sc) {
        out.push(Warning {
            field: "checksum".into(),
            message: "The save's checksum does not match its contents, so the game reports \
                      it as damaged. The fix recomputes the checksum."
                .into(),
            fix: Some(0),
        });
    }
    let value = |id: &str| {
        fields
            .iter()
            .find(|f| f.id == id)
            .map(|f| read(sc, f.at, f.kind))
    };
    for f in fields.iter().filter(|f| f.editable) {
        let v = read(sc, f.at, f.kind);
        if f.id == "coins" {
            if let Some(fix) = plan_coin_fix(v as u32) {
                let why = match fix.kind {
                    CoinFixKind::Subtracted => format!(
                        "This matches the coin bug of an older Delilas Challenge build, which \
                         added 2,149,383,148 to the bank. The fix takes that off, leaving the \
                         coins you had plus the 5000 the clear was meant to pay: {}.",
                        grouped(i64::from(fix.after))
                    ),
                    CoinFixKind::Clamped => {
                        format!(
                            "The fix sets it to the {} maximum.",
                            grouped(i64::from(RETAIL_COIN_CAP))
                        )
                    }
                };
                out.push(Warning {
                    field: f.id.clone(),
                    message: format!(
                        "The coin bank holds {}, past the game's {} maximum; the game reads \
                         it as {} and can never bring it back. {why}",
                        grouped(v),
                        grouped(i64::from(RETAIL_COIN_CAP)),
                        grouped(i64::from(v as u32 as i32))
                    ),
                    fix: Some(i64::from(fix.after)),
                });
            }
            continue;
        }
        if v < f.min || v > f.max {
            out.push(Warning {
                field: f.id.clone(),
                message: format!(
                    "{} is {}, outside the game's range {} to {}.",
                    f.label,
                    grouped(v),
                    grouped(f.min),
                    grouped(f.max)
                ),
                fix: Some(v.clamp(f.min, f.max)),
            });
            continue;
        }
        // Current HP / MP above the equipped maximum.
        let cap =
            f.id.strip_suffix(".hp")
                .map(|g| format!("{g}.hp_max"))
                .or_else(|| f.id.strip_suffix(".mp").map(|g| format!("{g}.mp_max")));
        if let Some(max) = cap.and_then(|c| value(&c))
            && v > max
        {
            out.push(Warning {
                field: f.id.clone(),
                message: format!(
                    "{} is {}, above its maximum {}.",
                    f.label,
                    grouped(v),
                    grouped(max)
                ),
                fix: Some(max),
            });
        }
    }
    out
}

/// Whether `save` is a container's nameless raw save: its `SC` magic is all
/// there is to go on.
fn is_nameless(view: &CardView, save: &emu::SaveRef) -> bool {
    view.format == Format::RawSave && save.product_code.is_empty()
}

/// `true` when `save` is a Legend of Legaia save the editor may edit.
fn is_legaia(view: &CardView, save: &emu::SaveRef) -> bool {
    save.has_sc_magic && (release_of(&save.product_code).is_some() || is_nameless(view, save))
}

/// `n` with thousands separators, as the page prints numbers.
pub(crate) fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

fn play_time(frames: u32, hz: u32) -> String {
    let s = frames / hz;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The formats container `view` can be written out as: every unsigned whole
/// card for a card (keeping every save), and every unsigned format for one
/// save (a single save in a card lands in block 1).
fn targets(view: &CardView) -> Vec<Value> {
    Format::ALL
        .into_iter()
        .filter(|f| !f.is_signed())
        .map(|f| {
            json!({
                "label": f.label(),
                "description": f.description(),
                "card": f.is_card(),
                // A card written as a single save keeps one save only.
                "one_save": view.format.is_card() && !f.is_card(),
            })
        })
        .collect()
}

/// List the container's saves and every Legaia save's fields and warnings.
/// `raw_name` is the file name of a raw save, whose container has no room for
/// one (`BESCES-01944PRO-00`): the page takes it from the name of the file it
/// opened or from the player, and it says whose clock the save was made on.
///
/// `{format, description, signed, card, nameless, releases: [{code, label}],
/// targets: [...], saves: [{block, product_code, legaia, other_release,
/// release, exe, location, scene, play_time, party, checksum_valid,
/// fields: [{id, group, label, value, min, max, editable, item}], groups:
/// [{id, label}], warnings: [{field, message, fix}]}]}`.
pub fn open(bytes: &[u8], raw_name: &str) -> Result<Value> {
    let view = emu::detect_any(bytes)?;
    let mut saves = Vec::new();
    let mut nameless = false;
    for save in view.saves(bytes)? {
        nameless |= is_nameless(&view, &save);
        let name = if is_nameless(&view, &save) {
            raw_name
        } else {
            &save.product_code
        };
        let release = release_of(name);
        // A raw save whose file says a release nobody read is no more
        // editable than the same save on a card.
        let unread = release.is_none() && !name.is_empty() && names_a_legaia_save(name);
        let legaia = is_legaia(&view, &save) && !unread;
        let mut entry = json!({
            "block": save.block,
            "product_code": save.product_code,
            "legaia": legaia,
            // The game, in a release whose saves have not been read.
            "other_release": unread && save.has_sc_magic,
            "release": release.map(|(_, label)| label),
            "exe": release.map(|(code, _)| exe_of(code)),
        });
        if let (true, Some(sc)) = (legaia, view.sc_block(bytes, save.block)) {
            let fields = fields(sc);
            let mut groups = vec![
                json!({"id": "money", "label": "Money"}),
                json!({"id": "points", "label": "Points"}),
            ];
            for n in 0..EDITABLE_RECORDS {
                let name = record_name(sc, n);
                if !name.is_empty() {
                    groups.push(json!({"id": format!("char{n}"), "label": name}));
                }
            }
            groups.push(json!({"id": "items", "label": "Items"}));
            let party: Vec<String> = read_retail_present_party(sc)
                .unwrap_or_default()
                .iter()
                .filter(|&&id| usize::from(id) < EDITABLE_RECORDS)
                .map(|&id| record_name(sc, usize::from(id)))
                .collect();
            let obj = entry.as_object_mut().unwrap();
            obj.insert(
                "location".into(),
                json!(read_retail_location_name(sc).map(|s| shown(&s))),
            );
            obj.insert("scene".into(), json!(read_retail_scene_label(sc)));
            obj.insert(
                "play_time".into(),
                json!(
                    read_retail_play_counter(sc)
                        .map(|t| play_time(t, save_clock_hz(name.as_bytes())))
                ),
            );
            obj.insert("party".into(), json!(party));
            obj.insert("checksum_valid".into(), json!(sc_block_checksum_valid(sc)));
            obj.insert("groups".into(), json!(groups));
            obj.insert(
                "fields".into(),
                fields
                    .iter()
                    .map(|f| {
                        json!({
                            "id": f.id, "group": f.group, "label": f.label,
                            "value": read(sc, f.at, f.kind),
                            "min": f.min, "max": f.max, "editable": f.editable,
                            "item": f.item,
                        })
                    })
                    .collect(),
            );
            obj.insert(
                "warnings".into(),
                warnings(sc, &fields)
                    .into_iter()
                    .map(|w| json!({"field": w.field, "message": w.message, "fix": w.fix}))
                    .collect(),
            );
        }
        saves.push(entry);
    }
    Ok(json!({
        "format": view.format.label(),
        "description": view.format.description(),
        "signed": view.format.is_signed(),
        "card": view.format.is_card(),
        "nameless": nameless,
        "releases": RELEASES.map(|(code, label)| json!({"code": code, "label": label})),
        "targets": targets(&view),
        "saves": saves,
    }))
}

/// One edit: write `value` into `field` of the save at `block`. Field
/// `"checksum"` restamps the block checksum and takes no value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// The save's block.
    pub block: u8,
    /// The field id [`open`] listed.
    pub field: String,
    /// The value to write.
    pub value: i64,
}

/// Parse the page's edit list: `[{"block": 3, "field": "coins", "value":
/// 5000}, ...]`.
pub fn parse_edits(json_text: &str) -> Result<Vec<Edit>> {
    let v: Value = serde_json::from_str(json_text).context("edits are not JSON")?;
    let list = v.as_array().context("edits must be a list")?;
    list.iter()
        .map(|e| {
            Ok(Edit {
                block: e["block"]
                    .as_u64()
                    .and_then(|b| u8::try_from(b).ok())
                    .context("edit without a block")?,
                field: e["field"]
                    .as_str()
                    .context("edit without a field")?
                    .to_string(),
                value: e["value"].as_i64().unwrap_or(0),
            })
        })
        .collect()
}

/// Copy the save summary's preview of a record field when the preview
/// agreed with the record before the edit.
fn mirror(sc: &mut [u8], m: Mirror, before: i64, value: i64) {
    let (n, row, kind) = match m {
        Mirror::None => return,
        Mirror::Level(n) => (n, RETAIL_SUMMARY_LEVELS_OFFSET, Kind::U8),
        Mirror::Hp(n) => (n, RETAIL_SUMMARY_HP_CUR_ROW, Kind::U16),
        Mirror::Mp(n) => (n, RETAIL_SUMMARY_MP_CUR_ROW, Kind::U16),
    };
    let count = usize::from(sc[RETAIL_SUMMARY_COUNT_OFFSET]).min(RETAIL_SUMMARY_MEMBERS_MAX);
    let Some(k) = (0..count).find(|&k| usize::from(sc[RETAIL_SUMMARY_IDS_OFFSET + k]) == n) else {
        return;
    };
    let at = row + k * kind.width();
    if read(sc, at, kind) == before {
        write(sc, at, kind, value);
    }
}

/// Apply `edits` to a copy of container `bytes`. Each edit writes its field
/// (and the preview's copy, see the module docs); every block an edit touched
/// has its checksum restamped. Errors name the first edit that is not a field
/// of a Legaia save, is read-only, or lies outside the field's range.
pub fn apply(bytes: &[u8], edits: &[Edit]) -> Result<Vec<u8>> {
    let mut out = bytes.to_vec();
    let view = emu::detect_any(&out)?;
    let saves = view.saves(&out)?;
    let mut touched = Vec::new();
    for e in edits {
        let save = saves
            .iter()
            .find(|s| s.block == e.block)
            .with_context(|| format!("no save opens at block {}", e.block))?;
        if !is_legaia(&view, save) {
            bail!("block {} is not a Legend of Legaia save", e.block);
        }
        let sc = view
            .sc_block_mut(&mut out, e.block)
            .with_context(|| format!("block {} is truncated", e.block))?;
        if !touched.contains(&e.block) {
            touched.push(e.block);
        }
        if e.field == "checksum" {
            continue;
        }
        let field = fields(sc)
            .into_iter()
            .find(|f| f.id == e.field)
            .with_context(|| format!("block {}: no field {:?}", e.block, e.field))?;
        if !field.editable {
            bail!("{} is read-only", field.label);
        }
        if e.value < field.min || e.value > field.max {
            bail!(
                "{} must be from {} to {} (asked for {})",
                field.label,
                grouped(field.min),
                grouped(field.max),
                grouped(e.value)
            );
        }
        let before = read(sc, field.at, field.kind);
        write(sc, field.at, field.kind, e.value);
        mirror(sc, field.mirror, before, e.value);
    }
    for block in touched {
        if let Some(sc) = view.sc_block_mut(&mut out, block) {
            restamp_sc_block_checksum(sc);
        }
    }
    Ok(out)
}

/// What changed between `before` and `after` (the same container, before
/// and after [`apply`]): each field whose value moved, the blocks whose
/// checksum was restamped, and how many changed bytes fall in the preview,
/// and anywhere else (which an edit never touches, so a non-zero `other`
/// would be a bug to report).
pub fn diff(before: &[u8], after: &[u8]) -> Result<Value> {
    if before.len() != after.len() {
        bail!("the two files differ in length");
    }
    let view = emu::detect_any(before)?;
    let mut changes = Vec::new();
    let mut restamped = Vec::new();
    let mut known = vec![false; before.len()];
    let mut preview = vec![false; before.len()];
    for save in view.saves(before)? {
        if !is_legaia(&view, &save) {
            continue;
        }
        let (Some(a), Some(b), Some(base)) = (
            view.sc_block(before, save.block),
            view.sc_block(after, save.block),
            view.sc_block_offset(before.len(), save.block),
        ) else {
            continue;
        };
        for f in fields(a) {
            known[base + f.at..base + f.at + f.kind.width()].fill(true);
            let (x, y) = (read(a, f.at, f.kind), read(b, f.at, f.kind));
            if x != y {
                changes.push(json!({
                    "block": save.block, "field": f.id, "label": f.label,
                    "group": f.group, "item": f.item, "before": x, "after": y,
                }));
            }
        }
        let ck = base + RETAIL_BLOCK_CHECKSUM_OFFSET;
        known[ck..ck + 4].fill(true);
        if before[ck..ck + 4] != after[ck..ck + 4] {
            restamped.push(save.block);
        }
        preview[base + RETAIL_SUMMARY_LEVELS_OFFSET..base + RETAIL_SUMMARY_HP_CUR_ROW + 8]
            .fill(true);
    }
    let (mut in_preview, mut other) = (0usize, 0usize);
    for i in (0..before.len()).filter(|&i| before[i] != after[i]) {
        if known[i] {
            continue;
        }
        if preview[i] {
            in_preview += 1;
        } else {
            other += 1;
        }
    }
    Ok(json!({
        "changes": changes,
        "checksum_restamped": restamped,
        "preview_bytes": in_preview,
        "other_bytes": other,
    }))
}

/// Write container `bytes` out as format `target` (a [`Format::label`]).
/// The same unsigned format as the input returns the bytes unchanged; a
/// card into a single-save format keeps the save at `block`. A raw save is
/// filed under `raw_name` in a format that names it, the USA release's first
/// slot when that names no release: a console lists its own release's names
/// only. A signed target is refused: the editor cannot produce its signature.
pub fn export(bytes: &[u8], target: &str, block: u8, raw_name: &str) -> Result<Vec<u8>> {
    let target = Format::from_label(target).with_context(|| format!("unknown format {target}"))?;
    let view = emu::detect_any(bytes)?;
    if target == view.format && !target.is_signed() {
        return Ok(bytes.to_vec());
    }
    if view.format == Format::RawSave && legaia_save_number(raw_name.as_bytes()).is_some() {
        let save = convert::extract_save(bytes, &view, block)?.filed_as(raw_name);
        return convert::wrap_save(&save, target);
    }
    convert::convert(bytes, block, target)
}
