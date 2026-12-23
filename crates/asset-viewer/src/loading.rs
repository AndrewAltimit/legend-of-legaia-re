//! The wait for the scene demos' pipelines: a driver that builds one at a
//! time takes many seconds over the first set on a machine that has not
//! drawn it yet, and a draw that asked for one would hold the window frozen
//! meanwhile.

use legaia_engine_render::window::EngineWindow;
use legaia_engine_render::{
    PipelineTier, RenderTarget, Scene, TextOverlay, UploadedFontAtlas, UploadedVram,
};
use legaia_engine_ui::text_draws_for;
use legaia_font::Font;

/// What the loading frame writes with; a view with no font says it in the
/// window's title alone.
pub(crate) type Text<'a> = Option<(&'a Font, &'a UploadedFontAtlas, &'a UploadedVram)>;

/// Show how far the build is, on the window and in its title, and return
/// whether it is still running: the caller draws its scene once it is not.
pub(crate) fn waiting(win: &EngineWindow, title: &str, text: Text<'_>) -> bool {
    let (Some(r), Some(window)) = (win.renderer.as_ref(), win.window.as_ref()) else {
        return false;
    };
    let (built, total) = r.pipelines_built_for(PipelineTier::Scene);
    if built >= total {
        if window.title() != title {
            window.set_title(title);
        }
        return false;
    }
    let line = format!("Preparing graphics: {}%", built * 100 / total.max(1));
    window.set_title(&format!("{title} - {line}"));
    // The text pipelines are the first ones built.
    let (ui_built, ui_total) = r.pipelines_built_for(PipelineTier::Ui);
    if let Some((font, atlas, vram)) = text.filter(|_| ui_built >= ui_total) {
        let mut draws = text_draws_for(&font.layout_ascii(&line), (8, 8), [1.0; 4]);
        draws.extend(text_draws_for(
            &font.layout_ascii("Only the first start with a graphics driver takes this long."),
            (8, 26),
            [0.7, 0.85, 1.0, 1.0],
        ));
        draws.extend(text_draws_for(
            &font.layout_ascii("Esc: quit"),
            (8, 44),
            [0.7, 0.85, 1.0, 1.0],
        ));
        let draws = crate::text::enlarge(draws, crate::text::scale(r.surface_size()));
        let overlay = TextOverlay {
            atlas,
            draws: &draws,
            blend: &[],
        };
        let scene = Scene {
            vram,
            draws: &[],
            color_draws: &[],
            overlay_lines: None,
            overlay_sprites: None,
            overlay_sprites_2: None,
            overlay_text: Some(&overlay),
            overlay_chrome: None,
            clear_color: None,
        };
        if let Err(e) = r.render(RenderTarget::Scene(&scene)) {
            log::error!("render error: {e:#}");
        }
    }
    // The build has the processor: a few frames a second say enough.
    std::thread::sleep(std::time::Duration::from_millis(50));
    window.request_redraw();
    true
}
