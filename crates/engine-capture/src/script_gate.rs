//! [`ScriptGate`]: a capture's field-script phase - the running record, the
//! PC it is parked on, how far into a wait it is - as a predicate the engine
//! is run to, with the drive that resumes the record and pages its dialog
//! boxes, and its environment hand-off.

/// Bytes of a record read to identify it.
pub const RECORD_HEAD_LEN: usize = 48;

/// Where an engine field context lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineContextKind {
    /// The modal cutscene timeline (`World::cutscene.timeline`).
    Timeline,
    /// A concurrent spawned-record context (`FieldVmState::helper_contexts`).
    Helper(usize),
    /// A placement channel (`FieldVmState::channels`).
    Channel(usize),
    /// The talk runner (`DialogState::inline`): a placement's interaction
    /// body the player engaged, the engine's twin of retail's engaged
    /// placement context.
    Inline,
}

/// One engine field context: where it lives, its record head and its PC.
#[derive(Debug, Clone)]
pub struct EngineContext {
    pub kind: EngineContextKind,
    pub head: Vec<u8>,
    pub pc: usize,
    pub wait: i16,
    pub done: bool,
    /// The context is parked on an open dialog box.
    pub dialog_open: bool,
    /// The `0x1F` lead of the page that box is on. A box chains its `0x24`
    /// pages inside one panel, so the context's PC stays on the first page's
    /// lead while retail's record PC (`+0x9E`) steps onto each page's: the
    /// dialog SM runs the record past the box on the press
    /// (`0x80039C5C..0x80039C74`) and loads the next line from there.
    pub page_lead: Option<usize>,
}

fn page_lead(d: &legaia_engine_dialog::dialog::OwnedDialogPanel) -> Option<usize> {
    d.row_leads().first().copied()
}

fn head_of(bytes: &[u8]) -> Vec<u8> {
    bytes[..bytes.len().min(RECORD_HEAD_LEN)].to_vec()
}

/// The engine's field contexts, each with its record head in the same frame
/// as `RetailScript::head` (bytes from the record's script start).
pub fn engine_contexts(world: &legaia_engine_core::world::World) -> Vec<EngineContext> {
    let mut out = Vec::new();
    if let Some(tl) = world.cutscene.timeline.as_ref() {
        out.push(EngineContext {
            kind: EngineContextKind::Timeline,
            head: head_of(&tl.bytecode),
            pc: tl.pc,
            wait: tl.ctx.wait_accum,
            done: tl.done,
            dialog_open: tl.dialog.is_some(),
            page_lead: tl.dialog.as_ref().and_then(page_lead),
        });
    }
    for (i, h) in world.field_vm.helper_contexts.iter().enumerate() {
        out.push(EngineContext {
            kind: EngineContextKind::Helper(i),
            head: head_of(&h.bytecode),
            pc: h.pc,
            wait: h.ctx.wait_accum,
            done: h.done,
            dialog_open: h.dialog.is_some(),
            page_lead: h.dialog.as_ref().and_then(page_lead),
        });
    }
    // A placed object's touched record runs on the same runner with a prop
    // binding ([`legaia_engine_core::world::World::start_prop_interaction`]):
    // retail's touched object is an engaged context like a talk.
    if let Some(id) = world.dialog.inline.as_ref() {
        out.push(EngineContext {
            kind: EngineContextKind::Inline,
            head: head_of(&id.bytecode),
            pc: id.pc,
            wait: id.ctx.wait_accum,
            done: id.done,
            dialog_open: id.panel.is_some(),
            page_lead: id.panel.as_ref().and_then(page_lead),
        });
    }
    if let Some(man) = world.field_vm.channels_man.as_deref() {
        for (i, c) in world.field_vm.channels.iter().enumerate() {
            let Some(body) = man.get(c.record_offset..) else {
                continue;
            };
            out.push(EngineContext {
                kind: EngineContextKind::Channel(i),
                head: head_of(body),
                pc: c.pc,
                wait: c.ctx.wait_accum,
                done: c.done,
                dialog_open: false,
                page_lead: None,
            });
        }
    }
    out
}

/// Engine ticks a script-gated seed runs before giving up on the phase.
pub const SCRIPT_GATE_DEADLINE: u64 = 9000;

/// A [`ScriptGate::walk`] whose target's FaceTarget leg (`4C 85` / `8E` /
/// `8F`) had landed in retail's state: met once the engine's leg on that
/// placement has landed too.
pub const FACE_LANDED: i16 = i16::MAX;

/// A retail capture's script phase: the running record (by its head bytes),
/// the PC it is parked on and how far into an op-`0x4A` wait it is. The seed
/// runs the engine until its own context for that record holds the same
/// phase, rather than for a fixed window - the field twin of the battle
/// half's [`crate::phase_gate::PhaseGate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptGate {
    /// The record's flat MAN index (`ctx[+0x50]`).
    pub flat_index: u16,
    pub head: Vec<u8>,
    pub pc: usize,
    pub wait: i16,
    /// The opcode byte at the PC. A text segment (`& 0x7F < 0x20`) is a
    /// capture on an open dialog box, met once the engine's box has typed
    /// its page and waits for the press - the frame every such capture in
    /// the library shows (the whole page up, the prompt glyph on).
    pub op: u8,
    /// Display frames left on retail's camera glide, when one was in flight:
    /// a capture parked on the PC while the shot moves (a `4C CD` wait, a
    /// beat's `0x4A`) is met once the engine's glide has as little left.
    pub glide_left: Option<i32>,
    /// Display frames the engine's glide count (`CameraState::glide_frames`)
    /// stands above [`Self::glide_left`] on the game frame retail's RAM
    /// holds, when retail's mover ran its first tick on the frame that armed
    /// it. The actor sweep `FUN_8002519C` reads a node's `next` before it
    /// calls the handler (`lw s1,0x0(s1)` at `0x800251D8`, the `jalr` at
    /// `0x800252B4`) and the spawn links the mover at its list's tail
    /// (`FUN_80020454`), so a mover the arming record spawned as the list's
    /// last node first ticks a game frame later, as the engine's glide count
    /// does, while one spawned behind another node (`map01`'s credits record
    /// with the ambient emitter after it) credits the step on the arming
    /// frame. `None` for the first case.
    pub glide_lead: Option<i32>,
    /// Kept by [`Self::met`]: `.0` while the engine's context for the record
    /// still runs and reaches the gate PC in straight-line code, `.1` once
    /// that context retired. The engine retires a record the tick its tail
    /// runs, so a park retail holds on that tail is never a PC the engine
    /// holds.
    pub retire_watch: std::cell::Cell<(bool, bool)>,
    /// Where retail's scene system script is parked
    /// (`RetailScripts::system_pc`). The system SM runs no pass while a
    /// record holds the player, so this is the last pass it ran before the
    /// gate's record took over - and the pass after which the seed starts a
    /// record the engine is not running ([`Self::drive_resume`]).
    pub system_pc: Option<usize>,
    /// Set once [`Self::drive_resume`] has started the record ahead of
    /// [`SCRIPT_RESUME_TICK`].
    pub resumed_early: std::cell::Cell<bool>,
    /// The tick the gate's box first stood whole and waiting, for a gate
    /// past the page's press ([`Self::advance_pad`]'s collapse hold).
    pub page_up_since: std::cell::Cell<Option<u64>>,
    /// A text gate caught while the pager still types its page: the typing
    /// row's window index (`_DAT_801F3530`) and the reveal counter
    /// (`_DAT_801F2748`) of pager state `0x0B`. `None` for a page that is up
    /// and waits - the shape [`Self::met`] assumes otherwise.
    pub typing: Option<(u8, i32)>,
    /// A text gate caught while the pager is between a page's press and its
    /// wait in any arm but the typing one ([`Self::typing`]): the load of a
    /// fresh box (`2`) or of a `0x24` page under the held rows (`5`), a
    /// scroll (`0x0C`, `0x0E`, `0x0F`) or a page a press completes (`0x0D`).
    /// `None` for a page that is up and waits.
    pub pager: Option<PagerPhase>,
    /// A gate parked on the player's clip end-latch spin (`AD F8 08`): the
    /// player's clip cursor (`+0x68`) at the capture. The spin holds the
    /// record on its PC for the whole clip, so the PC alone meets the gate
    /// on the clip's first frame.
    pub latch: Option<i16>,
    /// A gate parked on another actor's clip end-latch spin (`AD <t> 08`,
    /// `t` a placement or object): the target byte, its clip (`+0x5C`) and
    /// its clip cursor (`+0x68`) at the capture. As on the player's
    /// ([`Self::latch`]), the PC alone meets the gate on the clip's first
    /// frame, and a clip the record bound inside the display lag was bound
    /// after the displayed frame was built: the bind's own clip call steps the new cursor once
    /// (`0x801DEAB4`) ahead of the actor's tick, so a cursor of `3 * step`
    /// is one pass past the bind and the screen shows the pass before it
    /// (`urudre2_dark_floor`). Met on the cursor, with the frame taken the
    /// lag back ([`Self::takes_displayed_frame`]).
    pub clip_latch: Option<(u8, u8, i16)>,
    /// Set once [`Self::clip_latch`] is reached, cleared while the target
    /// plays another clip: the capture's clip seat stands the cursor back on
    /// the displayed frame, under the RAM's, so the latch holds from the
    /// tick the engine's cursor on that clip first reaches it.
    pub clip_latch_met: std::cell::Cell<bool>,
    /// A gate parked on a cross-context op whose target placement is still
    /// walking a compass leg the record armed (`B7` / `C1 <id> b0 b1`): the
    /// target byte and the leg's spent units (`+0x54`) at the capture. The
    /// arm runs the record on past the walk and the dispatcher prologue
    /// holds the next op on that actor at its PC until the leg lands
    /// (`0x801DE90C..0x801DE944`), so the PC alone meets the gate on the
    /// leg's first frame.
    pub walk: Option<(u8, i16)>,
    /// A gate parked on a walk wait (`B3 <t> 0A`) behind a walk-to-tile on
    /// the same actor (`C7 <t> <x> <z> <mode>`): the target byte (`0xF8` the
    /// player), the tile's position and the walker's distance left to it at
    /// the capture, the larger axis. The wait holds the record on its PC
    /// for the whole walk, so the PC alone meets the gate on the walk's
    /// first frame.
    pub tile_walk: Option<(u8, i32, i32, i32)>,
    /// A gate parked on a cross-context op whose target placement still
    /// turns on a FaceTarget leg the record armed (`CC <id> 85|8E|8F`): the
    /// target byte and the budget frames the leg has spent (`+0x54`) at the
    /// capture. The arm runs the record on past the turn and the next op on
    /// that actor waits at its PC until the leg's terminal frame, so the PC
    /// alone meets the gate on the turn's first frame. Met once the engine's
    /// leg has spent as many (or landed), with the frame taken the display
    /// lag back ([`Self::takes_displayed_frame`]): a leg younger than the lag
    /// was armed after the displayed frame was built, which no budget taken
    /// back names.
    pub face: Option<(u8, i16)>,
}

/// Where retail's pager stands inside a page ([`ScriptGate::pager`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagerPhase {
    /// `_DAT_801F2734`.
    pub state: u8,
    /// The row table `_DAT_801F3540[]` as record offsets of each row's
    /// `0x1F` lead, top first (the non-null prefix).
    pub rows: Vec<usize>,
    /// The scroll word `_DAT_801F2738` (`<= 0`).
    pub scroll: i32,
    /// The reveal counter `_DAT_801F2748`. A press while a row types leaves
    /// it where the press found it (`0x801D89B8..0x801D8A04`), so a `0x0D`
    /// capture names how far the row had typed. In a picker arm
    /// ([`Self::is_picker`]) it is the menu's slide count instead, the
    /// pager actor's `+0x54`, and in a fresh box's load call (`2`) the gone
    /// countdown `_DAT_801F273C` a `0x48` collapse left.
    pub counter: i32,
    /// The scroll speed `_DAT_801F2750`: `0x24` while a page types, `0x25`
    /// once a press has skipped it.
    pub speed: i32,
}

impl PagerPhase {
    /// The units a vsync the scroll arm `state` takes off the scroll word at
    /// `speed`: the speed itself (`0x801D8B8C..0x801D8BA8`,
    /// `0x801D8D28..0x801D8D48`), less its quarter in the arm that scrolls a
    /// last page away (`0x801D8E6C..0x801D8E90`).
    fn scroll_rate(state: u8, speed: i32) -> i32 {
        if state == 0x0F {
            speed - (speed >> 2)
        } else {
            speed
        }
    }

    /// Whether a window scrolled to `scroll` at `speed` has made as many of
    /// the arm's calls as this phase has. The words alone do not say: a
    /// capture whose player skipped the page scrolls `28` units a vsync in
    /// the arm `0x0F` and the replay, which pressed nothing, `27`, so two
    /// calls read `-168` and `-162` (`koin3_disco_king_points_box_displayed`).
    fn scrolled_as_far(&self, scroll: i32, speed: i32) -> bool {
        scroll * Self::scroll_rate(self.state, self.speed)
            <= self.scroll * Self::scroll_rate(self.state, speed)
    }

    /// The pager states this phase stands for: the mid-page arms other than
    /// the typing one, which [`ScriptGate::typing`] carries, and the picker
    /// arms ([`Self::is_picker`]).
    pub fn applies(state: u8) -> bool {
        matches!(state, 0x02 | 0x05 | 0x0C | 0x0D | 0x0E | 0x0F)
            || Self::is_picker(state)
            || Self::is_collapse(state)
    }

    /// The `0x48` collapse (`0x801D92A4`): the press that dispatched a
    /// page ending in `0x48` has run the record on past the box, and the
    /// box shrinks to its centre line over the next calls. A gate on a
    /// non-text op carries it ([`ScriptGate::met`]): the press is the
    /// instant, which the replay's own paging re-times against the glide.
    pub fn is_collapse(state: u8) -> bool {
        state == 0x0A
    }

    /// A picker arm: the slide in (`0x11` / `0x13` / `0x15` / `0x17`) or the
    /// menu taking input (`0x12` / `0x14` / `0x16` / `0x18`). The page's
    /// confirm press is the only way in (`0x801D9058..0x801D909C`, behind
    /// state `0x19`'s press test), so a capture in one shows a menu the
    /// player opened.
    pub fn is_picker(state: u8) -> bool {
        (0x11..=0x18).contains(&state)
    }
}

/// A retail camera mover's pair block as `LEGAIA_SEAT_GLIDE_PAIRS`:
/// `start,end` per axis, `;` between axes.
pub fn glide_pairs_env(pairs: &[(i32, i32); 10]) -> String {
    pairs
        .iter()
        .map(|(s, e)| format!("{s},{e}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// Inverse of [`glide_pairs_env`].
pub fn glide_pairs_from_env(v: &str) -> Option<[(i32, i32); 10]> {
    let mut out = [(0, 0); 10];
    let mut axes = v.trim().split(';');
    for slot in &mut out {
        let (s, e) = axes.next()?.split_once(',')?;
        *slot = (s.trim().parse().ok()?, e.trim().parse().ok()?);
    }
    axes.next().is_none().then_some(out)
}

impl ScriptGate {
    /// `<flat index>:<head hex>:<pc>:<wait>:<op>[:<glide left>][:s<system pc>][:t<row>.<counter>][:l<cursor>]`
    /// - `LEGAIA_SCRIPT_GATE` for `play-window`.
    pub fn to_env(&self) -> String {
        let hex: String = self.head.iter().map(|b| format!("{b:02x}")).collect();
        let glide = self.glide_left.map(|g| format!(":{g}")).unwrap_or_default();
        let system = self.system_pc.map(|p| format!(":s{p}")).unwrap_or_default();
        let typing = self
            .typing
            .map(|(r, c)| format!(":t{r}.{c}"))
            .unwrap_or_default();
        let latch = self.latch.map(|c| format!(":l{c}")).unwrap_or_default();
        let clip_latch = self
            .clip_latch
            .map(|(t, k, c)| format!(":c{t}.{k}.{c}"))
            .unwrap_or_default();
        let walk = self
            .walk
            .map(|(t, a)| format!(":w{t}.{a}"))
            .unwrap_or_default();
        let pager = self
            .pager
            .as_ref()
            .map(|p| {
                let rows: Vec<String> = p.rows.iter().map(usize::to_string).collect();
                format!(
                    ":p{}.{}.{}.{}.{}",
                    p.state,
                    p.scroll,
                    p.counter,
                    p.speed,
                    rows.join("-")
                )
            })
            .unwrap_or_default();
        let tile_walk = self
            .tile_walk
            .map(|(t, x, z, left)| format!(":m{t}.{x}.{z}.{left}"))
            .unwrap_or_default();
        let lead = self
            .glide_lead
            .map(|g| format!(":g{g}"))
            .unwrap_or_default();
        let face = self
            .face
            .map(|(t, a)| format!(":f{t}.{a}"))
            .unwrap_or_default();
        format!(
            "{}:{hex}:{}:{}:{}{glide}{system}{typing}{latch}{clip_latch}{walk}{pager}{tile_walk}{lead}{face}",
            self.flat_index, self.pc, self.wait, self.op
        )
    }

    /// Inverse of [`Self::to_env`].
    pub fn from_env(s: &str) -> Option<Self> {
        let mut it = s.trim().split(':');
        let flat_index = it.next()?.parse().ok()?;
        let hex = it.next()?;
        let pc = it.next()?.parse().ok()?;
        let wait = it.next()?.parse().ok()?;
        let op = it.next()?.parse().ok()?;
        let mut glide_left = None;
        let mut system_pc = None;
        let mut typing = None;
        let mut latch = None;
        let mut clip_latch = None;
        let mut walk = None;
        let mut pager = None;
        let mut tile_walk = None;
        let mut glide_lead = None;
        let mut face = None;
        for tail in it {
            if let Some(g) = tail.strip_prefix('g') {
                glide_lead = Some(g.parse().ok()?);
            } else if let Some(m) = tail.strip_prefix('m') {
                let mut f = m.split('.');
                tile_walk = Some((
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                ));
            } else if let Some(p) = tail.strip_prefix('p') {
                let mut f = p.splitn(5, '.');
                let state = f.next()?.parse().ok()?;
                let scroll = f.next()?.parse().ok()?;
                let counter = f.next()?.parse().ok()?;
                let speed = f.next()?.parse().ok()?;
                let rows = f
                    .next()?
                    .split('-')
                    .filter(|r| !r.is_empty())
                    .map(|r| r.parse().ok())
                    .collect::<Option<Vec<usize>>>()?;
                pager = Some(PagerPhase {
                    state,
                    rows,
                    scroll,
                    counter,
                    speed,
                });
            } else if let Some(f) = tail.strip_prefix('f') {
                let (t, a) = f.split_once('.')?;
                face = Some((t.parse().ok()?, a.parse().ok()?));
            } else if let Some(w) = tail.strip_prefix('w') {
                let (t, a) = w.split_once('.')?;
                walk = Some((t.parse().ok()?, a.parse().ok()?));
            } else if let Some(c) = tail.strip_prefix('l') {
                latch = Some(c.parse().ok()?);
            } else if let Some(c) = tail.strip_prefix('c') {
                let mut f = c.split('.');
                clip_latch = Some((
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                ));
            } else if let Some(p) = tail.strip_prefix('s') {
                system_pc = Some(p.parse().ok()?);
            } else if let Some(t) = tail.strip_prefix('t') {
                let (r, c) = t.split_once('.')?;
                typing = Some((r.parse().ok()?, c.parse().ok()?));
            } else {
                glide_left = Some(tail.parse().ok()?);
            }
        }
        if hex.is_empty() || hex.len() % 2 != 0 {
            return None;
        }
        let head = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
            .collect::<Option<Vec<u8>>>()?;
        Some(Self {
            flat_index,
            head,
            pc,
            wait,
            op,
            glide_left,
            glide_lead,
            retire_watch: std::cell::Cell::new((false, false)),
            system_pc,
            resumed_early: std::cell::Cell::new(false),
            page_up_since: std::cell::Cell::new(None),
            typing,
            pager,
            latch,
            clip_latch,
            clip_latch_met: std::cell::Cell::new(false),
            walk,
            tile_walk,
            face,
        })
    }

    /// A gate whose displayed frame the image child takes `display_lag`
    /// ticks before the tick it meets the gate on
    /// (`LEGAIA_CAPTURE_DISPLAY_LAG`): one on a clip latch (the player's or
    /// another actor's), met on the RAM's cursor, one behind a landed face
    /// leg ([`FACE_LANDED`]), met on the RAM's landing, and a text gate
    /// mid-page, met on the RAM's pager phase. Each tick since the engine took up the gate's record is a
    /// frame retail drew too.
    ///
    /// A menu taking input is the exception: its slide ended frames before
    /// the press that commits it, so retail's displayed frame shows the box
    /// at rest with its hand, the frame of the tick the engine's menu first
    /// takes input on.
    pub fn takes_displayed_frame(&self) -> bool {
        self.latch.is_some()
            || self.clip_latch.is_some()
            || self.typing.is_some()
            || self
                .pager
                .as_ref()
                .is_some_and(|p| !PagerPhase::is_picker(p.state) || p.state & 1 == 1)
            || self.tile_walk.is_some()
            || self.walk.is_some_and(|(_, a)| a == FACE_LANDED)
            || self.face.is_some()
    }

    /// Whether the record is parked on an op addressed to another actor (the
    /// opcode's `0x80` form, its target byte behind it). The record reaches
    /// such an op on the pass a wait runs out ([`arrival_frame_pc`]) or the
    /// actor lands, so the gate names the pass, and the replay's passes just
    /// ahead of it are retail's. A wait holds its PC for many:
    /// `concnow_field_door_hop_displayed` waits on the camera (`0x4A`), and its
    /// replay's walkers arrive passes after retail's have.
    pub fn waits_on_another_actor(&self) -> bool {
        self.op & 0x80 != 0 && self.op & 0x7F >= 0x20
    }

    /// The per-tick resume drive both seeds run: start the gate's record
    /// when no engine context runs it ([`resume_record`]), at
    /// [`SCRIPT_RESUME_TICK`] - or earlier, on the first tick the engine's
    /// system script stands on the PC retail's is parked on.
    ///
    /// The early leg is what keeps the entry script's history retail's. The
    /// system SM `FUN_801DA51C` runs no pass while a record holds the
    /// player, so a record that took the player straight after the install
    /// pass leaves the system context parked there for the whole cutscene:
    /// `town01`'s opening record holds it on `+0x9F` and `map01`'s on
    /// `+0x13F`, the PC after each install's last `0x21`, and neither scene's
    /// per-frame body has run once. A seed that waited out the settle window
    /// first ran that body with a free player at the seat, and it raised the
    /// region selector there (`0x19D` / `0x19E` in `town01`, `0x528` in
    /// `map01`) and picked the clear colour - bits and a backdrop the retail
    /// state does not hold. A park inside the per-frame loop
    /// ([`loops_back_to`]) keeps the settle-tick resume: retail's body has
    /// run there, and the engine first stands on that PC the tick before
    /// its own first pass. Returns `true` on the tick a context was
    /// installed.
    pub fn drive_resume(
        &self,
        host: &mut legaia_engine_scene_host::scene_host::SceneHost,
        tick: u64,
    ) -> bool {
        if self.resumed_early.get() {
            return false;
        }
        if tick == SCRIPT_RESUME_TICK {
            return resume_record(host, self);
        }
        // A placement the engine holds only on its idle channel is as much
        // "not running" as a record with no context: the resume engages it.
        // Retail's post-fight return does that from the install slice itself
        // (`town01` `P1[0]` tests `0x23C` at `+0x91` and runs `B1 2E 08`), so
        // `v0_1_post_battle_tetsu_town` holds the system context on the
        // install park with the talk up, and an engagement left to the
        // settle tick let the loop select `0x19D` first.
        let early = tick < SCRIPT_RESUME_TICK
            && self.system_pc == Some(host.world.field_pc)
            && !loops_back_to(&host.world.field_bytecode, host.world.field_pc)
            && self
                .context(&host.world)
                .is_none_or(|c| matches!(c.kind, EngineContextKind::Channel(_)));
        if early && resume_record(host, self) {
            self.resumed_early.set(true);
            return true;
        }
        false
    }

    /// A dialog box with its page typed and the prompt glyph on: a page
    /// waiting for the press that turns it, or the last page waiting for the
    /// press that closes it (`is_done` - the box stays up until that press,
    /// the same pair the window's prompt glyph keys on).
    fn page_up(d: &legaia_engine_dialog::dialog::OwnedDialogPanel) -> bool {
        d.is_waiting_for_input() || d.is_done()
    }

    /// The player's clip has run as far as the capture's, for a gate parked
    /// on its end-latch spin ([`Self::latch`]); `true` for any other gate.
    fn latch_reached(&self, world: &legaia_engine_core::world::World) -> bool {
        self.latch.is_none_or(|cursor| {
            world
                .player_script_clip_cursor()
                .is_some_and(|c| c >= cursor)
        }) && self.clip_latch.is_none_or(|(t, clip, cursor)| {
            let reached = world
                .npc_clip_for_target(t)
                .is_some_and(|(k, c)| k == clip && (self.clip_latch_met.get() || c >= cursor));
            self.clip_latch_met.set(reached);
            reached
        }) && self.walk_reached(world)
    }

    /// The target's compass leg has spent as many units as the capture's,
    /// for a gate held behind a walking placement ([`Self::walk`]), and the
    /// walker stands as near its walk's tile as retail's did, for a gate on
    /// a walk-to-tile's wait ([`Self::tile_walk`]); `true` for any other
    /// gate, and once the engine's leg has landed.
    fn walk_reached(&self, world: &legaia_engine_core::world::World) -> bool {
        self.walk.is_none_or(|(target, accum)| {
            if accum == FACE_LANDED {
                return !world.npc_face_leg_in_flight(target);
            }
            world
                .npc_compass_walk_accum(target)
                .is_none_or(|a| a as i16 >= accum)
        }) && self.tile_walk.is_none_or(|(target, x, z, left)| {
            let at = if target == 0xF8 {
                world
                    .player_actor_slot
                    .and_then(|p| world.actors.get(usize::from(p)))
                    .map(|a| {
                        (
                            i32::from(a.move_state.world_x),
                            i32::from(a.move_state.world_z),
                        )
                    })
            } else {
                world
                    .npc_position_for_target(target)
                    .map(|(px, pz)| (i32::from(px), i32::from(pz)))
            };
            at.is_none_or(|(px, pz)| (x - px).abs().max((z - pz).abs()) <= left)
        }) && self.face.is_none_or(|(target, accum)| {
            world
                .npc_face_leg_accum(target)
                .is_none_or(|a| a as i16 >= accum)
        })
    }

    /// The text the gate's box shows: the page up and waiting, or - for a
    /// capture caught mid-page ([`Self::typing`]) - the pager typing the same
    /// window row with at least as many units revealed, or - for a capture
    /// in another arm of the page ([`Self::pager`]) - the engine's window in
    /// the arm that mirrors it over the same rows, scrolled at least as far.
    fn text_shown(&self, d: &legaia_engine_dialog::dialog::OwnedDialogPanel) -> bool {
        // A fresh box's load behind a `0x48` collapse, still counting out the
        // gone countdown ([`PagerPhase::counter`]): the gate's own page once
        // the engine's box has collapsed and counted as far. The row table
        // still holds the page before (`urudre3_zopu_hall`, parked on Songi's
        // line at `+0x3AD` with Zopu's row `+0x39E` in the table and `20` of
        // the `0x18` count left), and met on the page that waited the
        // engine's frame showed Zopu's box still typing.
        if let Some(p) = self
            .pager
            .as_ref()
            .filter(|p| p.state == 0x02 && p.counter > 0)
        {
            return page_lead(d) == Some(self.pc)
                && d.window()
                    .is_some_and(|w| w.box_gone > 0 && w.box_gone <= p.counter);
        }
        if let Some(p) = self
            .pager
            .as_ref()
            .filter(|p| PagerPhase::is_picker(p.state))
        {
            // The menu has slid as far as retail's (the slide counts down),
            // or, for an input arm, takes input. The page under it waits
            // for the press that opens it, which is not yet the capture.
            return d.picker_slide().is_some_and(|s| {
                if p.state & 1 == 1 {
                    s.count != legaia_engine_dialog::dialog_picker_slide::SLIDE_SENTINEL
                        && i32::from(s.count) <= p.counter
                } else {
                    s.takes_input()
                }
            });
        }
        if Self::page_up(d) {
            return true;
        }
        if let Some((row, counter)) = self.typing {
            return d.window().is_some_and(|w| {
                w.phase.retail_state() == 0x0B
                    && w.rows.len() == usize::from(row) + 1
                    && w.pacer.counter >= counter
            });
        }
        let Some(p) = self.pager.as_ref() else {
            return false;
        };
        let Some(w) = d.window() else {
            return false;
        };
        match p.state {
            // A fresh box's load call: the window opens with the first line
            // already in its slot (`RowWindow::open` runs state 2's load), so
            // the first tick on the page is the nearest the engine comes.
            0x02 => true,
            // A `0x24` page's load under the held rows: the window has left
            // the press call and still shows the previous page's rows.
            0x05 => {
                w.phase != legaia_engine_dialog::dialog_window::WindowPhase::PressTurn
                    && d.window_row_leads() == p.rows
            }
            s => {
                w.phase.retail_state() == s
                    && d.window_row_leads() == p.rows
                    && (s == 0x0D || p.scrolled_as_far(w.scroll, w.speed))
            }
        }
    }

    /// Whether the engine's context for the record is on the gate's PC, at
    /// least as far into its wait - or has already executed the op there.
    /// Retail's capture is parked on the op (a halt, a wait, a walk); the
    /// engine can clear the same op inside one slice where retail held it
    /// across frames (a channel flag already up, a walk already at its
    /// tile), so the first tick past it is the nearest the engine comes.
    ///
    /// A capture parked on the record's tail - the PC right after a `0x3F`
    /// scene change (the departing scene held behind the streaming actor
    /// `FUN_8001FD44`, the record spinning on its `26 FF FF`), or a fade op
    /// before the record's terminal park - is a PC the engine runs through
    /// in the slice that retires the record, dropping its context. Such a
    /// gate is met once a context that reached the gate PC in straight-line
    /// code (no jump between its PC and the gate's) has retired, and then
    /// held while the camera glide still has more left than retail's.
    /// `map03 P2[13]` (the `son` portal cutscene, `son_arrival_from_doman`)
    /// and `kor5 P2[5]` (`kor5_post_436_organic`, on its `36` fades) end
    /// this way.
    pub fn met(&self, world: &legaia_engine_core::world::World) -> bool {
        let retired = self.context(world).is_none_or(|c| c.done);
        let (armed, passed) = self.retire_watch.get();
        let passed = passed || (armed && retired);
        self.retire_watch
            .set((self.straight_to_gate(world), passed));
        if passed
            && self
                .glide_left
                .is_none_or(|g| world.camera.state.glide_frames <= g)
        {
            return true;
        }
        let text = self.op & 0x7F < 0x20;
        // A capture with no camera mover on its lists holds a landed shot:
        // retail frees the mover (`FUN_801DC0BC`) when its glide ends. So a
        // record parked on the gate PC is met once the engine's glide has
        // landed too - `name_input_ui` is parked on the opening's `49 03`
        // one op after a 16-frame glide that lands under the prompt, and the
        // first tick on that PC is that glide's first frame.
        //
        // A text gate caught mid-page whose retail mover is still in flight
        // is met on the pager's phase alone: the box names the instant to
        // the reveal unit, the capture frame stands the glide on retail's
        // frames left (`Camera::align_glide_frames_left`), and the replay
        // pages quicker than the recorded player, so its glide runs further
        // behind the text. `juui1`'s cutscene record (flat `12`) types a
        // line at `+0x438` under a long glide: retail's reveal counter `4`
        // sat `196` frames from the glide's end, the engine's `264`, and
        // gated on both the box stood fully typed over a frame that shows
        // none. A gate just past a page's `0x48` press, the box collapsing
        // ([`PagerPhase::is_collapse`]), is the same instant:
        // `juui1_vortex_gala_box` is parked on `+0x23F` with the collapse
        // one call in, and gated on the glide the engine's box had gone
        // 22 ticks before the frame.
        let collapse = self
            .pager
            .as_ref()
            .is_some_and(|p| PagerPhase::is_collapse(p.state));
        let mid_page = (text && (self.typing.is_some() || self.pager.is_some())) || collapse;
        // The collapse also outranks a walking placement's leg: the leg is
        // one more clock the paging re-times (`juui1_vortex_gala_box` waits
        // on flat `8`'s face leg, which the engine's quicker press left
        // landing well after its box had gone).
        let clip_reached = if collapse {
            self.latch.is_none_or(|cursor| {
                world
                    .player_script_clip_cursor()
                    .is_some_and(|c| c >= cursor)
            })
        } else {
            self.latch_reached(world)
        };
        // Retail's mover credits the frame step at once (`t += DAT_1F800393`,
        // `FUN_801DC0BC`), so its frames left move in steps of the step on the
        // same game frame as the record's wait; the engine's count falls one
        // vsync at a time between them. A glide within the step of retail's
        // stands on retail's game frame, and the capture aligns it exactly
        // (`Camera::align_glide_frames_left`): `juui1_vortex_exit_flash` holds
        // `87` left on wait `36` at step `3`, the engine `90`, and gated on the
        // glide alone the wait ran to `39` and the three flying placements
        // stood `48` units past retail's.
        // Only a gate whose wait names the game frame takes the slack: on a
        // gate with no wait the glide is the clock, and met a vsync early the
        // walkers had not finished the frame (`son_field_door_hop` position
        // `1` to `.921`).
        //
        // A glide retail's mover credited on its arming frame
        // ([`Self::glide_lead`]) stands that much below the engine's count on
        // every game frame after it, so a gate with no wait meets it there.
        let glide_slack = if self.wait > 0 {
            i32::from(world.clock.frame_step.max(1)) - 1
        } else if world.clock.game_tick_live && world.clock.game_tick_fired {
            self.glide_lead.unwrap_or(0)
        } else {
            0
        };
        // A wait names its game frame by itself, and the glide's frames left
        // on that frame are retail's own history: a glide armed ahead of a
        // box runs through however long the recorded player took to press,
        // which the replay does not share, so the two clocks stand a constant
        // apart and no frame holds both. Waited out on the glide, the record
        // left the wait and ran the ops behind it (`vozz_tree_revival_return`
        // holds `60` left on wait `64` of `70` behind a paged line; the
        // engine's glide stood further back, and by the time it had `61`
        // left the `A2 09 23` past the wait had bound flat `9`'s clip `35`
        // over the `34` on screen). The capture frame stands the glide on
        // retail's frames left either way
        // (`Camera::align_glide_frames_left`).
        let wait_names_frame = self.wait > 0 && self.glide_left.is_some();
        let glide_landed = (match self.glide_left {
            Some(g) => {
                world.camera.state.glide_frames <= g + glide_slack || mid_page || wait_names_frame
            }
            // The count can run out with the mover's last step still owed to
            // the next walk; the shot is landed behind that step.
            None => world.camera.state.glide_frames <= 0 && !world.field_vm.glide_lands_next_walk,
        }) && clip_reached;
        // A box chains its `0x24` pages in one panel and holds the context's
        // PC on the first page's lead; retail's record PC steps onto each
        // page's lead on the press that turns to it, so a text gate on a
        // later page is met on that page (`concend` `P2[0]`'s `+0x73E`).
        let step = u16::from(world.clock.frame_step.max(1));
        let passed = |tl: &legaia_engine_field::cutscene_timeline::CutsceneTimeline| {
            let on_page = text
                && tl
                    .dialog
                    .as_ref()
                    .is_some_and(|d| page_lead(d) == Some(self.pc));
            // A PC the record stands on for one frame only names that frame
            // ([`arrival_frame_pc`]): the glide is not waited out there.
            let arrival =
                tl.pc == self.pc && clip_reached && arrival_frame_pc(&tl.bytecode, self.pc);
            // Retail's wait on its last frame (`wait + step` reaches the
            // target) names that frame too: the record leaves the PC on the
            // next one, so a glide still behind retail's there is never
            // waited out on it, and the gate ran on to the visited test a
            // frame past retail's, with that frame's ops already run
            // (`vozz_tree_revival_return`: the `A2 09 23` after `P2[17]`'s
            // `4A 46 00` bound flat `9`'s clip `35` before the film's first
            // frame, which retail binds on it). The seat stands the glide on
            // retail's frames left (`Camera::align_glide_frames_left`).
            let last_wait_frame = tl.pc == self.pc
                && clip_reached
                && last_wait_frame(&tl.bytecode, self.pc, self.wait, step);
            head_of(&tl.bytecode) == self.head
                && (((tl.pc == self.pc || on_page)
                    && tl.ctx.wait_accum >= self.wait
                    && (glide_landed || arrival || last_wait_frame)
                    && (!text || tl.dialog.as_ref().is_some_and(|d| self.text_shown(d))))
                    || (tl.pc != self.pc
                        && !on_page
                        && tl.visited.get(self.pc).copied().unwrap_or(false)))
        };
        if world.cutscene.timeline.as_ref().is_some_and(passed)
            || world.field_vm.helper_contexts.iter().any(passed)
        {
            return true;
        }
        // An engaged placement: the engine runs the talk on its inline
        // runner, which holds the PC on a segment's start while its box is
        // up - the same PC retail's `+0x9E` holds. A multi-page box keeps
        // the PC on its first segment and turns its pages inside the panel,
        // marking each new page's row leads visited as the page opens; a
        // gate on a later page is met once that page is on screen and
        // typed, not on the turn (`town01_tetsu_topic_prompt` is parked on
        // `+0x155`, the third page of the box `P1[10]` opens at `+0x4E`).
        if world.dialog.inline.as_ref().is_some_and(|id| {
            let on_page = id
                .panel
                .as_ref()
                .is_some_and(|p| p.row_leads().contains(&self.pc));
            !id.done
                && head_of(&id.bytecode) == self.head
                && (((id.pc == self.pc || on_page)
                    && id.ctx.wait_accum >= self.wait
                    && self.latch_reached(world)
                    && (!text || id.panel.as_ref().is_some_and(|d| self.text_shown(d))))
                    || (id.pc != self.pc
                        && !on_page
                        && id.visited.get(self.pc).copied().unwrap_or(false)))
        }) {
            return true;
        }
        engine_contexts(world).iter().any(|c| {
            matches!(c.kind, EngineContextKind::Channel(_))
                && c.head == self.head
                && !c.done
                && c.pc == self.pc
                && c.wait >= self.wait
                && self.latch_reached(world)
        })
    }

    /// The engine runs the gate's record on the timeline or a concurrent
    /// context whose PC reaches the gate PC in straight-line code: every
    /// instruction from it decodes, none is a jump or a text segment, and
    /// one ends exactly on the gate PC.
    fn straight_to_gate(&self, world: &legaia_engine_core::world::World) -> bool {
        use legaia_scene_formats::field_disasm::{InsnInfo, decode};
        let reaches = |bc: &[u8], mut pc: usize| {
            if head_of(bc) != self.head {
                return false;
            }
            for _ in 0..128 {
                if pc == self.pc {
                    return true;
                }
                if pc > self.pc {
                    return false;
                }
                let Ok(i) = decode(bc, pc) else {
                    return false;
                };
                if i.size == 0
                    || matches!(
                        i.info,
                        InsnInfo::JmpRel { .. }
                            | InsnInfo::CondJmp { .. }
                            | InsnInfo::TextSegment { .. }
                            | InsnInfo::Picker { .. }
                    )
                {
                    return false;
                }
                pc += i.size;
            }
            false
        };
        world
            .cutscene
            .timeline
            .iter()
            .filter(|tl| !tl.done)
            .map(|tl| (tl.bytecode.as_slice(), tl.pc))
            .chain(
                world
                    .field_vm
                    .helper_contexts
                    .iter()
                    .filter(|h| !h.done)
                    .map(|h| (h.bytecode.as_slice(), h.pc)),
            )
            .any(|(bc, pc)| reaches(bc, pc))
    }

    /// Seat the gate's wait on the context it met: retail's `+0x54` exactly.
    /// The gate meets a wait once the engine's accumulator reaches retail's,
    /// and the accumulator climbs by the frame step, so at step `4` it can
    /// stand up to three past retail's and the wait ran out a game frame
    /// early (`concend_field_door_hop`'s `P2[0]` `4A 78` at `+0x123`, which
    /// bound flat `8`'s clip `26` at vsync `73` against retail's `77`).
    /// Only a context standing on the gate PC whose accumulator is past
    /// retail's is touched. A harness seat.
    pub fn seat_wait(&self, world: &mut legaia_engine_core::world::World) {
        if self.wait <= 0 {
            return;
        }
        let (head, pc, wait) = (&self.head, self.pc, self.wait);
        let seat = |tl: &mut legaia_engine_field::cutscene_timeline::CutsceneTimeline| {
            if head_of(&tl.bytecode) == *head && tl.pc == pc && tl.ctx.wait_accum > wait {
                tl.ctx.wait_accum = wait;
            }
        };
        if let Some(tl) = world.cutscene.timeline.as_mut() {
            seat(tl);
        }
        for tl in world.field_vm.helper_contexts.iter_mut() {
            seat(tl);
        }
    }

    /// The pad word a gated seed holds on `tick`: from
    /// [`SCRIPT_RESUME_TICK`] on, `Cross` on every other tick while the
    /// gate's record sits in a dialog box short of the gate PC - the presses
    /// the player made to page the retail conversation to where it was
    /// captured. Neutral otherwise, and neutral once the context is on the
    /// gate PC (a capture on a box shows that box).
    pub fn advance_pad(&self, world: &legaia_engine_core::world::World, tick: u64) -> u16 {
        if tick < SCRIPT_RESUME_TICK || !tick.is_multiple_of(2) {
            return 0;
        }
        // A topic menu on the way: the player picked the option whose arm
        // leads to the capture, so steer the cursor onto the arm with the
        // last branch target at or before the gate PC and confirm it there.
        // `Cross` alone took option 0 every time (`v0_1_tetsu_dialogue_accept`
        // looped on Tetsu's first topic, short of the spar arm it is captured
        // in).
        let inline = world
            .dialog
            .inline
            .as_ref()
            .filter(|id| !id.done && head_of(&id.bytecode) == self.head);
        // A press while the menu still slides in commits it at its opening
        // cursor once the pager reads the choice: hold off until it takes
        // input.
        if inline.is_some_and(|id| id.menu_active() && !id.picker_takes_input()) {
            return 0;
        }
        if let Some(id) = inline
            && id.picker_takes_input()
            && let Some(p) = id.picker()
            && let Some(want) = (0..p.n)
                .filter_map(|i| p.jump_target(i).map(|t| (i, t)))
                .filter(|&(_, t)| t <= self.pc)
                .max_by_key(|&(_, t)| t)
                .map(|(i, _)| i)
        {
            let cur = id.picker_cursor();
            let b = match cur.cmp(&want) {
                std::cmp::Ordering::Less => legaia_engine_system::input::PadButton::Down,
                std::cmp::Ordering::Greater => legaia_engine_system::input::PadButton::Up,
                std::cmp::Ordering::Equal => legaia_engine_system::input::PadButton::Cross,
            };
            return b.mask();
        }
        // A capture whose page a press completed (`0x0D`, `0x0E`): the player
        // pressed while it typed, so the seed presses on the gate's page
        // once the engine's typing row has revealed as far as retail's had.
        if let Some(p) = self
            .pager
            .as_ref()
            .filter(|p| matches!(p.state, 0x0D | 0x0E))
            && self.panel(world).is_some_and(|d| {
                page_lead(d) == Some(self.pc)
                    && d.window().is_some_and(|w| {
                        w.phase == legaia_engine_dialog::dialog_window::WindowPhase::Typing
                            && w.pacer.counter >= p.counter
                    })
            })
        {
            return legaia_engine_system::input::PadButton::Cross.mask();
        }
        // A capture inside a picker's slide or menu: the player confirmed the
        // prompt's page, so the seed presses once that page waits on the gate.
        if self
            .pager
            .as_ref()
            .is_some_and(|p| PagerPhase::is_picker(p.state))
            && self.panel(world).is_some_and(|d| {
                page_lead(d) == Some(self.pc) && !d.menu_active() && d.is_waiting_for_input()
            })
        {
            return legaia_engine_system::input::PadButton::Cross.mask();
        }
        // A capture just past a page's press, the box collapsing: the frame
        // on screen is the display lag before the press, and shows the page
        // whole and waiting with its mark, so the recorded player let it type
        // out and stand. The replay pressed through the typing (which
        // completes a page at once) and on the page's first waiting call, and
        // the frame the lag back still typed its first row
        // (`juui1_vortex_gala_box`). Let the page type out, and hold the
        // press until it has stood longer than the lag.
        if self
            .pager
            .as_ref()
            .is_some_and(|p| PagerPhase::is_collapse(p.state))
        {
            match self.panel(world) {
                Some(d) if d.is_waiting_for_input() => {
                    let since = self.page_up_since.get().unwrap_or(tick);
                    self.page_up_since.set(Some(since));
                    if tick - since < COLLAPSE_PAGE_HOLD_TICKS {
                        return 0;
                    }
                }
                // A press while the page types completes it at once: let it
                // type out, as the frame on screen shows it whole.
                Some(_) => {
                    self.page_up_since.set(None);
                    return 0;
                }
                None => self.page_up_since.set(None),
            }
        }
        match self.context(world) {
            Some(c) if c.dialog_open && c.pc != self.pc && c.page_lead != Some(self.pc) => {
                legaia_engine_system::input::PadButton::Cross.mask()
            }
            _ => 0,
        }
    }

    /// One diagnostic line: the engine context running the gate's record and
    /// the modal timeline's parks (`LEGAIA_RC_SCRIPT_TRACE`).
    pub fn trace(&self, world: &legaia_engine_core::world::World) -> String {
        let c = self.context(world).map(|c| (c.kind, c.pc, c.wait, c.done));
        let parks = world.cutscene.timeline.as_ref().map(|tl| {
            format!(
                "walk={:?} chan={:?} player={:?} facing={} glide={} clip={:?} dialog={:?} frames={}",
                tl.walk_wait,
                tl.channel_wait,
                tl.player_wait,
                tl.npc_facings.iter().any(|f| f.slot.is_none()),
                tl.player_glide.is_some(),
                tl.player_clip_wait,
                tl.dialog.as_ref().map(|d| d.state()),
                tl.frames
            )
        });
        let player = world
            .player_actor_slot
            .and_then(|p| world.actors.get(usize::from(p)))
            .map(|a| (a.move_state.world_x, a.move_state.world_z));
        let inline = world.dialog.inline.as_ref().map(|id| {
            (
                id.pc,
                id.done,
                id.panel.is_some(),
                id.npc_slot,
                head_of(&id.bytecode) == self.head,
            )
        });
        format!(
            "{c:?} mode={:?} glide={} player={player:?} {parks:?} inline={inline:?} cur={}",
            world.mode,
            world.camera.state.glide_frames,
            world.dialog.current.is_some()
        )
    }

    /// The dialog panel of the engine context running the gate's record: an
    /// engaged talk's, else the timeline's or a concurrent context's.
    fn panel<'a>(
        &self,
        world: &'a legaia_engine_core::world::World,
    ) -> Option<&'a legaia_engine_dialog::dialog::OwnedDialogPanel> {
        if let Some(id) = world.dialog.inline.as_ref()
            && head_of(&id.bytecode) == self.head
            && let Some(p) = id.panel.as_ref()
        {
            return Some(p);
        }
        world
            .cutscene
            .timeline
            .iter()
            .chain(world.field_vm.helper_contexts.iter())
            .filter(|tl| head_of(&tl.bytecode) == self.head)
            .find_map(|tl| tl.dialog.as_ref())
    }

    /// The engine context running the gate's record, if one is live. An
    /// engaged talk (the inline runner) is preferred over the placement's
    /// idle channel on the same record.
    pub fn context(&self, world: &legaia_engine_core::world::World) -> Option<EngineContext> {
        let all = engine_contexts(world);
        let inline = all
            .iter()
            .position(|c| c.kind == EngineContextKind::Inline && c.head == self.head);
        match inline {
            Some(i) => all.into_iter().nth(i),
            None => all.into_iter().find(|c| c.head == self.head),
        }
    }
}

/// Whether a script parked on `pc` can come back to it: some jump decoded in
/// straight-line order after `pc` targets `pc` or an earlier byte. A system
/// script's per-frame loop closes that way (`map01`'s `26 84 FF` at `+0x1BD`
/// back to the `0x21` at `+0x142`), while the park after its install pass
/// (`+0x13F`) has only forward jumps ahead of it.
pub fn loops_back_to(bytecode: &[u8], pc: usize) -> bool {
    use legaia_scene_formats::field_disasm::{InsnInfo, decode};
    let mut at = pc;
    while let Ok(i) = decode(bytecode, at) {
        if i.size == 0 {
            break;
        }
        if let InsnInfo::JmpRel { target, .. } = i.info
            && target <= pc
        {
            return true;
        }
        at += i.size;
    }
    false
}

/// Whether a record parked on `pc` stands there for exactly one frame: the
/// instruction ending on `pc` is a `4A` wait and the one on it a
/// cross-context op that runs when reached (`A2` clip, `A3` seat, `AB` /
/// `AC` local flags, `B1` / `B2` channel flags).
///
/// A completed `4A` yields the slice with the PC past it, and the next slice
/// runs the op and goes on, so a capture on that PC is the frame the wait
/// ran out. A gate there that also waited for retail's glide frames left
/// let the record run on and met on the visit, sampling a slice retail had
/// not run: `conc3_mist_night_free` is parked on `P2[10]` `+0x18C5`
/// (`A3 24 7F 7F`, after `4A 0A 00`) with `23` glide frames left, and the
/// engine stood there at `26..24`, one frame of step `3` ahead of its
/// glide; met on the visit, flats `36` / `38` were parked, flat `68`
/// re-seated and flat `41` turned (`+0x18C5..+0x18DE`). The seat then
/// stands the glide on retail's frames left
/// (`Camera::align_glide_frames_left`). The dispatcher's halted-target
/// early-out (`0x801DE90C..0x801DE944`) can still hold such an op on a
/// target mid-leg, and the engine's own leg holds it the same way.
pub fn arrival_frame_pc(bc: &[u8], pc: usize) -> bool {
    use legaia_scene_formats::field_disasm::{InsnInfo, decode};
    let Some(lead) = pc.checked_sub(3) else {
        return false;
    };
    let waited = decode(bc, lead)
        .is_ok_and(|i| i.size == 3 && matches!(i.info, InsnInfo::WaitFrames { .. }));
    waited && matches!(bc.get(pc), Some(0xA2 | 0xA3 | 0xAB | 0xAC | 0xB1 | 0xB2))
}

/// Whether the `WaitFrames` at `pc` ends on the frame after one whose count
/// stands at `wait`: the frame step `step` takes the count to the op's
/// target, so the record stands on `pc` for no later frame.
pub fn last_wait_frame(bc: &[u8], pc: usize, wait: i16, step: u16) -> bool {
    use legaia_scene_formats::field_disasm::{InsnInfo, decode};
    decode(bc, pc).is_ok_and(|i| match i.info {
        InsnInfo::WaitFrames { target } => {
            wait > 0 && i32::from(wait) + i32::from(step) >= i32::from(target)
        }
        _ => false,
    })
}

/// Ticks after the seed at which a record the engine is not running is
/// resumed from its start ([`resume_record`]): the settle window, so a
/// record the scene's own entry starts (the credits' vignette driver) is
/// found running instead, and the settle-window sample stays the ungated one.
pub const SCRIPT_RESUME_TICK: u64 = crate::SETTLE_TICKS;

/// Ticks a gate past a page's press holds the page whole before the replay
/// presses: longer than the display lag, so the displayed frame shows it up.
pub const COLLAPSE_PAGE_HOLD_TICKS: u64 = 12;

/// Start the gate's record from its first opcode when no engine context runs
/// it. A capture inside a partition-2 record the card-load resume does not
/// restart - its one-shot gate flag is already set in the save, or its
/// trigger is a walk-on tile the seat does not cross - otherwise never
/// reaches the phase. The record is resolved by the flat index and checked
/// against the capture's own head bytes, installed ungated (its gate flags
/// are the ones it has already latched) as the modal cutscene timeline, or
/// as a concurrent context when another timeline holds that slot. The
/// op-`0x35` words of the arm that spawns the record, when that arm scored it
/// ([`legaia_engine_field::man_field_scripts::walk_spawn_scores`]), are
/// replayed first. Returns `true` when a context was installed.
pub fn resume_record(
    host: &mut legaia_engine_scene_host::scene_host::SceneHost,
    gate: &ScriptGate,
) -> bool {
    replay_marker_score(host, gate);
    if let Some(c) = gate.context(&host.world) {
        return match c.kind {
            EngineContextKind::Channel(i)
                if host
                    .world
                    .field_vm
                    .channels
                    .get(i)
                    .is_some_and(|c| c.object_bind) =>
            {
                touch_object(&mut host.world, gate)
            }
            EngineContextKind::Channel(_) => engage_placement(&mut host.world, gate),
            _ => false,
        };
    }
    let Some(Ok(Some(man))) = host
        .scene
        .as_ref()
        .map(|s| s.field_man_payload(&host.index))
    else {
        return false;
    };
    let Ok(mf) = legaia_scene_formats::man_section::parse(&man) else {
        return false;
    };
    let n0 = mf.header.partition_counts[0].max(0) as usize;
    let n1 = mf.header.partition_counts[1].max(0) as usize;
    let Some(idx) = usize::from(gate.flat_index).checked_sub(n0 + n1) else {
        return false;
    };
    let Some((start, pc0, len)) =
        legaia_engine_field::man_field_scripts::partition_record_span(&mf, &man, 2, idx)
    else {
        return false;
    };
    if !man
        .get(start..start + len)
        .is_some_and(|body| body.starts_with(&gate.head))
    {
        return false;
    }
    // The arm that spawns the record may have scored it: replay that arm's
    // track words first, since the resume starts the record without it.
    roll_back_run_latches(&mut host.world, &man[start..start + len], gate.pc);
    if let Some(score) = legaia_engine_field::man_field_scripts::walk_spawn_scores(&mf, &man)
        .into_iter()
        .find(|s| u16::from(s.global_index) == gate.flat_index)
    {
        host.world.replay_field_bgm_words(&score.words);
    }
    let world = &mut host.world;
    if world.cutscene_timeline_active() {
        world.field_vm.helper_contexts.push(
            legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(
                man[start..start + len].to_vec(),
                pc0,
            ),
        );
        true
    } else {
        world.install_cutscene_timeline_record(&mf, &man, 2, idx, false)
    }
}

/// Replay the track a finished spawned record left sounding, when the gate's
/// record runs after it ([`legaia_engine_field::man_field_scripts::MarkerScore`]).
///
/// The gate's record must start no track of its own on its linear way to the
/// gate PC and must test one of the flags the spawned record raises; the save
/// must hold that flag up and the spawn's marker down - the spawned record
/// ran to its end in this visit. `vozz` `P1[7]`, the Genesis Tree touch, tests
/// `0x2B6`, which only `P2[14]` raises, and `P2[14]` swaps to `2025`: the
/// card-load entry over the same flags starts `2004`, so without this the
/// touch states hold the wrong word. A word already equal is left alone.
fn replay_marker_score(
    host: &mut legaia_engine_scene_host::scene_host::SceneHost,
    gate: &ScriptGate,
) {
    use legaia_scene_formats::field_disasm::{FlagKind, InsnInfo, LinearWalker};
    let Some(Ok(Some(man))) = host
        .scene
        .as_ref()
        .map(|s| s.field_man_payload(&host.index))
    else {
        return;
    };
    let Ok(mf) = legaia_scene_formats::man_section::parse(&man) else {
        return;
    };
    let n0 = mf.header.partition_counts[0].max(0) as usize;
    let n1 = mf.header.partition_counts[1].max(0) as usize;
    let flat = usize::from(gate.flat_index);
    let (partition, index) = if flat < n0 {
        (0, flat)
    } else if flat < n0 + n1 {
        (1, flat - n0)
    } else {
        (2, flat - n0 - n1)
    };
    let Some((start, pc0, len)) =
        legaia_engine_field::man_field_scripts::partition_record_span(&mf, &man, partition, index)
    else {
        return;
    };
    let Some(body) = man.get(start..start + len) else {
        return;
    };
    if !body.starts_with(&gate.head) {
        return;
    }
    let mut tested = Vec::new();
    for i in LinearWalker::new(body, pc0).flatten() {
        if i.pc >= gate.pc {
            break;
        }
        match i.info {
            InsnInfo::Bgm { sub_op: 1 | 9, .. } => return,
            InsnInfo::SystemFlag {
                kind: FlagKind::Test,
                idx,
                ..
            } => tested.push(idx),
            _ => {}
        }
    }
    let world = &mut host.world;
    let Some(score) = legaia_engine_field::man_field_scripts::walk_marker_scores(&mf, &man)
        .into_iter()
        .find(|s| {
            usize::from(s.global_index) != flat
                && !world.system_flag_test(s.marker)
                && s.raises
                    .iter()
                    .any(|&f| tested.contains(&f) && world.system_flag_test(f))
        })
    else {
        return;
    };
    let id = score.words.first().map(|&(id, _)| id);
    if id.is_none() || host.bgm_track_word == id {
        return;
    }
    // The spawned record's swap committed and installed long before the
    // capture: replay its select and commit as the plain start they amount
    // to, inside a field-init window so the poller's settle and read are
    // spent, and the track sounds at the seed rather than a swap later.
    let mut words = score.words;
    if let Some(at) = words.iter().position(|&(_, sub)| sub == 0xA)
        && words[0].1 == 9
    {
        words.remove(at);
        words[0].1 = 1;
    }
    host.world.open_battle_return_field_init();
    host.world.replay_field_bgm_words(&words);
}

/// Engage the placement whose interaction record is the gate's: the talk
/// the retail player opened. Retail's capture holds a placement context with
/// the engaged bit up (`+0x10 & 0x100`, raised only by a touch); the engine
/// keeps the placement's idle body on a channel and runs a talk on its
/// inline runner, opened by the interaction probe's own dispatch
/// ([`legaia_engine_core::world::World::trigger_field_interact`]). Without
/// this the gate's record sits on its idle channel for the whole deadline
/// and the frame shows the room with no conversation in it.
fn engage_placement(world: &mut legaia_engine_core::world::World, gate: &ScriptGate) -> bool {
    if world.dialog.inline.is_some() || world.dialog.current.is_some() {
        return false;
    }
    let mut slots: Vec<u8> = world
        .npcs
        .dialog_prologue
        .iter()
        .filter(|(_, rec)| head_of(&rec.body) == gate.head)
        .map(|(slot, _)| *slot)
        .collect();
    slots.sort_unstable();
    let Some(&slot) = slots.first() else {
        return false;
    };
    if let Some(body) = world
        .npcs
        .dialog_prologue
        .iter()
        .find(|(s, _)| **s == slot)
        .map(|(_, rec)| rec.body.to_vec())
    {
        roll_back_run_latches(world, &body, gate.pc);
        // A talk the capture holds past a fight it staged resumes where that
        // fight's talk ended, not at the record's entry.
        if let Some(pc) = post_battle_resume(&body, gate.pc)
            && let Some(rec) = world.npcs.dialog_prologue.get_mut(&slot)
        {
            rec.entry_pc = pc;
        }
    }
    world.trigger_field_interact(0, slot);
    true
}

/// Touch the placed object whose record is the gate's: the partition-0
/// object retail's player walked into, its record engaged on the touched
/// actor (`FUN_801D5B5C` raises `+0x10 |= 0x100`). The engine holds the
/// object's idle body on its object-bind channel and runs a touch on the
/// inline runner with a prop binding
/// ([`legaia_engine_core::world::World::start_prop_interaction`]); the
/// seat stands the player where retail's stood, so no movement contact posts
/// the touch. `tower_field_walk` is caught in the lift's record `P0[17]` at
/// `+0xF4`, the player's walk onto the platform (`C7 F8 1F 0F 02`) landed.
fn touch_object(world: &mut legaia_engine_core::world::World, gate: &ScriptGate) -> bool {
    if world.dialog.inline.is_some() || world.dialog.current.is_some() {
        return false;
    }
    let mut anchors: Vec<(u8, u8)> = world
        .props
        .bank
        .props
        .iter()
        .filter(|(_, p)| {
            p.record == usize::from(gate.flat_index) && head_of(&p.record_body) == gate.head
        })
        .map(|(&a, _)| a)
        .collect();
    anchors.sort_unstable();
    let Some(&anchor) = anchors.first() else {
        return false;
    };
    if let Some(body) = world
        .props
        .bank
        .props
        .get(&anchor)
        .map(|p| p.record_body.to_vec())
    {
        roll_back_run_latches(world, &body, gate.pc);
    }
    world.start_prop_interaction(anchor)
}

/// The PC a placement's talk resumes at when the capture is past a fight the
/// talk staged: the byte after the `0x21` that ends the talk on a scripted
/// battle (`3E FF <row>`, `21`), when the linear walk from it reaches the gate
/// PC with no other talk end on the way. Retail's talk and the placement are
/// one context (`actor[+0x9E]`): the talk ends on that `0x21` with the PC
/// past it, the fight runs, and the engagement after it resumes there.
/// `town01` `P1[10]` stages the sparring fight at `+0x7F7` and ends on the
/// `21` at `+0x7FA`; `v0_1_post_battle_tetsu_town` is captured on "You did
/// well." at `+0x804`, which a talk opened from the entry only reaches
/// through the fight. `None` for every other gate.
pub fn post_battle_resume(body: &[u8], gate_pc: usize) -> Option<usize> {
    use legaia_scene_formats::field_disasm::decode;
    for start in 0..gate_pc.min(64) {
        let mut pc = start;
        let mut prev_op = None;
        let mut resume = None;
        while pc < gate_pc {
            let Ok(i) = decode(body, pc) else { break };
            if i.size == 0 {
                break;
            }
            if i.opcode == 0x21 && i.extended.is_none() {
                resume = (prev_op == Some(0x3E)).then_some(pc + i.size);
            }
            prev_op = Some(i.opcode);
            pc += i.size;
        }
        if pc == gate_pc {
            return resume;
        }
    }
    None
}

/// The system flags a record set on its way to `gate_pc`: every `0x5x` SET
/// in the straight-line run that ends on the gate PC, from the last
/// branching instruction before it (a jump, a picker, a system-flag test).
/// Retail executed that run to stand where it was captured, so those
/// latches are the record's own and are already in the state's flags. A
/// replay from the first opcode tests them and takes the other arm:
/// `town0c` P1[21] (Nene's "Bees!" beat before the Queen Bee ambush) sets
/// `0x5C1` at `+0x7A`, and with it already up the replay branched at
/// `+0x76` straight to the battle, past the shot `rim_elm_queen_bee_battle`
/// is captured on. `body` is in the gate's frame (the record's script
/// start at offset 0).
pub fn run_latches(body: &[u8], gate_pc: usize) -> Vec<u16> {
    use legaia_scene_formats::field_disasm::{FlagKind, InsnInfo, decode};
    for start in 0..gate_pc.min(64) {
        let mut pc = start;
        let mut run: Vec<u16> = Vec::new();
        let mut ok = false;
        while pc < gate_pc {
            let Ok(i) = decode(body, pc) else { break };
            if i.size == 0 {
                break;
            }
            match i.info {
                InsnInfo::JmpRel { .. }
                | InsnInfo::CondJmp { .. }
                | InsnInfo::Picker { .. }
                | InsnInfo::SystemFlag {
                    kind: FlagKind::Test,
                    ..
                } => run.clear(),
                InsnInfo::SystemFlag {
                    kind: FlagKind::Set,
                    idx,
                    ..
                } => run.push(idx),
                _ => {}
            }
            pc += i.size;
            ok = pc == gate_pc;
        }
        if ok {
            return run;
        }
    }
    Vec::new()
}

/// The items a record gives (op `0x39`) on its way to `gate_pc`, in the same
/// straight-line run [`run_latches`] reads: retail executed those grants to
/// stand where it was captured, so the state's bag already holds them, and a
/// replay grants them a second time. `town01` `P1[10]`'s spar arm gives item
/// `119` at `+0x7A6`, ahead of the line `v0_1_tetsu_dialogue_accept` is
/// captured on.
pub fn run_grants(body: &[u8], gate_pc: usize) -> Vec<u8> {
    use legaia_scene_formats::field_disasm::{FlagKind, InsnInfo, decode};
    for start in 0..gate_pc.min(64) {
        let mut pc = start;
        let mut run: Vec<u8> = Vec::new();
        let mut ok = false;
        while pc < gate_pc {
            let Ok(i) = decode(body, pc) else { break };
            if i.size == 0 {
                break;
            }
            match i.info {
                InsnInfo::JmpRel { .. }
                | InsnInfo::CondJmp { .. }
                | InsnInfo::Picker { .. }
                | InsnInfo::SystemFlag {
                    kind: FlagKind::Test,
                    ..
                } => run.clear(),
                InsnInfo::GiveItem { item_id } => run.push(item_id),
                _ => {}
            }
            pc += i.size;
            ok = pc == gate_pc;
        }
        if ok {
            return run;
        }
    }
    Vec::new()
}

/// Clear [`run_latches`] and take back [`run_grants`] before a record is
/// replayed toward the gate.
fn roll_back_run_latches(
    world: &mut legaia_engine_core::world::World,
    body: &[u8],
    gate_pc: usize,
) {
    for idx in run_latches(body, gate_pc) {
        world.system_flag_clear(idx);
    }
    for id in run_grants(body, gate_pc) {
        let bag = &mut world.party.inventory;
        match bag.get(&id).copied() {
            Some(n) if n > 1 => {
                bag.insert(id, n - 1);
            }
            Some(_) => {
                bag.remove(&id);
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cross_context_op_behind_a_wait_is_an_arrival_frame() {
        // B8 24 84 0A (turn), 4A 0A 00 (wait), A3 24 7F 7F (seat): the seat
        // is reached on the frame the wait runs out.
        let body = [
            0xB8, 0x24, 0x84, 0x0A, 0x4A, 0x0A, 0x00, 0xA3, 0x24, 0x7F, 0x7F,
        ];
        assert!(arrival_frame_pc(&body, 7));
        // The wait itself, and a seat behind a turn rather than a wait, park.
        assert!(!arrival_frame_pc(&body, 4));
        let body = [0xB8, 0x24, 0x84, 0x0A, 0xA3, 0x24, 0x7F, 0x7F];
        assert!(!arrival_frame_pc(&body, 4));
        // A walk wait behind a wait parks for the walk.
        let body = [0x4A, 0x0A, 0x00, 0xB3, 0x24, 0x0A];
        assert!(!arrival_frame_pc(&body, 3));
    }

    #[test]
    fn a_gate_on_a_cross_context_op_names_its_pass() {
        let on = |s: &str| {
            ScriptGate::from_env(s)
                .expect("gate")
                .waits_on_another_actor()
        };
        assert!(on("90:a32c7f7f:6341:0:163"));
        assert!(!on("93:4c534624:279:3:74"), "a camera wait");
    }

    #[test]
    fn a_wait_one_step_short_of_its_target_is_its_last_frame() {
        // 4A 46 00: seventy frames, as `vozz` `P2[17]` `+0x24B` holds it.
        let body = [0x4A, 0x46, 0x00, 0x36, 0x00, 0x80, 0x0D, 0x02];
        assert!(last_wait_frame(&body, 0, 68, 2));
        assert!(!last_wait_frame(&body, 0, 66, 2));
        assert!(last_wait_frame(&body, 0, 67, 3));
        // No count yet, and a PC that is not a wait, name no last frame.
        assert!(!last_wait_frame(&[0x4A, 0x02, 0x00], 0, 0, 2));
        assert!(!last_wait_frame(&body, 3, 68, 2));
    }

    #[test]
    fn run_latches_are_the_sets_after_the_last_branch() {
        // 75 C1 05 00 (test 0x5C1 -> +5), 55 C2 (set 0x5C2, behind the
        // test), 26 02 00 (jump), 55 C1 (set 0x5C1), 4A 10 00 (wait), gate.
        let body = [
            0x75, 0xC1, 0x05, 0x00, 0x55, 0xC2, 0x26, 0x02, 0x00, 0x55, 0xC1, 0x4A, 0x10, 0x00,
        ];
        assert_eq!(run_latches(&body, 14), vec![0x5C1]);
        assert_eq!(run_latches(&body, 11), vec![0x5C1]);
        assert!(run_latches(&body, 9).is_empty());
    }

    #[test]
    fn run_grants_are_the_gives_after_the_last_branch() {
        // 39 05 (give 5, behind the jump), 26 02 00 (jump), 39 77 (give
        // 119), 4A 10 00 (wait), gate.
        let body = [0x39, 0x05, 0x26, 0x02, 0x00, 0x39, 0x77, 0x4A, 0x10, 0x00];
        assert_eq!(run_grants(&body, 10), vec![0x77]);
        assert!(run_grants(&body, 5).is_empty());
    }

    /// A gate past a talk's `3E` / `21` fight boundary resumes after the
    /// `21`; a later `21` with no fight before it cancels that.
    #[test]
    fn a_post_battle_gate_resumes_past_the_fight_end() {
        // 4A 10 00 | 3E FF 04 | 21 | 52 0C | <gate>
        let body = [0x4A, 0x10, 0x00, 0x3E, 0xFF, 0x04, 0x21, 0x52, 0x0C, 0x24];
        assert_eq!(post_battle_resume(&body, 9), Some(7));
        // 4A 10 00 | 3E FF 04 | 21 | 21 | <gate>
        let body = [0x4A, 0x10, 0x00, 0x3E, 0xFF, 0x04, 0x21, 0x21, 0x24];
        assert_eq!(post_battle_resume(&body, 8), None);
        // No fight at all.
        assert_eq!(post_battle_resume(&[0x4A, 0x10, 0x00, 0x24], 3), None);
    }

    #[test]
    fn a_loop_park_is_told_from_an_install_park() {
        // 21 | 26 03 00 (-> +5) | 21 | 25 | 26 FD FF (-> +4)
        let body = [0x21, 0x26, 0x03, 0x00, 0x21, 0x25, 0x26, 0xFD, 0xFF];
        // Parked after the install `21`: every jump ahead lands past it.
        assert!(!loops_back_to(&body, 1));
        // Parked after the loop's `21`: the tail jump comes back.
        assert!(loops_back_to(&body, 5));
    }

    #[test]
    fn a_script_gate_round_trips_through_its_env_form() {
        let g = ScriptGate {
            glide_lead: None,
            flat_index: 13,
            head: vec![0x0C, 0x83, 0x47, 0x00, 0xFF],
            pc: 1063,
            wait: 48,
            op: 0x4A,
            glide_left: None,
            retire_watch: std::cell::Cell::new((false, false)),
            system_pc: Some(159),
            resumed_early: std::cell::Cell::new(false),
            page_up_since: std::cell::Cell::new(None),
            typing: None,
            pager: None,
            latch: None,
            clip_latch: None,
            clip_latch_met: std::cell::Cell::new(false),
            walk: None,
            tile_walk: None,
            face: None,
        };
        assert_eq!(ScriptGate::from_env(&g.to_env()), Some(g.clone()));
        let led = ScriptGate {
            glide_left: Some(572),
            glide_lead: Some(4),
            ..g.clone()
        };
        assert_eq!(ScriptGate::from_env(&led.to_env()), Some(led));
        let g = ScriptGate {
            glide_left: Some(277),
            typing: Some((1, 15)),
            latch: Some(-3),
            clip_latch: Some((0x28, 12, 96)),
            walk: Some((59, 8)),
            tile_walk: Some((0xF8, 5952, 5952, 544)),
            ..g
        };
        assert_eq!(ScriptGate::from_env(&g.to_env()), Some(g.clone()));
        let turning = ScriptGate {
            face: Some((64, 6)),
            ..g.clone()
        };
        assert_eq!(
            ScriptGate::from_env(&turning.to_env()),
            Some(turning.clone())
        );
        assert!(turning.takes_displayed_frame());
        let g = ScriptGate {
            typing: None,
            pager: Some(PagerPhase {
                state: 0x0C,
                rows: vec![0xC33, 0xC3C, 0xC5A],
                scroll: -144,
                counter: 0,
                speed: 0x24,
            }),
            ..g
        };
        assert_eq!(ScriptGate::from_env(&g.to_env()), Some(g.clone()));
        let g = ScriptGate {
            pager: Some(PagerPhase {
                state: 0x0D,
                rows: Vec::new(),
                scroll: 0,
                counter: 7,
                speed: 0x24,
            }),
            ..g
        };
        assert_eq!(ScriptGate::from_env(&g.to_env()), Some(g.clone()));
        // A picker arm carries the slide count as its counter: the slide arm
        // takes the displayed frame, the input arm its own.
        let slide = ScriptGate {
            latch: None,
            clip_latch: None,
            walk: None,
            tile_walk: None,
            pager: Some(PagerPhase {
                state: 0x17,
                rows: vec![0x4C8],
                scroll: 0,
                counter: 12,
                speed: 0x24,
            }),
            ..g.clone()
        };
        assert_eq!(ScriptGate::from_env(&slide.to_env()), Some(slide.clone()));
        assert!(slide.takes_displayed_frame());
        let input = ScriptGate {
            pager: Some(PagerPhase {
                state: 0x18,
                counter: 0,
                ..slide.pager.clone().unwrap()
            }),
            ..slide
        };
        assert!(!input.takes_displayed_frame());
        assert!(PagerPhase::applies(0x11) && PagerPhase::applies(0x18));
        assert!(!PagerPhase::applies(0x19) && !PagerPhase::applies(0x10));
        assert_eq!(ScriptGate::from_env(&g.to_env()), Some(g));
        // Two 3-vsync calls of the arm 0x0F: -168 on a skipped page, -162 on
        // the replay's, and one call is not two.
        let away = PagerPhase {
            state: 0x0F,
            rows: Vec::new(),
            scroll: -168,
            counter: 0,
            speed: 0x25,
        };
        assert!(away.scrolled_as_far(-162, 0x24) && away.scrolled_as_far(-168, 0x25));
        assert!(!away.scrolled_as_far(-81, 0x24) && !away.scrolled_as_far(-84, 0x25));
        assert_eq!(ScriptGate::from_env("13:0c8:1:2:74"), None);
        assert_eq!(ScriptGate::from_env("13:0c83:1:2"), None);
    }
}
