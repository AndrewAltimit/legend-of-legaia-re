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
    /// A jump the next frame scrolls to: (record index, offset).
    goto: Option<(usize, usize)>,
    /// The line the last jump landed on, drawn highlighted.
    mark: Option<(usize, usize)>,
    /// Where each jump was taken from, for *Back*: the record pick then,
    /// the record and the offset of the jumping line.
    back: Vec<(Option<usize>, usize, usize)>,
}

/// An item's name for a script line: `names` gives the disc's names.
pub(crate) type ItemName<'a> = &'a dyn Fn(u8) -> Option<String>;

/// One script line as the tab shows it and *Save script* writes it: the
/// item an instruction names follows its operands, and a dialog line's
/// item tokens read as the item, when `item` names it.
pub(crate) fn line_text(l: &ScriptLine, item: ItemName) -> String {
    let mut s = format!("0x{:04X}  {:<20}  {}", l.pc, l.bytes, l.text);
    if let Some(n) = l.item.and_then(item) {
        s.push_str(" (");
        s.push_str(&n);
        s.push(')');
    }
    if let Some(d) = &l.dialog {
        s.push_str("  \"");
        s.push_str(&crate::splice_item_names(d, item));
        s.push('"');
    }
    s
}

/// The points left on a wrapping row from where its next control lands.
/// `Ui::available_width` answers with the whole row there, whatever the row
/// already holds.
fn row_left(ui: &egui::Ui) -> f32 {
    ui.max_rect().right() - ui.cursor().left()
}

/// The Record picker's widest: room for a placed actor's label.
const RECORD_PICKER_MAX: f32 = 240.0;
/// Its narrowest; a row with less left for it than this starts a new one.
const RECORD_PICKER_MIN: f32 = 140.0;

/// The Record picker's width with `row_left` points left on its toolbar row:
/// all [`RECORD_PICKER_MAX`] where the row has it, else what the row holds,
/// so the picker never runs past the pane's edge.
fn record_picker_width(row_left: f32) -> f32 {
    row_left.floor().clamp(RECORD_PICKER_MIN, RECORD_PICKER_MAX)
}

/// A record's heading line, as the tab and *Save script* write it.
fn record_head(r: &ScriptRecord) -> String {
    format!(
        "; {} - MAN partition {}, record {}, at 0x{:X}, first opcode at +0x{:X}",
        r.label(),
        r.partition,
        r.record,
        r.start,
        r.pc0
    )
}

/// Every record of the entry as text, for *Save script*.
pub(crate) fn script_text(scripts: &[ScriptRecord], item: ItemName) -> String {
    let mut out = String::new();
    for r in scripts {
        out.push_str(&record_head(r));
        out.push('\n');
        for l in &r.lines {
            out.push_str(&line_text(l, item));
            out.push('\n');
        }
        out.push('\n');
    }
    out
}

/// The line a jump to `pc` in record `rec` lands on: the instruction that
/// starts there, else the last one before it (a target inside an operand
/// the linear walk read past).
fn landing<'a>(lines: impl Iterator<Item = (usize, &'a ScriptLine)>, pc: usize) -> Option<usize> {
    let mut best = None;
    for (i, l) in lines {
        if l.pc == pc {
            return Some(i);
        }
        if l.pc < pc {
            best = Some(i);
        }
    }
    best
}

/// One row of the tab: a heading ahead of each record, then its lines,
/// each with its record's index in [`Analysis::scripts`].
enum Row<'a> {
    Head(&'a ScriptRecord),
    Line(usize, &'a ScriptLine),
}

impl App {
    pub(super) fn script_tab(&mut self, ui: &mut egui::Ui, lib: &crate::Library, a: &Analysis) {
        if a.scripts.is_empty() {
            ui.label("This entry has no event scripts: a place keeps them in its scene bundle.");
            return;
        }
        // A new entry opens on its scene-entry script.
        if self.script.entry != Some(a.index) {
            self.script.entry = Some(a.index);
            self.script.record = Some(0);
            self.script.goto = None;
            self.script.mark = None;
            self.script.back.clear();
        }
        if self.script.record.is_some_and(|r| r >= a.scripts.len()) {
            self.script.record = Some(0);
        }
        self.load_item_names(lib);
        // The names are copied out, so the tab's buttons can borrow `self`.
        let table = Self::item_table(&self.item_names, self.text_item_names);
        let names: Vec<Option<String>> = (0..=u8::MAX)
            .map(|id| table.and_then(|t| t.name(id)).map(str::to_string))
            .collect();
        let name_of = |id: u8| names[id as usize].clone();
        let item: ItemName = &name_of;
        let mut key = self.take_export_key();
        let terms = find_terms(&self.script.filter);
        // A find searches every record: the question it answers is where in
        // the scene an op or a line is.
        let shown: Vec<(usize, &ScriptRecord)> = match self.script.record {
            Some(i) if terms.is_empty() => vec![(i, &a.scripts[i])],
            _ => a.scripts.iter().enumerate().collect(),
        };
        // One row per line, a heading row ahead of each record: the rows are
        // virtualised, so a scene's thousands of instructions scroll freely.
        let mut rows: Vec<Row> = Vec::new();
        for &(ri, r) in &shown {
            let lines: Vec<&ScriptLine> = r
                .lines
                .iter()
                .filter(|l| line_matches(&line_text(l, item), &terms))
                .collect();
            if lines.is_empty() && !terms.is_empty() {
                continue;
            }
            rows.push(Row::Head(r));
            rows.extend(lines.into_iter().map(|l| Row::Line(ri, l)));
        }
        let shown_text = || -> String {
            let mut out = String::new();
            for row in &rows {
                match row {
                    Row::Head(r) => {
                        if !out.is_empty() {
                            out.push('\n');
                        }
                        out.push_str(&record_head(r));
                    }
                    Row::Line(_, l) => out.push_str(&line_text(l, item)),
                }
                out.push('\n');
            }
            out
        };
        let mut copied = None;
        let mut go_back = false;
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
                    let res = export::bytes(script_text(&a.scripts, item).as_bytes(), &out);
                    self.report("script", res, &out);
                }
            }
            if ui
                .small_button("Copy")
                .on_hover_text("Copy the lines shown (the record, or what the find keeps) as text")
                .clicked()
            {
                copied = Some(shown_text());
            }
            if !self.script.back.is_empty()
                && ui
                    .small_button("< Back")
                    .on_hover_text("Return to the line the last jump was taken from")
                    .clicked()
            {
                go_back = true;
            }
            // The picker is a container, which a wrapping row places where
            // the row stands however little is left of it: at the minimum
            // window width it ran past the pane's edge, and the pane then
            // laid everything under it out at that wider width, so the
            // count line was cut instead of wrapped. It starts a new row
            // when this one has no room for it, and never asks for more
            // than the row holds.
            let label_w = small_button_width(ui, "Record:");
            if row_left(ui) < label_w + RECORD_PICKER_MIN {
                ui.end_row();
            }
            ui.label("Record:");
            let picked = match self.script.record {
                Some(i) => a.scripts[i].label(),
                None => format!("All {}", count_noun(a.scripts.len(), "record")),
            };
            egui::ComboBox::from_id_salt("script_record")
                .selected_text(picked)
                .width(record_picker_width(row_left(ui)))
                // A label longer than the picker ends in an ellipsis; left
                // to extend, it widens the picker past the width asked for.
                .truncate()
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
            // Room for the clear button and the Item names box on the same row.
            let field_w = (ui.available_width() - clear_w - 140.0).clamp(80.0, 200.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.script.filter)
                    .hint_text("op, operand, item or text")
                    .desired_width(field_w),
            )
            .on_hover_text(
                "Shows only the lines holding every word typed here (a mnemonic such as \
                 GiveItem, an operand, an item's name, a byte, dialog), in any order and \
                 either case, in every record. Save script still writes every line.",
            );
            if !self.script.filter.is_empty()
                && ui.small_button("x").on_hover_text("Clear").clicked()
            {
                self.script.filter.clear();
            }
            ui.checkbox(&mut self.text_item_names, "Item names")
                .on_hover_text(
                    "Name the item a GiveItem or SetEquipSlot hands over, read from the \
                     disc (the same switch as the Text tab's).",
                );
        });
        if let Some(text) = copied {
            let lines = text.lines().count();
            ui.ctx().copy_text(text);
            self.explorer.status = Some(format!(
                "Copied {} to the clipboard",
                count_noun(lines, "line")
            ));
        }
        if go_back && let Some((pick, rec, pc)) = self.script.back.pop() {
            self.script.record = pick;
            self.script.goto = Some((rec, pc));
            self.script.mark = Some((rec, pc));
            ui.ctx().request_repaint();
        }
        let ops = rows.iter().filter(|r| matches!(r, Row::Line(..))).count();
        let total: usize = shown.iter().map(|(_, r)| r.lines.len()).sum();
        ui.label(
            RichText::new(if terms.is_empty() {
                format!(
                    "{}; offsets count from the record's start; > follows a jump",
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
        let row_of = |rec: usize, pc: usize| {
            landing(
                rows.iter().enumerate().filter_map(|(i, r)| match r {
                    Row::Line(ri, l) if *ri == rec => Some((i, *l)),
                    _ => None,
                }),
                pc,
            )
        };
        let marked = self.script.mark.and_then(|(rec, pc)| row_of(rec, pc));
        // The go-to gutter's width: its widest label, in the code font.
        let gutter_w = {
            let font = egui::TextStyle::Monospace.resolve(ui.style());
            let w = |t: &str| {
                ui.painter()
                    .layout_no_wrap(t.to_string(), font.clone(), egui::Color32::WHITE)
                    .size()
                    .x
            };
            w("> 0x0000").max(w("> 99 jumps")) + ui.spacing().button_padding.x * 2.0
        };
        // Every row is a horizontal strip (a line with its jump links), at
        // least one control tall: the virtualised rows need one height.
        let h = ui
            .text_style_height(&egui::TextStyle::Monospace)
            .max(ui.spacing().interact_size.y);
        let warn = crate::theme::warn(ui);
        let accent = crate::theme::accent(ui);
        let mark_bg = ui.visuals().selection.bg_fill;
        let ink = ui.visuals().text_color();
        let mark_ink = ui.visuals().selection.stroke.color;
        // The pane's visible width: what a record's heading is fitted to,
        // whatever the longest line scrolls the area out to.
        let pane_w = ui.available_width();
        let mut area = egui::ScrollArea::both().auto_shrink([false, false]);
        if let Some((rec, pc)) = self.script.goto.take()
            && let Some(row) = row_of(rec, pc)
        {
            // A few lines of lead-in above the landing line.
            let lead = row.saturating_sub(3) as f32;
            area = area.vertical_scroll_offset(lead * (h + ui.spacing().item_spacing.y));
        }
        // A jump taken this frame: (record, from-offset, to-offset).
        let mut jump: Option<(usize, usize, usize)> = None;
        area.show_rows(ui, h, rows.len(), |ui, range| {
            for (i, row) in rows.iter().enumerate().skip(range.start).take(range.len()) {
                // One text row per line: a wrapped row would put the
                // virtualised rows out of step with the scroll bar.
                match row {
                    Row::Head(r) => {
                        ui.horizontal(|ui| {
                            ui.set_min_height(h);
                            // The heading fits the pane, cut with an
                            // ellipsis and whole on hover: at the minimum
                            // window it ran past the edge and only a
                            // sideways scroll showed its record number.
                            let full = format!(
                                "{}  (partition {}, record {}, MAN 0x{:X})",
                                r.label(),
                                r.partition,
                                r.record,
                                r.start
                            );
                            ui.set_max_width(pane_w);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&full).monospace().strong().color(accent),
                                )
                                .truncate(),
                            )
                            .on_hover_text(full);
                        });
                    }
                    Row::Line(rec, l) => {
                        ui.horizontal(|ui| {
                            ui.set_min_height(h);
                            // The go-to gutter leads the row, one width on
                            // every row, so a long line cannot push its jump
                            // off the right edge of a narrow window and the
                            // instruction text stays in one column.
                            ui.allocate_ui_with_layout(
                                egui::vec2(gutter_w, h),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_min_width(gutter_w);
                                    match l.jumps.as_slice() {
                                        [] => {}
                                        [t] => {
                                            let t = *t;
                                            if ui
                                                .link(
                                                    RichText::new(format!("> 0x{t:04X}"))
                                                        .monospace(),
                                                )
                                                .on_hover_text(format!(
                                                    "Go to the instruction at 0x{t:04X} in \
                                                     this record; Back returns here"
                                                ))
                                                .clicked()
                                            {
                                                jump = Some((*rec, l.pc, t));
                                            }
                                        }
                                        many => {
                                            ui.menu_button(
                                                RichText::new(format!("> {} jumps", many.len()))
                                                    .monospace(),
                                                |ui| {
                                                    for &t in many {
                                                        if ui
                                                            .button(format!("Go to 0x{t:04X}"))
                                                            .clicked()
                                                        {
                                                            jump = Some((*rec, l.pc, t));
                                                            ui.close();
                                                        }
                                                    }
                                                },
                                            )
                                            .response
                                            .on_hover_text(
                                                "Each place this line can jump to in this \
                                                 record; Back returns here",
                                            );
                                        }
                                    }
                                },
                            );
                            // An explicit ink: a label with a context menu
                            // otherwise takes the dimmer interactive colour.
                            let text = RichText::new(line_text(l, item)).monospace();
                            let mut text = text.color(if l.error { warn } else { ink });
                            if marked == Some(i) {
                                text = text.background_color(mark_bg).color(mark_ink);
                            }
                            let resp = ui.add(egui::Label::new(text).extend());
                            let resp = if l.error {
                                resp.on_hover_text(
                                    "A byte the disassembler cannot read here; the walk goes \
                                     on one byte later.",
                                )
                            } else {
                                resp
                            };
                            resp.context_menu(|ui| {
                                if ui.button("Copy line").clicked() {
                                    ui.ctx().copy_text(line_text(l, item));
                                    ui.close();
                                }
                                if ui.button("Copy record").clicked() {
                                    ui.ctx().copy_text(script_text(
                                        std::slice::from_ref(&a.scripts[*rec]),
                                        item,
                                    ));
                                    ui.close();
                                }
                                for &t in &l.jumps {
                                    if ui.button(format!("Go to 0x{t:04X}")).clicked() {
                                        jump = Some((*rec, l.pc, t));
                                        ui.close();
                                    }
                                }
                            });
                        });
                    }
                }
            }
        });
        if let Some((rec, from, to)) = jump {
            self.script.back.push((self.script.record, rec, from));
            // The landing line can sit outside what the find keeps, or in
            // another record than the one picked: show the whole record.
            self.script.filter.clear();
            if self.script.record.is_some() {
                self.script.record = Some(rec);
            }
            self.script.goto = Some((rec, to));
            self.script.mark = Some((rec, to));
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Record picker takes its full width on a wide pane and what is
    /// left of the row on a narrow one, never less than a readable label.
    #[test]
    fn the_record_picker_fits_its_row() {
        assert_eq!(record_picker_width(600.0), RECORD_PICKER_MAX);
        assert_eq!(record_picker_width(RECORD_PICKER_MAX), RECORD_PICKER_MAX);
        assert_eq!(record_picker_width(180.7), 180.0);
        assert_eq!(record_picker_width(20.0), RECORD_PICKER_MIN);
    }

    fn line(pc: usize, text: &str, dialog: Option<&str>, error: bool) -> ScriptLine {
        ScriptLine {
            pc,
            bytes: "4C E2 03 00".into(),
            text: text.into(),
            dialog: dialog.map(str::to_string),
            error,
            item: None,
            jumps: Vec::new(),
        }
    }

    #[test]
    fn a_line_reads_offset_bytes_op_and_its_dialog() {
        let l = line(0x0A, "Text len=12", Some("Hello|there"), false);
        let s = line_text(&l, &|_| None);
        assert!(s.starts_with("0x000A  4C E2 03 00"));
        assert!(s.contains("Text len=12"));
        assert!(s.ends_with("\"Hello|there\""));
    }

    #[test]
    fn a_named_item_follows_the_operands() {
        let mut l = line(0x29, "GiveItem item_id=119", None, false);
        l.item = Some(119);
        let named = line_text(&l, &|id| (id == 119).then(|| "Healing Leaf".to_string()));
        assert!(
            named.ends_with("GiveItem item_id=119 (Healing Leaf)"),
            "{named}"
        );
        let bare = line_text(&l, &|_| None);
        assert!(bare.ends_with("GiveItem item_id=119"), "{bare}");
    }

    #[test]
    fn a_jump_lands_on_its_instruction_or_the_one_before() {
        let lines = [
            line(5, "Nop", None, false),
            line(6, "JmpRel", None, false),
            line(9, "Nop", None, false),
        ];
        let it = || lines.iter().enumerate();
        assert_eq!(landing(it(), 9), Some(2));
        assert_eq!(landing(it(), 7), Some(1), "inside an operand");
        assert_eq!(landing(it(), 2), None, "before the first instruction");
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
        let t = script_text(std::slice::from_ref(&r), &|_| None);
        assert!(t.starts_with("; Scene entry (system script) - MAN partition 1, record 0"));
        assert_eq!(t.lines().count(), 4, "head, two lines, blank: {t}");
        assert_eq!(r.errors(), 1);
    }
}
