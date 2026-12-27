# Field script VM: engagement and the system script

Part of [the field script VM](../script-vm.md): how a touch or a talk engages a record and what the system script runs.

A context runs only while its `+0x10 & 0x100` (engaged) bit is up: the
per-actor tick `FUN_8003BC08` hands it to the runner `FUN_80039B7C`, which
steps opcodes until one of the three slice stops ([scheduling](scheduling.md)). The runner is also
what ends an engagement. When the op it just executed is a raw `0x21`
(`0x80039E20`), it clears `0x100` and decrements the frame count at
`*(0x801C6EA4)+0xA` (`0x80039E68..0x80039EE4`); when that count reaches zero
it clears the player's `+0x10 & 0x80000` again. On every frame it steps a
context it raises that player bit (`0x80039DB8..0x80039DD4`), which stops the pad while a script runs.

So a placement's script is a sequence of **interactions**, each running
from where the last one's `0x21` left the PC to the next executed `0x21`.

A placement can also be engaged by another script. Any script can set the bit on another actor with a cross-context `CFLAG_SET` (`B1 <id> 08`): the
write lands on the actor `FUN_8003C83C` resolves `<id>` to, and the per-actor
tick `FUN_8003BC08` runs it through `FUN_80039B7C` from its own PC on the next
frame (`0x8003BD10..0x8003BD38`). `tunnelc`'s Xain is the case: his record
stages the fight with `3E FF 0A`, `21` (`+0xC41`), and on the post-battle pass
the system script tests `0x361` and runs `B1 0C 08`, which resumes his record
at `+0xC45` - the scene after the fight, where `0x1D5` is set. The engine runs the engagement as the interaction timeline that a touch resumes
(`World::drain_placement_engagements`), and a talk that ends on an executed
`0x21` leaves the placement context's PC past it, as the shared retail context
does.

A spawned partition-2 record is the same kind of context, and an executed `0x21`
ends it for good. `FUN_8003BDE0` allocates it from the template at `0x80073E88`, whose
tick is `FUN_8003BC08`, and sets its engaged bit directly (`0x8003C0A4`), so the
runner's `0x21` exit clears that bit as it does on a placement. Nothing raises it
again: the spawn links the context into the list at `0x8007C34C`, and the id resolver
`FUN_8003C83C` walks `0x8007C354` (plus the `0xF8` and `0xFB` special cases), so no `B1 <id> 08` reaches it. Bytes after such a stop run only if a jump leads to them.
`rikuroa` `P2[54]` depends on it: the Yes arm of Noa's "take me with you" plays the
join and stops on a `0x21`, and the bytes after it are the No arm's brooding and its
second ask, which only the first picker's No jump reaches. The No arm's last ask jumps
back over its picker until the answer is Yes, so a backward jump over a picker is a
wait, not a wrapped record. Port: the slice runner ends any record on an executed
`0x21` (`World::run_spawned_record_slice`); disc-gated pins
`crates/engine-session/tests/rikuroa_genesis_tree_noa_join_disc.rs` and
`crates/engine-scene/tests/record_stop_marker_disc.rs`, which lists the partition-2 records with code after a stop.

A walk-on record can engage an actor in the same way. `cave01` `P2[9]` (gated on `0x15A`
clear) walks the player to `(81, 64)`, turns them to Terra and runs
`B1 03 08`; Terra's record then plays its stage-`0x159` lesson from its
interaction cursor, with no button press. The engine queues that engagement
from the spawned-record slice as it does from the system script.

The system script reaches placed objects the same way. `rugi`'s `P1[0]`, once
the wall is opened (`0x57B`), freezes the two gate leaves on the first frame
of their clips with `CC 01 35` / `CC 02 35` (`+0x62 = (+0x62 & 0xFF7F) |
0x20A`: hold, restart, clamp - the lowered pose) and parks partition-0 record
6, the stone block the opening leaves behind, with `A3 06 7F 7F`. Both land on
the objects' actors, whose anim tick and draw read them on the next frame; the
engine routes a system-script `MOVE_TO` to any resolved channel and the
clip-control writes (`AB` / `AC <id> <bit>`, `CC <id> 35` / `36`) to a resolved
object's channel and its prop clip (`World::step_field_cross_context_actor_op`).
A touched object's own record reaches its neighbours the same way: `tower`'s
lift records open and close the partner lift's door one floor away with
`AC <id> 07` / `AB <id> 03` / `B1 <id> 00`, and the prop runner steps those
words on the partner prop (`World::cross_context_object_prop`; see
[`field-locomotion/doorways.md`](../field-locomotion/doorways.md#prop-door-rides)).

The player is one more target of the same resolve: `FUN_8003C83C(0xF8)`
returns the player object `*0x8007C364`, so a system-script `A3 F8 <x> <z>`
seats the **player**, and the identity compare at `0x801DEC7C` (the resolved
object against `*(0x8007C348 + 0x1C)`) takes the player arm, the camera
re-centre `FUN_80017EC8` on the operand tile. The inn dreams depend on it.
An inn that plays a dream sets a return flag and changes scene to `dream`
(`retock` `P1[26]`: `55 88`, then `3F .. DREAM 40 40`); `dream` `P2[5]` reads the flag and returns the party with a `0x3F` whose entry tile is the
off-map `(0x7F, 0x7F)`, and the destination's entry script does the seating:
`retock` `P1[0]` tests `0x588`, raises `0x57F`, clears `0x588` and runs
`A3 F8 F4 8B`, the inn bed at world `(14976, 1536)`. Stepped on the system
context, the seat landed on the system context's own words and the party
woke on the hide tile. The engine steps the op on a player stand-in context
(`World::step_field_player_move_to`).

A mid-talk glide on the talker itself (`37` / `41` / `47` with no target
byte) pauses the record (`+0x10 |= 0x400`) until the walk kernel clears the bit in its last frame (`FUN_8003774C`). The engine's talk runner plays no walk
leg for the talker and takes the step as done; otherwise the bit stays up and
the dispatcher's halted-target early-out ends the talk at the next
cross-context op (Xain's second stage, `41 07 C1` then `AC 0C 08`). A
spawned placement starts disengaged: the spawn pre-run clears `0x100` before
it runs the `0x24`/`0x25` spawn section (`FUN_801D3F24`), and the talk body
after that section's `0x21` waits for a touch. The Rim Elm bee beat
(`town0c` / `town0b` `P1[21]`) shows why the boundary matters: its body ends
`50 00` (the scripted-loss latch), `3E FF 03`, `21`, then jumps back to its
flag dispatch. The `21` ends the interaction in the fight's own frame, so
the fight does not fire again until the player touches Nene again.

A touch engages a placement whether or not its interaction carries text.
Nothing on the path reads the script. The probe `FUN_801CF9F4` walks the
actor list, skips an actor whose `+0x10 & 3` is non-zero (a record's `31 00`
makes its placement touch-exempt: `vell` `P1[4]` on `P1[3]`'s seat neither
answers nor shadows it), box-tests the rest
and stores the hit in the player's `+0x98`. It stores every hit
(`0x801CFB40`) and never leaves the walk early (`0x801CFB64`), so where two
boxes cover the probe point the later actor in list 2 (`_DAT_8007C354`)
answers; a dump of that list holds the player, then the partition-1
placements in the spawner's index order, then the partition-0 objects, with a
placement a script seats later linked at the tail
([`autorun_actor_list_order.lua`](../../../scripts/pcsx-redux/autorun_actor_list_order.lua); `World::field_interact_probe_hit` ranks by placement index). The word the probe returns ORs `1` for
a hit of the touch class (`+0x10 & 0x40020000`) and `4` for any other
(`0x801CFB44..0x801CFB60`), and the caller posts on bit `1` alone, to the link
(`0x801D085C..0x801D086C`). So the touch goes to the last actor boxed once any
boxed actor was of the touch class, which need not be that one: a placed
object, later in the list, takes the post from a person the same point boxes,
and among objects the last placed answers (`World::field_interact_target`,
held to the probe and its caller's rule by `retail-exec`'s `interact_probe`).
A walked retail press against `retock`'s shop counter captures it: the post lands on the
counter, a touch-class object boxed after the shopkeeper `P1[26]`, and the counter's record hands
the touch on to him through op `0x31`
([the press](../../reference/re-settled-threads/field/movement-doors.md#the-press-and-the-object-behind-it)).
A walk of every scene's placements finds six people a solid object's box
shadows this way from at least one standing spot, three of them from every
spot: `jagaroom` `P1[17]` and `koin3` `P1[6]` / `P1[10]`, each standing on an
object's own footprint, whose record is the idle tail `21 26 FE FF`. The touch post `FUN_801D5B5C`
(`0x801D5BB0..0x801D5BBC`) then ORs `0x100` into that actor's `+0x10`
unconditionally, and the context runner `FUN_80039B7C` steps the record from
`+0x9E` until its `0x21` stop. A capture agrees: in `retock_field_card_boot`
the script contexts of `retock` `P1[32]` - a stand-in placed at `(121, 14)` while `0x357` is set and `0x33B` clear - and of the text NPCs around it carry
the same context flag word, `0x08020886`, and the same state, a PC parked one
past the spawn section's `0x21` (`+0x24` for `P1[32]`). Its whole interaction section is `76 3C 08 00 44 65 21`: a spawn
of `P2[16]`, or with `0x63C` set of `P2[33]`, Eliza's Seru-bride scene (it
raises `0x33C`, the flag that seats `jagaroom` P1[8] where the party can reach
it). The port installs a text-free placement's interaction when that section
(spawn terminator to the next raw `0x21`) decodes cleanly and holds any op but
flow (`man_field_scripts::placement_scripted_menu_record`): a save point's
`49 01`, an op-`0x44` spawn, or an actor's own motion. `tunnelc` `P1[6]` is of
the last kind: it drops from its ledge in five steps of `4C 42` and `41 06`,
shakes the camera and raises `0x3DF`. None of the records such a touch spawns
changes scene; `crates/engine-scene/tests/field_text_free_spawn_touch_disc.rs`
prints the set.

A section that raises another actor's mark is a talk proxy
(`placement_talk_proxy`), and the ops it aims at other actors ahead of the
hand-off run first. `jiji`'s inn `P1[3]` calls its keeper to the mat and
turns her (`A3 0D 3F 51`, `B8 0D 84 00`), then hands her the talk.

A seat op links its target at the tail of the placement list (`FUN_801D81E0`), so a speaker the
proxy seats stands behind it, for any index. The walk reaches her on the frame of the touch,
and her record engages the player there (`FUN_80039B7C`). The placements between the two still take
one step of their streams on that frame. The end of a talk follows the same list: the placements
ahead of the speaker stand for one more frame. `conc3` flat `68` is seated by `P2[10]`
(`A3 44 1D 24`) and has no stream, and all four walkers of the scene are ahead of it.

The **scene system script** (ctx `0xFB`, MAN `P1[0]`) is also an ordinary context. `FUN_8003AB2C` binds it to an actor whose tick is the SYSTEM entity SM
`FUN_801DA51C` (actor descriptor `0x80073EA0`), and that SM's tail
(`0x801DA750..0x801DA7C4`) is the script's driver:

- nothing runs while the entity state `+0x8A` is non-zero - a committed
  encounter or scripted battle;
- a pass already open (`0x100` up) continues (`0x801DA78C`);
- a new pass starts only while the player's `+0x10 & 0x80000` is clear (`0x801DA794..0x801DA7AC`), that is, while no other context controls the player.
  The system node stands ahead of every record in the walk, so it reads the bit
  as the records left it a frame ago: a record that closes frees the pass on the
  frame after (`town0b` `P2[19]` and `P2[28]` park on their `21`, and the scene
  script's zone shot lands a game frame later). Port:
  `FieldVmState::engaged_ahead_of_records`.

A scene's system loop therefore does not run during an NPC's script, a spawned record or a cutscene. In `town0c`, `P1[0]`'s loop tests `0x5C0` and spawns the bee
fight's outcome record `P2[29]` (a flag-1 test at its head); `P1[21]` sets
`0x5C0` eight frames before its `3E`, and the loop reads it only on the post-battle pass, when flag 1 contains the outcome of that fight.

The bit is the runner's raise on a frame it steps a context
(`0x80039DB8..0x80039DD4`), so a walk-on record does not hold the pass of
its own first frame: the tile dispatch spawns it in the player tick, and its
first slice runs on the frame's walk behind the system node, whose pass opens
first. `town0e`'s `P1[0]` turns the Village Elder (flat `30`) onto the player
on every pass with `CC 1E 85 00 00 F8`, a zero-budget face-at the placement's
own tick snaps (`FUN_8003BC08` `0x8003BD50` into `FUN_8003774C`, the store at
`0x80037F04`, write-watched on PCSX-Redux); filmed from
`town0e_epilogue_vahn_alone` with the player stood on `P2[6]`'s walk-on tile,
the Elder faces the new tile on the frame `P2[6]` first runs, and holds that
heading through the beat. The port runs the frame's system slice ahead of a
record that has not yet stepped (`World::step_install_slice_ahead_of_records`,
gated on `World::engaged_bit_holds_system_pass`).

The battle intro between the commit and the fight is its own slot-A overlay
(PROT 0979, own content `0x4000`), loaded over the field overlay's head -
the field frame pump `FUN_801D1344` included - so no field context runs
during it.

Text is part of the same runner and is not reserved for cutscenes: when the
next byte is a text segment, the loop stops and the context parks on the one
shared dialog box (`+0x9C = 2`) until it closes, whichever context reached
it. Only one context can use the box at a time: a context that reaches text while the box
is taken sits at `+0x9C = 1` and claims it only once the state word
`0x801F2734` reads free (`1` / `4` / `7`, `0x80039F9C..0x80039FD8`), while
every context that is not on text keeps its slice - the runner gates on the
context's own `+0x9C`, never on the box. A record spawned by op `0x44` in free roam (`town01` `P2[25]`, the FMV that leads to `town0b`; `town0e` `P2[5]`, the ending's hop to `edteien`) shows
its lines and runs on past them.

A conversation is the same runner on the talker's context, so a
cross-context op inside it resolves its target byte like any other
(`FUN_8003C83C`): `A3 F8 x z` seats the **player**, `CD F8 ..` tests the
player's box, and `CC <id> 51 ..` walks the placement `<id>` names, not the
talker. A `4A` wait parks the talk wherever it sits, before its first box
included. `town0b`'s path out after the mist hangs on all of it: `P1[37]`'s
night-before talk ends `A3 F8 20 63` then `21`, seating Vahn on the
walled-in `P2[8]` tile `(32, 99)` so the crossing fires once the talk
releases him (the village gathering, which raises `0x231`); the elder's
`P1[55]` opens every talk with `CD F8 1E 5B 21 5C`, and only from inside
`[30..33, 91..92]` does its `0x231` arm run - it waits eight frames, then
sets `0x141` and changes to `map01`. The south gate stays painted shut
(`P1[0]`'s `4C 71` rectangles while `0x147` is set and `0x141` clear).

A placed object is a target like any other. A talk's `AB` / `AC` / `AD <id>`
(the clip-control word `+0x62`), `CC <id> 35|36|41` and the cursor test
`CC <id> 8C` (`+0x68`) read and write the door or prop `<id>` names. A door
can hand its touch to a guard: `bylon`'s hall door `P0[19]` engages the West Voz monk `P1[33]` with `B1 44 08` and ends, while `0x2A0` is clear. Once Maya has given her word (`0x29E`) his talk tests the door with
`CC 13 8C 06 00`, and the door on frame 0 sends it to the opening: `52 A0`,
the door's swing (`AC 13 07`, `AC 13 01`, `AB 13 03`, `B1 13 00`) and a
wait on `P0[15]`'s end latch (`AD 0F 08`). From then on the door's own script handles the push, because `0x2A0` is set.

The port applies those ops to the object's prop words, as the prop runner
and the spawned-record slice do (`World::cross_context_object_prop`). Run
on the talker's context, the cursor test read the monk's idle clip. Off
frame 0 it ended the talk at its `21` with `0x2A0` still clear, so every
push replayed his lines. On frame 0 the channel poke `B1 13 00` dropped the
door's collision but the swing never reached it, so the player walked
through a shut door. `retock`'s dresser talk (`P1[46]`, `CC 0D 8C 18 00`)
and `ropeway`'s paper (`P1[21]`, `CC 07 8C 18 00`) drive their objects the
same way. Disc-gated:
`crates/engine-scene-host/tests/bylon_west_voz_monk_disc.rs`.
