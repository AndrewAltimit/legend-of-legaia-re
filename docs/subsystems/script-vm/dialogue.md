# Field script VM: field dialogue

Part of [the field script VM](../script-vm.md): how text between instructions is shown and the interaction cursor.

There is **no dedicated "open dialogue" field-VM opcode.** Talking to a field
NPC is the **interaction pipeline**, not a text-carrying instruction:

1. **Trigger** - the touch / button-press interaction: the entity SM
   `FUN_801DA51C` resumes the touched actor's parked script (the facing probe
   `FUN_801CF9F4` picks the actor; see
   [`field-locomotion.md`](../field-locomotion.md)). No field-VM opcode is involved.
   Op `0x3E` in particular is not: with `op0 < 100` it is the
   [scripted-battle install](opcodes-yield-state.md#0x3e-scripted-battle-op0--100) - the pointer it
   writes into `sys_ctx[+0x94]` is a **formation-table** row, not an
   interaction script - and with `op0 >= 100` it is the door-warp. `0x3F` is
   the named scene-change.
2. **Text source** - the dialogue text is the **actor's own inline
   interaction-script MES** at `actor[+0x90] + actor[+0x9e]` (the actor's script
   buffer base + the running text offset). Confirmed by `FUN_80039b7c`, which sets
   the pager's text pointer `_DAT_801f3538 = *(actor+0x90) + (short)*(actor+0x9e)`.
   This is the same `0x1F`-lead / glyph stream the placement classifier finds
   structurally.
3. **Display** - the per-frame **actor-dialog SM `FUN_80039b7c`** advances
   `actor[+0x9c]` through `0 → 1 → 2` in step with the pager state
   `_DAT_801f2734`, walking MES glyph bytes (the `0xC0`-stride / `< 0x20`-terminator
   rule), and feeds the **dialog pager `FUN_801D84D0`** (line-pointer array
   `&DAT_801f3540[line]`, line count `_DAT_801f2740`). `FUN_80039b7c` runs per
   frame, per entity, from the entity SM `FUN_801DA51C`'s interaction tail.

   The engine ports this SM as `legaia_engine_field::inline_dialogue` /
   `World::step_inline_dialogue` (PORT `FUN_80039b7c`): it drives the actor's
   inline interaction script through the **real field VM** (`vm::field::step`),
   executing the control bytecode between text segments (story-flag tests,
   `SET`/`CLEAR`, scene changes) and pausing at each `0x1F` segment to show a
   box, applying a menu choice's relative jump (`FUN_80038050`) so the branch
   handler's side effects run before its reply. Gated by
   `World::toggles.use_vm_dialogue`: off in a bare `World` (unit-test worlds
   keep the simple path) and set on by both play hosts - native `play-window`,
   where `--simple-dialogue` selects the simplified `OwnedDialogPanel`
   typewriter, and the browser play page. See
   [`formats/mes.md`](../../formats/mes.md#dialog-window-pager---fun_801d84d0).

   Interaction records are **resident conversation drivers**: each story-state
   branch exits by jumping to a shared tail that loops back to the top selector
   (town01's Val record - "hands are full" sets its own one-shot SysFlag, the
   next talks give "(Silence)", then the permanent line), and retail parks the
   context there until the next talk. The runner ends one conversation pass at
   that loop-back - a VM `Advance` jumping backward onto an already-executed PC
   (`InlineDialogue::visited`) - so that the branch does not repeat forever; the
   map is cleared on every picker commit so menu records that re-emit their
   menu by jumping back after a branch reply still cycle. A picker commits
   only on a frame **after** the one it opened on - retail opens the menu in
   one dialog-SM state (`0x11` / `0x12`) and reads the choice in the next -
   so a confirm held or pressed repeatedly while the prompt is still being typed cannot choose option 0 by accident (on Tetsu's Rim Elm record that pick is "I want to hear
   about Biron", which re-enters the same speech). Test: the disc-gated `npc_conversation_terminates`.

<a id="the-interaction-cursor-one-record-two-consecutive-scripts"></a>

## The interaction cursor

A partition-1 placement record is a single byte stream carrying **two**
consecutive scripts under **one** cursor, and the split is what decides where an
interaction begins.

The scene setup spawns one script context per record (`FUN_8003A1E4`: buffer base
`actor[+0x90]`, PC `actor[+0x9E]`). That context runs the record's **spawn
section** - class-flag setup, the initial camera / seat pokes - and stops at the
first raw `0x21`. `FUN_80039B7C` state 0 then resumes *the same* `actor[+0x9E]`
on an interaction, so the interaction begins **one instruction past the spawn
terminator**, never at the record's `script_pc0`.

The terminator is explicit in the SM's own run loop. `s4` holds `0x21` across the
dispatcher call, and `beq s0,s4` at `0x80039E20` breaks on it - *after* the delay
slot `sh a1,0x9e(s2)` has already stored the forwarded PC, so the saved cursor points past the byte. The branch it breaks to (`0x80039E5C`, `a2 == 0x21`) is
the conversation-end teardown, not the pager; the same raw-`0x21` rule is
`FUN_8003CF7C`'s run-to-next-text helper.

Nothing in the SM gates on the record containing text. A record whose interaction
section is camera work, an affordability check and a `0x3E` door warp runs exactly
the way a talk NPC's does - which is why a **minigame door is not a special case**
of the interaction pipeline but an ordinary member of it. `koin1`'s cabinets are
the clearest shape: spawn section, then a cross-context player `EXEC_MOVE`, camera
framing, a `0x4E` sub-9 compare of the coin bank against `1`, a fade, and the
`0x3E` warp - with the record's *first* `0x1F` segment being the "no tokens" line
the **failed** compare jumps to.

Entering at `script_pc0` therefore trips the spawn terminator on the first step,
and a port that then falls through to the first text segment skips the entire
interaction section - for a door, straight into its refusal branch. The engine
derives the cursor structurally instead
(`man_field_scripts::placement_interaction_entry_pc`, bounded by the first text
segment so the walk can never desync inside message bytes and read an ASCII `!`
as a terminator).

<a id="the-port-applies-it-to-every-placement-talk-npcs-included"></a>

### The cursor in the port

Entering a
talk record at `script_pc0` would re-run its spawn section on every talk - its
seat pokes, and any story-flag write it carries - then trip the terminator and
fall through to the first line, skipping the record's own segment-selection
prologue. `kor5`'s `P1[2]` is the flag-write case: its spawn section is `0x25`,
`SET 0x619`, a `CamCfg`, `0x21`, a flag retail writes only at scene load. The
two entry points are `placement_interaction_record` (cursor, the interaction
dispatch) and `placement_inline_prologue` (`script_pc0`, for whole-record disc
sweeps).

<a id="the-cursor-is-the-load-slices-and-it-moves"></a>

### Cursor positions before and after a talk

The spawn section stops at
the first `0x21` it *executes*, which is not the first one in the bytes when the
section is flag-dispatched. The pickup spots are the common shape (`dolk2`
`P1[70]`, the Platinum Card): `25`, a flag test whose taken arm is `31 03`, `21`
(the retire bit, then the stop), `26 05 00` over it, then `4C 40 ..`, `21`. On a
fresh visit the cursor rests past the second `0x21`, on `51 14`, `39 81`,
`36 00 80 2C 00` (the grant's flag, the grant and the item-get cue) and the
"now has" box. A structural scan that takes the first `0x21` lands in the taken
arm, trips its terminator, and a port that falls through to the first box
skips the flag, the item and the cue. The talk also leaves the cursor where it
ended, so the next touch runs what follows. A chest ends its talk on
`39 <item>`, `50 <flag>`, `21`, followed by a `26` to its "The treasure chest is empty!" loop, and a pickup spot ends on `21`, `21`, `26 FE FF`, so the second touch shows nothing. A port that restarts every talk at the scan's entry
gives the item again on each touch. Engine port: the spawn pre-run passes the point where it stopped cleanly (an executed raw `0x21`, or a text lead) to the talk as its entry, a talk that ends on an
executed `0x21` writes its cursor back, and a talk run from either cursor
ends on an executed `0x21` before any box, as the SM does, rather than falling
back to the first segment (`InlineDialogPrologue::resume`). The static scan is still used as the entry for a record whose load slice does not run (its first opcode is not `0x24` / `0x25`) or stops on a halt. Only that entry uses the fallback. A record that tests where the player stands before it speaks is
therefore silent from anywhere else, on the first talk as on any other:
`rayman` `P1[44..=46]` open on `CD F8 6B 46 6B 50` (column 107, rows 70..=80)
and skip to their closing `0x21` outside it. Pinned disc-wide by
`engine-scene-host/tests/field_pickup_once_disc.rs`.

<a id="which-talkers-say-nothing"></a>

### Records with no dialogue

A disc sweep talks to every talkable placement
of every field scene from every standable tile around it, with an empty flag bank and with the bank of each milestone of the playthrough
(`engine-scene-host/tests/field_talker_sweep_disc.rs`). The talks that open no
box where a first-segment fallback would have opened one belong to nineteen
records, and each is silent by its own bytes:

| Shape | Records | What the record does at the cursor |
|---|---|---|
| A player box test before every line | `rayman` `P1[44..=46]`, `doman` `P1[18]`, `station3` `P1[4]` | `CD F8 x0 z0 x1 z1` skips to the closing `0x21` from outside the box: the three on `rayman`'s ledge from column `107`, the research centre's desk from its two front tiles `(40..=41, 81)`, the station poster from `(80..=81, 37..=38)` |
| No text at all | `bylon` `P1[39]`, `P1[41]`, `P1[42]`; `edbylon` `P1[27]`, `P1[29]`, `P1[30]` | `31 1D`, `31 00`, `31 1F`, `4C 42 50 ..`, `38 82 00`, then a `21` / `26 FE FF` park. The fallback's "first segment" was the `1F` operand of `31 1F` read as a text lead |
| A story-flag test that jumps to a bare `0x21` | `concnow` `P1[12]`, `P1[13]` (`75 F8`); `dolk` `P1[27]` (`71 7B` / `71 78` / `71 42`); `station3` `P1[6]`, `P1[8]` (`73 8F`); `town0b` `P1[36]`, `town0c` `P1[21]` (`75 C4`); `vell` `P1[3]` (`72 B0` behind its box test) | The record has nothing to say once the flag is up, and loops back to the test |

The cursor each of them starts from is one past the spawn section's executed
`0x21`, and the retail save states that hold those scenes have the same word at `actor[+0x9E]`. This is true for the whole library of retail field states: every placement that has not been talked to and is not controlled by a cutscene has the same cursor as after the engine's pre-run.

One talker has no pre-run cursor. `dolk2` `P1[13]` opens on `38 87 00` (face
the compass point) rather than `24` / `25`, so the load slice's first-opcode
gate (`0x8003A480..0x8003A48C`) skips it and its cursor stays on that first
opcode: `dolk2_field_door_hop` holds `+0x9E = 9`. Run from there, the first talk executes the `38` and the `21` after it and ends without text, and the second talk shows the text. A capture from that state shows both presses: the player is
placed within reach of the keeper, the first post moves the cursor from `9` to
`13` with no box, and the second opens the greeting. The port enters it at the static scan's estimate, one past
that `21`, and speaks on the first press - the one place it keeps the kinder
reading over retail's, pinned by the same test file.

The engine keeps that one cursor in two places - the placement channel's, which
an engagement and the return from a talk-staged battle run as the interaction
timeline, and the talk record's - and every end writes both. `town01`'s Tetsu
(`P1[10]`) needs it: the spar's return runs his context from `+0x7FB` through
`72 27 05 00` / `26 04 00` / `52 0C` (set `0x20C` only if the measuring's flag `0x227` is set) to the `21` at `+0xA47`, and the next talk resumes past it. If the talk's copy stayed at `+0x7FB`, the flag would be set after the measuring, which never happens in retail ([the spar-order softlock](../../reference/glitches/field-sequence-breaks.md#sparring-with-tetsu-before-the-measuring); tested by `engine-shell` `rim_elm_opening_issues::tetsu_spar_before_the_measuring`).

### The halt-acquire that opens a talk

`retock`'s innkeeper opens its
interaction with `CC F8 85`, a halt-acquire on the player. Retail's acquire
for sub `5` is the arm at `0x801E2148..0x801E21DC` (jump table `0x801CEF48`,
entries `5`, `0xE` and `0xF` all point there; `0x801E1ECC..0x801E1F54` is the similar code of sub `0`, `4C 80`). It halts the target and, for the player
target, the caller too, then advances by its width in `s7`; `s7 = 0` is the
refusal, `beqz s7, 0x801DEE4C` at `0x801E21D0`. It is refused when the target already has `0x400` set while the scene word `*(_DAT_801C6EA4) + 8` is
`0` (`0x801E2168..0x801E218C`), the same test the dispatcher's halted-target
early-out makes (`0x801DE90C..0x801DE940`, which also lets a caller whose
`+0x50` is `0xFB` through). The engine's runner hands such an op the record's
own context as the target's stand-in and keeps the caller's halt state across
a cross-context op, so the halt bit left there does not turn each later
cross-context op into a `Halt` and end an inn stay before its gold gate.

<a id="where-retail-ends-it-capture"></a>

### Capture: end of a talk

`retock_innkeeper_talk_open`, a Cross
cadence, exec-BPs on the arm's entry and on `0x801E21D0`
([`autorun_w5b_field_watch.lua`](../../../scripts/pcsx-redux/autorun_w5b_field_watch.lua)):
one stay runs to its last page, and when that page is dismissed the player's
movement lock (`+0x10 & 0x80000`) clears with the innkeeper's cursor `+0x9E` **on** the `26 9D FE` loop-back at `+0x18A` - not executed. Nothing more
runs until the next Cross on the innkeeper; that talk's first VM step executes
the loop-back to `+0x28`, the two selector tests, and the acquire at `+0x30`,
which **succeeds** (`s7 = 5`, target the player, caller the innkeeper): both
take `0x400`, the cursor advances to `+0x36`, and the second conversation opens
there. The talk therefore ends when the page closes, before the loop-back, and the acquire does not fail afterwards. The scene word
`*(_DAT_801C6EA4) + 8` reads `0` on every sampled vsync of both conversations,
consistent with its one documented use (non-zero only while a placement's
spawn section is pre-run, [0x43 sub-0/1/A/B - scripted arc jump](opcodes-actor-ctrl.md#0x43-sub-01ab---scripted-arc-jump)), so it
is not a modal-window flag.

<a id="what-ends-the-halt-capture"></a>

### Capture: end of the halt

The two `0x400` bits the acquire set are
cleared by the walk kernel `FUN_8003774C`, which the same bit dispatches
(`FUN_8003BC08` runs the dialog SM at `0x8003BD34` and then, on `+0x10 &
0x400`, the kernel at `0x8003BD50`). The acquire stored the op's own address
in both actors' `+0x94`, and the kernel reads those bytes back as a
[motion-VM](../motion-vm.md#opcodes) op: `CC F8 85 14 00 33` is a `0x4C`
FaceTarget on the player (target byte `F8`), sub-mode `85`, a `0x14`-frame
budget, facing actor bind `0x33` - the innkeeper. Its terminal frame snaps
the heading, then clears `0x400` from the player (`sw v0,0x10(s0)` at
`0x80038004`) and, because the target is the player, from the kernel's own
actor (`sw v0,0x10(s4)` at `0x80038028`; see
`ghidra/scripts/funcs/8003774c.txt`). A PCSX-Redux write watch on both
`+0x10` words across the second talk
([`run_w1a_halt_and_offset_watch.sh halt`](../../../scripts/pcsx-redux/run_w1a_halt_and_offset_watch.sh))
confirms this. The bits are set by the acquire
(`0x801E21A4` player, `0x801E21CC` innkeeper), then cleared by those two
PCs 18 vsyncs later, the player's `+0x54` cursor stepping 2 per game tick to
18. The conversation's box opens on the acquire's own frame, so the halt overlaps the open box. During this time the player turns to face the speaker, and a cross-context op aimed at the player waits at its own PC. The engine stores this period as `InlineDialogue::face_ramp`
(`legaia_engine_field::inline_dialogue::TalkFaceRamp`), stepped once a frame
through the ported motion VM by `World::step_talk_face_ramp`; the runner
parks a player-targeted op while it is open.

<a id="the-face-at-bind-names-an-actor-not-the-conversation"></a>

### Face-at targets

The kernel's FaceTarget code reads the bind at op `+3` and resolves it like any
cross-context id: `0xF8` to the player, `0xFB` to the world-map entity, anything
else to the node of the `_DAT_8007C354` list whose `+0x50` equals it
(`0x80037E00..0x80037EA8` in `ghidra/scripts/funcs/8003774c.txt`); an id that no node has uses the default case and ends the turn. In `retock` the bind is
the innkeeper's own, but that is not the rule: of the disc's clean-decoded
`CC F8 85|8E|8F` acquires, 40 of the 146 in placement records name another
actor, across 14 scenes (`tunnelc` 9, `koin1` 6, `balden` / `balden2` /
`bubu1` / `koin4` 4 each) - often the neighbouring placement, sometimes a
second actor the same talk turns to - and the 24 in object
records and 861 in cutscene records have no actor of their own to use as a default. The
port resolves the bind through the scene's channel set
(`World::talk_face_target`), falling back to the conversation's own placement
only for an id that no channel has. The census is
`crates/engine-scene/tests/talk_face_acquire_bind_disc.rs`.

<a id="the-end-rule-is-the-dialog-sms-not-the-acquires"></a>

### End of a talk

Once a box's lines are
scanned, `FUN_80039B7C` passes the byte after them to `FUN_80038050`
(`jal 0x80038050` at `0x80039C84`) and ends the talk when it returns `0`
(`bne v0,zero,0x80039D64` at `0x80039C8C`; the fall-through clears the actor's
`+0x10 & 0x100`, zeroes `+0x9C` and releases the player lock). `FUN_80038050`'s
jump table (`0x80010F38`, 44 entries for `0x21..0x4C`) continues on `0x24`,
`0x25` and `0x48` (cursor `+1`), on the option bytes `0x27..0x2A`, and on
`0x4C FF` / `0x4C FE` (`+2` / `+3`); `0x21` steps past itself and ends; every
other byte - a `0x26` jump, any opcode - takes the default and ends with the
cursor left on it. In the placement interaction records of every scene, the
parking bytes found after a box are almost all `0x26` jumps (forward to a shared
tail or back to the top selector; a handful are other opcodes), so this is how a
talk ends: parked on that jump, which the next talk then runs. The capture above
is one instance.

The engine ports the classification as
`legaia_engine_field::inline_dialogue::talk_dispatch`: when a dismissed box's
next byte parks, the runner ends the talk with the cursor recorded
(`InlineDialogue::parked_pc`), and `World::drive_inline_dialogue` stores it as
the placement's interaction entry, so the next talk on the same actor resumes
there - through the loop-back, the selectors and the acquire, which does not end the talk. `crates/engine-core/tests/inn_stay_field_vm_disc.rs` tests the innkeeper: the stay ends at `+0x18A` and the second talk opens at the greeting again. A talk
that ends on an executed raw `0x21` leaves the cursor past it, in the talk record
and in the placement's channel, as retail does.

The rule is the dialog SM's, so it is every touched context's, and the port
applies it on all three of its runners. The verdict call sits on the SM's one
path past a finished box (`jal 0x80038050` at `0x80039C84`), and the `0`
return clears the context's `+0x10 & 0x100` with no test of what kind of
actor it belongs to.

- **An NPC talk** runs on the inline runner, as above.
- **A prop record** (a spring, a cupboard, a door) runs on the prop runner
  (`World::step_prop_interaction`), which parks the prop's cursor on the
  byte. The disc's prop records are written to the rule: a box is followed
  by `0x48`, `0x24` or `0x25` where the record continues (Rim Elm's cupboard:
  its message box, `48`, a `26` to the shared tail, then the `2B 07` close
  pass), by a picker's option bytes, and by a bare `0x26` where the
  interaction is over. A spring is the plain case - `izumi`'s asks
  "Do you wish to drink this water?" behind a Yes / No picker, and each
  arm's last box is followed by a `26` back to the question. Run at once,
  that jump asks again for good; parked, it is what the next press of the
  button runs.
- **A touch-resumed placement context** the engine runs as the interaction
  timeline (a boss stager, a `B1 <id> 08` engagement:
  `CutsceneTimeline::interaction_slot`) ends the same way, with the cursor returned to the placement's channel. `town0d`'s Tetsu closes his
  "Nothing in particular." branch with a box, then `26 02 00` and the `26`
  loop-back to his greeting; his other branches lead back to a picker, so
  this branch is the only way out of the conversation.

A touched placement turns to the player when its record lands on text, not when
it is touched (`0x80039F38..0x80039F80`), and a `31 16` in the record keeps the
new heading at the end (`0x80039EAC..0x80039EB4`). `cave01` `P1[3..=7]`, the
enemies who start a fight when touched, have no text at all: `31 16`, then
`4C 85 14 00 F8`, an eased turn on their own actor, then `4A 1E`. The turn and
the wait share the actor's `+0x54`, so each frame takes two steps off the turn,
and its landing zeroes the word (`0x80038020`), which starts the wait over.

A talk proxy (`B1 <id> 08`) raises its speaker's `+0x10 & 0x100`. The placements
tick in list order, so a speaker linked ahead of its proxy has had that frame's
tick and starts its record on the next game frame (`World::note_talk_hand_off`).

A spawned cutscene record keeps running past its boxes: it is not a touched
context, and its boxes are followed by `0x48` or `0x24`.

<a id="a-continue-runs-on-the-frame-the-box-is-seen-done"></a>

### Timing of a continue

The SM's box-done arm walks the
cursor past the text, clears `+0x9C`, raises the box-close byte `+0x62 = 0x20` and takes
`FUN_80038050`'s verdict (`0x80039C5C..0x80039C8C`); a continue branches to `0x80039D64`,
whose op loop runs at once because `+0x9C` is now `0`. A chest's item-get cue `0x2C` after its first box therefore starts in the frame of the confirm, the same vsync in which the close byte is `0x20` (film from `chest_open_trace_pcsx`). Both port runners do the same
(`World::step_prop_interaction`, `World::drive_inline_dialogue`); waiting a game frame keys the
cue two vsyncs late. A key-on census from the same state
(`autorun_keyon_census.lua`, Cross every `30` vsyncs) reads the opening press's ring push `0x2D`
(the lid, op `0x36` at `0x801E0350`) a vsync after the press and its one voice keyed the vsync
after that, then the confirm's `0x2C` on two voices, with the same timing; the field track plays on at
`107` and the audio level holds `215` throughout: nothing ducks or pauses the score for a chest.

Two ops are easy to mistake for a dialog opener and are not: `0x3F` is the
named scene-change, and `4C 53` / `4C 54` (`FUN_801D65D8`) are polls that a script waits on ([the wait join](quirks-tooling.md#the-wait-join-at-0x801e28c4)); they do not open a dialogue.

### Engine wiring

`World::trigger_field_interact` (the interaction probe and
the walk-touch post) opens the interacted actor's inline dialogue from
`World::npcs.dialog` (the per-actor inline interaction-script text, keyed by
`slot` = the actor's MAN record index, populated at field-scene entry). Op
`0x3E` with `op0 < 100` does not come here; it starts a fight
(`World::trigger_scripted_battle`). `0x3F` is a live named scene-change
(`host.scene_transition_named` → `SceneHost::tick`). The dialog-dismiss gate
is the `0x4C` nibble-5 sub-4 poll.

<a id="option-choice-effects-run-to-completion"></a>

### Effects of a menu choice

A MES-embedded option picker's
confirm advances the PC to `Picker::jump_target(choice)` and continues, so the chosen option's branch runs its scripted effect. Two further rules apply: `step_inline_dialogue` resumes across an `0x4A WAIT_FRAMES` halt
(it persists the wait PC and resumes on the next tick rather than ending the
conversation), so effects scripted behind a wait execute - the Rim Elm spar's
`3E FF 04` scripted-battle install comes after a `WaitFrames 16`; and the spar
fight option is disc-derived by scanning each option branch for that `3E FF`
install rather than matching an English menu label, so it holds under the PAL
discs and translation packs.
