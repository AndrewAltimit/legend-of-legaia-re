# Full-game ladder: input conventions

Part of [the full-game ladder](../full-game-ladder.md): when the hand presses a button, and how it
answers pickers.

The hand has to press buttons as a player on a real host does. Otherwise the ladder could pass
where a player gets stuck. Both passes follow the rules below.

## When a press is sent

- **Every press goes through the hosts' pad gate** (`HostPad::host_pad`, on
  `BootSession::world_holds_field_pad`). The play window and the browser page send no buttons
  to the field while a narration crawl or a title card is shown (`BootSession::claim_tick`), and so
  does the hand, so a screen that takes the pad on a real host stalls the ladder too. One is the
  card left up over Gala's waking box in `uru` `P2[36]`
  ([cutscene.md](../../subsystems/cutscene/narration.md#inline-narration-format)): the run parks
  there (`dialogue at helper pc=0x0BF1`), where a press written directly to the world would pass.
  `LEGAIA_FGL_RAW_PAD=1` restores the direct write for bisecting.
- **The opening** plays in full. Once the opening chain arms its intro hand-off
  (`PROLOGUE_HANDOFF_FLAG`, retail `FUN_801D1344`), a held Select ends the opening on both play
  hosts (`world::prologue_skip_held`, read by `claim_tick` ahead of the neutral-pad rule,
  `TickOwner::PrologueSkip`). The hand never holds Select and presses no Cross while the hand-off
  is armed, so the chain runs at the narration's own pace. `LEGAIA_FGL_SKIP_OPENING=1` lets the
  presses through, and the gate takes the hand-off on the first Cross.
- **Scripted sequences** get Cross for 2 ticks in every 16 (press 2, release 14), and nothing
  while no script is running. A Cross then would start a talk: from a seat on `rayman`'s
  `tunnelb` door beside the gate guard, it opens his talk on the frame on which the walk-on band
  is due.
- **The naming prompt's Yes/No confirm** gets Up first, because it opens on No.
- **A menu press waits for the field pad hold to end** (`_DAT_8007B6B4`). Every map install sets
  `0x28` frames of it (`FUN_8003ADAC`), the field-back load after each fight included, and the
  release of a conversation `0x10` (`FUN_80039B7C`). The player tick skips the pad controller and
  its menu accept while it drains, so a Start sent during it is lost. The heal and dress passes
  after a fight wait for it.
- **A closed menu's pause session is waited out as well** (`BootSession::pause_session_holds_player`).
  It holds the player's engaged bit through its lifting ramp and teardown frame (`30` vsyncs on
  retail, `FUN_801ED308` phase 4), and the player tick skips the pad and the walk-on step the
  while. A press, a pad walk or a seat onto a band made inside it is lost: the seated heal before
  Rogue's band (`rugi` P2[38]) seated the player onto it unseen, and the band never fired. Menu
  presses, pad walks (`wait_out_menu_close`) and seats (`step_onto`) all wait for it to end.
- **A press into an open menu waits for its windows to land** (`BootSession::field_menu_settled`).
  Every menu screen ignores the pad while a window slides, thirteen frames after a press that
  changes the screen
  ([field-menu.md](../../subsystems/field-menu/submenus.md#the-window-slide-input-lock)). The
  headless session runs that lock as the play hosts do.
- **An all-party restorative** (Healing Bloom, Magic Fruit) is confirmed with its party-wide
  prompt, where no row is selected.
- **A talk between boxes** gets no Cross. Nothing reads a confirm while a talk runs its ops, and
  in the retail-faithful mode (`WorldToggles::immediate_pad` off) a press reaches the field a
  frame late. A Cross pressed while Tetsu's spar (`town01` P1[10]) runs the `21` past its
  `3E FF 04` would arrive after the talk, on Tetsu, and start the record again at its loop head.
- **The art-learned notice** gets Cross. `49 09 00 <char> <art>`, after every scripted Hyper Art
  grant, opens the prompt screen while its talk waits on the op with no box open, which the rule
  above would read as a talk running its ops. Without the press every later walk stops
  (`Parked("dialogue at talk pc=0x0F92 op=0x49")` after `cave01` P1[2]'s grant at Noa's rest, and
  Drake Castle's book `dolk2` P1[49]).

### Press lengths in the retail-faithful mode

In this mode the field reads the pad once a game frame, latched at its end, and a frame is the two
or three vsyncs that the field frame-cost model prices. The default mode keeps the immediate pad,
where presses last one tick and these waits do not apply.

| Press or wait | Length or condition |
|---|---|
| the Cross of a scripted sequence | held four ticks, not two |
| a one-shot press: the talk press, the seated talk's Cross, a box talk's lean steps, a stalled walk's action tap | held four ticks, with four released before each Cross. `suimon`'s ferryman (P1[4]) and `dolk`'s door prop at (100, 53) ignore a one-tick press |
| the end of a post-step wait | twelve idle ticks, not four, because a two-frame gap in a system script's chain (`taiku`'s post-Koru `P2[27]`, `P2[12]`, `P2[29]`) is not the end |
| a pause menu's Start | waits up to six ticks for the menu to open |
| a pad walk | waits out a closing menu's exit hold before it takes its mode, also when the menu was the heal after a fight in mid-walk (`map01` on the way to `izumi`) |
| a walk interrupted by a fight | waits out the battle-return hold (`World::field_init_hold`) before its stall test counts again |
| the beats pass | waits out a closing menu's hold before it reads the mode; otherwise a scene in which the arrival pass's Best Equipment has just closed reads as no field |

## Engine setup

The engine installs the party's battle forms at battle entry
(`SceneHost::ensure_battle_party_forms`, [`battle.md`](../../subsystems/battle.md)): the action
clips that the hit events are paced by and the art records that the arts input tokenizes. A
headless fight therefore swings the same clips and matches the same arts as a windowed one.

Field dialogue runs through the inline-script field-VM runner, as it does in both play hosts
(`World::toggles.use_vm_dialogue`). `BootSession` leaves it off, and without it a talk types only
its first segment.

## Answering a question

A picker takes option `k` on its `k`-th opening, in a conversation and in a script's own box
alike. Option 0 is often "tell me again", a branch back to the same speech, so always confirming
the default would loop a talk forever (`town0d` P1[5], Tetsu's sparring offer). Openings are
counted by the record's bytes and the picker's offset across every talk of the run (the modal
timeline's, else the first spawned record that holds one). These pickers are answered in another
way:

| Picker | Answer | Example |
|---|---|---|
| first opening, where exactly one option's branch raises a still-clear flag that the next anchor carries | that option. A reopened picker goes back to the rotation, since a staged conversation can want another answer first (`tunnelc` P1[4], Xain) | `stone`'s four statues (P0[2..5]) each ask a four-way question whose options raise their own flags, and only the four right answers spawn the P2[5] that opens the Stone Flower |
| a dial (`dial_option`): every option raises a flag of its own and one of them is the anchor's | the same answer at every opening, because the question can be asked again and the last answer stands | the same statues. Walks between them read them in passing, and the rotation's next answer would turn one that is right. With one statue wrong the Stone Flower stays shut, and `tunnela` with it |
| one option clears collision-grid wall bits (op `4C` nibble 7, sub 0 or 2) while another sets them (sub 1 or 3) | the option that opens the way | `balden` P2[6], the lower elevator car's call band, asks "Are you human?": Yes clears the car door's wall bits (`4C 72`) and arms the car, No paints them back (`4C 73`). After a No the upper car (P0[14]) sets the party down inside the shut car at (11, 119), walled on every side, with the call band beyond the door |
| an op-`49 02` code lock (slot `0x21`, `FUN_801EED58`) | its code from the parked operand, one face button per symbol (Cross `0`, Circle `1`, Square `2`, Triangle `3`). A player was told the password | - |
| a quiz: four options, one of whose branches goes to a place of its own while the others share one reply | that one | `doman` P1[3] asks four such questions before it raises `0x4FF`, and each wrong answer ends the talk |
| an op-`49 04` flag-window picker (the Uru Mais warp pads) | the row whose branch in the record names the hop's destination. The rows are drawn flipped, so Up raises the selection | - |

## Where the hand stands and what it holds

- **Talk sides.** The continuous hand does not walk to a talk side off the scene's walk-visible
  floor. Retail's locomotion reads only the wall bits, so the black between a town's interior
  cutaways is open ground: `geremi` P1[68] stands in the gap in a house's south wall, and stepping
  round it puts the party in the void.
- **Records that poll the held pad** (`42 01 <i>`, the compass table; Rim Elm's "stand here and
  press Down" doors) get that direction held.

Two kinds of polling record need more than that:

| Record | What the hand holds | Example |
|---|---|---|
| a band whose record polls once, on the tick it spawns, and that the pad walk crosses on its way elsewhere | the walk's own pad for that tick, as a player walking through does | `balden`'s elevator call bands (P2[6], P2[7]) want Up toward the car. Answering their poll would walk the player back off the band, and the walk would cross it again |
| a modal timeline that reaches its poll only on the tick a wait ends | the direction, through the whole wait. The hand looks past yields, flag busy-waits and the flag, move and camera ops that cannot branch, to the next `42 01`; a jump, a branch test or text ends the look | `jouinb`'s rapids (P2[6..8]) poll any compass point or Circle at each landing, on the tick that the walk-to yield on the player ends, and jump off there; the ride otherwise loops its lap. A hand that holds nothing rides about 75000 frames a crossing, which uses up the continuous run's walking budget in `jouinc` |

## The sparring tutorial

A sparring tutorial checks each commit against its lesson, so the fighter takes the ring's up arm
(Item, using the first item) for the Items lesson, its down arm for Spirit, and `Command` with the
Somersault (`Up Down Up`) for the hyper-arts drill, where an Auto attack is refused.
