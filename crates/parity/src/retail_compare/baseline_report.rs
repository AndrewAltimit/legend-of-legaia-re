//! The committed ratchet ([`Baseline`]) and the markdown report over a
//! corpus run.

use super::*;

/// The committed ratchet: per-state, per-channel scores. No pixels, no RAM.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Baseline {
    /// Engine ticks between seeding and sampling when the baseline was cut.
    pub settle_ticks: u64,
    /// Label -> channel -> score, for the states made on a retail disc: the
    /// ratchet.
    pub states: BTreeMap<String, BTreeMap<String, f64>>,
    /// The same, for the states made on a patched disc (the manifest's
    /// `resident_patch`). They replay a modified executable, so they are
    /// kept apart from the retail list: a drop on one is reported as
    /// [`Self::patched_drift`] and never fails the ratchet, and nothing that
    /// reads the file as "the retail scores" (the site's frame-match tile)
    /// takes them in.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub patched_states: BTreeMap<String, BTreeMap<String, f64>>,
    /// Label -> the fraction of identical pixels
    /// ([`ImageScore::exact`]) of each retail-disc still: the strict ratchet
    /// beside the `image` channel, which saturates long before two frames are
    /// the same picture. Checked with [`PIXEL_RATCHET_MARGIN`]; a file without
    /// the list checks nothing.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pixels: BTreeMap<String, f64>,
    /// Label -> class, for the non-seeded states too (a class change is
    /// itself worth a review).
    pub classes: BTreeMap<String, StateClass>,
}

/// Luma change that counts a pixel as moved a long way between the accuracy
/// frame and a smoke-tier frame.
const SMOKE_BIG_CHANGE_LUMA: f64 = 96.0;
/// Share of the frame that may move by [`SMOKE_BIG_CHANGE_LUMA`].
pub const SMOKE_MAX_BIG_CHANGE: f64 = 0.03;
/// Share of the frame that may turn lit (luma 64 and up) where the accuracy
/// frame is black (luma 8 and under).
pub const SMOKE_MAX_LIT_FROM_BLACK: f64 = 0.02;
/// How far the frame's mean luma may move either way.
pub const SMOKE_MAX_LUMA_SHIFT: f64 = 45.0;

/// A smoke-tier frame measured against the same state's accuracy frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmokeFrame {
    pub big_change: f64,
    pub lit_from_black: f64,
    pub luma_shift: f64,
}

impl SmokeFrame {
    /// Measure two RGBA frames of one height. The accuracy frame may be twice
    /// the other's width: the slot machine draws at its own 640-wide display in
    /// PSX mode only, so its accuracy frame is read in averaged column pairs.
    /// The smoke tier looks for broken frames, not raster differences, so the
    /// average loses nothing it measures.
    pub fn measure(accuracy: &[u8], frame: &[u8]) -> Option<Self> {
        let halved: Vec<u8>;
        let accuracy = if accuracy.len() == 2 * frame.len() && accuracy.len().is_multiple_of(8) {
            halved = accuracy
                .as_chunks::<8>()
                .0
                .iter()
                .flat_map(|p| std::array::from_fn::<u8, 4, _>(|i| p[i].midpoint(p[i + 4])))
                .collect();
            &halved[..]
        } else {
            accuracy
        };
        if accuracy.len() != frame.len() || accuracy.is_empty() {
            return None;
        }
        let luma =
            |p: &[u8]| 0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2]);
        let (mut big, mut lit, mut sum) = (0usize, 0usize, 0.0f64);
        let n = accuracy.len() / 4;
        for (a, f) in accuracy
            .as_chunks::<4>()
            .0
            .iter()
            .zip(frame.as_chunks::<4>().0)
        {
            let (ya, yf) = (luma(a), luma(f));
            sum += yf - ya;
            big += usize::from((yf - ya).abs() >= SMOKE_BIG_CHANGE_LUMA);
            lit += usize::from(ya <= 8.0 && yf >= 64.0);
        }
        Some(Self {
            big_change: big as f64 / n as f64,
            lit_from_black: lit as f64 / n as f64,
            luma_shift: sum / n as f64,
        })
    }

    /// [`Self::measure`] for two frames of any sizes. Where the accuracy frame
    /// is on another display than the frame (the boot logos draw on their own
    /// 640x480 display in PSX mode only, on the 320-wide stage otherwise), it
    /// is box-averaged down or sampled up to the frame's size first: the smoke
    /// tier reads a black, flooded or missing picture, which survives the
    /// resample, and never the layout.
    pub fn measure_sized(
        accuracy: &[u8],
        (aw, ah): (usize, usize),
        frame: &[u8],
        (fw, fh): (usize, usize),
    ) -> Option<Self> {
        if (aw, ah) == (fw, fh) || (aw == 2 * fw && ah == fh) {
            return Self::measure(accuracy, frame);
        }
        if aw == 0 || ah == 0 || fw == 0 || fh == 0 || accuracy.len() != aw * ah * 4 {
            return None;
        }
        let mut scaled = Vec::with_capacity(fw * fh * 4);
        for y in 0..fh {
            let (y0, y1) = (y * ah / fh, ((y + 1) * ah / fh).max(y * ah / fh + 1));
            for x in 0..fw {
                let (x0, x1) = (x * aw / fw, ((x + 1) * aw / fw).max(x * aw / fw + 1));
                let mut sum = [0u32; 4];
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let p = &accuracy[(yy * aw + xx) * 4..][..4];
                        for (s, v) in sum.iter_mut().zip(p) {
                            *s += u32::from(*v);
                        }
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as u32;
                scaled.extend(sum.map(|s| (s / n) as u8));
            }
        }
        Self::measure(&scaled, frame)
    }

    /// What is broken about the frame, if anything.
    pub fn broken(&self) -> Option<String> {
        if self.big_change >= SMOKE_MAX_BIG_CHANGE {
            Some(format!("{:.3} of the frame moved far", self.big_change))
        } else if self.lit_from_black >= SMOKE_MAX_LIT_FROM_BLACK {
            Some(format!(
                "{:.3} of the frame lit from black",
                self.lit_from_black
            ))
        } else if self.luma_shift.abs() >= SMOKE_MAX_LUMA_SHIFT {
            Some(format!("mean luma moved {:+.1}", self.luma_shift))
        } else {
            None
        }
    }
}

/// Slack for float round-trips through the JSON baseline.
pub(super) const RATCHET_EPS: f64 = 0.0005;

/// How far a still's identical-pixel fraction may fall before the ratchet
/// reads it as a drop: 143 pixels of the frame's 71 680. One binary draws one
/// frame byte for byte, so this is no measurement noise; it is the room a
/// rebuilt shader or another driver takes in float ties (a texel boundary or
/// an edge that lies exactly on a sample point), and the size of a change
/// nobody could point at. Anything wider is a primitive, a texel law or a pose.
///
/// It does not apply to a still that has reached `1`: every pixel is retail's
/// there, so one that is not has a cause, and the still has to keep them all
/// ([`pixels_fell`]).
pub const PIXEL_RATCHET_MARGIN: f64 = 0.002;

/// Whether a still's identical pixels fell from `want` to `got` by more than
/// the ratchet lets through: past the margin, or at all from identical.
fn pixels_fell(want: f64, got: f64) -> bool {
    got + PIXEL_RATCHET_MARGIN < want || (want == 1.0 && got < 1.0)
}

/// A still's identical-pixel fraction as the ratchet holds it, `None` when the
/// frame was not scored. `1` is every pixel: a frame a pixel short rounds down.
fn ratcheted_pixels(r: &StateReport) -> Option<f64> {
    let img = r.image.as_ref().filter(|_| !r.frame_failed())?;
    r.channels.contains_key("image").then_some(())?;
    let v = (img.exact * 10_000.0).round() / 10_000.0;
    Some(if img.exact < 1.0 { v.min(0.9999) } else { v })
}

impl StateReport {
    /// The state seeded, but its frame could not be produced (the play window
    /// would not open, the device was lost, no screenshot was written). That
    /// says nothing about the engine's image, so it is not a measurement.
    pub fn frame_failed(&self) -> bool {
        self.detail
            .get("image")
            .is_some_and(|d| d.starts_with("engine frame failed"))
    }
}

impl Baseline {
    pub fn from_reports(reports: &[StateReport]) -> Self {
        let mut b = Baseline {
            settle_ticks: SETTLE_TICKS,
            ..Default::default()
        };
        for r in reports {
            b.classes.insert(r.label.clone(), r.class);
            // A patched-disc state run on the retail disc for want of its
            // own image measures the patch's distance, not the engine's:
            // the baseline keeps what its own image scored.
            if !r.channels.is_empty() && r.resident_disc_missing.is_none() {
                b.list_mut(r.resident_patch.is_some())
                    .insert(r.label.clone(), r.channels.clone());
                if let (None, Some(v)) = (&r.resident_patch, ratcheted_pixels(r)) {
                    b.pixels.insert(r.label.clone(), v);
                }
            }
        }
        b
    }

    /// Lay this run's measurements over a prior baseline. A state this run
    /// seeded takes this run's channel set: a channel the run no longer
    /// measures on it (a class change, a channel retired) leaves the ratchet
    /// instead of failing every later check as "not measured". The channels
    /// in `unmeasured_by_run` (the image channel on a run without a display)
    /// are carried over, and so is every state outside the run (a
    /// `--filter`) or that the run could not seed. A state in `failed_frames`
    /// ([`StateReport::frame_failed`]) keeps its baselined image channels too.
    pub fn merged_over(
        self,
        prior: Option<Baseline>,
        unmeasured_by_run: &[&str],
        failed_frames: &BTreeSet<&str>,
    ) -> Self {
        let Some(mut out) = prior else { return self };
        out.settle_ticks = self.settle_ticks;
        out.classes.extend(self.classes);
        // A fall inside the margin is not a change, so it does not lower the
        // row: a run of them would walk the ratchet down unseen.
        for (label, now) in self.pixels {
            let row = out.pixels.entry(label).or_insert(now);
            if now > *row || pixels_fell(*row, now) {
                *row = now;
            }
        }
        let measured = self
            .states
            .into_iter()
            .map(|e| (false, e))
            .chain(self.patched_states.into_iter().map(|e| (true, e)));
        for (patched, (label, mut chans)) in measured {
            // A state files under the list its run says it belongs to, so a
            // manifest that gains or loses a `resident_patch` moves its row.
            let old = out
                .states
                .remove(&label)
                .or_else(|| out.patched_states.remove(&label));
            if let Some(old) = old {
                let frame_failed = failed_frames.contains(label.as_str());
                for (ch, v) in old {
                    let image = IMAGE_CHANNELS.contains(&ch.as_str());
                    if unmeasured_by_run.contains(&ch.as_str()) || (frame_failed && image) {
                        chans.entry(ch).or_insert(v);
                    }
                }
            }
            out.list_mut(patched).insert(label, chans);
        }
        out
    }

    /// The list a state files under: [`Self::patched_states`] for one made on
    /// a patched disc, [`Self::states`] otherwise.
    fn list_mut(&mut self, patched: bool) -> &mut BTreeMap<String, BTreeMap<String, f64>> {
        if patched {
            &mut self.patched_states
        } else {
            &mut self.states
        }
    }

    /// Every baselined state, retail list first.
    fn all_states(&self) -> impl Iterator<Item = (&String, &BTreeMap<String, f64>)> {
        self.states.iter().chain(self.patched_states.iter())
    }

    /// Every drop against this baseline on a state made on a retail disc.
    /// A channel the run did not measure is skipped when `allow_unmeasured`
    /// names it (the image channel on a run without a display), and is a
    /// failure otherwise. A patched-disc state never fails the ratchet -
    /// see [`Self::patched_drift`].
    pub fn regressions(&self, reports: &[StateReport], allow_unmeasured: &[&str]) -> Vec<String> {
        let mut out = self.drops(reports, allow_unmeasured, false);
        out.extend(self.pixel_drops(reports));
        out
    }

    /// The stills whose identical pixels fell by more than
    /// [`PIXEL_RATCHET_MARGIN`], or that were identical and are not. A still this run did not score is left to
    /// the `image` channel's own "not measured".
    pub fn pixel_drops(&self, reports: &[StateReport]) -> Vec<String> {
        reports
            .iter()
            .filter(|r| r.resident_patch.is_none() && r.resident_disc_missing.is_none())
            .filter_map(|r| {
                let (&want, got) = (self.pixels.get(&r.label)?, ratcheted_pixels(r)?);
                pixels_fell(want, got).then(|| {
                    format!(
                        "{}.pixels: {got:.4} < baseline {want:.4} (margin {PIXEL_RATCHET_MARGIN})",
                        r.label
                    )
                })
            })
            .collect()
    }

    /// The same drops on the states made on a patched disc
    /// (`resident_patch`). They replay a modified executable, so a drop is
    /// reported for review and is not a regression against retail.
    pub fn patched_drift(&self, reports: &[StateReport], allow_unmeasured: &[&str]) -> Vec<String> {
        self.drops(reports, allow_unmeasured, true)
    }

    /// The measured states filed under the other list from the one their
    /// own `resident_patch` names: a retail-disc state in
    /// [`Self::patched_states`] or a patched-disc one in [`Self::states`].
    /// [`Self::drops`] still judges each by its report, so a misfiled row
    /// is compared, not lost; a bless moves it.
    pub fn misfiled(&self, reports: &[StateReport]) -> Vec<String> {
        reports
            .iter()
            .filter_map(|r| {
                let (wrong, list) = if r.resident_patch.is_some() {
                    (self.states.contains_key(&r.label), "states")
                } else {
                    (self.patched_states.contains_key(&r.label), "patched_states")
                };
                wrong.then(|| {
                    format!(
                        "{}: filed under `{list}` but its manifest entry says {}",
                        r.label,
                        if r.resident_patch.is_some() {
                            "patched disc"
                        } else {
                            "retail disc"
                        }
                    )
                })
            })
            .collect()
    }

    /// The baselined states this run measured on the retail disc because
    /// their own patched image was not found ([`StateReport::resident_disc_missing`]),
    /// with the reason. [`Self::drops`] leaves them out: the baseline was cut
    /// on the image, so a comparison would score the patch, and a machine
    /// without the images would read every such state as a drop.
    pub fn fallback_skips(&self, reports: &[StateReport]) -> Vec<String> {
        reports
            .iter()
            .filter(|r| {
                self.states.contains_key(&r.label) || self.patched_states.contains_key(&r.label)
            })
            .filter_map(|r| {
                let why = r.resident_disc_missing.as_deref()?;
                Some(format!(
                    "{}: not compared - its own image was not used ({why}); the engine ran the retail disc",
                    r.label
                ))
            })
            .collect()
    }

    /// The smoke tier's breaks: every retail-disc state with a baselined image
    /// channel whose frame in a non-accuracy render mode
    /// ([`crate::retail_compare_image::FrameRender::Clean`] / `Enhanced`) reads
    /// as broken against the same engine's accuracy frame, or which it seeded
    /// and did not score. `frame_of` measures a state's frame, `None` when a
    /// frame is missing on either side.
    ///
    /// The comparison is with the engine's accuracy frame and not retail's:
    /// these modes are meant to differ from retail, and a state's own accuracy
    /// gap says nothing about them. It catches a black frame, a missing pass, a
    /// misplaced stage or light flooding a scene, never a raster difference, and
    /// there is no ratchet of its own.
    pub fn smoke_breaks(
        &self,
        reports: &[StateReport],
        frame_of: &dyn Fn(&str) -> Option<SmokeFrame>,
    ) -> Vec<String> {
        let mut out = Vec::new();
        for r in reports {
            let Some(chans) = self.states.get(&r.label) else {
                continue;
            };
            if r.channels.is_empty()
                || r.resident_patch.is_some()
                || r.resident_disc_missing.is_some()
            {
                continue;
            }
            for ch in IMAGE_CHANNELS {
                if !chans.contains_key(*ch) {
                    continue;
                }
                if !r.channels.contains_key(*ch) {
                    out.push(format!("{}.{ch}: no frame scored", r.label));
                    continue;
                }
                match frame_of(&r.label) {
                    Some(f) => {
                        if let Some(why) = f.broken() {
                            out.push(format!("{}.{ch}: {why}", r.label));
                        }
                    }
                    None => out.push(format!("{}.{ch}: no frame to compare", r.label)),
                }
            }
        }
        out
    }

    pub(super) fn drops(
        &self,
        reports: &[StateReport],
        allow_unmeasured: &[&str],
        patched: bool,
    ) -> Vec<String> {
        let by_label: BTreeMap<&str, &StateReport> =
            reports.iter().map(|r| (r.label.as_str(), r)).collect();
        let mut out = Vec::new();
        // Both lists are walked and each report is judged by its own
        // `resident_patch`, so a row filed under the wrong list is still
        // compared rather than silently dropped.
        for (label, chans) in self.all_states() {
            // A state absent from this run is a property of the local
            // library (backups are gitignored and per-machine), not of the
            // engine, so it is reported by the caller rather than failed.
            let Some(r) = by_label.get(label.as_str()) else {
                continue;
            };
            if r.resident_patch.is_some() != patched || r.resident_disc_missing.is_some() {
                continue;
            }
            for (ch, &want) in chans {
                match r.channels.get(ch) {
                    Some(&got) if got + RATCHET_EPS < want => {
                        out.push(format!("{label}.{ch}: {got:.3} < baseline {want:.3}"))
                    }
                    Some(_) => {}
                    None if allow_unmeasured.contains(&ch.as_str()) => {}
                    None => out.push(format!("{label}.{ch}: not measured (baseline {want:.3})")),
                }
            }
        }
        out
    }
}

/// One still's `exact`, `step` and loss split ([`ImageScore::loss_split`]).
///
/// [`ImageScore::loss_split`]: crate::retail_compare_image::ImageScore::loss_split
type PixelRow = (f64, f64, [u32; 3]);

/// The strict pixel scores per class and capturing emulator, over the
/// retail-disc stills. The two emulators rasterise by different rules, so
/// they are never averaged together.
fn pixel_table(reports: &[StateReport]) -> String {
    use std::fmt::Write as _;
    let mut groups: BTreeMap<(String, &str), Vec<PixelRow>> = BTreeMap::new();
    for r in reports.iter().filter(|r| r.resident_patch.is_none()) {
        if let (Some(img), Some(_)) = (&r.image, ratcheted_pixels(r)) {
            groups
                .entry((format!("{:?}", r.class), r.emulator.as_str()))
                .or_default()
                .push((img.exact, img.exact_step, img.loss_split()));
        }
    }
    let mut s = String::new();
    if groups.is_empty() {
        return s;
    }
    let _ = writeln!(s, "\n## Identical pixels (retail-disc stills)\n");
    let _ = writeln!(
        s,
        "`image` 1.000 means the same scene in the same place, not the same picture. \
         This is the share of pixels whose 15-bit colour is retail's. The last column splits the \
         pixels that differ: within one step (colour arithmetic), past it but on a neighbouring \
         pixel (placement), and the rest.\n"
    );
    let _ = writeln!(
        s,
        "| class | capture | stills | mean | median | lowest | within one step, mean | whole frame identical | colour / placement / rest |\n\
         |---|---|---|---|---|---|---|---|---|"
    );
    for ((class, emulator), mut v) in groups {
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = v.len();
        let mean = |f: fn(&PixelRow) -> f64| v.iter().map(f).sum::<f64>() / n as f64;
        let lost = |i: usize| v.iter().map(|p| u64::from(p.2[i])).sum::<u64>();
        let _ = writeln!(
            s,
            "| {class} | {emulator} | {n} | {:.4} | {:.4} | {:.4} | {:.4} | {} | {} / {} / {} |",
            mean(|p| p.0),
            v[n / 2].0,
            v[0].0,
            mean(|p| p.1),
            v.iter().filter(|p| p.0 >= 1.0).count(),
            lost(0),
            lost(1),
            lost(2)
        );
    }
    s
}

/// Render the human report as markdown.
pub fn markdown_report(reports: &[StateReport], summary: &CorpusSummary) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let _ = writeln!(s, "# Retail comparison corpus\n");
    let _ = writeln!(
        s,
        "{} states; {} seeded ({} on a patched disc); {} seed failures; mean state score \
         {:.3} retail, {:.3} patched\n",
        summary.states,
        summary.seeded,
        summary.patched,
        summary.seed_failed,
        summary.mean_state_score,
        summary.patched_mean_state_score
    );
    let missing: Vec<&str> = reports
        .iter()
        .filter(|r| r.resident_disc_missing.is_some())
        .map(|r| r.label.as_str())
        .collect();
    if !missing.is_empty() {
        let _ = writeln!(
            s,
            "**{} patched-disc state(s) ran the retail disc: their own image was not found \
             (`LEGAIA_PATCHED_DISCS`), so they are not compared against the baseline:** {}\n",
            missing.len(),
            missing.join(", ")
        );
    }
    let _ = writeln!(s, "## Channels (mean over seeded retail-disc states)\n");
    let _ = writeln!(s, "| channel | mean | measured |\n|---|---|---|");
    for ch in CHANNELS {
        if let Some((m, n)) = summary.channels.get(*ch) {
            let _ = writeln!(s, "| {ch} | {m:.3} | {n} |");
        }
    }
    if summary.patched > 0 {
        let _ = writeln!(
            s,
            "\n## Channels, patched-disc states (reported, not ratcheted)\n"
        );
        let _ = writeln!(s, "| channel | mean | measured |\n|---|---|---|");
        for ch in CHANNELS {
            if let Some((m, n)) = summary.patched_channels.get(*ch) {
                let _ = writeln!(s, "| {ch} | {m:.3} | {n} |");
            }
        }
    }
    s.push_str(&pixel_table(reports));
    let _ = writeln!(s, "\n## Classes\n");
    for (k, v) in &summary.classes {
        let _ = writeln!(s, "- {k}: {v}");
    }
    let mut ranked: Vec<&StateReport> = reports.iter().filter(|r| r.score.is_some()).collect();
    ranked.sort_by(|a, b| {
        a.score
            .partial_cmp(&b.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let _ = writeln!(s, "\n## Seeded states, worst first\n");
    for r in ranked {
        let _ = writeln!(
            s,
            "### {} - {:.3} ({} {} 0x{:02X}){}\n",
            r.label,
            r.score.unwrap_or(0.0),
            r.scene,
            r.emulator,
            r.game_mode,
            r.resident_patch
                .as_deref()
                .map(|p| format!(" - patched disc: {p}"))
                .unwrap_or_default()
        );
        if let Some(d) = r.detail.get("resident_disc") {
            let flag = if r.resident_disc_missing.is_some() {
                "**own image missing** - "
            } else {
                ""
            };
            let _ = writeln!(s, "- disc: {flag}{d}");
        }
        for ch in CHANNELS {
            if let Some(v) = r.channels.get(*ch) {
                let d = r.detail.get(*ch).map(String::as_str).unwrap_or("");
                let _ = writeln!(s, "- `{ch}` {v:.3} - {d}");
            }
        }
        if r.channels.contains_key("image") {
            let _ = writeln!(s, "\n![{0}]({0}.png)", r.label);
        }
        let _ = writeln!(s);
    }
    let _ = writeln!(s, "## Not seeded\n");
    for r in reports.iter().filter(|r| r.score.is_none()) {
        let _ = writeln!(
            s,
            "- {} ({} 0x{:02X} {:?}): {}",
            r.label, r.scene, r.game_mode, r.class, r.unseeded
        );
    }
    s
}
