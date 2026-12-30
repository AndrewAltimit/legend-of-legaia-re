//! The redraw's submit half: the draw census diagnostic, the per-draw
//! marks staged on the renderer, the screenshot harness (sweep and
//! single-shot capture) and the present.

use super::super::*;

/// What the frame presents: the scene alone, or the scene with the
/// field-to-battle transition's screen primitives composited over it.
///
/// A function rather than an inline expression because the screenshot
/// harness has to capture the *same* target it presents - capturing a bare
/// `Scene` there drops every transition style from the PNGs.
pub(super) fn present_target<'a>(
    scene: &'a RenderScene<'a>,
    prims: &'a [legaia_render_kernels::screen_prim::ScreenPrim],
    under_overlay: &'a [legaia_render_kernels::screen_prim::ScreenPrim],
) -> RenderTarget<'a> {
    if prims.is_empty() && under_overlay.is_empty() {
        RenderTarget::Scene(scene)
    } else {
        RenderTarget::SceneWithScreenPrims {
            scene,
            prims,
            under_overlay,
        }
    }
}

/// The frame's per-draw marks, each by draw index.
pub(super) struct DrawMarks {
    pub clip: Vec<(usize, legaia_engine_render::DrawClip)>,
    pub color_clip: Vec<(usize, legaia_engine_render::DrawClip)>,
    pub nclip: Vec<(usize, u32)>,
    pub color_nclip: Vec<(usize, u32)>,
    pub order: Vec<(usize, u8)>,
    pub color_order: Vec<(usize, u8)>,
}

/// Stage the per-draw object-effect clips, NCLIP and order words on the renderer.
pub(super) fn stage_draw_marks(
    r: &legaia_engine_render::Renderer,
    draws_len: usize,
    color_draws_len: usize,
    marks: DrawMarks,
) {
    let DrawMarks {
        clip: clip_marks,
        color_clip: color_clip_marks,
        nclip: nclip_marks,
        color_nclip: color_nclip_marks,
        order: order_marks,
        color_order: color_order_marks,
    } = marks;
    let mut tex = vec![None; draws_len];
    for (i, c) in clip_marks {
        if let Some(slot) = tex.get_mut(i) {
            *slot = Some(c);
        }
    }
    let mut col = vec![None; color_draws_len];
    for (i, c) in color_clip_marks {
        if let Some(slot) = col.get_mut(i) {
            *slot = Some(c);
        }
    }
    r.set_draw_clips(tex, col);
    let mut nclip = vec![None; draws_len];
    for (i, m) in nclip_marks {
        if let Some(slot) = nclip.get_mut(i) {
            *slot = Some(m);
        }
    }
    r.set_draw_nclip(nclip);
    let mut color_nclip = vec![None; color_draws_len];
    for (i, m) in color_nclip_marks {
        if let Some(slot) = color_nclip.get_mut(i) {
            *slot = Some(m);
        }
    }
    r.set_color_draw_nclip(color_nclip);
    let mut order = vec![0; draws_len];
    for (i, o) in order_marks {
        if let Some(slot) = order.get_mut(i) {
            *slot = o;
        }
    }
    let mut color_order = vec![0; color_draws_len];
    for (i, o) in color_order_marks {
        if let Some(slot) = color_order.get_mut(i) {
            *slot = o;
        }
    }
    r.set_draw_order(order, color_order);
}

/// `LEGAIA_SWEEP_TRACE=1`: beside each `--screenshot-every` PNG, the world's
/// [`host_trace`](legaia_engine_session::host_trace) sample as text, which
/// `scripts/ci/host-pair.mjs` compares with the page's
/// `debug_host_trace_text` at the same tick.
pub(super) fn write_sweep_trace(
    screenshot: Option<&ScreenshotConfig>,
    tick_no: u64,
    sweep_next_tick: u64,
    session: &legaia_engine_session::native::NativeSession,
    menu: &legaia_engine_menu_runtime::menu_runtime::MenuRuntime,
) {
    let Some(sw) = screenshot.and_then(|sc| sc.sweep.as_ref()) else {
        return;
    };
    if tick_no < sweep_next_tick || std::env::var_os("LEGAIA_SWEEP_TRACE").is_none() {
        return;
    }
    let path = sw.dir.join(format!("tick_{tick_no:05}.trace"));
    let text = legaia_engine_session::host_trace::sample_text(session, menu);
    if let Err(e) = std::fs::write(&path, text) {
        eprintln!("sweep trace {}: {e}", path.display());
    }
}

/// `LEGAIA_DIAG_HUD_GLIDE=1`: beside each `--screenshot-every` PNG, the
/// battle command flow's surface step and its glide clock as one line,
/// `tick flow step elapsed total pass_step gate_held` (hex flow byte, `-`
/// for no step): the engine half of a frame-by-frame film of the command
/// HUD against a PCSX-Redux recording of the glide table, which pairs each
/// record's seat off `SUBDRAW_TABLE` on these clocks.
pub(super) fn write_sweep_hud_glide(
    screenshot: Option<&ScreenshotConfig>,
    tick_no: u64,
    sweep_next_tick: u64,
    session: &legaia_engine_session::native::NativeSession,
) {
    let Some(sw) = screenshot.and_then(|sc| sc.sweep.as_ref()) else {
        return;
    };
    if tick_no < sweep_next_tick || std::env::var_os("LEGAIA_DIAG_HUD_GLIDE").is_none() {
        return;
    }
    let b = &session.host.world.battle;
    let (step, elapsed, total) = match (b.surface_step, b.surface_hold_glide.as_ref()) {
        (Some(s), Some(g)) => (format!("{s:#x}"), g.elapsed, g.total),
        (None, Some(g)) => ("-".to_string(), g.elapsed, g.total),
        _ => ("-".to_string(), 0, 0),
    };
    let line = format!(
        "{tick_no} {:#x} {step} {elapsed} {total} {} {}\n",
        b.flow.raw(),
        b.pass_step(),
        u8::from(b.menu_gate_held),
    );
    let path = sw.dir.join(format!("tick_{tick_no:05}.glide"));
    if let Err(e) = std::fs::write(&path, line) {
        eprintln!("hud glide trace {}: {e}", path.display());
    }
}

/// `LEGAIA_DIAG_STAGE_EFFECTS=<dir>`: on each captured frame, how many pixels
/// the stage hides of the battle effects per pixel that retail's link order
/// shows (`Renderer::set_stage_effect_draws`). The frame is drawn with the
/// effects depth-tested against the stage and with them over it by link, one
/// `stage.csv` row a frame, and the two pictures kept where they differ by a
/// five hundredth of the frame.
fn diag_stage_effects<'a>(
    r: &legaia_engine_render::Renderer,
    target: &dyn Fn() -> RenderTarget<'a>,
    tick_no: u64,
) {
    use std::io::Write as _;
    let Some(dir) = std::env::var_os("LEGAIA_DIAG_STAGE_EFFECTS").map(std::path::PathBuf::from)
    else {
        return;
    };
    let staged = r.stage_effect_draws();
    if staged.is_none() {
        return;
    }
    r.set_stage_effect_draws(None);
    let depth = r.capture_rgba_settled(target);
    r.set_stage_effect_draws(staged);
    let link = r.capture_rgba_settled(target);
    let (Ok(depth), Ok(link)) = (depth, link) else {
        eprintln!("stage effects: capture failed at tick {tick_no}");
        return;
    };
    let changed = depth
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(link.rgba.as_chunks::<4>().0)
        .filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 8))
        .count();
    let total = (depth.width * depth.height) as usize;
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("stage.csv"))
    {
        let _ = writeln!(f, "{tick_no},{changed},{total}");
    }
    if changed * 500 > total {
        let _ = write_capture_png(&dir.join(format!("{tick_no:05}-depth.png")), &depth);
        let _ = write_capture_png(&dir.join(format!("{tick_no:05}-link.png")), &link);
    }
}

/// The `--screenshot-every` sweep: capture this frame into the sweep dir
/// when its tick is due, and exit after the last one.
pub(super) fn capture_sweep_frame<'a>(
    r: &legaia_engine_render::Renderer,
    target: &dyn Fn() -> RenderTarget<'a>,
    screenshot: Option<&ScreenshotConfig>,
    tick_no: u64,
    sweep_next_tick: &mut u64,
    view: Option<crate::window::SweepView>,
) {
    // Periodic sweep (`--screenshot-every`): capture a frame every N
    // ticks into the sweep dir (named for the tick), keep running,
    // and exit after the capture at/past `--screenshot-last-tick`.
    // Redraws can drain up to 4 ticks, so the cadence is tracked via
    // `sweep_next_tick` rather than a modulo on the tick counter.
    if let Some(sw) = screenshot.and_then(|sc| sc.sweep.as_ref())
        && tick_no >= *sweep_next_tick
    {
        // The redraw's further views ([`ScreenshotSweep::aspects`]) come after
        // it on the same tick; the last of them moves the cadence on.
        let more = sw.further_views();
        let again = view.is_some_and(|v| v.again);
        let suffix = match view {
            None => String::new(),
            Some(_) if again => "_again".to_string(),
            Some(crate::window::SweepView { look: Some(l), .. }) => format!("_{}", l.label()),
            Some(v) => format!("_{}", v.aspect.label().replace(':', "x")),
        };
        let path = sw.dir.join(format!("tick_{tick_no:05}{suffix}.png"));
        let last_tick = sw.last_tick.filter(|_| !more || again);
        if !more || again {
            *sweep_next_tick = tick_no + sw.every;
        }
        diag_stage_effects(r, target, tick_no);
        match r.capture_rgba_settled(target) {
            Ok(img) => match write_capture_png(&path, &img) {
                Ok(()) => {
                    println!(
                        "[ok] screenshot {} ({}x{}) at tick {}",
                        path.display(),
                        img.width,
                        img.height,
                        tick_no
                    );
                }
                Err(e) => {
                    eprintln!("screenshot write failed: {e:#}");
                    crate::window::exit_process(1);
                }
            },
            Err(e) => {
                eprintln!("screenshot capture failed: {e:#}");
                crate::window::exit_process(1);
            }
        }
        if last_tick.is_some_and(|lt| tick_no >= lt) {
            flush_capture_audio();
            crate::window::exit_process(0);
        }
    }
}

/// `LEGAIA_CAPTURE_AUDIO_WAV=<path>`: the mix of a `--screenshot-every`
/// sweep, for media made from the sweep's frames (the teaser,
/// `scripts/site-media/teaser.py`). The director runs over a device-less
/// output (`run.rs` raises the detach), and each sim tick pulls
/// one tick of the mix, `SPU_INTERNAL_RATE / 60` stereo frames, from the
/// first tick on: tick `N` of the sweep starts at frame `N * 735` of the WAV,
/// so the frames and the sound line up by their tick numbers alone. The WAV
/// (44.1 kHz stereo) is written when the sweep exits.
struct CaptureAudio {
    path: std::path::PathBuf,
    pcm: Vec<i16>,
    last_tick: u64,
}

static CAPTURE_AUDIO: std::sync::Mutex<Option<CaptureAudio>> = std::sync::Mutex::new(None);

/// The `LEGAIA_CAPTURE_AUDIO_WAV` path, when a run records its mix.
fn capture_audio_path() -> Option<std::path::PathBuf> {
    std::env::var_os("LEGAIA_CAPTURE_AUDIO_WAV")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
}

/// Write the recorded mix ([`CaptureAudio`]), if a run records one.
pub(super) fn flush_capture_audio() {
    let Ok(mut slot) = CAPTURE_AUDIO.lock() else {
        return;
    };
    let Some(rec) = slot.take() else {
        return;
    };
    let rate = legaia_engine_audio::SPU_INTERNAL_RATE;
    let data = (rec.pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + rec.pcm.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in &rec.pcm {
        out.extend_from_slice(&s.to_le_bytes());
    }
    match std::fs::write(&rec.path, out) {
        Ok(()) => println!(
            "[ok] capture audio {} ({} ticks)",
            rec.path.display(),
            rec.last_tick
        ),
        Err(e) => eprintln!("capture audio: write {}: {e}", rec.path.display()),
    }
}

impl PlayWindowApp {
    /// Pull this redraw's ticks of the mix into the [`CaptureAudio`] recording.
    pub(super) fn record_capture_audio(&self) {
        use legaia_engine_audio::AudioSink as _;
        let Some(director) = self.session.bgm.as_ref() else {
            return;
        };
        let Ok(mut slot) = CAPTURE_AUDIO.lock() else {
            return;
        };
        if slot.is_none() {
            let Some(path) = capture_audio_path() else {
                return;
            };
            *slot = Some(CaptureAudio {
                path,
                pcm: Vec::new(),
                last_tick: 0,
            });
        }
        let Some(rec) = slot.as_mut() else {
            return;
        };
        // Filming the cast speed controls, a redraw is one 1/60 s of sound
        // however many ticks it ran.
        let ticks = if crate::window::run::diag_cast_pace() {
            1
        } else {
            self.tick_no.saturating_sub(rec.last_tick)
        };
        if ticks == 0 {
            return;
        }
        rec.last_tick = self.tick_no;
        let per_tick = (legaia_engine_audio::SPU_INTERNAL_RATE / 60) as u64;
        let pcm = &mut rec.pcm;
        director.audio().with_core(|core| {
            for _ in 0..ticks * per_tick {
                let (l, r) = core.next_frame();
                pcm.push(l);
                pcm.push(r);
            }
        });
    }
}

/// Raised when the cast-sequence recorder starts its film (the cast's begin,
/// or the capture's gate), which `LEGAIA_LEADIN_TABLE_COST` reads to end the
/// lead-in.
pub(super) static CAST_SEQ_STARTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Raised when the audio recorder (`LEGAIA_DIAG_AUDIO_WAV`) opens its
/// recording, on the state's instant.
#[cfg(feature = "oracles")]
static AUDIO_WAV_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// An end film's anchors (`LEGAIA_DIAG_CAST_SEQ_END`), the ticks the
/// recorder first saw the end signal, the results frame, the battle's exit
/// and the field, then the tick the sound recorder met the capture's gate
/// (`u64::MAX` until then): what a scripted press
/// (`LEGAIA_DIAG_CAST_SEQ_END_PRESSES`, [`end_film_pad`]) counts from.
static END_FILM_ANCHORS: [std::sync::atomic::AtomicU64; 5] = [
    std::sync::atomic::AtomicU64::new(u64::MAX),
    std::sync::atomic::AtomicU64::new(u64::MAX),
    std::sync::atomic::AtomicU64::new(u64::MAX),
    std::sync::atomic::AtomicU64::new(u64::MAX),
    std::sync::atomic::AtomicU64::new(u64::MAX),
];

/// Raised on the tick an end film's recorder sees its Done band.
static END_FILM_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `LEGAIA_DIAG_CAST_SEQ_END_ROUND=<n>`: the round counter `ctx[+0x28A]`
/// retail's recording held at its end signal, to stand on the engine's fight
/// once, at the film's Done band. The win-pose tier ages by it
/// (`0x8004E7EC..0x8004E824`), and the replay's fresh fight reaches its gate
/// in its own first round whatever round the state was saved in. `Some` once.
/// A harness seat.
pub(super) fn end_film_round_seat() -> Option<u8> {
    static TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::Relaxed;
    if !END_FILM_DONE.load(Relaxed) || TAKEN.load(Relaxed) {
        return None;
    }
    TAKEN.store(true, Relaxed);
    std::env::var("LEGAIA_DIAG_CAST_SEQ_END_ROUND")
        .ok()
        .and_then(|v| v.trim().parse().ok())
}

/// `LEGAIA_DIAG_CAST_SEQ_END_RAND=<word>`: retail's `rand()` seed word on the
/// vsync its end signal rose, to stand on the world stream on the tick after
/// the engine's own. The win pose is two draws of that stream
/// (`0x8004E870..0x8004EAEC`), so a film whose streams parted before the kill
/// would otherwise compare two different poses through its whole results
/// hold. `Some` once. A harness seat.
pub(super) fn end_film_rand_seat() -> Option<u32> {
    static TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::Relaxed;
    if END_FILM_ANCHORS[0].load(Relaxed) == u64::MAX || TAKEN.load(Relaxed) {
        return None;
    }
    TAKEN.store(true, Relaxed);
    std::env::var("LEGAIA_DIAG_CAST_SEQ_END_RAND")
        .ok()
        .and_then(|v| v.trim().parse().ok())
}

/// `LEGAIA_DIAG_CAST_SEQ_END_XP=<char>[,<char>..]`: the roster slots (`0`
/// Vahn, `1` Noa, `2` Gala) whose experience an end film stands one short of
/// the next level at its Done band, so the fight's reward levels them on the
/// results frame, the engine half of the probe's `LEGAIA_XP_TO_LEVEL`. `Some`
/// once. A harness seat.
pub(super) fn end_film_xp_seat() -> Option<Vec<usize>> {
    static TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::Relaxed;
    if !END_FILM_DONE.load(Relaxed) || TAKEN.load(Relaxed) {
        return None;
    }
    TAKEN.store(true, Relaxed);
    let chars: Vec<usize> = std::env::var("LEGAIA_DIAG_CAST_SEQ_END_XP")
        .ok()?
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    (!chars.is_empty()).then_some(chars)
}

/// Mark an end film's anchor (`0` signal, `1` results frame, `2` exit, `3`
/// field, `4` the sound recorder's gate) on its first tick; `true` on that tick.
fn end_film_mark(anchor: usize, tick: u64) -> bool {
    END_FILM_ANCHORS[anchor]
        .compare_exchange(
            u64::MAX,
            tick,
            std::sync::atomic::Ordering::Relaxed,
            std::sync::atomic::Ordering::Relaxed,
        )
        .is_ok()
}

/// `LEGAIA_DIAG_CAST_SEQ_END_PRESSES=<anchor>+<ticks>:<BUTTON>[:<hold>],..`:
/// the pad mask an end film's scripted presses hold on `tick`, each counted
/// from its anchor (`s` the end signal, `r` the results frame, `x` the
/// battle's exit, `f` the field, `g` the sound recorder's gate, held only
/// while the fight runs: the field behind a seeded one stands on no
/// recording), the engine
/// half of the probe's `LEGAIA_END_PRESSES`. A harness seat.
pub(super) fn end_film_pad(tick: u64, in_battle: bool) -> u16 {
    // `LEGAIA_DIAG_CAST_SEQ_BEGIN=run`: Right (Run at the round prompt) and
    // Left (its confirm) by turns, a tap every 40 ticks until the film starts
    // on a granted flee, the engine half of the probe's `LEGAIA_RUN_AWAY`.
    static RUN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *RUN.get_or_init(|| std::env::var("LEGAIA_DIAG_CAST_SEQ_BEGIN").as_deref() == Ok("run"))
        && !CAST_SEQ_STARTED.load(std::sync::atomic::Ordering::Relaxed)
        && tick % 40 < 4
    {
        use legaia_engine_system::input::PadButton;
        return if (tick / 40).is_multiple_of(2) {
            PadButton::Right.mask()
        } else {
            PadButton::Left.mask()
        };
    }
    type Press = (usize, u64, u16, u64);
    static PRESSES: std::sync::OnceLock<Vec<Press>> = std::sync::OnceLock::new();
    let presses = PRESSES.get_or_init(|| {
        let spec = std::env::var("LEGAIA_DIAG_CAST_SEQ_END_PRESSES").unwrap_or_default();
        spec.split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .filter_map(|word| {
                let parsed = (|| {
                    let (at, rest) = word.split_once(':')?;
                    let (anchor, off) = at.split_once('+')?;
                    let anchor = ["s", "r", "x", "f", "g"]
                        .iter()
                        .position(|a| *a == anchor)?;
                    let (btn, hold) = rest.split_once(':').unwrap_or((rest, "4"));
                    let btn = legaia_engine_system::input::PadButton::from_name(btn)?;
                    Some((anchor, off.parse().ok()?, btn.mask(), hold.parse().ok()?))
                })();
                if parsed.is_none() {
                    eprintln!("cast sequence: unreadable end press '{word}'");
                }
                parsed
            })
            .collect()
    });
    presses
        .iter()
        .filter(|&&(anchor, off, _, hold)| {
            let t0 = END_FILM_ANCHORS[anchor].load(std::sync::atomic::Ordering::Relaxed);
            t0 != u64::MAX
                && (anchor != 4 || in_battle)
                && tick >= t0 + off
                && tick < t0 + off + hold
        })
        .fold(0, |m, p| m | p.2)
}

impl PlayWindowApp {
    /// `LEGAIA_DIAG_DRAWS=<path>`: write this frame's textured draws as
    /// texture families.
    pub(super) fn write_draw_census(&self, draws: &[SceneDraw<'_>]) {
        // `LEGAIA_DIAG_DRAWS=<path>`: this frame's textured draws as
        // texture families (`draw_census`), rewritten every frame so the
        // file holds the captured one.
        if let Some(d) = self.draw_census.as_ref()
            && let Some(path) = std::env::var_os("LEGAIA_DIAG_DRAWS")
        {
            type Census = legaia_engine_system::draw_census::MeshCensus;
            let mut by_ptr: std::collections::HashMap<
                *const legaia_engine_render::UploadedVramMesh,
                &Census,
            > = std::collections::HashMap::new();
            for (m, c) in self.meshes.iter().zip(&d.meshes) {
                if let Some(c) = c {
                    by_ptr.insert(m as *const _, c);
                }
            }
            for (m, c) in self.field_lit.meshes.iter().zip(&d.lit) {
                by_ptr.insert(m as *const _, c);
            }
            for (idx, m) in &self.field_morph_live {
                if let Some(c) = d.morph.get(idx) {
                    by_ptr.insert(m as *const _, c);
                }
            }
            for (slot, (m, _)) in &self.npc_exact {
                if let (Some(m), Some(c)) = (m, d.npc_exact.get(slot)) {
                    by_ptr.insert(m as *const _, c);
                }
            }
            for (k, (m, _)) in &self.npc_pose_cache {
                if let (Some(m), Some(c)) = (m, d.npc.get(k)) {
                    by_ptr.insert(m as *const _, c);
                }
            }
            if let (Some((_, Some(m))), Some(c)) = (&self.ground_crop, &d.ground_crop) {
                by_ptr.insert(m as *const _, c);
            }
            if let (Some(m), Some(c)) = (&self.ground_heightfield, &d.ground) {
                by_ptr.insert(m as *const _, c);
            }
            let census_draws = || {
                draws.iter().filter_map(|dr| {
                    by_ptr
                        .get(&(dr.mesh as *const _))
                        .map(|c| (*c, dr.mvp.to_cols_array()))
                })
            };
            let rows = legaia_engine_system::draw_census::family_rows(census_draws(), 320.0, 240.0);
            // `LEGAIA_DIAG_DRAW_TRIS=<clut hex>`: that family's triangles,
            // one per line, at `<path>.tris`.
            if let Some(cba) = std::env::var("LEGAIA_DIAG_DRAW_TRIS")
                .ok()
                .and_then(|s| u16::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            {
                let mut tp = path.clone();
                tp.push(".tris");
                let _ = std::fs::write(
                    tp,
                    legaia_engine_system::draw_census::family_tris_jsonl(
                        census_draws(),
                        320.0,
                        240.0,
                        cba,
                    ),
                );
            }
            // The CPU VRAM the field pass samples, beside it
            // (`<path>.vram`, 1 MiB little-endian), so a family whose
            // count and colour agree but whose pixels part can be read
            // against the state's own VRAM.
            if let Some(v) = self.cpu_vram_base.as_ref() {
                let mut vp = path.clone();
                vp.push(".vram");
                let _ = std::fs::write(vp, v.as_bytes());
            }
            let _ = std::fs::write(
                path,
                legaia_engine_system::draw_census::family_rows_jsonl(&rows),
            );
        }
    }

    /// Tell the renderer whether this frame builds on an earlier one, and how
    /// far back, from this frame's world: ahead of every draw of it, the
    /// sweep's and the framebuffer grab's captures as well as the present.
    /// Asked after the present instead, a capture drew with the frame
    /// before's answer, so on the tick a cast's persisting run started or
    /// changed depth the sweep's PNG read a cleared or older page while the
    /// presented frame, and the play page, did not (the host pair's
    /// `cast_thunder`, tick `869`).
    pub(super) fn arm_frame_persist(&self, r: &legaia_engine_render::Renderer) {
        r.set_frame_ring_keep(self.session.host.world.battle_frame_ring_keep());
        r.set_frame_persist(self.session.host.world.cast_frame_persists());
        r.set_frame_persist_depth(self.session.host.world.cast_frame_persist_vsyncs());
    }

    /// A film run through the window (`LEGAIA_DIAG_FILM_WINDOW`): keep the
    /// frame of each pass, and leave once the film has run its ticks.
    #[cfg(feature = "oracles")]
    fn record_film_frame<'a>(
        &self,
        r: &legaia_engine_render::Renderer,
        target: &dyn Fn() -> RenderTarget<'a>,
    ) {
        let Some(film) = self.film_window.as_ref() else {
            return;
        };
        let mut film = film.borrow_mut();
        if film.wants_frame() {
            match r.capture_rgba_settled(target) {
                Ok(img) => film.frame(&img.rgba, img.width, img.height),
                Err(e) => eprintln!("film frame at tick {}: {e:#}", self.tick_no),
            }
        }
        if film.done() {
            crate::window::exit_process(0);
        }
    }

    /// Whether a frame may go undrawn: a capture run draws every frame it is
    /// asked for, a film records a held one as held.
    pub(super) fn may_hold_frame(&self) -> bool {
        #[cfg(feature = "oracles")]
        if self.film_window.is_some() {
            return true;
        }
        self.screenshot.as_ref().is_none_or(|sc| sc.path.is_none())
    }

    /// A frame the display holds what it last showed for: nothing is drawn
    /// (`World::intro_picture`).
    pub(super) fn hold_presented_frame(&self) {
        #[cfg(feature = "oracles")]
        {
            self.record_audio_wav();
            if let (Some(film), Some((img, _))) = (self.film_window.as_ref(), &self.intro_held) {
                let mut film = film.borrow_mut();
                if film.wants_frame() {
                    film.hold(img.width, img.height);
                }
                if film.done() {
                    crate::window::exit_process(0);
                }
            }
            self.record_cast_voices();
        }
        self.record_sfx_log();
        // No present paces this frame.
        std::thread::sleep(std::time::Duration::from_millis(4));
    }

    /// The single-shot screenshot harness (phase gate, capture, exit) or
    /// the present. [`Self::arm_frame_persist`] has run for this frame.
    pub(super) fn present_frame(
        &self,
        r: &legaia_engine_render::Renderer,
        scene: &RenderScene<'_>,
        screen_prims: &[legaia_render_kernels::screen_prim::ScreenPrim],
        light_prims: &[legaia_render_kernels::screen_prim::ScreenPrim],
    ) {
        let target = |scene| present_target(scene, screen_prims, light_prims);
        // The captured tick in a further look (`draw_capture_looks`): its
        // picture and nothing else, the tick's records are written.
        let look = (self.screenshot.as_ref()).and_then(|sc| sc.look_path.borrow_mut().take());
        if let Some(path) = look {
            let shot = r
                .capture_rgba_settled(&|| target(scene))
                .and_then(|img| write_capture_png(&path, &img));
            if let Err(e) = shot {
                eprintln!("capture look {}: {e:#}", path.display());
            }
            return;
        }
        #[cfg(feature = "oracles")]
        self.record_audio_wav();
        #[cfg(feature = "oracles")]
        self.record_film_frame(r, &|| target(scene));
        let kept = self.capture_cast_sequence_frame(r, &|| target(scene));
        #[cfg(feature = "oracles")]
        self.record_cast_voices();
        self.record_sfx_log();
        // Screenshot harness: at the target tick, read the frame back
        // offscreen and exit instead of presenting to the window.
        let gated = self.screenshot.as_ref().is_some_and(|sc| {
            sc.path.is_some()
                && (sc.phase_gate.is_some()
                    || sc.arrival_gate.is_some()
                    || sc.script_gate.is_some()
                    || sc.battle_drive.is_some())
        });
        if gated
            && !self.capture_phase_met()
            && self
                .screenshot
                .as_ref()
                .is_some_and(|sc| self.tick_no >= sc.capture_tick)
        {
            eprintln!(
                "phase gate not met by tick {} (action state 0x{:02X})",
                self.tick_no, self.session.host.world.battle_ctx.action_state
            );
            crate::window::exit_process(3);
        }
        let capture_due = self.screenshot.as_ref().is_some_and(|sc| {
            sc.path.is_some()
                && if gated {
                    self.capture_phase_met()
                } else {
                    self.tick_no >= sc.capture_tick
                }
        });
        if capture_due {
            eprintln!("capture at tick {}", self.tick_no);
            self.diag_capture_state();
            self.note_display_retake();
            let path = self
                .screenshot
                .as_ref()
                .and_then(|sc| sc.path.clone())
                .unwrap();
            // A frame the scene drew: opaque, and reproduced by a second
            // readback (`Renderer::capture_rgba_settled` - a readback under
            // GPU contention has come back with a zero band over its top
            // rows, twice running).
            let capture = r.capture_rgba_settled(&|| target(scene));
            match capture {
                Ok(img) => match write_capture_png(&path, &img) {
                    Ok(()) => {
                        println!(
                            "[ok] screenshot {} ({}x{}) at tick {}",
                            path.display(),
                            img.width,
                            img.height,
                            self.tick_no
                        );
                        // No other look where a second draw is not a first
                        // one's equal: a frame that builds on the ones before
                        // it, and a minigame, whose scene is uploaded as the
                        // mode it opened in packs it. A tick about to be taken
                        // again has none to draw either.
                        if let Some(sc) = self.screenshot.as_ref()
                            && !sc.looks.is_empty()
                            && !path.with_extension("retake").exists()
                            && !self.session.host.world.battle_frame_ring_keep()
                            && !self.session.host.world.in_minigame()
                        {
                            sc.looks_due.set(true);
                            return;
                        }
                        crate::window::exit_process(0);
                    }
                    Err(e) => {
                        eprintln!("screenshot write failed: {e:#}");
                        crate::window::exit_process(1);
                    }
                },
                Err(e) => {
                    eprintln!("screenshot capture failed: {e:#}");
                    crate::window::exit_process(1);
                }
            }
        }
        // A capture child's frames before its capture reach nobody: the
        // capture and the recorder each draw their own frame from the scene
        // description (`encode_frame` stages everything it reads), and
        // `Renderer::render` leaves nothing a later frame samples - except
        // through a cast module or a Super Art, whose wash frames build on the
        // frames before them (`Renderer::set_frame_persist`): those are drawn
        // and kept, and not presented either.
        if capture_child_skips_present() {
            if cast_seq_rows_only() || !self.session.host.world.battle_frame_ring_keep() {
                r.flush_frame_uploads();
            } else if !kept && let Err(e) = r.draw_kept_frame(target(scene)) {
                log::error!("kept frame: {e:#}");
            }
            return;
        }
        if let Err(e) = r.render(target(scene)) {
            log::error!("render: {e:#}");
        }
    }
}

/// `LEGAIA_CAPTURE_NO_PRESENT=1` (the retail comparison's image child): frames
/// are not drawn to the window, only to the capture. Most of a capture child's
/// GPU time and all of its display traffic otherwise goes on frames nobody
/// sees.
fn capture_child_skips_present() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LEGAIA_CAPTURE_NO_PRESENT").is_some())
}

/// `LEGAIA_DIAG_CAST_SEQ_EVERY=0`: the recorder's rows are wanted and no frame
/// is, so not even a cast module's are kept for the ones after them.
fn cast_seq_rows_only() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LEGAIA_DIAG_CAST_SEQ_EVERY").as_deref() == Ok("0"))
}

/// `LEGAIA_DIAG_CAST_SEQ_SETTLED=1`: draw each filmed frame until two
/// readbacks agree (`Renderer::capture_rgba_settled`), not once.
#[cfg(feature = "oracles")]
fn cast_seq_settled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LEGAIA_DIAG_CAST_SEQ_SETTLED").is_some())
}

/// The `LEGAIA_DIAG_CAST_SEQ` recorder's run state
/// ([`PlayWindowApp::capture_cast_sequence_frame`]).
struct CastSeqRecorder {
    dir: std::path::PathBuf,
    /// Shot interval in ticks, `0` for the first alone (read only by the `oracles` shot path).
    #[cfg_attr(not(feature = "oracles"), allow(dead_code))]
    every: u64,
    tail: u64,
    max: u64,
    meta: std::io::BufWriter<std::fs::File>,
    /// `cam.csv`: the live camera pose per tick.
    cam: std::io::BufWriter<std::fs::File>,
    /// `body.csv`: the acting seat's clip, cursor and live pair per tick.
    body: std::io::BufWriter<std::fs::File>,
    /// `sfx.csv`: the sound cues that came due each tick (the audio
    /// director's command record), the engine half of the retail probe's
    /// cue-ring file. Empty without an audio director (`--no-audio`).
    sfx: std::io::BufWriter<std::fs::File>,
    /// `xa.csv`: the CD-XA clip requests each tick, `tick,st7,phase,clip,channel,dur`.
    xa: std::io::BufWriter<std::fs::File>,
    /// `silent.csv`: the ring cues that came due and keyed no voice
    /// ([`AudioDirector::silent_ring`]), `tick,st7,phase,id`. Not scored: a
    /// listening check beside `sfx.csv`.
    ///
    /// [`AudioDirector::silent_ring`]: legaia_engine_session::audio_director::AudioDirector::silent_ring
    silent: std::io::BufWriter<std::fs::File>,
    /// Silent ring cues already read.
    silent_seen: u64,
    /// Director commands already read ([`AudioCommandLog::count`]).
    ///
    /// [`AudioCommandLog::count`]: legaia_engine_session::audio_director::AudioCommandLog::count
    sfx_seen: u64,
    /// Only a cast by this acting seat starts the recording
    /// (`LEGAIA_DIAG_CAST_SEQ_SEAT`); any seat when unset.
    seat: Option<u8>,
    /// `LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`: start on the tick the capture's own
    /// gate holds instead of on cast begin, for a retail state that holds an
    /// action already running (a monster's strike): both recordings then open
    /// on the same instant. The child takes its frame later
    /// (`LEGAIA_DIAG_CAPTURE_TICK`).
    begin_on_gate: bool,
    /// `LEGAIA_DIAG_CAST_SEQ_BEGIN=run`: start on the run band's wait `0x65`,
    /// a granted flee, as the probe's `LEGAIA_RUN_AWAY` recording does.
    begin_on_run: bool,
    start: Option<u64>,
    done: Option<u64>,
    shots: u64,
    /// `LEGAIA_DIAG_CAST_SEQ_END=<ticks>`: an end film. The recording runs
    /// through the battle's end and this many ticks of the field after it,
    /// the `st7` column carrying a battle-end state from the end signal on
    /// (`0xE0` the stream hold, `0xE1` the rest of the load hold, `0xE2` the
    /// results hold, `0xE3` the exit fade, `0xE4` the escape arm, `0xE8` out
    /// of the battle and not in the field, `0xE9` the field), the probe's
    /// `LEGAIA_END_FILM` numbering.
    end_film: Option<u64>,
    /// The acting seat at the end signal, held in the column from there on.
    end_acting: Option<u8>,
    /// `end.csv`: a row a tick from the Done band on an end film.
    end_csv: Option<std::io::BufWriter<std::fs::File>>,
}

/// The `LEGAIA_DIAG_AUDIO_WAV` recorder's run state
/// ([`PlayWindowApp::record_audio_wav`]).
#[cfg(feature = "oracles")]
struct AudioWavRecorder {
    path: std::path::PathBuf,
    /// Both buses, sixty ticks a second; the cue bus alone on retail's vsync otherwise.
    whole_mix: bool,
    /// Stereo frames to keep from the gate on.
    frames: usize,
    /// The interleaved mix from the gate on.
    pcm: Vec<i16>,
    /// The audio level the director applied on each recorded tick
    /// (`AudioDirector::duck_applied`, `DAT_8007B6EC`), written beside the WAV
    /// as `<path>.duck`: the duck the score is to be rendered under.
    duck: Vec<u8>,
    /// Whether the module's arm waited on the CD drive on each recorded tick
    /// (`World::cast_drive_waiting`), written beside the WAV as
    /// `<path>.drive`: where the cast's seek wait sits, which the PCM cast
    /// channel aligns the voice after within the seek window.
    drive: Vec<u8>,
    /// The band each recorded tick stood in, written beside the WAV as
    /// `<path>.band`: `action_state phase stage read_left xa_busy seat current queued cursor params mode hold step end word seed`,
    /// the action SM's state, the module phase, the side-band stage `ctx[+0x276]`, the stand-in's read
    /// time left and the CD-XA one-shot word, then the scene mode, the field load's vsyncs left, the
    /// battle frame step, the results sequencer's phase, the band word `ctx[+0x6D8]` and the `rand()` seed word, for lining the engine's cast up against a
    /// frame-stepped retail timeline (`scripts/mednafen/drive-timeline.py`).
    band: Vec<String>,
    /// The last tick pulled, so a redraw that ran no tick pulls nothing.
    last_tick: Option<u64>,
    /// Fractional output frames carried between ticks.
    carry: f64,
    /// The tick the capture's gate first held.
    start: Option<u64>,
    /// `LEGAIA_DIAG_AUDIO_WAV_DONE_TAIL`: stop this many ticks past the action
    /// SM's Done band instead of at the length.
    done_tail: Option<u64>,
    /// The tick the Done band was first seen.
    done: Option<u64>,
    /// `LEGAIA_DIAG_AUDIO_WAV_ARM=state,phase,word`: the state's instant inside
    /// a summon band, as the step track names it. The recording opens on the
    /// first gated pass at or past it: under `(state, phase)` with the band word
    /// `ctx[+0x6D8]` at or below `word`, or any later state or phase. While the
    /// module's own seek is ahead, the gate opens it.
    arm: Option<(u8, u8, i16)>,
    /// `LEGAIA_DIAG_AUDIO_WAV_LAG`: the vsyncs from the still's gate, which is
    /// the displayed frame's, to the state's own pass, for a state no word of
    /// the band names ([`Self::arm`]).
    lag: u64,
    /// `LEGAIA_DIAG_AUDIO_WAV_PHASE`: the vsync of its game frame the state
    /// stands on. The gate names a pass, and the recording opens this many
    /// ticks behind it.
    phase: u64,
    /// The tick the gate's pass was first seen.
    gate: Option<u64>,
    /// Whether the recording opened inside the Done band: a state taken
    /// there (`zora_glare_petrify_post`, `0x51`) stops on the band's exit,
    /// not on the gate's own tick.
    opened_in_done: bool,
    /// Each cue-bus voice's key-on count (`Voice::key_on_count`) as the last
    /// tick left it.
    key_counts: [u32; legaia_engine_audio::spu::NUM_VOICES],
    /// The recording's cue key-ons, `(stereo frame, voice)`, written beside
    /// the WAV as `<path>.keys`: the voice a cast's key-on takes over, which
    /// the `cast_core` channel's resumed SPU stops there.
    keys: Vec<(usize, usize)>,
    /// What each cue voice was keyed with and how it sounded, one line a
    /// recorded tick, written beside the WAV as `<path>.voices`: the engine
    /// half of `scripts/ci/cue-ledger.py` ([`cue_voice_lines`]).
    voices: Vec<String>,
}

/// One tick's `<path>.voices` lines, in the layout
/// `scripts/mednafen/drive-timeline.py --voices-out` writes off retail's save
/// states: `K tick voice pitch left right adsr1 adsr2 reverb crc blocks` for
/// each cue voice in `keyed`, its registers as the key-on left them and its
/// sample named by its bytes, and `V tick voice pitch left right level` for
/// each one sounding.
#[cfg(feature = "oracles")]
fn cue_voice_lines(
    spu: &legaia_engine_audio::spu::Spu,
    tick: usize,
    keyed: &[usize],
) -> Vec<String> {
    use legaia_engine_audio::spu::VoiceBus;
    let mut out = Vec::new();
    for &i in keyed {
        let v = &spu.voices[i];
        let (crc, blocks) = sample_crc(|at| spu.ram.block(at, None, 16), v.start_addr);
        out.push(format!(
            "K {tick} {i} {} {} {} {:04x} {:04x} {} {crc:08x} {blocks}",
            v.pitch,
            v.vol_left,
            v.vol_right,
            v.adsr_cfg.raw.0,
            v.adsr_cfg.raw.1,
            u8::from(v.reverb_send),
        ));
    }
    for (i, v) in spu.voices.iter().enumerate() {
        if v.bus == VoiceBus::Sfx && !v.is_off() {
            out.push(format!(
                "V {tick} {i} {} {} {} {}",
                v.pitch, v.vol_left, v.vol_right, v.adsr.level
            ));
        }
    }
    out
}

/// CRC-32 of the ADPCM blocks from `start` through the first one flagged as
/// the sample's end, and how many there are: a name for a sample that does
/// not depend on where its bank stands in sound RAM.
#[cfg(feature = "oracles")]
fn sample_crc<'a>(block: impl Fn(u32) -> &'a [u8], start: u32) -> (u32, u32) {
    let (mut crc, mut blocks) = (!0u32, 0);
    while blocks < 0x2000 {
        let b = block(start + blocks * 16);
        if b.len() < 16 {
            break;
        }
        for &x in b {
            crc ^= u32::from(x);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
            }
        }
        blocks += 1;
        if b[1] & 1 != 0 {
            break;
        }
    }
    (!crc, blocks)
}

/// The voice log's run state ([`PlayWindowApp::record_cast_voices`]).
#[cfg(feature = "oracles")]
struct CastVoiceLog {
    keys: std::io::BufWriter<std::fs::File>,
    seq: std::io::BufWriter<std::fs::File>,
    /// Vsyncs between the state and the recording's first row, and the
    /// recording's one-shot cursor there.
    open: (u32, Option<u8>),
    last_tick: Option<u64>,
    started: bool,
    counts: [u32; legaia_engine_audio::spu::NUM_VOICES],
    prev: String,
}

#[cfg(feature = "oracles")]
impl PlayWindowApp {
    /// `LEGAIA_DIAG_CAST_SEQ_VOICES=<vsyncs>[,<cursor>[,<ring>]]` beside
    /// `LEGAIA_DIAG_CAST_SEQ`: every voice key-on of the film, `keyon.csv`, and
    /// the score's volume, tempo and duck, `seq.csv`; the engine half of the
    /// retail probe's `LEGAIA_VOICE_LOG` files.
    ///
    /// The film's director runs on no device, so this pulls the mix, one tick of
    /// the port's 60 Hz clock at a time: one run of the score's pump, as retail
    /// runs one a vsync. On the film's first tick it stands the score on
    /// the bar the recording's state holds (`LEGAIA_DIAG_FILM_SCORE_STATE`),
    /// carried on by `vsyncs`, and the one-shot voice cursor and the battle ring's
    /// ([`Self::seat_film_score`]) on the recording's. All three are harness seats:
    /// the replay plays the fight's lead-in on its own clock.
    fn record_cast_voices(&self) {
        use legaia_engine_audio::AudioSink as _;
        use legaia_engine_audio::spu::VoiceBus;
        use std::io::Write as _;
        static LOG: std::sync::OnceLock<Option<std::sync::Mutex<CastVoiceLog>>> =
            std::sync::OnceLock::new();
        let Some(director) = self.session.bgm.as_ref() else {
            return;
        };
        let Some(log) = LOG.get_or_init(|| {
            let spec = std::env::var("LEGAIA_DIAG_CAST_SEQ_VOICES").ok()?;
            let dir = std::path::PathBuf::from(std::env::var_os("LEGAIA_DIAG_CAST_SEQ")?);
            std::fs::create_dir_all(&dir).ok()?;
            let file = |n: &str| {
                Some(std::io::BufWriter::new(
                    std::fs::File::create(dir.join(n)).ok()?,
                ))
            };
            let (mut keys, mut seq) = (file("keyon.csv")?, file("seq.csv")?);
            let _ = writeln!(keys, "tick,voice,bus,l,r,pitch,adsr1,adsr2,rev,crc,blocks");
            let _ = writeln!(seq, "tick,track,duck,cursor,playing,vol,bpm,xa");
            let mut f = spec.split(',').map(str::trim);
            Some(std::sync::Mutex::new(CastVoiceLog {
                keys,
                seq,
                open: (
                    f.next().and_then(|v| v.parse().ok()).unwrap_or(0),
                    f.next().and_then(|v| v.parse().ok()),
                ),
                last_tick: None,
                started: false,
                counts: [0; legaia_engine_audio::spu::NUM_VOICES],
                prev: String::new(),
            }))
        }) else {
            return;
        };
        let Ok(mut log) = log.lock() else {
            return;
        };
        let log = &mut *log;
        let tick = self.tick_no;
        if log.last_tick == Some(tick) {
            return;
        }
        let ticks = log.last_tick.map_or(1, |t| tick.saturating_sub(t).max(1));
        log.last_tick = Some(tick);
        let sink = director.audio();
        let vsync = legaia_engine_audio::spu::voice::SPU_INTERNAL_RATE as usize / 60;
        let on = CAST_SEQ_STARTED.load(std::sync::atomic::Ordering::Relaxed);
        if on && !log.started {
            log.started = true;
            sink.with_core(|core| core.restart_score());
            let seated = std::env::var_os("LEGAIA_DIAG_FILM_SCORE_STATE").is_some_and(|p| {
                legaia_parity::audio_sweep::seat_sounding_score_from_state(
                    &self.session,
                    std::path::Path::new(&p),
                )
            });
            eprintln!("cast sequence: score seated on the state's position: {seated}");
            sink.with_core(|core| {
                for _ in 0..log.open.0 as usize * vsync {
                    core.next_frame();
                }
            });
            if let Some(c) = log.open.1 {
                director.sfx_bank().seat_one_shot_cursor(c);
            }
            log.counts = sink.with_spu(|spu| std::array::from_fn(|i| spu.voices[i].key_on_count()));
        }
        // The cues this tick's frame body keyed, then the score's keys of the
        // vsync pulled behind it.
        let keyed = |log: &mut CastVoiceLog, bus: VoiceBus| {
            sink.with_spu(|spu| {
                for (i, v) in spu.voices.iter().enumerate() {
                    let n = v.key_on_count();
                    if n == log.counts[i] || v.bus != bus {
                        continue;
                    }
                    log.counts[i] = n;
                    if !on {
                        continue;
                    }
                    let (crc, blocks) = sample_crc(|at| spu.ram.block(at, None, 16), v.start_addr);
                    let _ = writeln!(
                        log.keys,
                        "{tick},{i},{},{},{},{},{:04x},{:04x},{},{crc:08x},{blocks}",
                        if bus == VoiceBus::Sfx { "cue" } else { "score" },
                        v.vol_left,
                        v.vol_right,
                        v.pitch,
                        v.adsr_cfg.raw.0,
                        v.adsr_cfg.raw.1,
                        u8::from(v.reverb_send),
                    );
                }
            });
        };
        keyed(log, VoiceBus::Sfx);
        if on {
            let p = sink.sequencer_progress();
            let row = format!(
                "{},{},{},{},{},{:.0}",
                director.last_started.map_or(-1, i32::from),
                director.duck_applied(),
                director.sfx_bank().one_shot_cursor(),
                u8::from(director.is_playing()),
                p.as_ref().map_or(-1, |p| i32::from(p.master_vol)),
                p.as_ref().map_or(0.0, |p| p.bpm),
            );
            if row != log.prev {
                let xa = sink
                    .with_core(|c| c.xa_position_seconds())
                    .map_or(-1.0, |x| x.0);
                let _ = writeln!(log.seq, "{tick},{row},{xa:.3}");
                log.prev = row;
            }
        }
        sink.with_core(|core| {
            for _ in 0..ticks as usize * vsync {
                core.next_frame();
            }
        });
        keyed(log, VoiceBus::Bgm);
        let _ = (log.keys.flush(), log.seq.flush());
    }
}

impl PlayWindowApp {
    /// `LEGAIA_DIAG_AUDIO_WAV=<path>` instrument: the engine half of the
    /// real-PCM `cast` channel (`docs/subsystems/audio.md`, real retail PCM).
    ///
    /// The capture child routes its director to no device
    /// (`LEGAIA_AUDIO_DETACHED=1`), so nothing pulls the mix core. This pulls
    /// it once a tick from the first tick on, one console vsync of output a
    /// tick (`pcm_retail::RETAIL_VSYNC_SAMPLES`, carried), so every cue the
    /// fight keys sounds and decays on the clock retail's recording runs on.
    /// What the capture's own gate sees from its first tick on is kept:
    /// `LEGAIA_DIAG_AUDIO_WAV_SECONDS` (default `10`) of it, written as a
    /// 44.1 kHz stereo WAV, and the child exits `0`. The music bus is at `0`
    /// unless `LEGAIA_DIAG_AUDIO_WAV_BUS=all`, which also keeps sixty ticks a
    /// second as play does: its voices still take their
    /// voices and their reverb send, only their output is silent, because the
    /// score's own phase is the `track` channel's to stand. The master volume
    /// is the unscaled mix. With `LEGAIA_DIAG_AUDIO_WAV_DONE_TAIL=<ticks>` the
    /// recording stops that many ticks past the action SM's Done band
    /// (`0x50` / `0x51` / `0x5A` / `0x65`), where a cast's own sound ends and the
    /// fight's next turn begins; a recording that opens inside that band stops
    /// that far past its exit.
    /// `LEGAIA_DIAG_AUDIO_WAV_FRESH=1` leaves out the cue voices already
    /// sounding at the gate, for the `cast_core` channel. The child must not
    /// take its frame on the gate
    /// (`LEGAIA_DIAG_CAPTURE_TICK` past the window).
    #[cfg(feature = "oracles")]
    fn record_audio_wav(&self) {
        use legaia_engine_audio::AudioSink as _;
        static REC: std::sync::OnceLock<Option<std::sync::Mutex<AudioWavRecorder>>> =
            std::sync::OnceLock::new();
        let Some(director) = self.session.bgm.as_ref() else {
            return;
        };
        let Some(rec) = REC.get_or_init(|| {
            let path = std::path::PathBuf::from(std::env::var_os("LEGAIA_DIAG_AUDIO_WAV")?);
            let seconds: f64 = std::env::var("LEGAIA_DIAG_AUDIO_WAV_SECONDS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10.0);
            let sink = director.audio();
            let whole_mix = std::env::var("LEGAIA_DIAG_AUDIO_WAV_BUS").as_deref() == Ok("all");
            if !whole_mix {
                sink.set_bus_volumes(0, legaia_engine_audio::VOLUME_LEVEL_UNITY);
            }
            sink.set_master_volume(100);
            Some(std::sync::Mutex::new(AudioWavRecorder {
                path,
                whole_mix,
                frames: (seconds * f64::from(legaia_engine_audio::SPU_INTERNAL_RATE)) as usize,
                pcm: Vec::new(),
                duck: Vec::new(),
                drive: Vec::new(),
                band: Vec::new(),
                last_tick: None,
                carry: 0.0,
                start: None,
                done_tail: std::env::var("LEGAIA_DIAG_AUDIO_WAV_DONE_TAIL")
                    .ok()
                    .and_then(|v| v.parse().ok()),
                done: None,
                arm: std::env::var("LEGAIA_DIAG_AUDIO_WAV_ARM")
                    .ok()
                    .and_then(|v| {
                        let f: Vec<i32> =
                            v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                        match f[..] {
                            [s, p, w] => Some((s as u8, p as u8, w as i16)),
                            _ => None,
                        }
                    }),
                lag: step_track_lag().unwrap_or(0),
                phase: std::env::var("LEGAIA_DIAG_AUDIO_WAV_PHASE")
                    .ok()
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(0),
                gate: None,
                opened_in_done: false,
                key_counts: [0; legaia_engine_audio::spu::NUM_VOICES],
                keys: Vec::new(),
                voices: Vec::new(),
            }))
        }) else {
            return;
        };
        let Ok(mut rec) = rec.lock() else {
            return;
        };
        let tick = self.tick_no;
        if rec.last_tick == Some(tick) {
            return;
        }
        let ticks = rec.last_tick.map_or(1, |t| tick.saturating_sub(t).max(1));
        rec.last_tick = Some(tick);
        // A state saved inside the seek arm's wait on the selector's seek
        // (`LEGAIA_DIAG_GATE_SEEK_LEFT`, Gilium's arm 1) stands on a frame that
        // holds still, so the replay's own wait on that arm is the state's
        // instant: its fade's age is whatever the stage's drop froze it on, a
        // pass or two short of the state's, and the gate on that age would open
        // only past the whole seek. The arm's pass has drained the word before
        // it blocks, where the replay holds ahead of the drain, so the word
        // does not place it either.
        let seek_seated = std::env::var_os("LEGAIA_DIAG_GATE_SEEK_LEFT").is_some();
        let in_seek_wait = seek_seated
            && rec.arm.is_some_and(|(state, phase, _)| {
                let w = &self.session.host.world;
                w.cast_drive_blocks_frame()
                    && (w.battle_ctx.action_state, w.casting.module_phase) == (state, phase)
            });
        // While the module's own seek is still ahead or in flight and the state
        // does not say how much of it is left, the seek places the voice, not
        // the word (the cast channel's seek window fits the voice after it). A
        // seek seated off the state's own drive places nothing: the still's gate
        // stands two passes before the state, and a seek seated there ends with
        // those passes too many left on the word (Nova, Barra, Mushura).
        let casting = &self.session.host.world.casting;
        let seek_ahead = !seek_seated
            && casting
                .drive_arms
                .is_some_and(|(_, issued)| !issued || !casting.drive.ready());
        let at_arm = in_seek_wait
            || seek_ahead
            || rec.arm.is_none_or(|(state, phase, word)| {
                let w = &self.session.host.world;
                let (s, p) = (w.battle_ctx.action_state, w.casting.module_phase);
                s > state
                    || (s == state
                        && (p > phase || (p == phase && w.battle_ctx.frame_timer <= word)))
            });
        // `LEGAIA_DIAG_AUDIO_WAV_FROM_TICK=<tick>`: a state with no gate (a
        // field state) opens the recording on the tick its still is taken.
        let from_tick = std::env::var("LEGAIA_DIAG_AUDIO_WAV_FROM_TICK")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .is_some_and(|t| tick >= t);
        if rec.gate.is_none() && at_arm && (self.capture_gate_met() || from_tick || in_seek_wait) {
            rec.gate = Some(tick);
            end_film_mark(4, tick);
            // A state recorded from a tick has no gate for the frame's own
            // seats to read (`ScreenshotCapture::recorded_seek_over`).
            if self.session.host.world.toggles.battle_cd_timing
                != legaia_engine_core::world::CdTiming::PcsxRedux
                && let Some(sc) = &self.screenshot
            {
                sc.recorded_seek_over.set(true);
            }
            // A frame held inside a blocking seek has outrun its step, and the
            // replay's own hold is what places it.
            if rec.phase >= u64::from(self.session.host.world.battle.frame_clock.step) {
                rec.phase = 0;
            }
        }
        let at_pass = rec.gate.is_some_and(|g| tick >= g + rec.lag);
        AT_STATE_PASS.store(at_pass, std::sync::atomic::Ordering::Relaxed);
        if rec.start.is_none() && rec.gate.is_some_and(|g| tick >= g + rec.lag + rec.phase) {
            use legaia_engine_audio::spu::VoiceBus;
            // The cue voices sounding at the gate. With
            // `LEGAIA_DIAG_AUDIO_WAV_FRESH=1` they leave the recording: they are
            // the engine's own copies of the state's held cues, which the
            // `cast_core` channel renders off the retail state's resumed SPU;
            // kept, the two sound twice. Moved to the silent music bus, they
            // still hold their voices until a key-on takes one, which puts it
            // back on the cue bus.
            let fresh = std::env::var("LEGAIA_DIAG_AUDIO_WAV_FRESH").as_deref() == Ok("1");
            let held = director.audio().with_spu(|spu| {
                let mut held = 0;
                for v in spu.voices.iter_mut() {
                    if v.bus == VoiceBus::Sfx && !v.is_off() {
                        held += 1;
                        if fresh {
                            v.bus = VoiceBus::Bgm;
                        }
                    }
                }
                held
            });
            let w = &self.session.host.world;
            eprintln!(
                "audio wav: the capture's gate at tick {tick} (action {:#04x}, side-band stage {}, read left {:?}, drive waiting {}, held cue voices {held})",
                w.battle_ctx.action_state,
                w.battle_ctx.menu_open,
                w.casting.sideband_read_left,
                w.cast_drive_waiting()
            );
            // `LEGAIA_SEAT_GATE_RAND`: the state's BIOS `rand()` seed word
            // (`0x80009010`), the stream at the state's own instant, seated
            // ahead of the next tick (`PlayWindowApp::seat_gate_rand`), so a
            // draw the cast makes past its gate (an arts shout's clip pick)
            // draws from retail's stream instead of the seed's replay.
            // `LEGAIA_DIAG_SEAT_GATE_SFX_CURSOR`: the state's one-shot cursor
            // (`gp+0x4BC`, `audio-pcm.py`). It carries every cue retail keyed
            // since boot, the field's before the fight among them, so the
            // replay's own count names another voice for the cast's first cue,
            // and that cue cuts another held voice than retail's does.
            if let Some(cursor) = std::env::var("LEGAIA_DIAG_SEAT_GATE_SFX_CURSOR")
                .ok()
                .and_then(|v| v.trim().parse::<u8>().ok())
            {
                let bank = director.sfx_bank();
                eprintln!(
                    "audio wav: gate sfx cursor seat {} -> {cursor}",
                    bank.one_shot_cursor()
                );
                bank.seat_one_shot_cursor(cursor);
            }
            // `LEGAIA_SEAT_GATE_CUE_VOICES=0`: the state holds no
            // sounding cue voice, so the ones the seed's departure scene left
            // looping (Rim Elm's river under a minigame launched from its
            // shore) are cut at the gate. `audio-pcm.py`'s `mix` channel.
            if std::env::var("LEGAIA_SEAT_GATE_CUE_VOICES").as_deref() == Ok("0") {
                director.audio().with_spu(|spu| {
                    for v in spu.voices.iter_mut() {
                        if v.bus == VoiceBus::Sfx && !v.is_off() {
                            v.cut();
                        }
                    }
                });
            }
            // `LEGAIA_SEAT_SCORE_STATE=<mednafen state>`: stand the
            // sounding score on the bar the state's stands on
            // (`audio_sweep::seat_sounding_score`), for a state whose seed
            // starts its track from the top (a minigame's venue). The track
            // is the state's by then ([`Self::seat_state_track`]). The
            // `mix` channel of `scripts/ci/audio-pcm.py` sets it.
            #[cfg(feature = "oracles")]
            if let Some(path) = std::env::var_os("LEGAIA_SEAT_SCORE_STATE") {
                let seated = legaia_parity::audio_sweep::seat_sounding_score_from_state(
                    &self.session,
                    std::path::Path::new(&path),
                );
                eprintln!("audio wav: score seated on the state's position: {seated}");
            }
            if let Some(seed) = std::env::var("LEGAIA_SEAT_GATE_RAND")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
            {
                GATE_RAND_SEAT.store(
                    (1u64 << 32) | u64::from(seed),
                    std::sync::atomic::Ordering::Relaxed,
                );
            }
            // `LEGAIA_SEAT_GATE_XA_SECONDS`: how far into the sounding clip the
            // state's voice stands (`audio-pcm.py`, off the state's drive head).
            // A gate matched on a module countdown keeps the game clock while
            // retail's frames that overrun their step move the wall clock under
            // the clip, and the replay's voice stands elsewhere in it. A gap
            // within the frame step is the gate's own placement, up to a step
            // off the state's instant, which the cast offset fit absorbs with
            // the cues; only a gap past it is seated.
            if let Some(seconds) = std::env::var("LEGAIA_SEAT_GATE_XA_SECONDS")
                .ok()
                .and_then(|v| v.trim().parse::<f64>().ok())
            {
                let step = f64::from(self.session.host.world.battle.frame_clock.step.max(1));
                let reach = step * legaia_parity::pcm_retail::RETAIL_VSYNC_SAMPLES / 44_100.0;
                let seated = director.audio().with_core(|core| {
                    let (was, _) = core.xa_position_seconds()?;
                    ((was - seconds).abs() > reach).then(|| core.seat_xa_seconds(seconds))?
                });
                eprintln!(
                    "audio wav: gate XA seat {seconds:.3} s, reach {reach:.3} s (was/now {seated:?})"
                );
            }
            rec.start = Some(tick);
            AUDIO_WAV_STARTED.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        // The score runs on the sample clock at sixty blanks a second, as a play
        // session's ticks do: the whole mix keeps the two together, where the cue
        // bus alone stands on retail's own vsync.
        let vsync = if rec.whole_mix {
            f64::from(legaia_engine_audio::SPU_INTERNAL_RATE) / 60.0
        } else {
            legaia_parity::pcm_retail::RETAIL_VSYNC_SAMPLES
        };
        let want = ticks as f64 * vsync + rec.carry;
        let n = want as usize;
        rec.carry = want - n as f64;
        let keep = rec.start.is_some();
        if keep {
            rec.duck.push(director.duck_applied());
            rec.drive
                .push(u8::from(self.session.host.world.cast_drive_waiting()));
            let w = &self.session.host.world;
            let actor = w
                .actors
                .get(usize::from(w.battle_ctx.active_actor))
                .map(|a| &a.battle);
            rec.band.push(format!(
                "{} {} {} {} {} {} {:02x} {:02x} {} {:02x?} {:?} {} {} {:?} {} {:08x}",
                w.battle_ctx.action_state,
                w.casting.module_phase,
                w.battle_ctx.menu_open,
                w.casting.sideband_read_left.map_or(-1, i32::from),
                w.audio.battle_xa_busy_frames,
                w.battle_ctx.active_actor,
                actor.map_or(0, |a| a.current_anim),
                actor.map_or(0, |a| a.queued_anim),
                actor.map_or(0, |a| a.strike_index),
                actor.map(|a| a.params.iter().take(6).copied().collect::<Vec<u8>>()),
                w.mode,
                w.field_init_hold,
                w.battle.frame_clock.step,
                w.battle.victory.as_ref().map(|v| (v.phase, v.pose_id)),
                w.battle_ctx.frame_timer,
                w.minigames
                    .baka_fighter
                    .as_ref()
                    .map(|f| f.rng_state())
                    .or(w.minigames.fishing.as_ref().map(|p| p.rng_state()))
                    .unwrap_or(w.rng_state),
            ));
        }
        // The cue voices keyed since the last tick: the key-ons this tick's
        // output opens on.
        let at = rec.pcm.len() / 2;
        let rec_ref = &mut *rec;
        let (counts, keys) = (&mut rec_ref.key_counts, &mut rec_ref.keys);
        let voices = &mut rec_ref.voices;
        let ticked = rec_ref.duck.len().saturating_sub(1);
        director.audio().with_spu(|spu| {
            use legaia_engine_audio::spu::VoiceBus;
            let mut keyed = Vec::new();
            for (i, v) in spu.voices.iter().enumerate() {
                let n = v.key_on_count();
                if n != counts[i] && keep && v.bus == VoiceBus::Sfx {
                    keys.push((at, i));
                    keyed.push(i);
                }
                counts[i] = n;
            }
            if keep {
                voices.extend(cue_voice_lines(spu, ticked, &keyed));
            }
        });
        if keep && let Some((at, _)) = director.audio().with_core(|c| c.xa_position_seconds()) {
            voices.push(format!("X {ticked} {at:.4}"));
        }
        let pcm = &mut rec.pcm;
        director.audio().with_core(|core| {
            for _ in 0..n {
                let (l, r) = core.next_frame();
                if keep {
                    pcm.push(l);
                    pcm.push(r);
                }
            }
        });
        let rec = &mut *rec;
        let world = &self.session.host.world;
        let in_done = world.mode == SceneMode::Battle
            && matches!(world.battle_ctx.action_state, 0x50 | 0x51 | 0x5A | 0x65);
        if rec.start == Some(tick) {
            rec.opened_in_done = in_done;
        }
        if rec.start.is_some() && rec.done.is_none() && (in_done != rec.opened_in_done) {
            rec.done = Some(tick);
        }
        let done = rec
            .done
            .zip(rec.done_tail)
            .is_some_and(|(d, tail)| tick >= d + tail);
        if done || rec.pcm.len() >= rec.frames * 2 {
            rec.pcm.truncate(rec.frames * 2);
            let duck: String = rec.duck.iter().map(|l| format!("{l}\n")).collect();
            let _ = std::fs::write(rec.path.with_extension("duck"), duck);
            let drive: String = rec.drive.iter().map(|d| format!("{d}\n")).collect();
            let _ = std::fs::write(rec.path.with_extension("drive"), drive);
            let band: String = rec.band.iter().map(|b| format!("{b}\n")).collect();
            let _ = std::fs::write(rec.path.with_extension("band"), band);
            let keys: String = rec
                .keys
                .iter()
                .map(|(at, v)| format!("{at} {v}\n"))
                .collect();
            let _ = std::fs::write(rec.path.with_extension("keys"), keys);
            let _ = std::fs::write(
                rec.path.with_extension("voices"),
                rec.voices.join("\n") + "\n",
            );
            match legaia_parity::pcm_oracle::write_wav(&rec.path, &rec.pcm) {
                Ok(()) => {
                    println!(
                        "[ok] audio wav {} from tick {:?}",
                        rec.path.display(),
                        rec.start
                    );
                    crate::window::exit_process(0);
                }
                Err(e) => {
                    eprintln!("audio wav: write {}: {e:#}", rec.path.display());
                    crate::window::exit_process(1);
                }
            }
        }
    }

    /// `LEGAIA_DIAG_CAST_SEQ=<dir>` instrument: the engine side of the
    /// per-cast frame-sequence oracle (`docs/tooling/cast-sequence-oracle.md`).
    ///
    /// From the first tick the action SM holds cast begin (`0x28`), for the
    /// acting seat `LEGAIA_DIAG_CAST_SEQ_SEAT` when set, it writes one `meta.csv` row per tick - the action
    /// state, the module phase, the countdown and camera clocks the capture
    /// gates read, every seat's HP - and every
    /// `LEGAIA_DIAG_CAST_SEQ_EVERY` (default `1`; `0` films the first tick
    /// alone and draws nothing after it, for a run that is read off its rows) ticks the frame, already
    /// cropped and box-filtered to the compared `320 x 224`
    /// (`e_<tick>.png`). It exits `LEGAIA_DIAG_CAST_SEQ_TAIL` (default `60`)
    /// ticks past the Done band (`0x50` / `0x51` / `0x5A`), or after
    /// `LEGAIA_DIAG_CAST_SEQ_MAX` (default `2000`) frames. The run must be a
    /// `--screenshot` child, which is what makes it one tick per redraw.
    /// `LEGAIA_DIAG_SFX_LOG=<path>`: every sound cue the audio director was
    /// handed, one `tick,id,kind,mode,menu` row each - `queue` off the delay
    /// scheduler (the hosts' screen blips, `AudioDirector::queue_ui_cue`),
    /// `ring` off the retail ring, `now` a direct blip, `release` the
    /// sustained-cue teardown `FUN_80017910` (id `-1`) - with the scene mode
    /// and whether the pause menu is open. Whatever the scene, so the pause,
    /// shop and save screens' blips can be filmed against retail's cue ring.
    /// A harness reading: a `--screenshot` child runs one tick a redraw.
    fn record_sfx_log(&self) {
        use std::io::Write as _;
        /// The open log and the director commands already read.
        type SfxLog = std::sync::Mutex<(std::io::BufWriter<std::fs::File>, u64)>;
        static LOG: std::sync::OnceLock<Option<SfxLog>> = std::sync::OnceLock::new();
        let Some(log) = LOG.get_or_init(|| {
            let path = std::env::var_os("LEGAIA_DIAG_SFX_LOG")?;
            let mut f = std::io::BufWriter::new(std::fs::File::create(path).ok()?);
            writeln!(f, "tick,id,kind,mode,menu").ok()?;
            Some(std::sync::Mutex::new((f, 0)))
        }) else {
            return;
        };
        let (Ok(mut log), Some(d)) = (log.lock(), self.session.bgm.as_ref()) else {
            return;
        };
        let commands = d.commands();
        let fresh = commands.count().saturating_sub(log.1) as usize;
        log.1 = commands.count();
        let recent: Vec<_> = commands.recent().copied().collect();
        let mode = self.session.host.world.mode;
        let menu = u8::from(self.session.field_menu_is_open());
        let tick = self.tick_no;
        use legaia_engine_session::audio_director::AudioCommand as C;
        for c in &recent[recent.len().saturating_sub(fresh)..] {
            let (id, kind) = match *c {
                C::SfxDue(id) => (i32::from(id), "queue"),
                C::RingDue(id) => (i32::from(id), "ring"),
                C::SfxNow(id) => (i32::from(id), "now"),
                C::SfxReleaseSustained => (-1, "release"),
                _ => continue,
            };
            let _ = writeln!(log.0, "{tick},{id},{kind},{mode:?},{menu}");
        }
        let _ = log.0.flush();
    }

    /// `config.txt`: what this child really draws and seats with, read off
    /// the live renderer, options and world rather than off its arguments.
    /// The strict pixel score holds under one configuration only
    /// (`legaia_parity::cast_sequence_strict::StrictConfig`).
    fn cast_seq_config(&self, r: &legaia_engine_render::Renderer) -> String {
        let w = &self.session.host.world;
        let mut pinned = self.options_state.clone();
        pinned.pin_retail();
        let names = |v: Vec<&str>| v.join(" ");
        let on = |v: &[(&'static str, bool)]| {
            names(v.iter().filter(|(_, on)| *on).map(|(n, _)| *n).collect())
        };
        let native = r
            .native_resolution()
            .map_or("none".to_string(), |(w, h)| format!("{w}x{h}"));
        let steps = if w.battle.retail_step_track.is_some() {
            "retail"
        } else {
            "engine"
        };
        let rand = match w.battle.retail_rand_track.as_ref() {
            Some(t) if t.covers_every_pass() => "forced",
            Some(_) => "band",
            None => "free",
        };
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        let lines = [
            (
                "retail_session",
                u8::from(self.retail_session()).to_string(),
            ),
            ("psx_mode", u8::from(r.psx_mode()).to_string()),
            ("native", native),
            ("raster", format!("{:?}", r.psx_texel_rule())),
            ("adapter", r.adapter_name()),
            (
                "enhancements",
                on(&[
                    ("dynamic_lighting", r.dynamic_lighting()),
                    ("dyn_shadows", r.dyn_shadows()),
                    ("occlusion_fade", r.occlusion_fade()),
                    ("bloom", r.bloom()),
                    ("ssao", r.ssao()),
                    ("options_off_retail", pinned != self.options_state),
                ]),
            ),
            ("toggles_off_retail", names(w.toggles.retail_deviations())),
            ("cd_timing", format!("{:?}", w.toggles.battle_cd_timing)),
            ("steps", steps.to_string()),
            ("rand", rand.to_string()),
            (
                "strike_deal",
                u8::from(!var("LEGAIA_STRIKE_DEAL").is_empty()).to_string(),
            ),
            ("ambient_env", var("LEGAIA_DIAG_CAST_SEQ_AMBIENT")),
            ("override_env", var("LEGAIA_DIAG_CAST_SEQ_OVERRIDES")),
        ];
        lines
            .into_iter()
            .map(|(k, v)| format!("{k}={v}\n"))
            .collect()
    }

    /// Films one tick (`LEGAIA_DIAG_CAST_SEQ`). Returns whether it drew the
    /// frame into the renderer's ring, which leaves [`Self::present_frame`]
    /// nothing to draw.
    fn capture_cast_sequence_frame<'a>(
        &self,
        r: &legaia_engine_render::Renderer,
        target: &dyn Fn() -> RenderTarget<'a>,
    ) -> bool {
        static REC: std::sync::OnceLock<Option<std::sync::Mutex<CastSeqRecorder>>> =
            std::sync::OnceLock::new();
        let Some(rec) = REC.get_or_init(|| {
            let dir = std::path::PathBuf::from(std::env::var_os("LEGAIA_DIAG_CAST_SEQ")?);
            std::fs::create_dir_all(&dir).ok()?;
            let num = |k: &str, d: u64| {
                std::env::var(k)
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(d)
            };
            #[cfg(not(feature = "oracles"))]
            eprintln!(
                "cast sequence: built without the `oracles` feature - no frame shots \
                 (cargo build -p legaia-engine-shell --features oracles)"
            );
            let mut meta = std::io::BufWriter::new(std::fs::File::create(dir.join("meta.csv")).ok()?);
            use std::io::Write as _;
            let _ = writeln!(
                meta,
                "tick,st7,phase,acting,frames,c6d8,cd,yaw,c87c,fade_white,fade_age,hp0,hp1,hp2,hp3,hp4,hp5,hp6,hp7,shot,rand,drive_seek_arm,drive_poll_arm,drive_busy,fade_level,guard,cost,parts,ghosts,over,work,wash,linked,lk_stage,lk_grid,lk_bodies,lk_ghosts,lk_shadows,lk_fx,lk_sprites,lk_trails,walk,pushes,p_leaf,p_derived,d_units,d_parts,d_walker,d_extra,d_irqs,p_pushed,p_raw,p_kind,p_hud,p_builds,p_trail,p_grounded,g_terms,g_world,pass,rand_in,c_terms"
            );
            let mut cam = std::io::BufWriter::new(std::fs::File::create(dir.join("cam.csv")).ok()?);
            let _ = writeln!(cam, "tick,st7,phase,pitch,yaw,trx,try,trz,fx,fy,fz,c6da,step");
            let mut body = std::io::BufWriter::new(std::fs::File::create(dir.join("body.csv")).ok()?);
            let _ = writeln!(body, "tick,st7,acting,clip,queued,looping,cursor,lx,lz,bx,bz,facing,tlx,tlz,tbx,tbz,tfacing");
            let mut sfx = std::io::BufWriter::new(std::fs::File::create(dir.join("sfx.csv")).ok()?);
            let _ = writeln!(sfx, "tick,st7,phase,id,kind");
            let mut xa = std::io::BufWriter::new(std::fs::File::create(dir.join("xa.csv")).ok()?);
            let _ = writeln!(xa, "tick,st7,phase,clip,channel,dur");
            let mut silent = std::io::BufWriter::new(std::fs::File::create(dir.join("silent.csv")).ok()?);
            let _ = writeln!(silent, "tick,st7,phase,id");
            if self.session.bgm.is_none() {
                eprintln!(
                    "cast sequence: no audio director (--no-audio) - sfx.csv stays empty \
                     (LEGAIA_AUDIO_DETACHED=1 without --no-audio routes audio to no device)"
                );
            }
            Some(std::sync::Mutex::new(CastSeqRecorder {
                cam,
                body,
                sfx,
                xa,
                silent,
                silent_seen: 0,
                sfx_seen: 0,
                every: num("LEGAIA_DIAG_CAST_SEQ_EVERY", 1),
                tail: num("LEGAIA_DIAG_CAST_SEQ_TAIL", 60),
                max: num("LEGAIA_DIAG_CAST_SEQ_MAX", 2000),
                seat: std::env::var("LEGAIA_DIAG_CAST_SEQ_SEAT")
                    .ok()
                    .and_then(|v| v.parse().ok()),
                begin_on_gate: std::env::var("LEGAIA_DIAG_CAST_SEQ_BEGIN").as_deref() == Ok("gate"),
                begin_on_run: std::env::var("LEGAIA_DIAG_CAST_SEQ_BEGIN").as_deref() == Ok("run"),
                dir,
                meta,
                start: None,
                done: None,
                shots: 0,
                end_film: std::env::var("LEGAIA_DIAG_CAST_SEQ_END")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .filter(|&n: &u64| n > 0),
                end_acting: None,
                end_csv: None,
            }))
        }) else {
            return false;
        };
        let Ok(mut rec) = rec.lock() else {
            return false;
        };
        // The cues the director was handed since the last tick: the due
        // halves (`SfxDue` off the delay scheduler, `RingDue` off the retail
        // ring, `SfxNow` a blip), read before any early return so a cue
        // before the cast never lands on its first tick.
        let mut due: Vec<(i32, &'static str)> = Vec::new();
        let mut clips: Vec<(u32, u32, u32)> = Vec::new();
        let mut bgm_starts: Vec<u16> = Vec::new();
        let mut silent: Vec<i16> = Vec::new();
        if let Some(d) = self.session.bgm.as_ref() {
            let log = d.silent_ring();
            let fresh = log.count().saturating_sub(rec.silent_seen) as usize;
            rec.silent_seen = log.count();
            let recent: Vec<i16> = log.recent().copied().collect();
            silent.extend_from_slice(&recent[recent.len().saturating_sub(fresh)..]);
        }
        if let Some(d) = self.session.bgm.as_ref() {
            let log = d.commands();
            let fresh = log.count().saturating_sub(rec.sfx_seen);
            rec.sfx_seen = log.count();
            let recent: Vec<_> = log.recent().copied().collect();
            if fresh as usize > recent.len() {
                eprintln!("cast sequence: {fresh} audio commands in one tick, the oldest unread");
            }
            use legaia_engine_session::audio_director::AudioCommand as C;
            for c in &recent[recent.len().saturating_sub(fresh as usize)..] {
                match *c {
                    C::SfxDue(id) => due.push((i32::from(id), "queue")),
                    C::RingDue(id) => due.push((i32::from(id), "ring")),
                    C::SfxNow(id) => due.push((i32::from(id), "now")),
                    C::XaClip(clip, channel, dur) => clips.push((clip, channel, dur)),
                    C::BgmStart(id) | C::BgmStartOwned(id) => bgm_starts.push(id),
                    _ => {}
                }
            }
        }
        let w = &self.session.host.world;
        // An end film runs on past the battle, once it has its Done band.
        let past_battle = w.mode != SceneMode::Battle;
        if past_battle && !(rec.end_film.is_some() && rec.done.is_some()) {
            return false;
        }
        let st = w.battle_ctx.action_state;
        // The engine packs the party ahead of the monsters; retail seats the
        // party on `0..=2` and the monsters from `3`. The recorder speaks
        // retail's seats, the numbering the retail side writes.
        let pc = w.party.party_count.clamp(1, 3) as usize;
        let seat_of = |i: usize| if i < pc { i } else { 3 + i - pc };
        let acting = seat_of(usize::from(w.battle_ctx.active_actor)) as u8;
        let tick = self.tick_no;
        let start = match rec.start {
            Some(s) => s,
            None if rec.begin_on_gate => {
                if !self.capture_gate_met() {
                    // `LEGAIA_DIAG_CAST_SEQ_PRE=1`: the acting seat's walk-in
                    // up to the gate, one line a tick in the attack band (the
                    // engine half of the probe's `pre.csv`).
                    if std::env::var_os("LEGAIA_DIAG_CAST_SEQ_PRE").is_some()
                        && (0x0C..=0x20).contains(&st)
                        && let Some(a) = w.actors.get(usize::from(w.battle_ctx.active_actor))
                    {
                        let p = a.battle_animation.as_ref();
                        let t = w.actors.get(usize::from(a.battle.active_target));
                        eprintln!(
                            "cast sequence pre: {tick},{st},{acting},{},{},{},{},{},{},{},{},{},{},{},{}",
                            a.battle.current_anim,
                            a.battle.queued_anim,
                            a.battle.flag_bits.0,
                            p.map_or(-1, |p| i32::from(p.cursor_sixteenths())),
                            a.move_state.world_x,
                            a.move_state.world_z,
                            a.battle.facing_angle,
                            t.map_or(0, |t| t.move_state.world_x),
                            t.map_or(0, |t| t.move_state.world_z),
                            w.battle.camera.as_ref().map_or(-1, |c| c.action_yaw_base()),
                            w.battle.frame_clock.step,
                            a.battle.strike_index,
                        );
                    }
                    return false;
                }
                eprintln!("cast sequence: the capture's gate at tick {tick} (seat {acting})");
                rec.start = Some(tick);
                CAST_SEQ_STARTED.store(true, std::sync::atomic::Ordering::Relaxed);
                tick
            }
            None if rec.begin_on_run => {
                // A run the roll refused (`0x65` with the could-not-escape
                // outcome, `ctx + 0x189`) heads back to the round; the drive
                // taps Run again. The roll's two `rand()` draws are the
                // stream's, which the replay does not carry to retail's.
                if st != 0x65 || w.battle_ctx.absorbed_seru == 0 {
                    return false;
                }
                eprintln!("cast sequence: granted flee at tick {tick}");
                rec.start = Some(tick);
                CAST_SEQ_STARTED.store(true, std::sync::atomic::Ordering::Relaxed);
                tick
            }
            None if w.battle.film_begins_on(st) && rec.seat.is_none_or(|s| s == acting) => {
                eprintln!("cast sequence: cast begin at tick {tick} (seat {acting})");
                rec.start = Some(tick);
                CAST_SEQ_STARTED.store(true, std::sync::atomic::Ordering::Relaxed);
                tick
            }
            None => return false,
        };
        // `0x65`: the Spikefish flute's flee leaves the band for the run band.
        if rec.done.is_none() && matches!(st, 0x50 | 0x51 | 0x5A | 0x65) {
            eprintln!("cast sequence: done band at tick {tick} (state 0x{st:02X})");
            rec.done = Some(tick);
            if rec.end_film.is_some() {
                END_FILM_DONE.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        // The port arms the next actor's turn on the pass retail's gate runs
        // on, so that pass reads `Begin` where the recording reads `0x5A`.
        // Without the gate's row the scorer pairs the round's last `0x5A`
        // with the first, and every action between the two goes unpaired.
        let st = if st == 0 && rec.done.is_some() {
            0x5A
        } else {
            st
        };
        // An end film's state and seat columns from the end signal on, and
        // its `end.csv` row.
        let (st, acting) = if rec.end_film.is_some() && rec.done.is_some() {
            use legaia_engine_battle::victory::VictoryPhase as P;
            use legaia_engine_battle_vm::battle_action::BattleEndCause as C;
            let seq = w.battle.victory.as_ref();
            // A party wipe's way to the title: the hold is retail's modes
            // `2` and `0x16` (the world parked on the battle under the held
            // black), and the title is the front end's. The world leaves the
            // battle on the exit fade's last pass (`game_over_hold`, retail's
            // mode `2` store at `0x43`) and the host takes the hold on the
            // next tick's poll; that tick is the return's, not the action
            // state's.
            let wipe_hold = matches!(self.boot_ui, BootUiState::GameOver(_)) || w.game_over_hold;
            let title_up = matches!(self.boot_ui, BootUiState::FrontEnd(_));
            let state = if wipe_hold {
                end_film_mark(0, tick);
                if end_film_mark(2, tick) {
                    eprintln!("cast sequence: battle left at tick {tick} (party wipe)");
                }
                0xE8
            } else if past_battle && title_up {
                if end_film_mark(3, tick) {
                    eprintln!("cast sequence: title at tick {tick}");
                }
                0xEA
            } else if past_battle {
                end_film_mark(0, tick);
                if end_film_mark(2, tick) {
                    eprintln!("cast sequence: battle left at tick {tick} ({:?})", w.mode);
                }
                // The return's MAIN INIT hold is still game mode `2` on
                // retail's side: the field starts when it is spent.
                if matches!(w.mode, SceneMode::Field | SceneMode::WorldMap)
                    && !w.game_over
                    && w.field_init_hold == 0
                {
                    if end_film_mark(3, tick) {
                        eprintln!("cast sequence: field at tick {tick}");
                    }
                    0xE9
                } else {
                    0xE8
                }
            } else if let Some(seq) = seq {
                if end_film_mark(0, tick) {
                    eprintln!("cast sequence: end signal at tick {tick} ({:?})", seq.cause);
                    rec.end_acting = Some(acting);
                }
                match (seq.cause, seq.phase) {
                    (C::Escaped, _) => 0xE4,
                    (_, P::Loading { .. }) if seq.side_band_request_up() => 0xE0,
                    (_, P::Loading { .. }) => 0xE1,
                    (_, P::Results { .. }) => {
                        if end_film_mark(1, tick) {
                            eprintln!("cast sequence: results frame at tick {tick}");
                        }
                        0xE2
                    }
                    (_, P::Exit { .. }) => 0xE3,
                }
            } else {
                st
            };
            if rec.end_csv.is_none() {
                use std::io::Write as _;
                rec.end_csv = std::fs::File::create(rec.dir.join("end.csv")).ok().map(|f| {
                    let mut f = std::io::BufWriter::new(f);
                    let _ = writeln!(f, "tick,state,mode,cause,phase,hold,pose,seat,step,rand,bgm,bgm_start,fade_kind,fade_level,fade_age,round");
                    f
                });
            }
            let (phase, hold) = match seq.map(|s| s.phase) {
                Some(P::Loading { frames_left }) => (0, i32::from(frames_left)),
                Some(P::Results { hold }) => (1, i32::from(hold)),
                Some(P::Exit { phase }) => (i32::from(phase), -1),
                None => (-1, -1),
            };
            let row = format!(
                "{tick},{state},{:?},{},{phase},{hold},{},{},{},{},{},{},{},{}",
                w.mode,
                seq.map_or_else(|| "-".to_string(), |s| format!("{:?}", s.cause)),
                seq.and_then(|s| s.pose_id).map_or(-1, i32::from),
                seq.map_or(-1, |s| s.pose_actor as i32),
                // The field's own step once the fight is left, as the
                // recording's column reads the one global throughout.
                if state == 0xE9 {
                    w.clock.frame_step
                } else {
                    w.battle.pass_step()
                },
                w.rng_state,
                w.audio.current_bgm.map_or(-1, i32::from),
                bgm_starts
                    .iter()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join(";"),
                // The screen fade, whatever its kind: kind, brightest
                // channel, vsyncs since its load.
                w.presentation.fade.as_ref().map_or_else(
                    || "-1,-1,-1".to_string(),
                    |f| format!(
                        "{},{},{}",
                        f.kind,
                        f.rgb().into_iter().max().unwrap_or(0),
                        f.age_vsyncs()
                    )
                ),
                w.battle_mode(),
            );
            if let Some(f) = rec.end_csv.as_mut() {
                use std::io::Write as _;
                let _ = writeln!(f, "{row}");
                let _ = f.flush();
            }
            (state, rec.end_acting.unwrap_or(acting))
        } else {
            (st, acting)
        };
        // The shots crop and box-filter through the parity crate's compared
        // frame (`retail_compare_image`), so they need the `oracles` feature;
        // without it the recorder writes `meta.csv` / `cam.csv` only.
        #[cfg_attr(not(feature = "oracles"), allow(unused_mut))]
        let mut shot = String::new();
        #[cfg_attr(not(feature = "oracles"), allow(unused_mut))]
        let mut kept = false;
        #[cfg(not(feature = "oracles"))]
        let _ = (r, target);
        #[cfg(feature = "oracles")]
        if (tick - start).is_multiple_of(rec.every) && rec.shots < rec.max {
            diag_stage_effects(r, target, tick);
            // A frame the coming ones build on is drawn into the kept target
            // and read from there: once, and not presented.
            let on_kept = (capture_child_skips_present()
                && !cast_seq_settled()
                && self.session.host.world.battle_frame_ring_keep())
            .then(|| r.capture_kept_frame(target))
            .flatten();
            kept = on_kept.is_some();
            let capture = match on_kept {
                Some(img) => img,
                None if cast_seq_settled() => r.capture_rgba_settled(target),
                None => r.capture_rgba_opaque(target),
            };
            match capture.and_then(|img| {
                legaia_parity::retail_compare_image::Frame::from_engine_capture(
                    &img.rgba,
                    img.width as usize,
                    img.height as usize,
                )
            }) {
                Ok(f) => {
                    let name = format!("e_{tick:05}.png");
                    let rgba: Vec<u8> = f
                        .rgb
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .flat_map(|p| [p[0], p[1], p[2], 255])
                        .collect();
                    let img = CaptureImage {
                        rgba,
                        width: legaia_parity::retail_compare_image::FRAME_W as u32,
                        height: legaia_parity::retail_compare_image::FRAME_H as u32,
                    };
                    match write_recorder_png(&rec.dir.join(&name), &img) {
                        Ok(()) => {
                            rec.shots += 1;
                            crate::window::film_host::note_shot(tick, &rec.dir.join(&name));
                            shot = name;
                        }
                        Err(e) => eprintln!("cast sequence: write {name}: {e:#}"),
                    }
                }
                Err(e) => eprintln!("cast sequence: capture at tick {tick}: {e:#}"),
            }
        }
        let mut hp = vec!["-1".to_string(); 8];
        for (i, a) in w.actors.iter().enumerate().take(pc + 5) {
            if let Some(slot) = hp.get_mut(seat_of(i)) {
                *slot = a.battle.hp.to_string();
            }
        }
        // `fade_level`: the fade colour's brightest channel on this tick, the
        // oracle's cue that the screen shows the fade (`cast_sequence`'s
        // `FADE_FRAMES_BACK`).
        let (fade_white, fade_age, fade_level) = w
            .presentation
            .fade
            .as_ref()
            .filter(|f| f.kind == 1)
            .map_or((-1, -1, -1), |f| {
                (
                    i32::from(f.target_rgb()[0] == 0xFF),
                    i32::from(f.age_vsyncs()),
                    i32::from(f.rgb().into_iter().max().unwrap_or(0)),
                )
            });
        let accum = w
            .battle
            .camera
            .as_ref()
            .map_or(-1, |c| i64::from(c.close_up_accum()));
        // The module's CD-seek wait (`World::arm_module_drive`): its seek and
        // poll arms and the vsyncs the modelled drive still owes, `-1` for a
        // module with no seek-and-poll pair. The oracle's pairing reads the
        // wait's window off these (`cast_sequence::DriveWait`).
        let (seek_arm, poll_arm, busy) = w.casting.drive_arms.map_or((-1, -1, -1), |(a, _)| {
            (
                i32::from(a.seek_arm),
                i32::from(a.poll_arm),
                w.casting.drive.busy as i32,
            )
        });
        // `guard`: the party seats in the Spirit stance (`+0x1DE == 4`) as a
        // `;` list, `-` for none - the probe's `guard=` read per tick.
        let guard = {
            let g: Vec<String> = (0..3)
                .filter(|&s| w.battle.guarding.get(s).copied().unwrap_or(false))
                .map(|s| s.to_string())
                .collect();
            if g.is_empty() {
                "-".to_string()
            } else {
                g.join(";")
            }
        };
        // `over`: `1` on a tick past its battle frame's step, a vsync the
        // frame overran (`BattleFrameClock::span_extra`). Its timers drained
        // no game time there, so the oracle's engine clock skips it as it
        // skips retail's slow vsyncs (`cast_sequence::Side::live_clock`).
        let over = {
            let fc = &w.battle.frame_clock;
            u8::from(fc.ticks_into_frame(w.clock.display_frames) >= u64::from(fc.step.max(1)))
        };
        if tick == start {
            let _ = std::fs::write(rec.dir.join("config.txt"), self.cast_seq_config(r));
        }
        use std::io::Write as _;
        let _ = writeln!(
            rec.meta,
            "{tick},{st},{},{acting},{},{},{},{},{accum},{fade_white},{fade_age},{},{shot},{},{seek_arm},{poll_arm},{busy},{fade_level},{guard},{},{},{},{over},{},{},{},{},{},{},{},{},{}",
            w.casting.module_phase,
            w.clock.display_frames,
            w.battle_ctx.frame_timer,
            w.casting.module_cam.countdown.0,
            w.casting.module_cam.yaw_base,
            hp.join(","),
            w.rng_state,
            w.battle.frame_cost_ring.newest(),
            w.battle_frame_load().0,
            w.battle_frame_load().1,
            w.battle.frame_work,
            {
                let p = &w.casting.module_pres;
                if p.wash_live && p.wash.armed() {
                    i32::from(p.wash.mode)
                } else {
                    -1
                }
            },
            w.battle.linked_polys.map_or(-1, i64::from),
            // The census by class (`battle_link_census::LinkCount`), for
            // fitting a frame-cost term per class.
            {
                let c = &self.session.host.battle_link_last;
                format!(
                    "{},{},{},{},{},{},{},{}",
                    c.stage, c.grid, c.bodies, c.ghosts, c.shadows, c.effects, c.sprites, c.trails
                )
            },
            // The effect walker's price on the newest priced pass.
            w.battle.effect_walk_cost,
            // Both pricings of the newest push's census
            // (`BattleState::price_diag`), its derived terms in cycles.
            w.battle.price_diag.map_or_else(
                || "-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,0,-1,,".to_string(),
                |(n, leaf, derived, t)| format!(
                    "{n},{leaf},{derived},{},{},{},{},{},{},{},{},{},{},{},{}",
                    t.units,
                    t.parts,
                    t.walker,
                    t.extra,
                    t.irqs,
                    w.battle.shadow_cost,
                    w.battle.push_diag.0,
                    w.battle.push_diag.1,
                    w.battle.leaf_terms_diag.0,
                    w.battle.leaf_terms_diag.1,
                    w.battle.leaf_terms_diag.2,
                    // The grounded pricing of the same census and its terms
                    // in cycles (`grounded_cost::GroundedTerms::columns`).
                    w.battle.grounded_diag.map_or_else(
                        || "-1,,".to_string(),
                        |(g, t, gw)| {
                            let hs = w.battle.hud_surfaces.unwrap_or_default();
                            format!(
                                "{g},{},{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{}",
                                t.columns().map(|c| c.to_string()).join(";"),
                                gw.actors,
                                gw.party,
                                gw.parts,
                                gw.hud_packets,
                                gw.walker.live_sweeps,
                                gw.walker.masters,
                                gw.walker.spawns,
                                gw.walker.child_waits,
                                gw.walker.advances,
                                gw.walker.overruns,
                                gw.walker.drawn,
                                gw.spawned,
                                u8::from(gw.side_band_read),
                                gw.morph_stage[0],
                                gw.morph_stage[1],
                                gw.morph_stage[2],
                                hs.panels,
                                u8::from(hs.readout),
                                hs.readout_numerals,
                                // The side-band slot's sectors: `-1` with no
                                // slot timed, `0` on its issuing pass, else
                                // the first sector's place in the frame in
                                // thousandths of a vsync, `1` at the least.
                                gw.side_band_slot.map_or(-1, |s| match (s.issues, s.second_sector) {
                                    (true, _) => 0,
                                    (_, Some(c)) => (c * 1000 / 564_480).max(1),
                                    (_, None) => -2,
                                }),
                                // The score calc of the frame's first three
                                // blanks, cycles; `-1` with no count.
                                gw.blank_score[0].map_or(-1, i64::from),
                                gw.blank_score[1].map_or(-1, i64::from),
                                gw.blank_score[2].map_or(-1, i64::from),
                                // The frame's own CD commands, cycles.
                                gw.cd_command_cycles,
                                gw.living,
                                gw.drawn,
                                gw.ticked,
                                // The parts by path: their work, the halts,
                                // the effect script's seats, the commits'
                                // range polls and the numerals drawn.
                                gw.part_paths.map_or_else(
                                    || "-1;0;0;0;0".to_string(),
                                    |p| format!(
                                        "{};{};{};{};{}",
                                        p.work.cycles,
                                        p.work.halts,
                                        p.work.cues,
                                        p.work.polls,
                                        p.numerals
                                    )
                                )
                            )
                        }
                    )
                )
            ),
            // The battle pass this tick belongs to and the `rand()` word it
            // opened on: the oracle's draw ledger (`cast_sequence_strict`).
            w.battle.pass_draw_frame.map_or(-1, |f| f as i64),
            w.battle.pass_rand_in,
            // The same census on the console clock, term by term, in cycles
            // (`console_cost::work_terms`).
            w.battle.console_diag.map_or_else(String::new, |t| {
                t.map(|c| c.to_string()).join(";")
            }),
        );
        // `units.csv`: the census's count of the frame by the derived
        // pricing's units (`derived_cost::DerivedUnits`), beside `meta.csv`'s
        // links, for holding the derived price against retail's frames.
        {
            use std::io::Write as _;
            let path = rec.dir.join("units.csv");
            let fresh = !path.exists();
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
            {
                if fresh {
                    let _ = writeln!(
                        f,
                        "tick,st7,phase,tris_linked,tris_off,tris_culled,quads_linked,quads_off,quads_culled,objects,bodies,body_objects,ghosts,ghost_objects,grid_cells,builds,segments,trails,floor_clip,stage_linked,stage_off,stage_culled,stage_near,body_linked,body_off,body_culled,body_near,fc_kept,fc_some,fc_none,leaves,g_census"
                    );
                }
                let lc = &self.session.host.battle_link_last;
                let u = lc.units;
                let p = u.prims;
                let fates = |t: &legaia_engine_battle_loop::derived_cost::PrimTally| {
                    format!(
                        "{},{},{},{}",
                        t.tris_linked + t.quads_linked,
                        t.tris_off_screen + t.quads_off_screen,
                        t.tris_culled + t.quads_culled,
                        t.near_culled
                    )
                };
                let _ = writeln!(
                    f,
                    "{tick},{st},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    w.casting.module_phase,
                    p.tris_linked,
                    p.tris_off_screen,
                    p.tris_culled,
                    p.quads_linked,
                    p.quads_off_screen,
                    p.quads_culled,
                    u.objects,
                    u.bodies,
                    u.body_objects,
                    u.ghosts,
                    u.ghost_objects,
                    u.grid_cells.map_or(-1, i64::from),
                    u.builds,
                    u.build_segments,
                    u.trail_packets,
                    u.floor_clip_prims,
                    fates(&lc.stage_tally),
                    fates(&lc.body_tally),
                    lc.floor_clip_fates[0],
                    lc.floor_clip_fates[1],
                    lc.floor_clip_fates[2],
                    p.leaves
                        .iter()
                        .flatten()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(";"),
                    format_args!(
                        "{};{};{};{};{};{};{}",
                        p.path_cycles,
                        p.groups,
                        u.grounded.draw_cycles,
                        u.grounded.decode_cycles,
                        u.grounded.shadow_builds,
                        u.grounded.ghost_draws,
                        p.bank2_saved_cycles
                    ),
                );
            }
        }
        // `LEGAIA_DIAG_HUD=1`: `hud.csv`, the battle HUD's retained surfaces a
        // tick (the roster panels, the readout bar, the multi readout, the
        // move name, the plaque, the message bar and banner), beside the
        // frame cost: retail's template tick `FUN_8004DA00` links their packets.
        if std::env::var_os("LEGAIA_DIAG_HUD").is_some() {
            use legaia_engine_battle_hud as bh;
            use std::io::Write as _;
            let path = rec.dir.join("hud.csv");
            let fresh = !path.exists();
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
            {
                if fresh {
                    let _ = writeln!(
                        f,
                        "tick,st7,panels,readout,multi,move,plaque,target,msgbar,banner"
                    );
                }
                let len = |s: Option<String>| s.map_or(-1, |s| s.chars().count() as i64);
                let _ = writeln!(
                    f,
                    "{tick},{},{},{},{},{},{},{},{},{}",
                    w.battle_ctx.action_state,
                    u8::from(bh::battle_panels_visible(w)),
                    bh::battle_readout_bar_slot(w).map_or(-1, i64::from),
                    bh::battle_multi_readout_rows(w, false).map_or(-1, |r| r.len() as i64),
                    len(bh::battle_move_name(w)),
                    len(bh::battle_active_actor(w).map(|a| a.1)),
                    len(bh::battle_target_plaque(w).map(|a| a.0)),
                    len(bh::battle_message_bar(w)),
                    len(bh::battle_banner_message(w)),
                );
            }
        }
        // `LEGAIA_DIAG_CAST_BODIES=1`: `bodies.csv`, every battle body a tick
        // (tick, seat, monster flag, drawn, triangles, raw position, radius,
        // HP, view depth, near-reject verdict, heading, body pair): what a frame-cost term reads of the shot beside `cam.csv`'s
        // pose and `LEGAIA_DIAG_GPU_COST`'s linked polygons.
        if std::env::var_os("LEGAIA_DIAG_CAST_BODIES").is_some() {
            use std::io::Write as _;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(rec.dir.join("bodies.csv"))
            {
                for (i, a) in w.actors.iter().enumerate() {
                    if !a.active {
                        continue;
                    }
                    let drawn = a.battle.render_color != 0 || a.battle.render_flag == 0;
                    let tris: u32 = match a.battle_monster_id {
                        Some(m) => a
                            .battle_body_triangles
                            .filter(|&(id, _)| id == m)
                            .map_or(0, |(_, t)| u32::from(t)),
                        None => a.battle_object_triangles.as_deref().map_or(0, |o| {
                            let d = a.battle_drawn_objects.as_deref();
                            o.iter()
                                .enumerate()
                                .filter(|&(k, _)| {
                                    d.is_none_or(|d| d.get(k).copied().unwrap_or(false))
                                })
                                .map(|(_, &t)| u32::from(t))
                                .sum()
                        }),
                    };
                    // Last, the node's view depth under this tick's pose and
                    // whether the dispatcher's near reject lets it draw.
                    let pose = w.battle_cam_pose();
                    let view_z = legaia_engine_camera::projection::battle_view_depth(
                        &pose,
                        legaia_engine_camera::projection::BATTLE_WORLD_SCALE,
                        [
                            f32::from(a.move_state.world_x),
                            f32::from(a.move_state.world_y),
                            f32::from(a.move_state.world_z),
                        ],
                    ) as i32;
                    let _ = writeln!(
                        f,
                        "{tick},{i},{},{},{tris},{},{},{},{},{},{view_z},{},{},{},{}",
                        u8::from(a.battle_monster_id.is_some()),
                        u8::from(drawn),
                        a.move_state.world_x,
                        a.move_state.world_y,
                        a.move_state.world_z,
                        a.battle.render_radius.unwrap_or(-1),
                        a.battle.hp,
                        u8::from(w.battle_body_dispatched(i, &pose)),
                        a.battle.facing_angle,
                        a.battle.seat.map_or(0, |s| s.0),
                        a.battle.seat.map_or(0, |s| s.1),
                    );
                }
            }
        }
        // `LEGAIA_DIAG_CAST_VRAM_AT=<tick>[,<tick>..]`: the battle VRAM at
        // those ticks (`vram_<tick>.bin`, 1 MiB BGR555), for a byte comparison
        // with a retail recording's `sstate_vram.py` image.
        if std::env::var("LEGAIA_DIAG_CAST_VRAM_AT")
            .is_ok_and(|v| v.split(',').any(|t| t.trim() == tick.to_string()))
            && let Some(v) = self.battle_vram.as_ref()
        {
            let _ = std::fs::write(rec.dir.join(format!("vram_{tick}.bin")), v.as_bytes());
        }
        // `LEGAIA_DIAG_CAST_WASH=1`: `wash.csv`, the resident module's colour
        // wash block each tick (`ctx[+0x27A..+0x286]`, `+0x32A`, `+0x32C`):
        // tick, live, alpha, amplitude, height, mode, u base, v base, scroll,
        // scroll rate; then the stage's stored ambient (`0x8007B7B0`) and
        // the backdrop pair's cue weight. A retail RAM image reads the same
        // bytes.
        if std::env::var_os("LEGAIA_DIAG_CAST_WASH").is_some()
            && let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(rec.dir.join("wash.csv"))
        {
            let p = &w.casting.module_pres;
            let _ = writeln!(
                f,
                "{tick},{},{},{},{},{},{},{},{},{},{:02x}{:02x}{:02x},{}",
                u8::from(p.wash_live),
                p.wash.alpha,
                p.wash.amplitude,
                p.wash.height,
                p.wash.mode,
                p.wash.u_base,
                p.wash.v_base,
                p.wash.scroll,
                p.wash.scroll_rate,
                w.battle.ambient_stored[0],
                w.battle.ambient_stored[1],
                w.battle.ambient_stored[2],
                w.battle.backdrop_cue,
            );
        }
        // Beside it, `fxpool.csv`: every live child of the effect pool
        // (`_DAT_8007BD30`) each tick - slot, frame count and cursor, the
        // integer position - the engine half of the probe's file of the
        // same name: where the burning bodies' puffs sit.
        if std::env::var_os("LEGAIA_DIAG_CAST_PARTS").is_some()
            && let Ok(f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(rec.dir.join("fxpool.csv"))
        {
            let mut f = std::io::BufWriter::new(f);
            for (i, c) in w.effect_pool.children.iter().enumerate() {
                if c.frame_count == 0 {
                    continue;
                }
                let _ = writeln!(
                    f,
                    "{tick},{i},{},{},{},{},{},{}",
                    c.frame_count,
                    c.frame_cursor,
                    c.pos[0] >> 8,
                    c.pos[1] >> 8,
                    c.pos[2] >> 8,
                    c.anim_id,
                );
            }
        }
        // And `creature_tint.csv`: the summon creature's tint words each
        // tick - its colour word `+0x04`, render flag `+0x21C`, the tint
        // pass's `+0x74` / `+0x78` and whether the draw takes that cue - the
        // engine half of the probe's `tint.csv` seat 7 beside a RAM image's
        // node words.
        if std::env::var_os("LEGAIA_DIAG_CAST_PARTS").is_some()
            && let Some(slot) = w.casting.summon_actor_slot.map(usize::from)
            && let Some(a) = w.actors.get(slot)
            && let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(rec.dir.join("creature_tint.csv"))
        {
            let pose = w.battle_draw_pose();
            let plan = w.battle_actor_draw_plan(
                slot,
                Some(&pose),
                legaia_engine_camera::projection::BATTLE_WORLD_SCALE,
                self.battle_stage_outdoor,
            );
            let _ = writeln!(
                f,
                "{tick},{:#010x},{},{:#08x},{:#06x},{},{}",
                a.battle.render_color,
                a.battle.render_flag,
                plan.as_ref().map_or(0, |p| p.tint.colour),
                plan.as_ref().map_or(0, |p| p.tint.weight),
                plan.as_ref()
                    .is_some_and(|p| p.tint_cue_applies(a.battle.render_flag)),
                plan.as_ref().map_or(0, |p| p.view_z),
            );
        }
        // And `pose.csv`: the summon creature's playing pose each tick - its
        // cursor, live pair, facing and every stream part's translation, the
        // engine half of the probe's `--pose-objects`. `LEGAIA_POSE_OBJECTS_SLOT`
        // names another actor slot (a struck party member), as it does the
        // probe's.
        let pose_slot = std::env::var("LEGAIA_POSE_OBJECTS_SLOT")
            .ok()
            .and_then(|v| v.parse::<usize>().ok());
        if std::env::var_os("LEGAIA_DIAG_CAST_PARTS").is_some()
            && let Some(slot) = pose_slot.or(w.casting.summon_actor_slot.map(usize::from))
            && let Some(objs) = w.battle_stream_pose_translations(slot)
            && let Some(a) = w.actors.get(slot)
            && let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(rec.dir.join("pose.csv"))
        {
            let objs: Vec<String> = objs
                .iter()
                .map(|t| format!("{}:{}:{}", t[0], t[1], t[2]))
                .collect();
            let _ = writeln!(
                f,
                "{tick},{},{},{},{},{},{},{}",
                a.battle_animation
                    .as_ref()
                    .map_or(-1, |p| i32::from(p.cursor_sixteenths())),
                a.move_state.world_x,
                a.move_state.world_y,
                a.move_state.world_z,
                a.battle.facing_angle,
                objs.len(),
                objs.join(" "),
            );
        }
        // `LEGAIA_DIAG_CAST_PARTS=1`: every live part of the cast's scene
        // graph each tick (`parts.csv`) - its record, draw words and
        // channels, the engine half of a part-pool side-by-side.
        if std::env::var_os("LEGAIA_DIAG_CAST_PARTS").is_some()
            && let Some(sc) = w.casting.active_summon.as_ref()
            && let Ok(f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(rec.dir.join("parts.csv"))
        {
            let mut f = std::io::BufWriter::new(f);
            for (i, part) in sc.parts.iter().enumerate() {
                let st = &part.state;
                let h = |o: usize| st.actor_u16(o) as i16;
                let _ = writeln!(
                    f,
                    "{tick},{i},{},{},{:#010x},{},{:#06x},{:#06x},{:#010x},{:#010x},{},{},{},{},{},{},{},{},{},{:#06x},{},{:#06x},{:#06x},{:#06x},{:#06x},{},{:#010x},{},{},{},{},{},{},{},{},{},{},{},{},{},{:#06x},{:#06x}",
                    part.model_sel,
                    u8::from(part.finished),
                    st.field_74,
                    st.field_78,
                    st.actor_u16(0x56),
                    st.actor_u16(0x9E),
                    u32::from(st.actor_u16(0xA0)) | u32::from(st.actor_u16(0xA2)) << 16,
                    u32::from(st.actor_u16(0xA4)) | u32::from(st.actor_u16(0xA6)) << 16,
                    h(0xB4),
                    h(0xB6),
                    h(0xB8),
                    h(0xBA),
                    st.world_x,
                    st.world_y,
                    st.world_z,
                    st.move_substate,
                    st.field_72,
                    st.field_52,
                    st.actor_u16(0x9C) as i16,
                    st.actor_u16(0xA8),
                    st.actor_u16(0xAC),
                    st.actor_u16(0xB0),
                    st.actor_u16(0xB2),
                    legaia_engine_effects::effect_default_arm::default_arm_vram_mesh(st)
                        .map_or(0, |m| m.positions.len()),
                    part.tag.unwrap_or(0),
                    st.flags,
                    st.render_24,
                    st.render_26,
                    st.render_28,
                    st.field_7a,
                    st.tween_src_x,
                    st.tween_src_y,
                    st.tween_src_z,
                    st.field_9c,
                    h(0xBC),
                    h(0xBE),
                    h(0xC8),
                    h(0xCA),
                    st.actor_u16(0xAA),
                    st.actor_u16(0xAE),
                );
            }
        }
        // `fxparts.csv` beside it (no header): every live part of the
        // battle's other scene graphs - `tick,scene,index,finished,flags,
        // u0 (+0xA8),x,y,z,tag,colour (+0x74),level (+0x78),kind (+0x56),
        // +0xA0,+0xA4, render mode +0x5A, HSV adds +0x90..+0x94, their rates
        // +0x96..+0x9A, gate +0x9C, VM PC, wait +0x54` with scene `m` (move FX), `a<n>` (effect-script
        // action FX) or `s` (stage) - so a melee burst's lifetime reads
        // part by part against the probe's `parts.csv`.
        if std::env::var_os("LEGAIA_DIAG_CAST_PARTS").is_some()
            && let Ok(f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(rec.dir.join("fxparts.csv"))
        {
            let mut f = std::io::BufWriter::new(f);
            let c = &w.casting;
            let scenes = c
                .active_move_fx
                .iter()
                .map(|s| ("m".to_string(), s))
                .chain(
                    c.active_action_fx
                        .iter()
                        .enumerate()
                        .map(|(n, s)| (format!("a{n}"), s)),
                )
                .chain(c.stage_fx.iter().map(|s| ("s".to_string(), s)));
            for (name, sc) in scenes {
                for (i, part) in sc.parts.iter().enumerate() {
                    let st = &part.state;
                    let _ = writeln!(
                        f,
                        "{tick},{name},{i},{},{:#06x},{:#06x},{},{},{},{:#010x},{:#010x},{},{},{:#010x},{:#010x},{},{},{},{},{},{},{},{},{},{}",
                        u8::from(part.finished),
                        st.flags,
                        st.actor_u16(0xA8),
                        st.world_x,
                        st.world_y,
                        st.world_z,
                        part.tag.unwrap_or(0),
                        st.field_74,
                        st.field_78,
                        st.actor_u16(0x56),
                        u32::from(st.actor_u16(0xA0)) | u32::from(st.actor_u16(0xA2)) << 16,
                        u32::from(st.actor_u16(0xA4)) | u32::from(st.actor_u16(0xA6)) << 16,
                        st.move_submode,
                        st.tween_src_x,
                        st.tween_src_y,
                        st.tween_src_z,
                        st.tween_scale_x,
                        st.tween_scale_y,
                        st.tween_scale_z,
                        st.field_9c,
                        st.pc,
                        st.wait_timer,
                    );
                }
            }
        }
        // With the ring stood on the state's own at the gate
        // (`LEGAIA_DIAG_FILM_CUE_RING`), what the gate tick itself drained is
        // the replay's lead-in: retail had played it before the state, and a
        // cue the state still held comes due on the next tick.
        if rec.start == Some(tick) && std::env::var_os("LEGAIA_DIAG_FILM_CUE_RING").is_some() {
            due.clear();
        }
        for (id, kind) in &due {
            let _ = writeln!(
                rec.sfx,
                "{tick},{st},{},{id},{kind}",
                w.casting.module_phase
            );
        }
        for id in &silent {
            let _ = writeln!(rec.silent, "{tick},{st},{},{id}", w.casting.module_phase);
        }
        for (clip, channel, dur) in &clips {
            let _ = writeln!(
                rec.xa,
                "{tick},{st},{},{clip},{channel},{dur}",
                w.casting.module_phase
            );
        }
        // The live camera pose each tick (`cam.csv`), the series the retail
        // probe writes beside it: a module shot's tween reads off it.
        // Outside a battle the same globals are the field camera's
        // (`0x8007B790/92`, `0x800840B8..C0`), which the probe goes on
        // reading through an end film's return load and field.
        if w.mode != SceneMode::Battle {
            let g = &self.session.camera.globals;
            // The focus is stored negated in X and Z; the probe writes it
            // back the right way round.
            let (a, tr, f) = (g.angles(), g.tr_eye(), g.focus_stored());
            let _ = writeln!(
                rec.cam,
                "{tick},{st},{},{},{},{},{},{},{},{},{},-1,{}",
                w.casting.module_phase,
                a[0].rem_euclid(4096),
                a[1].rem_euclid(4096),
                tr[0],
                tr[1],
                tr[2],
                -f[0],
                f[1],
                -f[2],
                w.clock.frame_step,
            );
        } else {
            let p = w.battle_cam_pose();
            let _ = writeln!(
                rec.cam,
                "{tick},{st},{},{},{},{},{},{},{},{},{},{},{}",
                w.casting.module_phase,
                (p.pitch as i32).rem_euclid(4096),
                (p.yaw as i32).rem_euclid(4096),
                p.tr[0] as i32,
                p.tr[1] as i32,
                p.tr[2] as i32,
                p.focus[0] as i32,
                p.focus[1] as i32,
                p.focus[2] as i32,
                w.battle.camera.as_ref().map_or(-1, |c| c.action_yaw_base()),
                w.battle.frame_clock.step,
            );
        }
        // The acting seat's clip each tick (`body.csv`), the engine half of
        // the retail probe's file of the same name: `+0x1D9`, `+0x1DA`, the
        // cursor in sixteenths of a keyframe and the live pair.
        if let Some(a) = w.actors.get(usize::from(w.battle_ctx.active_actor)) {
            let p = a.battle_animation.as_ref();
            // The body pair `+0x3C` / `+0x40`, the facing `+0x46`, and the
            // target's live and body pairs: the probe's `bx` / `bz` beside
            // the pair a strike's heading is re-aimed at.
            let pairs = |b: &legaia_engine_core::world::Actor| {
                let (bx, bz) = b
                    .battle
                    .seat
                    .unwrap_or((b.move_state.world_x, b.move_state.world_z));
                (b.move_state.world_x, b.move_state.world_z, bx, bz)
            };
            let (_, _, bx, bz) = pairs(a);
            let body = (bx, bz);
            let tgt_actor = w.actors.get(usize::from(a.battle.active_target));
            let tgt = tgt_actor.map_or((0, 0, 0, 0), pairs);
            let tfacing = tgt_actor.map_or(-1, |t| i32::from(t.battle.facing_angle));
            let _ = writeln!(
                rec.body,
                "{tick},{st},{acting},{},{},{},{},{},{},{},{},{},{},{},{},{},{tfacing}",
                a.battle.current_anim,
                a.battle.queued_anim,
                p.map_or(-1, |p| i32::from(p.is_looping())),
                p.map_or(-1, |p| i32::from(p.cursor_sixteenths())),
                a.move_state.world_x,
                a.move_state.world_z,
                body.0,
                body.1,
                a.battle.facing_angle,
                tgt.0,
                tgt.1,
                tgt.2,
                tgt.3,
            );
        }
        // `seats.csv` (no header): per tick, then per retail seat 0..7 the
        // clip, staged byte and cue-track cursor (`+0x1D9` / `+0x1DA` /
        // `+0x1F6`) and the reaction channel's entry - the engine half of the
        // probe's file: a missing anim cue is read off it.
        if let Ok(f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(rec.dir.join("seats.csv"))
        {
            let mut f = std::io::BufWriter::new(f);
            // A fourth column per seat: the reaction channel's entry (`-1`
            // idle), where a staged hit reaction plays in the engine.
            let mut cols = vec!["-1,-1,-1,-1".to_string(); 8];
            for (i, a) in w.actors.iter().enumerate().take(pc + 5) {
                if let Some(c) = cols.get_mut(seat_of(i)) {
                    *c = format!(
                        "{},{},{},{}",
                        a.battle.current_anim,
                        a.battle.queued_anim,
                        a.battle_anim_cue_cursor,
                        a.battle_reaction_entry.map_or(-1, i32::from)
                    );
                }
            }
            // Retail's creature is pool slot 7; the engine seats it elsewhere.
            if let Some(a) = w
                .casting
                .summon_actor_slot
                .and_then(|c| w.actors.get(usize::from(c)))
            {
                cols[7] = format!(
                    "{},{},{},{}",
                    a.battle.current_anim,
                    a.battle.queued_anim,
                    a.battle_anim_cue_cursor,
                    a.battle_reaction_entry.map_or(-1, i32::from)
                );
            }
            let _ = writeln!(f, "{tick},{}", cols.join(","));
        }
        // `LEGAIA_DIAG_CAST_PAIRS=1`: `pairs.csv` (no header), per tick the
        // action state, acting seat and frame step, then per retail seat
        // 0..7 the live pair, the body pair, whether the body is drawn, its
        // clip, cursor in sixteenths, facing and status word - the engine half of the
        // probe's `pairs.csv` (`LEGAIA_PAIRS_TRACE`): what the separation
        // pass reads, and where a near-camera ghost stands.
        if std::env::var_os("LEGAIA_DIAG_CAST_PAIRS").is_some()
            && let Ok(f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(rec.dir.join("pairs.csv"))
        {
            let mut f = std::io::BufWriter::new(f);
            let mut cols = vec!["0,0,0,0,-1,-1,-1,-1,0".to_string(); 8];
            for (i, a) in w.actors.iter().enumerate().take(pc + 5) {
                if let Some(c) = cols.get_mut(seat_of(i)) {
                    let (bx, bz) = a
                        .battle
                        .seat
                        .unwrap_or((a.move_state.world_x, a.move_state.world_z));
                    *c = format!(
                        "{},{},{bx},{bz},{},{},{},{},{}",
                        a.move_state.world_x,
                        a.move_state.world_z,
                        i32::from(
                            a.active && (a.battle.render_color != 0 || a.battle.render_flag == 0)
                        ),
                        a.battle.current_anim,
                        a.battle_animation
                            .as_ref()
                            .map_or(-1, |p| i32::from(p.cursor_sixteenths())),
                        a.battle.facing_angle,
                        w.raw_status_word(i as u8)
                    );
                }
            }
            let _ = writeln!(
                f,
                "{tick},{st},{acting},{},{}",
                w.battle.frame_clock.step,
                cols.join(",")
            );
        }
        // `LEGAIA_DIAG_CAST_GHOSTS=1`: `ghosts.csv` (no header), one row per
        // after-image ghost the walk plans this tick - `tick,depth,seat`, the
        // ghost's ring position and whole-keyframe cursor, then the live ring
        // slot's - the engine half of the probe's `ghosts.csv`
        // (`--ghost-trace`).
        if std::env::var_os("LEGAIA_DIAG_CAST_GHOSTS").is_some()
            && let Ok(f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(rec.dir.join("ghosts.csv"))
        {
            use legaia_engine_battle::battle_afterimage as ai;
            let mut f = std::io::BufWriter::new(f);
            let per_frame = w.ghost_ring_slots_per_frame();
            for (i, a) in w.actors.iter().enumerate().take(pc + 5) {
                let hist = &a.battle_pose_history;
                let (Some(live), true) = (hist.front(), a.active) else {
                    continue;
                };
                let monster = w.battle_seat_walks_as_monster(i);
                for depth in ai::ghost_depths(a.battle.anim_rate.get(), monster)
                    .into_iter()
                    .flatten()
                {
                    let Some(g) = hist.get(per_frame * depth).filter(|g| g.ghost_eligible) else {
                        continue;
                    };
                    let _ = writeln!(
                        f,
                        "{tick},{depth},{},{},{},{},{},{},{},{},{},{}",
                        seat_of(i),
                        g.pos[0],
                        g.pos[1],
                        g.pos[2],
                        g.frame,
                        live.pos[0],
                        live.pos[1],
                        live.pos[2],
                        live.frame,
                        g.morphs
                            .iter()
                            .map(|(l, w)| format!("{l}:{w}"))
                            .collect::<Vec<_>>()
                            .join(";")
                    );
                }
            }
        }
        // `LEGAIA_DIAG_CAST_PARTS=1`: `tint.csv` (no header), per tick and
        // per retail seat 0..7 the tint state machine's words - colour
        // `+0x04`, blend `+0x0C`, state `+0x21C`, impact selector `+0x21F` -
        // then the Arts banner's stage and level (`ctx[+0x28B]` / `+0x28C`):
        // the engine half of the probe's `tint.csv` (`--retail-parts`).
        if std::env::var_os("LEGAIA_DIAG_CAST_PARTS").is_some()
            && let Ok(f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(rec.dir.join("tint.csv"))
        {
            let mut f = std::io::BufWriter::new(f);
            let tint = |a: &legaia_engine_core::world::Actor| {
                format!(
                    "{:#010x},{:#06x},{},{}",
                    a.battle.render_color,
                    a.battle.render_blend,
                    a.battle.render_flag,
                    a.battle.impact_state
                )
            };
            let mut cols = vec!["-1,-1,-1,-1".to_string(); 8];
            for (i, a) in w.actors.iter().enumerate().take(pc + 5) {
                if let Some(c) = cols.get_mut(seat_of(i)) {
                    *c = tint(a);
                }
            }
            if let Some(a) = w
                .casting
                .summon_actor_slot
                .and_then(|c| w.actors.get(usize::from(c)))
            {
                cols[7] = tint(a);
            }
            let _ = writeln!(
                f,
                "{tick},{},{},{}",
                cols.join(","),
                w.battle_ctx.arts_banner_stage,
                w.battle_ctx.arts_banner_level
            );
        }
        // `rates.csv` (no header): per tick, then per retail seat 0..7 the
        // animation rate `+0x21D` and the node cursor `+0x68` (`-1` with no
        // clip playing) - the engine half of the probe's file, off which a
        // reaction's pace reads (a knockdown a module halves).
        if let Ok(f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(rec.dir.join("rates.csv"))
        {
            let mut f = std::io::BufWriter::new(f);
            let rate_cols = |a: &legaia_engine_core::world::Actor| {
                format!(
                    "{},{}",
                    a.battle.anim_rate.get(),
                    a.battle_animation
                        .as_ref()
                        .map_or(-1, |p| i32::from(p.cursor_sixteenths()))
                )
            };
            let mut cols = vec!["-1,-1".to_string(); 8];
            for (i, a) in w.actors.iter().enumerate().take(pc + 5) {
                if let Some(c) = cols.get_mut(seat_of(i)) {
                    *c = rate_cols(a);
                }
            }
            if let Some(a) = w
                .casting
                .summon_actor_slot
                .and_then(|c| w.actors.get(usize::from(c)))
            {
                cols[7] = rate_cols(a);
            }
            let _ = writeln!(f, "{tick},{}", cols.join(","));
        }
        // `creature_pose.csv` (no header, `LEGAIA_DIAG_CAST_PARTS`): the
        // creature's decoded objects per tick, a retail RAM image's pose pool
        // `ctx+0x6F4` (twelve bytes an object) after the creature's draw.
        if std::env::var_os("LEGAIA_DIAG_CAST_PARTS").is_some()
            && let Some(a) = w
                .casting
                .summon_actor_slot
                .and_then(|c| w.actors.get(usize::from(c)))
            && let Some(frame) = a.pose_frame.as_ref()
            && let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(rec.dir.join("creature_pose.csv"))
        {
            use std::io::Write as _;
            let cursor = a
                .battle_animation
                .as_ref()
                .map_or(-1, |p| i32::from(p.cursor_sixteenths()));
            let row: Vec<String> = frame
                .bone_outputs
                .iter()
                .map(|(p, r)| format!("{} {} {} {} {} {}", p[0], p[1], p[2], r[0], r[1], r[2]))
                .collect();
            let _ = writeln!(
                f,
                "{tick},{},{cursor},{}",
                a.battle.current_anim,
                row.join(",")
            );
        }
        // `creature.csv` (no header): the summon creature's clip, staged byte,
        // cursor in sixteenths and stand per tick, a retail RAM image's
        // `+0x1D9`, `+0x1DA`, node `+0x68` and `+0x34..+0x38`; then the
        // facing, root speed, target and rate, and last the shatter word
        // `+0x1BA`, the colour word `+0x04` and the state byte `+0x21C`.
        if let Some(a) = w
            .casting
            .summon_actor_slot
            .and_then(|c| w.actors.get(usize::from(c)))
            && let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(rec.dir.join("creature.csv"))
        {
            use std::io::Write as _;
            let _ = writeln!(
                f,
                "{tick},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                a.battle.current_anim,
                a.battle.queued_anim,
                a.battle_animation
                    .as_ref()
                    .map_or(-1, |p| i32::from(p.cursor_sixteenths())),
                a.move_state.world_x,
                a.move_state.world_y,
                a.move_state.world_z,
                a.battle.facing_angle,
                a.battle_animation.as_ref().map_or(0, |p| p.root_speed()),
                a.battle.active_target,
                a.battle.anim_rate.get(),
                a.battle.shatter,
                a.battle.render_color,
                a.battle.render_flag,
            );
        }
        // A `--screenshot` child exits on its capture tick without reaching
        // the recorder's own end: keep the files whole on every tick.
        let _ = rec.meta.flush();
        let _ = rec.cam.flush();
        let _ = rec.body.flush();
        let _ = rec.sfx.flush();
        let _ = rec.silent.flush();
        let _ = rec.xa.flush();
        // An end film stops its length past the field's first tick, or past
        // an exit no field follows (a wipe's game over).
        let end_over = rec.end_film.is_some_and(|n| {
            let at = |i: usize| END_FILM_ANCHORS[i].load(std::sync::atomic::Ordering::Relaxed);
            match (at(2), at(3)) {
                (_, f) if f != u64::MAX => tick >= f + n,
                (x, _) if x != u64::MAX => tick >= x + 600 + n,
                _ => false,
            }
        });
        // With no frame to count (`cast_seq_rows_only`) the cap counts ticks.
        let capped = rec.shots >= rec.max || (rec.every == 0 && tick - start >= rec.max);
        if rec.done.is_some_and(|d| tick >= d + rec.tail) || capped || end_over {
            let _ = rec.meta.flush();
            let _ = rec.cam.flush();
            let _ = rec.body.flush();
            println!(
                "[ok] cast sequence: {} frames in {} (ticks {start}..={tick})",
                rec.shots,
                rec.dir.display()
            );
            #[cfg(feature = "oracles")]
            if crate::window::film_host::end_after_hook() {
                return kept;
            }
            crate::window::exit_process(0);
        }
        kept
    }

    /// A lagged battle drive's gate ([`ScreenshotConfig::display_lag`]):
    /// when the drive's action state already held `lag` ticks back, name that
    /// tick beside the frame (`<shot>.retake`) - the frame retail's display
    /// shows - for the caller to re-run the child on. A gate under `lag`
    /// ticks into its state names none: its displayed frame belongs to the
    /// state before, which a drive does not reproduce.
    fn note_display_retake(&self) {
        let Some(sc) = self.screenshot.as_ref() else {
            return;
        };
        if sc.display_lag == 0 || std::env::var_os("LEGAIA_DIAG_CAPTURE_TICK").is_some() {
            return;
        }
        // A cast gate with a lag (the battle-frame cadence's `0x32` capture)
        // names the tick the lag back whatever state it held: on that cadence
        // every tick of a pass shows the pass, so the frame is retail's
        // displayed one even across the state's entry.
        if let (Some(path), Some(_)) = (sc.path.as_ref(), sc.phase_gate.as_ref()) {
            if let Some(want) = self.tick_no.checked_sub(sc.display_lag) {
                eprintln!("display lag: retake at tick {want} (cast gate)");
                let _ = std::fs::write(path.with_extension("retake"), retake_note(sc, want));
            }
            return;
        }
        let (Some(path), Some(since)) = (sc.path.as_ref(), sc.state_since.get()) else {
            return;
        };
        // The RAM holds a pass's result and the display the result two
        // passes before it, so the retake counts back from the pass whose
        // parts are the RAM's when the gate opens on it or within a pass
        // past it: the module countdown's gate can open a pass late
        // (`battle_nilboa_neo_grude_power_up_mid_cast`, the gate's pass a
        // pass past the RAM's parts). A harness seat.
        let pass = self.session.host.world.battle.frame_clock.span();
        // The state's first pass still draws the state before it (the pass
        // that flipped the byte draws its old frame), so a retake that lands
        // on that pass has left the state; such a capture keeps the gate's
        // own frame (`battle_garmel_p2_a434_h6`: retake `0.615`, gate `0.940`).
        let base = sc
            .part_age_run
            .get()
            .filter(|&(_, last)| last <= self.tick_no && self.tick_no - last <= pass)
            .map_or(self.tick_no, |(first, _)| first);
        if let Some(want) = base
            .checked_sub(sc.display_lag)
            .filter(|&t| t >= since || sc.retake_shot_only || sc.retake_across_entry)
        {
            // A magic-band shot the camera armed after the retake's tick
            // framed none of the frames before it: the retake draws the
            // framing it replaced, so it borrows no target off the gate's.
            let w = &self.session.host.world;
            let shot_after = w
                .battle
                .camera
                .as_ref()
                .and_then(|c| c.spell_shot_armed_at())
                .is_some_and(|at| at > w.clock.display_frames - (self.tick_no - want));
            if sc.retake_shot_only && !shot_after {
                return;
            }
            eprintln!("display lag: retake at tick {want} (state since {since})");
            let note = if shot_after {
                want.to_string()
            } else {
                retake_note(sc, want)
            };
            let _ = std::fs::write(path.with_extension("retake"), note);
        }
    }
}

/// The `<shot>.retake` note: the tick to take the frame on, then - when the
/// battle camera was aligned on the gate tick - the framing its law armed
/// there, which the retake's alignment tests retail's endpoints against
/// (`LEGAIA_BATTLE_CAM_GATE_TARGET`).
fn retake_note(sc: &super::super::launch_options::ScreenshotConfig, want: u64) -> String {
    match sc.gate_cam_target.get() {
        Some(t) => format!(
            "{want}\n{}",
            legaia_engine_capture::camera_align::cam_pose_to_env(&t)
        ),
        None => want.to_string(),
    }
}

/// The gate's `rand()` seat, pending for the next tick: bit 32 set and the
/// seed word below it ([`PlayWindowApp::seat_gate_rand`]). The recorder runs
/// on the present (`&self`), the tick on `&mut self`.
#[cfg(feature = "oracles")]
pub(super) static GATE_RAND_SEAT: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// Whether the sound recorder's replay has reached the state's own pass
/// (`LEGAIA_DIAG_AUDIO_WAV_LAG`): where its step track opens too
/// (`PlayWindowApp::cast_step_track_begins`).
pub(super) static AT_STATE_PASS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// `LEGAIA_DIAG_AUDIO_WAV_LAG=<vsyncs>` ([`AudioWavRecorder::lag`]).
pub(super) fn step_track_lag() -> Option<u64> {
    std::env::var("LEGAIA_DIAG_AUDIO_WAV_LAG")
        .ok()?
        .trim()
        .parse()
        .ok()
}

#[cfg(feature = "oracles")]
impl PlayWindowApp {
    /// `LEGAIA_DIAG_FILM_SCORE_STATE=<.sstate>`: seat the score's blank calcs
    /// on a cast film's own state, so each battle frame's vertical blanks
    /// are charged the notes retail's score keys there
    /// (`World::note_score_blank_cycles`). The session's shadow sequencer
    /// plays the battle track from its top, and a film opens wherever the
    /// state's score stands; up to the recording's first tick nothing is
    /// handed over, and from there the state's own calcs are, one a tick
    /// (`legaia_parity::retail_compare::score_blank_cycles_after`). An audio
    /// recording with no film (`LEGAIA_DIAG_AUDIO_WAV`) is seated on the tick
    /// it opens on, the state's instant.
    /// `LEGAIA_DIAG_FILM_SCORE_SHIFT` moves the seat by whole vblanks, a
    /// probe. A harness seat of the score's position; a play host never
    /// sets it.
    pub(super) fn seat_film_score(&mut self) {
        static STATE: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
        let path =
            STATE.get_or_init(|| std::env::var_os("LEGAIA_DIAG_FILM_SCORE_STATE").map(Into::into));
        // Up to the recording's first tick the seat stands empty, so the
        // lead-in's frames keep the handler's mean.
        let waiting = path.is_some()
            && match &self.session.score_blank_seat {
                None => {
                    self.session.score_blank_seat = Some((u64::MAX, Vec::new()));
                    true
                }
                Some((first, _)) => *first == u64::MAX,
            };
        let opened = if std::env::var_os("LEGAIA_DIAG_CAST_SEQ").is_some() {
            &CAST_SEQ_STARTED
        } else {
            &AUDIO_WAV_STARTED
        };
        if let Some(path) = path
            .as_deref()
            .filter(|_| waiting && opened.load(std::sync::atomic::Ordering::Relaxed))
        {
            self.seat_film_score_from(path);
            if let Some(ring) = std::env::var("LEGAIA_DIAG_CAST_SEQ_VOICES")
                .ok()
                .and_then(|v| v.split(',').nth(2)?.trim().parse::<u8>().ok())
                && let Some(director) = self.session.bgm.as_mut()
            {
                director.seat_battle_ring_cursor(ring & 3);
            }
        }
    }

    /// `LEGAIA_SEAT_SCORE_STATE`: a battle replay plays the track the state sounds up to
    /// the recording's first tick, where [`Self::record_audio_wav`] stands it on the
    /// state's bar. A play host never sets it.
    pub(super) fn seat_state_track(&mut self) {
        static TRACK: std::sync::OnceLock<Option<u16>> = std::sync::OnceLock::new();
        let playing = self.session.bgm.as_ref().and_then(|d| d.last_started);
        let waits = self.session.host.world.mode == legaia_engine_mode::mode::SceneMode::Battle
            && !AUDIO_WAV_STARTED.load(std::sync::atomic::Ordering::Relaxed)
            && TRACK.get().is_none_or(|t| t.is_some() && *t != playing);
        if waits && let Some(path) = std::env::var_os("LEGAIA_SEAT_SCORE_STATE") {
            let track = legaia_parity::audio_sweep::start_state_track(
                &mut self.session,
                std::path::Path::new(&path),
            );
            let _ = TRACK.set(track);
        }
    }

    /// [`Self::seat_film_score`] on the recording's first tick.
    fn seat_film_score_from(&mut self, path: &std::path::Path) {
        let ahead = std::env::var("LEGAIA_DIAG_CAST_SEQ_MAX")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(6000)
            + 64;
        let calcs = legaia_parity::retail_compare::score_blank_cycles_after_state(
            &self.session.host,
            path,
            ahead,
        );
        let shift = std::env::var("LEGAIA_DIAG_FILM_SCORE_SHIFT")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0);
        if let Some(owned) = legaia_parity::retail_compare::score_voices_of_state(path) {
            self.session.score_shadow.seat_owned_voices(owned);
        }
        let world = &mut self.session.host.world;
        // The state's first calc is the vblank behind the recording's first
        // row: the gate pass stands in the state's own frame and the pass
        // behind it opens on the vblank the retail interpreter opens the
        // state's first whole pass on (`retail-exec battle-cost --mode irq`,
        // its lead-in blanks ahead of the first window), so the calcs of that
        // lead-in are the gate's. Pass for pass the interpreter's blanks then
        // carry the bursts the table charges: Hyper Elbow's second pass
        // `20.3` and `13.8` hblanks over two quiet ones' `11.6`. A film on
        // the recording's own steps stands a pass further on: its gate frame
        // runs out on the recording's step before the track's first frame
        // (`World::seat_retail_gate_step`). So does one whose recording opens
        // on a frame's first vsync (`LEGAIA_DIAG_CAST_SEQ_PASS_LEFT` with the
        // whole step left): its first row holds the pass this side opens
        // behind the gate's, the same `rand()` word on both.
        let whole_frame = std::env::var("LEGAIA_DIAG_CAST_SEQ_PASS_LEFT")
            .ok()
            .and_then(|v| {
                let (left, step) = v.split_once(',')?;
                Some(left.trim().parse::<u8>().ok()? >= step.trim().parse::<u8>().ok()?)
            })
            .unwrap_or(false);
        let lead = if world.battle.retail_step_track.is_some() || whole_frame {
            i64::from(world.battle.frame_clock.step.max(1))
        } else {
            0
        };
        let first = (world.score_tick as i64 + lead + shift).max(0) as u64;
        eprintln!(
            "cast sequence: score seat {} ({} vblanks from world tick {first})",
            if calcs.is_some() {
                "on the state's track"
            } else {
                "none: no score read"
            },
            calcs.as_ref().map_or(0, Vec::len),
        );
        // No score read: the seat stays, handing nothing over.
        self.session.score_blank_seat = Some((first, calcs.unwrap_or_default()));
        if let Some(Some(c)) = self.session.score_blank_seat_cycles() {
            self.session.host.world.note_score_blank_cycles(c);
        }
    }

    /// Seat the world stream on the word the audio recorder's gate left
    /// pending (`LEGAIA_SEAT_GATE_RAND`), once, ahead of the tick after the
    /// gate, and drop the seed's melee amounts with it: from here the cast's
    /// hits are their own rolls on that stream. A play host never sets it.
    pub(super) fn seat_gate_rand(&mut self) {
        let pending = GATE_RAND_SEAT.swap(0, std::sync::atomic::Ordering::Relaxed);
        if pending >> 32 != 0 {
            self.session.host.world.rng_state = pending as u32;
            // The cabinet keeps a stream of its own where retail draws off the
            // one word. The pond does too and is left on its own: its draws
            // match retail's in number, but a bite needs one draw to fall on
            // the frame that first reads a press, and one long retail frame
            // moves the press off it. The word alone does not stand the pond
            // on retail's bites.
            if let Some(f) = self.session.host.world.minigames.baka_fighter.as_mut() {
                f.seat_rng(pending as u32);
            }
            eprintln!("audio wav: gate rand seated {:#010x}", pending as u32);
            // `LEGAIA_DIAG_SEAT_GATE_RING_CURSOR`: the state's battle ring
            // cursor (`ctx[+0x9]`), which places two cues of one pass in the
            // drain's order and so on their voices.
            if let Some(cursor) = std::env::var("LEGAIA_DIAG_SEAT_GATE_RING_CURSOR")
                .ok()
                .and_then(|v| v.trim().parse::<u8>().ok())
                && let Some(director) = self.session.bgm.as_mut()
            {
                director.seat_battle_ring_cursor(cursor);
            }
            // The seed's melee amounts are the pushes the state's damage ring
            // held, hits retail landed before the state. Past the gate the
            // replay has spent the ones it was going to, and what is left
            // would price the next string: `noa_levelup_fight_pre` carries
            // Noa's total of `19`, and Vahn's three hits after the gate took
            // `18`, `0` and `1` of it where their own rolls, on the state's
            // stream, are `23`, `15` and `23` and kill as retail's do.
            let battle = &mut self.session.host.world.battle;
            battle.forced_melee_hits.clear();
            battle.forced_melee_total = None;
            battle.forced_melee_own_clip = None;
            // `LEGAIA_SEAT_GATE_GROUND` (`LEGAIA_BATTLE_GROUND_SNAP`'s form):
            // where every seat of a state ahead of its action's seed pass
            // stands. That pass recentres the formation on these pairs and
            // the attacker walks from there, so a replay whose last action
            // left them elsewhere walks another distance
            // (`party_battle_vahn_string_pre`: `63` vsyncs of approach
            // against `45`).
            if let Ok(ground) = std::env::var("LEGAIA_SEAT_GATE_GROUND") {
                let snaps = legaia_engine_capture::ground_snap::ground_snaps_from_env(&ground);
                let world = &mut self.session.host.world;
                for s in &snaps {
                    let Some(a) = world.actors.get_mut(usize::from(s.slot)) else {
                        continue;
                    };
                    eprintln!(
                        "audio wav: gate ground seat {} ({}, {}) -> ({}, {})",
                        s.slot, a.move_state.world_x, a.move_state.world_z, s.x, s.z
                    );
                    a.move_state.world_x = s.x;
                    a.move_state.world_z = s.z;
                    if let Some(f) = s.facing {
                        a.battle.facing_angle = f & 0xFFF;
                    }
                }
                world.refresh_battle_body_pairs_now();
                // The seats' captured ground is the one ahead of the seed
                // pass, so its recentre runs on it as retail's does, and the
                // pass takes no ground worked back from a later instant.
                world.battle.seed_recentre_held = false;
                world.battle.capture_reseat = None;
            }
            if let Some(drive) = self.screenshot.as_ref().and_then(|sc| sc.battle_drive) {
                drive.hold_action_stream(&mut self.session.host.world);
            }
            // `LEGAIA_SEAT_GATE_CLIPS` (`LEGAIA_SEAT_BATTLE_CLIPS`' form):
            // where each idle loop of that state stands. The action's first
            // clip commits at the loop's end
            // (`party_battle_vahn_healing_leaf_pre` leaves `0x3D` eight
            // vsyncs in, the replay's own loop twenty-one).
            if let Ok(clips) = std::env::var("LEGAIA_SEAT_GATE_CLIPS") {
                let seeds = legaia_engine_capture::clip_cursors::clip_cursors_from_env(&clips);
                legaia_engine_capture::clip_cursors::apply_clip_cursors(
                    &mut self.session.host.world,
                    &seeds,
                );
                eprintln!("audio wav: gate clips {clips}");
            }
            // `LEGAIA_DIAG_GATE_SEEK_LEFT=<vsyncs>`: what the state's CD
            // controller has left of the seek in flight under a summon whose
            // side-band stage is down (`audio-pcm.py`). The gate stands the
            // replay on the module's arm, and its drive is as far along as its
            // own band brought it: `nova_summon_mid_cast` stands on its seek's
            // last vsync where the replay has `22` to run. Ahead of the module's
            // own seek the one in flight is the battle selector's
            // (`gola_gola_summon_mid_cast`, `17` of `25` left), and a replay still
            // behind its stage (`palma_summon_mid_cast`, `12` vsyncs into the
            // selector's seek) drops it and takes the selector's seek there.
            let world = &mut self.session.host.world;
            if let Some(left) = std::env::var("LEGAIA_DIAG_GATE_SEEK_LEFT")
                .ok()
                .and_then(|v| v.trim().parse::<u32>().ok())
                && let Some((_, issued)) = world.casting.drive_arms
            {
                let was = world.casting.drive.busy;
                if !issued && let Some(lba) = world.casting.selector_seek.take() {
                    world.battle_ctx.menu_open = 0;
                    world.casting.sideband_read_left = None;
                    world.casting.drive.lba = lba;
                    world.casting.drive.busy = left;
                } else if was > 0 {
                    world.casting.drive.busy = left;
                }
                eprintln!(
                    "audio wav: gate seek seat {was} -> {} (issued {issued})",
                    world.casting.drive.busy
                );
            }
            // `LEGAIA_DIAG_GATE_COST_RING=e0,..,e15;cursor`: the state's
            // frame-cost history (`0x80084098`, `gp+0x440`). How long the band
            // stays on step `3` behind a held seek is how long the hold's
            // clamped entry stands in that ring, and the replay's own hold fell
            // on another pass.
            if let Some((entries, cursor)) = std::env::var("LEGAIA_DIAG_GATE_COST_RING")
                .ok()
                .and_then(|v| super::redraw_tick::parse_cost_ring(&v))
            {
                self.session.host.world.seat_gate_cost_ring(entries, cursor);
            }
            // `LEGAIA_DIAG_GATE_FRAME_STEP=<n>`: the step the state's own frame
            // runs on (`play-clock-films.py`).
            if let Some(step) = std::env::var("LEGAIA_DIAG_GATE_FRAME_STEP")
                .ok()
                .and_then(|v| v.trim().parse::<u8>().ok())
            {
                self.session.host.world.seat_gate_frame_step(step);
                // ... under the state's own camera, ahead of the action's cut:
                // what the pass links, and so costs, is the view's.
                if self.session.host.world.battle_ctx.action_state == 0x0A
                    && let Some((live, _)) =
                        self.screenshot.as_ref().and_then(|sc| sc.battle_cam_align)
                    && let Some(cam) = self.session.host.world.battle.camera.as_mut()
                {
                    cam.stand_on_pose(live);
                }
            }
            // `LEGAIA_SEAT_GATE_HP=<hp>,<hp>,..`: each seat's HP `+0x14C` as the
            // state holds it (`audio-pcm.py`, `-1` for no actor). The seed
            // stands the fight on the state's HP and then replays the action
            // the state stands in, so a string the state's HP already carries
            // is taken off a second time: Gobu Gobu stood on `38` at
            // `noa_levelup_fight_pre`'s gate where the state reads `57`, and
            // the next string's third hit skipped the block roll's two draws
            // (`target[+0x0] < hp`, `0x801EC5D0`) that retail's made.
            if let Ok(list) = std::env::var("LEGAIA_SEAT_GATE_HP") {
                let world = &mut self.session.host.world;
                for (i, hp) in list.split(',').map(|v| v.trim().parse::<i32>()).enumerate() {
                    let (Ok(hp), Some(a)) = (hp, world.actors.get_mut(i)) else {
                        continue;
                    };
                    if hp > 0 && a.active && a.battle.hp > 0 && i32::from(a.battle.hp) != hp {
                        eprintln!("audio wav: gate hp seat {i}: {} -> {hp}", a.battle.hp);
                        a.battle.hp = hp as u16;
                        a.battle.liveness = a.battle.hp;
                    }
                }
            }
        }
    }
}
