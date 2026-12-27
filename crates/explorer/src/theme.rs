//! The Legaia look: egui's light and dark visuals with the palette and
//! spacing the game's own launcher draws in (`legaia_app_theme`), so the
//! two programs in a release folder read as one family.

use eframe::egui::{self, Color32, Stroke};
use legaia_app_theme::{DARK, LIGHT, Palette, Rgb, spacing};

/// A palette colour as egui's.
pub fn c(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.0, rgb.1, rgb.2)
}

/// Install the Legaia visuals for both themes; egui then picks one by the
/// theme preference (`View` menu).
pub fn install(ctx: &egui::Context) {
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        let p = &DARK;
        let v = &mut s.visuals;
        surfaces(v, p);
        v.extreme_bg_color = c(p.ground);
        v.code_bg_color = c(p.raised);
        v.widgets.noninteractive.bg_fill = c(p.card);
    });
    // The light theme keeps egui's own code greys; the surfaces, the text
    // inks, the buttons' states, the accent, the selection and the control
    // edges take the palette, so a button reads as the launcher's in either
    // theme (a pressed one goes blue, not egui's mid grey).
    ctx.style_mut_of(egui::Theme::Light, |s| surfaces(&mut s.visuals, &LIGHT));
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |s| {
            s.spacing.button_padding = spacing::BUTTON_PADDING.into();
            s.spacing.item_spacing = spacing::ITEM_SPACING.into();
            s.text_styles.insert(
                egui::TextStyle::Small,
                egui::FontId::proportional(spacing::SMALL_TEXT),
            );
        });
    }
}

/// The roles both themes take from the palette.
fn surfaces(v: &mut egui::Visuals, p: &Palette) {
    v.panel_fill = c(p.band);
    v.window_fill = c(p.card);
    v.faint_bg_color = c(p.stripe);
    v.hyperlink_color = c(p.accent);
    v.selection.bg_fill = c(p.selection);
    v.selection.stroke = Stroke::new(1.0_f32, c(p.selection_stroke));
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, c(p.hover_stroke));
    // A control at rest gets an edge. Without one, a check box is a square
    // 1.1:1 (light) or 1.3:1 (dark) against the panel - an unticked box all
    // but disappears - and a text field is a borderless strip.
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c(p.outline));
    // egui draws the control with keyboard focus (a controller's too: its
    // buttons arrive as keys) in the `active` style, the one a held button
    // takes. Its fill is the pressed blue, which beside a selected tab or
    // row (blue as well) made the focus read as a second selection, and on
    // the selected row itself showed nothing at all: a ring in a hue no
    // fill uses tells the two apart.
    v.widgets.active.bg_stroke = Stroke::new(FOCUS_RING_WIDTH, c(p.focus));
    // egui's own error red is pure #FF0000 in both themes: 3.9:1 on the
    // light panel, and harsher than every other colour on the dark one.
    v.error_fg_color = c(p.error);
    // Weak text (the start page's drop hint and no-game-data line, the
    // model view's orbit hint) is the palette's hint ink. egui's own is the
    // body grey at 60% alpha: 2.7:1 on the dark panel and 2.8:1 on the
    // light one, under the WCAG AA 4.5:1 the palette holds its hints to.
    v.weak_text_color = Some(c(p.ink_faint));
    v.widgets.inactive.weak_bg_fill = c(p.raised);
    v.widgets.inactive.bg_fill = c(p.raised);
    v.widgets.hovered.weak_bg_fill = c(p.hover);
    v.widgets.hovered.bg_fill = c(p.hover);
    v.widgets.active.weak_bg_fill = c(p.pressed);
    v.widgets.active.bg_fill = c(p.pressed);
    v.widgets.open.weak_bg_fill = c(p.open);
    v.warn_fg_color = c(p.warn);
    // The text inks are the launcher's: a label in the secondary ink (the
    // launcher's help box), a button's label and strong text in the body
    // ink (the launcher's buttons and disc name). egui's own are neutral
    // greys, so beside the launcher's blue-grey inks Explorer read as
    // another program's.
    v.widgets.noninteractive.fg_stroke.color = c(p.ink_dim);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.fg_stroke.color = c(p.ink);
    }
    // Separators and window edges in the palette's rule, as the launcher's.
    v.widgets.noninteractive.bg_stroke.color = c(p.rule);
    v.window_stroke.color = c(p.rule);
    v.disabled_alpha = disabled_alpha(p);
}

/// How far egui fades a disabled control (a tab with nothing to show, *Play*
/// with no disc): far enough that its label lands near the hint ink, where
/// a faint launcher row's does, and no further, so it still reads. egui's
/// 0.5 does that on the dark band; on the light one it left the label at
/// 3.3:1.
fn disabled_alpha(p: &Palette) -> f32 {
    if p.ground == DARK.ground { 0.5 } else { 0.62 }
}

/// The focus ring's width in points: wider than a resting control's 1 pt
/// edge, so the ring reads at a glance across the room from a controller.
pub const FOCUS_RING_WIDTH: f32 = 2.0;

/// Give a menu's controls their resting edge back. egui's menu style strips
/// every widget's edge so a menu item is a borderless row, and takes a radio
/// button's ring and a slider handle's edge with it: an unpicked radio is
/// then the raised fill alone, 1.2:1 on the light menu, and the choices that
/// are not the current one all but vanish. Call it in a scope around the
/// radios or the slider, not around the menu's buttons.
pub fn menu_control_edges(ui: &mut egui::Ui) {
    let p = palette(ui);
    let w = &mut ui.visuals_mut().widgets;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, c(p.outline));
    w.hovered.bg_stroke = Stroke::new(1.0_f32, c(p.hover_stroke));
    w.active.bg_stroke = Stroke::new(FOCUS_RING_WIDTH, c(p.focus));
}

/// The palette for the current visuals.
pub fn palette(ui: &egui::Ui) -> &'static Palette {
    legaia_app_theme::palette(ui.visuals().dark_mode)
}

/// The accent for the current visuals.
pub fn accent(ui: &egui::Ui) -> Color32 {
    c(palette(ui).accent)
}

/// A primary (filled blue) button, for the one action a screen is about.
pub fn primary_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(text.into())
            .color(c(DARK.on_accent))
            .strong(),
    )
    .fill(c(DARK.accent_fill))
}

/// The tint for a warning line.
pub fn warn(ui: &egui::Ui) -> Color32 {
    c(palette(ui).warn)
}

/// The tint for a success line.
pub fn good(ui: &egui::Ui) -> Color32 {
    c(palette(ui).good)
}

/// `path` on one line in the monospace font, whole on hover. A path too long
/// for the room loses its middle, not its end: the end is the file's or the
/// folder's own name.
pub fn path_label(ui: &mut egui::Ui, path: &str) -> egui::Response {
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let glyph = ui.ctx().fonts_mut(|f| f.glyph_width(&font, '0'));
    let room = (ui.available_width() / glyph.max(1.0)).floor() as usize;
    ui.add(
        egui::Label::new(egui::RichText::new(cut_middle(path, room)).monospace())
            .truncate()
            .show_tooltip_when_elided(false),
    )
    .on_hover_text(path)
}

/// `text` in at most `room` characters: its first quarter, an ellipsis and as
/// much of its end as fits.
fn cut_middle(text: &str, room: usize) -> String {
    let n = text.chars().count();
    if n <= room {
        return text.to_string();
    }
    let keep = room.saturating_sub(3);
    let head = keep / 4;
    let mut out: String = text.chars().take(head).collect();
    out.push_str("...");
    out.extend(text.chars().skip(n - (keep - head)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A button's states are the palette's in both themes, as the
    /// launcher draws its buttons, and its text holds AA on each.
    #[test]
    fn buttons_take_the_palette_in_both_themes() {
        let ctx = egui::Context::default();
        install(&ctx);
        for (theme, p) in [(egui::Theme::Dark, &DARK), (egui::Theme::Light, &LIGHT)] {
            let w = ctx.style_of(theme).visuals.widgets.clone();
            for (what, fill, want) in [
                ("rest", w.inactive.weak_bg_fill, p.raised),
                ("hover", w.hovered.weak_bg_fill, p.hover),
                ("pressed", w.active.weak_bg_fill, p.pressed),
            ] {
                let got = Rgb(fill.r(), fill.g(), fill.b());
                assert_eq!(got, want, "{theme:?}: a button at {what}");
                let text = w.inactive.fg_stroke.color;
                let text = Rgb(text.r(), text.g(), text.b());
                assert!(
                    text.contrast(got) >= 4.5,
                    "{theme:?}: button text at {what} is {:.2}:1",
                    text.contrast(got)
                );
            }
        }
    }

    /// The focused control carries the palette's focus ring, which is not
    /// the selection's blue: a focused tab beside the selected one, or the
    /// focused row that is also the selected one, shows where focus is.
    #[test]
    fn keyboard_focus_rings_in_a_hue_apart_from_the_selection() {
        let ctx = egui::Context::default();
        install(&ctx);
        for (theme, p) in [(egui::Theme::Dark, &DARK), (egui::Theme::Light, &LIGHT)] {
            let v = ctx.style_of(theme).visuals.clone();
            let ring = v.widgets.active.bg_stroke;
            assert_eq!(Rgb(ring.color.r(), ring.color.g(), ring.color.b()), p.focus);
            assert!(ring.width > v.widgets.inactive.bg_stroke.width, "{theme:?}");
            assert_ne!(ring.color, v.selection.stroke.color, "{theme:?}");
            assert_ne!(ring.color, v.selection.bg_fill, "{theme:?}");
        }
    }

    /// Weak text reads on every surface Explorer draws it over, in both
    /// themes: WCAG AA (4.5:1), the floor `legaia_app_theme` holds its hint
    /// ink to, which egui's own alpha-faded grey missed.
    #[test]
    fn weak_text_meets_the_hint_floor_in_both_themes() {
        let ctx = egui::Context::default();
        install(&ctx);
        for (theme, p) in [(egui::Theme::Dark, &DARK), (egui::Theme::Light, &LIGHT)] {
            let v = ctx.style_of(theme).visuals.clone();
            let weak = v.weak_text_color();
            let weak = Rgb(weak.r(), weak.g(), weak.b());
            assert_eq!(weak, p.ink_faint, "{theme:?}: weak text is the hint ink");
            for (what, surface) in [("panel", v.panel_fill), ("window", v.window_fill)] {
                let s = Rgb(surface.r(), surface.g(), surface.b());
                assert!(
                    weak.contrast(s) >= 4.5,
                    "{theme:?}: weak text on the {what} is {:.2}:1",
                    weak.contrast(s)
                );
            }
        }
    }

    /// `top` at `alpha` over `under`, blended in sRGB as egui does.
    fn over(top: Rgb, under: Rgb, alpha: f32) -> Rgb {
        let mix = |t: u8, u: u8| (t as f32 * alpha + u as f32 * (1.0 - alpha)).round() as u8;
        Rgb(
            mix(top.0, under.0),
            mix(top.1, under.1),
            mix(top.2, under.2),
        )
    }

    /// Labels, button text and separators take the launcher's inks in both
    /// themes, and a disabled button's faded label still holds the hint
    /// floor on the panel, as a faint launcher row does.
    #[test]
    fn text_takes_the_palette_inks_in_both_themes() {
        let ctx = egui::Context::default();
        install(&ctx);
        let rgb = |c: Color32| Rgb(c.r(), c.g(), c.b());
        for (theme, p) in [(egui::Theme::Dark, &DARK), (egui::Theme::Light, &LIGHT)] {
            let v = ctx.style_of(theme).visuals.clone();
            assert_eq!(rgb(v.widgets.noninteractive.fg_stroke.color), p.ink_dim);
            assert_eq!(rgb(v.widgets.inactive.fg_stroke.color), p.ink);
            assert_eq!(rgb(v.strong_text_color()), p.ink);
            assert_eq!(rgb(v.widgets.noninteractive.bg_stroke.color), p.rule);
            let faded = over(p.ink, p.band, v.disabled_alpha());
            let r = faded.contrast(p.band);
            assert!(r >= 4.5, "{theme:?}: a disabled label is {r:.2}:1");
            // ... and still reads as off beside an enabled one.
            assert!(p.ink.contrast(p.band) > r * 1.5, "{theme:?}");
        }
    }

    /// A radio button or a slider inside a menu keeps an edge that reads
    /// against the menu's surface in both themes (egui's menu style drops
    /// it, leaving the raised fill alone).
    #[test]
    fn a_menus_controls_keep_a_readable_edge_in_both_themes() {
        let ctx = egui::Context::default();
        install(&ctx);
        let rgb = |c: Color32| Rgb(c.r(), c.g(), c.b());
        for (theme, p) in [(egui::Theme::Dark, &DARK), (egui::Theme::Light, &LIGHT)] {
            ctx.set_theme(theme);
            let _ = ctx.run_ui(Default::default(), |ui| {
                egui::containers::menu::menu_style(ui.style_mut());
                assert_eq!(
                    ui.visuals().widgets.inactive.bg_stroke,
                    Stroke::NONE,
                    "the menu style no longer strips the edge: drop the helper"
                );
                menu_control_edges(ui);
                let w = &ui.visuals().widgets;
                assert_eq!(rgb(w.inactive.bg_stroke.color), p.outline, "{theme:?}");
                assert_eq!(rgb(w.active.bg_stroke.color), p.focus, "{theme:?}");
                let r = p.outline.contrast(p.card);
                assert!(
                    r >= 3.0,
                    "{theme:?}: a control's edge on a menu is {r:.2}:1"
                );
            });
        }
    }

    /// Hint lines (`.small()`) are set at the shared smallest size in both
    /// themes, not egui's 9 pt fine print.
    #[test]
    fn small_text_is_the_shared_hint_size() {
        let ctx = egui::Context::default();
        install(&ctx);
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let style = ctx.style_of(theme);
            let small = egui::TextStyle::Small.resolve(&style);
            assert_eq!(small.size, spacing::SMALL_TEXT, "{theme:?}");
            let body = egui::TextStyle::Body.resolve(&style);
            assert!(small.size < body.size, "{theme:?}");
        }
    }

    #[test]
    fn a_long_path_keeps_its_end() {
        let p = "/home/player/Downloads/Legend of Legaia (USA)/Legend of Legaia (USA).bin";
        assert_eq!(cut_middle(p, 200), p);
        let cut = cut_middle(p, 40);
        assert_eq!(cut.chars().count(), 40);
        assert!(cut.starts_with("/home"), "{cut}");
        assert!(cut.ends_with("Legend of Legaia (USA).bin"), "{cut}");
        assert!(cut_middle(p, 0).len() <= 3);
    }
}
