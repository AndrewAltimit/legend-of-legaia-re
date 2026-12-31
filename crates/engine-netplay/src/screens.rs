//! The room screen and the roaming panel off a [`NetPlay`], as
//! `legaia_engine_ui` draw lists both hosts append to their frame: the
//! prims to the screen-prim pass under the text layer, the labels (in
//! stage pixels) to the text layer.

use legaia_engine_core::world::World;
use legaia_engine_ui::TextDraw;
use legaia_engine_ui::expansion_modes::netplay::{
    CHAT_KEYS, NetHuntHud, NetPanel, NetScreen, net_hunt_prims, net_hunt_strings, net_hunt_texts,
    net_panel_prims, net_panel_strings, net_panel_texts, net_screen_prims, net_screen_strings,
    net_screen_texts,
};
use legaia_engine_ui::expansion_modes::netplay::{
    net_reaction_prims, net_reaction_strings, net_reaction_texts,
};
use legaia_engine_ui::expansion_modes::party::{
    PartyCard, party_prims, party_strings, party_texts,
};
use legaia_render_kernels::screen_prim::ScreenPrim;

use crate::room::NetPlay;

/// Chat lines the roaming panel shows.
const PANEL_CHAT: usize = 3;

/// What the controller draws this frame.
enum Overlay {
    Screen,
    Panel,
    Hunt(crate::room::HuntHud),
    /// A party night's card between rounds.
    Party(PartyCard),
    /// A game in play, with whatever floats over it ([`bubbles`]).
    Bubbles,
}

/// The bubbles over a game in play: the quick reactions, then the line naming
/// a player the game waits for.
fn bubbles(net: &NetPlay, world: &World) -> Vec<(String, u32)> {
    let mut v = net.reactions.clone();
    v.extend(net.waiting_line(world).map(|l| (l, 0)));
    v
}

fn overlay(net: &NetPlay) -> Overlay {
    if let Some(h) = net.hunt_hud() {
        Overlay::Hunt(h)
    } else if net.in_mode() {
        Overlay::Bubbles
    } else if net.screen_open || net.draft.is_some() {
        Overlay::Screen
    } else if let Some(card) = net.party_card() {
        Overlay::Party(card)
    } else if net.closed && !net.in_fight {
        Overlay::Screen
    } else {
        Overlay::Panel
    }
}

/// Run `f` over the frame's screen or panel.
#[allow(clippy::too_many_arguments)]
fn with_overlay<R>(
    net: &NetPlay,
    world: &World,
    screen: impl FnOnce(&NetScreen<'_>) -> R,
    panel: impl FnOnce(&NetPanel<'_>) -> R,
    hunt: impl FnOnce(&NetHuntHud<'_>) -> R,
    party: impl FnOnce(&PartyCard) -> R,
    reactions: impl FnOnce(&[(String, u32)]) -> R,
    none: R,
) -> R {
    let title = net.title();
    let players = net.player_rows();
    match overlay(net) {
        Overlay::Party(card) => party(&card),
        Overlay::Bubbles => match bubbles(net, world) {
            b if b.is_empty() => none,
            b => reactions(&b),
        },
        Overlay::Hunt(h) => hunt(&NetHuntHud {
            phase: h.phase,
            seconds: h.seconds,
            round: h.round,
            role: &h.role,
            hint: h.hint,
            hidden: h.hidden,
            last: h.last.as_deref(),
        }),
        Overlay::Screen => {
            let rows = net.menu_rows(world);
            screen(&NetScreen {
                title: &title,
                address: net.address.as_deref(),
                players: &players,
                rows: &rows,
                cursor: net.cursor(),
                chat: &net.chat,
                draft: net.draft.as_deref(),
                draft_keys: CHAT_KEYS,
                notice: net.notice.as_deref(),
            })
        }
        Overlay::Panel => {
            let start = net.chat.len().saturating_sub(PANEL_CHAT);
            panel(&NetPanel {
                title: &title,
                players: &players,
                chat: &net.chat[start..],
                notice: net.notice.as_deref(),
            })
        }
    }
}

/// Whether the room screen itself is up (its menu, not a party card or a
/// game's overlay): the frame whose footer names the menu's keys.
pub fn room_screen_up(net: &NetPlay) -> bool {
    matches!(overlay(net), Overlay::Screen)
}

/// Whether the room screen (or a party card) owns the frame (the host
/// draws nothing of the field's HUD over it).
pub fn screen_owns_frame(net: &NetPlay) -> bool {
    matches!(overlay(net), Overlay::Screen | Overlay::Party(_))
}

/// The overlay's flat prims, in stage pixels.
pub fn net_overlay_prims(net: &NetPlay, world: &World) -> Vec<ScreenPrim> {
    with_overlay(
        net,
        world,
        net_screen_prims,
        net_panel_prims,
        net_hunt_prims,
        |c| {
            let mut v = party_prims(c);
            v.extend(net_reaction_prims(&net.reactions));
            v
        },
        net_reaction_prims,
        Vec::new(),
    )
}

/// The overlay's labels, in stage pixels.
pub fn net_overlay_stage_texts(
    net: &NetPlay,
    world: &World,
    font: &legaia_font::Font,
) -> Vec<TextDraw> {
    with_overlay(
        net,
        world,
        |s| net_screen_texts(font, s),
        |p| net_panel_texts(font, p),
        |h| net_hunt_texts(font, h),
        |c| {
            let mut v = party_texts(font, c);
            v.extend(net_reaction_texts(font, &net.reactions));
            v
        },
        |r| net_reaction_texts(font, r),
        Vec::new(),
    )
}

/// The overlay's labels as strings (tests, a text readout).
pub fn net_overlay_strings(net: &NetPlay, world: &World) -> Vec<String> {
    with_overlay(
        net,
        world,
        net_screen_strings,
        net_panel_strings,
        net_hunt_strings,
        |c| {
            let mut v = party_strings(c);
            v.extend(net_reaction_strings(&net.reactions));
            v
        },
        net_reaction_strings,
        Vec::new(),
    )
}

/// The Multiplayer screen before a room exists ([`crate::connect`]), as the
/// room screen's composition.
fn with_connect<R>(menu: &crate::connect::ConnectMenu, f: impl FnOnce(&NetScreen<'_>) -> R) -> R {
    let rows = menu.menu_rows();
    let hints = menu.hints();
    f(&NetScreen {
        title: "Multiplayer",
        address: None,
        players: &[],
        rows: &rows,
        cursor: menu.cursor(),
        chat: &hints,
        draft: menu.editing.as_ref().map(|(_, v)| v.as_str()),
        draft_keys: menu.typing_keys(),
        notice: menu.notice.as_deref(),
    })
}

/// The Multiplayer screen's flat prims, in stage pixels.
pub fn connect_overlay_prims(menu: &crate::connect::ConnectMenu) -> Vec<ScreenPrim> {
    with_connect(menu, net_screen_prims)
}

/// The Multiplayer screen's labels, in stage pixels.
pub fn connect_overlay_stage_texts(
    menu: &crate::connect::ConnectMenu,
    font: &legaia_font::Font,
) -> Vec<TextDraw> {
    with_connect(menu, |s| net_screen_texts(font, s))
}

/// The Multiplayer screen's labels as strings.
pub fn connect_overlay_strings(menu: &crate::connect::ConnectMenu) -> Vec<String> {
    with_connect(menu, net_screen_strings)
}
