//! Field dialogue state: the simplified dialog panel, the inline field-VM dialogue runner and the interact / talk latches.
//!
//! One subsystem's state, held as a unit on the composite `World`.
//! Fields keep their retail provenance notes.

/// Field dialogue state: the simplified dialog panel, the inline field-VM dialogue runner and the interact / talk latches.
#[derive(Debug)]
pub struct DialogState {
    /// Active dialog request - populated by the field-VM op 0x3F handler,
    /// cleared by the engine after the user dismisses the box. The MES
    /// renderer reads `text_id` + `inline`; the world-coords + depth feed
    /// the box placement.
    pub current: Option<DialogRequest>,
    /// The staged mode switch `4C 53` / `4C 54` step (`FUN_801D65D8`).
    pub mode_switch: legaia_engine_vm::field::dispatch_leaves::FieldModeSwitch,
    /// Active 3-actor talk session (field-VM op `0x43` sub-2; retail talk
    /// controller from `FUN_801D2D38`). Refreshed on every sub-2
    /// instruction; the paired system flag `0xD` is the retail talk-active
    /// lock. See [`ThreeActorTalk`].
    pub three_actor_talk: Option<ThreeActorTalk>,
    /// Host-latched "switch character" request for the active three-actor
    /// talk - the engine input standing in for retail's pad-derived word
    /// `_DAT_8007B874` bit `0x80` (the request route of `FUN_801D27E0`'s
    /// state-0 arm gate). Hosts latch it from their pad handler via
    /// `World::request_talk_leader_switch`; the controller poll
    /// (`World::tick_three_actor_talk`) consumes it on its next state-0
    /// frame and drops it when no talk is live.
    pub talk_switch_requested: bool,
    /// Last `field_interact` request. Cleared by the engine when handled
    /// (set to `None`).
    pub last_field_interact: Option<(u8, u8)>,
    /// The interaction-prologue record for the dialogue `World::trigger_field_interact`
    /// most recently opened (taken by `World::drive_inline_dialogue` when it
    /// starts the runner). `None` when the opened NPC has no prologue record.
    pub active_inline_prologue: Option<crate::man_field_scripts::InlineDialogPrologue>,
    /// While `World::step_inline_dialogue` is stepping the field VM over an
    /// NPC's interaction record, this carries that NPC's placement slot so the
    /// `0x4C 0x51` NPC-run host hook can route the walk to the right actor
    /// (the engine's stand-in for retail's per-actor script context pointer).
    pub stepping_inline_npc: Option<u8>,
    /// `true` while `World::step_inline_dialogue` steps the field VM over a
    /// talk's record (the runner holds the talk out of `World::dialog.inline`
    /// meanwhile, so that slot reads empty). The `4C 54` host reads it: under
    /// the runner the op is retail's bare mode-switch poll, and the runner
    /// pages and dismisses the box itself.
    pub stepping_inline: bool,
    /// `true` while `World::step_prop_interaction` steps a touched object's
    /// record, which it holds out of `World::dialog.inline` the same way.
    pub stepping_prop: bool,
    /// The placement slot `World::trigger_field_interact` most recently
    /// opened a dialogue for; consumed by `World::drive_inline_dialogue` so
    /// the inline runner knows which NPC its record belongs to.
    pub active_inline_slot: Option<u8>,
    /// Per-tick guard: set when a Cross/Circle press is consumed by a field
    /// dialogue open or dismiss this tick, so the script's `0x4C` dialog poll
    /// and the interaction probe can't both act on the same edge (double
    /// open/dismiss). Reset at the top of each [`legaia_engine_mode::mode::SceneMode::Field`] tick.
    pub input_consumed: bool,
    /// A running inline interaction script driven through the field VM (the
    /// faithful dialogue path). Opt-in alternative to the simplified
    /// [`DialogState::current`] / `OwnedDialogPanel` path: it *executes* the
    /// prologue flag tests, branch flag-sets, and scene changes between text
    /// boxes. See [`crate::inline_dialogue`] and `World::step_inline_dialogue`.
    pub inline: Option<crate::inline_dialogue::InlineDialogue>,
    /// The pager's automatic-press countdown `_DAT_80073F00`: field-VM op
    /// `4C 89` writes it, and a box page waiting for confirm counts it down
    /// by the frame step and presses for the player when it runs out
    /// ([`legaia_engine_dialog::dialog::OwnedDialogPanel::tick_at_auto`]). `<= 0` is idle.
    pub auto_press: i16,
    /// The cursor sprite primitive's per-kind frame / timer state
    /// (`0x801C6000..0x801C6020`, [`legaia_engine_dialog::cursor_sprite`]) the pager's page
    /// mark and option hand animate on. Global in retail, so it outlives a
    /// box: the next page at the same height carries the mark's phase on.
    pub cursor_sprites: legaia_engine_dialog::cursor_sprite::CursorSprites,
    /// The pager's collapse and rest between two boxes, stepped once a game
    /// frame ([`legaia_engine_dialog::dialog_window::PagerRest`]).
    pub pager_rest: legaia_engine_dialog::dialog_window::PagerRest,
    /// The box [`Self::pager_rest`] is collapsing, as its press left it: its
    /// rows draw on the press's frame and the empty box folds after that,
    /// whether or not the talk that owned it is still running. `None` when no
    /// box is closing, or when a screen took the pager's place mid-fold.
    pub closing_box: Option<legaia_engine_dialog::dialog::OwnedDialogPanel>,
    /// The frame's pager call was the rest's: no box loads or types on it.
    pub pager_rest_blocks: bool,
    /// A page-mark frame seated over the engine's own
    /// (`World::seat_page_mark_frame`); `None` outside the
    /// retail comparison's capture frame.
    pub page_mark_seat: Option<u8>,
    /// The next reading box's row capacity `_DAT_801F2740`, as field-VM op
    /// `4C E0 <n>` (`n` in `1..100`) set it; `3` otherwise. A box takes it
    /// when it opens and the pager's reset stores `3` again, so it lasts one
    /// box ([`legaia_engine_dialog::dialog::OwnedDialogPanel::set_window_format`]).
    pub window_rows: u8,
    /// The instant-page latch `_DAT_801F2744` (op `4C E0 00`): the next box
    /// loads its page whole.
    pub window_instant: bool,
    /// The option-cursor preset `*(DAT_801C6EA4 + 0xE)`: op `4C E0 <n>` with
    /// `n >= 100` stores `n - 100`. Every line load copies it into the
    /// cursor `+0xC` and zeroes it (`FUN_80039B7C`, `0x80039F88..0x80039F98`),
    /// so a picker opens on the preset row once and on row 0 after that.
    pub picker_cursor_preset: u16,
    /// `DAT_80073F02`, the script runner's **yielded** latch: `FUN_80039B7C`
    /// stores `1` when a context it steps parks on a yield (state 1 -> 2,
    /// `0x80039FE4`), and the release at modal depth `0` turns it into the
    /// `0x10`-frame pad hold `_DAT_8007B6B4` and clears it
    /// (`0x80039D44..0x80039D60`, `0x80039F1C..0x80039F34`). Global in
    /// retail, so it outlives a scene change.
    pub script_yield_latch: bool,
    /// Whether a script context held the player at the end of the last
    /// tick - the edge `World::tick_script_release_hold` reads its release
    /// off.
    pub script_engaged_prev: bool,
    /// The scene control block's touch hold `*(DAT_801C6EA4) + 0x62`. The
    /// dialog SM `FUN_80039B7C` stores `0x20` each time it walks a talker's
    /// cursor past text a box has shown (`0x80039C78..0x80039C88`), the
    /// player tick takes the frame step off it before its walk gate
    /// (`FUN_801D1344`, `0x801D1668..0x801D1690`, floored at `0`), and the pad
    /// controller skips both its walk-touch post and its interact probe while
    /// it is up (`FUN_801D01B0`, `0x801D07EC..0x801D07FC`). So a Cross in the
    /// half second after a talk's last page talks to no one, and the talker's
    /// stream resumes first. The scene reset `FUN_8003A024` zeroes it
    /// (`0x8003A0B4`).
    pub touch_hold: u8,
    /// The reading box's register, `*(DAT_801C6EA4) + 0x10 / +0x12 / +0x14`:
    /// the frame style and the box origin the pager draws from. See
    /// [`DialogBoxRegister`].
    pub box_register: DialogBoxRegister,
}

/// The reading box's three halfwords in the scene control block: the frame
/// style `+0x10` and the box origin `+0x12` / `+0x14`.
///
/// The scene reset `FUN_8003A024` stores `0` / `0x26` / `0x10`
/// (`0x8003A070..0x8003A09C`), field-VM op `0x4F` stores its three operand
/// bytes zero-extended (`0x801E0C0C..0x801E0C38`), and the pager
/// `FUN_801D84D0` is the one reader: its rows draw from `(+0x12, +0x14)`
/// (`0x801D96B0`, `0x801D9798`), its clip band and page mark hang off `+0x14`
/// (`0x801D9894`, `0x801D984C`) and its frame is `FUN_8002C69C(+0x12, +0x14,
/// 0xF4, ..)` in the skin the style picks (`0x801D9950..0x801D9A00`). A
/// script moves the box for a caption and puts it back with `4F 00 26 10`:
/// the opening's cards are `4F 01 38 5A`, frameless text mid-screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogBoxRegister {
    /// `+0x10` - the frame style.
    pub style: u16,
    /// `+0x12` - the box origin's X.
    pub x: u16,
    /// `+0x14` - the box origin's Y.
    pub y: u16,
}

/// The window skin `FUN_80034B6C` stages for the default reading box: widget
/// record `0x61`, the translucent gradient (`li t1,0x61` at `0x801D99B8`).
pub const DIALOG_BOX_SKIN: u16 = 0x61;

impl DialogBoxRegister {
    /// What the scene reset `FUN_8003A024` stores.
    pub const SCENE_RESET: Self = Self {
        style: 0,
        x: 0x26,
        y: 0x10,
    };

    /// Op `0x4F`'s store: three bytes, zero-extended.
    ///
    /// PORT: FUN_801DE840 (0x801E0C0C..0x801E0C38, op `0x4F`)
    pub fn write(&mut self, style: u8, x: u8, y: u8) {
        *self = Self {
            style: u16::from(style),
            x: u16::from(x),
            y: u16::from(y),
        };
    }

    /// The widget record the pager stages for its frame, `None` when it
    /// draws no frame: style `1` skips the emitter, `0` stages the reading
    /// box's own record `0x61`, `2` stages record `0`, and any other value
    /// is itself the record.
    ///
    /// PORT: FUN_801D84D0 (0x801D9958..0x801D99C4, the frame's style word)
    pub fn frame_skin(&self) -> Option<u16> {
        match self.style {
            1 => None,
            0 => Some(DIALOG_BOX_SKIN),
            2 => Some(0),
            n => Some(n),
        }
    }

    /// Whether the box is a caption a script composed on the screen rather
    /// than a message window: any style but the reading box's own and its
    /// one-shot sibling. The disc's are the title cards (`4F 01 38 5A`,
    /// `4F 01 58 58`, `4F 01 24 98`) and the ending's closing card
    /// (`4F 0B 26 50`).
    pub fn is_caption(&self) -> bool {
        !matches!(self.style, 0 | 2)
    }

    /// The pager drew its frame: style `2` is spent and reads `0` from the
    /// next frame on (`sh zero,0x10(v1)` at `0x801D9A00`).
    ///
    /// PORT: FUN_801D84D0 (0x801D99E8..0x801D9A00)
    pub fn frame_drawn(&mut self) {
        if self.style == 2 {
            self.style = 0;
        }
    }
}

impl Default for DialogBoxRegister {
    fn default() -> Self {
        Self::SCENE_RESET
    }
}

/// The touch hold the dialog SM stores as it walks past shown text
/// (`li v0,0x20` / `sb v0,0x62(v1)` at `0x80039C80..0x80039C88`).
pub const TEXT_TOUCH_HOLD: u8 = 0x20;

impl DialogState {
    /// A press dispatched `held`: when it stored state `9`, the pager folds
    /// the box shut from its next call on.
    ///
    /// REF: FUN_801D84D0 (0x801D920C, 0x801D92A4..0x801D92F0)
    pub fn close_box(&mut self, held: &crate::inline_dialogue::HeldBox) {
        if held.collapses {
            self.pager_rest.collapse();
            self.closing_box = Some(held.panel.clone());
        }
    }

    /// One pager call of the collapse and the rest behind it.
    pub fn step_pager_rest(&mut self, frame_step: u8) {
        self.pager_rest_blocks = self.pager_rest.call(frame_step);
        if self.pager_rest.box_ramp().is_none() {
            self.closing_box = None;
        }
    }

    pub fn new() -> Self {
        Self {
            current: None,
            mode_switch: Default::default(),
            three_actor_talk: None,
            talk_switch_requested: false,
            last_field_interact: None,
            active_inline_prologue: None,
            stepping_inline_npc: None,
            stepping_inline: false,
            stepping_prop: false,
            active_inline_slot: None,
            input_consumed: false,
            inline: None,
            auto_press: 0,
            cursor_sprites: Default::default(),
            pager_rest: Default::default(),
            closing_box: None,
            pager_rest_blocks: false,
            page_mark_seat: None,
            window_rows: legaia_engine_dialog::dialog_window::WINDOW_ROWS as u8,
            window_instant: false,
            picker_cursor_preset: 0,
            script_yield_latch: false,
            script_engaged_prev: false,
            touch_hold: 0,
            box_register: DialogBoxRegister::SCENE_RESET,
        }
    }
}

impl Default for DialogState {
    fn default() -> Self {
        Self::new()
    }
}

/// Active 3-actor talk session - the engine mirror of the talk-controller
/// actor `FUN_801D2D38` spawns from pool `0x801F22C4` for field-VM op
/// `0x43` sub-2 (three-way cutscene conversations).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ThreeActorTalk {
    /// The three participant ids from the instruction (retail resolves them
    /// through the actor-list walk `FUN_8003C83C` and stores the pointers at
    /// controller `+0x80/+0x84/+0x88`).
    pub actor_ids: [u8; 3],
    /// Controller script id (retail `+0x50` from the instruction's u16).
    pub script_id: u16,
    /// The instruction's record byte: the **global** index of the record
    /// every leader swap spawns (not a duration, whatever the field name).
    /// Retail stores `arg - a - b` at controller `+0x72`, where `(a, b)` is
    /// the scene-MAN header pair read via `FUN_8003D064(_DAT_8007B898 +
    /// 0x22)` - the first two partition counts - and the swap's
    /// `FUN_8003BDE0(x, z, +0x72, 1)` adds them back, so the engine keeps
    /// the raw operand and queues it as an op-`0x44` spawn.
    pub duration: u8,
    /// Positions + headings of the three participants captured when the
    /// talk armed. Retail: the controller SM's state 0 (`FUN_801D27E0`)
    /// writes the 3-record table at `0x800845E4`; a re-arm while the talk
    /// flag is up restores from it (`FUN_801D2D38`'s else-branch loop).
    pub saved: [Option<((i16, i16), i16)>; 3],
    /// Story-party actor slots as they stood BEFORE the first arm collapsed
    /// the list to its leader (`FUN_801D2D38`'s `count = 1, ids =
    /// [leader, 0, 0, 0]` stores). Only the first [`Self::saved_party_len`]
    /// entries are meaningful. Retail rebuilds the party through the scene
    /// script's own party ops after the talk; the engine restores this
    /// snapshot when the talk lock (system flag `0xD`) drops
    /// (`World::end_three_actor_talk`) so the collapse is never a one-way
    /// door, and any script party ops that follow still apply on top.
    /// Carried unchanged across re-arms (the re-arm branch never
    /// re-collapses).
    pub saved_party: [Option<u8>; 4],
    /// Number of live entries in [`Self::saved_party`].
    pub saved_party_len: u8,
    /// `PartyState::party_leader_slot` before the collapse.
    pub saved_leader: Option<u8>,
    /// The controller SM itself (`FUN_801D27E0` `+0x54` phase + `+0x9E` fade
    /// counter): state 0 polls the talk lock and arms the mid-talk leader
    /// switch, states 1..=4 run the fade-out / swap / fade-in cycle, state 5
    /// despawns. Reset to phase 0 on every op-`0x43` sub-2 (re)arm - each arm
    /// spawns a fresh controller in retail. Its `flag_base` is
    /// [`Self::script_id`] (controller `+0x50`), the base the presence flags
    /// `flag_base + 0..=2` are tested against. Stepped by
    /// `World::tick_three_actor_talk`.
    pub swap: crate::leader_swap::LeaderSwap,
}

/// Pending dialog request for the field-VM op 0x3F handler. The engine
/// renders + advances; clearing `World::dialog.current` signals the script
/// to resume.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogRequest {
    pub text_id: u16,
    pub inline: Vec<u8>,
    pub world_x: u16,
    pub world_z: u16,
    pub depth_id: u8,
}
