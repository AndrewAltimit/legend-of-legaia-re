//! The Browse view's *Script* tab: a scene bundle's field-VM scripts, one MAN
//! record at a time, disassembled (`crate::analyze::scene_scripts`, over
//! `legaia_scene_formats::field_disasm`).

use eframe::egui::{self, RichText};

use super::{App, EXPORT_KEY_HINT, count_noun, find_terms, line_matches, small_button_width};
use crate::analyze::{Analysis, ScriptLine, ScriptRecord};
use crate::export;

/// The Script tab's state.
#[derive(Default)]
pub(crate) struct ScriptState {
    /// The record shown, by its index in [`Analysis::scripts`]; `None` shows
    /// every record, one after another.
    pub(crate) record: Option<usize>,
    /// The find field: only lines holding every word show.
    pub(crate) filter: String,
    /// The entry the record pick belongs to: another entry starts on its
    /// scene-entry script.
    pub(crate) entry: Option<u32>,
}

/// One script line as the tab shows it and *Save script* writes it.
pub(crate) fn line_text(l: &ScriptLine) -> String {
    let mut s = format!("0x{:04X}  {:<20}  {}", l.pc, l.bytes, l.text);
    if let Some(d) = &l.dialog {
        s.push_str("  \"");
        s.push_str(d);
        s.push('"');
    }
    s
}

/// Every record of the entry as text, for *Save script*.
pub(crate) fn script_text(scripts: &[ScriptRecord]) -> String {
    let mut out = String::new();
    for r in scripts {
        out.push_str(&format!(
            "; {} - MAN partition {}, record {}, at 0x{:X}, first opcode at +0x{:X}\n",
            r.label(),
            r.partition,
            r.record,
            r.start,
            r.pc0
        ));
        for l in &r.lines {
            out.push_str(&line_text(l));
            out.push('\n');
        }
        out.push('\n');
    }
    out
}

impl App {
    pub(super) fn script_tab(&mut self, ui: &mut egui::Ui, lib: &crate::Library, a: &Analysis) {
        if a.scripts.is_empty() {
            ui.label("No field scripts in this entry: they live in a scene bundle's MAN.");
            return;
        }
        // A new entry opens on its scene-entry script.
        if self.script.entry != Some(a.index) {
            self.script.entry = Some(a.index);
            self.script.record = Some(0);
        }
        if self.script.record.is_some_and(|r| r >= a.scripts.len()) {
            self.script.record = Some(0);
        }
        let mut key = self.take_export_key();
        let terms = find_terms(&self.script.filter);
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button("Save script...")
                .on_hover_text(format!(
                    "Every record's disassembly as text ({EXPORT_KEY_HINT})"
                ))
                .clicked()
                || std::mem::take(&mut key)
            {
                let name = format!("{}_script.txt", lib.stem(a.index));
                if let Some(out) = self.export_target(&name, "txt") {
                    let res = export::bytes(script_text(&a.scripts).as_bytes(), &out);
                    self.report("script", res, &out);
                }
            }
            ui.label("Record:");
            let picked = match self.script.record {
                Some(i) => a.scripts[i].label(),
                None => format!("All {}", count_noun(a.scripts.len(), "record")),
            };
            egui::ComboBox::from_id_salt("script_record")
                .selected_text(picked)
                .width(240.0)
                .height(420.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.script.record,
                        None,
                        format!("All {}", count_noun(a.scripts.len(), "record")),
                    );
                    for (i, r) in a.scripts.iter().enumerate() {
                        let errors = r.errors();
                        let label = if errors > 0 {
                            format!("{}  ({} ops, {errors} unread)", r.label(), r.lines.len())
                        } else {
                            format!("{}  ({} ops)", r.label(), r.lines.len())
                        };
                        ui.selectable_value(&mut self.script.record, Some(i), label);
                    }
                })
                .response
                .on_hover_text(
                    "A MAN record: the scene-entry system script, each placed actor's \
                     script, the objects' and the cutscene events'.",
                );
            ui.label("Find:");
            let clear_w = small_button_width(ui, "x") + ui.spacing().item_spacing.x;
            let field_w = (ui.available_width() - clear_w - 110.0).clamp(80.0, 220.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.script.filter)
                    .hint_text("op, operand or text")
                    .desired_width(field_w),
            )
            .on_hover_text(
                "Shows only the lines holding every word typed here (a mnemonic such as \
                 GiveItem, an operand, a byte, dialog), in any order and either case, in \
                 every record. Save script still writes every line.",
            );
            if !self.script.filter.is_empty()
                && ui.small_button("x").on_hover_text("Clear").clicked()
            {
                self.script.filter.clear();
            }
        });
        // A find searches every record: the question it answers is where in
        // the scene an op or a line is.
        let shown: Vec<&ScriptRecord> = match self.script.record {
            Some(i) if terms.is_empty() => vec![&a.scripts[i]],
            _ => a.scripts.iter().collect(),
        };
        // One row per line, a heading row ahead of each record: the rows are
        // virtualised, so a scene's thousands of instructions scroll freely.
        enum Row<'a> {
            Head(&'a ScriptRecord),
            Line(&'a ScriptLine),
        }
        let mut rows: Vec<Row> = Vec::new();
        for r in &shown {
            let lines: Vec<&ScriptLine> = r
                .lines
                .iter()
                .filter(|l| line_matches(&line_text(l), &terms))
                .collect();
            if lines.is_empty() && !terms.is_empty() {
                continue;
            }
            rows.push(Row::Head(r));
            rows.extend(lines.into_iter().map(Row::Line));
        }
        let ops = rows.iter().filter(|r| matches!(r, Row::Line(_))).count();
        let total: usize = shown.iter().map(|r| r.lines.len()).sum();
        ui.label(
            RichText::new(if terms.is_empty() {
                format!(
                    "{}; offsets count from the record's start, as its jumps do",
                    count_noun(total, "instruction")
                )
            } else {
                let records = rows.iter().filter(|r| matches!(r, Row::Head(_))).count();
                format!(
                    "{ops} of {total} instructions, in {}; a find searches every record",
                    count_noun(records, "record")
                )
            })
            .weak(),
        );
        if rows.is_empty() {
            ui.label(RichText::new("No line holds those words.").weak());
            return;
        }
        let h = ui.text_style_height(&egui::TextStyle::Monospace);
        let warn = crate::theme::warn(ui);
        let accent = crate::theme::accent(ui);
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show_rows(ui, h, rows.len(), |ui, range| {
                for row in &rows[range] {
                    // One text row per line: a wrapped row would put the
                    // virtualised rows out of step with the scroll bar.
                    match row {
                        Row::Head(r) => {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{}  (partition {}, record {}, MAN 0x{:X})",
                                        r.label(),
                                        r.partition,
                                        r.record,
                                        r.start
                                    ))
                                    .monospace()
                                    .strong()
                                    .color(accent),
                                )
                                .extend(),
                            );
                        }
                        Row::Line(l) => {
                            let text = RichText::new(line_text(l)).monospace();
                            let text = if l.error { text.color(warn) } else { text };
                            let resp = ui.add(egui::Label::new(text).extend());
                            if l.error {
                                resp.on_hover_text(
                                    "A byte the disassembler cannot read here; the walk goes \
                                     on one byte later.",
                                );
                            }
                        }
                    }
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(pc: usize, text: &str, dialog: Option<&str>, error: bool) -> ScriptLine {
        ScriptLine {
            pc,
            bytes: "4C E2 03 00".into(),
            text: text.into(),
            dialog: dialog.map(str::to_string),
            error,
        }
    }

    #[test]
    fn a_line_reads_offset_bytes_op_and_its_dialog() {
        let l = line(0x0A, "Text len=12", Some("Hello|there"), false);
        let s = line_text(&l);
        assert!(s.starts_with("0x000A  4C E2 03 00"));
        assert!(s.contains("Text len=12"));
        assert!(s.ends_with("\"Hello|there\""));
    }

    #[test]
    fn saved_text_heads_each_record_with_its_place() {
        let r = ScriptRecord {
            partition: 1,
            record: 0,
            start: 0x40,
            pc0: 5,
            placement: None,
            lines: vec![
                line(5, "Nop", None, false),
                line(6, ".byte (x)", None, true),
            ],
        };
        let t = script_text(std::slice::from_ref(&r));
        assert!(t.starts_with("; Scene entry (system script) - MAN partition 1, record 0"));
        assert_eq!(t.lines().count(), 4, "head, two lines, blank: {t}");
        assert_eq!(r.errors(), 1);
    }
}
