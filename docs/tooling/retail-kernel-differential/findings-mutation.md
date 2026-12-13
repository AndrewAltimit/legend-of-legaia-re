# Kernel differential findings: the mutation sample

Part of [the retail kernel differential](../retail-kernel-differential.md): what a mutation sample of the checked arms found, and the arms it led to.

A mutation sample of the checked arms found arms no test compared, and two of
them disagreed once a test did. The field VM's op `35 .. .. 07`
stores the battle sound set `_DAT_8007B880` as `-1` when the operand's high
byte is `0xFF` (`lbu v1,0x1(s6)` over the little-endian halfword) and as the
signed halfword otherwise; the port tested the low byte and stored it
unsigned, which no shipped operand (`0..=8`, `0xFFFF`) tells apart but a
script's `0x00FF` or `0x80xx` does. Op `43`'s arc jump hands `FUN_801D25EC`
the landing, apex and frames `ScriptArcRequest::landing` builds. The list-order
page in `FUN_801DA2A0` tests its page keys Right then Left, so a frame with
both pages forward and back; the port took Right alone. The save-panel slide
`FUN_801E1C1C` draws the browsing pill row at the grey `min(0x801EF120 >> 5,
0x80)` and its hand only at a pre-roll of `0x1000`, so on the title's
Continue screen the pills rise out of black; the port drew them full with the
hand up at once. The fishing driver's tail clears the hook banner's timer on
every frame the reel-in timer runs, where the port cleared it once at the
landing.

The field VM's arms that branch on an actor lookup, on a player target or
on a flag that only gates a call into the executable read the same to every
one-context test, and a second context with a seeded actor table tells them
apart (`field_calls`). Every acquiring arm parks the caller as well when its
target is the player, the `4C` acquires (`4C 61`, `4C 80`, `4C 85`, `4C 8E`,
`4C 8F`) as much as the yielding ones; `step_with_caller` parked the caller
only on a yield. Op `43 02` skips the three-actor talk when any of its three
talkers is missing, where the World staged it anyway: the party collapse, the
talk flags and the lock. The seat `4C 51` re-floors under the scene's
overworld byte `_DAT_8007B6A8` as op `23` does, and only under a `0x20200`
class bit otherwise; the World dropped a placement's held height whatever its
class word, and never read the byte. The clone `4C 14`, the reflection
`4C 86`, the re-seat `4C D2`, the morph lanes `4B`, the rumble words `4C 46` /
`4C 47` and op `36`'s cue push, delay, release and XA start agree.

The list kernel `FUN_80032A44`'s header and page triangles, run on random node rects, showed the battle item
and magic lists drawing both one pixel low and the next-page triangle one pixel left: their seats were read off a
capture rather than the live node `(174, 36, 131, 120)` the kernel draws from. A walk of PROT 0963's Genocidal Cannon
at a party row with a fallen and a stoned seat showed its sweep's rate store sitting past the skip label, so every
party seat takes rate `2`, not only the struck ones.

The save screen's confirm, run with its centring drawer `FUN_801E3EE0` and
the width measure live, showed the question opening with four spaces (the
room the `No.NN` badge sits in, the question appended by `strcat`) and the
`No` row's string with two trailing blanks, each line centred whole; the
port centred the bare words, the question two space widths left of retail
and `No` one right. The move projectile's streak loop and its list spawns'
CLUT copies, compared once the test logged the afterimage and `MoveImage`
it had stubbed, agree, and so do the shop buy list's cancel and waiting
verdicts against the shop runtime.

The tile board's render tail, its model draws hooked on the fade-in frames,
showed the windowed arm leaving the event tiles to a fixed-slot pass that
draws each at the point the fill scattered it to, inside the window or not;
the port drew them only as cells inside the window. The status renderer's
more-rows arrows, held against its pictograms, showed the Magic page's row
count stored only with a Ra-Seru seated, so a page with none draws no down
arrow; the port counted the spells regardless. The dialog pager's drawn
rows, the Baka round SM's result banners and round clock, the launch
tails' clone loops on an empty log, and the logo sequencer's hand-off on
both entry-word routes agree with the port.

The dialog pager's frames between two boxes, compared call by call rather
than only at the states a box rests in, showed a box that a press ends on a
new box drawing at the default three rows on the press frame, where retail
still draws it at the row count op `4C E0` set (state `9` puts the count back
on the next call), and no box at all on the call that clears the rows, where
retail draws the empty box at full height before the collapse ramp. The
battle HUD's plate runs, the blue and gold skins `FUN_8002C69C` tiles every
chip, plaque and commit-log element in, match the port's tiles sprite for
sprite.

The arts entry's end into the target cursor, step `0xC` run with the HUD
element spawner live and the text-actor register and glide leaf logged,
sends the four direction chips from where they rest to their seat A and the
AP plate off the right edge over sixteen frames; the port dropped the chips
on the confirm frame and kept the plate up under the target cursor.

The effect-script stepper `FUN_801DEA50`, run from a seated `World` through its terminator
(party and monster seats live and felled, every scope band, the caster and the context's active actor
apart), found the direct-form terminator `0xFF` running the move record's `+0x0E` launch run, which
retail runs for the table form `0x7F` alone; nine shipped monster clips end on `0xFF`, so their moves
drew a burst of launch-list effects retail never spawns. It also showed the homing seed leaving out
the caster where retail leaves out the active actor `ctx[+0x13]`. The Done band's audio-duck arm,
compared with the director's ramp, found the battle theme coming back from a summon or capture duck at
one unit a vsync where retail adds two and then stores the configured level at the band's exit. The
cast camera's case `7` asked the first live magic slot where retail reads the record's raw `+0x21`
(no shipped record tells the two apart). The monaural fold of libsnd's three volume paths, compared as
sound, the floor part's pad jolt, the bystander sweep's swing re-seed and track coin, the per-art
camera's gates and the Mystic Shield arm with no shield up all agree with the port.

The game's sound-source close `FUN_80026520`, run over random voice files against the sequencer's
close, found that a track change silences the outgoing score: after the stop keys the notes off,
`SsSeqClose` `FUN_80061D18` opens with the sequence-volume walk at level `0` (`0x80061D38`), so every
voice the score owns, a release tail included, is at `(0, 0)` by the next flush, where the port only
keyed off and let the tails ring under the next track. The whole turn picker `FUN_801DABA4`, seated
in the execution band (flow byte `0xFF`) with committed strikes on the party seats, found the party
arm's re-aim run at the dispatch, a Done band of frames after retail's pick and only for a member able
to act, and the monster roll's modulus taken over the actor table's preallocated rows rather than the
formation's seated count `ctx[+1]`; both moved the battle's random stream and the second moved which
monster a re-aimed strike lands on. The Done band, seated with the string total `_DAT_8007BD14`, found
the combo cluster's re-spawn (`0x801E6360`) on the pass a level-up banner's pad skip leaves the band,
which the HUD did not close. The sequence-volume walk's closed-bank case re-volumes through the bank
last selected (`FUN_80068B98`'s `-1` is ignored); every such voice the save-state corpus holds sits
in the Muscle Dome with its envelope at zero.

The cue drainer `FUN_80016B6C`, run over frames whose side-band request and acknowledge words differ
(`sfx_drain`), walks no ring slot behind its stream gate (`0x80016BD4`) while the ager runs on, so a
cue due on such a frame is dropped; the port had acknowledged a request in the store's own call and
never closed the gate; it runs the swap poller's second-slot walk on the vsync clock. The action
SM's setup states (`setup_yaw`: the prologue to its first call, the wait arm whole) turn the camera
yaw as `setup_state_yaw_step` does, and found the orbit of `0x00` / `0x0B` skipped under the Battle
Camera option's Far, which the camera had turned regardless. The pictogram emitter's block-CLUT bit,
run over the plain element badges, agrees with the atlas bake.
