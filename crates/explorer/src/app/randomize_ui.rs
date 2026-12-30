//! The *Randomize* view: a seed, a preset, what each part of the game does,
//! and a bar at the bottom that makes the patch and then plays it.

use super::*;
use crate::randomize::{
    self, Choices, Job, MAX_START_ITEMS, MAX_START_LEVEL, Made, Mix, Preset, Scope,
};

/// The narrowest view that lays the choices out in two columns.
const TWO_COLUMNS_W: f32 = 900.0;

pub(super) struct RandomizeState {
    seed: String,
    job: Option<Job>,
    /// The made patch, for the bar's *Play it*.
    ready: Option<PathBuf>,
    patcher: Option<PathBuf>,
    /// *Paste a friend's seed* asked for the clipboard: a paste soon after is it.
    pasting: Option<std::time::Instant>,
}

impl RandomizeState {
    pub(super) fn new(engine: Option<&Path>) -> Self {
        Self {
            seed: randomize::new_seed(),
            job: None,
            ready: None,
            patcher: randomize::find_patcher(engine),
            pasting: None,
        }
    }

    pub(super) fn busy(&self) -> bool {
        self.job.is_some()
    }
}

/// One of a row of choices, drawn as a button whether or not it is the
/// picked one: a bare word gives no hint that it can be pressed.
fn choice(ui: &mut egui::Ui, on: bool, label: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add(egui::Button::new(label.into()).selected(on))
}

/// The width of the groups' first column, so their choices line up.
const LABEL_W: f32 = 120.0;

/// A part of the game with its three ways, one grid row.
fn mix_row(ui: &mut egui::Ui, label: &str, help: &str, value: &mut Mix) {
    ui.label(label).on_hover_text(help);
    ui.horizontal(|ui| {
        for m in Mix::ALL {
            if choice(ui, *value == m, m.name())
                .on_hover_text(help)
                .clicked()
            {
                *value = m;
            }
        }
    });
    ui.end_row();
}

fn group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.label(
        RichText::new(title)
            .strong()
            .color(crate::theme::accent(ui)),
    );
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(6.0)
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(8.0);
}

fn mixes(ui: &mut egui::Ui, id: &str, rows: &mut [(&str, &str, &mut Mix)]) {
    egui::Grid::new(id)
        .num_columns(2)
        .min_col_width(LABEL_W)
        .spacing([16.0, 6.0])
        .show(ui, |ui| {
            for (label, help, value) in rows {
                mix_row(ui, label, help, value);
            }
        });
}

fn items(ui: &mut egui::Ui, c: &mut Choices) {
    group(ui, "Items", |ui| {
        mixes(
            ui,
            "rnd_items",
            &mut [
                (
                    "Monster drops",
                    "What each monster leaves behind.",
                    &mut c.drops,
                ),
                (
                    "Treasure chests",
                    "What each chest holds. Key items stay where they are, so the game can \
                     always be finished.",
                    &mut c.chests,
                ),
                ("Town shops", "What each shop sells.", &mut c.shops),
                (
                    "Casino prizes",
                    "What the prize counter gives. Each prize keeps its price in coins.",
                    &mut c.casino,
                ),
                (
                    "Steals",
                    "What the Evil God Icon steals from each monster.",
                    &mut c.steals,
                ),
            ],
        );
        ui.checkbox(
            &mut c.unused_content,
            "Items and monsters cut from the game",
        )
        .on_hover_text(
            "Two items and two monsters that are on the disc but never appear. They need \
                 Random items or Random monsters.",
        );
    });
}

fn battles(ui: &mut egui::Ui, c: &mut Choices) {
    group(ui, "Monsters and battles", |ui| {
        mixes(
            ui,
            "rnd_battles",
            &mut [(
                "Random fights",
                "Which monsters you meet. A monster far too strong for a place comes alone.",
                &mut c.encounters,
            )],
        );
        ui.add_enabled_ui(c.encounters != Mix::Off, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Monsters come from");
                egui::ComboBox::from_id_salt("rnd_scope")
                    .selected_text(c.scope.name())
                    .show_ui(ui, |ui| {
                        for s in Scope::ALL {
                            ui.selectable_value(&mut c.scope, s, s.name());
                        }
                    });
            });
        });
        mixes(
            ui,
            "rnd_monsters",
            &mut [
                (
                    "Monster strength",
                    "HP, attack, defense and speed, dealt out again among the monsters.",
                    &mut c.monster_stats,
                ),
                (
                    "Special attacks",
                    "How hard each special attack hits.",
                    &mut c.move_power,
                ),
                (
                    "Elements",
                    "Which element is strong against which.",
                    &mut c.elements,
                ),
            ],
        );
    });
}

fn heroes(ui: &mut egui::Ui, c: &mut Choices) {
    group(ui, "Heroes", |ui| {
        mixes(
            ui,
            "rnd_heroes",
            &mut [
                (
                    "Tactical Arts",
                    "The commands of each Art. The game's own list shows the new ones.",
                    &mut c.arts,
                ),
                ("Magic costs", "The MP each spell takes.", &mut c.spell_cost),
                (
                    "Equipment stats",
                    "What each piece adds to attack, defense and speed.",
                    &mut c.equip_bonus,
                ),
            ],
        );
        ui.checkbox(&mut c.weapon_specialty, "Each hero's best kind of weapon")
            .on_hover_text("The three heroes trade the kinds of weapon they are good with.");
        ui.checkbox(&mut c.seru_trade, "Trade Seru with shops")
            .on_hover_text("Shops offer to swap a Seru you have for another one.");
    });
}

fn world(ui: &mut egui::Ui, c: &mut Choices) {
    group(ui, "World", |ui| {
        mixes(
            ui,
            "rnd_world",
            &mut [(
                "Doors and exits",
                "Where each way out of a place leads. Going back takes you where you came from.",
                &mut c.doors,
            )],
        );
        ui.checkbox(&mut c.house_doors, "House doors (experimental)")
            .on_hover_text(
                "Shuffles the doors inside a town. Some people may stand in odd places.",
            );
    });
}

/// What the patch adds to the game's own code, which this port does not run:
/// told apart, so nobody turns one on and looks for it in the port.
fn console_only(ui: &mut egui::Ui, c: &mut Choices) {
    group(ui, "On an emulator or a PlayStation only", |ui| {
        ui.label(
            RichText::new(
                "This port does not run these. Its own Game options have Bonus equipment drops, \
                 Run-away EXP and the bug fixes.",
            )
            .weak(),
        );
        ui.checkbox(&mut c.equipment_drops, "Extra equipment from battles")
            .on_hover_text("A small chance of one more weapon, armor or accessory after a fight.");
        ui.checkbox(&mut c.flee_exp, "Experience for running away")
            .on_hover_text("Getting away from a fight still gives part of its experience.");
        ui.checkbox(&mut c.enemy_ally, "A monster may join your side")
            .on_hover_text("At times one monster of a fight attacks the others.");
        ui.checkbox(&mut c.delilas_challenge, "Delilas Challenge")
            .on_hover_text(
                "A new contest in the Muscle Dome against the Delilas family, with new items.",
            );
        ui.checkbox(&mut c.fixes, "Fix bugs that can stop a game")
            .on_hover_text("Four bugs of the original game that can freeze or block it.");
    });
}

fn start(ui: &mut egui::Ui, c: &mut Choices) {
    group(ui, "New game", |ui| {
        egui::Grid::new("rnd_start")
            .num_columns(2)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                ui.label("Starting level");
                let mut level = c.start_level.max(1);
                ui.add(egui::Slider::new(&mut level, 1..=MAX_START_LEVEL));
                c.start_level = if level == 1 { 0 } else { level };
                ui.end_row();
                ui.label("Random starting items")
                    .on_hover_text("They take the place of the five Healing Leaves.");
                ui.add(egui::Slider::new(&mut c.start_items, 0..=MAX_START_ITEMS));
                ui.end_row();
            });
        ui.checkbox(&mut c.travel_kit, "Travel kit").on_hover_text(
            "10 Door of Wind, 10 Incense, a Speed Chain, a Chicken Heart and a Good Luck Bell.",
        );
    });
}

impl App {
    /// Why no randomized game can be made now.
    fn randomize_blocked(&self) -> Option<String> {
        if self.randomizer.patcher.is_none() {
            return Some(format!(
                "The randomizer (legaia-patcher) was not found. It ships in the {} folder; keep \
                 that folder beside Legaia Explorer.",
                legaia_app_theme::release_layout::TOOLS_DIR
            ));
        }
        randomize::randomizable_disc(
            self.explorer.library.as_deref(),
            randomize::patched_dir().as_deref(),
        )
        .err()
    }

    pub(super) fn randomize_mode(&mut self, ui: &mut egui::Ui) {
        let mut c = self
            .explorer
            .settings
            .randomize
            .clone()
            .unwrap_or_else(|| Preset::Balanced.choices());
        let before = c.clone();
        let running = self.randomizer.busy();
        // Under the choices, so it stays in sight however far they scroll.
        egui::Panel::bottom("randomize_bar").show(ui, |ui| {
            ui.add_space(4.0);
            self.randomize_bar(ui, &c);
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_enabled_ui(!running, |ui| self.randomize_choices(ui, &mut c));
                });
        });
        if c != before {
            // What was made is no longer what the choices say.
            self.randomizer.ready = None;
        }
        self.explorer.settings.randomize = Some(c);
    }

    fn randomize_choices(&mut self, ui: &mut egui::Ui, c: &mut Choices) {
        ui.heading("Make a randomized game");
        ui.label(
            "Pick a preset, change what you like, and make the game. The same seed and choices \
             always give the same game, so a friend can play yours. Your disc is never changed.",
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Seed");
            let seed = ui
                .add(egui::TextEdit::singleline(&mut self.randomizer.seed).desired_width(180.0))
                .on_hover_text("A number or any word.");
            let mut changed = seed.changed();
            if ui.button("New seed").clicked() {
                self.randomizer.seed = randomize::new_seed();
                changed = true;
            }
            if ui
                .add_enabled(
                    !c.is_original() && !self.randomizer.seed.trim().is_empty(),
                    egui::Button::new("Copy seed and choices"),
                )
                .on_hover_text("One line for a friend who wants to play the same game.")
                .clicked()
            {
                ui.ctx()
                    .copy_text(randomize::recipe(&self.randomizer.seed, c));
                self.explorer.status =
                    Some("Copied. Your friend presses \"Paste a friend's seed\" here.".into());
                self.last_written = None;
            }
            if ui
                .button("Paste a friend's seed")
                .on_hover_text(
                    "Takes the line your friend copied with \"Copy seed and choices\", so you \
                     both play the same game.",
                )
                .clicked()
            {
                self.randomizer.pasting = Some(std::time::Instant::now());
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
            // The button's paste, or a whole line pasted into the seed box.
            let pasted = ui.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Paste(t) => Some(t.clone()),
                    _ => None,
                })
            });
            let asked = |at: std::time::Instant| at.elapsed() < std::time::Duration::from_secs(2);
            if let Some(text) = pasted
                && (self.randomizer.pasting.take().is_some_and(asked)
                    || randomize::is_recipe(&text))
            {
                match randomize::read_recipe(&text) {
                    Ok((seed, choices)) => {
                        changed = true;
                        self.randomizer.seed = seed;
                        *c = choices;
                        self.explorer.error = None;
                        self.explorer.status =
                            Some("Your friend's seed and choices are set.".into());
                        self.last_written = None;
                    }
                    Err(why) => self.explorer.error = Some(why),
                }
            }
            if changed {
                self.randomizer.ready = None;
            }
        });
        ui.add_space(6.0);
        let now = Preset::of(c);
        ui.horizontal_wrapped(|ui| {
            for p in Preset::ALL {
                if choice(ui, now == Some(p), RichText::new(p.name()).size(15.0))
                    .on_hover_text(p.blurb())
                    .clicked()
                {
                    *c = p.choices();
                }
            }
            if choice(ui, c.is_original(), RichText::new("All off").size(15.0))
                .on_hover_text("The original game, to build your own mix from.")
                .clicked()
            {
                *c = Choices::default();
            }
        });
        ui.label(match now {
            Some(p) => p.blurb(),
            None if c.is_original() => "Nothing is changed yet. Turn on what you want below.",
            None => "Your own mix.",
        });
        ui.add_space(2.0);
        ui.label(
            RichText::new(
                "Shuffle deals the same things out to new places. Random draws from everything \
                 in the game.",
            )
            .weak(),
        );
        ui.add_space(8.0);
        if ui.available_width() >= TWO_COLUMNS_W {
            ui.columns(2, |cols| {
                items(&mut cols[0], c);
                heroes(&mut cols[0], c);
                start(&mut cols[0], c);
                battles(&mut cols[1], c);
                world(&mut cols[1], c);
                console_only(&mut cols[1], c);
            });
        } else {
            items(ui, c);
            battles(ui, c);
            heroes(ui, c);
            world(ui, c);
            start(ui, c);
            console_only(ui, c);
        }
    }

    /// The bar under the choices: make, stop, and what to do with the result.
    fn randomize_bar(&mut self, ui: &mut egui::Ui, c: &Choices) {
        if let Some(job) = &mut self.randomizer.job {
            let taken = crate::extract_job::human_duration(job.elapsed());
            let mut stop = false;
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(format!("Making the game from seed {}... {taken}", job.seed));
                stop = ui.button("Stop").clicked();
            });
            if stop {
                job.stop();
            }
            return;
        }
        let blocked = self.randomize_blocked().or_else(|| {
            if self.randomizer.seed.trim().is_empty() {
                Some("Type a seed, or press New seed.".into())
            } else if c.is_original() {
                Some("Nothing is changed yet: pick a preset or turn something on.".into())
            } else {
                None
            }
        });
        let ready = self.randomizer.ready.clone();
        let (mut make, mut play, mut folder, mut show) = (false, false, false, false);
        let dir = self.export_dir();
        ui.horizontal_wrapped(|ui| {
            if let Some(patch) = &ready {
                // Why the game cannot start: the engine is not there, or one runs.
                let why = self.play_blocked();
                play = ui
                    .add_enabled(why.is_none(), crate::theme::primary_button("Play it"))
                    .on_hover_text(
                        "Opens the game with this patch on a copy of your disc (470 MB).",
                    )
                    .on_disabled_hover_text(why.unwrap_or_default())
                    .clicked();
                show = ui
                    .button("Show the file")
                    .on_hover_text(patch.display().to_string())
                    .clicked();
            } else {
                make = ui
                    .add_enabled(
                        blocked.is_none(),
                        crate::theme::primary_button("Make the game"),
                    )
                    .clicked();
                folder = ui
                    .button("Save in...")
                    .on_hover_text(dir.display().to_string())
                    .clicked();
            }
        });
        match (&ready, &blocked) {
            (Some(patch), _) => {
                let name = patch
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ui.label(
                    RichText::new(format!(
                        "Ready: {name}. Send the file to anyone with their own USA disc."
                    ))
                    .color(crate::theme::good(ui)),
                );
            }
            (None, Some(why)) => {
                ui.label(RichText::new(why).color(crate::theme::warn(ui)));
            }
            (None, None) => {
                ui.label(
                    RichText::new(format!(
                        "Writes a small patch file into {}.",
                        export_folder_label(&dir)
                    ))
                    .weak(),
                );
            }
        }
        if make {
            self.start_randomize(c);
        }
        if play && let Some(patch) = &ready {
            self.play_patch(patch);
        }
        if show && let Some(d) = ready.as_ref().and_then(|p| p.parent()) {
            self.show_folder(d);
        }
        if folder {
            self.pick_export_folder();
        }
    }

    fn start_randomize(&mut self, c: &Choices) {
        let Some(patcher) = self.randomizer.patcher.clone() else {
            return;
        };
        let started = randomize::randomizable_disc(
            self.explorer.library.as_deref(),
            randomize::patched_dir().as_deref(),
        )
        .and_then(|disc| {
            Job::start(
                &patcher,
                &disc,
                &self.randomizer.seed,
                c,
                &self.export_dir(),
            )
        });
        self.explorer.error = None;
        self.explorer.status = None;
        match started {
            Ok(job) => self.randomizer.job = Some(job),
            Err(why) => self.explorer.error = Some(why),
        }
    }

    /// Take the run's end, on whatever view is open.
    pub(super) fn poll_randomize(&mut self, ctx: &egui::Context) {
        let Some(job) = &mut self.randomizer.job else {
            return;
        };
        let Some(made) = job.poll() else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        };
        let seed = job.seed.clone();
        self.randomizer.job = None;
        match made {
            Made::Done(patch) => {
                if self.mode != Mode::Randomize {
                    self.explorer.status = Some(format!(
                        "The randomized game for seed {seed} is ready in Randomize."
                    ));
                    self.last_written = patch.parent().map(Path::to_path_buf);
                }
                self.randomizer.ready = Some(patch);
            }
            Made::Stopped => {
                self.explorer.status = Some("Stopped. Nothing was written.".into());
                self.last_written = None;
            }
            Made::Failed(why) => self.explorer.error = Some(why),
        }
    }

    /// Open the game's launcher on `patch`: it puts the patch on a copy of
    /// the player's disc, and its Play starts that.
    fn play_patch(&mut self, patch: &Path) {
        let Ok(disc) = randomize::randomizable_disc(self.explorer.library.as_deref(), None) else {
            return;
        };
        self.run_engine(
            crate::launch::launcher_args(patch),
            &disc,
            true,
            "Opened the game with your randomized disc. Press Play there when it says it is \
             ready."
                .into(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::window_tests::app_with;
    use super::*;

    /// The button takes any clipboard, and what is on it need not be a friend's
    /// line: the game made a moment ago stays ready to play.
    #[test]
    fn a_paste_that_is_no_seed_keeps_the_game_made() {
        let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from) else {
            eprintln!("LEGAIA_DISC_BIN unset: skipped");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let mut app = app_with(Some(&disc), &dir.path().join("settings.json"));
        app.mode = Mode::Randomize;
        let made = dir.path().join("made.ppf");
        let ctx = egui::Context::default();
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    [1280.0, 720.0].into(),
                )),
                events,
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| app.show(ui));
        };
        frame(&mut app, Vec::new());
        app.randomizer.ready = Some(made.clone());
        app.randomizer.pasting = Some(std::time::Instant::now());
        frame(&mut app, vec![egui::Event::Paste("shopping list".into())]);
        assert!(app.explorer.error.is_some());
        assert_eq!(app.randomizer.ready, Some(made));
        // A friend's line is another game.
        let line = randomize::recipe("rim elm", &Preset::ALL[0].choices());
        frame(&mut app, vec![egui::Event::Paste(line)]);
        assert_eq!(app.randomizer.seed, "rim elm");
        assert_eq!(app.randomizer.ready, None);
    }
}
