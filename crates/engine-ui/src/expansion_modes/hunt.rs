//! The prop hunt screen: a top-down arena with the props, the hunters and
//! (for a hider, or once found) the hiders, plus the round panel. A
//! functional view; prop hunt moves into real scenes later.
//!
//! While the hiders hide, a hunting player sees an empty room: who walked
//! where is what the hunt is about. A taunt rings on the map for everyone, and
//! the prop a hunter's next check would touch is marked.
//!
//! A hidden hider draws exactly like a decoy of its prop while the player
//! hunts - telling them apart is the game.

use legaia_engine_modes::active::ActiveMode;
use legaia_engine_modes::prop_hunt::{HuntPhase, HuntView, INSPECT_REACH, Role, TAUNT_COOLDOWN};

use super::{Align, Canvas, Fit, STAGE_W, footer, fx, ink, name_wordings, pen, seat_color};

const VIEW: (i32, i32, i32, i32) = (6, 20, 224, 200);
const PANEL_X: i32 = 236;

/// How long a taunt rings on the map, frames.
const TAUNT_RING_FRAMES: u32 = 90;

fn pen_rgba(p: [f32; 4]) -> [u8; 4] {
    p.map(|c| (c * 255.0) as u8)
}

/// The least half size a prop draws at, stage pixels: a real one is smaller
/// than its picture on a wide arena.
const PROP_HALF: i32 = 5;

/// A prop's picture, one letter a pixel: `#` outline, `a` body, `b` light,
/// `c` dark, `f` flame.
type Picture = [&'static str; 10];

const BARREL: Picture = [
    "..######..",
    ".#baaaac#.",
    "#cccccccc#",
    "#baaaaaac#",
    "#baaaaaac#",
    "#baaaaaac#",
    "#baaaaaac#",
    "#cccccccc#",
    ".#baaaac#.",
    "..######..",
];
const CRATE: Picture = [
    "##########",
    "#bbbbbbbb#",
    "#bcaaaacb#",
    "#bacaacab#",
    "#baaccaab#",
    "#baaccaab#",
    "#bacaacab#",
    "#bcaaaacb#",
    "#bbbbbbbb#",
    "##########",
];
const SACK: Picture = [
    "...#..#...",
    "...####...",
    "....cc....",
    "...#aa#...",
    "..#baaa#..",
    ".#baaaac#.",
    "#baaaaaac#",
    "#baaaaaac#",
    "#aaaaaacc#",
    ".########.",
];
const URN: Picture = [
    "..######..",
    "..#bbac#..",
    "...#ac#...",
    "..#baac#..",
    ".#bbaaac#.",
    "#.#baac#.#",
    ".#cbaacc#.",
    "..#baac#..",
    "...#aa#...",
    "..######..",
];
const CHEST: Picture = [
    "..........",
    ".########.",
    "#bbbbbbbb#",
    "#aaaaaaaa#",
    "#cccffccc#",
    "###cffc###",
    "#aaaccaaa#",
    "#aaaaaaaa#",
    "#cccccccc#",
    "##########",
];
const BRAZIER: Picture = [
    "....f.....",
    "...ff.f...",
    "..fffff...",
    "..ffffff..",
    "#aaaaaaac#",
    ".#aaaaac#.",
    "..#accc#..",
    "...#ac#...",
    "..#a..c#..",
    ".##....##.",
];

/// A prop's picture and its body, light and dark colours: by its id's name,
/// else by its place in the arena's list.
fn picture(id: &str, prop: usize) -> (&'static Picture, [[u8; 4]; 3]) {
    const ALL: [(&str, &Picture, [[u8; 4]; 3]); 6] = [
        (
            "barrel",
            &BARREL,
            [[156, 104, 54, 255], [196, 144, 84, 255], [84, 60, 44, 255]],
        ),
        (
            "crate",
            &CRATE,
            [
                [186, 150, 92, 255],
                [220, 186, 124, 255],
                [118, 88, 50, 255],
            ],
        ),
        (
            "sack",
            &SACK,
            [
                [206, 194, 160, 255],
                [232, 224, 196, 255],
                [146, 128, 92, 255],
            ],
        ),
        (
            "urn",
            &URN,
            [
                [96, 136, 158, 255],
                [156, 192, 206, 255],
                [54, 84, 108, 255],
            ],
        ),
        (
            "chest",
            &CHEST,
            [[150, 72, 48, 255], [194, 108, 72, 255], [92, 42, 32, 255]],
        ),
        (
            "brazier",
            &BRAZIER,
            [
                [134, 134, 142, 255],
                [186, 186, 194, 255],
                [82, 82, 92, 255],
            ],
        ),
    ];
    let named = ALL.iter().find(|(name, ..)| id.contains(name));
    let &(_, picture, colors) = named.unwrap_or(&ALL[prop % ALL.len()]);
    (picture, colors)
}

/// Draw a prop's picture with its middle on `(x, y)`.
fn draw_prop(c: &mut Canvas, id: &str, prop: usize, x: i32, y: i32) {
    let (rows, [body, light, dark]) = picture(id, prop);
    for (dy, row) in rows.iter().enumerate() {
        let row = row.as_bytes();
        let mut from = 0;
        for run in row.chunk_by(|a, b| a == b) {
            let ink = match run[0] {
                b'#' => Some([24, 18, 14, 255]),
                b'a' => Some(body),
                b'b' => Some(light),
                b'c' => Some(dark),
                b'f' => Some([250, 170, 60, 255]),
                _ => None,
            };
            if let Some(ink) = ink {
                let (left, top) = (x - PROP_HALF + from, y - PROP_HALF + dy as i32);
                c.rect(left, top, run.len() as i32, 1, ink);
            }
            from += run.len() as i32;
        }
    }
}

/// A hunter: a small figure with a lantern, grey once out.
fn draw_hunter(c: &mut Canvas, x: i32, y: i32, color: [u8; 4], out: bool) {
    let coat = if out { [90, 90, 90, 255] } else { color };
    let lamp = if out {
        [70, 70, 70, 255]
    } else {
        [255, 226, 120, 255]
    };
    const EDGE: [u8; 4] = [16, 12, 10, 255];
    c.rect(x - 3, y - 7, 7, 14, EDGE);
    c.rect(x - 4, y - 1, 9, 7, EDGE);
    c.rect(x - 2, y - 6, 5, 4, [226, 178, 138, 255]);
    c.rect(x - 2, y - 6, 5, 1, [96, 62, 40, 255]);
    c.rect(x - 3, y - 1, 7, 5, coat);
    c.rect(x - 2, y + 4, 2, 2, coat);
    c.rect(x + 1, y + 4, 2, 2, coat);
    c.rect(x + 4, y, 3, 4, lamp);
}

pub(super) fn draw(c: &mut Canvas, mode: &ActiveMode, v: &HuntView, log: &[String]) {
    let Some(arena) = mode.hunt_arena() else {
        return;
    };
    let radii = mode.hunt_prop_radii();
    let b = arena.bounds;
    let fit = Fit::new((fx(b.x0), fx(b.y0)), (fx(b.x1), fx(b.y1)), VIEW);
    c.rect(VIEW.0, VIEW.1, VIEW.2, VIEW.3, ink::BACKDROP);
    let (x0, y0) = fit.at_i(fx(b.x0), fx(b.y0));
    let (x1, y1) = fit.at_i(fx(b.x1), fx(b.y1));
    c.rect(x0, y0, x1 - x0, y1 - y0, [64, 56, 44, 255]);
    // Flagstones, so a walk reads as one.
    for (row, y) in (y0..y1).step_by(16).enumerate() {
        c.rect(x0, y, x1 - x0, 1, [54, 47, 37, 255]);
        for x in (x0 + (row as i32 % 2) * 12..x1).step_by(24) {
            c.rect(x, y, 1, 16.min(y1 - y), [54, 47, 37, 255]);
        }
    }
    c.outline(
        x0 - 1,
        y0 - 1,
        x1 - x0 + 2,
        y1 - y0 + 2,
        [120, 106, 84, 255],
    );
    for bl in &arena.blockers {
        let (a0, b0) = fit.at_i(fx(bl.x0), fx(bl.y0));
        let (a1, b1) = fit.at_i(fx(bl.x1), fx(bl.y1));
        c.panel(
            a0,
            b0,
            a1 - a0,
            b1 - b0,
            [104, 96, 84, 255],
            [140, 130, 112, 255],
        );
        c.rect(a0, b1, a1 - a0, 3, [38, 32, 26, 255]);
    }
    let prop_box = |c: &mut Canvas, prop: usize, x: f32, y: f32| {
        let (xi, yi) = fit.at_i(x, y);
        let id = v.prop_ids.get(prop).map_or("", String::as_str);
        draw_prop(c, id, prop, xi, yi);
    };
    let mine = mode.local_seat;
    let me = v.avatars.get(mine);
    let i_hunt = me.is_some_and(|a| a.role == Role::Hunter);
    let blind = i_hunt
        && !mode.watching
        && matches!(v.phase, HuntPhase::Choose { .. } | HuntPhase::Hide { .. });
    if !blind {
        for d in &v.decoys {
            prop_box(c, d.prop, fx(d.pos.x), fx(d.pos.y));
        }
    }
    for (seat, a) in v.avatars.iter().enumerate() {
        if blind && a.role == Role::Hider {
            continue;
        }
        let (x, y) = (fx(a.pos.x), fx(a.pos.y));
        let (xi, yi) = fit.at_i(x, y);
        match a.role {
            Role::Hunter => {
                draw_hunter(c, xi, yi, seat_color(seat), a.out);
            }
            Role::Hider => {
                let in_hunt = matches!(v.phase, HuntPhase::Hide { .. } | HuntPhase::Hunt { .. });
                if a.out {
                    c.dot(xi, yi, 2, [90, 90, 90, 255]);
                } else if in_hunt {
                    prop_box(c, a.prop, x, y);
                }
                // The player sees its own hider, and every hider while
                // the player is one too; a hunting player sees only props.
                if !a.out && (seat == mine || !i_hunt) {
                    c.dot(xi, yi - PROP_HALF - 3, 2, [16, 12, 10, 255]);
                    c.dot(xi, yi - PROP_HALF - 3, 1, seat_color(seat));
                }
            }
        }
        if seat == mine && !a.out {
            let r = 9;
            c.outline(xi - r, yi - r, 2 * r + 1, 2 * r + 1, ink::HIGHLIGHT);
        }
    }

    if matches!(v.phase, HuntPhase::Hunt { .. }) {
        // Where a taunt was just heard.
        for a in v.avatars.iter().filter(|a| a.role == Role::Hider && !a.out) {
            let age = TAUNT_COOLDOWN.saturating_sub(a.taunt_cooldown);
            if a.taunt_cooldown > 0 && age < TAUNT_RING_FRAMES {
                let (x, y) = fit.at_i(fx(a.pos.x), fx(a.pos.y));
                let r = 6 + (age / 6 % 10) as i32;
                c.outline(x - r, y - r, 2 * r + 1, 2 * r + 1, [255, 120, 90, 255]);
            }
        }
        // The prop a hunter's check would touch.
        if let Some(me) = me.filter(|a| i_hunt && !a.out) {
            let hiders = v
                .avatars
                .iter()
                .filter(|a| a.role == Role::Hider && !a.out)
                .map(|a| (a.prop, a.pos));
            let near = (v.decoys.iter().map(|d| (d.prop, d.pos)))
                .chain(hiders)
                .filter_map(|(prop, pos)| {
                    let r = radii.get(prop).copied().unwrap_or(12) as f32;
                    let d = (fx(pos.x) - fx(me.pos.x)).hypot(fx(pos.y) - fx(me.pos.y));
                    (d <= r + INSPECT_REACH as f32).then_some((d, r, pos))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, r, pos)) = near {
                let (x, y) = fit.at_i(fx(pos.x), fx(pos.y));
                let r = ((r * fit.scale()).round() as i32).max(PROP_HALF) + 2;
                c.outline(x - r, y - r, 2 * r, 2 * r, pen_rgba(pen::GREEN));
            }
        }
    }
    if blind {
        let (x, y) = (VIEW.0 + VIEW.2 / 2, VIEW.1 + 30);
        c.text_centre("The hiders are hiding.", x, y, pen::GOLD);
        c.text_centre("You hunt when the count is out.", x, y + 14, pen::WHITE);
    }

    if matches!(v.phase, HuntPhase::Choose { .. })
        && let Some(me) = me.filter(|a| a.role == Role::Hider && !a.confirmed)
    {
        // The shapes to choose from, the cursor's one framed and named.
        const PITCH: i32 = 24;
        let n = v.prop_ids.len() as i32;
        let w = (n * PITCH + 12).max(120);
        let mid = VIEW.0 + VIEW.2 / 2;
        let top = VIEW.1 + VIEW.3 / 2 - 28;
        c.panel(mid - w / 2, top, w, 56, ink::PANEL, ink::PANEL_EDGE);
        c.text_centre("Hide as", mid, top + 3, pen::DIM);
        for (i, id) in v.prop_ids.iter().enumerate() {
            let x = mid - (n - 1) * PITCH / 2 + i as i32 * PITCH;
            if i == me.prop {
                c.rect(x - 9, top + 18, 18, 18, ink::SELECT);
                c.outline(x - 9, top + 18, 18, 18, ink::HIGHLIGHT);
            }
            draw_prop(c, id, i, x, top + 27);
        }
        if let Some(id) = v.prop_ids.get(me.prop) {
            c.text_centre(id.clone(), mid, top + 38, pen::GOLD);
        }
    }

    // The panel.
    let (px, pw) = (PANEL_X, STAGE_W - PANEL_X - 4);
    c.panel(px, 20, pw, 200, ink::PANEL, ink::PANEL_EDGE);
    let (label, timer) = match v.phase {
        HuntPhase::Choose { timer } => ("Choose", timer),
        HuntPhase::Hide { timer } => ("Hide", timer),
        HuntPhase::Hunt { timer } => ("Hunt", timer),
        HuntPhase::RoundOver { timer, .. } => ("Round over", timer),
        HuntPhase::Finished => ("Finished", 0),
    };
    c.text(format!("Round {}", v.round + 1), px + 4, 21, pen::GOLD);
    c.text(label, px + 4, 35, pen::WHITE);
    c.text(format!("{}s", timer / 60), px + pw - 4 - 24, 35, pen::DIM);
    if let Some(me) = me {
        let role = if me.role == Role::Hunter {
            format!("Hunter {}", me.health)
        } else {
            let prop = v.prop_ids.get(me.prop).map_or("?", String::as_str);
            format!("Hider: {prop}")
        };
        c.text(role, px + 4, 49, pen::GOLD);
    }
    c.text("Score", px + 4, 69, pen::DIM);
    for (seat, a) in v.avatars.iter().enumerate().take(8) {
        let y = 83 + seat as i32 * 14;
        let ink = if a.out { pen::DIM } else { pen::WHITE };
        c.dot(px + 7, y + 7, 2, seat_color(seat));
        let name = name_wordings("", &mode.seat_name(seat));
        c.text_in(name, px + 12, y, pw - 36, ink, Align::Left);
        c.text_right(a.score.to_string(), px + pw - 4, y, ink);
    }
    if let Some(last) = log.last() {
        c.text_centre(last.clone(), VIEW.0 + VIEW.2 / 2, 22, pen::WHITE);
    }
    footer(
        c,
        match v.phase {
            HuntPhase::Choose { .. } => "Left/Right: prop   Cross: choose",
            _ if me.is_some_and(|a| a.out) => "You are out. The round plays on.",
            _ if blind => "Wait for the hunt to start.",
            _ if i_hunt => "D-pad: move   Cross: inspect",
            _ => "D-pad: move   Triangle: taunt",
        },
    );
}
