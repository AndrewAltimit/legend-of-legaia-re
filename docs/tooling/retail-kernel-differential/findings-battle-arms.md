# Kernel differential findings: battle arms, the move VM and effects

Part of [the retail kernel differential](../retail-kernel-differential.md): battle routines run arm by arm, the projectile, the move VM, the effect pool, the trail, the intro seeders and the crop.

The battle routines too large to run whole in one pass run arm by arm, each against the kernel its port keeps for
that arm. The Triangle arts-list driver `FUN_801D3444` (`arts_list_driver`) carries a caption latch `0x801F4E08`
the port did not have: the closed list's `View Hyper Arts list` is latched in the entry and stays up while a list
closed just before the entry ended slides out, which the port draws. The battle-result build `FUN_801D84C0`
(`party_panel_build`) publishes the context's `+0x1F9` buffer into two placement records, `0x59` and `0x65`, where
the port's list named one. The Final Heal sweep `FUN_801E6968` (`final_heal`) keeps the ability bit on a member
whose bit is set with no Lost Grail equipped, where the port cleared it; the engine still sweeps the whole party
after every step where retail sweeps the acting actor's target at the action's cleanup. The after-image walk
`FUN_80049348` (`afterimage_walk`) divides `8` by the anim rate with no guard, so a frozen actor's quotient is all
ones and the walk draws nothing, where the port drew a deep pair; and a monster at rate `1` samples depths `16` and
`32`, where the port clamped to `15`. The multi-cast readout `FUN_801E805C` (`value_readout`) draws a five-digit
row's narrow cells fourteen rows tall, not twelve, and its teardown head closes element `0x50` and drops the flag
when the string total is live, which the port's fragments did not compose. The damage finisher `FUN_801DDB30`
(`finisher`), called on its own with the two rolls, matches on the value, the Stone nullify, the strip, the rumble
and the summon XP; its Spirit fill stores each add as the halfword `+0x170` and caps the halfword, so a percent past
`0xFFFF` - a big hit on a tiny max HP - wraps under the cap, where the port saturated. The per-hit numeral
`FUN_801DF6B8` (`popup_numeral`) matches, its near arm included: under an OT depth of `0x80` the projection's
square is reseated `32` px from its near corner (`popup_near_square`), and the test answers depths on both sides.

Matched on their first run: the side-band tick `FUN_80056208` (`battle_sideband`); the battle floor's grid
`FUN_801D02C0`, both passes and every packet, the GTE answered by the interpreter's (`ground_grid`); the per-actor
draw `FUN_80048A08`, per object and the shadow (`actor_draw`); and the arts-entry build `FUN_801D388C` case `9`, the
four chip records (`arts_entry_build`).

The move projectile's slots in `FUN_801E09F8` (`homing_flight`), run whole pass after pass over every shipped
move-power record and mutations of it at every frame step, match `HomingSlots::step_pass` and the streak word's
`MoveFxStreak::tick_counter_by` on every slot's phase, child, position, heading and counter, the census, the spawns,
the drags, the tints, the shivers and the hits. They found two arms with no port. A flying slot calls the streak ribbon
once per `0xFF` byte of the `+0x12` list on every pass (`0x801E1284..0x801E12D8`), so the four records whose flight
list is four `0xFF` drew no bolts between the caster and the target. And the two lists do not read a byte alike: the
landing list's `0x64` is a screen flash (`FUN_80024E80(0x801C9070, 2)`, `0x801E14E0..0x801E1534`) and `0x65..=0x7F`
spawns nothing, where the port handed both to the prototype table; the flight list has no such test.
The menu side runs through a window-VM harness: the interpreter `FUN_801D6628` with its SCUS window-list helpers
live over a bump heap (`window_vm`), every program the overlay scan recovers chained at random and generated ones
over every opcode, the whole list compared node by node after each program. The port's window model created every
window with style `0` where the creator copies the descriptor's class word, never computed the park edge it slides in
from, and closed a closing window again and a sliding one from frame `0`, where retail leaves the first alone and
reverses the second's progress. With the helpers live, the sub-screens that wait on them run frame by frame
(`save_subscreens`): the terminal screen `FUN_801DD12C`, the Yes/No screens `FUN_801D6D38` / `FUN_801D8A58`, the
notice `FUN_801DD1B8` and the release wait `FUN_801DD26C`, with the list kernel `FUN_801D688C` live beneath them. The
save graph's Yes/No screens never seeded their cursor. The pause menu's own ready check, against the same
`FUN_801D6D38`, stepped on Left and Right and stopped at the ends, and moved before it confirmed; retail runs the list
kernel over two rows, wrapping, on Up and Down, with confirm and cancel ahead of any move.
The window walker's motion pass `FUN_80031AE4` runs in the same harness frame by frame, programs landing between passes
at frame deltas of `1` to `3`, the latch `_DAT_8007BB80` it leaves compared with every node: it matched the port's
`MenuWidgetState::step_motion` as written, and the menu's window-slide input lock
([field-menu.md](../../subsystems/field-menu/submenus.md#the-window-slide-input-lock)) stands on it.

The casino prize counter `FUN_801DC1CC` (`prize_exchange`), over every block of the disc's table, found the port
committing a redeem on the Yes press: retail stores state `3` there and commits on the next frame, which reads no pad,
so the jingle lands a frame after a silent Yes. The menu's decimal writers `FUN_80034B78` / `FUN_80034E4C`
(`menu_numerals`) decide each of nine places alone, and six copies in the port right-aligned a string instead: a value
wider than its field prints its overflow's non-zero digits from the pen in retail, where the port stacked them on the
first cell, and the zero-padded writer cut the value to its field. One kernel, `decimal_field_cells`, stands for
both. The HP and MP ink tiers `FUN_800349EC` / `FUN_80035EA8` match both hosts' readers, and the field's text
balloon, its spawner `FUN_8003C764` and handler `FUN_801DA7F0` (`text_balloon`), matches tick by tick.
The property-ramp ticker `FUN_80036D80` walks a list, not the slots: the installer `FUN_8003C5F0` links each
new slot at the tail through `+0x1A` / `+0x1C` (`0x8003C664..0x8003C688`) whichever slot its first-free scan
found. Two live ramps on one word therefore end on the newer one's value, where the port, walking slot order,
let an older ramp in a higher slot overwrite it. `RampScheduler` keeps the install order, and `ramp_pool` now
shares destinations. The motion VM's player box `FUN_801CF8AC` and its wander fan `FUN_801D5A68` match
`AmbientPlayerProbe` (`ambient_probe`) on the class arm every placement takes. The party-table rebuild
`FUN_801DE190` matches `rebuild_battle_party_table` (`party_table`), the kernel the battle entry's companion seat
reads; retail would also append Terra beside a full party or beside Terra, which the engine's seat refuses.

The move VM `FUN_80023070`, run over short random programs on a record of random bytes (`move_vm`), found the
loop's exit wrong: an opcode past `0x46` does not end the frame. The bound check branches to the epilogue
`0x80024150`, which adds the width the previous opcode left in `$a2` and loops; op `0x0B`'s jump-table word is
the same epilogue. The port ended the frame on the first and spun on the second. `move_vm::FrameStep` carries
the width across a frame, for `run_until_break` and the ambient part tick alike. Op `0x46` stores three words,
`+0xB8 = 1` and the sign-extended operand at `+0xBC` and `+0xC0` (`0x80024134..0x8002414C`), where the port
wrote two halfwords. Every other opcode matches over the whole record, op `0x3C` / `0x3D`'s pose block, op
`0x1D`'s global and op `0x21`'s deformation row.

The overlay escape `FUN_801D362C`, every sub-op with a host answering each global from a copy of the RAM the
arm touches (`move_ext`), found sub-ops `0x11`, `0x25` and `0x26` moving the 8-byte position vector
`+0x14..+0x1B` with `lwl` / `lwr`: a slot's fourth halfword is the vector's pad `+0x1A`, where the port saved and
restored the `+0x2A` mirror. The Bezier `FUN_801E45BC` splits each weight into whole and fraction in 32-bit words
over an `lhu` parameter; the port's widened form agreed only inside `0..=0x1000` and now transcribes the split.
Sub-op `0x29` negates its operand as a word (`negu` at `0x801D4418`), so `-0x8000` ramps toward `+0x8000`; the
port negated a halfword. The arm's destination is rung `op[2]` of the scene floor-height ladder at `0x1F80035C`, and its non-zero-duration arm installs a property ramp (`FUN_8003C5F0`, `0x801D43F0..0x801D4428`); the engine's world host had stored the end value in a sixteen-entry array nothing read, so the ladder neither moved nor ramped. It now writes `FieldTerrain::floor_height_lut` and ramps through a `RampScheduler` the field frame ticks. The curve's point is copied out as a whole SVECTOR whose pad is stack the arm never
wrote, so `+0x1A` after `0x0E` / `0x12` is not compared. Sub-op `0x3C` ramps toward the operand's `lh`, where the
port's fade request carries a byte; no larger operand is generated.

The battle effect pool runs whole (`effect_vm`): the init and pack fixup `FUN_801DE914` over the real
`efect.dat`, the spawn API `FUN_801DFDF0` over every effect id with the ids `4` / `0x13` side call, and
the walker `FUN_801E0080` frame by frame at frame steps `0..=3`, every master and child slot compared
and every pass-2 packet held to `child_billboards`. The spawn's randomized offsets are written into the
shared script buffer, so a second spawn of an effect re-deals the legs of an earlier master still
releasing children; the port kept them per master. Both entries also stand still once the battle-end
byte leaves `0xFF`, which the engine's spawn, walk and draw did not test.

The PROT 0900 screen-effect widgets run with their spawn and control APIs live (`screen_fx`): the shared
interpolator `FUN_801DE4C8`, the mask, the letterbox, the image panel and the scripted sprite, every
record field and packet frame by frame. The panel handler draws from its targets, so a `dur = 0` move
shows at once where the port kept drawing the old latch; and the sprite's `0x40` byte is tested once on
entry, so after a passed wait the next record dispatches whatever its first byte is, where the port
parked on a non-`0x40` byte.

The entity tick `FUN_801DA51C` (`world_map_entity`), over every state with its callees answered by
recording hooks, found the Activating state blocking the wrong actor: it sets and the transition clears bit
`0x80000` on the **player** (`_DAT_8007C364[+0x10]`, `0x801DA5C0..0x801DA5E0`, `0x801DA730..0x801DA74C`),
where `step` wrote the entity's own word; and the encounter roll receives the BGM poll `FUN_800243F0`'s
return (`0x801DA548`), which `FUN_801D9E1C` requires non-zero (`0x801DA16C`), where `step` passed `0`.

The field actor cull `FUN_801D79E8` (`actor_cull`) and the window rebuild `FUN_801D7B50` over every field scene's
`.MAP` (`window_rebuild`) match on their first run.

The battle weapon trail runs whole: the band emitter `FUN_800485BC` with the billboard projector
`FUN_800195A8` live beneath it (`weapon_trail`), its sweep driver `FUN_80048310` and the trigger
`FUN_8005112C`. The emitter hands the projector a box of half-size `1` and points all four of its
out-pointers at one slot, so the point it keeps is the last corner, a view unit right and down of the
control point, projected through the matrix the battle frame loads. The port projects through it too (the
hosts' `f32` battle view is a pixel off on about one point in twenty):
`FieldGteView::from_battle_pose` builds the integer matrix and `project_trail_point` stands for
the projector call, and the packets and their ordering-table links match.

The op-`0x45` camera mover's tick `FUN_801DC0BC` (`camera_mover`) has stores for nine of its ten pairs:
no block reads the focus Y pair `+0x1C` / `+0x1E`, so `0x8008911C` holds through a glide, where the port
walked it to the beat's target. The tick's tail re-rolls the shake jitter about the mover's own pose
(`FUN_801D9D30`'s arithmetic inline), which the port skipped while a glide ran. The arming
`FUN_801DD310` copies the live globals' low halves into the pair block and stores the duration as a
halfword the tick reads signed; the port armed on whole words. The tween builder `FUN_801D829C` and the
shake `FUN_801D9D30` (`camera_tween`) match.

The field-to-battle transition's seeders (`intro_seeders`), run with the production `IntroEnv`, showed
its trig tables swapped: `_DAT_8007B7F8` is the cosine table and `_DAT_8007B81C` the sine, so every
particle of `FUN_801CFBB4` / `FUN_801D0164` and every tile of `FUN_801D081C` tumbled about the wrong
axis and the swirl `FUN_801D1564` built its rings transposed. The heading was a floating-point
`atan2` where retail reads the bearing `FUN_80019B28`, and the radial seeder's root a float `sqrt`
where retail runs `FUN_8005AF0C`. The four seeders now match given the same draws, and the draws are
retail's own: BIOS `rand()` over the world stream, lent in where the transition's init found it.

The battle monster loader `FUN_80055468` (`monster_load`), over every monster at every slot, uploads its
CLUT row as a `256 x 1` rectangle from the pool's start, so the row's last sixteen entries are the 4bpp
page's first halfwords; the port wrote only the fifteen palettes. The page, the relocated primitives
and the upload gate on the acting seat's queue byte match. The party battle mesh's splice
`FUN_800536BC`, post-pass `FUN_80053898` and texture relocation `FUN_80053A28` (`battle_char_splice`)
match over the four player files and random loadouts, the TMD registrar `FUN_800268DC`
(`tmd_register`) over every TMD the raw PROT entries carry, the sprite arm `FUN_8002A5A4`
(`sprite_arm`) over every mode word, and the overworld sky band `FUN_801F73E4` (`world_map_sky`) over
random overworld cameras.

The visible-tile crop's decoration pass `FUN_801F7088` (`view_window`), run whole over random maps,
focus words, windows and region boxes, draws exactly the cells `view_cells` and
`ViewCells::decoration_visible` pass, hands its ground emitter the clamped window and restores the
scratchpad bytes after it.

The PsyQ `St` ring (`st_ring`), `StSetRing`, `StSetStream` with its window installer, the demux
`FUN_8005F024` on its memory-source path, `StGetNext` and `StFreeRing`, run as one stream of operations
over generated movies, matches `StRing` on every slot status, the cursors (`StRing::cursors`), the trace
codes and the frames read. The demux compares `chunks - 1` as a word, so a header claiming zero chunks
leaves its frame filling, where the port completed it.
