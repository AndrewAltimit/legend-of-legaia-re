# Kernel differential findings: streams, swaps, meshes and lists

Part of [the retail kernel differential](../retail-kernel-differential.md): the equipment selector, the BGM swap, the logo sequencer, the party mesh, the Items screens, scene packets and the list kernel.

The player-file streamer's equipment selector (`FUN_80052770` case 4) found the
port keeping the first entry that matched an equipped id, where retail stores on
every match and so keeps the last; retail also takes the section default when the
stored size is still zero. No shipped player file repeats an id inside a section.

The world-map text box `FUN_801EE90C` found a negative phase skipping the
text-actor tick: the bound test sends an out-of-range phase to the epilogue, not
past it. The horizon emitter `FUN_801D7EA0`, compared packet by packet, matches; its
multiplies now wrap as `mflo` does, so a large staged scale cannot overflow a debug
build.

The BGM swap poller `FUN_800243F0`, run from a changed track word through its first three stages to the payload
read (`bgm_resolver`), found the port's id-to-entry map two entries off from `2069` on. Retail loads
`_DAT_8007BC64 + id - 2000`, one linear run from extraction `988`; the port had routed an id through the
curated sound-test row's entry, a map that steps two entries past `1055`. So `jouine`'s `2071` played
extraction `1061` where a retail state shows `1059` loaded, and `town0e`'s `2070` played `1060` where retail
plays `1058`. The battle bank's tenth copy keeps its bytes under its linear id `2075`.
The fishing segment projector `FUN_801D5C2C`, the slot reel renderer `FUN_801D0FA8`'s faces and shades, the
warp fade repack `FUN_801D58F0`, the fishing pre-hook readout `FUN_801D2050` and Baka Fighter's pack walk
`FUN_801D4C50` match.

The slot overlay's per-frame marquee `FUN_801CFFF0` found the round pips lit from the left in the port, where
retail fills them from the right (one round owed lights the pip at column `0x40`), and a negative payout figure
dropping its units digit, which retail places unconditionally. Its init `FUN_801CEC94` expands the message bank
as `parse_messages` reads it, each texel the nibble times four. The dance overlay's entry `FUN_801CEF54` stages
what `dance_scene_entry` records.

The publisher-logo sequencer `FUN_801CEFD4`, run frame by frame from its state `0`, shows 35 black frames
before SCEA, 17 between SCEA and Contrail, two before PROKION and 18 after it. The port's session skipped
every settle, so its pass ran 504 frames where retail's runs 575, Contrail cut in as SCEA faded, and the title
opened early. The world-map controller `FUN_801E76D4` steps the focus Z word on Up / Down and X on Right /
Left; the port had the banks the other way round and panned the stored, negated words as world units, so the
top-view debug camera moved across the axis retail moves along.

The fishing result actor's draw `FUN_801D67BC`, run to its part loop, found the scale step keeping the low
halfword of each product, where the port grew past `i16`; no hook strength reaches a scale that wraps. Baka
Fighter's developer dump `FUN_801D553C` prints every action record's eight leading words and each live
sub-keyframe, where the port printed two columns; the port prints the routine's numbers line for line.
The ground emitter's cell loop `FUN_801F6D48`, the stage placement `FUN_801D6D60`, the tile board's install
state of `FUN_801EF2B0`, the fishing session machine's power meter entered at `FUN_801CF3BC` and the Hyper
Crush and Hyper Lightning stagers match.

The party battle-mesh assembler `FUN_80052FA0`, run whole for three seats from the loader's stream table, matches the
port's merged TMD, swing entries and texture uploads. Baka Fighter's cabinet `FUN_801CF388`, run over whole sessions
from boot through the secret rungs and the all-clear, found a won secret rung never clearing its override (the ladder
served the same secret opponent again with the stage frozen), the round index carried across matches (so a secret
rung's first-round intro never played), the tally state leaving on its first frame where retail holds two seconds after
the drain, the pause menu opening mid-exchange where the combat ticks gate it on the player standing idle, and the scene
suppress, two menu latches and the shutout tally a frame or a sense out. The anim commit `FUN_8004AD80`, entered at its
head, matches the cue-cursor seed and the tag ladder.

The Equip screen's candidate step `FUN_801D9C14`, entered, armed and run one frame per candidate row with the stat
aggregator live beneath it, found three defects. Window 25's trial block was summed off the record's live window as it
stood, where retail writes the candidate into the record and runs the aggregator first, so an accessory's HP, MP or
stat boost never showed as a rise on the Goods rows. The Remove row staged `0` where retail stages `-1`, so on an
accessory row the panel did not fall back to the worn piece's stat rows. And taking the last of a stack through an
equip left an `(id, 0)` stack in the bag where retail's by-slot consume empties the slot. The same run shows a retail
oversight the port does not reproduce: the trial's aggregator lowers a current HP or MP above the trial maximum and the
restore never raises it back, so hovering a candidate that lowers a maximum clips the character's current value. The
shop's party column `FUN_801D4C28`, run with its summer and the aggregator, matches the port's members, notes and
arrows, and the commit log's launch leaf `FUN_801DB7B0` matches the record the glide stepper then walks.

The Items screen's apply screens `FUN_801D8308` and `FUN_801D7FF8`, run from the confirm through the applier, the
aggregator, the bag's by-slot consume, the re-probe and the exhaustion timer against the field menu's Items session
on a `World`, showed the port's target confirm testing only that the member was alive. Retail runs the action
validator on the picked member, so the port spent a healing item on a member at full HP and an MP item on a full
member, accepted any member for a Hyper-Art book, and refused a book's owner while that owner was down. The records,
the bag, the cue and where the screen lands afterwards (the target rows again, the Use list or the command window)
match.

The summon installer `FUN_801F19EC`, run over every player cast's creature record off `summon.dat`, matches the record
layout the port reads: the name, TMD and pool words become pointers off the record, each part word a pointer off the
record or, for the seven big summons, off `*0x8007B85C + 0x44000` (where the previous slot's part pool lands, the pool
the port reads those parts from), and each part's links resolve off the record's table. The seat's resets match
`World::seat_summon_actor`, with the module's own seat-arm stores taken as the arm's.

The name-based scene-change packet `FUN_8001FD44`, run with its resolver `FUN_8001D7F8` over the define table the loader
builds, shows the buffer at `0x80084558` holding the destination's own label: on the shipped arm (`_DAT_8007B8C2 != 0`)
the packet copies the active buffer into it after the resolver has overwritten that buffer with the staged name. Every
block on the library cards carries the active label there, where the port wrote the scene the player had left. The pool
allocator `FUN_80020DE0` showed `Actor::init_allocated` leaving the clip rate `+0x6A = 0x10`, the neutral colour
`+0x74 = 0x808080` and the `+0x10` bit the allocator ORs onto every descriptor at zero; it also shows that retail does
not clear the record whole (`+0x16`, `+0x50`, the move PC `+0x70` and the tail past `+0x8F` keep the last occupant's
bytes). `main`'s mode loop `FUN_80015E90`, the object-table stamp `FUN_80024D78`, the three-actor talk spawner
`FUN_801D2D38`, the TMD renderer's corner loads in `FUN_8002735C` over every TMD on the disc, the FMV play loop
`FUN_801CF098`, the FMV master dispatch `FUN_801CEA3C` and the message-bar raise through `FUN_801D8DE8` match.

The touch post `FUN_801D5B5C` showed an encounter roll hold the port did not have: `_DAT_8007B604`, which the system
entity's idle state spends one game tick at a time in place of the region reader, so for eight ticks after a talk or a
prop touch (four after a record spawn, `FUN_8003BDE0`) no step is sampled, counted or rolled. The dialog SM's state-2
arm in `FUN_80039B7C`, over every text lead in the disc's records, showed the walk past shown text running on over zero
padding and other yield bytes, where the runner resumed at the page's dispatch byte. The fishing line actor
`FUN_801D4948` showed the catch celebration firing its stages off a stage word: the stage cue on the arm's second frame
rather than with the bursts, each stage once at any frame step, and the hand-back to the tracking sub-state.

Baka Fighter's developer keyframe editor `FUN_801D4FC8`, run one tick at a time over its globals, both actors and an
action table, showed the port's model of it wrong in three places: it installed or removed a keyframe whenever the frame
cursor moved, where retail does so only when the edit flag changes across the dev menu `FUN_8002B984`, which ships as an
empty stub, so never; it wrapped the action cursor at `0x11`, where that wrap is the fighter cursor's, tested unsigned so
a cursor stepped below zero lands on `0`; and it reset the frame cursor past `count - 1`, where retail resets at
`count - 1`. No shipped play reaches the editor. The run-to-next-text helper `FUN_8003CF7C`, the master frame driver
`FUN_80016444`'s pass plan, the `READ INIT` body `FUN_801CE9C0` (whose CLUT-row load at `(0, 500)` sets two of its
sixteen entries and takes the rest from the routine's uninitialised stack) and the animated-mesh renderer `FUN_8001B964`
posing a sprite-arm node's parts match.

The front end's tick `FUN_801DD35C`, run over every sub-mode with the card driver's words dealt at random, showed the
port's model of its card screens wrong in most handlers. The card check `0x15` had its two arms swapped (the any-button
return is the timeout prompt's, not the probe's); the main menu `0x14` stepped the title's row counter where retail steps
its own (`state[-0xe9c]`), stored the pick in the wrong word and ignored the two panel fades that hold its input; the
grid `0x0B` kept a Load's confirm on the grid and buzzed only on a valid cell; `AttractIdle` wrapped the epilogue's
cursor against a row count of `-1`; the format operation behind `0x12` had no phases, and its exit fired on phase `0x0D`
where retail leaves from `0x0C`. The epilogue returned early on any second argument, which is how the pause menu's Load
and Save (`(1, 2)` / `(1, 1)` from `0x801DAEB4` / `0x801DAF84`) call the routine, so their result re-routes, cancels and
cursors never ran; and the card words were read-only, so a staged operation never reached the epilogue's poll. A Continue
whose save has story flag `0x1A` set raises the debug-mode word `0x8007B98C` (`0x801DFB14`); the engine never does.

The list kernel `FUN_80032A44` tests its four directions as an else-if chain, so a frame holding two moves the cursor
once; the port applied every pressed bit in turn. The dev menu's camera row (`FUN_801E9F64`, `0x801EA1A4`) snaps the
camera on every frame it holds follow on, where the port snapped only on the flip. The window emitter `FUN_8002C69C`
draws nothing for a zero-by-zero centre rect. The window content builder `FUN_80030628`'s shop buy, Goods and landmark
lists, the typewriter count's substitution arms in `FUN_80036044` and the dev row drawer's readouts in `FUN_801EAD98`
match.

The command flow `FUN_801D0748`, run a pass at a time over generated pad words for each prompt, the attack and magic
target cursors, the armed round and the glide gate, showed the port testing the arms of a surface in an order of its
own. A refused ring arm fell through to a diagonal's second arm, so a cursed member's Right-and-Down committed Spirit.
A direction on the lit arm stopped the cross-button entry's highlight walk where retail passes on to the next, and a
Cross on the flee confirm did nothing under that entry. Cancelling the attack target cursor went back to the ring
where retail returns to the `Auto | Command` prompt. Every target cursor ignored the Up or Down that commits under the
directional entry, and the magic window's party cursor skipped downed members where retail stops on every seat. The
monster picker skipped the recent-target ring for monsters `0x97` / `0x98` under a `0x380` status and aimed Koru's
mode-3 cast at an engine seat where retail names the first monster seat. The spoils arm showed the Crimson Book's EXP
Boost unported: retail credits the member's share twice.

The window content builder's armament lists and spell lists, run against the equip session's candidate rows and both
Magic screens, match: the armament walk and its stat sort are now one kernel the equip session builds through. The window
walk `FUN_80031D00`'s number records drop a figure's interior zeros above its field when the figure is wider than the
field; the port's right-aligned layout agrees on every figure that fits. The Status pager in `FUN_801DA2A0` turns Left and
then Right on one frame, so pressing both lands where it started; the port took Left alone. Retail reopens Status on the
page it last showed, and the port opens it on the first. The list kernel's confirm cue overwrites the cue ring's last slot
where its cancel queues a new one.

Branch coverage of the field side found its own share. The field VM `FUN_801DE840`, run over the disc's scripts and a
synthetic operand corpus under seeded story flags, pad, region mask and halted or player contexts, showed `4C 4E` /
`4C 4F` halting where the nibble-4 head has already stepped six bytes, every `4C Fx` advancing where only `4C FF` does,
local-flag bits of 16 or more wrapping onto the low bits where retail's 32-bit shift stored with `sh` drops them, op
`3D` clearing the leader byte when it empties the list, `4C DC` matching item id `0` on an empty bag slot, and
`36 FF FF` running on where it waits out a field XA one-shot's drive word `_DAT_8007BC20`; and `4C C9` running on
where it holds while a BGM swap is in flight. Its operand reader `FUN_8003CE9C` sign-extends, so `4A` and the
7-byte `4E` forms read their operands signed, which the port read unsigned (no shipped operand reaches `0x8000`). The
camera mover `FUN_801DC0BC` keeps its progress in the halfword `+0x9C`, so a sum past `0x7FFF` goes negative and runs
the curve from there; the port clamped a wider integer and arrived. The ambient motion VM `FUN_80038158` resets the
actor's default-move record and wander state on a variant swap, which the port kept, and op `0x0D` compares unsigned.
The pager `FUN_801D84D0` zeroes the pad word while the automatic press counts, caps the picker slide's frame step at
4, and reads a resting picker's first Up or Down; the script runner `FUN_80039B7C` ends its pass on a stalled
`A1 <id>`, whose masked byte reads `0x21`. The part tick `FUN_80021DF4` leaves straight from the sound emitter's arm
on the tick it takes its stop request, with no move-VM run and no clamps. The BGM poller's stage walk `FUN_800243F0`,
run call by call against `BgmSwapPoller` at one call a game frame, matches.
