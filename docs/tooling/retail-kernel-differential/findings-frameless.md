# Kernel differential findings: spawned records, frameless kernels and the sound tier

Part of [the retail kernel differential](../retail-kernel-differential.md): the spawned records, the battle side's frameless kernels, the sound driver's per-frame tier and the mesh builder.

**The spawned records.** The capture and chain walks log every `FUN_80021B04` / `FUN_80050ED4` call a pass makes,
as record, point, angle trio and scale, and every literal-anchored record a director seats (its charge records and
per-pass spawns) must match one of them. The chain walk had run without the SCUS sine and cosine table pointers
(`0x8007B81C` / `0x8007B7F8`), so every placement off a heading read zeros and its rounding fix-ups never ran. With
them it found PROT 0964's far records on the wrong trios: they take the arm's own focus and angle trios
`sp+0x20` / `sp+0x10`, which hold the cut's yaw `0x800 - facing` on a cutting pass and the prologue's zeros on
`k = 4`'s, where the director gave them the caster's facing. It also found Chaos Breath's cloud a unit off: the arm
takes a sixth of the whole product through the `0x2AAAAAAB` multiply-high and corrects the sign after the shift.
The chain walk hands each director the module's countdown word as retail's pass opens on it, so an arm whose
records follow its pass's whole drain (PROT 0947's trail) is compared too; PROT 0947's trail agrees. The summon walk
makes the same comparison over each director's anchored spawns, resolved on the seats the host resolves them on,
and runs half its casts with the Battles vibration row `0x800845C8` off: every module's rumble store, the Puera
landing and Ozma's spray agree that nothing is written then.

The capture-camera walk also starts every fifth round on a framing depth below zero: state `0x6F` drains
`ctx[+0x6D0]` by `16 * step` a vsync with no floor while it waits on the module's seek, so a negative depth reaches
a module (Death Game's `/ 4` fix-up at `0x801F7B2C` takes it).

That line-up and the `0xFF` arm's restore now run off the module image against their port (`dead_end_crisis`): all
eight records whole, the module's saved words and the context. The `cort_evolved_final_crisis_mid_cast` capture
reads the stood seats and the saved poses. PROT 0927's stager arm 7, which jitters its caller's `+0x84` and rotation
`+0x28` off three `rand()`s (`stager_states`), had no port either: every Dark Eclipse ray stood on one angle.

The phase-chain tick bodies (`chain_ticks`) run from arm 0 to their Done off their images, pass by pass, against the
port's pass: the chain runner, the body's camera director on every pass, the band's caster pre-pass, the party-row
rate and the fold's hit rate. The whole context and all eight records are compared, but for the bytes another owner
writes (the fold's HP side and reaction, presentation, poses, the cue byte, PROT 0963's lighting) and the rate-rule
gaps the test names. Five arms differed. Dead End Crisis's arm 5 holds the party at rate `2` (`0x801F7524`) where the
director froze it, which held the engine's Done band for some 1800 ticks after Final Crisis. Genocidal Cannon's
sweep slows each struck seat and holds the party row at `2`, which the port carried neither of. Megaton Press freezes a
victim that plays its `+0x1F2` clip under lead roster `1`. Hyper Lightning's arm 7 leaves on the pass its fourth hit
counts, a pass before the director did. A replayed caster's stage-0 store, its return to idle, belongs to the chain
runner, not the wind-up pre-pass. The summon tick bodies' phase walks, PROT 0918, 0922, 0924, 0925, 0927, 0949 and
0958, match but for Water Crystals, whose arm 5 is terminal; the port ended a pass later.

The rest of the battle side's frameless kernels match on their first run: the Seru learn `FUN_801E92DC` over whole
records and the magic-level line `FUN_801F452C` (`seru_learn`); the swing camera's height `FUN_801F0348`
(`camera_height`); the popup ring push `FUN_801F44A0`; the cursor step `FUN_801D32BC` and the placement copies
`FUN_801D57E8` / `FUN_801D5718` / `FUN_801D5778` (`cursor_leaves`); the Super tail replace `FUN_801EF9E4` over every
character's resident rows and the learned-art check `FUN_801EFBFC` with its gate and draw (`super_learn`); the
monster install `FUN_80054CB0`, both boost profiles and the reaction map (`monster_install`); the MES escape append
`FUN_8003CB54`, the event-list probe `FUN_80050E00` and the side-band arm `FUN_80055B4C` (`battle_small_leaves`); the
dead-target redirect `FUN_801DB124` with its draw count (`target_redirect`); the arts flash ramp `FUN_801E2524` and
its emitter `FUN_801E2650`, packet by packet (`flash_ramp`); the cast-start cue `FUN_801F3990` and the Seru reward
line `FUN_801DBA90` (`cast_cue`); the party attach swap `FUN_8004CCD4` (`attach_swap`); the command ring's four
chip marks `FUN_801DBC30` / `FUN_801DBD04` / `FUN_801DBDDC` / `FUN_801DBEC4` (`chip_marks`); the arts list pager
`FUN_801D3748` (`arts_pager`); the applier's cue-group expander `FUN_801E22C8` (`cue_group`); the target banner
`FUN_801E6D84` (`target_banner`); the bolt ribbon `FUN_801CFA48` with the overlay generator `FUN_801D0290`
(`ribbon`); the near-camera ghost pass `FUN_8004DC68` with the bearing live beneath it (`camera_ghost`); and the clip
crossing-vertex interpolator `FUN_80029724` (`clip_vertex`).
The CLUT-cell HSV writer `FUN_80019D50` (`clut_cell`) found the texel repack ORing the three channels where
the bytes add them (`0x80019FC8..0x80019FE0`). Op `0x44` takes a signed white-blend velocity and the mode-3
integrator has no floor, so the white amount can go below zero; a channel then goes negative and its sign
bits carry into the next field rather than being masked. The RGB / HSV pair under it (`hsv`) matches.

The field and menu leaves under the VMs match on their first run: the system flag bank and the operand
loaders the field VM calls (`field_leaves`), the handler finder and retire sweep, the text packet length,
the actor node pool (`actor_node_pool`), the MAN record resolver `FUN_8003C8F0` over every scene MAN
(`man_record`), the default-move readers (`default_move`), the pad's camera ring remap and wall-slide
resolver called on their own (`pad_resolve`), the walkability probe and the kind-2 elevation lookup over every
field `.MAP` (`tile_lookups`), the camera height ease, the floor-ladder oscillator and the eased move
(`field_timers`), their spawners and the colour tween's (`field_spawners`), the camera-zone record loader and
its re-query (`zone_record`, `zone_requery`), the reflection controller, the Ra-Seru mesh swap, the morph
envelope and the clip cursor (`morph_envelope`, `clip_cursor`), the property-ramp pool (`ramp_pool`), the arc
hop's two spawners and its phase watcher (`hop_spawn`, `hop_session`), the fog emitter, spawner and trig LUT
install (`ambient_emitter`, `fog_spawn`), the world map's entry fade, the L1 map display's enter, tick,
stepper and clamp in PROT 0981 (`map_display`, `map_display_tick`), and the menu overlay's category check and
preview mode (`menu_leaves`). Two stores have no port and no reader the port runs: the post-box byte
classification `FUN_80038050` (`talk_dispatch`) stores a `4C FE xx` operand to the pager's box-gone count
(`0x80038144..0x8003814C`), an arm no shipped script reaches; and the fog spawner writes halfword `1` at
record `+0x12`. The ramp
ticker's order is below.

The sound driver's per-frame tier runs in the interpreter too: libsnd's `SsSeqCalc` `FUN_80062F98` with its tempo
slide, both volume slides, the track end and the chained restart, stop, start, the event decoder and the delta-time
pump (`seq_calc`); the voice chooser `FUN_80066B00` (`voice_choose`); the key-on volume chain `FUN_80067550` on the
sequencer and cue paths (`key_on_volume`); the key-on and bend pitch `FUN_80066D8C` / `FUN_80066E50` / `FUN_80067A1C`
(`audio_pitch`); and the SEQ slot release `FUN_8001FF58`. Two volume-slide arms differed: the slide's cached pair is
read back through the set `FUN_80067E9C`, which clamps each side to `0x7F`, where the port cached the unclamped
commit, and the ascending fast arm's ceiling test is a 32-bit sum where the port wrapped a halfword. The pitch arms
match on every shift the disc's VABs hold (`0..=0x7F`); a larger one would read past the 192-entry table.

The LZS decoder `FUN_8001A55C` matches over every container section on the disc and both packers. The SCUS root
`FUN_8005AF0C` under the fishing lure's record counted a negative input's leading zeros, where the GTE's `LZCR` counts
its leading ones. The field animator's sampler `FUN_8001BE80` and angle lerp `FUN_8001D088` over real clip banks, the
`"ME"` reader `FUN_8002B28C` and codec `FUN_8002A9CC` over every slot of `summon.dat` / `readef.DAT`, the VDF morph
`FUN_8001C604` / `FUN_8005B038`, the action-tag lookup `FUN_80050E2C`, the record's spell-list helpers, the MAN
section-0 carve `FUN_8003A110` and the motion-script installer `FUN_8003A9D4` over every scene, the slot machine's LCG,
landing search and marquee blits, the fishing prize gate and reel decoder, the coin counter's entry panel, the
publisher-logo quads, and the mode table's per-frame and INIT handlers match. The CARD body's readout takes the
scratchpad byte `0x1F800391`, which two notes gave as `0x1F800393`, and the dance HUD's displayed-note helper carried
the CPU feed's tag without the feed's schedule.
The field-to-battle transition (PROT 0979) runs off the disc packet for packet. The particle fields
`FUN_801CFDA0` / `FUN_801D0370` showed every per-frame integration term rounded toward zero in the
port, where retail multiplies by the frame step and shifts with `sra`, which floors; only the
spin-up's z adds `7` to a negative product first (`0x801D0628..0x801D0638`). The tile shatter
`FUN_801D0D24` / `FUN_801D0E54`, with the SCUS dispatcher `FUN_80043390` and its leaves live, showed
every flying tile drawn at its face's full grey: the emitter hands the dispatcher the record's
progress, a non-zero one selects the depth-cue bank, and slot 17 is then `FUN_80044DC8`, which drops a
quad wholly off the screen (`FUN_80044798`) and fades the colour toward black by `IR0 = progress`.
The swirl's early submit `FUN_801D1A20` rides the same bank through its flag word's top byte, which
also links each quad at its largest corner `SZ`; and under the double-sided `NCLIP` mask an edge-on
quad still drops, which the port's double-sided arm had skipped. The tick `FUN_801D1888` matches. The
late swirl, which hands the band to the shatter renderer `FUN_80029888`, runs through the port's
shatter kernel, but the test leaves it out.

The procedural mesh builder `FUN_80028158` matches `effect_default_arm::build` byte for byte over
every shape and texture mode; shapes 1 and 3 on the planes that start at `z` extrapolate vertex 6
through two pads nothing wrote, so the test seeds the pads zero. The field frame blender
`FUN_8001BE80` with the angle lerp `FUN_8001D088`, the camera-relative glide `FUN_80021248` /
`FUN_8002149C` from spawn to retirement, the field-entry camera reset `FUN_80025C24`, the `LZCS`
square root `FUN_8005B0B8` and the `GPF` morph blend `FUN_8005B038` match.

The field camera build `FUN_800172C0` and the single-point `RTPS` `FUN_8003D368` match
`render_kernels::gte::FieldGteView`, an integer port of the matrix the build loads. The kernels that
stand for one of retail's own `RTPS` calls had projected through the hosts' `f32` view instead: on
screen it missed retail's `SXY` on nearly every point, by a pixel from the divide and the integer
matrix, and by hundreds where a point sits within `H / 2` of the eye and the divide saturates. The
framebuffer grab's `rtps_point` and the drop shadow's grid now project through `FieldGteView`.
The fog particle pass joins them (`fog_render`): the walk `FUN_8003F348`, the per-particle step
`FUN_8003F3FC` and the half-sheet emitter `FUN_8003F86C`, run whole and step by step over random
cameras the matrix build made, pools, windows, tints and both arms of the overworld bit, record for
record and packet for packet with each packet's ordering-table bucket. Through the `f32` view the
port's corners matched retail's on fewer than one half in twenty; a map01 capture's 104 sheets are
6 exact on it and 103 on the integer view. The `f32` path also dropped a particle at or behind the eye where retail draws the
saturated corners, and its overworld `NCLIP` bent all three corners where retail bends only the one it
writes back (`SXY2`).
