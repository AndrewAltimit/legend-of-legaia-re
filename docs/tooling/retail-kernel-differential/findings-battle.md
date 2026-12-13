# Kernel differential findings: battle kernels

Part of [the retail kernel differential](../retail-kernel-differential.md): stats, hits, the round, the bag, the action state machine, casts, Auto and the field VM.

The first routine in it, the stat aggregator `FUN_80042558`, showed its grant
and revoke scans had no port at all, behind a module heading that tagged them
ported. Nothing in the engine put a Talisman's summon or a final-form Ra-Seru's
summon on a spell list ([the mechanism](../../reference/glitches/summons-and-jette.md)).
It also showed the record's live stat window was only rebuilt for HP and MP, so
an accessory's percent boost never reached the status screen's ATK.

The battle seed `FUN_80053CB8` showed the port clamping after the flat equipment
bytes where retail clamps before them. The level-up applier `FUN_801E9504` showed
the stat jitter was never enabled on any host, so every level-up took the curve's
exact mean and drew none of retail's eight `rand()` calls a level, and that the
six battle stats had no cap on the way up.

The melee resolver `FUN_801EC3E4`, run whole against `World::land_melee_hit`,
showed that a clip's `+0x7A` selector inflicted nothing on a normal swing (Venom,
Toxic, Rot and Curse were only rolled on enemy specials) and that a Stoned
defender still took damage when its Stone was the raw status word a cast writes.
It also showed the Mystic Shield stopped no plain swing and halved instead, the
block breaker's quarter damage and the drain clip had no port, the shared
finisher's no-damage floor had been wired onto a routine that has none, the Spirit
percent wraps at a byte in this routine alone, and a block the roll grants spends
the approach terms even when the verdict is then overturned. Seated with the
clip's power run, the strike cursor, the stream and its entry table, it showed
the blocked hit's copy of the apply look-ahead skipping itself in action states
`0x6E..=0x77`, where the port landed the total early.

Its second round, with the Seru absorb staged, the `0xB3` cell, the vibration
row, Terra on seat 2 and monsters striking each other, showed a monster
attacker's hit computing the apply look-ahead that both copies skip for any
attacker past seat 2, the grunt sounding on a hit that does not land the total
or on a broken block's pose (retail's grunt sits behind the apply arm and
reads the pick ahead of the pose override), and the Mystic Shield's rumble
written only for a party attacker.

Its third round compares what the hit leaves on the seats: the impact tint
`+0x04`, its blend `+0x0C` and selector `+0x21F`, the attacker's cue cursor
`+0x1F6`, and the defender's facing off seeded ground and body pairs, with the
bearing `FUN_80019B28` run live. It showed the Mystic Shield's tail turning the
defender onto the attacker on a hit that lands: every arm of the routine falls
into `0x801EEB60`, whose test is the shield word and the attacker's clip alone,
so a block breaker that overturns the shield still turns the struck monster.
The port turned it on the blocked path only. The same tail stores a root speed
of `-4` into the first entry of monster record 0's clip table (`0x801EEBA4..
0x801EEBB4`), the idle of the monster on seat 3 whoever was struck, which the
round compares too.

The anim node tick `FUN_80047430`, driven through World seams with the range
poll given, showed two arms with no port: the Seru-absorb puff behind a
natural end (effect `0x14` at a downed seat committed to idle while a Seru is
staged, and cue `0x1B` once an action), and the walk gates on
`DAT_8007BD71`, which stop the hit and effect-script walks once the battle-end
signal is up while the cue walk runs on. A cast-sequence film across a `rikuroa`
kill that absorbs then showed the port puffing one clip early: the arm reads
`+0x1D9`, which is the reaction channel's entry while a reaction plays, so the
fallen monster puffs when its death entry ends and leaves it on idle, sixty
vsyncs after the knockdown's end, where the port had tested the action
channel alone ([the film](../cast-sequence-oracle.md#the-seru-absorb-puff)).
The same film, run four hundred vsyncs past the end-of-action gate that raises
the end signal, shows no ring cue on either side after it and the win pose's
camera agreeing once the pose's `rand()` pick is seated, so on this fight the
walk gates have nothing observable to stop. No film yet shows a hit or effect
walk the gate cuts.

The item applier `FUN_800402F4`, run on a monster's casts, showed a class-1 group
heal on the monster side walks the four monster seats `3..7` and stops short of
the summon seat, which the port's walk included. No arm of it pushes a damage
number, so a use that restores nothing shows no `0`.

The spoils arm of `FUN_8004E568` showed the port paying EXP and gold for every
seat in the formation, where retail pays for a seat that died and was not
captured: a Seru the Ra-Seru took pays nothing, and neither does a monster that
ran. The level-ups draw `rand()` ahead of the drop walk, and the port drew them in
the other order, so a level-up changed which item dropped. A Stoned member takes no
EXP and is not counted in the split, a fallen member's Items Up still counts because
the EXP loop has stood them up at 1 HP before the scan, and a level 99 member keeps
earning up to the record's cap.

The monster flee roll `FUN_801EC0DC` read the fleeing monster's INT back off its
record under the scripted fight's profile even in a random encounter.

The round opening showed four more. A fallen actor draws its initiative roll, and
the port skipped it, so a fallen member shifted every later roll. The written turn
order of Tetsu's spar and of Cort's final form had no port. The formation roll's
spread divide has no guard: level sides divide by zero, the chip leaves the raw
draw as the spread, and the port neither drew it nor added it, so an evenly matched
fight had no ambush and no pre-emptive strike. The status tick read the typed status
list where retail reads the word, so a poison a cast wrote never drained; poison
wore off on a timer retail does not have; and Life Grail and Magic Grail restored
nothing in battle.

The action validator's kernel matches over every arm. Its battle host read the raw
word alone, so a member poisoned by a hit had nothing a cure could target.

The sound driver runs through [its own harness](../../subsystems/audio/differentials.md#the-keying-differential),
because a track takes minutes of vsyncs and the SPU has to feed `ENVX` back: libsnd's `FUN_80062F98`
over a state's RAM, its registers applied to the port's `Spu`. It found the note-off keyed on channel
where `FUN_8006688C` keys on program, a pan or volume event missing voices already released, the
sequence volume re-reading a moved pan, a pause leaving tails sounding, and the allocation scan reading
live voices where retail reads the flush's own record, which had voice numbers apart in every score.

The bag's accessor family, run as a stream of mixed operations, showed normalize
`FUN_800423E0` to be one pass of two cursors rather than a whole compaction: one call
can pass a hole by, and the slot order after it differed from the port's. The walk
step's wall probes `FUN_801CFE4C` match, except that a negative coordinate wraps
through the grid's masks where the port called it a wall.

The monster picker `FUN_801E9FD4` found a walk that matches nothing drawing a physical
target and a full swing budget the retail seat never gets; a zero-gauge monster with
no base gauge never arming its swings; the interrupt arm of monsters `0x28..0x2A`,
`0x7F`, `0x85` casting at members who had already acted or were Stoned, with the wrong
denominator on `0x29`; monster `0xB6` casting past its five round cases; Tetsu's
post-amble missing whole; and a pass that failed on its target forgetting the cast it
had stored. The generator's spell ids stop at the table's end, and a second test holds
every shipped record to that bound.

The encounter roll `FUN_801D9E1C` found the anti-repeat latch cleared on every scene
entry, where retail's one global stands across them; the counter, the rate shifts, the
story-group walk and the region's battle setup all match. The death arm of
`FUN_8004AD80` and the MP-cost leaf `FUN_80035394` match. The death arm's table test
leaves out row `0xBF`, which holds the neighbouring table's `[9, 0]`: retail would add
item `0` there and the port refuses it, and a second test holds that no shipped monster
reaches such a row.

The applier's battle path `FUN_800402F4`, over every item the battle menu offers,
found Medicine and Antidote reading the typed status list where retail masks the word;
MP items restoring a fallen member, where the arm gates on HP; the MP readout `+0x178`
unwritten; a Phoenix restoring a flat quarter where retail restores `40% + rand %
(max / 8)`, drawing `rand()`, clearing the status word and the gauge boost and
restoring the live gauge; and Fury Boost landing on a fallen member. The whole arm ran
at the commit: the action SM calls it at state `0x3F`'s timer (`0x801E4134`), so a heal
showed on the bar before the user moved, and any `rand()` it drew came ahead of the
band's. The Point Card was not offered at all, on a catalog note that no item reaches
its arm: it does, by id, through state `0x3E`. Selectors 9 and 10 match.

The Arts entry `FUN_801D0748` state `0x50`, driven with a pad script, found a pool that
cannot pay the first command leaving for the review screen with an empty string, where
retail stays in entry. The round sweep `FUN_801D88CC` stops at seven slots, so a fifth
monster seat keeps its spent gauge and its stream; the port reset it. The magic-level
check `FUN_801E70BC` matches.

The walk step `FUN_801D01B0`, with its helpers, found the port reading the held mask
where everything after the slide resolver reads the resolved one, so a skid along a wall
neither turned the player nor took the diagonal's quarter off. The cut also has a camera
mode gate the port lacked, and the terrain slow tile had no port at all.

The queue builder `FUN_801EED1C`, with its learn check and the Super applier, over the real
art banks, found the Spirit price charged after the walk instead of gating it: an art the
gauge could not pay still ran, for nothing beyond an empty gauge. A learn verdict of "not
known" dropped nothing; the Miracle row landed only on a whole-string match, not on the
walk's run, and left the later groups reading arrows it should have covered; and a limb
rotted after the entry kept its swings.

The Spirit block of the action state machine's cleanup arm, `0x801E5D60..0x801E5E8C`, run on
its own off the disc against the Done band, holds the port to the arm that pays an art's
price: the accumulator comes off the gauge ahead of the action's own `+8` or `+0x20`, the two
AP Boost passives and the cap, with the gauge left alone until then.

The state machine itself, run from its entry one pass per state against
`battle_action::step` over a host that logs the element calls, the cast-effect driver
and the cues (`action_sm`), found the end-of-action sweep clearing only the ghost
bits, where retail also clears every slot's impact selector and, on a living actor or
a party seat, the render flag and the capture byte; the Done band recomputing the
turn order with nobody standing; the strike loop's terminator skipped on a pass that
held a swing in flight; the Attack x2 refill demoting starters past the sixteenth
entry; the cast band reading the sentinel for the byte two behind a cursor under 2,
where retail reads the category or the target; and the summon route leaving before
the stream cursor steps, and opening for a monster caster. The opening states, the
Spirit band, the Seru band, the strike return and the wipe scans with the victory
re-pick match.

The anim commit `FUN_8004AD80`, from its entry down the monster death arm, found the
defeat cue silent in a scripted fight whose formation holds a second monster, where
retail's gate opens on the formation's second cell. Its art install, the
SpecialStarter's voices and the shout call match, and so do the actor pass
`FUN_8004CE2C`'s clip-tag arms, Jette and Dohati hooks and status CLUT uploads, the
frame driver `FUN_80046A20`'s exit pass and rumble decay, and the presentation tick
`FUN_80050120`'s scene ramps.

The World-only arms run through `world::arm_drivers`: the commit's reach snap, the
Mystic Shield arm, the frame driver's backdrop spin and the fade's sink match. The
Jette count, which clears the formation's second cell once Jette and his clones are
down, had no port, and the fade's lone-fight latch was skipped behind a staged Seru
absorb or a capture. Running the rest of the state machine found the War God Icon's
pair counter never reset at the walk's arrival, so only a battle's first pair replayed;
state `0x40` leaving a pass early, without its hold on a reacting target, its category
clear or the Fury Boost bar; the spell plate never sent out at `0x3E`; and the Point
Card's frame left whole.

The shared cast kernel `FUN_801DD0AC`, its scale and finisher, and the two wrappers
`FUN_801DD4B0` / `FUN_801DD6B4`, on both branches, found no cast waking a sleeper or
freeing a Numbed seat, where the finisher strips `0x0F80` as the melee resolver does;
a monster's hit on a monster taking the defender's element off the party table;
spell XP and the Seru debuff landing in a special battle, where the tail returns
first; spell XP banked off a Stoned victim whose hit the finisher had zeroed; and a
module's own roll ignoring both seats' Venom and Toxic, drawing a third `rand()` on
the bypass wrapper, which draws two, and handing a Stoned victim the whole hit.
A third test calls each capture-class special the way its module's damage site does:
it reads the site's `jal` (which wrapper) and its `addiu a0, zero, imm` (which power)
off the module image, calls that, and holds `World::enemy_move_predamage` on the move
id to it, half the victims in the Spirit stance. It pins the routing from a move id to
its module, baked power and wrapper, which the wrapper tests take as given.

The Auto assembler `FUN_801F0450`, run whole over the real art banks, found the tail's
Spirit gate drawing `% 7` where the bytes draw `% 14`, and the pool dropping every
command past the sixteenth entry, where the scratch has room for all thirty-two. The
delegated arm's redirect `FUN_801DB124` takes no seat: it reads `ctx[+0x274]`, so the
roll it follows stands dead or not, and its draws and its rewrite land on the turn
picker's last pick. The spend loop can spin for ever in retail; the test holds the port
to ending the spend there.

Running the builder after it found the round playing Auto's arrows raw, where the seed
tokenizes them as it does an entered string, and the learn check `FUN_801EFBFC` teaching
on every use, where a seat on the Auto flag draws `rand() & 0x1FF` on each art and learns
only on a zero. The head of the same builder found the AI companion drawing twenty
`rand()`s a turn, reading the leader's status word off the typed list only, and giving up
on a row after sixteen target redraws, where retail's redraw has no bound. Her HP and MP
pinned at 200 and the string the spar's third round forces on the lead had no port.

The slot machine's kernels in PROT 0975 found a resolved win ending every reach and hot
mode, where a reach stands until its jackpot lands and hot mode ends on a one-in-150 LCG
draw; the winning line taken by best payout, where retail keeps the highest symbol id; a
stop always reaching its landing row, where the budget can leave the reel short of it; and
the per-frame LCG draw missing, so a stop's landing never depended on when it was pressed.

The seed's retarget `FUN_801E7320` found a confused monster in a party of two misreading
its own band's first seat as a party seat, the gate reading the typed list where retail
masks `0x380`, and a confused cast always crossing sides: in retail a group cast crosses
one time in three and comes to nothing the other two.

The field VM `FUN_801DE840`, one instruction at a time over every distinct instruction in
the disc's scene scripts with its calls stubbed, finds the operand widths of the port's
`step` right everywhere it can compare them, and one wrong exit: `4C 80` left the parent's
PC on the child records, where retail walks past them. A call that lands on an empty
function pointer is why `Cpu::stub_outside` counts toward the step budget.
