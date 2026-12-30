# Do not re-walk: Audio / sound driver

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

This page covers the sound driver, SPU transfers and the globals that store audio levels.

## Detailed write-ups

Readings that need more room than a table cell. Every other reading is a row under [Threads](#threads).

- [`FUN_8003DE7C(1)` and the last voice clip](#fun_8003de7c1-and-the-last-voice-clip)
- [Level of `zeto_call_wave_mid_cast`](#level-of-zeto_call_wave_mid_cast)
- [Key-on during an SPU transfer](#key-on-during-an-spu-transfer)
- [The cue funnels' repeat word](#the-cue-funnels-repeat-word)
- [Silent steps during a flee](#silent-steps-during-a-flee)
- [Start of the battle track](#start-of-the-battle-track)
- [Op-`0x35` sub-op 9](#op-0x35-sub-op-9)
- [A CLUT read as a 256-slot SPU-address run](#a-clut-read-as-a-256-slot-spu-address-run)
- [Three `bse.dat` readings disproved by the gp+0x678 trace](#three-bsedat-readings-disproved-by-the-gp0x678-trace)
- [`bse.dat` carries a second record family with a resident consumer](#bsedat-carries-a-second-record-family-with-a-resident-consumer)

## Threads

| Thread | Verdict | Why |
|---|---|---|
| A track's residual against retail PCM is unmodellable sub-vsync jitter | falsified (three defects, then `0.999`) | Plausible: a random offset of `0..=12` samples on each flush reproduces the size of the residual, and the emulator's cycle counts look out of reach. A fit per note shows no randomness: the offset is a straight line in pitch and another straight line in the number of voices the flush has staged, with less than one sample of scatter. |
| The BGM tail banks must be dropped on every track restage | falsified (a track change closes neither) | Plausible: a restage reloads the score, so dropping the banks at the same time looks like good hygiene. The stream branch of `FUN_800243F0` never calls `FUN_8001FF58`, and slot 11 is closed in the field init. A director that drops the banks on every load is itself the bug. |
| Op-`0x35` sub-op 3 resumes the BGM and sub-op 4 stops it | falsified (3 pauses, 4 re-attaches and replays from the top) | Plausible: the legacy labels say so, and a 3-then-4 pair looks like resume-then-stop. The jump table at `0x801CEE00` (PROT 0897, indexed `sub - 1` behind `sltiu 0xB`) shows that 3 sets pause bit 1 and calls `FUN_80026740`, and that 4 clears bit 1 and calls `FUN_80026478`. A port that follows the legacy labels silences the score at each of the 64 places on the disc that use sub-op 4. |
| A scene-local BGM id loads PROT `current_scene + 6 + id` from the scene's own block | falsified (it loads global slot 2) | Plausible: `FUN_800243F0` computes and stores this index. It is used only to test whether the track changed. The branch that loads the file replaces the index with `*(0x8007BC64) + 2` (`0x800245A4..0x800245BC`). Retail stages no scene bank. |
| The credits bank overwrites every resident bank below `0x6C810` | falsified (it spans `0x1010..0x641C0`) | Plausible: VAB 10 is loaded at the base of slot 0. Its size covers slots 0 to 3 and ends before slots 4 and 7, which start at `0x65010`. |
| `FUN_8001FF58` releases a SEQ slot | falsified (it closes a VAB slot) | Plausible: the teardown op that calls it also stops a sequence, and the slot numbers of the two tables look alike. The routine reads the VAB id at `+0x8` of the resource record and calls `FUN_80068C80` (`SsVabClose`), clearing `+0xB` in the delay slot. |
| A cue whose category's slot is closed falls back to the class-2 bank | falsified (it is silent) | Plausible: a port with a single bank would naturally fall back to it. The routine that plays queued cues tests the slot's `+0xB` enable byte, which closing the VAB sets to zero, and skips the cue (`0x80016CE4..0x80016CEC`). |
| The Muscle Dome's hub holds the class-2 bank | falsified (it holds the field bank; slot 2 is closed) | Plausible: the dome's rounds run the battle frame driver, which loads PROT 0869. In a retail state at the hub (mode `0x19`), slot 2 is closed and slot 6 is open over PROT 0876's header, with the same bytes as in the field states ([`audio/sfx.md`](../../subsystems/audio/sfx.md#retail-capture-of-the-slot-2--slot-6-residency)). |
| The engine keys on about half retail's key-on rate | falsified (a pairing of the track's opening bars against a mid-track window) | Plausible: over traces of equal length the key-on rate reads `0.244` against `0.488`. A trace no longer than the retail window cannot be shifted to find the matching position. With the two aligned (engine frame `3111` / `3112`) the ratios are `1.148` and `1.060` ([`audio.md`](../../subsystems/audio.md)). |
| The engine keys on about 15% more often than retail (ratio `1.148`) | falsified (`292` key-ons against `292`, counted exactly) | Plausible: this difference remains after the windows are aligned. The ratio counts envelope edges, read from an SPU that runs on the host's clock, and aligns on sounding pitches. A breakpoint count of `SpuSetKey` calls, compared with the engine's per-voice key-on counters and aligned on key-on timing, gives the same number on both sides ([`audio/trace-oracle.md`](../../subsystems/audio/trace-oracle.md#count-the-key-ons-not-the-edges)). |
| Retail BGM voices sound at about twice the engine's volume | falsified (a mednafen read-out scale, plus a real `107` vs `100` gap) | Plausible: `(Voices[n].Sweep[0]).Current` in a mednafen state reads about `2.3x` an engine voice volume on the same notes. Mednafen stores the register doubled in `Current` (`(Control & 0x7FFF) << 1`; the states' own `Regs` shadow reads `0x0850` where `Current` reads `4256`), so `psx_mednafen::spu` halves it. The remaining `1.15x` is the sequence volume: retail plays BGM at `SsSeqSetVol` `107` against a velocity scale of `100`. The port has this value as `RETAIL_BGM_SEQ_VOL` ([`audio.md`](../../subsystems/audio.md)). |
| `FUN_80035B50` is a delay queue | falsified (a round-robin ring of four) | Plausible: a scheduler with an `enqueue` is the obvious way to port code that produces cues. Retail writes the next of four slots without looking for a free one, so a fifth cue replaces an earlier cue. The sibling `FUN_80035BAC` sets the delay. |
| The port sustains about half again retail's sounding voices, so its release tail runs long or it keys fresh slots | falsified (both explanations, and the statistic) | Plausible: the measure (envelope level, on the track the save is playing) looks sound. It has two faults. The windows are not aligned: retail matches engine frame `3111`, not frame 0. The emulator also steps its envelope on a thread paced by audio output, so envelope statistics from a per-vsync capture change with host speed. Two captures of one state disagree on `env_level` for six of ten voice-frames. |
| The native BGM director's `stop` leaves the resume gate open | falsified (it was writing one of two pause representations) | Plausible: when a resume does nothing, a gate that was never closed looks like the cause. The director stores "paused" in two places. A `stop` that writes only one of them leaves the other, which the resume reads, unchanged. |
| The blocking bank for the Seru cast voice is `XA27` / `XA28` / `XA29` | falsified (fifteen other files) | Plausible: these three are the clip slots that the dispatcher's `1 / 3 / 5` remap produces, and they are real but unused entries of the table. The cue id is hardcoded in the image of 62 of the 64 cast modules. The ids that occur resolve to `XA7`, `XA9..15`, `XA18..20`, `XA22`, `XA23`, `XA25` and `XA34`. |
| The XA cue-duration table has `0x40` entries | falsified (`0x110`) | Plausible: `0x40` entries cover every arts-shout id, and the reader makes one comparison, against `0x100`, which is not a length. The executable's table runs to index `0x10F`. Runs of zeros inside it (`0x37..0x40`, `0x78..0x88`, `0xE8..0x10A`) make a short read look complete. The reader has no bound above `0x100`, so a truncated table drops every cast cue without an error. |
| The sequencer's pause freezes sounding notes | falsified (it keys them off) | Plausible: a pause freezes the notes in most sequencers, and here the play cursor is kept. The script's pause is sub-op 3 (`FUN_8006275C`, which sets slot flag `0x2`). The per-tick routine `FUN_80062F98` sees the flag and calls `FUN_800638D8`, which releases every voice of the channel through `FUN_800684CC`. No script word resumes from the kept cursor: sub-op 4's `FUN_800628F0` resets it to the start in every mode, and sub-op 2 stops and rewinds (`FUN_800641EC`). |
| `FUN_80058490` belongs to the sound driver, so the table feeding it is a cue list | falsified (it is `MoveImage`) | Plausible: during battle it takes a small id from a compact table, as a sound-cue dispatcher would, and the values are in a plausible cue range. It moves a VRAM rect to `(0xE0, 0x1DC)`, which is CLUT row `y = 476`. The table at `0x801F6418` therefore contains VRAM **x** coordinates that select a palette column. |
| `FUN_80068D94` as "`SsSepOpen` / SEP loader" (with `FUN_80068B98` as "`SsSeqOpen`") | falsified (it is the VAB-open head) | Plausible: it checks a magic (read as 'VAP'), reads a count at `+0x12`, calls `SsSpuMalloc` and patches a pointer table, as a SEP or track loader would. The check compares `word >> 8` with `0x564142` and the low byte with `0x70`: this is `pBAV`, the **VAB** magic, and `+0x12` is `ps`. The "per-track pointer table" is the ProgAtr table, which receives the program -> packed-tone-page rank map ([`vab.md`](../../formats/vab.md#program-slots-vs-packed-tone-pages)). Correct roles: [`audio/libspu.md`](../../subsystems/audio/libspu.md#ssapi-seq-management-layer-above-libspu). |
| The entry that matches "`[u32 format == 2][u16 spu_addr[256]]`, every address `>= 0x8000`" is `monster.snd` | falsified (it is `summon.dat`; `monster.snd` is a multi-bank VAB two entries away) | [details ↓](#a-clut-read-as-a-256-slot-spu-address-run) |
| Op-`0x35` sub-op 9 is a **queue**, triggered by the next scene entry | falsified (it is a start behind an asset-load barrier) | [details ↓](#op-0x35-sub-op-9-was-never-a-queue) |
| `_DAT_8007B910` is the live screen brightness | falsified (it is the live **audio level**) | Plausible: the value ramps down during a summon and back up afterwards, and a summon visibly dims the screen. All 26 read sites in the dumps end in a volume setter and none in a draw primitive. The dimming uses a separate accumulator, `_DAT_8007B440` (`FUN_801ED308` -> the wipe emitter `FUN_8003479C`), which ramps at the same time. Answer: [`re-settled-threads.md`](../re-settled-threads/audio.md#_dat_8007b910-is-the-live-audio-level-not-screen-brightness). |
| `FUN_800684CC` keys a voice off by VAB id | falsified (it keys off by owner halfword) | Plausible: a routine that takes an id and stops voices looks like a bank teardown such as `SsVabClose`. The argument is the owner halfword `seq \| track << 8`, which key-on writes at `0x8006661C`, so the routine stops the voices that belong to one track of one sequence. Passing a VAB id stops whichever voices happen to have that number. |
| The scene-VAB parse offset is why the audio oracle never converges | falsified (those scenes carry no bank at all) | Plausible: no disc entry begins with the magic, so a parse at offset `0` always fails, and that seems to explain an oracle that converges on none of its candidates. The nineteen scenes that qualify for the oracle have no VAB entries, so correcting the parse offset does not change the result. |
| `FUN_801EA9B0` cycles the BGM index | falsified (it plays the row; cycling is `FUN_801E9F64`) | Plausible: the dev menu's `BGM CALL` row shows a changing number, and this routine runs the row's action. The code at `0x801EACBC..0x801EAD20` reads the cursor `_DAT_801F2E90`, indexes the 10-byte sound-test rows at `0x801F2E94` and installs the row's global id. It is the fourth writer of `_DAT_8007BAC8` on the disc and has nothing to do with a "world-map region change". The input handler `FUN_801E9F64` steps the cursor. |
| A mednafen save reports nearly every voice non-`Off` because nothing keys them off wholesale | falsified (there is no `Off` phase; the predicate was talking) | Plausible: every snapshot reports 20 to 24 of its 24 voices as live, so no engine frame can satisfy a superset rule, and `0 converged` looks like a property of the reference. `ADSR.Phase` has no `Off` member: it runs from `0` Attack to `3` Release, and a voice stays in Release after key-off. The test therefore counts every voice that was ever keyed. With `ADSR.EnvLevel != 0` as the test, retail has 4 to 9 audible voices and the engine 4 to 8 ([settled](../re-settled-threads/audio.md)). |
| The dev sound-test table's row `i` carries global BGM id `2000 + i` | falsified (one id is missing from the run) | Plausible: the 71 rows start at `2000`, and sound-test numbering is `2000 + i` everywhere else. The rows contain `2000..=2043` and then `2045..=2071`. Sound-test track 44 has no row, so after the gap the cursor and the id it installs differ by one. Computing the id from the cursor names the wrong track for 27 of the 71 rows. |
| Retail's per-voice reverb mask is `0xC081`, routing voices 0, 7, 14 and 15 | falsified (that word is `SPUCNT`) | Plausible: the trace field is named `reverb_mode`, the value is the same on every frame, and `0xC081` looks like a sparse voice mask. The SPU-ports blob from PCSX-Redux is a **verbatim** copy of the hardware window `0x1F801C00..0x1F801DFF`, so offset `0x1AA` is `0x1F801DAA` = `SPUCNT`: enable, unmute, reverb-master, CD audio. The real `EON`, two words earlier, reads `0x00FFFFFF` (all 24 voices) on every frame of the same capture ([settled](../re-settled-threads/audio.md)). |
| The engine routes no voices through the reverb tank | falsified (both shipped hosts do; the **oracles** did not) | Plausible: a trace from the engine's own code reports `EON = 0` on every frame. Both hosts (the desktop window and the browser page) build their SPU through `StreamResampler::new` -> `set_retail_reverb`. An oracle that builds a bare `Spu` for a trace or a PCM comparison measures a configuration that no player runs. Oracles must construct the SPU the same way as the shipped hosts. |
| The engine runs about half retail's concurrent voices | falsified (two different pieces of music) | Plausible: a mean of 4.83 against 9.78 on the same scene name, measured twice, looks like a real deficit. The *scene* of a save does not decide which track is playing; `_DAT_8007BAC8` does. In the retail `town01` capture it is `2000`, the overworld track, because the player had walked in from the world map. The engine trace plays `2016`, which the scene's own prescript selects. On the same track and comparable stretches the figures are 9.67 / 18 against 9.78 / 19 ([settled](../re-settled-threads/audio.md)). |
| Retail doubles about one note in six across two voice slots | falsified (slots-per-note is the arrangement's, not a side's) | Plausible: `1.158` for retail against `1.002` for the port looks like a difference between voice allocators. When the two sides play the same track the ratio **reverses**: retail `1.002`, the port `1.037` to `1.061`. The figure depends on the piece of music. Town sound effects in the retail window do not explain the doubling either, because a second capture on the same walk in the same town reports `1.002`. |
| The `nilboa` duel states read BGM `4096` | falsified (they read `2009`; the `4096` states are the ending ones) | Plausible: most states have `2000..=2068`, so `4096` looks like an anomaly in whichever states are being examined. `4096` = `0x1000` is the **idle value** that both streaming slots use. It appears in saves that have no field track to play, which are the endings ([settled](../re-settled-threads/audio.md)). |
| `FUN_8001E54C`'s types `2` / `0xC` are VRAM rect uploads, and cases `1` / `3` decode LZS | falsified (SEQ installs and VAB transfers; no LZS arm) | Plausible: scene loads that also upload textures reach the installer, and a staging copy looks like a blit. Type `2` detaches and closes the SEQ player, copies the payload into the slot's staging buffer and opens it with `SsSeqOpen` through `FUN_80026410`. Type `0xC` opens the fixed record `0x800705AC`, and types `1` / `3` call `FUN_8002630C`. In all 90 disc streams whose score is past offset 0, the score is a type-2 chunk ([settled](../re-settled-threads/audio.md)). |
| `FUN_801D4A60` waits on a BGM request / ack pair | falsified (the side-band sound-bank pair) | Plausible: the guard at `0x801D4B58` compares a request word with an acknowledge word, as the BGM handshake does. The pair is `_DAT_8007BABC` / `_DAT_8007BAA0`, which belongs to the side-band sound bank. The engine models that bank as `World::audio.sound_stream` ([`field-locomotion/scripted-actor.md`](../../subsystems/field-locomotion/scripted-actor.md#openers-and-closers)). |
| Every `music_01` entry is a self-contained `[VAB][SEQ]` pair | falsified (76 of 81 are) | Plausible: every entry that has a playable track is such a pair. Following the installer over all 81 entries shows that slot 68 is a bank with no score, slot 74 is that bank's score, and slots 78..80 are placeholder fills. |
| Sound-test rows `68..=80` are two entries past the rows below them (extraction `990 + i`) | falsified (every row is `988 + i`) | Plausible: `1056` has no score, so it looks like a gap in the list, and the shift puts the four placeholder fills on four dev rows. The music test in PROT 0974 loads raw `row + 0x3DE` for all 81 rows (`0x801CEB28`), and its row 68 is marked as a track of two entries, `1056` and `1062` (`0x801CEBA0`). The shift also gave the dance's third song the name of a battle track. |
| `FUN_8003EAE4` streams a whole XA clip | falsified (it only seeks) | Plausible: it takes a clip id, sets the XA drive-state word and is called on every battle action that has a voice line. It issues `CdlSetloc` and then `CdlSeekL` (`li a0,0x15` at `0x8003EB68`), installs no callback and starts no read. Its callers store `0` into `_DAT_8007BC20` directly afterwards. Only `FUN_8003D53C` installs the XA ring (`0x8003D714` / `0x8003D72C`). |
| `FUN_8004DA00` runs when `ctx[+0x276] != 0` | falsified (zero passes) | Plausible: a non-zero byte usually means "enabled". `beq v0,zero,0x8004DA60` at `0x8004DA50` continues when the byte is zero, and a non-zero byte goes to the store that latches `-1`. `FUN_8004FCC8` has the same polarity. |
| The field init's slot-10 load is a bank of ending-scene sound effects | falsified (it is the credits theme) | Plausible: slot 10 is among the SFX slots, and the load runs only in two ending scenes. The code starts a sequence from the score it has loaded and turns the BGM loader off; see [settled](../re-settled-threads/audio.md). |
| `.MAP` and `.PCH` in the sound-driver string cluster are PsyQ SoundArtist intermediates | falsified (they are the field map and the walk-on trigger sidecar) | Plausible: the strings are between `.dpk` and `.pac` and next to `bse.dat`, so the group looks like the extensions of one sound driver. Each string is referenced once, by the field-file loader `FUN_8001F7C0` (`0x8001F834`, `0x8001F8CC`). Its retail branch reads the scene block's map, `.PCH` and prescript in one `0x28`-sector call ([`sound-driver.md`](../../formats/sound-driver.md#map-and-pch-are-field-files)). |

<a id="fun_8003de7c1-waits-out-the-last-voice-clips-span"></a>

### `FUN_8003DE7C(1)` and the last voice clip

The routine polls the CD voice. It counts `gp+0x91C` down by the frame step and returns "busy"
while the counter is positive (`0x8003DF24..0x8003DF34`). This looks like "the drive is still
reading the last clip", and a port that follows it refuses every battle voice requested while the
previous clip should still be playing.

That branch is for the development machine. It runs only while `0x8007BA70 != 0`
(`beq v0,zero,0x8003DEE4` at `0x8003DE90`, the second test at `0x8003DF04`). On the retail path
the poll reads the stream queue, `gp+0x988` (`0x8003DF70..0x8003DF78`), which a CD-XA one-shot
never sets, and the routine that starts a clip stores its length to `gp+0x918`, not to `0x91C`.
Every PCSX-Redux cast film reads `0x8007BA70 = 0` and `gp+0x91C = 120`, the timeout of the stream
load, while clips play.

A voice requested while a clip is sounding replaces that clip. A playing clip does set the drive
word `0x8007BC20` ([memory map](../memory-map.md)), which the shout fallback and the block grunt
read.

<a id="zeto_call_wave_mid_casts-5-db-is-not-a-volume-path"></a>

### Level of `zeto_call_wave_mid_cast`

The `track` channel, which compares real PCM, reads this state `+5.09` dB louder in retail with a
correlation of `0.9995`. This looks like an error in the score's volume chain (sequence volume,
VAB program and tone volume, `SsSetMVol`, the CD input).

In one-second windows, retail is `+2` to `+16` dB louder only during the first six seconds of the
recording, while the cast's own cues sound. In every later window it is within `0.03` dB of the
engine. The `track` channel renders the score and none of the sounds the cast plays. The state
also has no cue voice sounding at its first sample (no voice record has owner `0x21`), so
`--cue-voices` changes nothing.

The extra level is the cast's CD-XA voice (`XA11` channel `0`), counted in an energy ratio over
the whole window. The [`cast` channel](../../subsystems/audio/pcm-cast.md#the-cast-channel), which
renders that voice, reads `+0.01` dB.

<a id="one-note-of-theeders-score-was-not-keyed-late-on-its-own"></a>

### Theeder's late notes

Three held notes of one pad tone in `theeder_summon_mid_cast` read as `151`, `91` and `69` vsyncs
old, with the middle one a vsync later than the other two. A lost sequencer update delays every
later note by the same amount, so it cannot change the gap between two notes. The middle note
therefore looked as if something other than the score's clock had keyed it late: a write racing
the flush, a re-key, or a delayed KON.

The ages were wrong because they were computed from each voice's position in its sample. The tone
loops every `18648` samples, and the two "on-time" notes had been sounding for `813` vsyncs,
through several loops. Dated from the replay's own key-ons, the order is two notes, one lost
update, then every later note a vsync late
([settled](../re-settled-threads/audio.md#what-keyed-theeders-held-notes-apart)). Date a looped
voice by the event that keyed it, never by its sample cursor.

One result of that search remains valid: while a cast's score plays, no routine writes the key-on
accumulator `0x801CDB48` outside the lock that protects the sequencer update. The cue key-on
`FUN_80065034` takes the lock at `0x800650A4`, and the release `FUN_800653C8` takes it at
`0x800653D4..0x800653F0`. The sequencer's own writers (`FUN_80066308`, `FUN_8006688C`,
`FUN_800684CC`) are called from inside `FUN_80062F98`. `SsSeqClose` (`FUN_80061D18`) and the
all-voice reset `FUN_80064BD0` take no lock, but neither runs during such a cast. When retail
plays `2013` outside a fight, every flush of the first `42` s is keyed on the same vsync as in the
port's render.

<a id="retail-does-not-park-a-key-on-behind-an-spu-transfer"></a>

### Key-on during an SPU transfer

`FUN_8006B854` tests `_DAT_8007AF38 & 1` and, when it is set, writes shadow accumulators instead
of the KON register. The word looks like a "transfer busy" flag. On that reading, a retail key-on
that comes one to three vsyncs after the port's was waiting for a DMA to finish. Examples are a
key-on count on `rugi`, the extra key-on on the patched-disc state `dolk2_market_noa`, and one
held note in `theeder_summon_mid_cast`.

The word is libspu's event-queueing switch, and the only store to it in any image is the zero
written by `SpuInit`. A PCSX-Redux watch of the sequencer update and every KON write finds each
KON inside the update that staged it ([key-on
deferral](../../subsystems/audio/trace-oracle.md#a-key-on-is-never-deferred)). Modelling SPU
transfer timing would not move any key-on.

<a id="the-cue-funnels-de-dup-word-is-not-dead"></a>

### The cue funnels' repeat word

The reading was that `0x8007B724` stays `-1` for a whole mode. The search for its writers looked
only for the absolute address, so it found the mode init's `sw v0,-0x48dc(at)` and missed
`sw s0,0x40c(gp)` in the routine that plays queued cues. The same search took that `s0` for a
mixer record pointer. This is true in the one-shot branch (`move s0,v1`), but the sustained branch
skips that instruction and still has the ring id in `s0`.

The word therefore stores the sustained cue that was last keyed ([the repeat
rule](../../formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat)). When a global can be
reached by a gp-relative store, search for both forms.

<a id="a-flees-silent-steps-are-not-the-0x800478c0-gate"></a>

### Silent steps during a flee

The footstep code in `FUN_80047430` is gated on `0x8007BD71`. A flee happens close to the end of
the battle, so the silence seemed to come from that byte falling below `0x11`. A breakpoint on
`FUN_800508DC` through state `0x65` shows the byte at `0xFF` and the cue code running on clip `1`,
against a cue track of zeros. The flee setup had cleared the record
([settled](../re-settled-threads/audio.md)).

<a id="the-battle-track-does-not-start-during-the-spin"></a>

### Start of the battle track

**The reading.** Phase 2 of the intro tick is "load and start battle BGM". Its `FUN_800567A8` call
and `battle bgm %d` string name the track, so the theme starts there, two frames into the
transition.

**Why it is wrong.** `FUN_800567A8` is a debug print. The call that does the work in phase 2 is
`FUN_8001FC00(0x36F + set, 5, ..)`, which reads a bundle. The track is installed and attached by
the branch that runs on completion (`0x801CF91C..0x801CF930`), next to its store of mode `0x14`.
The init keys the field track off (`0x801CEB58..0x801CEB70`). In a capture of a fight entered by
walking, the battle sequence is open and playing on the vsync of mode `0x14`, `139` vsyncs after
the mode-`8` store, with only cue voices in between
([timeline](../../subsystems/audio/bgm-scene-entry.md#the-battle-music-timeline)).

<a id="op-0x35-sub-op-9-was-never-a-queue"></a>

### Op-`0x35` sub-op 9

**The reading.** Field-VM op `0x35` sub-op 9 stores a BGM track for the next scene entry. The op
is next to the pause / resume / stop control words, no scene *entry* script uses it, and its code
opens by comparing two globals, which looks like "is a slot free yet?".

**Why it is wrong.** The code at `0x801E0224` compares `*0x8007BAB8` (the index the resolver
produced) with `*0x8007BA9C` (the index actually loaded). When they differ it branches to
`0x801DEE4C`, which is `move s8,s4`, the dispatcher's way of restoring the PC: the script runs the
instruction again next frame and so waits for the asynchronous asset load. When the load is
complete, `sw v0,-0x4538(a1)` writes `*0x8007BAC8 = id`, the same store that sub-op 1 makes.
Sub-op 11 (`_DAT_8007BA9C = -1`) sets up this wait.

**What is true.** Sub-op 9 does what sub-op 1's select does, and also waits and sets sound-flag
bit 0. **Cutscenes** use it to change music in the middle of a scene. A sweep of the scenes' BGM
cannot show the difference, because prescripts use only sub-op 1. A port that follows the queue
reading plays a cutscene without music and starts its score in the *next* scene.

The opposite reading, that the select *is* the start, is also wrong. Bit 0 keeps the track from
starting until the record's own `0xA` commit, so starting at the select plays the new track over
the fade of the old one. The full code path and the port's routing are in
[`script-vm/opcodes-effects-music.md`](../../subsystems/script-vm/opcodes-effects-music.md#sub-op-9-selects-its-commit-starts-the-track).

<a id="the-256-slot-spu-address-run-that-was-really-a-clut"></a>

### A CLUT read as a 256-slot SPU-address run

**The reading.** A `[u32 mode == 2]` header followed by 256 `u16`s all
`>= 0x8000` is a packed monster sound bank, `h:\mpack\monster.snd`. `0x8000` is
where SPU sample addresses start past the reserved low region, the leading `2`
reads as a format word, and the matching entry's CDNAME label names the sound cluster.

**Why it is wrong.** The matching entry is `summon.dat` (extraction 893,
[`summon-readef.md`](../../formats/summon-readef.md)): header word mode `2`, then `0x200` bytes of
**BGR555 CLUT with the STP bit forced on every non-zero entry**, which sets bit 15 of all 256
halfwords. The values **repeat** (`0x8000 0x8000 0x8000 0x8000 0x8001 0x8001 ...`), and SPU sample
addresses are strictly increasing. A check that the values increase rejects this entry; a
threshold check cannot.

**What is true.** `monster.snd` is extraction **891**: `FUN_8003E104` does `li v0,0x37d` (raw TOC
`0x37D` = extraction 891) next to the `h:\mpack\monster.snd` path string (see
`ghidra/scripts/funcs/8003e104.txt`). Entry 891 is a **multi-bank VAB** with 206 banks and has no
special address table. Attributing the `vab_multi_bank` class to "the `level_up` cluster" comes
from the same CDNAME `+2` shift in an extraction filename
([`cdname.md`](../../formats/cdname.md#numbering-space)).

The `monster_sound_bank` class is kept, with a test that it has zero matches, so that the shape
still has a name. A threshold test over a run of fixed size identifies a shape, not a format.
Where the format implies an order (addresses, offsets, LBAs), test the order.

<a id="bsedat-three-readings-the-gp0x678-trace-overturned"></a>

### Three `bse.dat` readings disproved by the gp+0x678 trace

*Falsified by disassembly.*

The `bse.dat` consumer looks untraced because every reader forms `0x8007B990`
with `lui` + `lw`, a pair the five-form address scan does not accept. Details:
[`re-settled-threads.md`](../re-settled-threads/audio.md#bsedat-record-columns-and-the-gp0x678-consumers).

| Reading | Why it looked right | What is true |
|---|---|---|
| `bse.dat` record `+4` is a `u32 v` taking only 0 and 2 | Reading `+4..+7` as one word; `+5..+7` are zero in every retail row | `+4` is a `u8` category (the VAB-slot selector) followed by three bytes that no code reads. "0 and 2" describes the default values in the file; the cue router rewrites the byte for each cue |
| `bse.dat` is loaded once at sound-init and held for the session | `FUN_8001FA88` has the shape of a sound-init routine and also loads the per-set `.dpk` | Its one caller on the whole disc is battle init `FUN_800513F0`, so the bank reloads for each battle. The buffer slot `0x8007B8D0` is also repointed at every field load |
| The `bse_bank` detector's "`u32` at `+4` under `0x100`" gate is a value bound | It reads as a range check on the trailing field | A category byte can never exceed `0xFF`, so the comparison fails only when a trailing byte is non-zero. It tests that the trailer is zero |

### `bse.dat` carries a second record family with a resident consumer

*Falsified by disc bytes.*

**The reading.** Bytes repeat at a fixed stride inside the loaded buffer, and a matching run in a
second entry looks like a shared footer. This suggests a second record family whose consumer has
not been found.

**Why it is wrong.** Both runs are fill that the same build tool left inside the `VagAtr` tone
rows of a *different file*, whose bytes remained in the sector. The tail of 888 equals those of
886 and 1063, and the tail of 1062 equals that of 1056.

**What is true.** There is no second family and no consumer. A related reading fails in the same
way: that the **dev** branch of `FUN_8001FA88` loads PROT `0x37A`, which would tie the `.dpk` name
to the `sound_data2` family. That branch is the retail branch, and `0x37A` is `bse.dat`. See
[`re-settled-threads.md`](../re-settled-threads/audio.md).
