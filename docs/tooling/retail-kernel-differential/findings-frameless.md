# Kernel differential findings: sound, rendering and system

Part of [the retail kernel differential](../retail-kernel-differential.md): the sound driver,
sound effects and music changes, projection and mesh routines, movies, the pad and the
executable's small leaves. Each entry states what retail's routine does and, where a run exposed
one, the defect in the port. The defects are fixed unless the entry says that the port differs on
purpose. A name in parentheses is the test under `crates/retail-exec/tests/`.

## Sound driver

### Keying

The driver runs through [its own
harness](../../subsystems/audio/differentials.md#the-keying-differential), because a track takes
minutes of vsyncs and the SPU has to feed `ENVX` back: libsnd's `FUN_80062F98` over a state's RAM,
with its registers applied to the port's `Spu`. The port differed in five ways:

- `FUN_8006688C` keys a note-off on the program. The port keyed it on the channel.
- A pan or volume event reaches voices that are already released.
- The sequence volume does not re-read a moved pan.
- A pause silences the release tails.
- The allocation scan reads the flush's own record, where the port read live voices. This made the
  voice numbers differ in every score.

### Sequencer

`SsSeqCalc` `FUN_80062F98` runs with its tempo slide, both volume slides, the track end and the
chained restart, stop, start, the event decoder and the delta-time pump (`seq_calc`). Two
volume-slide arms differed:

- The slide's cached pair is read back through the set `FUN_80067E9C`, which clamps each side to
  `0x7F`. The port cached the unclamped commit.
- The ascending fast arm's ceiling test is a 32-bit sum. The port wrapped a halfword.

The transport calls run on one score, one position in it and one voice file (`seq_transport`), and
match:

- The replay `FUN_800628F0` moves the cursor. It leaves the pending wait, the tempo, the channels
  and every sounding note as they were.
- The stop `FUN_800641EC`, called by the source stop `FUN_800266E0`, resets the record to its
  start, with the header's tempo and the sixteen channels at rest, and leaves no voice of the score
  sounding.

### Voices, volume and pitch

The voice chooser `FUN_80066B00` (`voice_choose`), the key-on volume chain `FUN_80067550` on the
sequencer and cue paths (`key_on_volume`), the key-on and bend pitch `FUN_80066D8C` /
`FUN_80066E50` / `FUN_80067A1C` (`audio_pitch`) and the SEQ slot release `FUN_8001FF58` match. The
pitch arms match on every shift in the disc's VABs (`0..=0x7F`); a larger one would read past the
192-entry table. The monaural fold of libsnd's three volume paths, compared as sound, agrees.

libsnd's per-voice walks and the port's sequencer run on the same voice file: the note-off
`FUN_8006688C`, the bend `FUN_80067C1C`, the CC7 / CC10 re-volume `FUN_8006861C`, the
sequence-volume walk `FUN_80067E9C`, the flush's envelope read and silent history `FUN_80065BAC`,
the explicit cue key-on `FUN_80065034` and the game's BGM pause `FUN_80026740`. Each run uses the
same random record file on both sides (notes of the sequence sounding or released, voices that a
cue took, records of another sequence) and compares the shadow registers and dirty bits that each
walk writes with the port's voices. They agree except for two differences that cannot be heard: a
second key-off of a voice that is already releasing, and a pause that keys off a vsync sooner when
the level is already zero.

### Closing a sound source

`FUN_80026520` runs over random voice files against the sequencer's close. A track change silences
the outgoing score. After the stop keys the notes off, `SsSeqClose` `FUN_80061D18` opens with the
sequence-volume walk at level `0` (`0x80061D38`), so every voice of the score, including a release
tail, is at `(0, 0)` by the next flush. The port only keyed off, so the tails were still heard
during the next track.

In its closed-bank case the volume walk uses the bank last selected, because `FUN_80068B98`'s `-1`
is ignored. In the save-state corpus, such voices occur only in the Muscle Dome, with their
envelopes at zero.

The field init's voice reset `FUN_80064BD0` silences all 24 voices and frees their records, so the
next score does not take over a tail. The port's close after the ramp matches (`seq_transport`).

## Sound effects and music changes

### Cue ring

The cue ring runs frame by frame with the libsnd key calls logged: the enqueue trio `FUN_80035B50`
/ `FUN_80035BAC` / `FUN_80035BD0`, the aging loop of `FUN_8001698C` (`0x80016AF4..0x80016B58`) and
the drainer `FUN_80016B6C` up to its loop's exit. It is compared with `SfxScheduler` and the
`SfxBank` voice choice. For a sustained runtime row with no voices, the drainer releases the held
run before it tests the count (`0x80016DC4..0x80016E00`); the port keyed nothing and the old run
kept sounding. The ring, the one-shot cursor, the sustained run and its latch match. After the
ring, the drainer continues with the frame's vsync pacing, which rewrites the frame step, so the
test stops it at `0x80016EA4`.

### Positional emitter

The release `FUN_800250D4` (`sfx_emitter_release`) walks the row's own count and skips a negative
first voice. The session's emitter ops clamped the count to one and filtered per voice, so a
runtime-bank row of count `0` keyed and released a voice that retail never touches. The list
walk's emitter release `FUN_8002519C` and the sustained-cue teardown (in `sfx_drain`) match.

### Music change

The BGM poller `FUN_800243F0` runs from a changed track word through its first three stages to the
payload read (`bgm_resolver`). Retail loads `_DAT_8007BC64 + id - 2000`, one linear run from
extraction `988`. The port routed an id through the curated sound-test row's entry, a map that
skips two entries after `1055`, so it was two entries off from `2069` on:

| Scene | Id | Retail | Port |
|---|---|---|---|
| `jouine` | `2071` | extraction `1059`, as a retail state shows | `1061` |
| `town0e` | `2070` | `1058` | `1060` |

The battle bank's tenth copy keeps its bytes under its linear id `2075`. The poller's stage walk,
run call by call against `BgmSwapPoller` at one call a game frame, matches.

## Projection and meshes

### Camera-relative rotation

`FUN_8001CF50` builds its axis factors from the truncated sine LUT (`FUN_800461A4` /
`FUN_8004629C` / `FUN_8004638C`) and post-multiplies through MVMVA. The port built them from
rounded `f32` trigonometry, which misses the LUT on three angles in four; the composed rotation
was off on three cases in four, by up to four units of 4.12. `camera_view_rotation` quantises the
hosts' radians back to the 12-bit angle and builds from the LUT (`GteMat3::rot_x_psx` and its
siblings), and matches.

The routine's `0x400` arm leaves the node at the base block times its `+0x14`.
`camera_relative_part` puts it at the same place under any host camera.

### Register-file GTE

The engine's `Gte` struct differed from the hardware in three registers. It read `H`, `DQA`, `ZSF3`
and `ZSF4` back as raw words, where `cfc2` sign-extends the halfword. It clamped `MAC0` on `NCLIP`
/ `AVSZ`, where the register keeps the low 32 bits. It set `FLAG` bit 31 for an `IR3` saturation,
which the hardware does not do.

### Field camera and integer projection

The field camera build `FUN_800172C0` and the single-point `RTPS` `FUN_8003D368` match
`render_kernels::gte::FieldGteView`, an integer port of the matrix that the build loads. The
kernels that replace one of retail's own `RTPS` calls used to project through the hosts' `f32`
view. The result differed from retail's `SXY` on nearly every point: by a pixel because of the
divide and the integer matrix, and by hundreds when a point is within `H / 2` of the eye and the
divide saturates. The framebuffer grab's `rtps_point` and the drop shadow's grid project through
`FieldGteView`, and so does the [fog pass](findings-field-menu.md#fog).

### Cast scale, group aim and body tint

Three kernels differed only on values that do not occur in a fight:

| Routine | Retail | Port |
|---|---|---|
| Cast roll's scale stage `FUN_801DD864` (`scale_stage`) | Products wrap at the word (`mult` / `mflo` at `0x801DD954` and the weaken's `sll` / `addu`) | Saturated |
| Group aim `FUN_801DCEAC` (`group_aim`) | Reads its extent back as a halfword before the `0x400` floor (`0x801DD084..0x801DD08C`), so a spread past `0x7FFF` becomes the floor value | Floored the word |
| Body colour pass `FUN_8004A908` (`actor_tint`), view transform hooked | Scales each depth-cue channel with a signed `mult` over whole words and a `divu` (`0x8004AAC8`) | Truncated both operands to 16 bits, which coloured a negative radius or a depth past `0xFFFF` sixteenths differently |

The port splits the scale stage into several kernels. They are compared with it over the affinity
tables in PROT 0898. It matches on every seat pairing, both weaken bits, the Spirit stance and the
summon body's magic-level arm, with the unlearned spell's slot `0x20` included.

### TMD renderer

`FUN_8002735C` matches on its corner loads over every TMD on the disc. A second run has its clip
live and its packet call hooked, and compares each ring that it passes on with `far_arm_mesh`. A
flat object is one colour throughout, and the triangles drawn before its quads leave that colour in
the corner records, so the test fills the records with invalid values before the shape arms run.
The animated-mesh renderer `FUN_8001B964`, posing a sprite-arm node's parts, matches.

### Mesh builder

The procedural builder `FUN_80028158` matches `effect_default_arm::build` byte for byte over every
shape and texture mode. Shapes 1 and 3 on the planes that start at `z` extrapolate vertex 6 through
two pads that nothing wrote, so the test sets the pads to zero.

### CLUT colour cycling

The HSV writer `FUN_80019D50` (`clut_cell`) adds the three channels when it repacks a texel
(`0x80019FC8..0x80019FE0`). The port ORed them. Op `0x44` has a signed white-blend velocity and the
mode-3 integrator has no lower limit, so the white amount can go below zero. A channel is then
negative, and its sign bits change the next field. The RGB / HSV pair that it calls matches
(`hsv`).

### Sprite descriptors

The dispatcher `FUN_800198E0` (`title_prims`) records the texpage's CLUT row in the table at
`0x8007BEC0` after every upload other than type `0x11`. The port did not do this. It stores the
strip width as a halfword, so a `w * h` past `0xFFFF` wraps; the port saturated.

### Projection and drawing routines that match

| Routine | Test |
|---|---|
| `MulMatrix` `FUN_8005B3A8`; Euler builder `FUN_80026988` (both its ports) | |
| Overworld curvature table `FUN_800271A8`: scene-load, rebuilt and flat | |
| Billboard projector `FUN_800195A8` | |
| Drop shadow's grid `FUN_800460AC` and packets `FUN_8001C394` (see below) | |
| Field frame blender `FUN_8001BE80` with the angle lerp `FUN_8001D088`, over real clip banks | |
| Camera-relative glide `FUN_80021248` / `FUN_8002149C`, from spawn to retirement; field-entry camera reset `FUN_80025C24` | |
| VDF morph `FUN_8001C604` and its `GPF` blend `FUN_8005B038` | |
| `LZCS` square root `FUN_8005B0B8` | |
| Gouraud colour spread and display X mirror | `render_leaves` |
| Warp fade repack `FUN_801D58F0` | |

One arm of the drop shadow differs on purpose. If the shadow of a near actor sorts within ten slots
of the front, retail links it below the ordering table's base. The port uses slot `0` at the
lowest. At the depths in the field, a shadow never comes that near.

## Movies

### STR overlay

PROT 0970 is compared from the frame bytes to the MDEC word list. The Iki converter `FUN_801D0378`
with the table LZSS `FUN_801D0604` (`iki_decode`) matches `psx_mdec::iki_mdec_codes` word for word
over sampled frames of all six movies, header copy and `0xFE00` padding included.
`MdecDecoder::decode_frame` runs through that list and the MDEC stage `decode_mdec_codes`, as
retail splits the work, and is pixel-identical to a fused decoder. The STRv2 decoder `FUN_801D070C`
(`strv2_decode`), one-shot and resumed in chunks, and its table unpacker `FUN_801F1A00` match on
generated streams.

The play loop `FUN_801CF098` and the master dispatch `FUN_801CEA3C` match, with the context init,
the frame poll and slice callback, the stream open and frame pump over the nine retail dispatch
slots on their own movies, the MDEC output word, the slice-callback install and the four MDEC DMA
sync routines (`str_player`, `mdec_sync`). Further points:

- On an empty ring, the frame poll returns `0` after its `0x7D0` spins, and the pump returns `-1`
  after its own. The latter is the port's `PumpIdle::NeedSectors`.
- Every second movie runs with the Iki word clear. This selects the STRv2 decoder, as for the dev
  slots.
- The first slice, which the play loop starts, and those of the slice callback match
  `slice_word_count` also on a frame with no rows.
- The loop's CD search retry and its stall re-seeks are not ported: the engine reads each movie
  off the disc image a sector at a time.

### Stream ring

The PsyQ `St` ring (`st_ring`) runs as one stream of operations over generated movies: `StSetRing`,
`StSetStream` with its window installer, the demux `FUN_8005F024` on its memory-source path,
`StGetNext` and `StFreeRing`. It matches `StRing` on every slot status, the cursors
(`StRing::cursors`), the trace codes and the frames read. The demux compares `chunks - 1` as a
word, so with a header that gives zero chunks, the frame is never complete. The port completed it.
The frame latch `FUN_8005ECD4` matches.

## System

### Pad and frame begin

The pad pump `FUN_8001822C` (`pad_pump`) runs as one stream of calls over digital and analog
reports, missing pads, the stick fold-ins on both sides of their dead zone, opposed directions and
every frame step. It matches on the held, changed and pressed words, the 32-vsync word and the
repeat pulse. The frame-begin pass `FUN_8001698C` (`frame_begin`) matches on the SFX ring's aging,
the audio level's apply and the debug frame skip.

### Square root

The SCUS root `FUN_8005AF0C`, under the fishing lure's record, reads the GTE's `LZCR`. For a
negative input, this register counts the leading ones. The port counted its leading zeros.

### System routines that match

| Routine | Test |
|---|---|
| Boot SPU-base seeder, staged character pair, prompt line counter, DRAWENV seed, fade ramp step, rumble actuator kernel, scene-name sync | `system_leaves` |
| Status element `FUN_8002C2E4` | `status_icon` |
| Pool flush `FUN_80050E74`, rect-copy enqueue `FUN_800468A4`, on-screen test `FUN_8005126C`, MoveImage wrapper `FUN_80058490`, record copy `FUN_800557B8` | |
| Action-tag lookup `FUN_80050E2C`, the record's spell-list helpers | |
