# Do not re-walk: Audio / sound driver

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

Sound driver, SPU transfers, audio-level globals.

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
| A track's residual against retail PCM is unmodellable sub-vsync jitter | falsified (three defects, then `0.999`) | Plausible: a random `0..=12` sample offset on each flush reproduces the residual's size, and the emulator's cycle counts look out of reach. A per-note fit is a straight line in pitch and another in the flush's staged voices, under a sample of scatter: nothing about it is random. |
| The BGM tail banks must be dropped on every track restage | falsified (a track change closes neither) | Plausible: a restage reloads the score, so dropping the banks with it reads as hygiene. `FUN_800243F0`'s stream arm never calls `FUN_8001FF58`; slot 11 closes in the field init. A director that drops on every load is the defect. |
| Op-`0x35` sub-op 3 resumes the BGM and sub-op 4 stops it | falsified (3 pauses, 4 re-attaches and replays from the top) | Plausible: the legacy labels say so and a 3-then-4 pair looks like resume-then-stop. The arm table at `0x801CEE00` (PROT 0897, indexed `sub - 1` behind `sltiu 0xB`) gives 3 = set pause bit 1 + `FUN_80026740`, 4 = clear bit 1 + `FUN_80026478`. The legacy labels silence the score at each of the 64 sub-op-4 sites on the disc. |
| A scene-local BGM id loads PROT `current_scene + 6 + id` from the scene's own block | falsified (it loads global slot 2) | Plausible: `FUN_800243F0` forms exactly that index and stores it. It is only the change-test index; the load arm overwrites the index it loads with `*(0x8007BC64) + 2` (`0x800245A4..0x800245BC`). Retail stages no scene bank. |
| The credits bank overwrites every resident bank below `0x6C810` | falsified (it spans `0x1010..0x641C0`) | Plausible: VAB 10 opens at slot 0's base. Its size covers slots 0 to 3 and stops short of slot 4 / 7 at `0x65010`. |
| `FUN_8001FF58` releases a SEQ slot | falsified (it closes a VAB slot) | Plausible: the teardown op that calls it also stops a sequence, and slot numbers look alike across the two tables. The routine reads the resource record's `+0x8` VAB id and calls `FUN_80068C80` (`SsVabClose`), clearing `+0xB` in the delay slot. |
| A cue whose category's slot is closed falls back to the class-2 bank | falsified (it is silent) | Plausible: a fallback bank is what a single-bank port reaches for. The drainer tests the slot's `+0xB` enable byte and skips the cue (`0x80016CE4..0x80016CEC`); the VAB close zeroes it. |
| The Muscle Dome's hub holds the class-2 bank | falsified (it holds the field bank; slot 2 is closed) | Plausible: the dome's rounds run the battle frame driver, which loads PROT 0869. A retail state at the hub (mode `0x19`) has slot 2 closed and slot 6 open over PROT 0876's header, the bytes the field states hold ([`audio/sfx.md`](../../subsystems/audio/sfx.md#retail-capture-of-the-slot-2--slot-6-residency)). |
| The engine keys on about half retail's key-on rate | falsified (a pairing of the track's opening bars against a mid-track window) | Plausible: the key-on rate over equal-length traces reads `0.244` against `0.488`. A trace only as long as the retail window has nowhere to slide; aligned (engine frame `3111` / `3112`) the ratios are `1.148` and `1.060` ([`audio.md`](../../subsystems/audio.md)). |
| The engine keys on about 15% more often than retail (ratio `1.148`) | falsified (`292` key-ons against `292`, counted exactly) | Plausible: it is the residual once the windows are aligned. But it counts envelope edges, read off a host-clocked SPU, and aligns on sounding pitches. A breakpoint census of `SpuSetKey` against the engine's per-voice key-on counters, aligned on key-on timing, agrees on every count ([`audio/trace-oracle.md`](../../subsystems/audio/trace-oracle.md#count-the-key-ons-not-the-edges)). |
| Retail BGM voices sound at about twice the engine's volume | falsified (a mednafen read-out scale, plus a real `107` vs `100` gap) | Plausible: a mednafen state's `(Voices[n].Sweep[0]).Current` reads about `2.3x` an engine voice volume on the same notes. Mednafen keeps `Current` at the register doubled (`(Control & 0x7FFF) << 1`; the states' own `Regs` shadow reads `0x0850` where `Current` reads `4256`), so `psx_mednafen::spu` halves it. The remaining `1.15x` is the sequence volume: retail runs BGM at `SsSeqSetVol` `107` against a velocity scale of `100`; the port carries it as `RETAIL_BGM_SEQ_VOL` ([`audio.md`](../../subsystems/audio.md)). |
| `FUN_80035B50` is a delay queue | falsified (a round-robin ring of four) | Plausible: a scheduler with an `enqueue` is the obvious port shape for a cue producer. Retail writes the next slot with no free-slot search, so a fifth cue replaces one; the delay is set by the sibling `FUN_80035BAC`. |
| The port sustains about half again retail's sounding voices, so its release tail runs long or it keys fresh slots | falsified (both explanations, and the statistic) | Plausible: the comparand (envelope level, on the track the save holds) looks sound. Two instrument defects sit under it: the windows are not aligned (retail pairs with engine frame `3111`, not frame 0), and the emulator steps its envelope on an audio-paced thread, so a per-vsync capture's envelope statistics move with host speed - two captures of one state disagree on `env_level` for six of ten voice-frames. |
| The native BGM director's `stop` leaves the resume gate open | falsified (it was writing one of two pause representations) | Plausible: a resume that does not resume looks like a gate nobody closed. Two representations of "paused" exist; a `stop` that writes only one leaves unwritten the half the resume consults. |
| The blocking bank for the Seru cast voice is `XA27` / `XA28` / `XA29` | falsified (fifteen other files) | Plausible: those three are the clip slots the dispatcher's `1 / 3 / 5` remap produces, a real but unused corner of the table. The cue id is hardcoded in each cast module's own image - 62 of 64 - and the ids that occur resolve to `XA7`, `XA9..15`, `XA18..20`, `XA22`, `XA23`, `XA25` and `XA34`. |
| The XA cue-duration table has `0x40` entries | falsified (`0x110`) | Plausible: `0x40` covers every arts-shout id, and the reader's one comparison is against `0x100`, not a length. The executable's table runs to index `0x10F`, with interior zero runs (`0x37..0x40`, `0x78..0x88`, `0xE8..0x10A`) that make a short read look like the end. The reader bounds nothing above `0x100`, so a truncated table silently drops every cast cue. |
| The sequencer's pause freezes sounding notes | falsified (it keys them off) | Plausible: a pause is a freeze in most sequencers, and the play cursor is preserved. The script's pause is sub-op 3 (`FUN_8006275C` raising slot flag `0x2`); the per-tick `FUN_80062F98` sees the flag and calls `FUN_800638D8`, which releases every voice the channel owns through `FUN_800684CC`. No script word resumes from the kept cursor: sub-op 4's `FUN_800628F0` resets it to the start for every mode, and sub-op 2 is a stop and rewind (`FUN_800641EC`). |
| `FUN_80058490` is a sound-driver lane, so the table feeding it is a cue list | falsified (it is `MoveImage`) | Plausible: it takes a small id from a compact table in a battle context, the shape of a sound-cue dispatch, with values in a plausible cue range. It moves a VRAM rect to `(0xE0, 0x1DC)` - CLUT row `y = 476` - so `0x801F6418` holds VRAM **x** coordinates, a palette column. |
| `FUN_80068D94` as "`SsSepOpen` / SEP loader" (with `FUN_80068B98` as "`SsSeqOpen`") | falsified (it is the VAB-open head) | Plausible: it validates a magic (read as 'VAP'), reads a count at `+0x12`, `SsSpuMalloc`s and patches a pointer table - a SEP/track loader's shape. The compare is `0x564142` against `word >> 8` plus low byte `0x70` - `pBAV`, the **VAB** magic - and `+0x12` is `ps`. The "per-track pointer table" is the ProgAtr table receiving the program -> packed-tone-page rank map ([`vab.md`](../../formats/vab.md#program-slots-vs-packed-tone-pages)). Correct roles: [`audio/libspu.md`](../../subsystems/audio/libspu.md#ssapi-seq-management-layer-above-libspu). |
| The entry that matches "`[u32 format == 2][u16 spu_addr[256]]`, every address `>= 0x8000`" is `monster.snd` | falsified (it is `summon.dat`; `monster.snd` is a multi-bank VAB two entries away) | [details ↓](#a-clut-read-as-a-256-slot-spu-address-run) |
| Op-`0x35` sub-op 9 is a **queue**, triggered by the next scene entry | falsified (it is a start behind an asset-load barrier) | [details ↓](#op-0x35-sub-op-9-was-never-a-queue) |
| `_DAT_8007B910` is the live screen brightness | falsified (it is the live **audio level**) | Plausible: the cell ramps down during a summon and back up after, and a summon visibly dims the screen. All 26 dumped read sites end in a volume setter, none in a draw primitive. The dim rides the separate accumulator `_DAT_8007B440` (`FUN_801ED308` -> the wipe emitter `FUN_8003479C`); the two ramp together. Answer: [`re-settled-threads.md`](../re-settled-threads/audio.md#_dat_8007b910-is-the-live-audio-level-not-screen-brightness). |
| `FUN_800684CC` keys a voice off by VAB id | falsified (it keys off by owner halfword) | Plausible: a routine that takes an id and stops voices reads as a bank teardown, the shape of `SsVabClose`. The argument is the owner halfword `seq \| track << 8` that key-on stamps at `0x8006661C`, so it stops the voices one sequence's track owns. Passing a VAB id stops whatever shares the number. |
| The scene-VAB parse offset is why the audio oracle never converges | falsified (those scenes carry no bank at all) | Plausible: a parse handed offset `0`, where no disc entry begins with the magic, always fails - a ready explanation for an oracle that converges on none of its candidates. The nineteen scenes the oracle qualifies carry no VAB entries, so the figure does not move when the parse offset is right. |
| `FUN_801EA9B0` cycles the BGM index | falsified (it plays the row; cycling is `FUN_801E9F64`) | Plausible: the dev menu's `BGM CALL` row shows a moving number, and the routine is the row's action dispatcher. The arm at `0x801EACBC..0x801EAD20` reads the cursor `_DAT_801F2E90`, indexes the 10-byte sound-test rows at `0x801F2E94` and installs the row's global id - the fourth disc-wide writer of `_DAT_8007BAC8`, not a "world-map region change" writer. Stepping the cursor is the input half, `FUN_801E9F64`. |
| A mednafen save reports nearly every voice non-`Off` because nothing keys them off wholesale | falsified (there is no `Off` phase; the predicate was talking) | Plausible: every snapshot reports 20 to 24 of its 24 voices live, so a superset rule on an engine frame's mask looks unsatisfiable and `0 converged` reads as a fact about the comparand. `ADSR.Phase` has no `Off` member - it is `0` Attack through `3` Release, and a key-off parks a voice in Release - so the predicate counts every voice the state ever keyed. Against `ADSR.EnvLevel != 0` retail holds 4 to 9 audible voices against the engine's 4 to 8 ([settled](../re-settled-threads/audio.md)). |
| The dev sound-test table's row `i` carries global BGM id `2000 + i` | falsified (one id is missing from the run) | Plausible: the 71 rows open at `2000`, and sound-test numbering is `2000 + i` everywhere else. The rows carry `2000..=2043` and then `2045..=2071`: sound-test track 44 has no row, so above the gap the cursor and the id it installs differ by one. Deriving an id from the cursor names the wrong track for 27 of the 71 rows. |
| Retail's per-voice reverb mask is `0xC081`, routing voices 0, 7, 14 and 15 | falsified (that word is `SPUCNT`) | Plausible: the trace field is named `reverb_mode`, the value is stable on every frame, and `0xC081` reads as a sparse voice mask. The PCSX-Redux SPU-ports blob is the hardware window `0x1F801C00..0x1F801DFF` **verbatim**, so offset `0x1AA` is `0x1F801DAA` = `SPUCNT`: enable, unmute, reverb-master, CD audio. The real `EON` two words earlier reads `0x00FFFFFF` - all 24 voices - on every frame of the same capture ([settled](../re-settled-threads/audio.md)). |
| The engine routes no voices through the reverb tank | falsified (both shipped hosts do; the **oracles** did not) | Plausible: an engine-side trace reports `EON = 0` on every frame, from the engine's own code. Both hosts build their SPU through `StreamResampler::new` -> `set_retail_reverb`; a trace or PCM oracle that builds a bare `Spu` measures an engine nobody runs. An oracle that constructs its own subject has to construct the shipped one. |
| The engine runs about half retail's concurrent voices | falsified (two different pieces of music) | Plausible: mean 4.83 against 9.78 on the same scene name, twice, looks like a real deficit. A save's *scene* does not decide what it is playing - `_DAT_8007BAC8` does. The retail `town01` capture holds `2000`, the overworld track (the save walked in from the world map), while the engine trace plays the `2016` the scene's own prescript selects. Same track, comparable stretch: 9.67 / 18 against 9.78 / 19 ([settled](../re-settled-threads/audio.md)). |
| Retail doubles about one note in six across two voice slots | falsified (slots-per-note is the arrangement's, not a side's) | Plausible: retail `1.158` against the port's `1.002` looks like an allocator difference. On a track-aligned pairing the ratio **reverses** - retail `1.002`, the port `1.037` to `1.061` - so the statistic belongs to the piece. Nor is the doubling town SFX in the retail window: a second capture in the same town, on the same walk, reports `1.002`. |
| The `nilboa` duel states read BGM `4096` | falsified (they read `2009`; the `4096` states are the ending ones) | Plausible: most states carry `2000..=2068`, so a `4096` reads as an anomaly of whichever states are open. `4096` = `0x1000` is the **park sentinel** both streaming slots share; it appears where a save has no field track owed - the endings ([settled](../re-settled-threads/audio.md)). |
| `FUN_8001E54C`'s types `2` / `0xC` are VRAM rect uploads, and cases `1` / `3` decode LZS | falsified (SEQ installs and VAB transfers; no LZS arm) | Plausible: scene loads that also upload textures reach the installer, and a staging copy looks like a blit. Type `2` detaches and closes the SEQ player, copies the payload into the slot's staging buffer and opens it with `SsSeqOpen` through `FUN_80026410`; `0xC` opens the fixed record `0x800705AC`; `1` / `3` are `FUN_8002630C`. All 90 disc streams with a score past offset 0 carry it as a type-2 chunk ([settled](../re-settled-threads/audio.md)). |
| `FUN_801D4A60` parks on a BGM request / ack pair | falsified (the side-band sound-bank pair) | Plausible: the guard at `0x801D4B58` polls a request word against an acknowledge, the BGM handshake's shape. The pair is `_DAT_8007BABC` / `_DAT_8007BAA0`, the side-band bank the engine runs as `World::audio.sound_stream` ([`field-locomotion/scripted-actor.md`](../../subsystems/field-locomotion/scripted-actor.md#openers-and-closers)). |
| Every `music_01` entry is a self-contained `[VAB][SEQ]` pair | falsified (75 of 81 are) | Plausible: every entry that carries a track is a pair. The installer walk over all 81 finds slot 72 a score with no bank, 76..79 one-sector fills and 80 a bank with no score ([settled](../re-settled-threads/audio.md)). |
| `FUN_8003EAE4` streams a whole XA clip | falsified (it only seeks) | Plausible: it takes a clip id, sets the XA drive-state word and is called on every battle action that voices a line. It issues `CdlSetloc` then `CdlSeekL` (`li a0,0x15` at `0x8003EB68`), installs no callback and issues no read, and its callers store `0` into `_DAT_8007BC20` straight after; the XA ring is installed only by `FUN_8003D53C` (`0x8003D714` / `0x8003D72C`). |
| `FUN_8004DA00` arms on `ctx[+0x276] != 0` | falsified (zero passes) | Plausible: a non-zero byte reads as an "enabled" gate. `beq v0,zero,0x8004DA60` at `0x8004DA50` continues when the byte is zero and sends a non-zero byte to the `-1` latch store - the same polarity as `FUN_8004FCC8`. |
| The field init's slot-10 load is a bank of ending-scene sound effects | falsified (it is the credits theme) | Plausible: slot 10 sits among the SFX slots and the load runs only in two ending scenes. The arm starts a sequence from the loaded score itself and latches the BGM loader off; see [settled](../re-settled-threads/audio.md). |
| `.MAP` and `.PCH` in the sound-driver string cluster are PsyQ SoundArtist intermediates | falsified (they are the field map and the walk-on trigger sidecar) | Plausible: the strings sit between `.dpk` and `.pac` beside `bse.dat`, so the run reads as one sound driver's extensions. Each is referenced once, by the field-file loader `FUN_8001F7C0` (`0x8001F834`, `0x8001F8CC`), whose retail branch reads the scene block's map, `.PCH` and prescript in one `0x28`-sector call ([`sound-driver.md`](../../formats/sound-driver.md#map-and-pch-are-field-files)). |

<a id="fun_8003de7c1-waits-out-the-last-voice-clips-span"></a>

### `FUN_8003DE7C(1)` and the last voice clip

The poll drains `gp+0x91C` by the frame step and answers busy while it is positive
(`0x8003DF24..0x8003DF34`), which reads as "the drive is still reading the last clip" and
declines every battle voice requested inside the previous clip's span. That arm is the
development host's: it is reached only while `0x8007BA70 != 0`
(`beq v0,zero,0x8003DEE4` at `0x8003DE90`, the second test at `0x8003DF04`). On the
retail path the poll reads the stream queue, `gp+0x988` (`0x8003DF70..0x8003DF78`), which
a CD-XA one-shot never sets, and the starter stores its span to `gp+0x918`, not
`0x91C`. Every PCSX-Redux cast film reads `0x8007BA70 = 0` and `gp+0x91C = 120`, the
stream load's timeout, through clips that play. A voice inside a sounding clip
replaces it. What the clip does hold is the drive word `0x8007BC20`
([memory map](../memory-map.md)), which the shout fallback and the block grunt read.

<a id="zeto_call_wave_mid_casts-5-db-is-not-a-volume-path"></a>

### Level of `zeto_call_wave_mid_cast`

The real-PCM `track` channel reads the state `+5.09` dB louder in retail with
correlation `0.9995`, which looks like a level fault in the score's volume chain
(sequence volume, VAB program and tone volume, `SsSetMVol`, the CD input). In one-second windows retail is `+2` to `+16` dB louder over the recording's first six
seconds only, where the cast's own cues sound, and within `0.03` dB of the engine in
every window after; the channel renders the score and nothing the cast keys, and the
state has no cue voice sounding at its first sample (no voice record owned `0x21`), so
`--cue-voices` changes nothing. The level is the cast's CD-XA voice (`XA11` channel `0`) in a
whole-window energy ratio, and the [`cast` channel](../../subsystems/audio/pcm-cast.md#the-cast-channel),
which renders it, reads `+0.01` dB.

<a id="one-note-of-theeders-score-was-not-keyed-late-on-its-own"></a>

### Theeder's late notes

Three held notes of one pad tone in `theeder_summon_mid_cast` read `151`, `91` and `69` vsyncs
old, with the middle one a vsync behind the other two. A lost calc delays every later note alike,
so it cannot shorten the gap between two notes, and the note looked keyed late by something that
left the score's clock alone: a write racing the flush, a re-key, a parked KON. The ages were
the voices' places in the sample. The tone loops every `18648` samples, and the two "on-time" notes
had been sounding for `813` vsyncs, through several loops. Dated off the replay's own key-ons the
order is two notes, one lost calc, then every later note a vsync late
([settled](../re-settled-threads/audio.md#what-keyed-theeders-held-notes-apart)). Date a
looped voice by the event that keyed it, never by its cursor.

The sweep made on the way stands: no routine writes the key-on accumulator `0x801CDB48` off the calc's
lock while a cast's score plays. The cue key-on `FUN_80065034` holds the lock from `0x800650A4`, the
release `FUN_800653C8` takes it at `0x800653D4..0x800653F0`, and the sequencer's own writers
(`FUN_80066308`, `FUN_8006688C`, `FUN_800684CC`) are called from inside `FUN_80062F98`. `SsSeqClose`
(`FUN_80061D18`) and the all-voice reset `FUN_80064BD0` take no lock and run on no such cast. Retail
playing `2013` outside a fight keys every flush of its first `42` s on the render's vsync.

<a id="retail-does-not-park-a-key-on-behind-an-spu-transfer"></a>

### Key-on during an SPU transfer

`FUN_8006B854` forks on `_DAT_8007AF38 & 1` into shadow accumulators instead of the KON
register, and the word reads like a transfer-busy flag, so a retail key-on trailing the
port's by a vsync or three (a key-on census on `rugi`, the extra key-on on the patched-disc state `dolk2_market_noa`,
one held note in `theeder_summon_mid_cast`) looks like a mask parked behind a busy DMA. The
word is libspu's event-queueing switch and its only store in any image is `SpuInit`'s zero,
and a PCSX-Redux watch of the calc and every KON write finds each KON inside the calc that
staged it ([key-on deferral](../../subsystems/audio/trace-oracle.md#a-key-on-is-never-deferred)).
Modelling SPU transfer timing would move no key-on.

<a id="the-cue-funnels-de-dup-word-is-not-dead"></a>

### The cue funnels' repeat word

`0x8007B724` read as `-1` for the whole of a mode, because the search for its writers
looked for the absolute address: the mode init's `sw v0,-0x48dc(at)` turned up and the
drainer's `sw s0,0x40c(gp)` did not. The same search read that `s0` as a mixer record
pointer, which is the one-shot arm's `move s0,v1`; the sustained arm branches past it
with the ring id still in `s0`. So the word holds the sustained cue the drainer keyed
([the repeat rule](../../formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat)). A
global a gp-relative store can reach needs both forms searched.

<a id="a-flees-silent-steps-are-not-the-0x800478c0-gate"></a>

### Silent steps during a flee

The cue walk's gate in `FUN_80047430` reads `0x8007BD71`, and a flee is close to the
battle's end, so the silence read as that byte falling below `0x11`. A breakpoint on
`FUN_800508DC` through state `0x65` reads the byte at `0xFF` and the walker running on
clip `1`, against a track of zeros: the flee staging cleared the record
([settled](../re-settled-threads/audio.md)).

<a id="the-battle-track-does-not-start-during-the-spin"></a>

### Start of the battle track

**The reading.** The intro tick's phase 2 is "load and start battle BGM": its
`FUN_800567A8` call and `battle bgm %d` string name the track, so the theme starts
there, two frames into the transition.

**Why it is wrong.** `FUN_800567A8` is a debug print. Phase 2's real call is
`FUN_8001FC00(0x36F + set, 5, ..)`, a bundle read. The install and attach
are the completion arm's (`0x801CF91C..0x801CF930`), beside its mode-`0x14` store, and
the init keys the field track off (`0x801CEB58..0x801CEB70`). A capture of a walked
fight reads the battle sequence open and playing on the mode-`0x14` vsync, `139` after
the mode-`8` store, with only cue voices between
([timeline](../../subsystems/audio/bgm-scene-entry.md#the-battle-music-timeline)).

<a id="op-0x35-sub-op-9-was-never-a-queue"></a>

### Op-`0x35` sub-op 9

**The reading.** Field-VM op `0x35` sub-op 9 stashes a BGM track for the
next scene entry. The op sits beside the pause / resume / stop control words, no
scene *entry* script uses it, and its arm opens by comparing two globals - "is a
slot free yet?".

**Why it is wrong.** The arm at `0x801E0224` compares `*0x8007BAB8` (the index
the resolver produced) against `*0x8007BA9C` (the index actually loaded). The
mismatch branch goes to `0x801DEE4C`, which is `move s8,s4` - the dispatcher's
restore-PC idiom: the script re-runs the instruction next frame, waiting on the
asynchronous asset load. When it clears,
`sw v0,-0x4538(a1)` writes `*0x8007BAC8 = id`, the identical store sub-op 1
makes. Sub-op 11 (`_DAT_8007BA9C = -1`) is the barrier's arming half.

**What is true.** Sub-op 9 is sub-op 1's select plus a wait and sound-flag
bit 0, and it is how a **cutscene** changes music mid-scene. A scene-corpus BGM
sweep cannot see the difference: prescripts emit only sub-op 1. The queue reading
plays a cutscene silent and starts its score over the *next* scene. The opposite
reading - the select *is* the start - is wrong too: bit 0 holds the track off
until the record's own `0xA` commit, so starting at the select plays it over the
outgoing score's fade. Full arm and the port's routing:
[`script-vm/opcodes-effects-music.md`](../../subsystems/script-vm/opcodes-effects-music.md#sub-op-9-selects-its-commit-starts-the-track).

<a id="the-256-slot-spu-address-run-that-was-really-a-clut"></a>

### A CLUT read as a 256-slot SPU-address run

**The reading.** A `[u32 mode == 2]` header followed by 256 `u16`s all
`>= 0x8000` is a packed monster sound bank, `h:\mpack\monster.snd`. `0x8000` is
where SPU sample addresses start past the reserved low region, the leading `2`
reads as a format word, and the matching entry's CDNAME label names the sound cluster.

**Why it is wrong.** The match is `summon.dat` (extraction 893,
[`summon-readef.md`](../../formats/summon-readef.md)): header word mode `2`, then
`0x200` bytes of **BGR555 CLUT with the STP bit forced on every non-zero
entry**, which sets bit 15 of all 256 halfwords. The values **repeat**
(`0x8000 0x8000 0x8000 0x8000 0x8001 0x8001 ...`), and SPU sample addresses are
strictly increasing - a monotonicity check rejects it where a threshold check
cannot.

**What is true.** `monster.snd` is extraction **891**: `FUN_8003E104` does
`li v0,0x37d` (raw TOC `0x37D` = extraction 891) beside the
`h:\mpack\monster.snd` path string (see `ghidra/scripts/funcs/8003e104.txt`).
Entry 891 is a 206-bank **multi-bank VAB**, not a bespoke address table; attributing the
`vab_multi_bank` class to "the `level_up` cluster" reads the same CDNAME `+2`
shift off an extraction filename
([`cdname.md`](../../formats/cdname.md#numbering-space)). The
`monster_sound_bank` class is kept and pinned at zero matches so the shape
stays named. A threshold predicate over a fixed-size run identifies a shape,
not a format; where the shape encodes an ordering (addresses, offsets, LBAs),
assert the ordering.

<a id="bsedat-three-readings-the-gp0x678-trace-overturned"></a>

### Three `bse.dat` readings disproved by the gp+0x678 trace

*Falsified by disassembly.*

The `bse.dat` consumer looks untraced because every reader forms `0x8007B990`
with `lui` + `lw`, a pair the five-form address scan does not accept. Details:
[`re-settled-threads.md`](../re-settled-threads/audio.md#bsedat-record-columns-and-the-gp0x678-consumers).

| Reading | Why it looked right | What is true |
|---|---|---|
| `bse.dat` record `+4` is a `u32 v` taking only 0 and 2 | Reading `+4..+7` as one word; `+5..+7` are zero in every retail row | `+4` is a `u8` category (the VAB-slot selector) plus three bytes no reader touches; "0 and 2" describes the authored defaults, and the cue router rewrites the byte per cue |
| `bse.dat` is loaded once at sound-init and held for the session | `FUN_8001FA88` has the shape of a sound-init routine and also loads the per-set `.dpk` | Its one caller on the whole disc is battle init `FUN_800513F0`; the bank reloads per battle, and the buffer slot `0x8007B8D0` is repointed at every field load |
| The `bse_bank` detector's "`u32` at `+4` under `0x100`" gate is a value bound | It reads as a range check on the trailing field | A category byte can never exceed `0xFF`, so the bound can only fail on a non-zero trailer - it is a zero-trailer test |

### `bse.dat` carries a second record family with a resident consumer

*Falsified by disc bytes.*

**The reading.** Bytes repeat on a fixed stride inside the loaded buffer,
and a matching run in a second entry looks like a shared footer: a second
record family with an unfound consumer.

**Why it is wrong.** Both runs are the same builder's fill inside `VagAtr` tone
rows belonging to a *different file* left in the sector: 888's tail equals
886's and 1063's; 1062's equals 1056's.

**What is true.** There is no second family and no consumer. The companion
reading - that `FUN_8001FA88`'s **dev** branch loads PROT `0x37A`, tying the
`.dpk` name to the `sound_data2` family - fails the same way: that is the
retail branch, and `0x37A` is `bse.dat`. See
[`re-settled-threads.md`](../re-settled-threads/audio.md).
