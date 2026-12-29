//! No text of any view leaves the window or the panel it is in, sideways: the
//! real frames, laid out at the sizes, zooms and themes a player can reach.

use super::*;

/// Window sizes in physical pixels: the smallest the window shrinks to, a
/// small laptop, and the two common screens.
const SIZES: [[f32; 2]; 4] = [
    crate::settings::MIN_WINDOW,
    [1024.0, 640.0],
    [1280.0, 720.0],
    [1920.0, 1080.0],
];
/// Text sizes (the UI zoom) the View menu offers, at both ends and between.
const ZOOMS: [f32; 3] = [1.0, 1.25, 2.0];
/// The narrowest window a view is laid out for, in points.
const NARROWEST: f32 = crate::settings::MIN_WINDOW[0];

/// Every text drawn under `shape`: its box and what it says.
fn texts(shape: &egui::Shape, out: &mut Vec<(egui::Rect, String)>) {
    match shape {
        egui::Shape::Text(t) => out.push((t.visual_bounding_rect(), t.galley.text().to_string())),
        egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
        _ => {}
    }
}

/// Lay `app` out in a window of `size` points until it settles, and name
/// every text that is cut off at either side.
fn cut_texts(app: &mut App, size: [f32; 2]) -> Vec<String> {
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
    let mut shapes = Vec::new();
    for i in 0..4 {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(f64::from(i)),
            ..Default::default()
        };
        shapes = ctx.run_ui(input, |ui| app.show(ui)).shapes;
    }
    let mut out = Vec::new();
    for s in &shapes {
        let mut found = Vec::new();
        texts(&s.shape, &mut found);
        let clip = s.clip_rect.intersect(screen);
        for (r, text) in found {
            // Scrolled out of sight above or below is not cut off.
            if r.bottom() < clip.top() || r.top() > clip.bottom() || text.trim().is_empty() {
                continue;
            }
            // A path being typed scrolls inside its own field.
            if text == app.out_text || text == app.path_text {
                continue;
            }
            if r.left() < clip.left() - 1.0 || r.right() > clip.right() + 1.0 {
                out.push(format!("{text:?} {r:?} in {clip:?}"));
            }
        }
    }
    out
}

pub(super) fn app_with(disc: Option<&Path>, settings: &Path) -> App {
    let mut explorer = Explorer::new(Some(settings.to_path_buf()));
    if let Some(d) = disc {
        explorer.open_blocking(d).expect("open the disc");
    }
    // A named screenshot keeps the app off the network.
    let auto = Automation {
        screenshot: Some(settings.with_file_name("never.png")),
        ..Default::default()
    };
    let mut app = App::new(explorer, None, auto);
    app.auto = Automation::default();
    app
}

/// Run `each` over every size and zoom, and fail with everything cut.
fn over_all_windows(mut each: impl FnMut([f32; 2]) -> Vec<String>) {
    let mut bad = Vec::new();
    for size in SIZES {
        for zoom in ZOOMS {
            let points = [size[0] / zoom, size[1] / zoom];
            if points[0] < NARROWEST {
                continue;
            }
            for cut in each(points) {
                bad.push(format!("{}x{} at {zoom}: {cut}", size[0], size[1]));
            }
        }
    }
    bad.dedup();
    assert!(bad.is_empty(), "text cut off:\n{}", bad.join("\n"));
}

#[test]
fn no_text_is_cut_with_no_disc_open() {
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("settings.json");
    over_all_windows(|points| {
        let mut app = app_with(None, &settings);
        let mut bad = Vec::new();
        for mode in Mode::ALL {
            app.mode = mode;
            bad.extend(cut_texts(&mut app, points));
        }
        app.explorer.error = Some(
            "There is no file at /home/player/Downloads/A folder with quite a long name/Legend \
             of Legaia (USA) (Track 1).bin. Check the path, or choose your .bin or .cue from \
             the Open menu."
                .into(),
        );
        bad.extend(cut_texts(&mut app, points));
        app.about_open = true;
        bad.extend(cut_texts(&mut app, points));
        app.about_open = false;
        app.keys_open = true;
        bad.extend(cut_texts(&mut app, points));
        bad
    });
}

#[test]
fn no_text_is_cut_with_a_disc_open() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from) else {
        eprintln!("LEGAIA_DISC_BIN unset: skipped");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("settings.json");
    let mut app = app_with(Some(&disc), &settings);
    over_all_windows(|points| {
        let mut bad = Vec::new();
        for mode in Mode::ALL {
            app.mode = mode;
            bad.extend(cut_texts(&mut app, points));
        }
        bad
    });
    // A place with everything in it, and a fighter's file.
    app.mode = Mode::Browse;
    for index in [4, 865] {
        let lib = app.explorer.library.clone().unwrap();
        let pos = lib.entries.iter().position(|e| e.index == index).unwrap();
        app.explorer.select(pos);
        while app.explorer.is_analyzing() {
            app.explorer.poll();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        over_all_windows(|points| {
            let mut bad = Vec::new();
            for tab in Tab::ALL {
                app.tab = tab;
                bad.extend(cut_texts(&mut app, points));
            }
            bad
        });
    }
}
