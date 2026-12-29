//! The "Characters & monsters" mode: the four party members assembled from
//! their player files with an equipment picker, the monster archive by name,
//! the people of every place with what they say, and their animation clips.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;

use anyhow::Context as _;
use eframe::egui::{self, RichText};
use legaia_engine_scene::npc_dialog::{OutlineKind, OutlineLine};

use super::App;
use super::viewport::Viewport;
use crate::actors::{self, Actor, CharacterCatalog, MonsterRow};
use crate::people::{self, Cast, Person, Place};
use crate::raster::Shading;

/// What is on the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pick {
    Character(usize),
    Monster(u16),
    /// Someone in a place: its scene label and the record that places them.
    Person(&'static str, u16),
}

/// The list under the party.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum List {
    #[default]
    Monsters,
    People,
}

/// The chosen place's people, read off the UI thread.
enum CastSlot {
    Reading(&'static str, Receiver<Result<Cast, String>>),
    Ready(Arc<Cast>),
    Failed(&'static str, String),
}

impl CastSlot {
    fn place(&self) -> &'static str {
        match self {
            CastSlot::Reading(p, _) | CastSlot::Failed(p, _) => p,
            CastSlot::Ready(c) => c.place,
        }
    }
}

/// The place the People list opens on.
const FIRST_PLACE: &str = "town01";

impl Pick {
    /// The form the settings file and `LEGAIA_EXPLORER_ACTOR` use.
    pub(crate) fn key(self) -> String {
        match self {
            Pick::Character(c) => format!("char:{c}"),
            Pick::Monster(id) => format!("monster:{id}"),
            Pick::Person(place, slot) => format!("person:{place}:{slot}"),
        }
    }

    /// The inverse of [`Self::key`].
    pub(crate) fn parse(s: &str) -> Option<Self> {
        match s.split_once(':')? {
            ("monster", id) => id.trim().parse().ok().map(Pick::Monster),
            ("char", slot) => slot.trim().parse().ok().map(Pick::Character),
            ("person", who) => {
                let (place, slot) = who.split_once(':')?;
                Some(Pick::Person(
                    people::place(place)?,
                    slot.trim().parse().ok()?,
                ))
            }
            _ => None,
        }
    }
}

pub(crate) struct ActorView {
    pick: Pick,
    equipped: [u8; 5],
    actor: Result<Actor, String>,
    /// What a person of a place says, kept while another place is browsed.
    person: Option<Person>,
    clip: usize,
    frame: usize,
    playing: bool,
    since: Instant,
    view: Viewport,
}

#[derive(Default)]
pub(crate) struct ActorsState {
    catalogs: Option<Result<Vec<CharacterCatalog>, String>>,
    monsters: Option<Result<Vec<MonsterRow>, String>>,
    filter: String,
    /// The list shown under the party; a pick from elsewhere chooses it.
    list: Option<List>,
    places: Option<Vec<Place>>,
    cast: Option<CastSlot>,
    people_filter: String,
    /// Chosen equipment per party member.
    equipment: [[u8; 5]; 4],
    pub(crate) pick: Option<Pick>,
    /// The pick the list last scrolled to or took a click for.
    in_list: Option<Pick>,
    view: Option<ActorView>,
    /// Scripted `@clip:frame` to apply once (automation).
    pending_pose: Option<(usize, usize)>,
    auto_done: bool,
}

impl ActorsState {
    /// Another disc opened: its party and monsters are read afresh.
    pub(crate) fn forget_disc(&mut self) {
        self.catalogs = None;
        self.monsters = None;
        self.places = None;
        self.cast = None;
        self.view = None;
        self.equipment = Default::default();
    }

    /// The people list is being read (a scripted capture waits).
    pub(crate) fn reading(&self) -> bool {
        matches!(self.cast, Some(CastSlot::Reading(..)))
    }

    /// The list on screen: the pick's, until the reader switches.
    fn shown_list(&self) -> List {
        self.list.unwrap_or(match self.pick {
            Some(Pick::Person(..)) => List::People,
            _ => List::Monsters,
        })
    }

    /// Start reading the people of `place`, unless they are the ones held.
    fn open_place(&mut self, lib: &Arc<crate::Library>, place: &'static str) {
        if self.cast.as_ref().is_some_and(|c| c.place() == place) {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let lib = Arc::clone(lib);
        std::thread::spawn(move || {
            let _ = tx.send(people::cast(&lib, place).map_err(|e| format!("{e:#}")));
        });
        self.cast = Some(CastSlot::Reading(place, rx));
    }

    fn poll_cast(&mut self, ctx: &egui::Context) {
        let Some(CastSlot::Reading(place, rx)) = &self.cast else {
            return;
        };
        let place = *place;
        self.cast = Some(match rx.try_recv() {
            Ok(Ok(c)) => CastSlot::Ready(Arc::new(c)),
            Ok(Err(e)) => CastSlot::Failed(place, e),
            Err(TryRecvError::Disconnected) => {
                CastSlot::Failed(place, "the place could not be read".into())
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
        });
    }

    /// The people of `place`, once they are read.
    fn cast_of(&self, place: &str) -> Option<Result<&Arc<Cast>, &str>> {
        match self.cast.as_ref().filter(|c| c.place() == place)? {
            CastSlot::Ready(c) => Some(Ok(c)),
            CastSlot::Failed(_, e) => Some(Err(e)),
            CastSlot::Reading(..) => None,
        }
    }

    /// Open `pick`, its own list beside it.
    pub(crate) fn go_to(&mut self, pick: Option<Pick>) {
        self.pick = pick;
        self.list = None;
    }

    /// The monster list narrowed to `query`.
    pub(crate) fn search_monsters(&mut self, query: &str) {
        self.list = Some(List::Monsters);
        self.filter = query.to_string();
    }

    /// Show the people of `place` in the list.
    pub(crate) fn show_people(&mut self, lib: &Arc<crate::Library>, place: &'static str) {
        self.list = Some(List::People);
        self.people_filter.clear();
        self.open_place(lib, place);
    }

    /// The places of `lib` with people in them whose name or scene label
    /// holds `query`.
    pub(crate) fn places_named(&mut self, lib: &crate::Library, query: &str) -> Vec<Place> {
        let q = query.to_lowercase();
        self.places
            .get_or_insert_with(|| people::places(lib))
            .iter()
            .filter(|p| p.name.to_lowercase().contains(&q) || p.id.contains(&q))
            .copied()
            .collect()
    }

    /// The party members and monsters of `lib` whose name holds `query`.
    pub(crate) fn named(&mut self, lib: &crate::Library, query: &str) -> Vec<(String, Pick)> {
        let q = query.to_lowercase();
        let hit = |name: &str| name.to_lowercase().contains(&q);
        let catalogs = self
            .catalogs
            .get_or_insert_with(|| actors::character_catalogs(lib).map_err(|e| format!("{e:#}")));
        let party = catalogs.iter().flatten().filter(|c| hit(c.name));
        let mut out: Vec<(String, Pick)> = party
            .map(|c| (c.name.to_string(), Pick::Character(c.cslot)))
            .collect();
        let monsters = self
            .monsters
            .get_or_insert_with(|| actors::monster_rows(lib).map_err(|e| format!("{e:#}")));
        out.extend(
            monsters
                .iter()
                .flatten()
                .filter(|r| hit(&r.name))
                .map(|r| (r.name.clone(), Pick::Monster(r.id))),
        );
        out
    }
}

impl App {
    fn actors_auto(&mut self) {
        if self.actors.auto_done {
            return;
        }
        let Some(spec) = self.auto.actor.clone() else {
            self.actors.auto_done = true;
            return;
        };
        self.actors.auto_done = true;
        let (who, pose) = match spec.split_once('@') {
            Some((w, p)) => (w, Some(p)),
            None => (spec.as_str(), None),
        };
        self.actors.pick = Pick::parse(who);
        self.actors.pending_pose = pose.and_then(|p| {
            let (c, f) = p.split_once(':')?;
            Some((c.trim().parse().ok()?, f.trim().parse().ok()?))
        });
    }

    pub(super) fn actors_mode(&mut self, ui: &mut egui::Ui) {
        let Some(lib) = self.explorer.library.clone() else {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.label("Open a disc image first.");
            });
            return;
        };
        self.actors_auto();
        let side_max = super::side_panel_max(ui, 260.0);
        let side_panel = self.left_panel("actors", 330.0, 260.0, side_max);
        let st = &mut self.actors;
        if st.catalogs.is_none() {
            st.catalogs = Some(actors::character_catalogs(&lib).map_err(|e| format!("{e:#}")));
        }
        if st.monsters.is_none() {
            st.monsters = Some(actors::monster_rows(&lib).map_err(|e| format!("{e:#}")));
        }

        let list = st.shown_list();
        if let Some(Pick::Person(place, _)) = st.pick
            && st.view.as_ref().is_none_or(|v| Some(v.pick) != st.pick)
        {
            st.open_place(&lib, place);
        } else if list == List::People && st.cast.is_none() {
            let places = st.places.get_or_insert_with(|| people::places(&lib));
            let first = places
                .iter()
                .find(|p| p.id == FIRST_PLACE)
                .or(places.first())
                .map(|p| p.id);
            if let Some(first) = first {
                st.open_place(&lib, first);
            }
        }
        st.poll_cast(ui.ctx());
        let cast = match &st.cast {
            Some(CastSlot::Ready(c)) => Some(Arc::clone(c)),
            _ => None,
        };
        let people_q = st.people_filter.trim().to_lowercase();
        let in_cast = |list: List| {
            let cast = cast.as_ref().filter(|_| list == List::People);
            cast.into_iter().flat_map(|c| {
                c.people
                    .iter()
                    .filter(|p| p.mentions(&people_q))
                    .map(|p| (p, Pick::Person(c.place, p.slot)))
            })
        };

        // Up / Down walk the party, then the list the filter shows.
        let f = st.filter.to_ascii_lowercase();
        let shown = |r: &&actors::MonsterRow| {
            f.is_empty()
                || r.name.to_ascii_lowercase().contains(&f)
                || r.badge.is_some_and(|b| b.eq_ignore_ascii_case(&f))
                || r.id.to_string() == f
                || r.facts.mentions(&f)
        };
        let order: Vec<Pick> = match (&st.catalogs, &st.monsters) {
            (Some(Ok(cats)), Some(Ok(rows))) => cats
                .iter()
                .map(|c| Pick::Character(c.cslot))
                .chain(
                    rows.iter()
                        .filter(|r| list == List::Monsters && shown(r))
                        .map(|r| Pick::Monster(r.id)),
                )
                .chain(in_cast(list).map(|(_, p)| p))
                .collect(),
            _ => Vec::new(),
        };
        let cur = order.iter().position(|p| st.pick == Some(*p));
        // The search narrows the list alone: Down out of it passes over
        // the party above them to the first match.
        let first_match = super::search_keys(ui, "actors")
            .then(|| order.iter().position(|p| !matches!(p, Pick::Character(_))))
            .flatten();
        let walked = (!ui.egui_wants_keyboard_input() && !order.is_empty())
            .then(|| first_match.or_else(|| super::list_step(ui, cur, order.len() - 1)))
            .flatten()
            .map(|i| order[i]);
        if let Some(p) = walked {
            st.pick = Some(p);
        }
        // A pick that came from elsewhere (the last session's, a search in
        // Browse) is put in view once; one clicked in the list already is.
        let reveal = st.pick.filter(|_| st.in_list != st.pick);
        let panel = side_panel.show(ui, |ui| {
            ui.heading("Party");
            if let Some(Ok(cats)) = &st.catalogs {
                for c in cats {
                    let sel = st.pick == Some(Pick::Character(c.cslot));
                    if ui.selectable_label(sel, c.name).clicked() {
                        st.pick = Some(Pick::Character(c.cslot));
                    }
                }
            } else if let Some(Err(e)) = &st.catalogs {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            ui.separator();
            ui.horizontal(|ui| {
                for (l, name) in [(List::Monsters, "Monsters"), (List::People, "People")] {
                    let text = RichText::new(name).heading();
                    if ui.selectable_label(list == l, text).clicked() {
                        st.list = Some(l);
                    }
                }
            });
            if list == List::People {
                let places = st.places.get_or_insert_with(|| people::places(&lib));
                let here = st.cast.as_ref().map(CastSlot::place);
                let name = |id: &str| places.iter().find(|p| p.id == id).map_or("", |p| p.name);
                let mut go = None;
                egui::ComboBox::from_id_salt("people_place")
                    .selected_text(here.map_or("Pick a place", name))
                    .width(ui.available_width())
                    .height(420.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for p in places.iter() {
                            let row = ui.selectable_label(here == Some(p.id), p.name);
                            if row.on_hover_text(p.id).clicked() {
                                go = Some(p.id);
                            }
                        }
                    });
                if let Some(id) = go {
                    st.open_place(&lib, id);
                }
                let field = ui.add(
                    egui::TextEdit::singleline(&mut st.people_filter)
                        .id(super::search_id("actors"))
                        .hint_text("words they say"),
                );
                super::clear_on_escape(ui, &field, &mut st.people_filter);
                match &st.cast {
                    Some(CastSlot::Failed(_, e)) => {
                        ui.label("Nobody to show here.");
                        ui.label(RichText::new(e).weak());
                    }
                    Some(CastSlot::Reading(..)) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Reading the place...");
                        });
                    }
                    Some(CastSlot::Ready(c)) if c.people.is_empty() => {
                        ui.label("This place has no people of its own.");
                    }
                    _ => {}
                }
                egui::ScrollArea::vertical()
                    .id_salt("people")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                        for (p, pick) in in_cast(list) {
                            let row = ui.selectable_label(st.pick == Some(pick), &p.label);
                            if row.clicked() {
                                st.pick = Some(pick);
                            }
                            if walked == Some(pick) {
                                row.scroll_to_me(None);
                            } else if reveal == Some(pick) {
                                row.scroll_to_me(Some(egui::Align::Center));
                            }
                        }
                    });
                return;
            }
            let field = ui.add(
                egui::TextEdit::singleline(&mut st.filter)
                    .id(super::search_id("actors"))
                    .hint_text("name, id, item or magic"),
            );
            super::clear_on_escape(ui, &field, &mut st.filter);
            match &st.monsters {
                Some(Ok(rows)) => {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                            for r in rows.iter().filter(shown) {
                                let sel = st.pick == Some(Pick::Monster(r.id));
                                let text = format!(
                                    "{:3}  {:<16} HP {:<5} {}",
                                    r.id,
                                    r.name,
                                    r.hp,
                                    r.badge.unwrap_or("")
                                );
                                let row = ui.selectable_label(sel, RichText::new(text).monospace());
                                if row.clicked() {
                                    st.pick = Some(Pick::Monster(r.id));
                                }
                                if walked == Some(Pick::Monster(r.id)) {
                                    row.scroll_to_me(None);
                                } else if reveal == Some(Pick::Monster(r.id)) {
                                    row.scroll_to_me(Some(egui::Align::Center));
                                }
                            }
                        });
                }
                Some(Err(e)) => {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                None => {}
            }
        });
        st.in_list = st.pick;
        self.note_left_panel(ui, "actors", panel.response.rect.width());
        // Ctrl+E is left for the status line when nothing is shown.
        let key = self.actors.view.is_some() && self.take_export_key();
        let st = &mut self.actors;

        // (Re)build the actor when the pick or the loadout changed.
        if let Some(pick) = st.pick {
            let equipped = match pick {
                Pick::Character(c) => st.equipment[c.min(3)],
                Pick::Monster(_) | Pick::Person(..) => [0; 5],
            };
            let stale = st
                .view
                .as_ref()
                .is_none_or(|v| v.pick != pick || v.equipped != equipped);
            let built = stale
                .then(|| match pick {
                    Pick::Character(c) => Some(actors::character(&lib, c, equipped)),
                    Pick::Monster(id) => Some(actors::monster(&lib, id)),
                    // Nothing yet while their place is being read.
                    Pick::Person(place, slot) => Some(match st.cast_of(place)? {
                        Ok(c) => c
                            .person(slot)
                            .context("nobody stands there on this disc")
                            .and_then(|p| c.actor(p)),
                        Err(e) => Err(anyhow::anyhow!("{e}")),
                    }),
                })
                .flatten();
            if let Some(actor) = built {
                let actor = actor.map_err(|e| format!("{e:#}"));
                let person = match pick {
                    Pick::Person(place, slot) => st
                        .cast_of(place)
                        .and_then(Result::ok)
                        .and_then(|c| c.person(slot).cloned()),
                    _ => None,
                };
                let (clip, frame) = st.pending_pose.take().unwrap_or((0, 0));
                let mut v = ActorView {
                    pick,
                    equipped,
                    actor,
                    person,
                    clip,
                    frame,
                    playing: st.view.as_ref().is_some_and(|v| v.playing),
                    since: Instant::now(),
                    view: match pick {
                        Pick::Person(..) => Viewport::of_person(),
                        _ => Viewport::new(Shading::Textured),
                    },
                };
                if let Ok(a) = &mut v.actor {
                    a.pose(clip, frame);
                }
                st.view = Some(v);
            }
        }

        let mut export: Option<Pick> = None;
        egui::CentralPanel::default().show(ui, |ui| {
            let Some(v) = &mut st.view else {
                ui.label("Pick a party member, a monster or one of a place's people on the left.");
                ui.label(
                    RichText::new(
                        "The party can wear any equipment you pick. Every battle animation plays or steps \
                         frame by frame, and Export saves the model as a .glb.",
                    )
                    .weak(),
                );
                return;
            };
            let a = match &mut v.actor {
                Ok(a) => a,
                Err(e) => {
                    ui.colored_label(ui.visuals().error_fg_color, e.as_str());
                    return;
                }
            };
            // What they say stands under the model, the reader's height.
            let person = v.person.as_ref();
            if let Some(p) = person
                && !p.talk.is_empty()
            {
                let max = (ui.available_height() * 0.6).max(80.0);
                egui::Panel::bottom("person_talk")
                    .resizable(true)
                    .default_size(max * 0.6)
                    .min_size(60.0)
                    .max_size(max)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt(v.pick.key())
                            .auto_shrink([false, false])
                            .show(ui, |ui| talk_lines(ui, &p.talk));
                    });
            }
            // The name, then the view's tools on one row. A wrapping row put
            // Export on a line of its own under a longer name ("Gold Bison")
            // at the minimum window; when the name and the tools do not fit
            // side by side, the name takes the row above them instead. The
            // tools' width is only known once they are placed, so it is the
            // last frame's.
            let tools_id = ui.id().with("actor_tools_width");
            let tools_w: Option<f32> = ui.data(|d| d.get_temp(tools_id));
            let name_w = ui
                .painter()
                .layout_no_wrap(
                    a.label.clone(),
                    egui::TextStyle::Heading.resolve(ui.style()),
                    egui::Color32::WHITE,
                )
                .size()
                .x;
            // The separator: its own 6 points and a gap each side.
            let gap = 6.0 + 2.0 * ui.spacing().item_spacing.x;
            let inline = name_fits_beside_tools(name_w, gap, tools_w, ui.available_width());
            if !inline {
                let name = RichText::new(&a.label).heading();
                ui.add(egui::Label::new(name).truncate());
            }
            ui.horizontal(|ui| {
                if inline {
                    ui.heading(&a.label);
                    ui.separator();
                }
                let tools = ui.horizontal(|ui| {
                    v.view.controls(
                        ui,
                        match v.pick {
                            Pick::Person(..) => {
                                "texel x colour / 128, from the textures the game loads for this place"
                            }
                            _ => "texel x colour / 128 from the actor's own battle VRAM band",
                        },
                    );
                    if ui
                        .button("Export .glb...")
                        .on_hover_text("Save this model with its animation clips as glTF binary (Ctrl+E)")
                        .clicked()
                        || key
                    {
                        export = Some(v.pick);
                    }
                });
                let w = tools.response.rect.width();
                if tools_w != Some(w) {
                    ui.data_mut(|d| d.insert_temp(tools_id, w));
                    ui.ctx().request_repaint();
                }
            });
            if let (Pick::Character(c), Some(Ok(cats))) = (v.pick, &st.catalogs)
                && let Some(cat) = cats.get(c)
            {
                // The pickers are flowed into rows by their measured width:
                // a combo box's size is only known once it is placed, so a
                // wrapping layout lets the last one run off the window.
                let font = egui::TextStyle::Button.resolve(ui.style());
                let extra = ui.spacing().button_padding.x * 2.0
                    + ui.spacing().icon_width
                    + ui.spacing().icon_spacing
                    + ui.spacing().item_spacing.x
                    + 8.0;
                let texts: Vec<String> = cat
                    .sections
                    .iter()
                    .enumerate()
                    .map(|(s, (label, ids))| {
                        let cur = st.equipment[c][s];
                        let name = ids
                            .iter()
                            .find(|(id, _)| *id == cur)
                            .map(|(_, n)| n.as_str())
                            .unwrap_or("?");
                        format!("{}: {name}", short_section(label))
                    })
                    .collect();
                let widths: Vec<f32> = texts
                    .iter()
                    .map(|t| {
                        ui.painter()
                            .layout_no_wrap(t.clone(), font.clone(), egui::Color32::WHITE)
                            .size()
                            .x
                            + extra
                    })
                    .collect();
                let rows = flow_rows(&widths, ui.available_width());
                let changed = st.equipment[c]
                    .iter()
                    .take(cat.sections.len())
                    .filter(|&&id| id != 0)
                    .count();
                let mut pickers = |ui: &mut egui::Ui| {
                    // Flowed again in this `Ui`: under the header it is
                    // indented, so narrower.
                    for row in flow_rows(&widths, ui.available_width()) {
                        ui.horizontal(|ui| {
                            for s in row {
                                let ids = &cat.sections[s].1;
                                egui::ComboBox::from_id_salt(("equip", c, s))
                                    .selected_text(texts[s].clone())
                                    .show_ui(ui, |ui| {
                                        for (id, n) in ids {
                                            ui.selectable_value(&mut st.equipment[c][s], *id, n);
                                        }
                                    });
                            }
                        });
                    }
                };
                if rows.len() <= 1 {
                    pickers(ui);
                } else {
                    // Pickers that need two rows or more fold under one
                    // header, closed by default, so a narrow window keeps
                    // its height for the model view; the header says how
                    // much of the loadout is not the default.
                    egui::CollapsingHeader::new(equipment_header(changed))
                        .id_salt(("equip_fold", c))
                        .show(ui, pickers);
                }
            }
            if let (Pick::Monster(id), Some(Ok(rows))) = (v.pick, &st.monsters)
                && let Some(r) = rows.iter().find(|r| r.id == id)
            {
                let f = &r.facts;
                ui.add(egui::Label::new(format!("HP {}   {}", r.hp, f.stat_line())).wrap())
                    .on_hover_text(match f.scripted {
                        Some(true) => {
                            "As fought in a boss fight, one the game does not let you run from: \
                             the battle raises ATK, UDF, LDF and INT over the disc's values."
                        }
                        Some(false) => {
                            "As fought in a random encounter: the battle raises UDF, LDF and INT \
                             over the disc's values."
                        }
                        None => "The values on this disc, which this version fights with.",
                    });
                ui.add(egui::Label::new(RichText::new(f.reward_line()).weak()).wrap())
                    .on_hover_text(
                        "The steal is the Evil God Icon's. Exp is before the battle shares it \
                         over the party.",
                    );
            }
            if let Some(p) = person {
                ui.add(egui::Label::new(RichText::new(&p.about).weak()).wrap());
            }
            if !a.clips.is_empty() {
                v.clip = v.clip.min(a.clips.len() - 1);
                let mut changed = false;
                ui.horizontal_wrapped(|ui| {
                    let before = v.clip;
                    // An art's label names its whole command string; uncut it
                    // pushes Play and the frame slider off a small window.
                    let cap = (ui.max_rect().width() * 0.4).clamp(100.0, 360.0);
                    // (A truncating combo box fills the width it is given, and
                    // a wrapping row gives it the whole row.)
                    let clip = &mut v.clip;
                    ui.scope(|ui| {
                        ui.set_max_width(cap);
                        egui::ComboBox::from_id_salt("clip")
                            .selected_text(a.clips[*clip].label.clone())
                            .truncate()
                            .show_ui(ui, |ui| {
                                for (i, c) in a.clips.iter().enumerate() {
                                    ui.selectable_value(
                                        clip,
                                        i,
                                        format!("{} ({} frames)", c.label, c.frames.len()),
                                    );
                                }
                            })
                            .response
                            .on_hover_text(a.clips[*clip].label.as_str());
                    });
                    if v.clip != before {
                        v.frame = 0;
                        v.since = Instant::now();
                        changed = true;
                    }
                    let n = a.clips[v.clip].frames.len();
                    let key = super::transport_key(ui);
                    let label = if v.playing { "Pause" } else { "Play" };
                    if ui.button(label).on_hover_text("Space").clicked()
                        || key == Some(super::Transport::PlayPause)
                    {
                        v.playing = !v.playing;
                        // Play resumes at the frame on screen: the clock is
                        // set back by the frames already shown.
                        let fps = a.clips[v.clip].fps.max(f32::EPSILON);
                        v.since = Instant::now()
                            .checked_sub(std::time::Duration::from_secs_f32(v.frame as f32 / fps))
                            .unwrap_or_else(Instant::now);
                    }
                    if let Some(step @ (super::Transport::Back | super::Transport::Forward)) = key
                        && n > 0
                    {
                        v.playing = false;
                        v.frame = if step == super::Transport::Back {
                            (v.frame + n - 1) % n
                        } else {
                            (v.frame + 1) % n
                        };
                        changed = true;
                    }
                    // egui's 100-point default left a long clip's frames a
                    // pixel apart; the slider takes the row's spare width,
                    // less its value box and label.
                    // (`available_width` in a wrapping row is the whole
                    // row's, not what is left of it.)
                    let left = ui.max_rect().right() - ui.cursor().left();
                    ui.spacing_mut().slider_width = (left - 130.0).clamp(80.0, 480.0);
                    if ui
                        .add(egui::Slider::new(&mut v.frame, 0..=n.saturating_sub(1)).text("frame"))
                        .on_hover_text(format!(
                            "{n} keyframes, played at {:.1} per second",
                            a.clips[v.clip].fps
                        ))
                        .changed()
                    {
                        v.playing = false;
                        changed = true;
                    }
                });
                if v.playing {
                    let c = &a.clips[v.clip];
                    let f = (v.since.elapsed().as_secs_f32() * c.fps) as usize % c.frames.len().max(1);
                    if f != v.frame {
                        v.frame = f;
                        changed = true;
                    }
                    ui.ctx().request_repaint();
                }
                if changed {
                    a.pose(v.clip, v.frame);
                    v.view.version += 1;
                }
            }
            for n in &a.notes {
                ui.label(RichText::new(n).weak());
            }
            let caption = format!("{} triangles, {} clips", a.model.triangles(), a.clips.len());
            v.view.show(ui, &a.model, &a.vram, &caption);
        });

        if let Some(pick) = export {
            let name = match pick {
                Pick::Character(c) => format!("{}.glb", crate::actors::character_label(c)),
                Pick::Monster(id) => format!("monster_{id:03}.glb"),
                Pick::Person(place, slot) => format!("npc_{place}_{slot:02}.glb"),
            };
            let equipped = match pick {
                Pick::Character(c) => Some(self.actors.equipment[c.min(3)]),
                Pick::Monster(_) | Pick::Person(..) => None,
            };
            if let Some(out) = self.export_target(&name, "glb") {
                let lib = std::sync::Arc::clone(&lib);
                let folder = out.parent().map(std::path::Path::to_path_buf);
                self.start_export(name, folder, move || {
                    let glb = match (pick, equipped) {
                        (Pick::Character(c), Some(equipped)) => {
                            actors::character_glb(&lib, c, equipped)?
                        }
                        (Pick::Monster(id), _) => actors::monster_glb(&lib, id)?,
                        (Pick::Person(place, slot), _) => {
                            let c = match cast.filter(|c| c.place == place) {
                                Some(c) => c,
                                None => Arc::new(people::cast(&lib, place)?),
                            };
                            let who = c.person(slot).context("nobody stands there on this disc")?;
                            c.glb(who)?
                        }
                        (Pick::Character(_), None) => unreachable!("set with the pick"),
                    };
                    crate::export::bytes(&glb, &out)?;
                    Ok(format!("glTF written to {}", out.display()))
                });
            }
        }
    }
}

/// A conversation as indented lines: what is said brightest, the choices
/// and tests that lead to it in the links' colour, the rest weak.
fn talk_lines(ui: &mut egui::Ui, talk: &[OutlineLine]) {
    const INDENT: f32 = 14.0;
    for l in talk {
        ui.horizontal(|ui| {
            ui.add_space(l.depth as f32 * INDENT);
            let text = match l.kind {
                OutlineKind::Text => RichText::new(&l.text).strong(),
                OutlineKind::Arm => RichText::new(&l.text).color(ui.visuals().hyperlink_color),
                OutlineKind::Note => RichText::new(&l.text).weak().italics(),
            };
            ui.add(egui::Label::new(text).wrap());
        });
    }
}

/// Indices of `widths` grouped into rows that each fit `max` (a row always
/// takes at least one item, so an item wider than `max` gets a row alone).
fn flow_rows(widths: &[f32], max: f32) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut used = 0.0;
    for (i, w) in widths.iter().enumerate() {
        match rows.last_mut() {
            Some(row) if used + w <= max => {
                row.push(i);
                used += w;
            }
            _ => {
                rows.push(vec![i]);
                used = *w;
            }
        }
    }
    rows
}

/// Whether an actor's name fits on the tools' row: its width, the
/// separator's `gap`, and the tools' measured width within `avail`. Before
/// the tools are first measured the name goes inline.
fn name_fits_beside_tools(name_w: f32, gap: f32, tools_w: Option<f32>, avail: f32) -> bool {
    tools_w.is_none_or(|t| name_w + gap + t <= avail)
}

/// The folded equipment header: how many of the character's sections
/// carry something other than the default piece.
fn equipment_header(changed: usize) -> String {
    match changed {
        0 => "Equipment (all default)".to_string(),
        1 => "Equipment (1 piece changed)".to_string(),
        n => format!("Equipment ({n} pieces changed)"),
    }
}

/// A section picker's label without its index: `Section 2 (Weapon)` reads
/// `Weapon`, so the five pickers flow two or three to a row.
fn short_section(label: &str) -> &str {
    label
        .strip_prefix("Section ")
        .and_then(|rest| rest.split_once(" ("))
        .and_then(|(_, name)| name.strip_suffix(')'))
        .unwrap_or(label)
}

#[cfg(test)]
mod tests {
    use super::{Pick, flow_rows, name_fits_beside_tools};

    /// The pick the settings file reopens reads back as written, and a hand
    /// edit that means nothing opens on no one.
    #[test]
    fn a_long_name_takes_its_own_row() {
        // A short name fits beside the tools, a longer one in the same
        // panel goes above them, and a wide panel takes either inline.
        assert!(name_fits_beside_tools(0.0, 22.0, Some(345.0), 380.0));
        assert!(!name_fits_beside_tools(88.0, 22.0, Some(345.0), 380.0));
        assert!(name_fits_beside_tools(88.0, 22.0, Some(345.0), 700.0));
        assert!(
            name_fits_beside_tools(500.0, 22.0, None, 380.0),
            "unmeasured: inline"
        );
    }

    #[test]
    fn a_pick_round_trips_its_settings_form() {
        let person = Pick::Person(crate::people::place("town01").unwrap(), 7);
        for p in [Pick::Character(2), Pick::Monster(10), person] {
            assert_eq!(Pick::parse(&p.key()), Some(p));
        }
        for bad in [
            "",
            "monster",
            "monster:x",
            "npc:1",
            "person:town01",
            "person:nowhere:3",
        ] {
            assert_eq!(Pick::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn pickers_flow_into_rows_that_fit() {
        assert_eq!(
            flow_rows(&[300.0, 300.0, 300.0], 700.0),
            vec![vec![0, 1], vec![2]]
        );
        assert_eq!(flow_rows(&[900.0, 100.0], 700.0), vec![vec![0], vec![1]]);
        assert!(flow_rows(&[], 700.0).is_empty());
    }

    #[test]
    fn section_labels_drop_their_index() {
        assert_eq!(super::short_section("Section 2 (Weapon)"), "Weapon");
        assert_eq!(super::short_section("Section 3 (Ra-Seru)"), "Ra-Seru");
        assert_eq!(super::short_section("Body"), "Body");
    }

    #[test]
    fn folded_equipment_header_counts_the_changed_pieces() {
        assert_eq!(super::equipment_header(0), "Equipment (all default)");
        assert_eq!(super::equipment_header(1), "Equipment (1 piece changed)");
        assert_eq!(super::equipment_header(3), "Equipment (3 pieces changed)");
    }
}
