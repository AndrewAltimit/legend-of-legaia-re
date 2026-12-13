# Kernel differential findings: menu screens, HUDs and the player tick

Part of [the retail kernel differential](../retail-kernel-differential.md): the menu sub-screens, minigame HUDs, system leaves, the streak ribbon, the pause painters and the player tick.

The menu overlay's sub-screens, run frame by frame against `SaveScreenMachine`
(`menu_subscreens`), show the shop quantity spinner `FUN_801DBC5C` re-arming its
list result to `1` on the frame it settles, so that frame never routes, where the
machine routed on whatever the word held; and the mode select's Buy row clearing
only the staged item, quantity and list result, where the machine cleared the
staged slot too. The sprite-descriptor dispatcher `FUN_800198E0` (`title_prims`)
closes every non-`0x11` upload by recording the texpage's CLUT row in the table
at `0x8007BEC0`, which its port did not do, and stores its strip width as a
halfword, so a `w * h` past `0xFFFF` wraps where the port saturated. The slot add
`FUN_80042FE8` (`save_leaves`) refuses a slot at or past the window's end, which
the port did not test; the first-live-monster scan `FUN_801DB8B4` falls through
to the fifth monster's seat when the first four are down, where the port returned
the band end. The save composer `FUN_801E1934` (`save_compose`) stages exactly the
block `legaia-save`'s title, identity and summary writers compose from the same
live state.

The menu overlay's window painters (`menu_painters`), run with every leaf draw logged under the ink
word `_DAT_8007B454`, found the ink the port had dropped as a draw-order word: the Yes / No labels of
windows 46 and 5 stage ink `5` (teal) and the port drew them white. Window 34's passive bound falls
through to the item's own description at `0x40` and above, where `description_source` said none. With
the options popup open, every row but the cursor's draws in ink `0`, where the port scaled each row's
own colour; the popup's cursor is the hand sprite, where the port printed `>`. The Magic info window
prints a spell's level through the template `$<digit>`, and `$` is the font's one-glyph "Lv"
ligature, which the port spelled out. The field party HUD `FUN_801D0D38` (`field_hud`) stages the MP
law for the MP pair, so a fallen member's MP keeps its own tier there, where the port painted it red.
The save screen's grid dispatcher `FUN_801E06C0` (`save_grid`) forms each cell's slide base from the
previous cell's slot, which only the parked row and the slide frames show.

The fishing HUD's sprite path (`fishing_hud`) and the Muscle Dome hub's (`dome_hud`), run into a
packet buffer and ordering table and held to the port's primitives packet by packet, match: the shared
emitters, the digit fields, the banners, the gauge bars and the hub's ROUND banner and course card. So
do the art-name banner placement `FUN_8004C650` (`art_banner`), the counters, prompts, tabs and shop
panels of the menu overlay, the save-flow confirms, and the save screen's box guard and caption.

The STR overlay (PROT 0970) runs from the frame bytes to the MDEC word list. Its Iki converter
`FUN_801D0378` with the table LZSS `FUN_801D0604` (`iki_decode`) matches `psx_mdec::iki_mdec_codes`
word for word over sampled frames of all six movies, header copy and `0xFE00` padding included;
`MdecDecoder::decode_frame` runs through that list and the MDEC stage `decode_mdec_codes` as
retail splits the work, pixel-identical to a fused decoder. The STRv2 decoder
`FUN_801D070C` (`strv2_decode`), one-shot and resumed in chunks, and its table unpacker
`FUN_801F1A00` match on generated streams. The play loop's context init, frame poll and slice callback,
the stream open and frame pump over the nine retail dispatch slots on their own movies, the MDEC output
word, the slice-callback install and the four MDEC DMA sync routines (`str_player`, `mdec_sync`) match.
An empty ring takes the frame poll through its `0x7D0` spins to `0` and the pump through its own to `-1`, which is
the port's `PumpIdle::NeedSectors`. Every other movie runs with the Iki word clear, the dispatch to the STRv2
decoder that the dev slots take. The play loop's first-slice kick, and the slice callback's, match
`slice_word_count` on a frame with no rows too. The loop's CD search retry and its stall re-seeks are not ported:
the engine reads each movie off the disc image a sector at a time.

Among the system and render leaves, the boot SPU-base seeder, the staged character pair, the prompt
line counter, the DRAWENV seed, the fade ramp step, the rumble actuator kernel and the scene-name sync
(`system_leaves`), the gouraud colour spread and the display X mirror (`render_leaves`), the battle
intro's style pick and `POLY_GT4` builder (`intro_style`), the CLUT-walk stepper on the actor walker's
case `0xB` (`clut_walk`), the placement spawner's model-bank select (`model_select`), the field-load
entry step (`field_load_entry`), the sustained-cue teardown (in `sfx_drain`) and the battle XA
seek-ahead (`battle_voice`) all match.

The placement spawner also runs whole (`model_select`): every placement of every scene in spawn
order, with the real field VM pre-running each `0x24` / `0x25` prologue, on a fresh flag bank and on
a random one. Its seats, headings, retire bits and stopping pcs match the World's own pre-run
(`World::pre_run_field_channel_prologues`). The rig has to stand up what the scene init stands up
around the loop: the actor list the context resolver `FUN_8003C83C` walks, holding the placements
already spawned, and the spawn bracket `*(_DAT_801C6EA4) + 8` (`0x8003B73C`), without which every
cross-context op on a halted actor stalls the pre-run. The spawn itself runs for real, off the node
pool `FUN_800203EC` seeds: ops that free and append nodes relink the actor lists, and a stand-in
list broke the resolver's walk.

Generated scenes, whose prologues aim cross-context ops at earlier placements, later ones and ids
nothing carries, found the World running an op with no answering context on the poker's own actor
(a move or turn landing on the wrong placement) and running an op aimed at a placement not spawned
yet. Retail's resolver answers zero for both, the dispatcher hands back the pc it was given and the
pre-run ends there; the World's channel stepper now does the same.

The monster install `FUN_80054CB0` (`monster_install`) also holds the seat's short name line
(`ctx + 0x292`) to `battle_name_line` over generated names: the value window's row plates print that
line, where the port had printed the plaque's name with its twin letter and badge. The save screen's
header tab (`save_slide`, mode `1`) and the zone census (`camera_follow::the_zone_divisions_census`)
match; the census finds the composer's zero-span divisions only on four scenes' single-tile regions,
and those tiles lie off the walkable floor, so retail's trap never fires.

PROT 0898's streak ribbon `FUN_801E1D98` (`streak_ribbon`), its corner builder answering with generated
bottom quads, found the chain loop a `do`-`while`: the first segment above the bottom quad is drawn
whatever the baseline, where the port tested first, so a bottom billboard at or above the screen top
grew no segment and drew four `rand()` short. Its single-quad sibling `FUN_801E1AB0`
(`afterimage_quad`), the colour wash `FUN_801F2410` (`colour_wash`), Swordie's split panels and slash
streak (`swordie`) and Deadly Rain `FUN_801F7B88` (`deadly_rain`, frame after frame on the real GTE:
records, splashes, streaks and their ordering-table entries) match.

The battle-stage stream walker `FUN_8001FE70` (`container_walkers`) copies its
lead chunk whole and type-tests only the headers after it, so a lead chunk of
type `0x02` does not end the walk, where the port's type-`0x02`-terminated walk
stopped on it.

The pause menu's remaining painters, on the same rig (PROT 0899). The Status page's Condition panel
`FUN_801D33D8` (`status_page`) found the parenthesised HP and MP printing the live maxima, where the
bytes read the record-side pair `+0x11C` / `+0x11E`: a member wearing an HP or MP percent accessory
showed the boosted figure twice. The Equip screen's main window `FUN_801D21C0` (`equip_main`) found
the slot browse's item panel with no port: with the hand on a filled slot row the renderer moves its
own window record by `(+0x94, +0xC)`, runs the shared item panel on the worn id and frames two shade
boxes, so the port showed nothing about a worn piece until its candidate list was open. The Best
Equipment change arrow is the command-arrow cell under ink `0`, where the port drew an ASCII pair.
The target panel `FUN_801D0520` (`target_panel`) found three: the Life / Magic Water preview draws
a `MAX` tag (icons `0x64` / `0x65`) ahead of the HP / MP label, which sits twenty pixels further
right than the port had it alone; a stat preview's left value is the menu block's word, equipment
included, where the model handed over the bare record stat; and the plain HP row's ink follows the
status word. The Equip compare panel's HP / MP rows never drew their icon pairs on either host. The
top level's three windows (`pause_root`: command list, money and play-time box, party panel) match.

The naming screen (PROT 0897, `name_entry`), its machine `FUN_801F03F0` stepped call by call over
generated pad words with the renderer `FUN_801E6B34` drawn after every call, found the port's cursor
a different walk. A horizontal step wraps inside its own row, where the port ran on into the next;
a vertical step onto the control row keeps its column, where the port snapped to the button's first
cell and so came back up in another column. The arms are exclusive and ordered (cancel, Start alone,
confirm, d-pad): Start jumps to Select and confirms there, which the port had no arm for, and the
confirm prompt has no cancel arm, where the port's cancel left it. The call after the Select press
reads no pad. Select passes a name of blanks, the name is kept untrimmed, the screen queues four
cues the port never played, the prompt is the named character's own line, and the caret needs room
for a tenth byte. Up from columns 5 or 11 of the control row never leaves retail's loop; no walk
reaches those cells.

The Magic screen's caster picker reads no Start: the spell screens' differential now presses it, and
the port's Start-cancel arm is gone. The save UI's dimmed backdrop `FUN_801E02A4` (`save_backdrop`)
links two sprites of `192 x 192` and `128 x 255`; the port drew both at the art's full height. The
stat seeder `FUN_801CF5D0` and the developer menu's flag-number arm `0x801EA51C` match.

The field overlay's op-`0x49` hub family (`hub_actors`), the dispatcher `FUN_801F159C` with the six
panel machines it indexes and the seven window painters, every draw and call logged, found the
dispatcher's release arm reading the board flag `_DAT_8007B450` after the handler ran
(`0x801F1678`), where the port read the frame's snapshot: a handler that zeroes the cell and
finds the completion gate already down takes the busy-bit arm, not the flag store. The panel-script
interpreter `FUN_801E9B3C` and the shared list cursor `FUN_801E9DC8` (`panel_script`), and the
brightness flash, sub-list, records slide and fill fade actors (`panel_actors`), match. The flash's
phase 0 also clears a byte at `0x801F2AA8` that nothing in the field overlay or the executable
reads.

The geometry colour grade behind `4C E6` (`colour_grade`), the object walk `FUN_801D5E20` and the
resident-table walk `FUN_801D8280` over TMDs off the disc, replaced a port that took a flat list
of colour words: a record's colours are its leading words, and the stride add the port's notes
called an over-run is the group's footer slot. The count table at `0x801F26F0` covers selectors
`0xC..=0x13`.

Three spawners return to the worklist's covered side (`timer_spawns`): the shutter `FUN_801DE754`,
the screen frame `FUN_801DE7BC` and the countdown HUD's install / remove `FUN_801D596C`, each a
whole-record compare against the allocator's answer.

The player tick `FUN_801D1344`, run whole with its callees logged (`player_tick`), holds the
pad-hold drain, the walk gate and [the order of the frame's legs](../../subsystems/field-locomotion/frame-law.md#the-player-ticks-legs).
The World ran the walk-regen tick after the step on every field frame; the tick runs it ahead of
the pad controller and only past the walk gate, and tests the system lock `0x1F800394 & 0x400`
there, which the step did not. The scene-transition actor `FUN_80021934` (`scene_transition`)
matches over whole transitions, both stream arms and the name-buffer rotation.

The flag-window picker `FUN_801EF014` behind `49 04`, the Uru Mais lift's floor list, with the list
cursor live beneath it, and its painter `FUN_801E6984` (`flag_window`) match the port's tick, row
loop and legend pens over the disc's two descriptors and generated ones. The submode open
`FUN_801D9C3C` seeds twelve words of the context block one by one, `0x801F3530` and `0x801F3534`
among them after the tail clear, where the port listed ten; the scene actor spawn `FUN_801DE478`
matches.

Feeding the naming screen's d-pad the auto-repeat word it reads (`_DAT_8007BB84`) showed the word
had never reached a host right. `InputState::set_pad`, the entry every host takes, hands the pump
the raw pad word, and the cursor auto-repeat `FUN_80035C24` masked it with the packed layout's chord
(`0xF00F`: the d-pad and the shoulders once byte-swapped). So a held direction never repeated in any
menu, and a held face button, Start or Select re-fired as a direction: a Cross held for a third of a
second walked a list down. The mask entry runs the repeat on the packed form.

The top-level command list and the Equip main window draw each hand in the mode the cursor word
names: `FUN_8002B994` mode `0` (static) under bit `0x1000`, mode `1` (the idle bob) otherwise, and
under bit `0x2000` a hand on every row in mode `4`, which bobs off the vsync counter. The port drew
one static hand; `pause_root` and `equip_main` now hold every hand's row and mode. The Status
screen's Skills page (`status_page`) matches: the Goods rows that grant a passive under `0x40`,
their pictograms, the three strings a row and their inks, and the "no skills" line.
