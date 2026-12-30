//! The "Music & movies" mode: the game's songs by name, its STR movies with
//! their soundtrack, and the disc's CD-XA voice files, channel by channel.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use eframe::egui::{self, ColorImage, RichText, TextureHandle, TextureOptions};
use psx_mdec::str_av::StrAv;

use super::App;
use crate::Source;
use crate::library::IsoFile;
use crate::media::{self, MediaKind, XaTrack};
use crate::music::{self, Song};

enum Loaded {
    Xa(Vec<XaTrack>),
    Str(Arc<StrAv>),
    Song(XaTrack),
}

/// A row of the list: its key (an ISO path, or a song's `music:<n>`), what it
/// is called, and the line its hover adds.
struct Row {
    key: String,
    label: String,
    note: String,
}

#[derive(Default)]
pub(crate) struct MediaState {
    /// The chosen song or file, by [`Row::key`].
    sel: Option<String>,
    /// The songs of the open disc, listed once.
    songs: Option<Vec<Song>>,
    /// The text the list is narrowed to.
    filter: String,
    loading: Option<(String, Receiver<Result<Loaded, String>>)>,
    loaded: Option<(String, Result<Loaded, String>)>,
    frame: usize,
    playing: bool,
    /// Play the chosen song or movie once it is read: Enter or a double
    /// click on its row.
    autoplay: bool,
    /// Wall clock and frame the movie started from (no soundtrack case).
    since: Option<(Instant, usize)>,
    tex: Option<(usize, TextureHandle)>,
    /// Scripted `LEGAIA_EXPLORER_MEDIA` applied.
    auto_done: bool,
    /// Scroll the list to the chosen file on its next draw: a file chosen
    /// by the last run or a script can sit below the list's first screen.
    reveal: bool,
}

impl MediaState {
    /// The song or ISO path open in the view.
    pub(crate) fn selected(&self) -> Option<&str> {
        self.sel.as_deref()
    }

    /// The list narrowed to `query`.
    pub(crate) fn search(&mut self, query: &str) {
        self.auto_done = true;
        self.filter = query.to_string();
    }
}

impl MediaState {
    /// Another disc opened: its songs and files are read afresh.
    pub(crate) fn forget_disc(&mut self) {
        self.songs = None;
        self.loading = None;
        self.loaded = None;
        self.tex = None;
        self.playing = false;
    }

    /// `true` while a file is being read (the scripted screenshot waits).
    pub(crate) fn busy(&self) -> bool {
        self.loading.is_some()
    }
}

impl App {
    fn media_auto(&mut self) {
        if self.media.auto_done {
            return;
        }
        self.media.auto_done = true;
        let Some(spec) = self.auto.media.clone() else {
            return;
        };
        let (path, frame) = match spec.split_once('@') {
            Some((p, f)) => (p.to_string(), f.trim().parse().unwrap_or(0)),
            None => (spec, 0),
        };
        self.media.sel = Some(path);
        self.media.frame = frame;
        self.media.reveal = true;
    }

    fn media_start_load(&mut self, bin: &std::path::Path, f: &IsoFile) {
        let (tx, rx) = channel();
        let (bin, f2) = (bin.to_path_buf(), f.clone());
        std::thread::spawn(move || {
            let res = match media::kind_of(&f2.path) {
                Some(MediaKind::Xa) => media::xa_channels(&bin, &f2).and_then(|chs| {
                    chs.iter()
                        .map(media::decode_channel)
                        .collect::<anyhow::Result<Vec<_>>>()
                        .map(Loaded::Xa)
                }),
                Some(MediaKind::Str) => {
                    media::str_movie(&bin, &f2).map(|m| Loaded::Str(Arc::new(m)))
                }
                None => Err(anyhow::anyhow!("not a streamed media file")),
            };
            let _ = tx.send(res.map_err(|e| format!("{e:#}")));
        });
        self.media.loading = Some((f.path.clone(), rx));
        self.media.tex = None;
        self.media.playing = false;
    }

    /// Perform `song` off the UI thread.
    fn song_start_load(&mut self, lib: &Arc<crate::Library>, song: &Song) {
        let (tx, rx) = channel();
        let (lib, entry) = (Arc::clone(lib), song.entry);
        std::thread::spawn(move || {
            let res = music::render(&lib, entry).map(Loaded::Song);
            let _ = tx.send(res.map_err(|e| format!("{e:#}")));
        });
        self.media.loading = Some((song.key(), rx));
        self.media.tex = None;
        self.media.playing = false;
    }

    /// The songs of the open disc.
    pub(crate) fn songs(&mut self, lib: &crate::Library) -> &[Song] {
        self.media.songs.get_or_insert_with(|| music::songs(lib))
    }

    /// Open the view on `key` (a song from the search in Browse).
    pub(crate) fn show_media(&mut self, key: String) {
        self.mode = super::Mode::Media;
        self.media.auto_done = true;
        self.media.filter.clear();
        self.open_media(Some(key));
    }

    /// Choose `key` in the list, silent until it is played.
    pub(crate) fn open_media(&mut self, key: Option<String>) {
        self.media.reveal = true;
        if self.media.sel != key {
            self.player.stop();
            self.media.sel = key;
            self.media.frame = 0;
            self.media.playing = false;
            self.media.autoplay = false;
        }
    }

    pub(super) fn media_mode(&mut self, ui: &mut egui::Ui) {
        let Some(lib) = self.explorer.library.clone() else {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.label("Open a disc image first.");
            });
            return;
        };
        // Movies and voice are raw Mode 2 sectors, which only a disc image
        // has; the songs are in the archive, so a folder lists them too.
        let bin = match &lib.source {
            Source::Disc(bin) => Some(bin.clone()),
            Source::Extracted(_) => None,
        };
        self.media_auto();
        let mut files: Vec<IsoFile> = lib
            .iso_files
            .iter()
            .filter(|f| bin.is_some() && media::kind_of(&f.path).is_some())
            .cloned()
            .collect();
        files.sort_by_key(|f| media::natural_key(&f.path));
        let songs = self.songs(&lib).to_vec();
        let query = self.media.filter.trim().to_lowercase();
        let groups = media_groups(&songs, &files, &query);
        let order: Vec<&str> = groups
            .iter()
            .flat_map(|(_, rows)| rows.iter().map(|r| r.key.as_str()))
            .collect();

        let mut pick = None;
        // Reopen what was open last time. A disc without that file opens on
        // nothing, as a first start does.
        if self.media.sel.is_none()
            && let Some(last) = self.explorer.settings.media.take()
            && (files.iter().any(|f| f.path == last) || songs.iter().any(|s| s.key() == last))
        {
            pick = Some(last);
            self.media.reveal = true;
        }
        // Up / Down walk the list, as the archive list does.
        let cur = order
            .iter()
            .position(|k| self.media.sel.as_deref() == Some(*k));
        let from_search = super::search_keys(ui, "media");
        let first = from_search.then_some(0);
        let walked = (!ui.egui_wants_keyboard_input() && !order.is_empty())
            .then(|| first.or_else(|| super::list_step(ui, cur, order.len() - 1)))
            .flatten();
        // Enter on the chosen row plays it, as a double click does. A
        // control that has the keyboard keeps its own Enter.
        let mut play = cur.is_some()
            && !from_search
            && ui.memory(|m| m.focused().is_none())
            && !egui::Popup::is_any_open(ui.ctx())
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        if let Some(i) = walked {
            pick = Some(order[i].to_string());
        }
        let reveal = std::mem::take(&mut self.media.reveal);
        let side_max = super::side_panel_max(ui, 200.0);
        let panel = self
            .left_panel("media", 330.0, 0.0, side_max)
            .show(ui, |ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.media.filter)
                        .id(super::search_id("media"))
                        .hint_text("song, place or file")
                        .desired_width(f32::INFINITY),
                );
                super::clear_on_escape(ui, &field, &mut self.media.filter);
                if groups.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Nothing matches.").strong());
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                        for (title, rows) in &groups {
                            ui.heading(*title);
                            for r in rows {
                                let sel = self.media.sel.as_deref() == Some(r.key.as_str());
                                let row = ui.selectable_label(sel, &r.label);
                                let row = if r.note.is_empty() {
                                    row
                                } else {
                                    row.on_hover_text(&r.note)
                                };
                                if row.clicked() {
                                    pick = Some(r.key.clone());
                                }
                                play |= row.double_clicked();
                                let picked = pick.as_deref() == Some(r.key.as_str());
                                if walked.is_some() && picked {
                                    row.scroll_to_me(None);
                                } else if reveal && (sel || picked) {
                                    row.scroll_to_me(Some(egui::Align::Center));
                                }
                            }
                            ui.separator();
                        }
                        if bin.is_none() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Movies and voice are not in an extracted folder. Open \
                                         the disc image to play them.",
                                    )
                                    .weak(),
                                )
                                .wrap(),
                            );
                        }
                    });
            });
        self.note_left_panel(ui, "media", panel.response.rect.width());
        if let Some(p) = pick
            && self.media.sel.as_deref() != Some(p.as_str())
        {
            self.player.stop();
            self.media.sel = Some(p);
            self.media.frame = 0;
            self.media.playing = false;
            self.media.autoplay = false;
        }
        self.media.autoplay |= play;

        // Start or pick up the read of the chosen file.
        if let Some(sel) = self.media.sel.clone() {
            let have = self.media.loaded.as_ref().is_some_and(|(p, _)| *p == sel)
                || self.media.loading.as_ref().is_some_and(|(p, _)| *p == sel);
            if !have {
                if let Some(song) = songs.iter().find(|s| s.key() == sel) {
                    self.song_start_load(&lib, song);
                } else if let Some(bin) = &bin
                    && let Some(f) = files.iter().find(|f| f.path == sel)
                {
                    self.media_start_load(bin, f);
                }
            }
        }
        if let Some((p, rx)) = &self.media.loading
            && let Ok(res) = rx.try_recv()
        {
            self.media.loaded = Some((p.clone(), res));
            self.media.loading = None;
        }
        if self.media.loading.is_some() {
            ui.request_repaint_after(std::time::Duration::from_millis(100));
        }

        egui::CentralPanel::default().show(ui, |ui| {
            let Some(sel) = self.media.sel.clone() else {
                ui.label("Pick a song, a movie or a voice file on the left.");
                ui.label(
                    RichText::new(
                        "Songs are named for where they play in the game. Each voice file holds \
                         several channels. Songs and voice save as WAV.",
                    )
                    .weak(),
                );
                return;
            };
            let song = songs.iter().find(|s| s.key() == sel);
            ui.heading(song.map_or(sel.as_str(), |s| s.title.as_str()));
            if self.media.loading.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(if song.is_some() {
                        "Performing the song..."
                    } else {
                        "Reading sectors..."
                    });
                });
                return;
            }
            if let (Some(song), Some((_, Ok(Loaded::Song(_))))) = (song, &self.media.loaded) {
                self.song_view(ui, song);
                return;
            }
            enum View {
                Failed(String),
                Xa(Vec<(u8, u8, u32, psx_xa::Channels, f64)>),
                Str(Arc<StrAv>),
            }
            let view = match &self.media.loaded {
                None => return,
                Some((_, Err(e))) => View::Failed(e.clone()),
                Some((_, Ok(Loaded::Xa(tracks)))) => View::Xa(
                    tracks
                        .iter()
                        .map(|t| {
                            (
                                t.file_no,
                                t.ch_no,
                                t.sample_rate,
                                t.channels,
                                t.duration_secs(),
                            )
                        })
                        .collect(),
                ),
                Some((_, Ok(Loaded::Str(m)))) => View::Str(Arc::clone(m)),
                Some((_, Ok(Loaded::Song(_)))) => return,
            };
            match view {
                View::Failed(e) => {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                View::Xa(tracks) => self.xa_tracks(ui, &sel, &tracks),
                View::Str(m) => self.str_view(ui, &sel, &m),
            }
        });
    }

    /// A performed song: play it, move through it, save it.
    fn song_view(&mut self, ui: &mut egui::Ui, song: &Song) {
        let Some((_, Ok(Loaded::Song(track)))) = &self.media.loaded else {
            return;
        };
        let mut about = vec![crate::player::clock(track.duration_secs())];
        if let Some(album) = &song.album {
            about.push(format!("on the soundtrack album as \"{album}\""));
        }
        about.push(format!("number {} in the game's sound test", song.index));
        ui.label(about.join(", "));
        let playing = self.player.now_playing.as_deref() == Some(song.title.as_str());
        let toggle = matches!(super::transport_key(ui), Some(super::Transport::PlayPause));
        let export_key = self.take_export_key();
        let (mut play, mut export, mut entry) = (toggle && !playing, export_key, false);
        play |= std::mem::take(&mut self.media.autoplay) && !playing;
        ui.horizontal_wrapped(|ui| {
            play |= ui
                .button(if playing { "From the start" } else { "Play" })
                .on_hover_text("Space plays and stops")
                .clicked();
            export |= ui
                .button("Save as WAV...")
                .on_hover_text("Ctrl+E")
                .clicked();
            entry = ui
                .button("Show in Browse")
                .on_hover_text("Its archive entry: the instruments one by one, and the score")
                .clicked();
        });
        self.transport_row(ui);
        if entry && let Some(lib) = self.explorer.library.clone() {
            if let Some(pos) = lib.position_of(song.entry) {
                self.show_entry(pos);
            }
            return;
        }
        let Some((_, Ok(Loaded::Song(track)))) = &self.media.loaded else {
            return;
        };
        if toggle && playing {
            self.player.stop();
        } else if play {
            let (pcm, rate, ch) = (track.pcm.clone(), track.sample_rate, track.channels);
            if let Err(e) = self.player.play_stream(pcm, rate, ch, song.title.clone()) {
                self.explorer.error = Some(format!("{e:#}"));
            }
        }
        if export {
            let (pcm, rate, ch) = (track.pcm.clone(), track.sample_rate, track.channels);
            if let Some(out) = self.export_target(&format!("{}.wav", song.file_stem()), "wav") {
                let res = media::write_wav(&out, &pcm, ch, rate);
                self.report("WAV", res, &out);
            }
        }
    }

    fn xa_tracks(
        &mut self,
        ui: &mut egui::Ui,
        sel: &str,
        tracks: &[(u8, u8, u32, psx_xa::Channels, f64)],
    ) {
        self.transport_row(ui);
        if let Some(note) = media::xa_file_note(sel) {
            ui.label(note);
        }
        ui.label(format!("{} channels", tracks.len()));
        ui.separator();
        let stem = sel.rsplit('/').next().unwrap_or(sel).replace('.', "_");
        // Enter on the file plays its first channel.
        let asked = std::mem::take(&mut self.media.autoplay) && !tracks.is_empty();
        let mut action: Option<(usize, bool)> = asked.then_some((0, false));
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (i, (file_no, ch_no, rate, channels, secs)) in tracks.iter().enumerate() {
                ui.horizontal(|ui| {
                    // The buttons lead, so a long note never pushes them
                    // off the pane; the note is cut to what is left.
                    if ui.small_button("Play").clicked() {
                        action = Some((i, false));
                    }
                    if ui.small_button("WAV...").clicked() {
                        action = Some((i, true));
                    }
                    ui.monospace(format!(
                        "ch {ch_no:2}  {:<6} {:>7}",
                        if matches!(channels, psx_xa::Channels::Stereo) {
                            "stereo"
                        } else {
                            "mono"
                        },
                        crate::player::clock(*secs)
                    ))
                    .on_hover_text(format!(
                        "file {file_no}, channel {ch_no}, {rate} Hz, {secs:.1} s"
                    ));
                    if let Some(note) = media::xa_channel_note(sel, *ch_no) {
                        ui.add(egui::Label::new(note.as_ref() as &str).truncate())
                            .on_hover_text(note);
                    }
                });
            }
        });
        let Some((i, export)) = action else { return };
        let Some((_, Ok(Loaded::Xa(all)))) = &self.media.loaded else {
            return;
        };
        let t = &all[i];
        let (pcm, rate, ch, file_no, ch_no) =
            (t.pcm.clone(), t.sample_rate, t.channels, t.file_no, t.ch_no);
        let label = match media::xa_channel_note(sel, ch_no) {
            Some(note) => format!("{sel} ch {ch_no}: {note}"),
            None => format!("{sel} file {file_no} ch {ch_no}"),
        };
        if export {
            let name = format!("{stem}_f{file_no}_c{ch_no}.wav");
            if let Some(out) = self.export_target(&name, "wav") {
                let res = media::write_wav(&out, &pcm, ch, rate);
                self.report("WAV", res, &out);
            }
        } else if let Err(e) = self.player.play_stream(pcm, rate, ch, label) {
            self.explorer.error = Some(format!("{e:#}"));
        }
    }

    fn str_view(&mut self, ui: &mut egui::Ui, sel: &str, m: &StrAv) {
        let n = m.frames.len();
        if n == 0 {
            ui.label("No video frames assembled from this file.");
            return;
        }
        let period = m.frame_period_secs();
        let (w, h) = m.size();
        ui.label(format!(
            "{n} frames, {w}x{h}, {:.1} fps, {}",
            1.0 / period,
            match &m.audio {
                Some(a) => format!(
                    "{} Hz {} soundtrack, {:.1} s",
                    a.sample_rate,
                    if a.stereo() { "stereo" } else { "mono" },
                    a.duration_secs()
                ),
                None => "no soundtrack".into(),
            }
        ));
        if let Some(note) = crate::media::movie_note(sel) {
            ui.label(RichText::new(note).weak());
        }
        let export_key = self.take_export_key();
        let st = &mut self.media;
        st.frame = st.frame.min(n - 1);
        let asked = std::mem::take(&mut st.autoplay) && !st.playing;
        let mut start: Option<usize> = asked.then_some(st.frame);
        let mut stop = false;
        let mut export = false;
        ui.horizontal(|ui| {
            let key = super::transport_key(ui);
            let label = if st.playing { "Pause" } else { "Play" };
            if ui.button(label).on_hover_text("Space").clicked()
                || key == Some(super::Transport::PlayPause)
            {
                if st.playing {
                    stop = true;
                } else {
                    start = Some(st.frame);
                }
            }
            match key {
                Some(super::Transport::Back) => {
                    stop = true;
                    st.frame = st.frame.saturating_sub(1);
                }
                Some(super::Transport::Forward) => {
                    stop = true;
                    st.frame = (st.frame + 1).min(n - 1);
                }
                _ => {}
            }
            // The slider takes what the row has spare after its value box,
            // the time and the export button (egui's fixed 100 points ran
            // *Export frame PNG...* off the minimum window), as the
            // animation row's does.
            let left = ui.max_rect().right() - ui.cursor().left();
            ui.spacing_mut().slider_width = movie_slider_width(left);
            if ui
                .add(egui::Slider::new(&mut st.frame, 0..=n - 1).text("frame"))
                .changed()
            {
                stop = true;
            }
            ui.label(format!("{:.2} s", st.frame as f64 * period));
            if ui
                .button("Export frame PNG...")
                .on_hover_text("Ctrl+E")
                .clicked()
                || export_key
            {
                export = true;
            }
        });
        if stop && st.playing {
            st.playing = false;
            self.player.stop();
        }
        if let Some(from) = start {
            // A movie that has played out starts over.
            let from = if from + 1 >= n { 0 } else { from };
            let st = &mut self.media;
            st.playing = true;
            st.since = Some((Instant::now(), from));
            // The soundtrack resumes at the sample the starting frame shows.
            if let Some(a) = &m.audio
                && let Err(e) = self.player.play_stream(
                    media::soundtrack_from(a, from as f64 * period),
                    a.sample_rate,
                    a.channels,
                    format!("{sel} soundtrack"),
                )
            {
                self.explorer.error = Some(format!("{e:#}"));
            }
        }
        let st = &mut self.media;
        if st.playing {
            let (t0, from) = st.since.unwrap_or((Instant::now(), 0));
            // Pace by the soundtrack's own clock when it is playing, the
            // way the engine's movie player locks frames to the XA cursor;
            // the stream started at the starting frame's time.
            let start = from as f64 * period;
            let secs = match self.player.stream_secs() {
                Some(s) => start + s,
                None => start + t0.elapsed().as_secs_f64(),
            };
            let f = (secs / period) as usize;
            if f >= n {
                st.playing = false;
                st.frame = n - 1;
            } else {
                st.frame = f;
            }
            ui.ctx().request_repaint();
        }
        let frame = st.frame;
        if st.tex.as_ref().map(|(k, _)| *k) != Some(frame) {
            st.tex = m.frames[frame].decode_rgba().map(|rgba| {
                let fw = m.frames[frame].width as usize;
                let fh = m.frames[frame].height as usize;
                let img = ColorImage::from_rgba_unmultiplied([fw, fh], &rgba);
                (
                    frame,
                    ui.ctx().load_texture("str", img, TextureOptions::LINEAR),
                )
            });
        }
        if export {
            let stem = sel.rsplit('/').next().unwrap_or(sel).replace('.', "_");
            let name = format!("{stem}_frame{frame:04}.png");
            if let Some(out) = self.export_target(&name, "png") {
                let f = &m.frames[frame];
                let res = f
                    .decode_rgba()
                    .ok_or_else(|| anyhow::anyhow!("frame {frame} does not decode"))
                    .and_then(|rgba| {
                        psx_tim::write_png(&out, f.width as usize, f.height as usize, &rgba)
                    });
                self.report("PNG", res, &out);
            }
        }
        match &self.media.tex {
            Some((_, tex)) => {
                let avail = ui.available_size();
                let size = tex.size_vec2();
                let scale = (avail.x / size.x).min(avail.y / size.y).max(0.1);
                ui.image((tex.id(), size * scale));
            }
            None => {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!("frame {frame} does not decode"),
                );
            }
        }
    }
}

/// The list's groups and the rows `query` (lower case) leaves in each; a
/// group with none is left out.
fn media_groups(songs: &[Song], files: &[IsoFile], query: &str) -> Vec<(&'static str, Vec<Row>)> {
    let music = songs
        .iter()
        .filter(|s| s.matches(query))
        .map(|s| Row {
            key: s.key(),
            label: s.title.clone(),
            note: match (&s.album, &s.id) {
                (Some(a), Some(id)) => format!("\"{a}\" on the soundtrack album ({id})"),
                (Some(a), None) => format!("\"{a}\" on the soundtrack album"),
                (None, Some(id)) => format!("{id} in the game's sound test"),
                (None, None) => String::new(),
            },
        })
        .collect();
    let of_kind = |kind: MediaKind| {
        files
            .iter()
            .filter(|f| media::kind_of(&f.path) == Some(kind))
            .filter_map(|f| {
                let what = media::movie_note(&f.path)
                    .or_else(|| media::xa_file_note(&f.path).map(str::to_string))
                    .unwrap_or_default();
                let name = f.path.rsplit('/').next().unwrap_or(&f.path);
                let name = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
                let all = format!("{} {what}", f.path).to_lowercase();
                let size = super::human_size(f.size as u64);
                query
                    .split_whitespace()
                    .all(|w| all.contains(w))
                    .then(|| Row {
                        key: f.path.clone(),
                        label: format!("{name}  {}", what.trim_end_matches('.')),
                        note: format!("{what} {}, {size}", f.path).trim().to_string(),
                    })
            })
            .collect()
    };
    [
        ("Music", music),
        ("Movies", of_kind(MediaKind::Str)),
        ("Voice", of_kind(MediaKind::Xa)),
    ]
    .into_iter()
    .filter(|(_, rows): &(_, Vec<Row>)| !rows.is_empty())
    .collect()
}

/// The movie transport's frame slider width, given the `left` points of the
/// row after the Play button: what is left once the value box and label
/// (about 100 points), the time (about 50) and *Export frame PNG...* (about
/// 140) with their gaps are set aside, between 40 and 480 points.
fn movie_slider_width(left: f32) -> f32 {
    (left - 310.0).clamp(40.0, 480.0)
}
