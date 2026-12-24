//! The *Map* tab: the whole place an entry belongs to, put together and seen
//! from above (`crate::place`).

use std::sync::Arc;
use std::sync::mpsc::Receiver;

use eframe::egui::{self, RichText};

use super::App;
use super::viewport::Viewport;
use crate::analyze::Analysis;
use crate::place::{self, Place};

enum Slot {
    Building(Receiver<Result<Place, String>>),
    Ready(Box<Place>),
    Failed(String),
}

/// The place last looked at, kept while its block's entries are walked.
pub(super) struct MapView {
    block: String,
    slot: Slot,
    view: Viewport,
}

impl App {
    /// The place is still being put together (a scripted capture waits).
    pub(super) fn map_building(&self) -> bool {
        self.map
            .as_ref()
            .is_some_and(|m| matches!(m.slot, Slot::Building(_)))
    }

    pub(super) fn map_tab(&mut self, ui: &mut egui::Ui, lib: &Arc<crate::Library>, a: &Analysis) {
        let Some(block) = lib.retail_block(a.index).map(str::to_string) else {
            return;
        };
        let title = crate::place_name(&block).unwrap_or(&block);
        if self.map.as_ref().is_none_or(|m| m.block != block) {
            let (tx, rx) = std::sync::mpsc::channel();
            let (lib, name) = (Arc::clone(lib), block.clone());
            std::thread::spawn(move || {
                let _ = tx.send(place::build(&lib.index, &name).map_err(|e| format!("{e:#}")));
            });
            self.map = Some(MapView {
                block: block.clone(),
                slot: Slot::Building(rx),
                view: Viewport::over_place(),
            });
        }
        let key = self.take_export_key();
        let Some(m) = &mut self.map else { return };
        if let Slot::Building(rx) = &m.slot {
            match rx.try_recv() {
                Ok(Ok(p)) => m.slot = Slot::Ready(Box::new(p)),
                Ok(Err(e)) => m.slot = Slot::Failed(e),
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    m.slot = Slot::Failed("the map could not be put together".into());
                }
            }
        }
        let mut export = false;
        match &m.slot {
            Slot::Building(_) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.add(egui::Label::new(format!("Putting {title} together...")).truncate());
                });
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
            }
            Slot::Failed(e) => {
                ui.label(format!("{title} has no map to show."));
                ui.label(RichText::new(e).weak());
            }
            Slot::Ready(p) => {
                ui.horizontal_wrapped(|ui| {
                    m.view.controls(
                        ui,
                        "texel x colour / 128, from the textures the game loads for this place",
                    );
                    export = ui
                        .button("Export .glb...")
                        .on_hover_text(
                            "Save the whole place, textured, as glTF binary (Ctrl+E). A walk \
                             tile comes out two metres wide.",
                        )
                        .clicked()
                        || key;
                });
                let caption = format!(
                    "{title}: {} pieces, {} triangles",
                    p.pieces,
                    p.model.triangles()
                );
                m.view.show(ui, &p.model, &p.vram, &caption);
            }
        }
        if export {
            let name = format!("{block}_map.glb");
            if let Some(out) = self.export_target(&name, "glb") {
                let lib = Arc::clone(lib);
                self.start_export(
                    name,
                    out.parent().map(std::path::Path::to_path_buf),
                    move || {
                        crate::export::bytes(&place::glb(&lib.index, &block)?, &out)?;
                        Ok(format!("glTF written to {}", out.display()))
                    },
                );
            }
        }
    }
}
