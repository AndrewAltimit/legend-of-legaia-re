//! `asset-viewer dialog` renders the dialog lines of a file (a decompressed
//! scene MAN): walks the bytecode
//! interpreter through `DialogPlayer`, types out a page glyph-by-glyph, and
//! blits it into a centered dialog box via the extracted font.

use anyhow::{Context, Result};
use legaia_engine_render::{RenderTarget, Renderer, TextOverlay, UploadedFontAtlas};
use legaia_engine_ui::{TextDraw, text_draws_for};
use legaia_font::Font;
use std::path::Path;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

/// Boot the dialog runner. Loads the file, picks its
/// `message_index`-th `0x1F`-led line, and hands it to a winit-driven [`DialogApp`].
pub(crate) fn run_dialog(
    path: &Path,
    message_index: usize,
    extracted_root: &Path,
    glyphs_per_frame: u8,
) -> Result<()> {
    let buf = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let leads = text_lines(&buf);
    if message_index >= leads.len() {
        anyhow::bail!(
            "line {message_index} out of range ({} has {} lines)",
            path.display(),
            leads.len(),
        );
    }

    let font = Font::load_from_extracted(extracted_root).with_context(|| {
        format!(
            "load extracted font under {} (run `legaia-extract` - it writes extracted/font/ - or `font-extract --disc <bin>`)",
            extracted_root.display()
        )
    })?;

    let event_loop =
        legaia_app_theme::startup_guard::guarded(EventLoop::new).context("create event loop")?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = DialogApp {
        title: format!("MES {} - message {}", path.display(), message_index),
        path_label: path.display().to_string(),
        message_index,
        leads,
        buf,
        font,
        glyphs_per_frame: glyphs_per_frame.max(1),
        pc: 0,
        wait: 0,
        page_glyphs: Vec::new(),
        log: Vec::new(),
        page_break: false,
        done: false,
        frame_count: 0,
        window: None,
        renderer: None,
        font_atlas: None,
    };
    app.reset_player()
        .with_context(|| "build initial dialog player")?;
    event_loop.run_app(&mut app).context("event loop")?;
    Ok(())
}

/// The `0x1F` leads of `buf` that start a line of text: at least two letters
/// or signs and nothing but glyphs, spacing and names up to the end byte. A
/// scene file holds more than dialog, and `0x1F` in the rest is a plain value.
/// Every lead when no line reads as text.
fn text_lines(buf: &[u8]) -> Vec<usize> {
    use legaia_mes::MesEvent;
    let leads = legaia_mes::line_leads(buf);
    let reads = |&lead: &usize| {
        let events = legaia_mes::Interpreter::new_at(buf, lead + 1).collect_events();
        let glyphs = events
            .iter()
            .filter(|e| matches!(e, MesEvent::Glyph(0x20..=0x7E)))
            .count();
        matches!(events.last(), Some(MesEvent::EndOfMessage(0)))
            && glyphs >= 2
            && glyphs * 10 >= (events.len() - 1) * 8
    };
    let text: Vec<usize> = leads.iter().copied().filter(|l| reads(l)).collect();
    if text.is_empty() { leads } else { text }
}

/// Dialog viewer state: the MES buffer, the font, and how far the shown line
/// has been read.
struct DialogApp {
    title: String,
    path_label: String,
    message_index: usize,
    /// Offset of every `0x1F` line lead in `buf`.
    leads: Vec<usize>,
    buf: Vec<u8>,
    font: Font,
    glyphs_per_frame: u8,
    /// Offset in `buf` of the next byte to read.
    pc: usize,
    /// Frames since the last event.
    wait: u8,
    /// Glyph bytes that have been "typed out" so far on the current page.
    /// Reset on page break dismissal.
    page_glyphs: Vec<u8>,
    /// Last 3 control / unknown events for the status line.
    log: Vec<String>,
    page_break: bool,
    done: bool,
    frame_count: u64,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    font_atlas: Option<UploadedFontAtlas>,
}

impl DialogApp {
    /// Read at most one event of the line, on the frames the pace names, and
    /// stash the result in `page_glyphs` / `log`. Stops at a page break and at
    /// the end.
    fn step_player(&mut self) {
        if self.done || self.page_break {
            return;
        }
        self.wait += 1;
        if self.wait < self.glyphs_per_frame {
            return;
        }
        self.wait = 0;
        let mut line = legaia_mes::Interpreter::new_at(&self.buf, self.pc);
        let event = line.next_event();
        self.pc = line.pc();
        match event {
            Some(legaia_mes::MesEvent::Glyph(g)) => self.page_glyphs.push(g),
            Some(legaia_mes::MesEvent::WideGlyph(op, arg)) => {
                // Wide glyphs are rendered as one tile; until the
                // wide-tile font lookup is wired we push the arg byte
                // so the visible page advances and log the pair.
                self.page_glyphs.push(arg);
                self.push_log(format!("[WIDE {op:02X} {arg:02X}]"));
            }
            Some(legaia_mes::MesEvent::Control(_)) => {
                self.page_break = true;
                self.push_log("[PAGE]".to_string());
            }
            Some(legaia_mes::MesEvent::EndOfMessage(_)) | None => {
                self.done = true;
                self.push_log("[END]".to_string());
            }
            Some(ev) => self.push_log(format!("{ev:?}")),
        }
    }

    /// Reset the per-page state for `self.message_index`. Called at startup
    /// and whenever the user picks a different message.
    fn reset_player(&mut self) -> Result<()> {
        let lead = self
            .leads
            .get(self.message_index)
            .ok_or_else(|| anyhow::anyhow!("line {} out of range", self.message_index))?;
        self.pc = lead + 1;
        self.wait = 0;
        self.page_glyphs.clear();
        self.log.clear();
        self.page_break = false;
        self.done = false;
        Ok(())
    }

    fn push_log(&mut self, line: String) {
        self.log.push(line);
        if self.log.len() > 3 {
            let drain = self.log.len() - 3;
            self.log.drain(..drain);
        }
    }

    /// Build the per-frame [`TextDraw`] list: the dialog window's text plus
    /// a status footer.
    fn build_text(&self, surface: (u32, u32)) -> Vec<TextDraw> {
        let Some(_atlas) = &self.font_atlas else {
            return Vec::new();
        };
        let mut out = Vec::new();
        // Laid out at the font's own size, enlarged at the end.
        let k = crate::text::scale(surface);
        let (w, h) = (surface.0 / k as u32, surface.1 / k as u32);
        let white = [1.0, 1.0, 1.0, 1.0];
        let dim = crate::text::DIM;
        let yellow = [1.0, 0.95, 0.55, 1.0];

        // Top-left header.
        let header = format!(
            "MES  msg {} / {}  ({} bytes)  fr {}",
            self.message_index,
            self.leads.len(),
            self.buf.len(),
            self.frame_count
        );
        let layout = self.font.layout_ascii(&header);
        out.extend(text_draws_for(&layout, (8, 8), dim));

        // Path on second line.
        let layout = self.font.layout_ascii(&self.path_label);
        out.extend(text_draws_for(&layout, (8, 26), dim));

        // Centered "dialog box" - pen near the lower-third of the surface.
        let pen_x = ((w as i32) / 6).max(16);
        let pen_y = ((h as i32) * 2 / 3).max(64);
        let layout = self.font.layout(&self.page_glyphs);
        out.extend(text_draws_for(&layout, (pen_x, pen_y), white));

        // Status footer.
        let footer = if self.done {
            "[end of message]   N: next message    P: previous   R: reset    Esc: quit".to_string()
        } else if self.page_break {
            "[page break]   Z / Enter: continue    R: reset    Esc: quit".to_string()
        } else {
            format!(
                "playing... {} glyphs   pace {} fr/glyph    R: reset    Esc: quit",
                self.page_glyphs.len(),
                self.glyphs_per_frame,
            )
        };
        let layout = self.font.layout_ascii(&footer);
        out.extend(text_draws_for(&layout, (8, (h as i32) - 36), yellow));

        // Recent control log.
        let mut log_y = (h as i32) - 22;
        for line in self.log.iter().rev().take(3) {
            let layout = self.font.layout_ascii(line);
            out.extend(text_draws_for(&layout, (8, log_y), dim));
            log_y -= 14;
        }
        crate::text::enlarge(out, k)
    }

    fn upload_font(&mut self) {
        let Some(r) = &self.renderer else {
            return;
        };
        match r.upload_font(&self.font) {
            Ok(a) => self.font_atlas = Some(a),
            Err(e) => log::error!("font atlas upload failed: {e:#}"),
        }
    }

    fn advance_page(&mut self) {
        if self.page_break {
            self.page_break = false;
            // Drop the typed-out glyphs of the prior page so the player
            // continues into the next page from a fresh visual state.
            self.page_glyphs.clear();
        }
    }

    fn jump_message(&mut self, delta: i32) {
        let next = (self.message_index as i32) + delta;
        if next < 0 || (next as usize) >= self.leads.len() {
            return;
        }
        self.message_index = next as usize;
        if let Err(e) = self.reset_player() {
            log::warn!("can't jump to message {next}: {e:#}");
        }
    }
}

impl ApplicationHandler for DialogApp {
    fn resumed(&mut self, evl: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = WindowAttributes::default()
            .with_title(&self.title)
            .with_inner_size(winit::dpi::LogicalSize::new(720.0, 480.0));
        let window = match evl.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                log::error!("create_window: {e:#}");
                evl.exit();
                return;
            }
        };
        let size = window.inner_size();
        let renderer = match Renderer::new_with(window.clone(), size.width, size.height, false) {
            Ok(r) => r,
            Err(e) => {
                log::error!("Renderer::new: {e:#}");
                evl.exit();
                return;
            }
        };
        self.window = Some(window);
        self.renderer = Some(renderer);
        self.upload_font();
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn window_event(&mut self, evl: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => evl.exit(),
            WindowEvent::Resized(size) => {
                if let Some(r) = self.renderer.as_mut() {
                    r.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => match code {
                KeyCode::Escape => evl.exit(),
                KeyCode::KeyZ | KeyCode::Enter => self.advance_page(),
                KeyCode::KeyR => {
                    if let Err(e) = self.reset_player() {
                        log::warn!("reset failed: {e:#}");
                    }
                }
                KeyCode::KeyN | KeyCode::PageDown => self.jump_message(1),
                KeyCode::KeyP | KeyCode::PageUp => self.jump_message(-1),
                _ => {}
            },
            WindowEvent::RedrawRequested => {
                self.frame_count += 1;
                self.step_player();
                if let (Some(r), Some(atlas)) = (&self.renderer, self.font_atlas.as_ref()) {
                    let (w, h) = r.surface_size();
                    let draws = self.build_text((w, h));
                    let overlay = TextOverlay {
                        atlas,
                        draws: &draws,
                        blend: &[],
                    };
                    if let Err(e) = r.render(RenderTarget::TextOnly(&overlay)) {
                        log::error!("render error: {e:#}");
                    }
                }
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_leads_of_text_are_lines() {
        let buf = b"\x1f\x03\x02\x1fHello there.\0\x1f\x90\x91\0\x1fYes\0";
        assert_eq!(text_lines(buf), [3, 21]);
        assert_eq!(text_lines(b"\x1f\x03\x1f\x04"), [0, 2]);
    }
}
