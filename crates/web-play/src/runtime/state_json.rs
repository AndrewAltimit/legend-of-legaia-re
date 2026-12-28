//! The HUD-facing JSON read-backs: engine state line, BGM, field-menu model,
//! mode word and the live dialogue box.

use super::*;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// One-line engine state for the HUD:
    /// ```text
    /// { "scene": "town01", "frame": 421, "mode": "Field",
    ///   "actors": 12, "npcs": 9,
    ///   "player": { "x": 2688, "y": -256, "z": 2432, "facing": 2048,
    ///               "walking": true },
    ///   "dialog": { "text": "...", "options": ["Yes", "No"], "cursor": 0 },
    ///   "bgm": { "requested": 2019, "playing": 2019 } }
    /// ```
    /// `dialog` is `null` when no box is up. `bgm.requested` is the id the
    /// simulation's last op-`0x35` selected and `bgm.playing` is the id the
    /// audio output holds - equal on a healthy frame, and the one externally
    /// visible signal that a music change resolved without reaching the
    /// sequencer.
    pub fn state_json(&self) -> String {
        let Some(h) = self.scene_host.host() else {
            return serde_json::json!({
                "scene": serde_json::Value::Null,
                "frame": self.world.frame,
                "mode": format!("{:?}", self.world.mode),
                "actors": 0,
                "npcs": 0,
                "player": serde_json::Value::Null,
                "dialog": serde_json::Value::Null,
                "bgm": self.bgm_value(),
            })
            .to_string();
        };
        let w = &h.world;
        let player = w
            .player_actor_slot
            .and_then(|s| w.actors.get(s as usize))
            .map(|a| {
                serde_json::json!({
                    "x": a.move_state.world_x,
                    "y": a.move_state.world_y,
                    "z": a.move_state.world_z,
                    "facing": a.move_state.render_26,
                    "walking": w.locomotion.player_anim.as_ref().is_some_and(|f| f.walking),
                })
            })
            .unwrap_or(serde_json::Value::Null);
        serde_json::json!({
            "scene": h.scene.as_ref().map(|s| s.name.clone()),
            "frame": w.frame,
            "ticks": self.scene_host.session().map_or(0, |s| s.frames),
            "mode": format!("{:?}", w.mode),
            "actors": w.actors.iter().filter(|a| a.active).count(),
            "npcs": self.actors.npcs.as_ref().map(|n| n.pack.entries.len()).unwrap_or(0),
            "player": player,
            "dialog": self.dialog_value(),
            "bgm": self.bgm_value(),
            "expansion_map": w.expansion.map.as_ref().map(|m| serde_json::json!({
                "id": m.map_id,
                "name": m.def.name,
            })),
        })
        .to_string()
    }

    /// Which key hint the page lays over the picture on a frame at `now_ms`:
    /// `1` while a held Select would skip the opening, `2` while the walking
    /// line shows (once behind a New Game or a loaded save), else `0` - the
    /// native window's hints from the same rules
    /// ([`legaia_engine_session::key_hint`]).
    pub fn play_key_hint(&mut self, now_ms: f64) -> u8 {
        use legaia_engine_session::key_hint::{KeyHint, key_hint};
        let Some(w) = self.scene_host.host().map(|h| &h.world) else {
            return 0;
        };
        // The Multiplayer screen names its own keys along the same edge.
        if (self.netplay.as_ref()).is_some_and(legaia_engine_netplay::screens::room_screen_up) {
            return 0;
        }
        let hint = key_hint(w);
        let walks = hint == KeyHint::Walk;
        let shows = self
            .walk_hint
            .shows(now_ms.max(0.0) as u64, w.games_begun, walks);
        if walks && !shows {
            KeyHint::None.code()
        } else {
            hint.code()
        }
    }

    /// The `F1` diagnostic rows, one per line: the native window's rows from
    /// the same builder (`legaia_engine_session::diag_rows`), with `host` -
    /// the page's own readout, `"fps 60"` - where the window counts meshes.
    pub fn play_diag_rows(&self, host: String) -> String {
        use legaia_engine_session::diag_rows::{self, DiagAudio, DiagSnapshot};
        let world = self
            .scene_host
            .host()
            .map(|h| &h.world)
            .unwrap_or(&self.world);
        let scene = self
            .scene_host
            .host()
            .and_then(|h| h.scene.as_ref())
            .map(|s| s.name.as_str())
            .unwrap_or("");
        let audio = if !self.audio_ready() {
            DiagAudio::Off
        } else if self.options_state.muted {
            DiagAudio::Muted
        } else {
            DiagAudio::On
        };
        diag_rows::diag_rows(&DiagSnapshot {
            scene,
            mode: world.mode,
            frame: world.frame,
            player: diag_rows::player_of(world),
            host: &host,
            audio,
            bgm: self
                .scene_host
                .session()
                .and_then(|s| s.bgm.as_ref())
                .and_then(|d| d.last_started),
            enhanced_lighting: self.options_state.enhanced_lighting,
            options: &self.options_state,
            world_map: diag_rows::world_map_of(world),
        })
        .join("\n")
    }

    /// `{ "requested": id|null, "playing": id|null, "sounding": bool }` -
    /// what the simulation's last op-`0x35` selected versus the track the
    /// audio output last started, and whether its sequencer is running.
    ///
    /// The two are the same value on a healthy frame, and their *drift* is the
    /// only external symptom of a BGM change that resolved but never reached
    /// the sequencer. `playing` is `null` whenever audio is not up, which is
    /// the ordinary state before the first user gesture.
    fn bgm_value(&self) -> serde_json::Value {
        let requested = self
            .scene_host
            .host()
            .and_then(|h| h.world.audio.current_bgm)
            .map(serde_json::Value::from)
            .unwrap_or(serde_json::Value::Null);
        let playing = self
            .scene_host
            .director()
            .and_then(|d| d.last_started)
            .map(serde_json::Value::from)
            .unwrap_or(serde_json::Value::Null);
        // Whether the output's sequencer is actually running a track (not
        // stopped, not paused) - `playing` is the last start, which a stop
        // or a script pause leaves in place.
        let sounding = self.scene_host.director().is_some_and(|d| d.is_playing());
        serde_json::json!({ "requested": requested, "playing": playing, "sounding": sounding })
    }

    /// Field pause-menu model: the party (battle order) + inventory + gold the
    /// page's menu overlay renders when the player presses Start. Shape:
    /// ```text
    /// { "gold": 240,
    ///   "party": [{ "name": "Vahn", "level": 1, "hp": 60, "hp_max": 60,
    ///               "mp": 8, "mp_max": 8 }, ...],
    ///   "items": [{ "id": 32, "name": "Healing Leaf", "count": 3 }, ...] }
    /// ```
    /// `null` before a disc scene is entered. Item labels come from the SCUS
    /// item-name table ([`Self::load_disc`]); a PROT.DAT-only load falls back to
    /// the raw id. A plain read of the party and the bag for a tool that wants
    /// them as data; the play page's pause menu is the retail one
    /// (`crate::play_menu`).
    pub fn field_menu_model_json(&self) -> String {
        let Some(h) = self.scene_host.host() else {
            return "null".to_string();
        };
        let w = &h.world;
        let order: Vec<usize> = if w.party.active_party.is_empty() {
            (0..w.party.roster.members.len()).collect()
        } else {
            w.party.active_party.iter().map(|&s| s as usize).collect()
        };
        let party: Vec<serde_json::Value> = order
            .iter()
            .filter_map(|&slot| {
                let m = w.party.roster.members.get(slot)?;
                // A never-populated roster slot decodes to an all-zero record
                // (empty name) - skip it so the menu shows only real members.
                let name = m.name();
                if name.trim().is_empty() {
                    return None;
                }
                let hms = m.hp_mp_sp();
                Some(serde_json::json!({
                    "name": name,
                    "level": m.level(),
                    "hp": hms.hp_cur, "hp_max": hms.hp_max,
                    "mp": hms.mp_cur, "mp_max": hms.mp_max,
                }))
            })
            .collect();
        let items: Vec<serde_json::Value> = MenuRuntime::inventory_items(w)
            .into_iter()
            .map(|(id, count)| {
                let name = self
                    .item_names
                    .as_ref()
                    .and_then(|t| t.name(id))
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("Item {id:#04x}"));
                serde_json::json!({ "id": id, "name": name, "count": count })
            })
            .collect();
        serde_json::json!({ "gold": w.party.money, "party": party, "items": items }).to_string()
    }

    /// The live retail mode word (`_DAT_8007B83C`), its table name, and the
    /// front-end entry word beside it, as
    /// `{"word": <u32>, "name": "<MODE>", "entry_word": <u32>}`.
    ///
    /// The page's own read of the seat this host holds - which is what makes
    /// a browser mode trace possible at all. Before the seat existed the
    /// front end ran with no mode word, so the two hosts could not be
    /// compared on the one register retail's whole dispatch keys off.
    ///
    /// `word` is the **mode table index** the native oracle samples
    /// (`ModeSeat::game_mode`). It used to be the seat's `entry_word`
    /// (`_DAT_8007BB00`, the front-end flag `init.pak`'s hand-off reads),
    /// which is a different global: the JSON paired that flag's value with
    /// the mode's *name*, so a reader comparing the two hosts' words was
    /// comparing two different registers and could not see a divergence.
    ///
    /// `edges` is the count of mode changes the seat has taken, and it is
    /// the field that makes the two hosts comparable at the **INIT** modes.
    /// An INIT mode lasts one frame *inside* `ModeSeat::enter` - the call
    /// resolves the staging plan and hands the word to the mode's RUN
    /// sibling before returning - so no sampler outside the call ever
    /// observes the word sitting on one. What it leaves behind is the extra
    /// edge, so a host that reaches `MAIN MODE` by entering `MAIN INIT` and
    /// one that reaches it by adopting the world's scene mode walk the same
    /// words and differ here.
    pub fn mode_state_json(&self) -> String {
        serde_json::json!({
            "word": self.mode_word(),
            "name": self.scene_host.seat().mode_name(),
            "entry_word": self.scene_host.seat().entry_word(),
            "edges": self.scene_host.seat().edges(),
        })
        .to_string()
    }
}

impl LegaiaRuntime {
    /// Decode the live dialogue box (the field VM's inline-script runner) into
    /// the JSON the HUD prints. The page prints it as
    /// ordinary text.
    fn dialog_value(&self) -> serde_json::Value {
        let Some(h) = self.scene_host.host() else {
            return serde_json::Value::Null;
        };
        let Some(id) = h.world.dialog.inline.as_ref() else {
            return serde_json::Value::Null;
        };
        // Ordinary text: a PAL build's accent cells as the letters they draw.
        let plain = |bytes: &[u8]| -> String {
            legaia_font::numeral_escape_plain(bytes)
                .iter()
                .map(|&b| match b {
                    0x20..=0x7E => b as char,
                    _ => legaia_font::latin::cell_for_byte(b)
                        .and_then(|c| c.ch)
                        .unwrap_or(' '),
                })
                .collect::<String>()
                .trim_end()
                .to_string()
        };
        let text = plain(&id.page_bytes());
        if text.trim().is_empty() {
            return serde_json::Value::Null;
        }
        let options: Vec<String> = id
            .menu_active()
            .then(|| id.picker())
            .flatten()
            .map(|_| id.picker_labels().iter().map(|l| plain(l)).collect())
            .unwrap_or_default();
        serde_json::json!({
            "text": text,
            "options": options,
            "cursor": id.picker_cursor(),
        })
    }
}
