//! The keyboard-to-pad binding table, read from the engine instead of typed
//! into the page.
//!
//! Every browser page that takes input needs a `KeyboardEvent.code -> PSX pad
//! bit` table. There used to be two of them, hand-written in JS, and neither
//! agreed with the engine's own default layout
//! (`legaia_engine_system::input::Mapping::default`) or with each other:
//!
//! | key | native window | play page | boot / title |
//! |---|---|---|---|
//! | `X` | Square | Circle | Circle |
//! | `S` | Circle | Down | Down |
//! | `A` | Triangle | Left | - |
//! | `W` | R1 | Up | Up |
//! | `RShift` | Select | - | - |
//! | `Q` / `1` / `2` | L1 / L2 / R2 | - | - |
//!
//! Nothing about that is visible in a diff, because no file holds two of the
//! columns. The fix is not to correct the tables - it is to delete them: the
//! pages call [`pad_bindings_json`] and use whatever the engine binds, so a
//! rebind lands on every host at once and a disagreement can no longer be
//! written down.
//!
//! The layout served here *starts* at `Mapping::web_default`, not
//! `Mapping::default`. The browser page binds `WASD` to the d-pad and the
//! desktop layout spends those keys on Triangle / Circle / R1, so the two
//! cannot be one table - a `HashMap<key, button>` holds either `S -> Down` or
//! `S -> Circle`, never both. They are two *named layouts in the engine*
//! rather than one layout plus a page-side override, which keeps the
//! single-source-of-truth property that made the tables above deletable.
//!
//! "Starts at", because the table is now **editable**: the options screen's
//! Key Config screen ([`legaia_engine_menus::key_rebind::KeyRebindSession`],
//! reached through [`legaia_engine_menus::options::OptionsSession`]) commits
//! binds into it, and [`store_mapping`] round-trips the result through
//! `localStorage` under [`BINDINGS_STORAGE_KEY`] - the browser twin of the
//! native window's `legaia-input.toml`. A page that folded
//! [`pad_bindings_json`] into a JS object at load notices a rebind through
//! [`pad_bindings_revision`].
//!
//! A free function rather than a [`crate::runtime::LegaiaRuntime`] method
//! because the title screen's key loop runs before a runtime exists, and it
//! needs the same table.

use crate::runtime::LegaiaRuntime;
use legaia_engine_controllers::browser::{PadReader, held_names, parse_held_names};
use legaia_engine_system::gamepad::ButtonSpace;
use legaia_engine_system::input::Mapping;
use std::cell::RefCell;
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

/// `localStorage` key the page's edited binding table round-trips through -
/// the browser twin of the native window's `legaia-input.toml`.
///
/// Same store, same shape and the same "absent or unparseable falls back to
/// the default layout" rule as `legaia.options` beside it, so the two
/// persisted settings behave identically.
pub const BINDINGS_STORAGE_KEY: &str = "legaia.bindings";

thread_local! {
    /// The page's **live** binding table, plus a revision counter.
    ///
    /// A module-level cell rather than a [`LegaiaRuntime`] field because the
    /// title screen's key loop runs before a runtime exists and reads the same
    /// table (which is why [`pad_bindings_json`] is a free function), and
    /// because the minigames page has no `LegaiaRuntime` at all. wasm32 is
    /// single-threaded, so there is exactly one of these per page.
    ///
    /// The revision is what lets a page notice a rebind: a page folds this
    /// table into a JS object once at load, and nothing about
    /// [`pad_bindings_json`] returning something new would reach it otherwise.
    static LIVE_BINDINGS: RefCell<(Option<Mapping>, u32)> = const { RefCell::new((None, 0)) };
}

thread_local! {
    /// The controller pressed last (its labels and index space), or `None`
    /// while a key was: what the prompts name ([`last_pad`]). Free-standing
    /// for the same reason as [`LIVE_BINDINGS`]: the title loop folds the
    /// controller before a runtime exists.
    static LAST_PAD: std::cell::Cell<Option<legaia_engine_system::gamepad::PadStyle>> =
        const { std::cell::Cell::new(None) };
    /// The *Controller buttons* option, and whether retail mode holds
    /// ([`set_button_pictures`]).
    static PICTURES: std::cell::Cell<(legaia_engine_system::pad_identity::ButtonPictures, bool)> =
        const { std::cell::Cell::new((
            legaia_engine_system::pad_identity::ButtonPictures::Automatic,
            false,
        )) };
    /// The on-screen pad was pressed last.
    static LAST_TOUCH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The live table, loading the persisted one (or the default layout) on first
/// use.
pub fn live_mapping() -> Mapping {
    with_live_mapping(Mapping::clone)
}

/// Run `f` over the live table without cloning it (the per-frame
/// controller fold).
pub fn with_live_mapping<R>(f: impl FnOnce(&Mapping) -> R) -> R {
    LIVE_BINDINGS.with(|c| {
        let mut c = c.borrow_mut();
        if c.0.is_none() {
            c.0 = Some(load_persisted_mapping());
        }
        f(c.0.as_ref().expect("just seeded"))
    })
}

/// The controller pressed last, while it was pressed after any key, in the
/// buttons it is shown with: the player's choice over what it was identified
/// as.
pub fn last_pad() -> Option<legaia_engine_system::gamepad::PadStyle> {
    let (choice, _) = PICTURES.get();
    LAST_PAD
        .get()
        .map(|p| legaia_engine_system::gamepad::PadStyle {
            glyphs: choice.resolve(p.glyphs),
            ..p
        })
}

/// The options changed: whose buttons the prompts show, and whether retail
/// mode keeps the buttons drawn in the disc's text the disc's own.
pub(crate) fn set_button_pictures(
    choice: legaia_engine_system::pad_identity::ButtonPictures,
    retail: bool,
) {
    PICTURES.set((choice, retail));
    draw_button_pictures();
}

/// Hand the font the pictures of the controller pressed last, after anything
/// that moves them: a press on another device, a rebind, the option.
fn draw_button_pictures() {
    let pad = last_pad().filter(|_| !PICTURES.get().1);
    legaia_font::button_pictures::set_button_pictures(with_live_mapping(|m| {
        legaia_engine_menus::button_pictures::button_pictures(m, pad)
    }));
}

/// Take the *Controller buttons* option and retail mode from the page's
/// stores, for a page that plays without a [`LegaiaRuntime`] (the minigames
/// page). A runtime sets both itself, and again when they change.
#[wasm_bindgen]
pub fn pad_adopt_options() {
    set_button_pictures(
        crate::runtime::load_persisted_options().button_pictures,
        crate::play_toggles::load_persisted_switches().retail,
    );
}

/// The picture cell the PSX button `button` is drawn from
/// (`legaia_font::button_pictures::picture_cell`): below 8 the disc's own
/// sprite of that index, from there on [`pad_button_cell_rgba`]'s. `-1` for a
/// name that is no action button.
#[wasm_bindgen]
pub fn pad_button_cell(button: &str) -> i32 {
    legaia_font::button_pictures::picture_cell(button).map_or(-1, |c| c as i32)
}

/// The 16x16 RGBA picture of cell `cell` ([`pad_button_cell`]); empty for the
/// disc's own.
#[wasm_bindgen]
pub fn pad_button_cell_rgba(cell: u32) -> Vec<u8> {
    legaia_font::button_pictures::picture_rgba(cell as usize).unwrap_or_default()
}

/// A key was pressed: prompts name keys again.
pub fn note_keyboard() {
    LAST_TOUCH.with(|c| c.set(false));
    if LAST_PAD.take().is_some() {
        draw_button_pictures();
    }
}

/// Whether the on-screen pad was pressed last: it wears the pad's own
/// buttons, so prompts name those and no key.
pub fn last_touch() -> bool {
    LAST_TOUCH.with(|c| c.get())
}

/// A controller with `Gamepad.id` `id`, reporting in `space`, was pressed.
pub fn note_pad(space: legaia_engine_system::gamepad::ButtonSpace, id: &str) {
    let style = legaia_engine_system::gamepad::PadStyle {
        glyphs: legaia_engine_system::pad_identity::identify_browser_id(id),
        space,
    };
    LAST_TOUCH.with(|c| c.set(false));
    if LAST_PAD.replace(Some(style)) != Some(style) {
        draw_button_pictures();
    }
}

thread_local! {
    /// The controllers the page reads, by `Gamepad.index`, each with the id it
    /// was first read under.
    static READERS: RefCell<BTreeMap<u32, (String, PadReader)>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Read one `navigator.getGamepads()` pad: the buttons it holds, as capture
/// names (`"Pad0,Pad12"`, `"Raw3"`), which [`gamepad_fold`] and [`pad_rebind`]
/// take. The d-pad and the triggers are named wherever the pad has them
/// ([`legaia_engine_controllers::browser`]).
///
/// `standard` is `Gamepad.mapping === "standard"`, `id` its `Gamepad.id`,
/// `buttons` each button's value (`1` for a pressed digital one) and `axes`
/// the axes. `user_agent` is the browser's, looked at for a pad not read
/// before.
#[wasm_bindgen]
pub fn gamepad_read(
    index: u32,
    standard: bool,
    id: &str,
    user_agent: &str,
    buttons: &[f32],
    axes: &[f32],
) -> String {
    READERS.with_borrow_mut(|readers| {
        if readers.get(&index).is_none_or(|(known, _)| known != id) {
            let new = PadReader::new(standard, id, user_agent, buttons.len(), axes);
            readers.insert(index, (id.to_string(), new));
        }
        let (_, reader) = readers.get_mut(&index).expect("just put there");
        held_names(&reader.read(buttons, axes))
    })
}

/// The pad at `index` left: the next one there is a new pad.
#[wasm_bindgen]
pub fn gamepad_forget(index: u32) {
    READERS.with_borrow_mut(|readers| readers.remove(&index));
}

/// The pad that is not `standard` is the one the live table's guess is for,
/// from the number of its buttons (`GamepadMapping::adopt_raw_guess`). Call
/// it before the table is used for that pad.
#[wasm_bindgen]
pub fn gamepad_guess(buttons: usize) {
    LIVE_BINDINGS.with(|c| {
        let mut c = c.borrow_mut();
        let m = c.0.get_or_insert_with(load_persisted_mapping);
        m.gamepad.adopt_raw_guess(buttons);
    });
}

/// Fold what one pad holds ([`gamepad_read`]) and its left stick through the
/// live controller table into a PSX pad word - the fold the native window
/// runs gilrs through.
///
/// `id` is the pad's `Gamepad.id`, whose maker labels the prompts once it is
/// pressed, `dead_zone` the stick's in percent (`stick_dead_zone`).
#[wasm_bindgen]
pub fn gamepad_fold(
    standard: bool,
    held: &str,
    stick_x: f32,
    stick_y: f32,
    id: &str,
    dead_zone: u8,
) -> u16 {
    let stick = (stick_x, stick_y);
    let dz = dead_zone_fraction(dead_zone);
    let word = with_live_mapping(|m| m.gamepad.fold_held(parse_held_names(held), stick, dz));
    if word != 0 {
        note_pad(space_of(standard), id);
    }
    word
}

/// What a pad holds, in words (`"Btn 3, D-Up, Stick left"`), as the native
/// window's Controls page says it.
#[wasm_bindgen]
pub fn gamepad_held_words(
    held: &str,
    stick_x: f32,
    stick_y: f32,
    id: &str,
    dead_zone: u8,
) -> String {
    use legaia_engine_system::{gamepad::stick_dpad_with, pad_identity::identify_browser_id};
    legaia_engine_controllers::watch::ControllerStatus {
        glyphs: identify_browser_id(id),
        held: parse_held_names(held).collect(),
        stick: stick_dpad_with(stick_x, stick_y, dead_zone_fraction(dead_zone)),
        ..Default::default()
    }
    .held_words(PICTURES.get().0)
}

fn space_of(standard: bool) -> ButtonSpace {
    if standard {
        ButtonSpace::Standard
    } else {
        ButtonSpace::Raw
    }
}

fn dead_zone_fraction(percent: u8) -> f32 {
    legaia_engine_menus::options::OptionsState {
        stick_dead_zone: percent,
        ..Default::default()
    }
    .stick_dead_zone_fraction()
}

/// What a prompt names for pad button `button`: the live table's key, or
/// the last pressed controller's button ([`Mapping::prompt_label`]), or the
/// button itself on the on-screen pad.
pub fn prompt_label(button: &str) -> Option<String> {
    if last_touch() {
        return Some(button.to_string());
    }
    let pad = last_pad();
    with_live_mapping(|m| m.prompt_label(button, pad))
}

/// [`prompt_label`] for a page's printed hints (`""` when nothing is bound):
/// the page asks it once the controller or the keyboard was pressed last.
#[wasm_bindgen]
pub fn pad_prompt_label(button: &str) -> String {
    prompt_label(button).unwrap_or_default()
}

/// A key was pressed on a page that hands no key to the menu
/// (`LegaiaRuntime::play_menu_key` notes it itself): prompts name keys again.
#[wasm_bindgen]
pub fn pad_note_keyboard() {
    note_keyboard();
}

/// The on-screen pad was pressed: prompts name its buttons.
#[wasm_bindgen]
pub fn pad_note_touch() {
    LAST_TOUCH.with(|c| c.set(true));
    if LAST_PAD.take().is_some() {
        draw_button_pictures();
    }
}

/// Adopt `mapping` as the live table and persist it - the browser twin of the
/// native window writing `legaia-input.toml` when the options screen's Key
/// Config row commits a bind.
pub fn store_mapping(mapping: &Mapping) {
    LIVE_BINDINGS.with(|c| {
        let mut c = c.borrow_mut();
        c.0 = Some(mapping.clone());
        c.1 = c.1.wrapping_add(1);
    });
    draw_button_pictures();
    #[cfg(target_arch = "wasm32")]
    if let Some(store) = bindings_storage()
        && let Ok(json) = serde_json::to_string(mapping)
        && store.set_item(BINDINGS_STORAGE_KEY, &json).is_err()
    {
        crate::console_log("bindings: localStorage write failed");
    }
}

/// Read the persisted table, falling back to [`Mapping::web_default`] when
/// nothing is stored, the store is unreachable (private mode, non-browser
/// target) or the stored JSON no longer parses.
fn load_persisted_mapping() -> Mapping {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(store) = bindings_storage()
            && let Ok(Some(raw)) = store.get_item(BINDINGS_STORAGE_KEY)
            && let Ok(m) = serde_json::from_str::<Mapping>(&raw)
            && !m.bindings.is_empty()
        {
            return m;
        }
    }
    Mapping::web_default()
}

#[cfg(target_arch = "wasm32")]
fn bindings_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// How many times the live table has changed since the page loaded. A page
/// polls this and re-reads [`pad_bindings_json`] when it moves.
#[wasm_bindgen]
pub fn pad_bindings_revision() -> u32 {
    LIVE_BINDINGS.with(|c| c.borrow().1)
}

/// Forget the persisted table and go back to [`Mapping::web_default`] - the
/// escape hatch for a player who bound themselves out of the menu.
#[wasm_bindgen]
pub fn pad_bindings_reset() {
    let d = Mapping::web_default();
    store_mapping(&d);
    #[cfg(target_arch = "wasm32")]
    if let Some(store) = bindings_storage() {
        let _ = store.remove_item(BINDINGS_STORAGE_KEY);
    }
}

/// The rebind rows the page's Controls card lists before a game runs, the
/// launcher's Controls page on the web: `[{"button","key","pad"}]` in the
/// Key Config's order (`KeyRebindSession`), the fourteen rows a pad has
/// (L3 / R3 left out, as the launcher leaves them). `key` is the key name
/// (`"Z"`), `label` what the page shows for it
/// (`legaia_engine_system::input::key_label`: `"LBracket"` reads `[`),
/// `pad` the button's label on the controller with `Gamepad.id` `id`, whose
/// mapping is `standard` or not; each is empty unbound.
#[wasm_bindgen]
pub fn pad_rebind_rows_json(standard: bool, id: &str) -> String {
    let mut session = legaia_engine_menus::key_rebind::KeyRebindSession::new(live_mapping());
    let glyphs = legaia_engine_system::pad_identity::identify_browser_id(id);
    session.set_pad_style(PICTURES.get().0.resolve(glyphs), space_of(standard));
    let rows: Vec<serde_json::Value> = session
        .rows()
        .iter()
        .take(PAGE_REBIND_ROWS)
        .map(|r| {
            let label = legaia_engine_system::input::key_label(&r.key);
            serde_json::json!({ "button": r.button.name(), "key": r.key, "label": label, "pad": r.pad })
        })
        .collect();
    serde_json::Value::Array(rows).to_string()
}

/// The rebind rows the page lists: the Key Config's rows less L3 / R3.
const PAGE_REBIND_ROWS: usize = 14;

/// Bind row `row` (of [`pad_rebind_rows_json`]) to `press` - a
/// `KeyboardEvent.code` (`"KeyZ"`) or a controller capture name (`"Pad3"`,
/// `legaia_engine_system::gamepad::capture_name`) - through the Key
/// Config's own session, under its swap rule (a key another button had
/// hands that button this one's old key), then adopt and persist the table
/// ([`store_mapping`]). Works with or without a game running. Answers the
/// line the page shows.
#[wasm_bindgen]
pub fn pad_rebind(row: u8, press: &str) -> String {
    use legaia_engine_menus::key_rebind::{KeyRebindEvent, KeyRebindInput, KeyRebindSession};
    if usize::from(row) >= PAGE_REBIND_ROWS {
        return "No such row.".to_string();
    }
    let name = if legaia_engine_system::gamepad::parse_capture_name(press).is_some() {
        press.to_string()
    } else {
        match legaia_engine_system::input::key_name_for_dom_code(press) {
            Some(n) => n.to_string(),
            None => {
                return "That key is one of the page's shortcuts (I, R, T, Y, the function \
                        keys, Tab, Ctrl, Alt, the Home / End block, / \\ `). Any other letter, \
                        digit, arrow, punctuation or keypad key can be bound."
                    .to_string();
            }
        }
    };
    let mut session = KeyRebindSession::new(live_mapping());
    session.begin_bind(row);
    let events = session.tick(KeyRebindInput {
        key_pressed: Some(name),
        ..Default::default()
    });
    for e in events {
        if let KeyRebindEvent::Bound {
            button,
            key,
            evicted,
        } = e
        {
            store_mapping(session.mapping());
            let label = legaia_engine_system::input::key_label;
            let (key, evicted) = (
                label(&key).to_string(),
                evicted.map(|o| label(&o).to_string()),
            );
            return match evicted {
                Some(old) if old != key => format!("{}: {key} (was {old}).", button.name()),
                _ => format!("{}: {key}.", button.name()),
            };
        }
    }
    "Nothing was bound.".to_string()
}

/// The engine's default keyboard layout as `{ "<KeyboardEvent.code>": <bit> }`.
///
/// Bits are the PSX digital-pad masks
/// (`legaia_engine_system::input::PadButton`) the runtime's `set_pad` /
/// `*_input` entry points already take, so a page folds held or pressed codes
/// straight into a pad word with no second table.
///
/// Keys the browser has no `code` for are absent rather than guessed at - see
/// `Mapping::dom_code_bindings`. Ordering is stable across calls.
#[wasm_bindgen]
pub fn pad_bindings_json() -> String {
    let mapping = live_mapping();
    let mut out = String::from("{");
    for (i, (code, bit)) in mapping.dom_code_bindings().into_iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("\"{code}\":{bit}"));
    }
    out.push('}');
    out
}

/// Pad bits by button name, for the handful of places a page needs to name a
/// button rather than a key ("is confirm pressed?").
///
/// The title screen used to test `pulse.has('KeyZ') || pulse.has('Space')`,
/// which hardcodes both the layout and the assumption that confirm is a key
/// rather than a button. With this a page asks for `Cross` and stays correct
/// through a rebind.
#[wasm_bindgen]
pub fn pad_buttons_json() -> String {
    use legaia_engine_system::input::PadButton::*;
    let all = [
        Select, L3, R3, Start, Up, Right, Down, Left, L2, R2, L1, R1, Triangle, Circle, Cross,
        Square,
    ];
    let body = all
        .iter()
        .map(|b| format!("\"{}\":{}", b.name(), b.mask()))
        .collect::<Vec<_>>()
        .join(",");
    format!("{{{body}}}")
}

/// The controller layout (`legaia_engine_system::gamepad`) as
/// `{"buttons":[<PSX button name per W3C standard index>],"stick_dead_zone":..,"press_threshold":..}`.
///
/// The pages read `navigator.getGamepads()` and fold each standard-mapped
/// controller through this table, which is the one the native window folds
/// gilrs through - so a page never writes the button order down itself.
#[wasm_bindgen]
pub fn gamepad_layout_json() -> String {
    legaia_engine_system::gamepad::layout_json()
}

/// Runtime-method forwarders.
///
/// The free functions above are the real definitions; these exist because a
/// page that already holds a `LegaiaRuntime` should not have to reach for the
/// module namespace as well, and because `typeof rt.pad_bindings_json ===
/// 'function'` is the guard the pages already use to tell a fresh bundle from
/// a cached one.
#[wasm_bindgen]
impl LegaiaRuntime {
    /// See [`pad_bindings_json`].
    pub fn pad_bindings_json(&self) -> String {
        pad_bindings_json()
    }

    /// See [`pad_buttons_json`].
    pub fn pad_buttons_json(&self) -> String {
        pad_buttons_json()
    }

    /// See [`gamepad_layout_json`].
    pub fn gamepad_layout_json(&self) -> String {
        gamepad_layout_json()
    }

    /// See [`pad_bindings_revision`].
    ///
    /// A forwarder for the same reason the two above are, and it earns its
    /// keep: the page's `legaiaSyncPadBindings(src)` is handed a
    /// `LegaiaRuntime`, and a free function on the module namespace is not
    /// reachable through it. Without this the sync call answered
    /// `typeof !== 'function'` and silently did nothing, so a rebind stayed
    /// invisible to the running page - which is exactly the shape a browser
    /// check catches and a green cargo test cannot.
    pub fn pad_bindings_revision(&self) -> u32 {
        pad_bindings_revision()
    }

    /// See [`pad_bindings_reset`].
    pub fn pad_bindings_reset(&self) {
        pad_bindings_reset();
    }

    /// See [`pad_prompt_label`].
    pub fn pad_prompt_label(&self, button: &str) -> String {
        pad_prompt_label(button)
    }

    /// See [`pad_note_keyboard`].
    pub fn pad_note_keyboard(&self) {
        pad_note_keyboard();
    }

    /// See [`pad_note_touch`].
    pub fn pad_note_touch(&self) {
        pad_note_touch();
    }

    /// See [`gamepad_read`].
    pub fn gamepad_read(
        &self,
        index: u32,
        standard: bool,
        id: &str,
        user_agent: &str,
        buttons: &[f32],
        axes: &[f32],
    ) -> String {
        gamepad_read(index, standard, id, user_agent, buttons, axes)
    }

    /// See [`gamepad_forget`].
    pub fn gamepad_forget(&self, index: u32) {
        gamepad_forget(index);
    }

    /// See [`gamepad_guess`].
    pub fn gamepad_guess(&self, buttons: usize) {
        gamepad_guess(buttons);
    }

    /// See [`gamepad_fold`].
    pub fn gamepad_fold(
        &self,
        standard: bool,
        held: &str,
        stick_x: f32,
        stick_y: f32,
        id: &str,
        dead_zone: u8,
    ) -> u16 {
        gamepad_fold(standard, held, stick_x, stick_y, id, dead_zone)
    }

    /// See [`gamepad_held_words`].
    pub fn gamepad_held_words(
        &self,
        held: &str,
        stick_x: f32,
        stick_y: f32,
        id: &str,
        dead_zone: u8,
    ) -> String {
        gamepad_held_words(held, stick_x, stick_y, id, dead_zone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exported table must be parseable JSON carrying the whole default
    /// layout - a page that gets `{}` falls back to no input at all, silently.
    #[test]
    fn the_exported_table_is_json_and_carries_every_default_binding() {
        let json = pad_bindings_json();
        let v: serde_json::Value = serde_json::from_str(&json).expect("valid JSON object");
        let obj = v.as_object().expect("object");
        let want = legaia_engine_system::input::Mapping::web_default().dom_code_bindings();
        assert_eq!(obj.len(), want.len());
        for (code, bit) in want {
            assert_eq!(obj.get(code).and_then(|b| b.as_u64()), Some(u64::from(bit)));
        }
    }

    /// The page's fold runs the live table: a standard pad by position, a
    /// raw pad through its own half and hat, the stick at the dead zone
    /// asked for, and a press makes the prompts name that pad's buttons.
    #[test]
    fn the_page_fold_is_the_shared_fold() {
        use legaia_engine_system::input::PadButton;
        note_keyboard();
        let cross = PadButton::Cross.mask();
        let fold = |held: &str, x: f32, dz: u8| gamepad_fold(true, held, x, 0.0, "x", dz);
        assert_eq!(fold("Pad0", 0.0, 50), cross);
        assert_eq!(fold("", 0.3, 50), 0, "inside the dead zone");
        assert_eq!(fold("", 0.3, 20), PadButton::Right.mask());
        // A numbered pad: its own table by its button count, the d-pad off
        // its hat.
        let id = "054c-0268-PLAYSTATION(R)3";
        let read = |buttons: &[f32], axes: &[f32]| gamepad_read(0, false, id, "", buttons, axes);
        assert_eq!(read(&[0.0; 12], &[0.0; 6]), "");
        let held = read(&[0.0, 1.0], &[0.0, 0.0, 0.0, 0.0, 0.0, -1.0]);
        assert_eq!(held, "Raw1,Pad12");
        assert_eq!(
            gamepad_held_words(&held, -1.0, 0.0, id, 50),
            "Btn 2, D-Up, Stick left"
        );
        let up = PadButton::Up.mask();
        for (buttons, button) in [(12, PadButton::Cross), (11, PadButton::Circle)] {
            gamepad_guess(buttons);
            let word = gamepad_fold(false, &held, 0.0, 0.0, id, 50);
            assert_eq!(word, button.mask() | up, "{buttons} buttons");
        }
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(&pad_rebind_rows_json(false, id)).unwrap();
        assert_eq!(rows[0]["pad"], "Btn 1", "Cross, as numbered on this pad");
        gamepad_forget(0);
        gamepad_guess(0);
        // A pad in its driver's order: the game's own names.
        assert_eq!(prompt_label("Circle").as_deref(), Some("Circle"));
        // An Xbox 360 identity is anybody's; a known pad is not; the
        // player's choice wins over both.
        use legaia_engine_system::pad_identity::ButtonPictures;
        let press = |id: &str| {
            gamepad_fold(true, "Pad0", 0.0, 0.0, id, 50);
            prompt_label("Triangle").unwrap()
        };
        let generic = "Xbox 360 Controller (XInput STANDARD GAMEPAD)";
        let series = "Xbox Series X Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b12)";
        assert_eq!(press(generic), "Triangle");
        assert_eq!(press(series), "Y");
        set_button_pictures(ButtonPictures::Xbox, false);
        assert_eq!(press(generic), "Y");
        assert_eq!(pad_button_cell("Triangle"), 8 + 3, "drawn as a Y");
        assert_eq!(pad_button_cell_rgba(11).len(), 16 * 16 * 4);
        set_button_pictures(ButtonPictures::PlayStation, true);
        assert_eq!(press(series), "Triangle");
        assert_eq!(pad_button_cell("Triangle"), 3, "retail mode: the disc's");
        assert!(pad_button_cell_rgba(3).is_empty());
        set_button_pictures(ButtonPictures::Automatic, false);
        note_keyboard();
        assert_eq!(prompt_label("Cross").as_deref(), Some("Z"));
    }

    /// The stored table carries the controller half, so a page reload keeps
    /// a controller rebind (`legaia.bindings`).
    #[test]
    fn the_stored_json_carries_the_controller_table() {
        use legaia_engine_system::gamepad::ButtonSpace;
        use legaia_engine_system::input::PadButton;
        let mut m = Mapping::web_default();
        m.gamepad.bind(ButtonSpace::Raw, 4, PadButton::Start);
        let json = serde_json::to_string(&m).unwrap();
        let back: Mapping = serde_json::from_str(&json).unwrap();
        assert_eq!(back.gamepad, m.gamepad);
        let old: Mapping = serde_json::from_str(r#"{"bindings":{"KeyZ":"Cross"}}"#).unwrap();
        assert_eq!(old.gamepad, Default::default());
    }

    #[test]
    fn the_button_table_names_all_sixteen_pad_bits() {
        let v: serde_json::Value = serde_json::from_str(&pad_buttons_json()).unwrap();
        let obj = v.as_object().unwrap();
        assert_eq!(obj.len(), 16);
        assert_eq!(obj.get("Cross").and_then(|b| b.as_u64()), Some(0x4000));
        assert_eq!(obj.get("Square").and_then(|b| b.as_u64()), Some(0x8000));
        assert_eq!(obj.get("Select").and_then(|b| b.as_u64()), Some(0x0001));
    }
}

#[cfg(test)]
mod page_rebind_tests {
    use super::*;

    /// The page's rebind rows bind through the Key Config's swap rule and
    /// land in the live table; a code the game has no name for is refused.
    #[test]
    fn a_page_rebind_lands_in_the_live_table_under_the_swap_rule() {
        pad_bindings_reset();
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(&pad_rebind_rows_json(true, "")).expect("rows");
        assert_eq!(rows.len(), PAGE_REBIND_ROWS);
        assert_eq!(rows[0]["button"], "Cross");
        let was = rows[0]["key"].as_str().unwrap().to_string();
        // V is Square's: Cross takes it and Square gets Cross's old key.
        let line = pad_rebind(0, "KeyV");
        assert_eq!(line, format!("Cross: V (was {was})."));
        use legaia_engine_system::input::PadButton;
        assert_eq!(
            live_mapping().pad_button_for_key("V"),
            Some(PadButton::Cross)
        );
        assert_eq!(
            live_mapping().pad_button_for_key(&was),
            Some(PadButton::Square)
        );
        assert!(pad_rebind(0, "NotAKey").starts_with("That key is one of the page's shortcuts"));
        assert_eq!(pad_rebind(40, "KeyJ"), "No such row.");
        pad_bindings_reset();
    }
}
