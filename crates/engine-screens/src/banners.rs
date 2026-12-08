//! The **banners** over the field: an expansion pack's quest toast, and on a
//! host without the system-UI chrome the level-up summary and the
//! Seru-capture line, both ticked down by `World::tick`.

use crate::{CAPTURE_PEN, LEVEL_UP_PEN, ScreenInputs};
use legaia_engine_ui::{self as ui, TextDraw};

/// The banner rows for one frame, in **stage** pixels.
///
/// A level-up or a capture the fight has already announced in its own
/// windows (`engine-battle-hud`'s `result_windows` and
/// `battle_banner_message`) is not told again in the field. Those windows are
/// framed off the system-UI chrome; without it the loose pens
/// ([`LEVEL_UP_PEN`], [`CAPTURE_PEN`]) draw the two lines here.
pub fn banner_stage_draws(inputs: &ScreenInputs<'_>) -> Vec<TextDraw> {
    let world = inputs.world;
    let font = inputs.font;
    let mut out = Vec::new();
    // An expansion pack's quest toast rides above whatever banner is up
    // (not over the card screen, which owns the frame).
    if let Some(text) = world
        .expansion_toast()
        .filter(|_| !world.card_screen_open() && !world.item_screen_open())
    {
        out.extend(ui::quest_toast_draws_for(font, text));
    }
    if inputs.chrome.is_some() {
        return out;
    }
    if let Some(b) = world.party.current_level_up_banner.as_ref() {
        out.extend(ui::level_up_draws_for(
            font,
            b.char_id,
            b.new_level,
            b.hp_gained,
            b.mp_gained,
            LEVEL_UP_PEN,
        ));
    }
    if let Some(b) = world.party.current_capture_banner.as_ref()
        && let Some(text) = b.current_banner()
    {
        out.extend(ui::capture_banner_draws_for(font, &text, CAPTURE_PEN));
    }
    out
}
