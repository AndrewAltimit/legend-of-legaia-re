# Kernel differential: the cast walks and the band shadow

Part of [the retail kernel differential](../retail-kernel-differential.md): the GTE kernels, the cast stages, the capture cameras and the band shadows.

The GTE opened the camera and projection kernels. The camera-relative rotation `FUN_8001CF50` showed the port
building its axis factors from rounded `f32` trigonometry where retail's `FUN_800461A4` / `FUN_8004629C` /
`FUN_8004638C` read the truncated sine LUT and post-multiply through MVMVA: the rounded factor misses the LUT on
three angles in four, and the composed rotation was off retail on three cases in four, by up to four units of
4.12. `camera_view_rotation` now quantises the hosts' radians back to the 12-bit angle and builds from the LUT
(`GteMat3::rot_x_psx` and its siblings), and matches. The register-file `Gte` read `H`, `DQA`, `ZSF3` and `ZSF4`
back as raw words where `cfc2` sign-extends the halfword, clamped `MAC0` on `NCLIP` / `AVSZ` where the register
keeps the low 32 bits, and raised `FLAG` bit 31 for an `IR3` saturation, which the hardware leaves out of it.
`MulMatrix` `FUN_8005B3A8`, the Euler builder `FUN_80026988` (both its ports), the overworld curvature table
`FUN_800271A8` (scene-load, rebuilt and flat), the drop shadow's grid `FUN_800460AC` and packets `FUN_8001C394`,
and the billboard projector `FUN_800195A8` match. One arm of the shadow differs by choice: a near actor whose blob
sorts within ten slots of the front links below the ordering table's base in retail, where the port floors the
slot at `0`; field depths keep the blob far from it.

The cast roll's scale stage `FUN_801DD864`, run on its own (`scale_stage`) against the kernels its port splits it
into over the affinity tables PROT 0898 carries, matches on every seat pairing, both weaken bits, the Spirit stance
and the summon body's magic-level arm, the unlearned spell's slot `0x20` included. Its products wrap at the word
(`mult` / `mflo` at `0x801DD954` and the weaken's `sll` / `addu`), where the port saturated; no roll the game builds
is large enough to tell them apart. The group aim `FUN_801DCEAC` (`group_aim`) reads its extent back as a halfword
before the `0x400` floor (`0x801DD084..0x801DD08C`), so a spread past `0x7FFF` takes the floor; the port floored the
word. The body colour pass `FUN_8004A908` (`actor_tint`), its view transform hooked, scales each depth-cue channel
with a signed `mult` over whole words and a `divu` (`0x8004AAC8`); the port truncated both operands to 16 bits, so
a negative radius or a depth past `0xFFFF` sixteenths coloured differently. All three are out of a staged fight's
reach, and the ports now compute what the bytes compute.

The slot-B stagers, the routine a module's parts reach through move-VM op `0x20`, run arm by arm off their
images (`stager_spawns`): every seat call whole, each seated part's buffer, the module image, the fades and the
`efect.dat` pool spawns, with the context, the actor records and the caller held otherwise untouched. Forty-seven
stagers matched but three. PROT 0959's arm 1 reaches arm 5's tail by `j 0x801F87A4` and seats two more records the
port left off; PROT 0919's and PROT 0941's arm 1 each spawn into the pool (Spoon's effect `0x14`, Steal's 2D puff),
which no port carried. The stager arms that move state (`stager_states`) found PROT 0906's arm 1 storing the summon
seat's tint word `+0x04 = 0x3FF00000`, which the port dropped, and showed PROT 0966's stager arm 4 opening on
Juggernaut's salmon flash and shake word, which the host never raised for Evil Seru Magic: the body's epilogue
runs that word down every tick, the code PROT 0927's has.

The capture-class cameras (`capture_cameras`) run every body a camera director ports, pass by pass from arm 0 to
its end, with the director fed what the host feeds it: the tween builder call `FUN_801D829C` each pass makes, the
countdown word and every hold are compared. Five arms framed something else. Water Hazard's arm 0 and Mystic
Circle's arm 0 turn the caster onto its target before the shot (a seat's live pair, or the party's centroid for
group code `8`) and frame the new heading; the port framed the stale one. Melt Spray's arm 2 and Chaos Flare's arm 2
turn on the victim's display pair `+0x3C` / `+0x40`, not its live pair. Stone Circle's arm 1 writes no focus, so its
cut is on the origin the prologue zeroed. Dead End Crisis's arm 0 lines the party up off `0x80077628` and stands
seat 3 opposite before it frames, which the port did not carry.

The same walk now compares what three bodies write to their seats. Death Game's picked card (`0x801F922C..0x801F9794`)
runs on seats at full, short and wounded HP against `death_game_outcome` and the arm's seat writes, and agrees.
Melt Spray's debuff, on the pass arm 3's countdown runs out, did not: retail cuts each of the ten halfwords by
`(x + 9) / 10`, where the port cut a fifth and turned a stat of `0` or `1` into `0xFFFF`. Terror Scream's caster
bands are held against a census of the AI picker's jump table, the monster records and every formation on the
disc. The summon cameras run on retail's stage seats as well as the walk's own row, and hold the side-band stage
up on each image's poll arm: Palma's arm 3 framed a lift its first monster does not make once that monster is
down, and the band's poll dropped the TR z push Slippery's arm 1 makes while it waits.

The arms that scale a stat or HP by a constant all run against their kernels now, since a magic-number divide
is the easy one to misread: Fatal Decision's outcome arm on every outcome but the item theft (`fatal_outcomes`),
White Shield, Power Charge, Power Up and the surge on the pass that leaves their arm, and the split hits of Hyper
Lightning and Spore Gas on varied rolls (`chain_ticks`). All agree. Terror Scream's turn steal did not: its arm 3
tests the Item category alone, where the port ran Kiss of Death's idiom, which also needs the initiative key.
Kemaro's arm 17 runs on every formation byte (`kemaro_spear`), so its per-species jump table takes every case.
Fatal Decision's whole body also runs pass by pass against `fatal_decision_tick` (`fatal_outcomes`): every arm's
shot, records, cues, message raises, wheel words, icon offsets and seat stores, the steal against
`steal_party_draw`, and the Numb and Stone refund. It found arm 0 zeroing the wheel tick's remainder `0x801F9014`
beside the angle, and arm 2 showing the victim before it hides the caster, so a cast on the caster's own seat
leaves it hidden.

The walk resets the frame's primitive cursor `0x1F8003A0` every pass, as the frame does: a body's sprites
advance it by their size (Death Game's digit and pointer, `0x801F8828..0x801F8834`), and left to run it
walked up through RAM until, past Death Game's sixty-third round, it rewrote the spell table at `0x800754C8`
and with it the target shape the walk seats the cast by. With that fixed, Death Game runs enough rounds for its
heal to land capped and uncapped on both seats, and its odd rounds walk a frame step of 4, 3 so the pick
timer's last drain goes below zero and is clamped (`0x801F880C`). Water Hazard's `0xFF` arm shows seats `0..6`
with HP (`sltiu 7` at `0x801F7E08`), where the port showed the caster whatever its seat, so a seat-7 caster lost
arm 0's `+0x21C = 9`. Stone Circle's sweep matches `steal_sweep_tick` on a Stoned seat and on rolls past the
seat's HP, Steal's thief voices match `steal_voice`, and Water Column's hit clamp and its arm 7 settle tail,
on a live victim's clip and a fallen one's down clip or fade, match the band.

<a id="the-band-shadow"></a>
**The band shadow.** Each capture cast also runs on an engine `World` seated off the same actor records
(`World::drive_arm_capture_cast_module`), stepped through `World::run_cast_module_code` while the band walks
retail's phase, so every layer that writes a seat (director, tick body, band, impact table) is in the comparison.
Retail's HP as each pass opens and the colour words the harness stages between passes (a defeat fade, a settle)
reach the shadow as they reach retail, and every seat `0..7`'s `+0x04` and `+0x21C` must agree. Seats rest on
`0x20080200`, and on one round in four a party member lies fallen on clip `8` and a monster is faded to `0`. It
found the seven-seat walk the band did not keep, the roster-byte and HP-less walks, Guilty Cross's and Mystic
Circle's hides, Void Accessories' show a pass early, the hit tints of Chaos Breath, Mystic Circle and Element
Strike's Wind loop, and party-row tints that missed a seat the hit felled
([the seat walks](../../subsystems/cast-module/port.md#the-seat-walks)). Two things stay outside it, each named in the
test: the creature seat of PROT 0964 and 0966, which a stubbed `FUN_801F19EC` seats, and Death Game past its spin,
whose pad reaches retail alone. A cast whose band leaves retail's phase walk stops being compared at that pass;
most of those are a band holding an arm one pass longer on a clip settle the harness does not stage.

The shadow also compares each seat's status word `+0x16E` against `World::raw_status_word`. For the rolled bits to
be comparable the shadow draws from retail's `rand()` stream as each pass opens, carries every seat's AGL `+0x168`,
gives Glare its one victim, and runs the band's after-pass seam that folds Glare's roll on the pass its arm 2 counts
out (`World::drive_fold_glare_on_its_arm`). A seat the band's own damage roll leaves on other HP than retail's stubbed
wrapper stops being compared for the cast: PROT 0956's arm 2 marks only a living victim. All of Glare's Stone,
Paralyzing Wave's Numb, Kiss of Death's bits and Curse All's mark agree.

<a id="the-summon-band-shadow"></a>
**The summon band shadow.** The summon walk (`summon_cameras`) runs the same shadow beside each summon image: a
`World` seated off the records, its summon stager armed, runs the band's module half
(`World::drive_summon_module_pass`: the creature feeds, the module's pass, the creature and seat writes) on retail's
phase, and every seated seat's `+0x04`, `+0x21C` and `+0x16E` must agree after each pass. The summon band's shown
word is the engine's resting `0` under a lowered marker, where retail writes `0x20080200`. Every run opens on state
`0x34`'s hide loop (`0x801E4B30..0x801E4B6C`, every party seat and living monster hidden), which the module's first
pass finds; the fallen runs also stand the last monster in Stone, so each module's Stone skip is driven. It found
Gilium's arm `0x11` leaving the row hidden and its row strike an arm early, Slippery's arm 8 framing the victim of a
row the band had hidden and its hit tint relighting dead and Stoned seats, Jedo's kill arms missing the dissolve
state, the defeat fade and the spell XP, Aluru's last arm hiding only a dead victim, Ultimate Rave's row loop (it
tests `actor_table[3 + i]` and stores through `actor_table[i]`), and the row hits of Viguro, Gola Gola, Gilium,
Palma and Mule that lit a Stoned seat ([the seat walks](../../subsystems/cast-module/port.md#the-seat-walks)).

The shadow also compares HP and each monster's staged reaction `+0x1DA`. The damage wrapper `FUN_801DD0AC`
answers each seat's calls with a scripted run of rolls (small, middling, past HP) and the shadow's module rolls
take the same (`summon_roll_override`, behind `test-drivers`), so every pre-hit's quartering, floor, `HP - 1`
clamp and kill is compared; the hit arm's own pass runs the band's fold ([below](#the-fold-on-the-hit-arm)). The walk seeds
the group list `0x801F6978` with the living row, fades a felled monster's word out six passes after the kill, and
gates the settle arms on retail's rule (a dead seat once its word is zero, a living one once its clip is). The
restage byte `+0x1DC` stays outside: the engine carries its commit bit as the reaction channel, which a seat with no
clips does not run. Every cast walks retail's phase to its end, the paced bodies included: the shadow reads
Nighto's verdict off retail's fork and resist words `0x801F8534` / `0x801F853C`, and stands Zenoir's creature on
its victim for arm 8's range poll. It found Palma's and Meta's pre-hits knocking a monster down where retail stages
a flinch, Aluru's arms `0x11..0x13` relighting a felled victim, Nighto's and Zenoir's side-band arm missing its step
over arm 3 when the band word is out, Zenoir's hits tinting a Stoned victim and its splash lighting hidden seats,
and Vera's fade arm stepping to 11 where it stores `0xFF`.

The walk leaves seat 3 off the group list on its fallen runs, on both sides, which drives Mule's undivided roll
for a seat the list does not hold. Theeder's and Gizam's side-band arms, which their tick bodies pace and the walk
does not, run in a test of their own (`the_side_band_arm_steps_over_the_band_word_poll_as_retail_does`): each arm
once with the band word `ctx[+0x6D8]` out and once with it standing, beside a shadow world's module pass. It found
Theeder's arm 1 stepping to 2 where retail stores 3.

<a id="the-fold-on-the-hit-arm"></a>
**The fold on the hit arm.** The shadow arms the cast the Magic submenu arms (the
spell record off the executable, on the targets its shape names) and runs the
stager's strike (`World::drive_summon_strike`) on the pass that leaves each
director's hit arm, the pass retail's module lands the same hit in. That pass
compares HP, the staged reaction, the bar delta `+0x10`, `+0x0C`, `+0x21F` and
each struck seat's facing as well. The scripted wrapper roll answers the fold
too, and reads `0` for a Stoned defender on both sides: the wrapper returns
`[sp+0x18] - [sp+0x1C]` (`0x801DD4A4`) and its finisher sets the first to the
second for a defender in Stone (`0x801DE2DC..0x801DE2F8`). PROT 0927 arrives at
its arm 26 with the fold spent, since its stager sweeps (the part calls the walk
does not make) spend it. It found the fold staging a flinch on a Stoned monster
for the eight summons whose hit loop skips Stone whole
(`cast_module_camera::STONE_SKIPPING_HITS`), no turn on the struck row for
Slippery (from the camera focus), Gilium and Mule (from the origin), Meta (from
`(0, 0x200)`), Zenoir's splash (from the creature) and Aluru's victim (onto the
creature), Iota's arm `0xA` re-seating a Stoned monster, and Ozma's ladder
quartering the roll of a seat off the group list, which it quarters only for a
listed seat on a whole-row cast (`0x801F8E6C..0x801F8E90`). PROT 0915's arm `0xC`
runs its reach poll live (`jal 0x8004E2F0` at `0x801F7844`, the battle outcome
byte `0x8007BD71` seeded `0xFF` so the poll does not answer out of reach), with
the creature stood on each monster seat in turn, since the walk plays none of the
root motion that walks it; its chase hits agree.

The shadow also compares each seated seat's ground trio, animation rate `+0x21D` and
render node scale `+0x72`, on dead seats too. It found Terra's arm `0x14` turning and
slowing a felled seat whose fade had run out: retail tests the colour word
(`lw v0,4(v1)` / `beqz`), and the engine's resting shown word is `0` under a lowered
marker, so the port reads a seat as drawn on its word, or, alive, on its marker. The
shadow runs the retail mode (`WorldToggles::pin_retail`), which matters on one pass:
PROT 0921's exit (arm `0xB`) restores each seat's trio, facing, body radius `+0x58` and
size byte `+0x1F` (`0x801F7F40..0x801F7F98`) but no scale, so a Stoned seat, which arm 9
shrank and arm `0xA`'s hit loop skips, keeps the shrunken scale; the player default
stands it back at unity ([the switch](../../subsystems/gameplay-tweaks.md#stoned-foes-keep-their-size)). The spirit gauge and spell
XP stay out: retail's stubbed wrapper never runs the finisher (`FUN_801DDB30`) that
fills them, and the per-hit call pattern that drives them is what the scripted rolls
already pin through HP.

**The creature's seat 7.** The walk runs the installer `FUN_801F19EC`'s creature
stores when a seat arm calls it (the walk stubbed it, so retail's creature never moved
onto the caster): the caster's ground trio and facing, colour word `-1`, mode word,
target, clip, rate `2`, tint state, impact selector, shatter word and the committed-id
ring, the node aside. The shadow seats its own creature when the host does: on a module
with a seat arm (`ModuleProfile::seat_arm`) once the band's pass reaches it
(`module_seat_arm::seat_due`), with the seat pass's held stores landed behind the
installer's resets, and on every other module before its first pass. A side that seats
on another pass is a mismatch of its own. From the seat on, seat 7's colour word, tint
state, status, HP, staged clip, ground trio, rate and scale are compared on every summon
module, but for four arm ranges (`CREATURE_GAPS` in the test): PROT 0905's arm `0xA`
rise, which lands through the camera nudge on the next tick's seam; PROT 0908's arm 8,
where the walk stands the creature on the victim; and PROT 0922's arm 7 and PROT 0927's
arms 12 to 18, whose rate stores wait on the clip cursor `+0x68` a clip-less seat does
not carry.

It found Palma's arm 3
never lifting the row (`+0x36 -= 2 p` a pass while its sweep word is under
`160 * scalar`, then set down, `0x801F70E8..0x801F7144`, `0x801F6FC0..0x801F6FF8`),
Juggernaut's arms 27 and 28 storing no rate on the live row (`2`, and `0` on arm
27 for a monster on its get-up entry), Ultimate Rave's arms 8 and `0xA` storing
none on the victim, and Jedo's arm 30 slowing the row on every fight where retail
does it only on a scripted one (`bnez` at `0x801F86F4`). Over the creature it found
Palma's defeat fade six arms late (arm `0xB`'s exit at `0x801F7CA4`, and the word
zeroed on arm `0xC`'s at `0x801F7D70`, not arms `0x11` / `0x12`); Jedo's creature seated
in the open where retail hides it on the dim word `0x401004` until arm 6's pass, then
slows it to rate `3` on arm 7 and `2` on arm 10 and hides it on arm 26; the seat-arm
colour words of Iota and Ultimate Rave (`0`, the fade-in), Zenoir (`0x20080200`), Vera
(`0x3FFFFFFF` at blend `0x1000`, rate `8`) and Aluru (`0x3FFFFFFF`, hidden); Horn's and
Terra's seat arms storing no blend word, and Terra's arm 4 its `0x1000`; Vera's arm 9
fade; Nighto's arm 7 staging clip `1` on every pass, not on its exit; Gola Gola's exit
stepping the clip back with the bump; Meta's exit staging idle clip `1`; Puera's wake run
off the phase the pass left on (a whole arm early) and its clip steps doubled with the
director's; Juggernaut and Spikefish seating on arm 2's entry where retail seats on its
pass, behind the stream poll; and Mushura's arms 7 and 8 taking their quarter term every
fourth tick where retail takes it on each battle frame's closing tick.
