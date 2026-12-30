//! Extracted from `window.rs` (mechanical split; behavior-preserving).
//!
//! The `play-str` MDEC movie player (`StrPlayerApp`) plus its entry point
//! (`cmd_play_str`) and the ISO-path resolver shared with the boot cutscene
//! driver.

use super::*;
use legaia_engine_audio::AudioSink;

pub fn cmd_play_str(
    str_file: &Path,
    disc: Option<&Path>,
    _win_width: u32,
    _win_height: u32,
) -> Result<()> {
    let mut event_loop = crate::platform::LoopLease::take()?;
    play_str_in(&mut event_loop, str_file, disc, true, true)
}

/// Play a movie on an event loop the caller owns, and hand the loop back when
/// the movie ends (or on Esc / close). winit allows one event loop per
/// process, so `play-window --str-file` plays its phase-1 movie through this
/// and then runs the game on the same loop; the movie's window closes when
/// the player app is dropped on return.
pub(crate) fn play_str_in(
    event_loop: &mut EventLoop<()>,
    str_file: &Path,
    disc: Option<&Path>,
    controller: bool,
    sound: bool,
) -> Result<()> {
    use crate::cutscene_av::{CutsceneAudio, decode_str_av_from_disc, decode_str_video_only};
    use winit::platform::run_on_demand::EventLoopExtRunOnDemand;

    // With a disc image the STR is read as raw 2352-byte sectors so its
    // interleaved XA audio track comes along; without one we play the
    // (video-only) Form-1 extract from the filesystem.
    let (frames, timing, audio): (_, _, Option<CutsceneAudio>) = if let Some(disc_path) = disc {
        let (lba, size) = resolve_iso_file(disc_path, str_file)?;
        let count = size.div_ceil(psx_iso::raw::USER_DATA_SIZE as u32);
        let av = decode_str_av_from_disc(disc_path, lba, count)
            .with_context(|| format!("decode STR {} from disc", str_file.display()))?;
        (av.frames, av.timing, av.audio)
    } else {
        let (f, t) = decode_str_video_only(str_file, |sectors| (0, sectors))?;
        (f, t, None)
    };
    if frames.is_empty() {
        anyhow::bail!("no video frames found in {}", str_file.display());
    }
    println!(
        "play-str: {} frames, {}×{}, {:.2} fps, audio: {}",
        frames.len(),
        frames.size().0,
        frames.size().1,
        timing.fps,
        match &audio {
            Some(a) => format!(
                "{:.1} kHz {} ({:.1}s)",
                a.sample_rate as f64 / 1000.0,
                if matches!(a.channels, psx_xa::Channels::Stereo) {
                    "stereo"
                } else {
                    "mono"
                },
                a.duration_secs()
            ),
            None => "none".into(),
        }
    );

    // Open the audio device only when there is a track to play and the run is
    // not a silent one (`--no-audio`). A device
    // failure (CI / headless) degrades to wall-clock-paced video, not an error.
    let audio_out = if sound && audio.is_some() {
        match legaia_engine_audio::AudioOut::new() {
            Ok(a) => {
                // The play window's master volume (the options file, a
                // quarter of the full mix by default).
                let opts = legaia_engine_menus::options::OptionsState::load_or_default(
                    std::path::Path::new(OPTIONS_CONFIG_FILE),
                );
                a.set_master_volume(opts.master_volume);
                Some(a)
            }
            Err(e) => {
                log::warn!("play-str: audio device unavailable ({e:#}); playing video only");
                None
            }
        }
    } else {
        None
    };

    let mut app = StrPlayerApp {
        win: EngineWindow::new(),
        frames,
        uploaded: None,
        frame_period: timing.frame_period(),
        clock: None,
        movie_clock: legaia_engine_system::movie::cutscene::MovieClock::new(),
        audio_out,
        pending_audio: audio,
        gamepad: if controller {
            super::gamepad::GamepadHost::open()
        } else {
            None
        },
    };
    event_loop
        .run_app_on_demand(&mut app)
        .context("event loop")?;
    Ok(())
}

/// Resolve an ISO9660 path inside a disc image to its `(lba, size)`. Matches
/// case-insensitively and tolerates a leading slash. Errors if not found.
pub(crate) fn resolve_iso_file(disc_path: &Path, iso_path: &Path) -> Result<(u32, u32)> {
    use psx_iso::iso9660;
    let want = iso_path
        .to_string_lossy()
        .trim_start_matches('/')
        .replace('\\', "/")
        .to_ascii_uppercase();
    let mut disc = psx_iso::raw::RawDisc::open(disc_path)
        .with_context(|| format!("open disc {}", disc_path.display()))?;
    let vol = iso9660::read_volume(&mut disc).context("read ISO volume")?;
    let files = iso9660::walk_files(&mut disc, &vol.root).context("walk ISO files")?;
    files
        .into_iter()
        .find(|(p, _)| p.to_ascii_uppercase() == want)
        .map(|(_, rec)| (rec.lba, rec.size))
        .ok_or_else(|| anyhow::anyhow!("{} not found on disc {}", want, disc_path.display()))
}

struct StrPlayerApp {
    win: EngineWindow,
    frames: crate::cutscene_av::MovieFrames,
    uploaded: Option<legaia_engine_render::UploadedTexture>,
    /// Wall-clock duration to hold each frame (from the stream's detected fps).
    frame_period: std::time::Duration,
    /// When playback started; the wall-clock fallback frame index is
    /// `elapsed / frame_period` (used only when no audio track is playing).
    clock: Option<std::time::Instant>,
    /// The shared pacing rule both play hosts run a movie on (audio cursor,
    /// wall clock once the cursor stalls).
    movie_clock: legaia_engine_system::movie::cutscene::MovieClock,
    /// Live audio output, present only when an interleaved XA track decoded
    /// and the device opened. The video clock reads its cursor for A/V sync.
    /// Owned solely by the player (single-threaded), so no `Arc` is needed.
    audio_out: Option<legaia_engine_audio::AudioOut>,
    /// The decoded audio track, staged into `audio_out` on the first redraw so
    /// the audio cursor and the video start together. Taken once.
    pending_audio: Option<crate::cutscene_av::CutsceneAudio>,
    /// The controller (`window::gamepad`): a press of one of retail's movie
    /// abort buttons ends the movie as `Esc` does. `None` for a scripted
    /// capture, whose pad belongs to its script.
    gamepad: Option<super::gamepad::GamepadHost>,
}

impl ApplicationHandler for StrPlayerApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.win.open(event_loop, "legaia-engine play-str");
    }

    /// Re-arm the frame loop whenever the event loop goes idle, as the play
    /// window does: one dropped redraw would otherwise freeze the movie.
    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        self.win.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        state: ElementState::Pressed,
                        physical_key: PhysicalKey::Code(KeyCode::Escape),
                        ..
                    },
                ..
            } => event_loop.exit(),
            WindowEvent::Resized(size) => {
                self.win.handle_resize(size.width, size.height);
            }
            WindowEvent::RedrawRequested => {
                // A controller ends the movie as `Esc` does, on a press of
                // retail's abort set (`FMV_SKIP_BUTTONS`): this player has no
                // `fmv_id`, and its keyboard already skips whatever it plays.
                if let Some(gp) = self.gamepad.as_mut() {
                    let poll = gp.poll();
                    if legaia_engine_system::movie::cutscene::fmv_abort_edge(
                        poll.edges.pressed | poll.taps,
                    ) {
                        if let Some(out) = self.audio_out.as_ref() {
                            out.stop_xa();
                        }
                        event_loop.exit();
                        return;
                    }
                }
                // Stage the audio on the first redraw so its cursor (the video
                // clock) starts when the picture does.
                if let (Some(out), Some(track)) =
                    (self.audio_out.as_ref(), self.pending_audio.take())
                {
                    out.play_xa(track.pcm, track.sample_rate, track.channels, false, 0x4000);
                }
                // A/V sync: drive the visible frame off the audio cursor when a
                // track is playing (audio is the hardware-paced master clock);
                // otherwise pace off wall-clock. Once the due frame passes the
                // last decoded frame, playback is done and the window closes.
                let now = std::time::Instant::now();
                let start = *self.clock.get_or_insert(now);
                let wall = now.duration_since(start).as_secs_f64();
                let audio_secs = self.audio_out.as_ref().and_then(|o| o.xa_cursor_secs());
                let due =
                    self.movie_clock
                        .due_frame(audio_secs, wall, self.frame_period.as_secs_f64());
                if due >= self.frames.len() {
                    if let Some(out) = self.audio_out.as_ref() {
                        out.stop_xa();
                    }
                    event_loop.exit();
                    return;
                }
                if let Some(renderer) = self.win.renderer() {
                    if !(self.uploaded.is_some() && self.frames.is_shown(due))
                        && let Some(f) = self.frames.picture(due)
                    {
                        match renderer.upload_texture(&f.rgba, f.width, f.height) {
                            Ok(tex) => self.uploaded = Some(tex),
                            Err(e) => log::warn!("upload: {e}"),
                        }
                    }
                    renderer.set_black_backdrop(true);
                    if let Some(tex) = &self.uploaded {
                        let _ = renderer.render(RenderTarget::Texture(tex));
                    } else {
                        let _ = renderer.render(RenderTarget::Clear);
                    }
                }
                self.win.request_redraw();
            }
            _ => {}
        }
    }
}
