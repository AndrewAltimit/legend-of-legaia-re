# Kernel differential findings: battle init, assets and text

Part of [the retail kernel differential](../retail-kernel-differential.md): battle init, the card-load seat, the asset dispatcher, CD plumbing, the actor bind, text, the dance lesson and the contest hub.

Battle init `FUN_80055B6C` and the setup `FUN_800513F0`, each run whole with its loaders stubbed
(`battle_init`, `battle_setup`), found two things the port's battle entry did not do. The
[species-order rebuild](../../subsystems/battle.md#the-species-order-rebuild) had no port: a formation
of two species draws one `rand()` and, on an odd draw, opens with the other species in front, where
the port seated every formation as authored and drew nothing. And the setup draws one `rand()` a
seated body for its [opening clip phase](../../subsystems/battle.md#the-opening-clip-phase), where the
port started every idle on frame `0`, so like monsters idled in step. Both move the battle's
`rand()` stream from its first draw. The seat tables, both family addends, the scripted-fight byte,
the special-word arms, the battle tally, the rumble seed and both entry fades match.

The MAN installer `FUN_8003AEB0` (`man_install`), run whole over a generated MAN with the scene
control block reset and the map-install tail live beneath it, matches the port's pieces in the order
it runs them: the entry flag, the save permission, the back-from-battle flag stores with the
game-over hand-off and the escape clock's penalty, and the place-name banner with the flag it
consumes. One write has no port: system flag `0x16` is cleared on every scene load and raised only
under the boot latch `DAT_8007B71C`, so it reads "the first scene since boot". A card save taken in
such a scene holds it set, and no scene script on the disc reads it; the test holds retail to that
rule and leaves the bit out of the comparison.

The same run holds the card-load seat (`0x8003B764..0x8003B798`) to `SceneHost::arm_resume_seat`
over the position `read_retail_field_position` reads off the save block: the two position words
land in the entry operand and the arrival facing is zeroed. The one difference is the engine's own:
a save whose snapshot reads `(0, 0)`, never taken, gets the scene's seat, where retail seats the
party on the grid's corner.

The pad pump `FUN_8001822C` (`pad_pump`), as one stream of calls over digital and analog reports,
missing pads, the stick fold-ins on both sides of their dead zone, opposed directions and every
frame step, matches on the held, changed and pressed words, the 32-vsync word and the repeat pulse.
The frame-begin pass `FUN_8001698C` (`frame_begin`) matches on the SFX ring's aging, the audio
level's apply and the debug frame skip. The battle cue dispatcher `FUN_8004FCC8` (`cue_dispatch`)
matches over every id: the voice arm's two gates, clip slot, channel and read span, and the ring
arm's value, de-dup and cursor wrap; the port declines a voice id whose span is zero, where retail
starts a clip of nothing. The per-actor draw tick `FUN_800480D8` (`actor_draw_tick`), the party cast
trigger `FUN_801DBF9C` (`spell_trigger`), the side-band applier `FUN_801F12D0`
(`sideband_applier`, pass by pass from a turn's seed to the pass that drops its stage byte), the
action SM `FUN_801E295C` entered at its own entry on the Done band (`spirit_cleanup`), the map
install tail `FUN_8003ADAC` with the fade spawner `FUN_80024E80` and the positioned spawn
`FUN_80024C88` (`map_install`), the status element `FUN_8002C2E4` (`status_icon`) and the scene and
sound leaves in `scus_core_leaves` and `field_scus_hosts` match. The script target resolver
`FUN_8003C83C` is ported beside them as a kernel.

The asset dispatcher `FUN_8001F05C` with its registrars live beneath it (`asset_dispatch`), over
generated chunks of every type byte in both storage modes, installs what `decode` returns and
registers the members `parse_pack` and `vdf_entry` find; the flag types and the unknown ones touch
nothing. Run under the two walkers over every scene block, it registers each scene's models in
`SceneModelBank`'s order. The VDF record table at `0x80083E58` runs on across installs: `edbalden`
stages a bundle slot and a stream chunk, and a reader's buffer is the last one.

The streaming-chunk installer `FUN_8001E54C` (`chunk_install`) found the port stopping the walk at a
chunk shorter than a word, where retail reads the next word as the next header, and saturating the
type-3 budget arithmetic, which is plain wrapping subtraction. No disc stream carries either shape.

The CD plumbing runs with the drive stood in for (`cd_plumbing`): the libcd calls answer "done" and
the VSync a blocking wait spins on delivers the sectors the kick computed. The stream-file shims
and the cursor seek match `StreamFileHost` on the cursor, the deferred-op park and the bytes read.
The DMA primitives found the offline host reading from the last lookup's start, where the kick
reads from the cursor a completed wait advances (`0x8003E030..0x8003E050`), so a second read
repeated the first; the lookup not draining a read in flight; and the blocking wait answering `0`
where the bytes answer `2`. Only tests build that host. The stream load queue `FUN_8003DDA0`, the
overlay loaders `FUN_8003EBE4` / `FUN_8003EC70` and the read sync `FUN_8005EA84` match.

A large routine whose port is a slice of it runs whole with `Cpu::stub_outside` and its few live
callees hooked. The field initialiser `FUN_801D6704` (`field_init`) matches `field_spawn`,
`field_bgm_plan` and `field_prim_buffer_bytes` over every entry mode, and showed the two-part
one-shot `_DAT_8007B9B8` gating the BGM wait barrier as well as the read. Its environment words
vary too: sound-flag bit 2, the field and battle BGM sources, the descriptor walker's status (pack
read, scene objects, MAN decode argument), the field SFX bank latch and the read time the `0x7E`
floor absorbs, against `World::release_field_init_voices`, `SfxBankResidency::field_init` and
`FIELD_INIT_FLOOR_VSYNCS`. A MAN decode that takes the party-wipe arm (game mode `0x16`) skips
the BGM poll and keeps CARD INIT with both sources closed; the engine takes a wipe off the battle
instead (`take_party_wipe`), and its hold queues no field track. The boot init
`FUN_8001D424` matches the initmap sanitiser, the duel arena initialiser `FUN_801CF00C` its record
of seeds (`duel_init`), the battle loader `FUN_800520F0` the stage overlay it names, the mode-entry
prologue `FUN_80016230` its verdicts (`mode_transition`), and the part tick `FUN_80021DF4` the
mode-4 VRAM scroll, with StoreImage / MoveImage / LoadImage applied to a stand-in VRAM.

The actor render bind `FUN_80020F88` (`actor_bind`) found a failed node allocation leaving the node
bit `0x800` set in the port, where the failure returns ahead of the store. The contact broad phase
`FUN_801CF754` (`contact_candidates`), the list walk's emitter release `FUN_8002519C`, the pool
flush `FUN_80050E74`, the rect-copy enqueue `FUN_800468A4`, the on-screen test `FUN_8005126C`, the
MoveImage wrapper `FUN_80058490`, the record copy `FUN_800557B8` and the St frame latch
`FUN_8005ECD4` match.

The Throw Out confirm window `FUN_801D1B20` (`items_panels`) showed the port drawing the bag count
and the window's first prompt line after the item name, where retail seats both at
`WX + 8 + name[0] * 12` - the name's first byte read as a glyph count - which on this disc is
hundreds of pixels right of the screen ([the window](../../subsystems/field-menu.md)). The port keeps
its visible layout on purpose and carries retail's seat as the kernel the differential drives. The shop's root
window `FUN_801D4868` (`shop_panels`) showed the composed picker's hand two pixels above the pen
line retail opens it on. The save info panel `FUN_801E08D8` (`save_info`) matches once its numeral
fields walk the retail cell rule and its `Time ` label keeps the literal's trailing space.

The text expander `FUN_80036514` (`text_width`) showed the port folding retail's two passes into
one: a `0xC8..=0xCD` lead is copied alone and its operand read as the next token, and the
measurer's colour drop is the routine's own flag. The line renderer `FUN_80036888` and its two
wrappers (`text_writer`) match glyph for glyph, and settle where a label's `0x0E` line pitch comes
from: the renderer's own `0x7C` step, not the wrapper's `0x0D`. The cursor sprite `FUN_8002B994`
(`cursor_sprite`) matches over frame and bob; a still (mode `0`) call draws frame zero.

The memory-card layer (`card_bu`, `card_flow`) runs with the BIOS calls hooked and scripted. It
showed the session reset `FUN_801E0598` leaving the transfer phase and the open descriptor alone,
which the port cleared; the I/O machine `FUN_801E3294`, the poll fold `FUN_801E16E0`, the write /
format machine `FUN_801E13B8`, the directory classifier `FUN_801E1208` and the frame ticker
`FUN_801E1114` match. The developer menu's adjuster `FUN_801E9F64` (`dev_menu_adjust`) showed the
12-bit ring arm testing its two pad bits independently, and the row-action dispatcher
`FUN_801EA9B0` storing a phase on every one of its arms, not only the out-of-range one.

The dance lesson `FUN_801D0750` (`dance_tutorial`), run whole over the hall's data window, showed the
port's script was a caption walker and not the mode's controller. Its two free-dance steps wait on
`900` units of the frames-danced word `DAT_801D5150`, which the hall's state `10` raises; the port
waited on `900` points of score, which both steps clear on every frame. The lesson also holds the
song timer, raises the load gate that turns presses away while the Disco King talks, restocks the
triangles and sends the hall back to its count-in, none of which the port did. The triangle window
`DAT_801D5144` is stepped by the lesson's practice step alone; the port decayed it every frame of
every mode, and the whole-song differential had been patching retail's word to agree. The same
window reads retail's own word in `dance_floor`, with the miss window and the frames danced.

The beat track `FUN_801D2524` (`dance_hud`) opens its draw area through column `x + 0x50` (the
`E4` corner is the last column drawn) where the port cropped one column short, and lights its second
note while the human's closed chain flashes (`DAT_801D558C`), which the port had no writer for. The
HUD driver `FUN_801D231C`, the count-in banner `FUN_801D2D98`, the hit sting `FUN_801D3D78`, the
floor spawner `FUN_801D0190` (`dance_spawn`), the sprite-part emit `FUN_801D387C`, the face stamp
`FUN_801D03C4` (`dance_parts`) and the teardown `FUN_801D414C` match.

The contest hub `FUN_801CF870` (`muscle_hub`) matches `FirstVisitHub::tick` frame for frame through
a first visit, and shows a retail fault the port does not carry: arm `0x15` steps the state once
for its hold running out and once more for a skip press on that same frame, which leaves the hub on
an arm it does not have ([the hub's arms](../../subsystems/minigame-muscle-dome.md)).

The fishing tackle screen `FUN_801D0F5C` (`fishing_tackle`) draws an equipped lure's count in the
row's highlight ink, since the numeral draw reads the ink word the name left; the port drew it
plain. The bring-up `FUN_801CF070`, the help panel `FUN_801D72A0`, the centred caption
`FUN_801D73B8` (`minigame_panels`), the sky strip `FUN_801D24EC` (`fishing_sky`), the Baka Fighter
help panel `FUN_801D6CBC`, the cameo animator `FUN_801D6310` (`baka_cameo`) and the back-read loader
tick `FUN_801F6B24` (`panel_backread`) match.

The Status page's Magic list (`status_page`) showed the port drawing every row white while a spell
is latched for an exchange; retail writes the other rows in the grey ink (`0x801D42B4`). Both list
pages' empty-list line sat `0x13` px low: retail places it off the window record, not the page
body. The Moves page, the shop's buy / sell list hand (on its row's pen line, as the list kernel
seats it at `0x80032F84`), the sell panel `FUN_801D5AE8` and the game-over letter stager
`FUN_801CE844` (its GPU and CD calls stubbed) match. The dev menu's list picker `FUN_801ECA08`
showed the port running the row-action dispatcher on cancel; retail runs it on confirm and parks a
cancel in phase `2`. The command arrow `FUN_8003C310` and the pictogram emitter `FUN_8002C488`
are held to the cells the menu atlas bakes.

The lure tick `FUN_801D26CC` run whole from its entry, cast by cast through its `+0x22` states with the rod actor `FUN_801D1C5C`
ahead of it and the hooked fish, the cadence recogniser and the record live beneath it (`fishing_lure_tick`), against
`PondSession::tick` on one pad script, found three. The fish did not tick on its strike frame, where the hook arm's word opens
the tick's gate the same pass, so every fight ran a frame behind retail's `rand()` stream. A hooked frame still takes the
band segment's strike draw and throws it away, and the port drew none. The rod's bend clamp is the bound less twice the fish's
surge, where the port stored the bare bound on a note that the surge word stayed zero. A cast that lands inside `0x136` is also
an empty line on its landing frame, where the port waited a frame in the water.

The positional emitter's release `FUN_800250D4` (`sfx_emitter_release`) walks the row's own count and skips a negative first
voice. The session's emitter ops clamped the count to one and filtered per voice, so a runtime-bank row of count `0` keyed and
released a voice retail never touches.

The dance hall's floor pass `FUN_801D2A10` found the step-marker lookup keyed on
the wrong cell: retail asks the kind-1 tile table about the neighbour cell the
tile record's `+6` / `+7` delta points at, and the port asked about the spawn
cell. The shipped hall's marker tiles carry zero deltas, so its ten markers are
unchanged. The same differential split the floor's other pass
`FUN_801D3A2C` / `FUN_801D6BBC` off it: that walk runs the columns outer over end
coordinates, tests the neighbour's block bit and raises the actor's `+0x10` bit,
so it has its own kernel.
