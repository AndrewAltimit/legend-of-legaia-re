# Full-game ladder: input conventions

Part of [the full-game ladder](../full-game-ladder.md): the input conventions both passes keep.

- **Every press goes through the hosts' pad gate** (`HostPad::host_pad`, on `BootSession::world_holds_field_pad`). The play window and the browser page hand the field a neutral pad while a narration crawl or a title card is up (`BootSession::claim_tick`), and the hand does the same, so a surface that eats the pad on a real host stalls the ladder too. A hand that wrote the world's pad directly passed `uru` `P2[36]` while players could not: a card left up over Gala's waking box held the pad neutral under it ([cutscene.md](../../subsystems/cutscene/narration.md#inline-narration-format)). With that fix reverted, the gated run parks on the box (`dialogue at helper pc=0x0BF1`). `LEGAIA_FGL_RAW_PAD=1` restores the direct write for bisecting.
- **The opening is watched, not skipped.** Once the opening chain arms its intro hand-off (`PROLOGUE_HANDOFF_FLAG`, retail `FUN_801D1344`), a held Select ends the opening on both play hosts (`world::prologue_skip_held`, read by `claim_tick` ahead of the neutral-pad rule, `TickOwner::PrologueSkip`). The hand never holds Select and presses no Cross while the hand-off is armed, so the run plays the whole chain at the narration's own pace. `LEGAIA_FGL_SKIP_OPENING=1` lets the presses through, and the gate takes the hand-off on the first Cross, a ladder shortcut standing in for the hosts' Select.
- **Scripted sequences** get Cross on a press-2-release-14 duty cycle - and nothing while no script holds the frame. A Cross then is a talk: a seat on `rayman`'s `tunnelb` door beside the gate guard opens his talk on the frame the walk-on band is due.
- **The naming prompt's Yes/No confirm** gets Up first (it opens on No).
- **A menu press waits out the field pad hold** (`_DAT_8007B6B4`): every map install seats `0x28` frames of it (`FUN_8003ADAC`), the field-back load after each fight included, and a conversation's release `0x10` (`FUN_80039B7C`). The player tick skips the pad controller and its menu accept while it drains, so a Start sent into it is lost; the heal and dress passes after a fight press only once it is out.
- **A press into an open menu waits for its windows to land** (`BootSession::field_menu_settled`): every menu screen reads nothing while a window slides, thirteen frames after a press that changes the screen ([field-menu.md](../../subsystems/field-menu.md#the-window-slide-input-lock)), and the headless session runs that lock as the play hosts do. A heal pass that pressed into it read its own dropped Cross as an Items screen with nothing to use.
- **An all-party restorative** (Healing Bloom, Magic Fruit) is confirmed on its party-wide confirm, which picks no row.
- **A talk between boxes gets no Cross.** Nothing reads a confirm while a talk runs its ops, and in the retail-faithful mode (`WorldToggles::immediate_pad` off) a press reaches the field a frame late: one pressed while Tetsu's spar (`town01` P1[10]) ran the `21` past its `3E FF 04` landed after the talk had ended, on Tetsu, and re-entered the record at its loop head and menu.
- **The art-learned notice gets Cross.** `49 09 00 <char> <art>`, after every scripted Hyper Art grant, opens the prompt screen while its talk parks on the op with no box open, the shape the rule above reads as a talk running its ops. Unpressed, `cave01` P1[2]'s notice after Noa's rest held every walk in the cave, each one ending a 3600-frame window as `Parked("dialogue at talk pc=0x0F92 op=0x49")`, and Drake Castle's book (`dolk2` P1[49]) every walk across its library; the `dolk2` examine at (11712, 10480) was placed because of it.
- **The retail-faithful mode is played in game frames.** There the field reads the pad once a frame, latched at its end, and a frame is the two or three vsyncs the field frame-cost model prices. So the scripted-sequence Cross is held four ticks, not two, and a post-step wait ends on twelve idle ticks, not four: a two-frame gap in a system script's chain (`taiku`'s post-Koru `P2[27]`, `P2[12]`, `P2[29]`) is not the end. A pause menu's Start waits up to six ticks for the menu to open, a pad walk waits out a closing menu's exit hold before it takes its mode, and a walk interrupted by a fight waits out the battle-return hold (`World::field_init_hold`) before its stall test counts again. The default mode keeps the immediate pad and none of these waits.
- **One-shot presses span a game frame there too.** The talk press, the seated talk's Cross, a box talk's lean steps and a stalled walk's action tap are held four ticks, with four released before each Cross (one tick each, and no extra release, in the default mode): `suimon`'s ferryman (P1[4]) and `dolk`'s door prop at (100, 53) took no one-tick press. The heal that follows a fight mid-walk closes its menu under the walk, and the walk waits out that exit hold as well (`map01` on the way to `izumi`). The beats pass also waits out a closing menu's hold before it reads the mode: the arrival pass's Best Equipment left `garmel` read as no field, and unplayed.

The party's battle forms - the action clips the hit events are paced by and
the art records the arts input tokenizes - are the engine's to install at
battle entry (`SceneHost::ensure_battle_party_forms`, see
[`battle.md`](../../subsystems/battle.md)), so a headless fight swings the same
clips and matches the same arts a windowed one does. Beyond that:

- Field dialogue runs through the inline-script field-VM runner, as it does
  in both play hosts (`World::toggles.use_vm_dialogue`); `BootSession` leaves
  it off, and without it a talk only types its first segment.
- A picker takes option `k` on its `k`-th opening, in a conversation and in
  a script's own box alike, counted by the record's bytes and the picker's
  offset across every talk of the run (the modal timeline's, else the first spawned
  record holding one). Option 0 is often "tell me again", a branch back to
  the same speech, so always confirming the default loops a talk forever
  (`town0d` P1[5], Tetsu's sparring offer). On a picker's first opening,
  when exactly one option's branch raises a still-clear flag the next
  anchor carries, that option is taken instead: `stone`'s four statues
  (P0[2..5]) each ask a four-way question whose options raise their own
  flags, and only the four right answers spawn the P2[5] that opens the
  Stone Flower. A reopened picker goes back to the rotation, since a staged
  conversation can want another answer first (`tunnelc` P1[4], Xain).

  A dial is the exception (`dial_option`): where every option raises a flag
  of its own and one of them is the anchor's, the question can be asked again
  and the last answer stands, so it gets the same answer at every opening. The
  walks between the four statues read them in passing, and the rotation's next
  answer turned one that stood right. With one statue wrong the Stone Flower
  stays shut, `tunnela` with it, and the hand wandered off through Octam.
- A picker whose one option clears collision-grid wall bits (op `4C` nibble
  7, sub 0 or 2) while another sets them (sub 1 or 3) is answered with the
  option that opens the way, as a player who wants through answers it.
  `balden` P2[6], the lower elevator car's call band, asks "Are you human?":
  Yes clears the car door's wall bits (`4C 72`) and arms the car, No paints
  them back (`4C 73`). The rotation's No on a later crossing shut the door,
  and the upper car (P0[14]) then set the party down inside the shut car at
  (11, 119), walled on every side, with the call band beyond the door.
- An op-`49 02` code lock (slot `0x21`, `FUN_801EED58`) gets its code
  from the parked operand, one face button per symbol (Cross `0`, Circle
  `1`, Square `2`, Triangle `3`). A player was told the password; Cross on
  every symbol is the wrong answer.
- A quiz is answered: of a picker with four options, the one whose
  branch goes somewhere of its own while every other option's goes to one
  shared reply. `doman` P1[3] asks four such questions before it raises
  `0x4FF`, and each wrong answer ends the talk.
- The continuous hand does not walk to a talk side off the scene's
  walk-visible floor. Retail's locomotion reads only the wall bits, so the
  black between a town's interior cutaways is open ground: `geremi` P1[68]
  stands in the gap in a house's south wall, and stepping round it put the
  party in the void.
- A record polling the held pad (`42 01 <i>`, the compass table - Rim Elm's
  "stand here and press Down" doors) gets that direction held.
  A band whose record polls once, on the tick it spawns, and that the pad
  walk crosses on its way elsewhere is crossed holding the walk's own pad
  for that tick, as a player walking through does: `balden`'s elevator call
  bands (P2[6], P2[7]) want Up toward the car, and answering their poll
  walked the player back off the band onto which the walk re-crossed it.
  A modal timeline that reaches its poll only on the tick a wait ends gets
  the direction held through the wait: the hand looks past yields, flag
  busy-waits and the flag, move and camera ops that cannot branch to the
  next `42 01` (a jump, a branch test or text ends the look). `jouinb`'s
  rapids (P2[6..8]) poll any compass point or Circle at each landing, on
  the tick the walk-to yield on the player ends, and jump off there; the
  ride otherwise loops its lap. A hand that held nothing rode about 75000
  frames a crossing, which spent the continuous run's walking budget in
  `jouinc`.
- An op-`49 04` flag-window picker (the Uru Mais warp pads) gets the row
  whose branch in the record names the hop's destination; the rows are drawn
  flipped, so Up raises the selection.
- A sparring tutorial validates each commit against its lesson, so the
  fighter takes the ring's up arm (Item, using the first item) for the Items
  lesson, its down arm for Spirit, and `Command` with the Somersault
  (`Up Down Up`) for the hyper-arts drill, where an Auto attack is refused.
