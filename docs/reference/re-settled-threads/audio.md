# Settled threads: Audio

One area of the [settled reverse-engineering threads](../re-settled-threads.md) register.
The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../re-settled-threads.md#the-evidence-column).

This area covers how the game makes sound: the BGM sequencer and its track-swap
protocol, which sound bank (VAB) a sound-effect cue plays from, the SPU pitch and
reverb rules, the XA voice / movie audio streams, and the `bse.dat` battle cue bank.
They matter when porting or debugging audio, because a wrong bank, pitch or routing
still plays a sound and gives no error.
The owning pages are [`audio.md`](../../subsystems/audio.md),
[`sfx-table.md`](../../formats/sfx-table.md) and [`seq.md`](../../formats/seq.md).

Some terms are used throughout. A *cue* is a request to play a sound effect or voice
clip by its number. The game puts most cues into a list of four slots at `DAT_8007B6D8`
and plays them at the end of the frame. A *VAB* is a sound bank, and it is loaded into a
numbered slot. The code of a spell's *cast module* is divided into phases called *arms*,
numbered by `ctx[+0x279]`, where `ctx` is the battle context. The *frame step* is the
number of vsyncs that one game frame takes. The `cast`, `track` and `emitter` *channels*
are scores that compare the port's sound with a recording of retail.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Op-`0x35` sub-op `0xA`, the track-swap commit](#op-0x35-sub-op-0xa-the-track-swap-commit)
- [Hyper Arts fanfare selector](#hyper-arts-fanfare-selector)
- [The BGM word during a track swap's read](#the-bgm-word-during-a-track-swaps-read)
- [The drive word before a clip ends](#the-drive-word-before-a-clip-ends)
- [XA clip-table writer + `(clip_id, chan)` cue census](#xa-clip-table-writer--clip_id-chan-cue-census)
- [SFX cue bank routing](#sfx-cue-bank-routing)
- [PROT entries of SFX VAB slots 1 / 3 / 6 / 11](#prot-entries-of-sfx-vab-slots-1--3--6--11)
- [The `FUN_8006EF18` trio](#the-fun_8006ef18-trio)
- [`_DAT_8007B910`, the audio level](#_dat_8007b910-the-audio-level)
- [Key-on pitch](#key-on-pitch)
- [`FUN_80018DB0`, the rumble cadence](#fun_80018db0-the-rumble-cadence)
- [XA channel map / STR demux SM](#xa-channel-map--str-demux-sm)
- [A slot-8 monster bank that runs into the reverb work area](#a-slot-8-monster-bank-that-runs-into-the-reverb-work-area)
- [A slot-7 monster bank under a slot-8 bank](#a-slot-7-monster-bank-under-a-slot-8-bank)
- [Freed's reaction cues](#freeds-reaction-cues)
- [SPU reverb live routing (C7-REVERB)](#spu-reverb-live-routing-c7-reverb)
- [bse.dat record columns and the gp+0x678 consumers](#bsedat-record-columns-and-the-gp0x678-consumers)
- [`bse.dat` record families](#bsedat-record-families)
- [Ring cue timing against the frame that queued it](#ring-cue-timing-against-the-frame-that-queued-it)
- [Voice delay from a summon's seek](#voice-delay-from-a-summons-seek)
- [Theeder's held notes](#theeders-held-notes)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Does the music play on under the movies of `town0d` and `jouine`? | resolved (yes) | `capture` | In both scenes the script was run to the movie with pad input. Voices sound in `142` of `142` samples under `fmv_id 6` of `town0d` and in `148` of `149` under `fmv_id 8` of `jouine`, with the newly started tracks `2034` and `2069`. `jouine` starts a fade-out right after it commits `2040`, and starting the sequence cancels it, so the track sounds for another `4,000` vsyncs ([music under a movie](../../subsystems/audio/bgm-control.md#music-under-a-movie)). |
| Why did track `2016` score lower in the comparison beside the river in Rim Elm? | resolved (setting the river's volume delays the notes of the music) | `disassembly` + `capture` | In each tick the river's sound source sets the volume of its voices through `FUN_800657D0`, which marks those voices. The routine that sends changes to the SPU calls `FUN_8006C048` for every marked voice before it starts new notes, so on every second such call in the field the notes start about `2.5` samples later. With this in the port, the `emitter` channel of the five river states scores `0.997..0.998`, against `0.985..0.991` before. [Emitter levels in the flush](../../subsystems/audio/pcm-residuals.md#an-emitters-level-rides-the-scores-flush). |
| Does the overworld music continue when the player walks into East Voz Forest? | resolved (the player does not walk in: `map01` `P2[31]` is a cutscene that the entry script starts, and the engine keeps its music) | `capture` + `disassembly` | `P1[0]` of `map01` starts `P2[31]` (actor `0x34`, counted over all partitions) if flag `0x2C3` is set. `vozz` `P1[7]` sets the flag before its own sub-op 6. No walk-on trigger names the record. `P2[28]`..`P2[32]`, `map02` `P2[11]` and `map03` `P2[16]` are started in the same way. Retail from `vozz_genesis_tree_songi` keeps `2035` through both doors. The `2000` in `vozz_ozma_hatching_hover` came from changing memory to make that state. [Write-up](../../subsystems/audio/bgm-swap.md#the-overworlds-story-cutscenes-are-door-records-too). |
| Does the port play a wrong track after a memory-card load or a return from a cutscene, in the states of the tree revival and in `son`? | resolved (no; the differences came from the start values of the test and from events before the state) | `capture` + `disassembly` | The set of test states dropped the `Bgm 2035` that a tested script replays for `vozz` `P2[17]`. With it, both `vozz` states read the same word as retail. The `map01` state still has music that an earlier step of its scene kept, and a cue queued before the script resumed. The `son` state differs because of PCSX-Redux's `ENVX`. Every other state in which the player can walk, including boots from a retail memory card, plays retail's track. [Write-up](../../subsystems/audio/state-sweep.md). |
| Does a field script change the requested BGM while the previous request is still being read from the disc? | resolved (**no** script record does) | `disassembly` | No script record on the disc has a second sub-op `1` that runs a frame or more after a first one but within the `66` vsyncs of the read. Two in the same frame do no harm. [Write-up](#no-script-changes-the-bgm-word-inside-a-swaps-read). |
| What clears `0x8007BC20`, the state of the CD audio drive, before a clip ends? | resolved (`FUN_8003ED04`, which stops the clip; battle code never calls it while a clip sounds) | `disassembly` + `capture` | Disc seeks and the loading of data stop a clip. In battle, the routine that seeks ahead, the seeks of the modules and the loader for battle data all wait while a clip sounds. [Write-up](#what-clears-the-drive-word-before-a-clip-ends). |
| What makes the voice of a summon louder than the volume set for a cue? | resolved | `disassembly` + `capture` | Any change of the audio level `_DAT_8007B910` while the clip plays does. `FUN_8001698C` passes the change to `FUN_8002614C` (`0x80016A1C..0x80016A34`), which starts with `SsSetSerialVol(0, 0x3FFF, 0x3FFF)` (`0x80026168..0x80026174`). In Orb's cast the level is still falling when the voice starts (from `180` to `161` over its first `21` vsyncs, read frame by frame), and in the recording the clip is `0.74` dB louder than the cue volume. Port: `StreamResampler::raise_cd_volume_to_full` on every step of the level. |
| Why did the sound of Rage's hits start early when the port ran on the frame steps of the recording? | resolved (three retail frames take longer than their step; timing the frames by the return of `VSync` includes this) | `disassembly` + `capture` | `VSync(n)` waits for the step that the frame before stored (`0x1F800392`, `0x800171B0`). The first frame at step `4` whose work takes more than three vsyncs therefore lasts one longer. By the count that `VSync` stores when it returns (`0x800797D4`), frames run over at vsyncs `78`, `283` and `353`, before the three hits that were earliest. With these included (`over=n`), `cast_steps` rises from `0.7466` to `0.9918`. [Write-up](../../subsystems/audio/pcm-drive.md#a-frames-length-is-timed-off-vsyncs-return) |
| How are the sound cues of a cast produced for the comparison with recorded sound? | resolved | `capture` | The engine itself plays them. It starts from the battle state of the retail comparison, runs the cast one tick at a time and records the sound (`LEGAIA_DIAG_AUDIO_WAV`), which is mixed into the rendered music at a fitted offset below one vsync: the [`cast` channel](../../subsystems/audio/pcm-cast.md#the-cast-channel). Its first run showed that Call Wave played Big Wave's voice and was treated as a hit on Zeto. `zeto_call_wave_mid_cast` now scores `0.9992` at `+0.01` dB over the cast. |
| What decides which voice PROT 0944 plays? | resolved | `disassembly` | The damage computed in arm `0` does: `FUN_801DD6B4(0x38E, ..)` at `0x801F6AD8`, then cue `0x1AD` if the victim's HP is lower and `0x1AB` otherwise (`sltu` at `0x801F6B2C`), so Cort announces a kill. The hit itself comes in arm `3`. No retail recording of this cast has been compared. |
| Why does one note of track `2064` start with ADSR2 `0`? | resolved | `disassembly` + retail interpreter | It follows a note layer for which no voice was found. When `FUN_80066B00` fails, it stores `0` at `+0x2A` of record `24` (`0x80066D74`). That address is the ADSR2 of voice `0`, `0x801CE08A`, in the buffer waiting for the SPU, so a note that was put on voice 0 earlier in the same sequencer call starts with ADSR2 `0`. A write watch in the interpreter from `s2_rimelm_town01` sees `0x80065B50` store `5FC8` and `0x80066D74` store `0` in call `12651` ([allocator](../../subsystems/audio/sequencer-voices.md#a-dropped-layer-zeroes-voice-0s-staged-adsr2)). |
| Why did the port choose other voices than retail in the comparison of note starts? | resolved | `disassembly` + [differential](../../subsystems/audio/differentials.md#the-keying-differential) | The port's record of silent voices started at index `0`, retail's at the `_DAT_801CE204` of the state. The test for release reads the fixed words `0..14`, so this starting point decides whether a silent voice is free after fifteen or sixteen calls ([phase](../../subsystems/audio/sequencer-voices.md#the-silent-historys-phase)). With the right start, nearly all of the remaining `voice` rows are the ends of notes of `2068`. |
| Does a note-off test the MIDI channel? | resolved | `disassembly` + [differential](../../subsystems/audio/differentials.md#the-keying-differential) | No. `FUN_8006688C` tests key, program, owner and VAB (`bne` at `0x80066904`, `0x8006691C`, `0x80066934`, `0x8006694C`). The program is the one the channel has at that moment (`lbu a2,0x37(a2)` in the caller at `0x80061BDC`). A change of program therefore leaves a held note sounding, and the note-off of another channel can release it. |
| At what moment does the voice of a cast start? | resolved | `disassembly` + `capture` | It starts in the arm (phase of the cast module, `ctx[+0x279]`) that contains the call of `FUN_8004FCC8` for the first cue, after the module has waited for its seek and its data. The log of callers has PROT 0904's call in arm `3`, `120` vsyncs after the phases began, and not at the start of the cast. The port plays it there. Port: `module_head_cue_arm`, `World::raise_cast_voice_on_arm`. |
| How long does a CD-XA clip take to start after it is requested? | resolved (on mednafen) | `capture` | `62` or `88` ms if the drive head is in the file of the clip, `371` ms from another file, plus one sector per channel: [start of a clip](../../subsystems/audio/pcm-residuals.md#a-clips-start). No console has been timed. |
| Does the level of the music in `zeto_call_wave_mid_cast` show an error in how the port mixes? | resolved (no) | `capture` | The `+5.09` dB are the sound cues of the cast itself. In windows of two seconds the difference is `+4` to `+14` dB over the first six seconds of the recording, then within `0.11` dB to its end. |
| Why did the port play a flinch sound in Palma's cast that retail does not play? | resolved | `disassembly` + `capture` | Retail's clip is not held back: in `seats.csv` its clip `2` starts in arm `0xF`. In the same pass arm `0xF` stores `8` into the clip's cue cursor (`sb a1,0x1F6(v0)` at `0x801F8360`, `li a1,0x8` at `0x801F82D8`), one past the eight slots, so `FUN_800508DC` plays nothing for the rest of the clip. This is the only slot-B module with such a store. Port: `World::apply_palma_writes`. |
| Why are there no footsteps when the party runs from a battle? | resolved | `disassembly` + `capture` | Before it starts the walk (`+0x1DA = 1`), the code for the escape clears the eight cue slots in the walk record (entry `1`) of every party member: `0x801E7D68..0x801E7D80` for Run, `0x801F7600..0x801F7618` in PROT 0925. A write watch on `flute_spikefish_midcast` catches both stores, `0x801F7600` / `0x801F7618`, in the pass of the escape, and `FUN_800508DC`, which plays the cues, then reads zeros. The condition at `0x800478C0` reads `0x8007BD71 = 0xFF` and does not prevent it. |
| What is `0x8007B724`? | resolved | `disassembly` + `capture` | It is the last sustained cue that was started from the cue list (`sw s0,0x40c(gp)` at `0x80016DC8`), or `-1` after it was stopped. The battle code drops a cue that repeats it ([the repeat rule](../../formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat)). In `tunnelb_nova_pre_scythe_wind` the caster's cue cursor advances twice, and the list gets `0x253` once. |
| When does the music change at the start of a battle? | resolved | `disassembly` + `capture` | The init of the battle intro ends the notes of the field music for sound set `0`, three vsyncs after mode `8` is stored. The battle track starts when mode `0x14` is stored, `139` vsyncs later ([timeline](../../subsystems/audio/bgm-scene-entry.md#the-battle-music-timeline)). |
| Does the port's sequencer start notes at less exact times than retail's? | resolved (no) | `capture` + `inference` | In PCSX-Redux `FUN_80065BAC` runs at the same point of each vsync to within `0.2` of a sample, in a field and a battle state. The write that starts the notes follows `8.7` to `20.8` samples later, depending on the work of the frame. If the port is compared with its own output with that spread added at random, the difference is as large as against retail. The `-12` to `-15` dB of the `track` channel are therefore CPU time ([real retail PCM](../../subsystems/audio/pcm.md)). |
| Does a channel keep its pitch bend for later notes? | resolved (no) | `disassembly` + `capture` | `FUN_8006166C` reads the pitch-bend byte (`lbu a3,0x0(a3)` at `0x800616DC`), passes it through `FUN_80067C1C` to `FUN_80067A1C`, which applies it to the sounding voices, and does not store it. The only store after the read is the delta time at `0x800616FC`. A new note therefore starts at its own pitch. In `party_battle_gobu_gobu`, track `2026` leaves channel 0 at bend `0x0F`, and later notes in retail have the pitch `0x80E` of the note. Keeping the bend gave `0x4C2` and a PCM correlation of `0.743`; without it the correlation is `0.987` ([sequencer port](../../subsystems/audio/port-sequencer.md)). |
| Does any XA stream on the US disc use 8-bit ADPCM? | resolved (no; every channel is 4-bit at 37.8 kHz) | `capture` | `demux-disc-all` reports `bits_per_sample = 4` for all 316 channels in the 34 `*.XA` files. The code for 8-bit data has only synthetic tests. The demuxer, the CLI and the cutscene code use it when a channel reports that width ([xa.md](../../formats/xa.md)). |
| Does a change of the BGM track close the sound bank in slot 3 (streamed by a script) or slot 11 (battle rewards)? | resolved (no) | `disassembly` | `FUN_800243F0` loads each track into slot 1 (`0x80024678` / `0x80024780`) and never calls `FUN_8001FF58`, which closes a bank. Slot 3 is closed when battle mode starts. Slot 11 is closed when the field starts, in `FUN_801D6704` (`0x801D68A4..0x801D68B8` closes 7, 8 and 11 through `a0` in the delay slot). Port `legaia_engine_audio::bgm_tail`, used by the native and the web player. |
| Do waiting sound cues count down while the pause menu or a shop is open? | resolved (yes) | `disassembly` | `FUN_80025F74`, which runs every frame in mode `0x17`, calls `FUN_80016B6C` at `0x80025F9C`, which plays the waiting cues. It needs only that `FUN_8001698C` and `FUN_80017978` return 0. The native and the web player now advance the cues there too. |
| If a script leaves a field track running, can it be heard under a movie in the middle of the game, also in `town0d` and `jouine`? | resolved (yes, where the script left it sounding) | `capture` + `disassembly` | Movies only switch the CD input of the SPU (`0x801CF2D4`, `0x801CF50C`). With movies started by poking memory, a voice went on in 81 / 83 of 84 samples (`town01`, `chitei2`); stopped music stayed off. `town0d` `P2[31]` and `jouine` `P2[16]`, played to in a capture, sound too (142 of 142 and 148 of 149 samples). They start a new track (`2034`, `2069`) by sub-op `0xA` before `fmv_id 6` / `8`, as `town01` does. Sub-op `5` fades out and stops the track in the slot, which between `9 · 5 · 0xA` is the old one ([movies](../../subsystems/audio/bgm-control.md#movies-and-the-score)). |
| What do BGM sub-ops 7 and 5 do? | resolved (7 stores a volume fade for the entry to the next scene; 5 stops the track after a time) | `disassembly` | Sub-op 7 only stores `_DAT_8007B880` (-1 = none), which the initializer of the next field scene reads at `0x801D6B48` for its volume fade. Sub-op 5 is `FUN_800267A8(0, n)`: it sets the cells for an automatic stop `gp+0x808..+0x81C` (target 0, duration `n`) and changes the volume of the sequence over time through `FUN_80062004`. Whether one hears a fade or a sudden stop has not been captured. |
| What does a movie do to the BGM? | resolved (nothing; only the demo of the title screen does something) | `disassembly` | The movie entry `FUN_80025FB4`, the dispatch `FUN_801CEA3C`, the play loop `FUN_801CF098` and the mode change `FUN_80016230` do not call the BGM slot or `SsSeq*`. The sequencer is run by the callback of the root counter (the one reference to `FUN_80062F98` is the data word at `0x8007A910`), so the music that the script left goes on under a movie. The title demo releases the slot (`0x801DDD7C` / `0x801DDD84` in PROT 0899), and `FUN_8002574C` (CARD INIT) loads the title music again and starts it from the beginning (`0x80025948`). The music can be heard with the movie's own sound ([music under a movie](../../subsystems/audio/bgm-control.md#music-under-a-movie)). |
| What do BGM sub-ops 2, 3 and 4 do to the music? | resolved (stop and rewind; end the notes and pause; play from the beginning) | `disassembly` | Sub-op 2 is `FUN_800266E0` -> `FUN_80064370` -> `FUN_800641EC`: the notes are cut, the cursor goes back to `+0x4`, flag `0x4` is set. Sub-op 3 is `FUN_80026740` -> `FUN_8006282C` -> `FUN_8006275C`: flag `0x2` is set, the cursor stays, and the next tick ends the notes. Sub-op 4 is `FUN_80026478` -> `FUN_80062880(id,1,1)` -> `FUN_800628F0`, which sets the cursor to `+0x4` in every mode (`0x80062934..0x80062948`) before it plays. No script op therefore continues a track in the middle. `FUN_800628F0` does have a pause (mode 0), but no BGM op uses it. |
| What does a BGM id below 2000, local to a scene, load? | resolved (always slot 2 of the global tracks, never a bank of the scene) | `disassembly` + `capture` | `FUN_800243F0` uses `*(0x80084540) + 6 + id` only to test whether the track changed (`0x80024458`). To load, it replaces the index by `*(0x8007BC64) + 2` (`0x800245A4..0x800245BC`) and keeps the id in `gp+0x728`, which only the message `WARNING BGM NO %d` reads. `0x8007BC64` is `990` in 12 of 12 states, so extraction 990 is loaded, the track that id `2002` plays. Retail loads no sound bank of the scene. Engine `SCENE_LOCAL_BGM_FALLBACK_ID` ([audio.md](../../subsystems/audio/bgm-dispatch.md#a-scene-local-id-loads-a-fallback-track-not-a-scene-bank)). |
| Where in SPU RAM is the sound bank of the credits? | resolved (VAB 10 starts where slot 0 starts and overwrites the banks for sound effects) | `disassembly` | `FUN_800265E8` sets `0x800917B0[10] = 0x1010`, the address of slot 0 (`sw v1,0x28(v0)` at `0x80026668`), and `FUN_8002630C` with `a3 = 0` loads there. The samples use `0x1010..0x641C0`, which covers slots 0 to 3 and ends before slot 4 / 7 at `0x65010`. Only the debug overlay clears the mark `0x8007B9B8`, so retail does not load the effect banks again until it is restarted. Test `credits_bank_spu_layout_disc` ([audio.md](../../subsystems/audio/bgm-music-01.md#where-the-credits-bank-lands-in-spu-ram)). |
| How does a round in the Muscle Dome start battle mode? | resolved (the arena stores the mode `0x14`) | `disassembly` | PROT 0977 stores `0x14` into `0x8007B83C` at `0x801D15B8` (`sh v0,-0x47c4(v1)`), so a round runs the code for mode `0x14` in `FUN_8001DCF8` like any battle. During a round slot 2 has the bank for battles, PROT 0869, and slot 6 is closed (the row "Does a round in the Muscle Dome load the sound bank for battles?" below). |
| When does the start of a battle close the sound bank of the field? | resolved (only if the mode is `0x14`) | `disassembly` + `capture` | The code in `FUN_8001DCF8` that closes slots 6 and 3 and clears the mark runs only after `lh 0x8007B83C` / `bne 0x14` at `0x8001DF74..0x8001DF80`. The change to a battle gets there. A call from a minigame overlay, with mode `0x18`, does not. After the start of Baka Fighter, slots 2 and 6 are therefore both open over the same memory, with slot 6's header from PROT 0876 and the samples from PROT 0869 ([`audio/sfx.md`](../../subsystems/audio/sfx.md#retail-capture-of-the-slot-2--slot-6-residency)). |
| Which field script ops play sound cues, and how do their ids work? | resolved (op `0x36` sub `0` / `4` and motion op `0x09`, with the ids directly from the bytecode) | `disassembly` | `jal 0x80035B50` at `0x801E0348` and `jal 0x80035BAC` at `0x801E03D8` (PROT 0897), `a0 = (s16)word1`; motion op `0x09` at `0x80039178`. Ids below `0x200` index the static table, the others record 0 of the scene's prescript. In all scene MANs only `0x20B` in `balden2` is one row past the end of its bank ([`sfx-table.md`](../../formats/sfx-table.md#the-fields-producers-op-0x36-and-the-motion-vms-op-0x09)). |
| Which sound bank does op `0x36` sub-`1` load? | resolved (one of the `vab_01` banks, chosen by the range of the id) | `disassembly` + `capture` | `FUN_800243F0` at `0x800248B4..0x8002494C`: below 2000 (`< 2000`) it loads `vab_01 + 2`; `2000..=2999` loads `+ id - 2000` into slot 3; `>= 3000` loads `+ id - 3000` into slot 6; `0x1000` loads nothing. `*(0x8007BBE4)` is `1072` in the catalogued states ([`sfx-table.md`](../../formats/sfx-table.md#the-side-band-bank-a-field-script-selects)). |
| What writes `DAT_8007B9D8`, the minimum number of vsyncs per frame? | resolved (the init of each mode, and a scene through move-VM ext `0x2F`) | `disassembly` + `capture` | The field init writes `2` (`0x801D6990`). Slot `0x2F` of the jump table `0x801CE868` stores the halfword operand (`0x801D45E4`), and five scene prescripts use it. Record 16 of `opdeene` starts with operand `3`, which is the value in a capture from a cold boot. The name entry `FUN_801F03F0` keeps it at `1` while it is open ([`actor-vm.md`](../../subsystems/actor-vm.md)). |
| How do the sound bank of the field and that of battles share SPU memory? | resolved (they use the same area, which is loaded again when the mode changes) | `disassembly` | Slots 2 and 6 start at the same address. The field init loads PROT 0876 into slot 6 only while the mark `0x8007BAFC` is clear, and closes 2 / 7 / 8 / 11. The battle init closes 6 and 3 and clears the mark (`0x8001DFC0`), as do the start of a minigame (`0x800259A4`, `gp+0x7E4`) and op `0x36` sub `3` ([`sfx-table.md`](../../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6)). |
| What does a cue play if its sound bank is closed? | resolved (nothing) | `disassembly` | `FUN_80016B6C` skips a cue if the byte `+0xB` of its mixer record is zero (`lb v0,0xb(v1)` / `beqz` at `0x80016CE4..0x80016CEC`). `FUN_8001FF58`, which closes a bank, clears that byte in the delay slot of its `jal 0x80068C80`. A cue of category 6 is therefore silent in battle, and `FUN_80035BD0(0)` cancels a cue in the field. |
| What is `FUN_80035B50`? | resolved (it puts a cue into a list of four slots, used in turn) | `disassembly` | It writes the cue and a zero timer into slot `gp+0x158`, notes that slot in `gp+0x15A` and advances to the next of the four, without looking for a free one (cue `sh` `0x80035B6C`, note `0x80035B80`, timer `sw zero` `0x80035B9C`, wrap on `bne a1,4` `0x80035B98`). `FUN_80035BAC` sets the countdown of the noted slot (`0x80035BCC`), and `FUN_80035BD0` overwrites its cue and clears its timer (`0x80035BE4`, `0x80035BFC`). A fifth waiting cue replaces an earlier one ([`sfx-table.md`](../../formats/sfx-table.md)). |
| Why did the port seem to have more sounding voices than retail on the same track? | resolved (two faults in the measurement; the engine needs no change) | `capture` | The places in the music differed. Frame 0 of an engine trace is the start of a track, while a capture is wherever the game was; `s3_rimelm_freeroam` corresponds to engine frame `3111` of `3601`. Aligned, both have the same ten packed ADSR words, the same number of note starts on nine of ten tones, and `71` starts in the engine against `67` in retail. The rest is the envelope, which save states taken each vsync cannot measure, because PCSX-Redux runs ADSR on an audio thread. The **rate** of note starts can be compared. See [aligning windows](../../subsystems/audio/trace-oracle.md#align-the-windows-before-comparing-them). |
| Which voice clip does the cast of a Seru play? | resolved (the **module** of the spell names it, not the caster) | `disassembly` | Of the 64 slot-B images, 62 contain a constant cue id near their start; PROT 0936 and 0937 compute theirs. The ids lead to fifteen streamed files: `XA7`, `XA9..15`, `XA18..20`, `XA22`, `XA23`, `XA25` and `XA34` (e.g. PROT 0903: `li a0,0x134` at `0x801F6E3C`, `jal 0x8004FCC8` at `0x801F6E50`). Three constant ids at four other places are **below** `0x100`, where streamed clips start, and are ordinary cues: `0x22` at `0x801F88FC` / `0x801F894C` and `0x21` at `0x801F8B54` in 0957, `0x56` at `0x801F87BC` in 0958. |
| What limits which streamed voice clip a cue can start? | resolved (two conditions, and **nothing** limits the table index) | `disassembly` | `FUN_8004FCC8` tests only `sltiu v0,s0,0x100` at `0x8004FCD4`. For larger ids it plays nothing if `*(gp+0xA0C)+0x276` is not zero or if `FUN_8003DE7C(1)` reports a data read in progress. Otherwise it reads `DAT_800788B8` at `id - 0x100` without an upper limit (`lhu` at `0x8004FD44`). The clip slot is `(id - 0x100) >> 3`, with slots 1 / 3 / 5 changed to `0x1A` / `0x1B` / `0x1C`. In the executable the table has `0x110` entries, used up to `0x10F` with several runs of zeros inside (`0x37..0x40`, `0x78..0x88`, `0xE8..0x10A`). A reader that stops at `0x40` loses every cue of a cast. |
| Which entries hold sound-test rows `68..=80`? | resolved (`988 + i`, as for the rows below) | `disassembly` | The music test in PROT 0974 loads raw `row + 0x3DE` through `jal 0x8001FC00` (`addiu a0,a0,0x3de` at `0x801CEB28` and `0x801CEC5C`), with no step in the range. A row whose kind word is `3` also loads raw `row + 0x3E4` (`0x801CEBA0`); only row 68, the ending, has it, which gives the pair `1062` and `1056` the field initialiser loads. See [`music-tracks.md`](../music-tracks.md#track-order-on-the-disc). |
| Which music tracks do the minigames play? | resolved (extraction `988 + slot`) | `disassembly` | The loaders name PROT entries `1043` / `1048` / `1054`, raw TOC `0x415` / `0x41A` / `0x420` for `jal 0x8001FC00` (Baka Fighter `li a0,0x415` at `0x801CF2EC`; dance `0x801CFB24` / `0x801CFB14`). The mapping of the `music_01` bank turns them into the BGM ids `2055` / `2060` / `2066`. A single base `990 + slot` would give `2053` / `2058` / `2064`, three different tracks, because `990` is the bank's raw base and these are extraction entries. Free play's third song is raw `0x42B`, extraction `1065`, id `2077`. See [`music-tracks.md`](../music-tracks.md). |
| What happens to sounding notes when the sequencer is paused? | resolved (they **end**; they are not frozen) | `disassembly` | In mode `0`, `FUN_800628F0` passes both comparisons (`bne a2,v0(=1)` at `0x80062988`, `bne a2,zero` at `0x800629D8`) and sets slot flag `0x2` (`ori v0,v0,0x2` / `sw v0,0x98(v1)`). The tick `FUN_80062F98` tests it with `andi v0,v0,0x2` and calls `FUN_800638D8`. This releases, through `FUN_800684CC`, every sounding voice whose owner is that `(sequence, channel)`, stores `0` at the channel's `+0x14` and clears the flag with `li v1,-0x3` / `and`. The play cursor does not change, so the music later continues where it stopped, but the notes do not. |
| What controls the CD / XA drive? | resolved | `disassembly` | `FUN_8003D764` is a state machine with 11 states over the word at `0x800111C4`. The port models it as `xa_transport`, tagged `REF:` and not `PORT:`, because the engine's own streaming follows its structure but no player calls it as a routine. |
| Which reverb does retail use, and for which voices? | resolved (in use; Studio C, for everything) | `capture` | [details ↓](#spu-reverb-live-routing-c7-reverb) |
| How are the channels of XA files and of movies selected? | resolved (read from the code of PROT 0970 and SCUS) | `disassembly` | [details ↓](#xa-channel-map--str-demux-sm) |
| Does `FUN_80018DB0` time a sound or the controller's vibration? | resolved (vibration; it belongs to libpad and not to SsAPI, and there is no cue) | `disassembly` | [details ↓](#fun_80018db0-is-a-rumble-cadence-not-an-audio-one) |
| Which pitch does retail write for a note? | resolved (the original sample rate at the centre note; the port was an octave too low) | `disassembly` | [details ↓](#key-on-pitch-unity-on-centre) |
| Which sound bank does a cue play from? | resolved (its category byte selects the VAB slot; ported, with the two banks that are always loaded) | `capture` | [details ↓](#sfx-cue-bank-routing---the-category-byte-selects-the-vab-slot) |
| Which PROT entries fill SFX VAB slots 1 / 3 / 6 / 11 | resolved (slot 6 = 0876, slot 11 = 0889; 1 / 3 change) | `disassembly` | [details ↓](#which-prot-entries-fill-sfx-vab-slots-1--3--6--11) |
| Do the three routines around `FUN_8006EF18` initialise the SPU? | resolved-negative (they patch the BIOS kernel) | `disassembly` | [details ↓](#the-fun_8006ef18-trio-is-a-bios-kernel-patch-sequence-not-an-spu-init) |
| Is `_DAT_8007B910` the brightness of the screen or the volume of the sound? | resolved (the volume; the names in both players are corrected) | `disassembly` | [details ↓](#_dat_8007b910-is-the-live-audio-level-not-screen-brightness) |
| Does a fight start at full volume when the scene had turned its music down? | resolved (no; the first turn's done band raises it) | `disassembly` + `capture` | No store in `SCUS_942.54` or an overlay writes `_DAT_8007B910` between the script and the fight's first action. See [audio ducking](../../subsystems/battle-action-helpers.md#audio-ducking-_dat_8007b910). |
| What writes the table of XA clips, and which cues use it? | resolved (the writer was found in the code; the list of cues is in `audio.md`) | `disassembly` | [details ↓](#xa-clip-table-writer--clip_id-chan-cue-census) |
| Which sound plays when a Hyper Art is performed? | resolved (one of two fixed channels per character and art, chosen at random, from a separate fanfare file) | `disassembly` | [details ↓](#hyper-arts-fanfare-selector) |
| What does op `0x35` sub-op `0xA` wait for? | resolved (it completes a change of track; both global words are known; ported) | `disassembly` | [details ↓](#op-0x35-sub-op-0xa-is-the-track-swap-commit) |
| What do the columns of a `bse.dat` record mean? | resolved (the same as in the static table of sound effects; `+4` is a `u8` category) | `disassembly` | [details ↓](#bsedat-record-columns-and-the-gp0x678-consumers) |
| What reads `gp+0x678` (`0x8007B990`), the pointer to the `bse.dat` records? | resolved (`FUN_8004FE5C` in battle and the sound test of overlay 0971, through `lui`+`lw`, which the search for address words does not see) | `disassembly` | [details ↓](#bsedat-record-columns-and-the-gp0x678-consumers) |
| When is `bse.dat` loaded? | resolved (when a battle is set up, not at boot) | `disassembly` | The only caller of `FUN_8001FA88` on the disc is `0x80051A3C` in the battle init `FUN_800513F0`, which the battle tick `FUN_80046A20` calls at `0x80046F74` if `ctx[+0x11] == 0`. |
| How does `bse.dat` 888 relate to entry 1195, which looks the same? | resolved (they have the same format; each supplies the cues `>= 0x200` in its own mode) | `disassembly` | 888 is used in battle. In the field, record 0 of the scene's prescript takes its place (`FUN_8001F7C0` changes the pointer at `0x8001F864`). 1195 is such a prescript, and it is right that the detector accepts it. |
| Is there a second kind of `bse.dat` record after the table (0888 `0x94C`, 1062 `0x51AD`)? | resolved (no; these are PsyQ `VagAtr` tone rows of another file, left over in the sector) | `capture` | [details ↓](#no-second-bse-dat-record-family) |
| What is `_DAT_8007BA9C`? | resolved (a mark that **forces the bank to be loaded again** when the BGM changes) | `disassembly` | It is read at `0x8002457C` and compared with `_DAT_8007BAB8` by XOR. If they differ, the next request for a track reads its bank again and does not use the loaded one. Op `0x35` sub-op `9` waits for it before it makes the same `_DAT_8007BAC8` store as sub-op 1. |
| What is `FUN_80065034`? | resolved (`SsUtKeyOnV`) | `disassembly` | Its arguments are `(voice, vabid, prog, tone, note, fine, voll, volr)`. The **second** is the VAB id, so the caller names the bank. `a1` and `a2` go to the program lookup `0x80068B98` as `(vabid, prog)` at `0x800650B4..0x800650C4`, `a0` is checked as a voice (`sltiu 0x18`, `0x800650AC`), and the four stack words `0x50..0x5C` are note, fine, voll, volr (`0x8006503C..0x80065074`). The name `CUE_LEVEL` ("channel mixer level") that a port of an overlay gave the argument fits none of them. |
| How is a VAB stored in its DATA_FIELD stream? | resolved (as **two** chunks; the second contains the samples) | `capture` (disc census, `crates/vab/tests/corpus_chunk_carriage.rs`) | The 4 bytes before every `pBAV` are the header of a chunk that contains only the **header part** of the bank, `0x20 + 0x800 + 0x200 * ps + 0x200` bytes. This holds in all 424 retail banks (every `pBAV` on the disc, 206 of them in the archive PROT 0891). The VAG samples are another chunk of the same stream, and its header is the "+4 skew" that the decoder had described as part of the format. In six entries the SEQ chunk comes **before** the samples, so testing only the offsets `{0, 4}` cannot find them. `psx_vab::vag_body_origin` follows the stream to find the place. |
| What is the index of `monster.snd` that is kept in memory? | resolved | `disassembly` | `[u32 reserved][u32 count][u32 start_sector[count + 1]]` at `0x801C8980`, copied by the `memcpy` of `0x400` bytes at `0x801CEF74` in PROT 0895. `FUN_8003E104` compares its argument with the count and reads the sectors `[table[i], table[i + 1])`, counted from the start of raw TOC entry `0x37D`; a build flag selects a file name from development instead. The last entry is the length of the archive in sectors and not a bank, so the calculation also works for the last bank. |
| Is the `+4` before the samples of a VAB part of the format? | resolved (no; two errors in the port that cancelled except in six entries) | `capture` (disc census; both wrongs are the port's own parse and upload) | The port's parser reported the start of the samples four bytes too early, and its upload moved it by the same four, so the errors cancelled in 212 of the 218 entries that have a VAB inside a stream. In the other six (`0886`, `1058`, `1059`, `1063`, `1064`, `1065`) the SEQ chunk comes before the samples, so the four bytes uploaded as sample data were SEQ bytes. The share of legal filter values in those rises from 0.53-0.84 to 1.00 once the start is read from the stream, with `psx_vab::vag_body_origin_at` + `parse_in_stream`; [`vab.md`](../../formats/vab.md). |
| What is in PROT 1062? | resolved (a DATA_FIELD stream with one chunk, a SEQ) | `capture` (disc read) | One chunk with type byte `0x02` and payload `pQES`. After it, the last sector contains only zeros and left-over tone rows. This is why the stream reader reported the entry as partly covered, although it is parsed. |
| What selects the music when a scene is entered? | resolved (the scene's own script, not the loader) | `disassembly` | The word for the requested BGM, `_DAT_8007BAC8`, has four `sw` sites on the disc, all in PROT 0897: `0x801E012C` (field-VM op `0x35` sub-1), `0x801E0254` (sub-9), `0x801EAD1C` (the `BGM CALL` row of the dev menu) and `0x801D6844`, a conditional `sw $zero` in the scene initializer `FUN_801D6704`. The loader **clears** the id and the script sets it. A port that expects the scene load to select the track finds nothing to read. The search must include `gp`-relative accesses: there are 14 on the disc, and a search for absolute addresses finds none of them. |
| What does the row `BGM CALL` of the dev menu do? | resolved (it plays a track; another routine changes the selection) | `disassembly` | The code at `0x801EACBC..0x801EAD20` in `FUN_801EA9B0` uses the cursor `_DAT_801F2E90` as an index into the table at `0x801F2E94`: 10 bytes per row, `[i16 global bgm id][8-byte ASCII label]`, 71 rows and an `OFF` row with id `-1`, which sets `_DAT_8007B438` instead. The row number is **not** the id: the rows have `2000..=2043` and then `2045..=2071`, so they differ after the missing `2044`. `FUN_801E9F64` moves the cursor. [details](../../subsystems/world-map/debug-menu.md#fun_801ea9b0---dev-menu-row-action-dispatcher-1000-bytes) |
| How can one tell whether an SPU voice in a capture is audible? | resolved (by the **level** of its envelope, not by its phase) | `capture` | Mednafen's `ADSR.Phase` has no value for "off". It goes from `0` (Attack) to `3` (Release), and a voice stays in Release forever after its note ends, so a test of the phase counts every voice that was ever used. The right test is `ADSR.EnvLevel != 0` (in PCSX-Redux `ADSRInfoEx.EnvelopeVol`). In the 98 retail states, 1624 of 2352 voice slots are at level zero, which gives a median of 7.5 audible voices per state, similar to the engine's 4-8. All earlier conclusions about retail's number of voices that used the phase came from the wrong test. |
| What is BGM id `0x1000`? | resolved (a value for "**no track**", used by both streaming slots) | `disassembly` + `capture` | `4096` is outside the ids `2000..=2077`, and no track is looked up. At `0x8002454C` the loader compares `_DAT_8007BAC8` with `li v0, 0x1000` and goes to `0x80024560`, which copies the requested index `_DAT_8007BAB8` to the loaded index `_DAT_8007BA9C`. The comparison four instructions later then finds them equal and skips the load. The code at `0x800244C0` does the same for the second slot (`_DAT_8007BABC` -> `_DAT_8007BAA0`). Of the catalogued states only those of the ending have it. [`audio/bgm-dispatch.md`](../../subsystems/audio/bgm-dispatch.md#0x1000-is-a-park-sentinel-not-a-track) |
| Can the music in a save state be told from its *scene*? | resolved (**no**, only from `0x8007BAC8`) | `capture` + `disassembly` | Of six catalogued PCSX-Redux states in `town01` only one has `2000`. The others have `2016`, the id that `town01`'s own prescript selects. In the state with `2000` the player walked into the town from the world map; `0x8007BA9C` / `0x8007BC64` confirm it through the formula `base + (id - 2000)`. Matching a retail capture and an engine trace by scene and not by this word compares two different pieces of music. |
| How strong is retail's reverb, and which memory does it use? | resolved (`vLOUT` = `vROUT` = `0x3264`, `mBASE` -> `0x79020`) | `capture` + `disassembly` | `SsUtSetReverbDepth` (`FUN_80065440`) writes the two depths once, from the sound init `FUN_8002689C`. They are **not** in the 32 registers of the preset, so equal Studio C coefficients say nothing about them. The size of the work area, `0x6FE0`, is that of Studio C, which confirms the preset again. `EON` is `0x00FFFFFF`, all 24 voices, in each of 90 frames captured per vsync, while a `.mc` state only shows the 15-22 voices in use at its moment. The engine now uses the measured depth in place of its provisional `0x4000`. |
| Does the port use more voices per note than retail? | resolved (**no**; the number depends on the piece of music) | `capture` | Sounding voices divided by different `(sample, pitch)` pairs is `1.158` in retail and `1.002` in the port for track `2000`, and `1.002` in retail and `1.037`-`1.061` in the port for track `2016`, so the difference changes sign with the track. A second retail capture of the same walk in the same town gives `1.002`, so sound effects of the town are not the explanation either. The three places where the sequencer can drop a note were reached **zero** times. [`audio/trace-oracle.md`](../../subsystems/audio/trace-oracle.md#comparing-per-voice) |
| Does a round in the Muscle Dome load the sound bank for battles? | resolved (yes, PROT 0869 into slot 2, like a battle from the field) | `capture` | From the arena's hub into a round, `FUN_8001DCF8(0x0C)` (from `0x80055D64`) runs with mode `0x14` and closes slots 6 and 3 (`0x8001DFB4` / `0x8001DFBC`). The battle loader (`ra 0x800523B4` / `0x8005241C`) loads raw `0x367` into slot 2, and the header at `0x8008D708` changes from PROT 0876's (`0x2C090`) to 0869's (`0x2FB00`). The run started from the only state in the library whose SCUS differs from retail only by the patch for the starting items ([`audio/sfx.md`](../../subsystems/audio/sfx.md#retail-capture-of-the-slot-2--slot-6-residency)). |
| What do the chunk types of `FUN_8001E54C` load? | resolved (sound banks and music, without LZS) | `disassembly` + disc scan | Jump table `0x80010600`: `0` releases the SEQ slot and copies the header. `1` and `3` open the VAB and transfer its samples (`FUN_8002630C`; `3` in parts). `2` closes the SEQ player, copies the payload into the slot's buffer and opens it through `FUN_80026410` (`SsSeqOpen`). `0xC` opens the fixed record `0x800705AC`. All 90 entries on the disc with a `pQES` past offset 0 store it as a type-2 chunk, and no stream has `0xC` ([`audio/loading.md`](../../subsystems/audio/loading.md#vab-slots---one-installer-twelve-records)). |
| Does every slot of `music_01` contain a `[VAB][SEQ]` pair? | resolved (76 of 81) | `capture` (disc-gated walk) | Following the chunks as the loader does splits 76 of the 81 slots into a bank and a piece of music. Slot 68 is a bank without music, slot 74 is that bank's music, and 78..80 are fill of one sector. The earlier search for magic bytes agrees for all 81 (`engine-scene-host/tests/seq_chunk_walk_disc.rs`, [`audio/bgm-music-01.md`](../../subsystems/audio/bgm-music-01.md)). |
| What happens when the time given to field-VM op `0x35` sub-5 is over? | resolved (the field music is paused) | `disassembly` | At the end of the time `FUN_800267FC` (`0x80026828..0x8002686C`) runs a copy of `FUN_800266E0`, the pause of sub-op 2, on the field BGM slot `0x8007052C`. The engine sends a BGM sub-op 2 event at that moment ([`audio.md`](../../subsystems/audio.md)). |
| What is loaded into sound slot 10 when the field starts? | resolved (the music of the credits, `0x814`) | `disassembly` + `capture` | `FUN_801D6704` (`0x801D71A0..0x801D72D0`) loads the music from raw `0x428` (extraction 1062, one SEQ chunk) and the instruments from raw `0x422` (extraction 1056, a VAB of 53 programs) into slot 10, starts it with `FUN_80026478(0x800705BC)` and sets the mark `0x8007B9B8`. While that is set, `FUN_800243F0` returns at once (`0x8002440C`). In the states of the ending, slot 10's buffer equals the SEQ chunk of extraction 1062 byte for byte, and all sixteen programs that the music uses are in bank 1056. Engine: `mode_entry_init::two_part_bgm_stream` ([`audio.md`](../../subsystems/audio.md)). |
| Can `FUN_80064090`, which restarts a channel of the sequencer, be reached? | resolved (no) | `disassembly` | Its only reference is the `jal` at `0x80063C94`, which needs `channel[+0x22] != 0xFF`. The only two writers of that byte in SCUS (`0x80061DAC`, `0x80064580`) both store `0xFF`. The port is marked `REPLACED-BY`. |
| What does field op `0x35` sub-op 8 (`FUN_80019898`) play? | resolved (nothing, in every catalogued state) | `disassembly` + `capture` | It plays the sequence of the second sound source `0x8007057C` once through `FUN_80026478`. That record has the id, 1 or 2, that the field BGM record `0x8007052C` does not have. In 98 mednafen states its channel is either not loaded (97) or not active (`+8 == 0`, one), so the call returns before it plays anything. The engine does nothing here, which matches. |
| Does the port start one note more than retail in Drake Castle? | resolved (no) | `capture` | Over 2986 vsyncs of track `2021` on `dolk2_field_door_hop`, the engine starts `1094` notes and retail `1094`, and each has its partner. The older `358` against `357` came from `dolk2_market_noa`, a state from a patched disc ([census](../../subsystems/audio/trace-oracle.md#key-on-census)). |
| What are `FUN_80065440`, `FUN_8006ACBC` and `FUN_8006A7A4`? | resolved (`SsUtSetReverbDepth`, `SpuSetReverbModeParam`, `SpuSetNoiseVoice`) | `disassembly` | The first scales each side by `0x7FFF / 127` into a reverb attribute with mask `6` (`0x80065440..0x800654BC`). The second writes the depths to `vLOUT` / `vROUT` of the SPU. The third passes the halfwords `0xCA` / `0xCB`, the `NON` register, to the routine that sets voice masks ([names](../../subsystems/audio/libspu.md#driver-functions)). |
| Do the `.MAP` / `.PCH` strings among the sound-driver code name files of the SoundArtist tool? | resolved (no; they are field files, loaded by `FUN_8001F7C0`) | `disassembly` | Each string is used once, by the loader for field files. Its development branch builds `DATA\FIELD\<scene>.MAP` (`0x8001F834`) and `.PCH` (`0x8001F8CC`, read to buffer `+0x12000`). Its retail branch reads `0x28` sectors from the scene's block (`0x8001F9A4..0x8001F9B4`). They are the field map and the file of walk-on triggers, both on the retail disc. `.spk` is built only in the development branch of `FUN_8001FC00` (`0x8001FC4C`). [`sound-driver.md`](../../formats/sound-driver.md#map-and-pch-are-field-files) |
| What sets the CD input volume `0x75EA` at which a voice plays in battle? | resolved (the clip player, when the drive starts to read) | `disassembly` | State `6` of `FUN_8003D764` loads `addiu a0,zero,0x75` at `0x8003D92C` once the drive reports a read (bit `0x20`) and goes to the shared `jal 0x8003EE7C` at `0x8003D9F4`, which is `SsSetSerialVol(0, v, v)`: `117 * 0x102`. Every single clip plays at this volume, movies at `0x7FFE`. The port's `XA_CUE_GAIN` is the same. [`audio/voice-shouts.md`](../../subsystems/audio/voice-shouts.md#the-cd-input-volume) |
| What writes the pair of scale values at `0x80091658` for sounds with a position? | resolved (the mode init at boot, once) | `disassembly` + `capture` | `FUN_8001DCF8` stores `0x80`, `0x80`, `0` at `0x8001DD60..0x8001DD74`. A search of every image for `$gp`, `lui` and base-plus-offset accesses finds no other writer. The code for the sound source uses the part's `+0x22` as the index (`0x800223F0..0x80022400`), and the rows after 0 are zero in all 98 mednafen states. [`audio/loading.md`](../../subsystems/audio/loading.md#positional-sound-emitters) |

<a id="op-0x35-sub-op-0xa-is-the-track-swap-commit"></a>

### Op-`0x35` sub-op `0xA`, the track-swap commit

*Status:* resolved; ported. Evidence: `disassembly` (a search for every store to these addresses
in SCUS and every overlay image with a known base,
[`address-reference-scan.md`](../../tooling/address-reference-scan.md)).

A script changes the music in two steps. Sub-op 9 requests the new track, and sub-op `0xA`
(`0x801E0264`, field overlay 0897) completes the change. It is not a toggle. It waits until the
new track is loaded, releases the paused old track, sets flag bit 4, which lets the loader install
the new one, and clears the pause bit 1.

- **Nothing sets `_DAT_8007B868`.** The only store in the known code clears bit 1, at `0x8001E008`
  in the mode init at boot, `FUN_8001DCF8`. A search of the raw bytes of all 1233 PROT entries
  adds one accidental data word (`0392_map03.BIN +0x2bc40`, surrounded by data). In retail the
  word is therefore always zero. It is a development switch that all routines for sound sources
  test (`FUN_800266E0` / `80026520` / `26740` / `26478` / `26410`), and sub-op `0xA` returns early
  on it just as they do.
- **Bit 3 of `_DAT_8007B750` is set in one place:** `ori v1,v0,0x8` at `0x800246D0` in
  `FUN_800243F0`, which loads BGM tracks. This happens only during a change of track, after the
  countdown `gp+0x768` has reached zero (it starts at `0x1E` frames when the load starts, `0x3C`
  if the master mode is 2). The loader then waits with its own installation while bit 0 (a start
  controlled by the script, from sub-op 9) is set and bit 4 is not (`0x800246E0..E8`).
- **`FUN_80026520` closes what `FUN_800266E0` only stops.** `800266E0` resets the pan and rewinds
  and stops the sequence (`FUN_80064370`, `SsSeqRewind`), and the source stays active. `80026520`
  waits for a vsync, clears the source's active flag (`+0x8`), rewinds, and closes the handle
  (`FUN_80061E94`, `SsSeqClose`). Together they release the slot completely. The loader calls both
  when it removes a track itself.
- **Sub-ops 2 / 3 / 4:** the pause of sub-op 2 sets flag bit 1. Sub-op 3 also sets it and calls
  `FUN_80026740`, which ends the voices. Sub-op 4 clears it and calls `FUN_80026478`, which starts
  the sequence again.

Port: `SceneHost::route_bgm_events` passes sub-op 10 to `BgmDirector::unhalt_pause`, which
releases the source only while the pause flag is set and then always clears the flag.
`AudioDirector`, used by both players, overrides it; when it starts a track it also clears the
pause flag, as sub-op 1 does in retail. Test:
`crates/engine-scene-host/tests/bgm_midscene_change_disc.rs` (cutscene records of town01 use the
op).

This is described in full in
[`audio/bgm-swap.md`](../../subsystems/audio/bgm-swap.md#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa)
(the steps and the flag bits) and
[`script-vm/opcodes-effects-music.md`](../../subsystems/script-vm/opcodes-effects-music.md#sub-op-0xa-is-the-swap-commit)
(the op). See `ghidra/scripts/funcs/800243f0.txt`, `800266e0.txt`, `80026520.txt`, `8001dcf8.txt`.

### Hyper Arts fanfare selector

*Status:* resolved; the choice was confirmed in the code and in captures.

A Hyper Art plays **none of the character's shouts**, because its action number is below the first
one in the table of shouts. It plays a fanfare instead:

- `FUN_8004AD80`, which starts animations, sees the class byte `0x1A` for a Hyper Art at
  `actor+0x1DA`. It reads the number of the art and starts a clip (`FUN_8004FCC8` ->
  `FUN_8003D53C`) with `jingle_id = rand()%2*3 + base` (class test `li v0,0x1a` at `0x8004B71C`;
  the random number for one character at `0x8004B91C..0x8004B944`, before the `jal` at
  `0x8004BB34`).
- For each character and art this chooses between two fixed channels, `{base, base+3}`, of the
  character's stereo fanfare file (Vahn `XA1.XA`, Noa `XA3.XA`, Gala `XA5.XA`). Unlike the shouts,
  it does not avoid repeating the last one.
- Super Arts and Miracle Arts use the fixed ids `0x101` / `0x111` / `0x121`
  (`0x8004B7AC..0x8004B7D0`), channel 1 of the same file. The last strike of a Miracle Art also
  plays the cues of its animation (`FUN_800508DC`, ids `0xC8..0xFF` plus `+0x38`).

All nine Hyper Arts were captured by reading the variables that `FUN_8003D53C` sets, and every
captured length agrees with the `0x800788B8` table in the real SCUS. Not captured, and only
derived from the rule, are the second channel of seven of the nine arts, the ids at the end of
Vahn's and Noa's Miracle Arts, and channel 0 of `XA1`.

Engine table: `legaia_art::hyper_fanfare::CAPTURED_FANFARES`. This is described in full in
[`battle-action.md`](../../subsystems/battle-action.md).

### XA clip-table writer + `(clip_id, chan)` cue census

*Status:* resolved; the writer is found and the cues are decoded.

- **Table.** `0x801C6ED8` has 34 slots `[CdlLOC][len]` for `XA1..XA34`. A capture at the title
  screen equals the files on the disc byte for byte.
- **Writer.** `FUN_801CFA78` in PROT 0895 `init.pak` (base `0x801CE818`, derived from four
  references to its strings) builds the name `\XA\XA%d.XA;1` for each slot and stores
  `[BCD-MSF][size]` from the ISO9660 lookup `FUN_8005DBB4`. The boot code calls it once at
  `0x801CF500`. The two `lui 0x801c` in SCUS (`FUN_8003D53C` / `FUN_8003EAE4`) only **read** the
  table. Because the writer is in an overlay, a search of SCUS does not find it.
- **Cues** (from all callers of `FUN_8003D53C` / `FUN_8003EAE4`): the voice in menus
  `FUN_8004FCC8`; the grunt of a normal attack (`XA30` channel 0 / 4 / 6, overlay `0x801EEB44`);
  the shout of an art (`FUN_8004C140` -> `XA2` / `XA4` / `XA6` per character, with several
  channels per art); action state `0x6E` (`XA9` through `0x800787AF`); the slot machine `XA1`.
- **Capture.** `scripts/recomp/xa_cue_capture.py` reads the variables that `FUN_8003D53C` sets
  during a battle, frame by frame. It confirms which version of the table is in use and the packed
  lengths in the second half. The picks that were seen are in
  `legaia_art::arts_voice::CAPTURED_ART_CHANNELS`.
- **Take care when counting callers.** Extracted PROT entries that read too far contain code of
  the next overlay. Only the real length of an entry counts (gameover 0902 and world-map 0901 have
  no XA calls of their own).

This is described in full in [`audio.md`](../../subsystems/audio.md) (all cues, single and
streamed) and [`battle-action.md`](../../subsystems/battle-action.md).

<a id="sfx-cue-bank-routing---the-category-byte-selects-the-vab-slot"></a>

### SFX cue bank routing

*Status:* resolved; a cue names its own bank, and both players load two banks and choose by
category. Which PROT entry fills each slot is in [the next
section](#which-prot-entries-fill-sfx-vab-slots-1--3--6--11).

- The `+4` byte of a cue's record is a **category**. It selects one of the 12-byte mixer records
  at `0x80091508 + category*12`.
- `+8` of that record is a **VAB slot id** and not a volume. `FUN_80065034` passes it to
  `FUN_80068b98`, which refuses it unless the bank is open (`_DAT_801CE368[id] == 1`, `lbu` /
  `bne` at `0x80068BBC..0x80068BC8`). It then makes that slot the current bank
  (`0x80068C34..0x80068C48`) and looks up program and tone.
- In every catalogued save state, record `N` has `+8 == N`, and its `+0` is the `VabHdr` of slot
  `N`. So category `N` selects slot `N`.
- Slot 0 is **PROT 0868**: the 512-byte `VagAtr` page of program 0 in a live field state is in
  that entry, at VAB offset `+4`, and `ps = 5` agrees. Slot 2 is **PROT 0869**, which the battle
  loader `FUN_800520F0` loads with `a1 = 2`.
- The 100 records have category `0`: 16, `2`: 53, `6`: 30, `11`: 1.

A port that plays every cue from one bank gives no error and is not silent. In both banks, program
0 has one sample per semitone, so an id of category `0` finds some sample in the wrong bank (the
one in PROT 0869 is about twice as long and a fifth lower, because its `center` bytes are higher).
Tests of the peak, the length or whether a voice started all pass. Only the entry from which the
samples come shows the difference, and the tests that use the disc check that.

Port: `legaia_game_tables::sfx_table` contains the rule (`slot_for_category`,
`prot_index_for_slot`, `SLOT_BANKS`, `PINNED_SLOT_BANKS`). The boot code of `engine-session` and
the play page in the browser each load the two banks into their shared reserved area of SPU memory
and play every cue from its own slot. Categories `6` and `11` use the battle bank instead.

This is described in full in
[`sfx-table.md`](../../formats/sfx-table.md#category-is-a-bank-selector-and-four-banks-are-open-at-once).

<a id="which-prot-entries-fill-sfx-vab-slots-1--3--6--11"></a>

### PROT entries of SFX VAB slots 1 / 3 / 6 / 11

*Status:* resolved; slot `6` is **PROT 0876** and slot `11` **PROT 0889**. The banks in slots `1`
and `3` are chosen while the game runs, so these slots have no fixed entry. Evidence:
`disassembly` for the assignment, with a `capture` byte comparison and a check of the structure.

Two calls bring a bank into a slot. `FUN_8001FC00(raw_toc_index, category, buf, append, len)`
reads the entry; it ignores its second argument. `FUN_8001E54C(category, buf, len)` installs it.
It uses the same 12-byte mixer record as the cues, takes the header buffer from `+0` and the VAB
slot from `+8`, and opens the bank through `FUN_8002630C` -> `SsVabOpenHead` (at the fixed SPU
address of the slot in the table at `0x800917B0`) -> `SsVabTransBody`. The slot is therefore the
`a0` at each call of `FUN_8001E54C`:

| Slot | Entry | Loaded by |
|---|---|---|
| `0` | PROT 0868 | system bank, always loaded |
| `1` | the bank of the current BGM (`music_01`), variable | `FUN_800243F0`, `raw = *(0x8007BC64) + id - 2000` |
| `2` | PROT 0869 (raw `0x367`) / `0875` | `FUN_800520F0`, `FUN_801CF00C` |
| `3` | a `vab_01` bank selected by a script, variable | `FUN_800243F0`, `raw = *(0x8007BBE4) + id - 2000` from `_DAT_8007BABC` |
| `6` | PROT 0876 (raw `0x36E`) | field init `FUN_801D6704` |
| `7` / `8` | the two `monster.snd` banks | `FUN_8003E104` from `FUN_800520F0` |
| `11` | PROT 0889 (raw `0x37B`) | rewards at the end of a battle, `FUN_8004E568` |

Checks of the two assignments:

- PROT 0889 uses exactly one `ProgAtr` slot, number **10**. The one cue of category `11` (`0x50`)
  names program 10 with 2 voices, and that program has 2 tones. The function that loads the bank
  also plays the cue.
- PROT 0876 has **30** VAGs for the 30 cues of category `6`, and its programs `1..=7` cover 29 of
  the 30.
- In a catalogued field state the header buffers of slots 6 and 1 equal extraction 0876 and 0998
  byte for byte. Among all 218 VABs in streams (the `scene_vab_stream` entries) each has only this
  one match, once the words `ProgAtr +8..0xF`, which the game writes, are left out.

Two further rules follow from the same code:

- `FUN_8001D424` writes `+8 = record index` for all 16 mixer records, so the game itself makes the
  category equal to the slot.
- It gives four pairs of records one shared header buffer, and `FUN_800265E8` gives them one
  shared SPU address. Slot 6 and slot 2 are **the same memory in two modes**. Retail therefore
  needs no extra SPU memory for the field cues, and a port that loads its banks once at boot
  cannot simply add them. The array of open banks `_DAT_801CE368` has slots `0,1,3,6` in every
  field state and `0,1,2,7` in every battle state, never 2 and 6 together.

This is described in full in
[`sfx-table.md`](../../formats/sfx-table.md#which-prot-entry-reaches-which-slot) (the assignment,
the memory calculation, the port).

<a id="the-fun_8006ef18-trio-is-a-bios-kernel-patch-sequence-not-an-spu-init"></a>

### The `FUN_8006EF18` trio

*Status:* resolved-negative; the three routines use no SPU register, voice block or libspu
variable. Evidence: `disassembly` (the short BIOS calls and the patch code were both read from the
executable).

- `FUN_8006EF68` only calls the BIOS (`li t2,0xb0; jr t2; li t1,0x4c`) = B0 `0x4C` `StopCARD`.
  `8006EF48` / `8006EF58` beside it do the same with `0x4A` `InitCARD` and `0x4B` `StartCARD`.
- `FUN_8006F088` calls `GetB0Table` and takes entry `0x5B` (`ChangeClearPAD`) as a reference point
  that is the same in all BIOS versions. It **exchanges** the five words at `+0x9C8` from there
  with the static block at `0x8006F058`. That block is a `jalr` back to `0x8006F058`. After the
  exchange the kernel calls a buffer with its own displaced instructions, continues into a wait
  loop of `0xC8` rounds at `0x8006F070`, and returns. The effect is a delay inside a kernel
  routine. Doing the exchange twice undoes it, so installing and removing the patch both call this
  routine.
- `FUN_8006F118` calls `GetC0Table`, takes entry `6` (`ExceptionHandler`) and copies three words
  from `0x8006F180` over `+0x70..+0x78`. This removes the two constants from which `FUN_8006EFD0`,
  the installing routine, computes a kernel address (it then places a jump into SCUS at `+0x28`).
- Both run between `EnterCriticalSection` (`syscall(1)`) and `FlushCache` (A0 `0x44`).
- The patch is installed by `FUN_8006EE8C(pad_enable)`: `ChangeClearPAD(0)`, `InitCARD`, then
  `_EFD0` + `_F088`. `FUN_8006EF18` removes it; `FUN_8002035C` calls that after it has closed
  eight kernel event handles.

This is described in full in
[`functions/runtime-libs.md`](../functions/runtime-libs.md#the-bios-kernel-patch-cluster-8006ee8c--8006ef18).

<a id="_dat_8007b910-is-the-live-audio-level-not-screen-brightness"></a>

### `_DAT_8007B910`, the audio level

*Status:* resolved; the word is a **volume**, and `_DAT_8008457C` is the level set by the player.
Evidence: `disassembly`.

- `FUN_80062004(a, b, c)` calls `FUN_80061EDC(a, 0, b, c)` (arguments moved at
  `0x8006200C..0x80062024`) = `SsSeqSetVol(slot, channel 0, vol, ...)`. The halved value
  (`(v << 15) >> 16`) that `FUN_800267A8` passes is therefore the volume argument.
- `FUN_80026478` passes `v >> 1` to `FUN_8002657C`, which writes it as both channels of
  `FUN_80064890(slot, vol_l, vol_r)`. Both sides are equal, so it is a level and not a pan.
- The dumped code reads the word at **26 places**: `SsSeqSetVol` (six); `SpuSetCommonAttr`
  (`FUN_8006BCB4`, four, each with an `SpuCommonAttr` on the stack that has the word as the CD
  volume); `FUN_8002614C`, which sets the volumes again; `FUN_8002657C`; and arithmetic for
  gradual changes. None leads to a drawing routine.
- The reset `FUN_8001FFA4` stores `0xD7` (`li a0,0xd7` at `0x8001FFE0`) into both `_DAT_8008457C`
  and `_DAT_8007B910`, then calls `FUN_8002614C(0)` (`0x80020020`). Half of a value `0..255` is
  libsnd's range `0..0x7F`.

What changes the level gradually:

- Battle states `0x35` / `0x6F` / `0x70` lower the sound to 75% of the player's level (50% for
  spell ids `>= 0x99`), and `0x51` restores it.
- The sub-list on the world map halves it when it opens and doubles it when it closes.
- Sub-`0xD` of the field VM's `MENU_CTRL` sets it to `(input * _DAT_8008457C) >> 12`, a percentage
  of the player's level.

It is not a brightness. A summon does darken the screen at the same time, but with another value,
`_DAT_8007B440`, which `FUN_801ED308` changes and `FUN_8003479C` draws (limit `0xF2`).

Names in the port: `BattleActionHost::duck_audio_level`, `BattleEvent::RampAudioLevel`,
`SubListEffect::ScaleAudioLevel`, `PanelActorHost::audio_level` (starts at `0xD7`). This is
described in full in
[`battle-action-helpers.md`](../../subsystems/battle-action-helpers.md#the-_dat_8007b910-ramps-are-an-audio-duck).

<a id="key-on-pitch-unity-on-centre"></a>

### Key-on pitch

*Status:* resolved; for `note == center` the pitch register is **`0x1000`**, which plays the
sample at 44.1 kHz.

Sound effects (`FUN_80065034`) and the notes of the sequencer (`FUN_80066308`) use the same
calculation (`FUN_80066e50` / `FUN_80066d8c`) and pass the result to `FUN_80067550`, which stores
it unchanged in the copy of the SPU registers at `0x801CE084 + voice*16` (voice `+4` = pitch).
Nothing scales it afterwards:

```
n     = note + 60 - center + carry        (MIPS div: truncates toward zero)
pitch = PITCH[(n % 12) * 16 + fine] << (n / 12 - 5)
```

- This was compared with the listing of `FUN_80066E50`: `note + 0x3C - center + carry` at
  `0x80066EB4..0x80066EC0`, the division by 12 at `0x80066ECC..0x80066EDC`, the table index at
  `0x80066EEC..0x80066F04`, the load at `0x80066F1C`, the `- 5` at `0x80066F08` and the two shifts
  at `0x80066F2C` / `0x80066F40`. `FUN_80067550` stores the pitch at `0x800678AC`.
- `PITCH` is the table of 192 entries at `DAT_8007A940` (SCUS file `0x6B140`). Every entry is
  exactly `floor(0x1000 * 2^(k/192))` (all 192 compared with the disc; first entry `0x1000`, last
  `0x1fe2`). It covers one octave in steps of 1/16 semitone, and the shift adds the octave. The
  formula is exact, so a port needs no bytes from the disc for it.
- Retail passes `fine = 0x40` for a sound effect at every traced call of `FUN_80065034`, so an
  effect plays half a semitone higher than a sequencer note on the same tone. The two paths also
  differ in whether the fine index stops at its limit or adds a whole semitone.
- A VAG recorded at 22.05 kHz has a `center` twelve semitones higher, so `center` already includes
  the sample rate. Applying `22050/44100` as well plays every voice one octave too low.
- Capture: 126 of 128 voices with a pitch other than zero match this rule exactly. For the other 2
  the bank was exchanged after the note started.
- The PCM comparison with the recompiled game cannot check this rule, because it copies retail's
  captured pitch into the engine's SPU.

This is described in full in [`audio.md` § key-on pitch law](../../subsystems/audio.md).

<a id="fun_80018db0-is-a-rumble-cadence-not-an-audio-one"></a>

### `FUN_80018DB0`, the rumble cadence

*Status:* resolved; the routines around it are **libpad**, `DAT_800915DA` / `DB` are the bytes for
the two motors of the controller in port 0, and the routine plays no sound. Retail has no sound
cue for footsteps. This was read from the instructions: `FUN_8006CE30` and `FUN_8001D230` were
read directly from `extracted/SCUS_942.54` at `0x800 + va - 0x80010000`.

- **`FUN_8006E2B4(buf0, buf1)` = `PadInitDirect`.** `FUN_8001D230` clears `0x44` = 2 x `0x22`
  bytes at `0x800840F8` and calls it with `(0x800840F8, 0x800840F8 + 0x22)` (`addiu a1,a0,0x22`),
  the usual pair of 34-byte report buffers. The routine clears `0x1E0` = 2 x `0xF0` at
  `0x801CE628` (one block per socket), stores the two buffers at `+0x30` of each block, starts
  each buffer with `[0] = 0xFF` / `[1] = 0`, and fills six bytes at `+0x5D` with `0xFF` (the value
  of `PadSetActAlign` for "not assigned"). `FUN_8001822C`, which reads the pads, decodes the
  buffers as `[status][type nibble][inverted u16 buttons]`, with port 1 at `+0x22` / `+0x23`.
- **`FUN_8006CE30(socket, table, len)` = `PadSetAct`.** The instructions have three arguments:
  `a0` goes unchanged into `jalr _DAT_801CE564`, which finds the block of the socket, and `a1` /
  `a2` are kept in `s0` / `s1` and passed on. Ghidra's C code loses `param_1` (artifact #1 in
  [`ghidra.md`](../../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims)).
  `FUN_8006D7B4` at its end stores `ctx+0x28 = table`, `ctx+0x34 = (u8)len`.
- **Related routines.** `FUN_8006CA7C` = `PadGetState` (reads the status byte through `ctx+0x30`,
  then adjusts `ctx+0x49`). `FUN_8006CB3C` = `PadInfoMode`; with `term = 4` it returns the length
  `ctx+0xE3` of the id table for `offs < 0`, otherwise `((u16 *)ctx[0])[offs]` after a range
  check. `FUN_8006CDB0` = `PadSetActAlign`. `FUN_8006D1E0` / `FUN_8006D2AC` = `PadStartCom` /
  `PadStopCom` (`ChangeClearRCnt(3, 0)` vs `(3, 1)`). `FUN_8006EE8C` / `FUN_8006EEE0` call
  `ChangeClearPAD` (B0 `0x5B`) and `InitCARD` / `StartCARD` (B0 `0x4A` / `0x4B`). `FUN_80056618` =
  `_bu_init`. The eight `OpenEvent` / `EnableEvent` pairs on `0xF4000001` / `0xF0000011` are the
  events of the memory card.
- **The bytes that `FUN_80018DB0` writes control the motors.** It stores to `0x800915DA` /
  `0x800915DB`, and `FUN_80018F94` registers the same block for each port with
  `PadSetAct(socket, block+2, 2)`, where
  `block = 0x800915D8 + (socket>>4)*0x40 + (socket&3)*0x10`. The step of `0x40` agrees with `s1+2`
  / `s1+0x42` in `FUN_8001D230`, and the `0x80` cleared bytes are 2 x `0x40`.
- **`DAT_8007B79C` does not say that the player is walking.** `FUN_80018F94` sets it from
  `_DAT_800845A8 == 0 && PadInfoMode(socket, 2, 0) == 0` (the pad reports no extended mode). It
  selects between two layouts of the motor bytes. If it is set, `act[0]` is always `0x40` and
  `act[1]` has the pulse. If it is clear, `act[0]` has the pulse and `act[1]` gets the low byte of
  `gp+0x618` every frame.
- **The routine makes no sound call.** Its other branch counts down ~1200 frames and calls
  `FUN_8005C034(9, 0)`, which repeats `CdControl` (`FUN_8005CF80`) with `CdlPause` until it
  succeeds. That pauses the CD drive and does not stop a voice.

What follows from this:

- The two bytes that were taken for "per-voice trigger bytes" belong together: one switches the
  pulse on and off, the other is its strength. libpad sends them each time it reads the pad.
- `gp+0x614` / `gp+0x618` request a strength of vibration and are not a walking speed (`+0x618` is
  written unchanged into a motor byte). With `gp = 0x8007B318` they are `_DAT_8007B92C` /
  `_DAT_8007B930`. They are written by the field VM's op `0x4C` nibble-4 subs `6` / `7`, the start
  of an encounter, the battle intro, the battle overlay, the modules for summons and casts, and
  the Events setting of the options screen
  ([`audio/libpad-rumble.md`](../../subsystems/audio/libpad-rumble.md#not-ssapi-the-0x801ce628-cluster-is-libpad)).
- `_DAT_8007B8A4` stays at `2` in four runs in the field and on the overworld, so walking requests
  no vibration. This agrees with the game's Vibration options (battles / events / encounters).

It is not SsAPI. The range `0x8006C000..0x8006F000` does contain libspu and libsnd code, and an
array of records of `0xF0` bytes filled with `0xFF` looks like a table for sequences. But `+0x30`
of the block is the button report that `FUN_8001822C` decodes, the id table of `PadInfoMode` makes
no sense for a sequencer, and there are 2 records, the number of controller sockets.

Port: `legaia_engine_system::rumble` has the `// PORT:` tag and controls the motors from the two
request words, which the field scripts and all battle code write
([`audio/libpad-rumble.md`](../../subsystems/audio/libpad-rumble.md#battle-side-rumble)). The old
copy in `engine-audio::footstep`, which used an invented walking speed, has been removed. This is
described in full in
[`audio/libpad-rumble.md`](../../subsystems/audio/libpad-rumble.md#not-ssapi-the-0x801ce628-cluster-is-libpad).

See `ghidra/scripts/funcs/8006e2b4.txt`, `8006ce30.txt`, `8006d7b4.txt`, `8006ca7c.txt`,
`8006cb3c.txt`, `8006cdb0.txt`, `8006d1e0.txt`, `8006d2ac.txt`, `8001d230.txt`, `8001822c.txt`,
`80018db0.txt`, `80018f94.txt`, `8005c034.txt`.

### XA channel map / STR demux SM

*Status:* resolved; both parts were read from the code of PROT 0970 at its base address and the
streaming library in SCUS.

- **The movie overlay does not select an XA channel.** Movies are read with Setmode `0xE0`
  (`Speed|RT|Size1`, no sector filter), so the drive plays every ADPCM sector, and each
  `MOV/MV*.STR` contains exactly one XA track at `(file 1, chan 0)` (checked in the raw subheaders
  of all six movies). The channel of a voice or music clip in the files `XA1..XA34` is selected by
  `FUN_8003D764` in SCUS (`CdlSetfilter {file 1, chan}`, mode `0xC8` at `0x8003D80C`), which
  movies do not use. The file `\DATA\MOV.STR` does not matter either: it is a path from
  development in slots 11..=22 of the movie table and is not on the disc. See [cutscene.md § XA
  channel selection](../../subsystems/cutscene.md#xa-channel-selection).
- **An entry of the movie table has 32 bytes** (`sll v0,v0,0x5` at `0x801CEC9C`), not 64. All nine
  retail slots `0..=8` are valid, every movie on the disc is played, and `MV3.STR` has four parts
  that follow one another. After a movie in the middle of the game, `FUN_801CEA3C` goes to a
  **return scene** (the table of seven names at `0x801CE8AC` and a word for the spawn point).
  Parser `legaia_game_tables::fmv_dispatch` (test with a disc `fmv_dispatch_real`). In the engine,
  `legaia_engine_system::movie::cutscene::fmv_index_to_str_filename` has the same nine slots and
  return scenes. See
  [str-fmv-table.md](../../formats/str-fmv-table.md#authoritative-runtime-mapping).
- **The 24-byte records at `0x801CAE08` are libcd's cache of the directory**: `CdlFILE` structs
  (`[loc][size][name[16]]`). A parser that expects the name first combines each name with the
  location of the next record, and then "MV1 points at disc MV2 / MV6 points at XA15". See
  [str-fmv-table.md](../../formats/str-fmv-table.md#directory-record-cache-0x801cae08-24-b-cdlfile-records).

### SPU reverb live routing (C7-REVERB)

*Status:* resolved; retail uses the reverb preset **`Studio C` for everything, always on**. No cue
switches reverb on for itself. Evidence: the mednafen save states, read by `psx_mednafen::PsxSpu`
(CLI `mednafen-state spu <state>`).

`PsxSpu` reads the saved SPU registers (`Regs` block): `reverb_master_enabled` (`SPUCNT` bit 7),
`reverb_registers` (the 32 reverb registers at `0x1F801DC0..0x1F801DFF`) and `voice_reverb_mask`
(`EON`, the reverb switch of each voice, at `0x1F801D98` / `0x9A`). Mednafen also saves this mask
under `Reverb_Mode`, and the two are equal in every state. In all 45 mednafen states (field / town
/ battle / summon / title / minigames):

- **Reverb is always on** (`SPUCNT` bit 7 is set in all of them). No scene changes it.
- **The preset is always `Studio C`.** The 32 registers are byte-identical in every state and
  equal the `StudioC` preset of libspu (`dAPF1=0x00E3`, `dAPF2=0x00A9`, work area `0x6FE0`).
  [`engine_audio::ReverbMode::identify`](../../../crates/engine-audio/src/spu/reverb.rs)
  identifies the captured registers as `StudioC`.
- **Most voices use reverb (`EON`)**: 15-22 of 24 in any state, for music and effects alike. It is
  the normal routing and not an effect of single cues. The states do not support the idea "Spirit
  Arts / echo cues opt in, everything else dry".

Port: the engine calls `Spu::set_retail_reverb` once when the SPU starts (`StreamResampler::new`):
`ReverbMode::StudioC` for every voice. The retail side of the PCM comparison reads EON as a mask.
The output depth is the measured `0x3264` (`reverb::RETAIL_OUTPUT_VOL`), which `FUN_8002689C`
writes once at sound init (`FUN_80065440(0x32, 0x32)`). Its only other writer is the event for
controller 91, which no piece of music contains.

This is described in full in
[`audio/libspu.md`](../../subsystems/audio/libspu.md#retail-reverb-routing---studio-c-always-on-capture-confirmed).

### bse.dat record columns and the gp+0x678 consumers

*Status:* resolved - grade `disassembly`.

`bse.dat` contains the records of sound cues from id `0x200` on. `FUN_8001FA88` stores the pointer
to them at `0x8001FBC0` (`sw a0,0x678(gp)`). With `gp = 0x8007B318`
(`lui gp,0x8008; addiu gp,gp,-0x4ce8` at `0x80026CA8`) that is `0x8007B990`. There are seven
readers, and all of them form the address as `lui rX,0x8008` + `lw rY,-0x4670(rX)`. The search for
five forms of address reference does not recognise this pair, so the pointer seemed to have no
reader. They are `0x8004FFAC` / `0x8004FFE0` / `0x80050078` in `FUN_8004FE5C`, which plays the
sound cues of battles, and `0x801CEE48` / `0x801CEFC0` / `0x801CF038` / `0x801CF0A0` in the debug
sound test of overlay 0971. Search: `scripts/ghidra-analysis/find-gp-relative-refs.py`.

The columns are those of the static table of sound effects. This follows from **shared code** and
not from similarity. `FUN_80016B6C` decides at `0x80016C24` (`slti v0,s0,0x200`) whether to use
`0x8006F198 + id*8` or `record[id - 0x200]` from `gp[0x5B8]`, and then the same instructions read
the fields from `0x80016CB0` on: `+0` program, `+1` tone (`+i` per voice), `+2` note level, `+3`
number of voices in the low 5 bits / `0x20` sustained, `+4` category, the index of the 12-byte
mixer record `0x80091508 + cat*12`. `+4` is a `u8`, and `+5..+7` are zero in every retail row. The
two places in `FUN_8004FE5C` that change the category (`sb v1,-0x31c(v0)` at `0x8004FFEC`,
`sb v1,0x40c(v0)` at `0x80050084`) both write `record[cue_id - 0x200] + 4`. The sound test stores
`7` at `0xDC(gp[0x678])` before it plays cue `0x21B` = `0x200 + 27`. So the row is the cue id
minus `0x200`, and the category byte is rewritten for each cue. The layout and the files that
contain it are in [`bse-dat.md`](../../formats/bse-dat.md).

<a id="no-second-bse-dat-record-family"></a>

### `bse.dat` record families

*Status:* resolved (negative) - grade `capture`

After their tables, two entries contain more rows that look like records. They are left-over bytes
of other files. The last 1,716 bytes of entry 888 are byte-identical to entries 886 and 1063 at
the same file offsets. The last 1,616 bytes of entry 1062 equal those of entry 1056, except for
two bytes where the padding of its SEQ cut into a row. The fill `C0 00 C1 00 C2 00 C3 00` occurs
in 221 entries, always at an offset `≡ 0x1C (mod 0x20)` (`VagAtr + 0x18`), and only these two have
it without a `pBAV` of their own. `bse_bank::detect` stops at such a row because its `vib / por`
fields are always zero. This works, but the field belongs to another format. Entry 1062 as a whole
is a piece of music without a bank in `music_01` (track 74 of the sound test) that uses the bank
of another entry. See [`bse-dat.md`](../../formats/bse-dat.md).

<a id="how-a-score-ends-and-what-a-loop-end-does"></a>

### Score end and loop end

*Status:* resolved - grade `disassembly`, `capture`

A piece of music can contain a Loop Start and a Loop End. `FUN_8006139C` (CC 99) jumps back only
as often as the count stored by a data entry says. `FUN_80063AA8` (end of track) never uses the
Loop Start: it starts again from the beginning, or stops if the play count is used up. The field
starts its music with a count of `1`, so `2050`, `2057`, `2070` and `2071` play once. A capture of
`2050` runs to its end and then has its flags at `0`. A jump changes no voice, and it does not
wait again for the delta time after the Loop Start. See
[`seq.md`](../../formats/seq.md#loop-markers).

<a id="what-a-tracks-residual-against-retail-pcm-was"></a>

### Track residual against retail PCM

*Status:* resolved - grade `capture`, `disassembly`

Once voices, volumes and pitches agreed, the rendered music still differed from the recording by
`-12` to `-15` dB. Three faults caused this, each found by fitting single notes of the port's
output to mednafen's recording. The first was the moment at which a note starts (the seventh
output, sample `3`, with the real earlier samples). The second was the time that passes before the
notes start (`FUN_8006C048` per waiting voice, `1.2` samples a voice in the recording and `1.34`
by PCSX-Redux's cycle counter). The third was a loop jump that waited again for the delta time
after its Loop Start (`FUN_8006139C`). See [real retail PCM](../../subsystems/audio/pcm.md).

<a id="the-level-of-the-ports-mix-against-retails"></a>

### Mix level against retail

*Status:* resolved - grade `capture`

Compared with mednafen's recorded output, the SPU model started from a state has a correlation of
`1.000` sample for sample and a level within `0.003` dB. A track played from the read position of
the state is within `0.2` dB, and under `0.1` dB per frequency band. The factor `0.75` of the
recorder itself is divided out. See [real retail PCM](../../subsystems/audio/pcm.md).

<a id="what-a-monsters-strike-sounds-like-against-retails"></a>

### Monster strike sound

*Status:* resolved - grade `capture`

With retail's random numbers and inputs (`--strike-deal`: the queue of the state, the values for
the approach and ATK, and retail's random word before each hit), most recordings of strikes agree
cue for cue: the swing, the voice for a block or flinch, the choice of the impact sound, and their
times. The random choice of a block, the order of the random numbers and the damage are therefore
right. The ordinary score is low mostly because the two runs use different random numbers. Some of
the remaining differences are not explained; the page linked below lists what this mode leaves
out. The frame driver takes one random word at `0x80046D2C`, before the hit, so the words for a
block come one step after the first word of the frame. See [the
oracle](../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack).

<a id="why-an-impact-cue-rang-on-a-block"></a>

### Impact cue on a blocked hit

`FUN_80047430` processes a frame in the order hit, effect script, sound cues (`jal` at
`0x800478A0`, `0x800478B8`, `0x800478E4`), and a blocked hit moves the attacker's cue cursor past
the impact cue (`0x801EE6EC..0x801EE6F8`). Nova's clips `7` and `8` both have cue `0x04` (list id
`0x03`) after the swing. In clip `8` it is on the keyframe of the hit, so a port that processed
the cues first played it two ticks before every block voice. In a `--sfx-callers` recording of
`battle_dohaty_nova_v2_strike` the cue routine is called with `4` for the one swing that makes the
target flinch and never for the three that are blocked. *Grade: disassembly + capture.*

<a id="which-bank-terras-battle-keys"></a>

### Terra's battle sound bank

`FUN_800520F0` loads raw `0x36D` (PROT 0875) into slot `2` if `DAT_8007BD11`, the character id in
party seat 1, is `4` (Terra; `0x80052378..0x800523AC`). With 0869 instead, her attack cues `0x40`
/ `0x41` are silent, and eleven cues of arts sound for which 0875 has nothing. With the same bank
as the loader's, `legaia-engine cue-differential --battle` finds every row of `terra_party_battle`
equal. *Grade: disassembly + capture.*

<a id="where-a-monsters-4-category-comes-from"></a>

### Source of a monster's `+4` category

The `+4` category of a cue can be replaced by a value from the monster's animation node.
`FUN_800520F0` stores `7` at node `+0x80` of every monster (`0x8005225C`). If the formation has
different monsters, it then stores `8` for those with the largest id (`0x8005234C`).
`FUN_800513F0` stores `7` for each party member (`0x80051548`). The node of a summoned creature
gets no such store and has `0` (`gimard_summon_visible`,
`battle_rugi_rogue_rogue_thunder_mid_cast`, `battle_rugi_rogue_rogue_wind_mid_cast`).
`cue-differential --battle` compares the bytes of every battle state with
`monster_sound_category`. The only difference is `v0_1_battle_loading_tetsu`, where the loader has
not yet reached the store. *Grade: disassembly + capture.*

<a id="where-glares-landing-cue-sits"></a>

### Glare's landing cue

*Status:* resolved - grade `disassembly` (the id and the arm), `capture` (one landed roll)

Glare can turn its target to stone. Arm 2 of `0x3C` in PROT 0940 counts down to `0x801F6F30`,
makes the random Stone test (`0x801F6F9C`) and, if it succeeds, calls
`FUN_8004FE5C(0xF4, ctx[+0x13])` (`0x15B` for Zora, `0x801F7018`) before the tests for a guard. It
then goes to arm 3. The cue's id in the list is `0x290`. The port makes the test in the same pass
and not at the end of the cast. See [the cast module page](../../subsystems/cast-module.md).

<a id="why-son_field_door_hops-records-hold-two-0x201-voices"></a>

### The two `0x201` voices in `son_field_door_hop`

*Status:* resolved - grade `capture` (the ring writers and the records over time), `disassembly`
of the disc's sample flags (the voice length)

In this state one move-VM part stores cue `0x201` into slot 3 of the cue list (op `0x1D`,
`0x80023688`) every `63` vsyncs, and it is played on voices 23 and 22 in turn
(`autorun_keyon_census.lua` from the state: stores at `34`, `97`, `160`, notes two vsyncs later).
The cue plays tone 0 of bank `2038` at note `60` against centre `84`, pitch `0x400`. Its VAG ends
at block `268` with flag `1` (end without repeat), so the voice stops after about `40` vsyncs on
hardware and in the engine (`38`), and only one voice sounds at a time. Both records read `7FFF`
at `+0x06` because of PCSX-Redux's `ENVX`, which its SPU thread advances by the audio clock of the
host computer ([not emulated
time](../../subsystems/audio/trace-oracle.md#the-envelope-channel-is-not-on-emulated-time)):
watched from the state on, a voice stays at `7FFF` for `30` to `90` vsyncs after its start,
differently each time.

A second part is created `175` vsyncs after the state (`FUN_80021B04` from `FUN_800252EC`, its
first store at `0x80021DC8`) and runs the same loop `12` vsyncs behind the first, after which two
voices do overlap. The engine creates it too, with the two `11` vsyncs apart, but after the time
that the comparison covers. The `ambient` difference in this state is therefore caused by the
capture's `ENVX` and not by the engine.

<a id="what-sounds-at-the-end-of-zenoirs-cast"></a>

### Sound at the end of Zenoir's cast

*Status:* resolved - grade `capture` (the ring and the seats frame by frame), `disassembly` (the show loop)

When `zenoir_summon_mid_cast` is stepped frame by frame in mednafen, every cue at the moment of
the kill appears **twice** in the cue list `DAT_8007B6D8`: `0x18` in slots 1 and 2 at vsync `778`,
`0x18` in slots 0 and 3 at `814`, `0x27A` in slots 1 and 2 at `856`. Two fighters react: arm 11
hits the victim (seat 3, `3469 -> 3268`) and seat 4 (`3542 -> 3350`). Seat 4 is hit because arm 10
made it visible. The arm copies the victim's position to the creature (`(-751, 968)`) and shows
every living monster in seats `3..6` whose position is within a Manhattan distance of `0x400`
(`0x801F7A2C..0x801F7A9C`, `+0x04 = 0x20080200`, `+0x21C = 0`). Seat 4 at `(0, 750)` is `969`
away, seat 5 at `(600, 825)` is `1494`. Arm 11 leaves out hidden fighters. A port that shows only
the victim therefore hits one fighter and plays each cue once, `4..5` dB below the recording. The
port runs the loop (`zenoir_bump_in_reach`), and the level of the cast channel is `+0.09` dB off
(`+1.38` without it). The cues are a few vsyncs later than retail's because the module runs with
the port's frame step `4`, where retail alternates between `3` and `4`. See [the cast module
page](../../subsystems/cast-module/notes-seru-late.md#prot-0908-zenoir).

<a id="when-does-a-ring-cue-sound-against-the-frame-that-pushed-it"></a>

### Ring cue timing against the frame that queued it

*Status:* resolved - grade `disassembly` (the frame driver's order) + `capture` (frame-stepped key-ons)

**Answer.** A cue is put into a list of four slots (the *ring*) and starts to sound at the end of
the frame that queued it. That is one frame step after the vsync at which its slot first shows the
id, and one frame step *before* that frame's picture appears. The port starts the cue in the tick
whose picture it shows, so it differs from retail's order by one step. The remaining difference
per arm in the cast channel comes from the comparison and is not a delay the player hears.

**Retail's order.** In each frame the mode handler runs `FUN_8001698C`, which counts down the
waiting cues, the frame body `FUN_80016444`, then `FUN_80016B6C` (`0x8001702C..0x80017068`), which
does the following:

1. Plays the waiting cues at its start (`0x80016BF8`).
2. Waits for the end of the frame (`jal 0x8005FB84` at `0x80017088` / `0x800171C0`).
3. Swaps the display and draws the ordering table the frame built (`0x80017230`, `0x80017254`,
`DrawOTag` at `0x80017288`), into the buffer that the *next* frame's swap shows.

Retail therefore plays frame `N`'s cue at the end of `N` and shows `N`'s picture at the end of
`N + 1`.

**Measured starts.** Stepped frame by frame in mednafen, the voices of a battle cue start one game
frame after the vsync at which its slot first shows the id:

| State | Step | Slot written | Voices started |
|---|---|---|---|
| `zeto_big_wave_mid_cast` | `4` | `351`, `391`, `399`, `407`, `419`, `483` | `355`, `395`, `403`, `411`, `423`, `487` |
| `zenoir_summon_mid_cast` | `3` | `778` | `781` |
| `son_field_door_hop`, the field part | `2` | - | two vsyncs after its store |

Big Wave's first cue starts `3.9` vsyncs after the engine's, which queues it on retail's vsync, so
the delay is the whole step and not `step - 1`. The [cast
channel](../../subsystems/audio/pcm-cast.md#the-cast-channel) showed the same difference, four
vsyncs, for the party's reactions to Big Wave.

If the work of a frame ends well before its step does, the cue starts at the end of the work.
After the cues are played, the code reads the time the frame has taken (`jal 0x800173BC` at
`0x8001703C`) and stores it to `DAT_80084098`. In the frames of the steal with steps `2` and `3`
that time is `1.3..2.7` vsyncs. The delay of a whole step for Big Wave was measured in frames with
step `4`, where the recorded time is at its limit and does not show an earlier end. A frame can
also take longer than its step and delay its cues by the difference. In the PCSX-Redux film of
Gaza's Neo Star Slash (`gaza2_card_pre_neo_star_slash`), phase 3 has the step byte `4` and the
cost at its limit `700`, while the frames take `6` and later up to `15` vsyncs (`48` frames in
`583` vsyncs, by the frame counter `gp+0x480`). The engine runs the same phase in `240` ticks.

**Why the port does not delay the cue.** Delaying a cue by one step would put it a step behind its
picture, two steps from retail's order. It would also use the port's own step, which differs from
retail's in the arms concerned: `2` during the reactions to Big Wave where retail runs `4`, and
`4` during Zenoir's kill where retail alternates `3` and `4`. In a trial with the port's step, the
delay did not change the median correlation of any cast and lowered the tenth percentile of most:

| Cast | Tenth percentile, no delay | Delayed, first trial | Delayed, with the arms' current cost rows |
|---|---|---|---|
| Big Wave | `0.478` | higher | `0.522` |
| Swordie | `0.774` | `0.33` | `0.332` |
| Zenoir | `0.682` | `0.33` | `0.329` |
| Theeder | `0.342` | lower | `0.308` |
| Guilty Cross | - | lower | - |

**What the comparison does instead.** The render of a cast moves each group of cues to the vsync
of the frame's recorded time, where its step track has one ([ring cue
timing](../../subsystems/audio/pcm-drive.md#a-ring-cue-keys-on-the-vsync-its-drain-ran-in)). The
`cast_steps` channel, which runs the cast on a recording's own steps, delays each cue by retail's
step in that arm ([ring cue
timing](../../subsystems/audio/pcm-cast.md#a-ring-cue-keys-at-its-frames-end)). The `cast`
channel, on the engine's steps, does not.

<a id="no-script-changes-the-bgm-word-inside-a-swaps-read"></a>

### The BGM word during a track swap's read

A change of track takes several frames, because the new one is read from the disc. Stage 6 of this
process takes the index requested at that moment (`0x800247B4..0x800247C4`). If a sub-op `1`
changes the word after the read in stage 2, retail plays the old music and records the new one as
loaded, while the port starts the newer one. Whether a script can do this depends on the scripts
on the disc. `scene-formats/tests/bgm_swap_word_census_disc.rs` follows every record in every
scene MAN from each sub-op `1` along all paths (both branches of each condition, and the table of
a menu) and adds up the waits, `WAIT_FRAMES` values and one for each yield, at one vsync a frame,
the shortest possible. Ops that wait for something else only make a path longer, so the sum is a
lower limit.

There are 201 such places in 81 scenes. From 71 of them another BGM word is reached without a
wait. All of these are in the entry record of a scene, where both stores run in one frame of the
VM, before the loader is called again, and stage 2 reads the last one. None reaches a different
word a frame or more later within the `66` vsyncs of the read (`autorun_bgm_swap_latency.lua`:
stage 6 at `+66` / `+67`). Sub-op `9` repeats itself while the requested and the loaded track
differ (`0x801E0238`), so it waits for the end of the change. Grade `disassembly` (of the scripts
on the disc). The test cannot see two records that each start a track at the same time; no such
pair is known.

<a id="what-clears-the-drive-word-before-a-clip-ends"></a>

### The drive word before a clip ends

`0x8007BC20` is `2` while a single XA clip plays. `FUN_8003D53C` stores it when it starts the clip
(`0x8003D65C`), and `FUN_8003EE00` clears it when the read has passed the last sector of the clip
(`0x8003DA90`, `0x8003EE2C`). The other routine that clears it is `FUN_8003ED04`. It mutes the CD
input (`FUN_8003EE7C(0)`), clears the word (`0x8003ED28`) and pauses the stream, so the clip
stops. It is called by the routine that starts a clip, the seek `FUN_8003EAE4` (`0x8003EB18`), the
stream queue `FUN_8003DDA0` (`0x8003DE28`), the loaders `FUN_8003E104` (`0x8003E234`) and
`FUN_8003E800` (`0x8003E850`), the mode resets `FUN_80015E90` / `FUN_80017714`, the debug menu and
PROT 0969.

In battle none of these calls comes while a clip sounds. `FUN_8004DA00`, which seeks ahead for the
next voice, runs only while the word is `0` (`bne` at `0x8004DA14`). The module of a summon seeks
in an arm before that of its first cue. `FUN_801F12D0`, the only loader of data during a battle,
starts with `slti v0,v0,0x2` on the word (`0x801F12E4`). While a clip sounds it stores stage `1`
and returns, so its read starts again from the first slot when the clip ends. Its caller
`FUN_801F17F8` runs it only while the stage is not zero (`0x801F180C..0x801F181C`).

A Theeder cast in PCSX-Redux (spell `0x82` from `party_basic_attack_vs_gobu_gobu`,
`cast-sequence.py --watch 0x8007BC20`) shows every change of the word with that drive: the seeks
ahead (`0x8003EB78` then `0x8004DBA8`, vsyncs `278` and `428`), the module's seek in arm 1
(`0x801F6C5C`, `433`), the voice (`0x8003D65C`, `553`), and the stop at its end (`0x8003EE2C`,
`1386`). That is `833` vsyncs for a clip whose `dur` is `807`, with no store between. Mednafen
shows how the loader waits. Stepped frame by frame from `theeder_summon_mid_cast`
(`drive-timeline.py`), the word becomes `2` at `+229`, and the cast reaches `0x51` at `+1001`
while the voice still sounds. The loading stage of the next turn stays at `1` from there until the
word is cleared at `+1060`, `831` vsyncs after it was set, and only then advances (`2` a vsync
later, up to `6`). In both emulators the word stays set about `25` vsyncs longer than the clip's
`dur`. Only one clip was measured, so it is not known whether this is a constant start time or
grows with the length; the port uses `dur`. Grade `disassembly` + `capture`. Port:
`AudioState::battle_xa_busy_frames` (the word, `dur` vsyncs), and the wait of the loader in
`World::tick_sideband_token`.


<a id="how-long-does-a-summons-seek-hold-its-voice"></a>

### Voice delay from a summon's seek

*Status:* resolved (on mednafen; the order by disassembly) - grade `disassembly` + `capture`

**Answer.** Two disc seeks come before the first voice of a summon, in an order that the code
fixes. First, `FUN_8004DA00` moves the drive to the caster's file as soon as the loading stage
`ctx[+0x276]` is zero. Then the module waits for that stage, seeks to its own clip file with
`FUN_8003EAE4` (`FUN_8005C160(2, ...)`, the `CdlSetloc`, then `FUN_8005C034(0x15, ...)`,
`CdlSeekL`, `0x8003EB50..0x8003EB6C`), and waits for it in a later arm with `FUN_8003F2B8(1)`,
which compares `CdSync(1)` with `CdlComplete` (`jal 0x8005BE8C` at `0x8003F2FC`). There is no
constant in this code, so the delay is the time the drive needs for the seek.

Stepped frame by frame in mednafen (`scripts/mednafen/drive-timeline.py`), every seek of the five
summon states fits one rule: `0.3` s, plus a share of one second for the distance (one second
across the whole disc), plus two vsyncs for the logical seek. The port uses it ([the seek before a
summon's voice](../../subsystems/audio/pcm-drive.md#the-drive-holds-a-summons-voice),
`battle_cd_drive`). With it the voices of Theeder, Swordie, Gizam, Nighto and Orb in the cast
channel are within `3` vsyncs of mednafen's, and their arms within `2` ([both clocks, arm by
arm](../../subsystems/audio/pcm-drive-late.md#where-a-voices-lateness-sits)). An earlier
difference of `6.5` to `7.8` vsyncs came from the recording, which started with the picture of the
state, displayed two passes before its memory. From the start of the cast the timing equals
retail's: in a PCSX-Redux film of Theeder from `theeder_pre_cast_vs_gobu_gobu`, `0x32`, `0x33` and
`0x34` take `16`, `34` and `60` vsyncs in retail and in the port, with the stage at zero at `+106`, arm 1 at
`+110`, arm 3 at `+230` and the voice at `+231`.

PCSX-Redux does not model the drive in this respect. Its `CdlSeekL` / `CdlSeekP`
(`src/core/cdrom.cc`) finish after `0x800` CPU cycles if the previous seek has finished, and
otherwise after the time for reading four sectors. The distance has no effect. The module therefore
waits `4` vsyncs, where mednafen's rule gives `22` (Nova, Freed) to `30` (Orb); mednafen's time
grows with the distance (`CalcSeekTime`). For Theeder, arm 1 waits `1` vsync in one and `32` in
the other. The port keeps mednafen's rule, the only model of a drive it has. No console has been
timed. Only the seek time of a real console could change the rule; the emulators are no evidence
for it, as with [the start of a clip](#threads).

<a id="does-the-scores-calc-run-once-a-vsync-across-a-summon"></a>

### Score calc rate during a summon

*Status:* resolved - grade `capture` (mednafen, frame by frame) + `disassembly` (the lock)

The sequencer's routine `SsSeqCalc` (`FUN_80062F98`) runs once a vsync, except when a vblank comes
while a sound cue is being started. Then that call is lost. It starts by testing the lock
`0x801CD2B4`. If the lock is set, it returns at once (`beq v0,v1,0x800631D8` at `0x80062FCC`).
That vsync then processes neither the waiting notes (`FUN_80065BAC`) nor any event of the music,
and no later call makes up for it. `FUN_80065034`, which starts a cue and is called from the main
loop, holds the lock from `0x800650A4` to `0x80065288` / `0x80065388`.

This was seen by stepping `theeder_summon_mid_cast` frame by frame
(`scripts/mednafen/drive-timeline.py`). Its `silent_index` column is the index `_DAT_801CE204`,
which advances by one in each call. Over `1079` vsyncs it advances once a vsync except at `+913`
and `+919`. In those vsyncs the cues `0x18` and `0x27A` are played (arm `14` of the cast, step
`3`). The other seven cues of the run cause no loss. Whether a cue costs the music a call
therefore depends on when it starts relative to the vblank, which depends on the CPU time of the
frame. After a lost call, every later event of the music, and the notes prepared in the vsync
before, come one vsync late.

The emulators disagree on which cues are affected. In PCSX-Redux (`cast-sequence.py --calc-clock`
from `theeder_pre_cast_vs_gobu_gobu`, which records the lock and the index at each call and the
moments at which a cue takes and releases the lock) all `1451` calls during a Theeder cast find
the lock clear and advance the index. The `22` cues hold the lock for `1628` to `5421` cycles, and
the closest releases it `41606` cycles before a vblank. The lock works the same way in both; how
often a call is lost depends on the CPU time that each emulator gives a frame.

The lower music volume during a summon does not change when notes start.
`seq-differential --duck START:FROM:TO` runs `SsSeqSetVol` (`FUN_80064890`, which changes the
volume of sounding notes through `FUN_80067E9C`) in every vsync in which the level changes, as
`FUN_8002657C` does, against the port's `Sequencer::set_master_vol`. Over track `2013`, with the
level falling to `0`, `60` and `90`, every note starts in the same vsync on both sides.

<a id="what-keyed-theeders-held-notes-apart"></a>

### Theeder's held notes

*Status:* resolved (one lost calc) - grade `capture` (the state's SPU against the replay's) + `disassembly` (the lock)

`theeder_summon_mid_cast` has nine sounding voices of the music. If track `2013` is played from
its beginning to the position of the state's sequencer, it has the same nine. Seven of them are
`771` to `777` samples ahead of the state's, which is the general lead of the port's output. The
two others are the low notes of the pad (tone `0x8008`, pitches `0x272` and `0x1A2`), started
together `813` vsyncs before the state, and they differ from that lead by a vsync. The seven all
started in the last `97` vsyncs.

One call of `SsSeqCalc` lost between the two times explains this. The clock of the music stops for
a vsync while the voices that already sound continue, and every later note comes a vsync late. If
the port loses one call anywhere from `810` to `99` vsyncs before the state
(`legaia-engine pcm-retail --pass 0 --verbose --lost-calc N`), all nine voices are `771` to `781`
samples ahead. If the call is lost before the two low notes, those two still differ. If it is lost
at `95`, two of the later seven differ instead. With the lost call, the median correlation of the
plain music with the recording rises from `0.455` to `0.621`. The rest is the lower volume during
the summon and the sounds of the cast, which that output does not contain.

Such a loss happens when a [vblank comes while a cue is being
started](#does-the-scores-calc-run-once-a-vsync-across-a-summon). Which cue of the last `13`
seconds of the fight caused it depends on the CPU time of an emulated frame, which no state
records. The cast channel starts with the held voices at their positions in the state, so its row
does not need this ([the held
notes](../../subsystems/audio/pcm-cast.md#the-cast-channel-seats-the-scores-held-notes)).

An earlier explanation derived the age of each note from the position of its voice in the sample.
The pad loops every `666` blocks, so an age found in this way is only known up to a whole number
of loops
([falsified](../re-do-not-re-walk/audio.md#one-note-of-theeders-score-was-not-keyed-late-on-its-own)).

<a id="where-in-its-vsync-does-the-scores-calc-run"></a>

### Score calc position within the vsync

*Status:* resolved (the two points and what decides between them; which vsyncs are affected cannot
be predicted) - grade `disassembly` (the chain) + `capture` (PCSX-Redux cycle stamps, mednafen
recordings)

`SsSeqCalc` runs at one of two points in a vsync. It is chained to interrupt `0` behind the vsync
handler of libetc (`FUN_80062D98`: `FUN_80060550`, then the word `0x8007A910`), and libetc's
`FUN_8005FFFC` handles waiting interrupts in a loop. Normally a vblank enters through the
exception vector and reaches the chain after `16.6`k cycles in PCSX-Redux, behind the BIOS's own
handlers. If the vblank comes while the loop is already handling a CD interrupt, the chain runs
within `1.6`k cycles.

The second case happens only while a CD-XA clip plays, in about half of its vsyncs during a
Theeder cast. In mednafen it starts the notes of that vsync about `31` samples early. This
explains the nine early calls in the `cast` row of `zora_glare_petrify_pre`, which are not a shift
by a whole vsync ([the sequencer's point in the
vblank](../../subsystems/audio/pcm-cast-core.md#the-calcs-place-in-the-vblank)). Which vsyncs are
early depends on whether the vblank comes during the handling of a CD interrupt. Stepping mednafen
states frame by frame shows this for every early call in the casts of Glare and Theeder and for
none of the normal ones. The timing of the CD interrupts relative to the vblank is independent
from one vsync to the next (in about `.28` of the vsyncs with a voice the two meet). Even
mednafen's own saved random generator with a fitted handling time misses the next interrupt by a
median of `2`k cycles, so neither the port nor its comparison can say which vsyncs are affected.

### A slot-8 monster bank that runs into the reverb work area

*Status:* resolved - grade `capture` (sound RAM of three states) + `disassembly` (the slot bases); the sound itself is not recorded

**Answer.** Retail has one sound RAM of 512 KiB. A `monster.snd` bank in VAB slot `8` starts at
`0x6C810` (`FUN_800265E8`), and the work area of the reverb starts `0xC810` bytes later, at
`0x79020` (`mBASE` `0xF204`). Sixteen banks have more sample bytes than that: monster ids
`0x49..=0x4C`, `0x86..=0x88`, `0x8B`, `0xA3`, `0xA5`, `0xA6`, `0xAA..=0xAC`, `0xB4` and `0xB5`, by
`736` to `7968` bytes. Slot `8` contains the bank of the largest id in a formation with different
monsters. In such a fight the last bytes of the bank are stored in the work area, and the reverb
overwrites them. A voice that plays the last sample of the bank reads the work area from `0x79020`
on, and the block that marks its end is gone.

**Evidence.** Monster `0x86` is the larger id in three states of the library
(`battle_retockin_evil_shadow_fatal_decision_mid_cast`, `battle_retona_viguro_lv2_strike`,
`retona_viguro_v2_pre_thunder_break`). Its fourth sample starts at `0x750B0`. It equals the disc
for `0x3F70` of its `0x4250` bytes, up to `0x79020`, and has other bytes after that, different in
each state.

**Port.** The port places the bank behind the BGM, so it reproduces the overlap and not the
address. `Spu::overrun_into_work_area` stores the bytes that go too far into the reverb's work
buffer and marks the bank (`spu::ram::TailAlias`). A voice that plays from it reads the work area
once it passes the boundary, and the reverb's stores appear there in every step. The [cue
differential](../../subsystems/audio/differentials.md#battles) ends the comparison of a sample
where it enters the work area on both sides, and row `0x236` is equal in the three states. There
is no Mednafen state of such a fight, so the sound of the voice there has not been compared with a
recording. After the end of the area the port's read wraps inside the area, where the address on
the hardware wraps to the bottom of RAM.

### A slot-7 monster bank under a slot-8 bank

*Status:* resolved - grade `capture` (sound RAM of a forced formation) + `disassembly` (the slot bases and the load order)

**Answer.** Slot `8`'s bank is stored over the end of slot `7`'s. Slot `7` starts at `0x65010` and
slot `8` at `0x6C810`, `0x7800` bytes later (`FUN_800265E8`), and the battle loader reads slot
`7`'s bank first (`FUN_800520F0`, states `0` and `2`). Twenty-nine `monster.snd` banks have more
sample bytes than `0x7800`. Samples of the monster with the smaller id after that point play the
bytes of the other bank.

**Evidence.** `battle_town01_long_monster_bank_under_slot8_forced` is a fight against monsters
`0x4A` and `0x50`, made by rewriting the formation row before the battle was loaded. Bank `0x4A`
has `0xCAF0` bytes. The sound RAM of the state equals it for exactly `0x7800`. From `0x6C810` on
it contains the whole of bank `0x50`, so the third sample of slot `7` loses its second half, and
the fourth is lost completely.

**Where it happens.** In no fight on the disc. Of the `746` formation rows with a monster, `407`
have different ids, and in none of them is the smaller id one of the twenty-nine. (Monster `0x86`
is one of them, but it always has the larger id.) A randomized or modded formation can cause it.

**A victory voice.** At the end of a battle the voice for the victory pose is loaded into slot
`7`, after both banks. Four of these voice banks have more than `0x7800` bytes. Here the voice is
complete and the first samples of slot `8` are lost, but all monsters are already defeated.

**Port.** The two banks are at the same distance in the port's sound RAM and are uploaded in
retail's order (`BgmTail::place_monsters`, `World::battle_monster_sound_banks`), so the later one
has the shared bytes in both players. The [cue
differential](../../subsystems/audio/differentials.md#battles) finds `140` of `140` cues equal in
the forced state, and `137` if the banks are placed apart.
`engine-session/tests/monster_bank_overlap_disc.rs` tests both orders.

### Freed's reaction cues

**Question.** Retail starts the two groups of reaction cues in Freed's cast (`0x8A`, voices
`20..23`) at vsyncs `1279` and `1353` of `freed_summon_mid_cast`. The engine, with its own frame
lengths, starts them at `1278` and `1351`. Is a rule for cues missing?

**Answer: no, the frames of retail take longer** (`capture`). If the engine's replay uses the
frame steps of the recording, stepped frame by frame in mednafen
(`drive-timeline.py --vsync-steps-out`), both groups start at `1279` and `1353`. One frame of the
recording took `21` vsyncs more than its step because of the module's own CD read. The engine's
model of the drive already includes that read, so the steps leave this out. If it is counted
twice, the groups start at `1284` and `1358`, and if all such delays are left out, at `1274` and
`1348`.

With those steps the row scores `cast_steps` `0.994` and `cast_core_steps` `1.000`, and its level
is `+0.06` dB off, against `+0.11` with the engine's own frame lengths. The remaining difference
belongs to the [derived frame cost](../../subsystems/engine/derived-frame-cost.md) and not to the
cue list.
