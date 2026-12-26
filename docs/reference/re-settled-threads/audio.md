# Settled threads: Audio

One area of the [settled reverse-engineering threads](../re-settled-threads.md) register.
The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../re-settled-threads.md#the-evidence-column).

This area covers how the game makes sound: the BGM sequencer and its track-swap
protocol, which sound bank (VAB) a sound-effect cue plays from, the SPU pitch and
reverb rules, the XA voice / movie audio streams, and the `bse.dat` battle cue bank.
They matter when porting or debugging audio, because a wrong bank, pitch or
routing still plays a sound and no error appears.
The owning pages are [`audio.md`](../../subsystems/audio.md),
[`sfx-table.md`](../../formats/sfx-table.md) and [`seq.md`](../../formats/seq.md).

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
| Does the score play under the `town0d` and `jouine` movies? | resolved (yes) | `capture` | Both scenes' own records run to the movie on pad input. Voices sound on `142` of `142` samples under `town0d`'s `fmv_id 6` and `148` of `149` under `jouine`'s `fmv_id 8`, with the freshly committed tracks `2034` and `2069`. The release `jouine` arms right after committing `2040` is cancelled by the attach: the track sounds on for `4,000` vsyncs ([music under a movie](../../subsystems/audio/bgm-control.md#music-under-a-movie)). |
| Why does track `2016` score worse under Rim Elm's river? | resolved (the river's volume writes delay the score's key-ons) | `disassembly` + `capture` | The emitter re-volumes its voices each part tick through `FUN_800657D0`, which raises the voices' flags, and the flush calls `FUN_8006C048` for every flagged voice before its KON write, so on the field's every second flush the score keys about `2.5` samples later. Modelled, the five river states' `emitter` channel reads `0.997..0.998`, against `0.985..0.991`. [Emitter levels in the flush](../../subsystems/audio/pcm-residuals.md#an-emitters-level-rides-the-scores-flush). |
| Does a walk into East Voz Forest keep the overworld theme? | resolved (no walk: `map01` `P2[31]` is a cutscene the entry script spawns, and the engine keeps its music) | `capture` + `disassembly` | `map01`'s `P1[0]` spawns `P2[31]` (flat `0x34`) when flag `0x2C3` is up, which `vozz` `P1[7]` raises ahead of its own sub-op 6; no walk-on trigger names the record, and `P2[28]`..`P2[32]`, `map02` `P2[11]` and `map03` `P2[16]` are entry-spawned the same way. The retail chain from `vozz_genesis_tree_songi` keeps `2035` through both doors; `vozz_ozma_hatching_hover`'s `2000` came from its poke route. [Write-up](../../subsystems/audio/bgm-swap.md#the-overworlds-story-cutscenes-are-door-records-too). |
| Do the tree-revival rows and `son`'s ambient row show a wrong track after a card load or a cutscene return? | resolved (no: instrument seats and cutscene history) | `capture` + `disassembly` | The still corpus dropped the `Bgm 2035` its script gate replays for `vozz` `P2[17]`; routed at once, both `vozz` stills read retail's word. `map01`'s row is music a partition-1 beat kept and a cue pushed ahead of the resumed PC; `son`'s is PCSX-Redux's `ENVX`. Every other walkable state, the retail card boots included, sounds retail's track from the card-load seed. [Write-up](../../subsystems/audio/state-sweep.md). |
| Does a field script change the BGM word inside a swap's read? | resolved (**no** script record does) | `disassembly` | A walk of every scene MAN record finds no second sub-op `1` a frame or more behind a first inside the `66`-vsync read; the same-frame pairs are harmless. [Write-up](#no-script-changes-the-bgm-word-inside-a-swaps-read). |
| What clears the drive word `0x8007BC20` before a clip ends? | resolved (the stop `FUN_8003ED04`, which no battle path issues over a sounding clip) | `disassembly` + `capture` | Seeks and stream loads stop a clip, but in battle the selector, the module seeks and the side-band applier all keep off a sounding one. [Write-up](#what-clears-the-drive-word-before-a-clip-ends). |
| What raises a summon voice's CD volume past the cue level? | resolved | `disassembly` + `capture` | Any change of the audio level cell `_DAT_8007B910` under the clip: `FUN_8001698C` hands it to `FUN_8002614C` (`0x80016A1C..0x80016A34`), which opens on `SsSetSerialVol(0, 0x3FFF, 0x3FFF)` (`0x80026168..0x80026174`). Orb's duck is still ramping when its voice starts (`180` to `161` over its first `21` vsyncs, frame-stepped), and the recording plays the clip `0.74` dB over the cue gain. Port: `StreamResampler::raise_cd_volume_to_full` on every level step. |
| Why do Rage's landing cues key early on the recording's steps? | resolved (three retail frames overrun their step; a track timed off `VSync`'s return carries them) | `disassembly` + `capture` | `VSync(n)` waits on the step the frame before stored (`0x1F800392`, `0x800171B0`), so the first frame of a step-`4` run whose work passes three vsyncs runs one long. Cut on the count `VSync` stores as it returns (`0x800797D4`), the string's frames overrun at vsyncs `78`, `283` and `353`, ahead of the three earliest landings; spanned (`over=n`), `cast_steps` reads `0.9918` from `0.7466`. [Write-up](../../subsystems/audio/pcm-drive.md#a-frames-length-is-timed-off-vsyncs-return) |
| What renders a cast's cues for the real-PCM channels? | resolved | `capture` | The engine itself: the retail comparison corpus's seed of the battle state, re-run with its director pulled once a tick and recorded from the gate (`LEGAIA_DIAG_AUDIO_WAV`), mixed into the track render at a fitted sub-vsync offset: the [`cast` channel](../../subsystems/audio/pcm-cast.md#the-cast-channel). Its first run found Call Wave playing Big Wave's voice and folding as a hit on Zeto; `zeto_call_wave_mid_cast` reads `0.9992` at `+0.01` dB over the cast. |
| What does PROT 0944's voice follow? | resolved | `disassembly` | The roll arm `0` latches: `FUN_801DD6B4(0x38E, ..)` at `0x801F6AD8`, then `0x1AD` when the victim's HP is below it and `0x1AB` otherwise (`sltu` at `0x801F6B2C`), so Cort announces a kill. The hit lands on arm `3`. No retail recording of the cast has been scored. |
| Why does one `2064` key-on go out with ADSR2 `0`? | resolved | `disassembly` + retail interpreter | A layer the scan drops: `FUN_80066B00`'s failure tail stores `0` to record `24`'s `+0x2A` (`0x80066D74`), which is voice `0`'s shadow ADSR2 `0x801CE08A`, so a voice-0 key-on staged earlier in that calc keys with ADSR2 `0`. A write watch in the interpreter off `s2_rimelm_town01` sees `0x80065B50` store `5FC8` and `0x80066D74` store `0` in calc `12651` ([allocator](../../subsystems/audio/sequencer-voices.md#a-dropped-layer-zeroes-voice-0s-staged-adsr2)). |
| Why did the keying differential pick other voices? | resolved | `disassembly` + [differential](../../subsystems/audio/differentials.md#the-keying-differential) | The port's silent history started at index `0`, retail's at the state's `_DAT_801CE204`; the release test reads the fixed words `0..14`, so the phase decides fifteen or sixteen flushes before a silent voice is free ([phase](../../subsystems/audio/sequencer-voices.md#the-silent-historys-phase)). Seated, what `voice` rows remain are nearly all `2068`'s release tails. |
| Does a note-off look at the channel? | resolved | `disassembly` + [differential](../../subsystems/audio/differentials.md#the-keying-differential) | No. `FUN_8006688C` tests key, program, owner and VAB (`bne` at `0x80066904`, `0x8006691C`, `0x80066934`, `0x8006694C`), the program being the channel's as it stands (`lbu a2,0x37(a2)` in the caller at `0x80061BDC`), so a program change strands a held note and a sibling channel's note-off releases it. |
| When is a cast's voice heard? | resolved | `disassembly` + `capture` | On the arm of `ctx[+0x279]` that holds the head cue's `FUN_8004FCC8` call, past the module's seek and stream wait: the caller log has PROT 0904's call on arm `3`, `120` vsyncs into the phase byte's walk, not at the arming seam, and the port raises it there. Port: `module_head_cue_arm`, `World::raise_cast_voice_on_arm`. |
| How long does a CD-XA clip take to start after its trigger? | resolved (on mednafen) | `capture` | `62` or `88` ms with the head in the clip's file and `371` ms from another file, plus one sector per channel: [start of a clip](../../subsystems/audio/pcm-residuals.md#a-clips-start). No console has been timed. |
| Is the `zeto_call_wave_mid_cast` track level a mix-law gap? | resolved (no) | `capture` | The `+5.09` dB is the cast's own cues: per two-second window `+4` to `+14` dB over the recording's first six seconds, then within `0.11` dB to its end. |
| Why does Palma's parked flinch sound in the engine and not in retail? | resolved | `disassembly` + `capture` | Nothing holds retail's clip: `seats.csv` commits the row's clip `2` inside arm `0xF`, and arm `0xF`'s pass stores `8` into its cue cursor (`sb a1,0x1F6(v0)` at `0x801F8360`, `li a1,0x8` at `0x801F82D8`), one past the eight-slot track, so `FUN_800508DC` fires nothing for the rest of the clip. It is the only slot-B module with that store. Port: `World::apply_palma_writes`. |
| Why does a flee's walk sound no steps? | resolved | `disassembly` + `capture` | The flee staging zeroes the eight cue slots of every party slot's walk record, bank entry `1`, ahead of its `+0x1DA = 1`: `0x801E7D68..0x801E7D80` in the run band, `0x801F7600..0x801F7618` in PROT 0925. A write watch on `flute_spikefish_midcast` catches both stores at `0x801F7600` / `0x801F7618` on the flee's pass, and the walker `FUN_800508DC` then reads a zero track. The gate at `0x800478C0` reads `0x8007BD71 = 0xFF` and is open. |
| What is `0x8007B724`? | resolved | `disassembly` + `capture` | The last sustained cue the drainer keyed (`sw s0,0x40c(gp)` at `0x80016DC8`), `-1` after the teardown. The battle funnels drop a repeat against it ([the repeat rule](../../formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat)). `tunnelb_nova_pre_scythe_wind`: the caster's cue cursor steps twice, the ring takes `0x253` once. |
| When does a fight's music change? | resolved | `disassembly` + `capture` | The intro init keys the field track off for sound set `0`, three vsyncs after the mode-`8` store; the battle track attaches at the mode-`0x14` store, `139` vsyncs after it ([timeline](../../subsystems/audio/bgm-scene-entry.md#the-battle-music-timeline)). |
| Does the sequencer key notes on a coarser grid than retail? | resolved (no) | `capture` + `inference` | Under PCSX-Redux `FUN_80065BAC` holds its vsync phase within `0.2` of a sample on a field and a battle state; the KON write falls `8.7` to `20.8` samples after its entry, by the frame's work. The port against its own render with that spread at random reads the same residual as retail, so the `track` channel's `-12` to `-15` dB is CPU cost ([real retail PCM](../../subsystems/audio/pcm.md)). |
| Does a channel hold its pitch-bend wheel for later notes? | resolved (no) | `disassembly` + `capture` | `FUN_8006166C` reads the wheel byte (`lbu a3,0x0(a3)` at `0x800616DC`), hands it through `FUN_80067C1C` to the per-voice scan `FUN_80067A1C` and stores it nowhere: the only store after the read is the delta time at `0x800616FC`. So a key-on plays at its own pitch. `party_battle_gobu_gobu`'s track `2026` leaves channel 0 at wheel `0x0F` and retail's later notes read `0x80E`, the note's own; holding the wheel gave `0x4C2` and a `0.743` PCM correlation, `0.987` without ([sequencer port](../../subsystems/audio/port-sequencer.md)). |
| Does any XA stream on the NA disc use 8-bit ADPCM? | resolved (no; every channel is 4-bit at 37.8 kHz) | `capture` | `demux-disc-all` reports `bits_per_sample = 4` for all 316 channels across the 34 `*.XA` files. The 8-bit decode path is covered by synthetic tests only and is wired through the demux, CLI and cutscene consumers, which map each channel's reported width ([xa.md](../../formats/xa.md)). |
| Does a BGM track change close the side-band (3) or reward (11) VAB slot? | resolved (no) | `disassembly` | `FUN_800243F0` loads each track into slot 1 (`0x80024678` / `0x80024780`) and never calls the closer `FUN_8001FF58`. Slot 3 is closed by the battle mode init; slot 11 by the field init `FUN_801D6704` (`0x801D68A4..0x801D68B8` closes 7, 8 and 11 through delay-slot `a0`). Port `legaia_engine_audio::bgm_tail`, shared by both directors. |
| Does retail age SFX cues under the pause menu or a shop? | resolved (yes) | `disassembly` | Mode `0x17`'s per-frame handler `FUN_80025F74` calls the drainer `FUN_80016B6C` at `0x80025F9C`, gated only on `FUN_8001698C` and `FUN_80017978` returning 0. Both hosts now step the scheduler there. |
| Is a field track the script left running audible under a mid-game movie's XA, `town0d` and `jouine` included? | resolved (yes, where the script left it sounding) | `capture` + `disassembly` | The movie path makes no BGM-slot or `SsSeq*` call: the play loop's only sound calls toggle SPU CD input (`0x801CF2D4`, `0x801CF50C` and their pairs). Poked triggers keep a sounding voice in 81 / 83 of 84 samples (`town01`, `chitei2`); a stopped score stays silent. `town0d` `P2[31]` and `jouine` `P2[16]` are uncaptured but end on a sub-op `0xA` commit attaching a fresh track (`2034`, `2069`) before `fmv_id 6` / `8`, the `town01` shape; sub-op `5` fades and stops the slot's occupant, in a `9 · 5 · 0xA` window the outgoing track ([movies](../../subsystems/audio/bgm-control.md#movies-and-the-score)). |
| What does BGM sub-op 7 do, and sub-op 5? | resolved (7 stores the next scene's entry level ramp; 5 is a timed release) | `disassembly` | Sub-op 7 only stores `_DAT_8007B880` (-1 = none), which the field per-scene initializer reads at `0x801D6B48` for its entry level ramp. Sub-op 5 is `FUN_800267A8(0, n)`: it arms the auto-release cells `gp+0x808..+0x81C` (target 0, duration `n`) and ramps the slot's sequence through `FUN_80062004`. Whether the result is heard as a fade or a cut is not captured. |
| What does a movie do to the BGM? | resolved (nothing; only the title attract acts) | `disassembly` | None of the movie entry `FUN_80025FB4`, the dispatch `FUN_801CEA3C`, the play loop `FUN_801CF098` or the mode-change pass `FUN_80016230` makes a BGM-slot or `SsSeq*` call, and the sequencer is clocked by the root-counter callback (the one reference to `FUN_80062F98` is the data word at `0x8007A910`), so a movie inherits the score the script left. The title attract releases the slot (`0x801DDD7C` / `0x801DDD84` in PROT 0899), and CARD INIT `FUN_8002574C` restreams the title theme and re-attaches it from its first beat (`0x80025948`). Whether the inherited score is audible under the XA is open. |
| What do BGM sub-ops 2, 3 and 4 do to the sequence? | resolved (stop+rewind, key-off pause, replay from the top) | `disassembly` | Sub-op 2 is `FUN_800266E0` -> `FUN_80064370` -> `FUN_800641EC`: notes killed, cursor reset to `+0x4`, flag `0x4`. Sub-op 3 is `FUN_80026740` -> `FUN_8006282C` -> `FUN_8006275C`: flag `0x2` raised, cursor kept, notes keyed off by the next tick. Sub-op 4 is `FUN_80026478` -> `FUN_80062880(id,1,1)` -> `FUN_800628F0`, which resets the cursor to `+0x4` for every mode (`0x80062934..0x80062948`) before playing. So no script word resumes a track mid-phrase; the `FUN_800628F0` mode-0 pause is real but no BGM script word reaches it. |
| What does a scene-local BGM id (below 2000) load? | resolved (global slot 2, never a scene bank) | `disassembly` + `capture` | `FUN_800243F0` stores `*(0x80084540) + 6 + id` only as its change-test index (`0x80024458`); the load arm replaces the index it loads with `*(0x8007BC64) + 2` (`0x800245A4..0x800245BC`) and parks the id in `gp+0x728`, read only by the `WARNING BGM NO %d` print. `0x8007BC64` is `990` in 12 of 12 states, so it loads extraction 990 - the track id `2002` plays. Retail stages no scene bank. Engine `SCENE_LOCAL_BGM_FALLBACK_ID` ([audio.md](../../subsystems/audio/bgm-dispatch.md#a-scene-local-id-loads-a-fallback-track-not-a-scene-bank)). |
| Where does the credits bank land in SPU RAM? | resolved (VAB 10 at slot 0's base, over the SFX banks) | `disassembly` | `FUN_800265E8` seeds `0x800917B0[10] = 0x1010`, the same base as slot 0 (`sw v1,0x28(v0)` at `0x80026668`), and `FUN_8002630C` with `a3 = 0` opens there; the bodies span `0x1010..0x641C0`, over slots 0 to 3 and short of slot 4 / 7 at `0x65010`. The latch `0x8007B9B8` is cleared only by the debug overlay, so retail never re-stages the SFX banks in a session. Pin `credits_bank_spu_layout_disc` ([audio.md](../../subsystems/audio/bgm-music-01.md#where-the-credits-bank-lands-in-spu-ram)). |
| How does a Muscle Dome round enter battle mode? | resolved (the arena stores mode word `0x14`) | `disassembly` | PROT 0977 stores `0x14` into `0x8007B83C` at `0x801D15B8` (`sh v0,-0x47c4(v1)`), so a round takes `FUN_8001DCF8`'s mode-`0x14` arm like any battle. A round's slot residency itself is not captured (open row in [`open-rev-eng-threads.md`](../open-rev-eng-threads.md)). |
| When does battle mode init close the field bank? | resolved (only when the mode word reads `0x14`) | `disassembly` + `capture` | `FUN_8001DCF8`'s close-slots-6-and-3 and latch-clear arm is gated `lh 0x8007B83C` / `bne 0x14` at `0x8001DF74..0x8001DF80`. A battle transition reaches it; a minigame overlay's call with the mode word `0x18` skips it, so after the Baka Fighter's warp slots 2 and 6 are both enabled over one region - slot 6's header PROT 0876's, the samples PROT 0869's ([`audio/sfx.md`](../../subsystems/audio/sfx.md#retail-capture-of-the-slot-2--slot-6-residency)). |
| Which field scripts push SFX cues, and how are the ids keyed? | resolved (op `0x36` sub `0` / `4` and motion op `0x09`, ids straight from the bytecode) | `disassembly` | `jal 0x80035B50` at `0x801E0348` and `jal 0x80035BAC` at `0x801E03D8` (PROT 0897), `a0 = (s16)word1`; motion op `0x09` at `0x80039178`. Ids below `0x200` key the static table, the rest the scene prescript's record 0; across every scene MAN only `balden2`'s `0x20B` falls one row past its bank ([`sfx-table.md`](../../formats/sfx-table.md#the-fields-producers-op-0x36-and-the-motion-vms-op-0x09)). |
| Which bank does an op-`0x36` sub-`1` request stream? | resolved (a `vab_01` bank, by four overwriting arms) | `disassembly` + `capture` | `FUN_800243F0` at `0x800248B4..0x8002494C`: `< 2000` -> `vab_01 + 2`, `2000..=2999` -> `+ id - 2000` in slot 3, `>= 3000` -> `+ id - 3000` in slot 6, `0x1000` parks. `*(0x8007BBE4)` reads `1072` in the catalogued states ([`sfx-table.md`](../../formats/sfx-table.md#the-side-band-bank-a-field-script-selects)). |
| Who writes the frame-step floor `DAT_8007B9D8`? | resolved (each mode's init, and the scene through move-VM ext `0x2F`) | `disassembly` + `capture` | Field init writes `2` (`0x801D6990`); jump-table slot `0x2F` of `0x801CE868` stores the halfword operand (`0x801D45E4`), and five scene prescripts carry it - `opdeene`'s record 16 opens with operand `3`, which the cold-boot capture holds. Name entry `FUN_801F03F0` holds `1` while open ([`actor-vm.md`](../../subsystems/actor-vm.md)). |
| How do the field bank and the class-2 bank share SPU memory? | resolved (one region, refilled per mode, behind a latch) | `disassembly` | Slots 2 and 6 share a base. The field init loads PROT 0876 into slot 6 only while `0x8007BAFC` is clear and closes 2 / 7 / 8 / 11; battle init closes 6 and 3 and clears it (`0x8001DFC0`), as do the minigame warp (`0x800259A4`, `gp+0x7E4`) and op `0x36` sub `3` ([`sfx-table.md`](../../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6)). |
| What does a cue whose bank is closed play? | resolved (nothing) | `disassembly` | The drainer `FUN_80016B6C` skips a cue whose mixer record's `+0xB` byte is zero (`lb v0,0xb(v1)` / `beqz` at `0x80016CE4..0x80016CEC`), and the VAB close `FUN_8001FF58` zeroes that byte in the delay slot of its `jal 0x80068C80`. So a category-6 cue in battle is silent, and `FUN_80035BD0(0)` is a cancel in the field. |
| What is `FUN_80035B50`? | resolved (a round-robin ring of four, not a delay queue) | `disassembly` | It writes the cue and a zero timer into slot `gp+0x158`, latches that slot into `gp+0x15A` and advances the cursor modulo four with no free-slot search (cue `sh` `0x80035B6C`, latch `0x80035B80`, timer `sw zero` `0x80035B9C`, wrap on `bne a1,4` `0x80035B98`); `FUN_80035BAC` sets the latched slot's countdown (`0x80035BCC`) and `FUN_80035BD0` overwrites its cue and zeroes its timer (`0x80035BE4`, `0x80035BFC`). A fifth pending cue replaces one ([`sfx-table.md`](../../formats/sfx-table.md)). |
| Why does the port sustain more sounding voices than retail on the same track? | resolved (two instrument defects, no engine change owed) | `capture` | The pairing was never aligned: frame 0 of an engine trace is tick 0 of a track while a capture sits wherever play parked it, and the `s3_rimelm_freeroam` window aligns at engine frame `3111` of `3601`. Aligned, the sides carry the same ten packed ADSR words, the same per-tone key-on count on nine of ten tones, and `71` engine key-ons against `67` retail. The rest is the envelope channel, which a per-vsync save-state capture cannot measure at all (PCSX-Redux steps ADSR on an audio thread). The surviving comparand is the key-on **rate**. See [aligning windows](../../subsystems/audio/trace-oracle.md#align-the-windows-before-comparing-them). |
| Which voice clip does a Seru cast play? | resolved (the **module** names it, not the caster) | `disassembly` | Each slot-B cast image hardcodes a literal cue id near its head - 62 of the 64, with PROT 0936 and 0937 forming theirs at run time - so the mapping is per module. Resolved through the cue dispatcher the ids land on fifteen streamed-audio files: `XA7`, `XA9..15`, `XA18..20`, `XA22`, `XA23`, `XA25` and `XA34` (e.g. PROT 0903: `li a0,0x134` at `0x801F6E3C`, `jal 0x8004FCC8` at `0x801F6E50`). Three literal ids at four non-head sites sit **below** the `0x100` streamed threshold and are ordinary ring cues: `0x22` at `0x801F88FC` / `0x801F894C` and `0x21` at `0x801F8B54` in 0957, `0x56` at `0x801F87BC` in 0958. |
| What bounds the cue dispatcher's streamed-voice leg? | resolved (two decline gates, and **nothing** bounds the table index) | `disassembly` | `FUN_8004FCC8` tests `sltiu v0,s0,0x100` at `0x8004FCD4` and nothing else: above the threshold it declines on the context byte `*(gp+0xA0C)+0x276` being non-zero and on the stream poll `FUN_8003DE7C(1)` returning non-zero (a data read in flight), then indexes `DAT_800788B8` at `id - 0x100` with no upper bound (`lhu` at `0x8004FD44`). The clip slot is `(id - 0x100) >> 3` with slots 1 / 3 / 5 remapped to `0x1A` / `0x1B` / `0x1C`. Measured off the executable the table is `0x110` entries with live rows as high as `0x10F` and several interior zero runs (`0x37..0x40`, `0x78..0x88`, `0xE8..0x10A`); a reader that stops at `0x40` drops every cast cue. |
| Which tracks do the in-world minigames start? | resolved (through the **piecewise** extraction map) | `disassembly` | The loaders name PROT entries `1043` / `1048` / `1054` - raw TOC `0x415` / `0x41A` / `0x420` into `jal 0x8001FC00` (Baka Fighter `li a0,0x415` at `0x801CF2EC`; dance `0x801CFB24` / `0x801CFB14`) - which the `music_01` bank's piecewise map sends to global BGM ids `2055` / `2060` / `2066`. Subtracting a single `990 + slot` base gives `2053` / `2058` / `2064` - three tracks off, and the gap at `1056`/`1057` is why one base cannot work. See [`music-tracks.md`](../music-tracks.md). |
| What does the sequencer's pause do to sounding notes? | resolved (it is a **key-off**, not a freeze) | `disassembly` | `FUN_800628F0` mode `0` falls through both compares (`bne a2,v0(=1)` at `0x80062988`, `bne a2,zero` at `0x800629D8`) to `ori v0,v0,0x2` / `sw v0,0x98(v1)`, raising slot flag `0x2`. The per-tick `FUN_80062F98` tests `andi v0,v0,0x2` and calls `FUN_800638D8`, which calls `FUN_800684CC` to release every sounding voice whose owner halfword matches the `(sequence, channel)` key, stores `0` at the channel's `+0x14`, and clears the flag with `li v1,-0x3` / `and`. The play cursor is untouched, so resume continues where it stopped - the notes do not. |
| What drives the CD / XA transport? | resolved | `disassembly` | `FUN_8003D764` is an 11-state machine over the transport word at `0x800111C4`. The port models it as `xa_transport`, tagged `REF:` rather than `PORT:` - the states are the shape the engine's own streaming follows, not a routine a host calls. |
| SPU reverb live routing (C7-REVERB) | resolved (wired; Studio C, global) | `capture` | [details ↓](#spu-reverb-live-routing-c7-reverb) |
| XA channel map / STR demux SM | resolved (static decompile of PROT 0970 + SCUS) | `disassembly` | [details ↓](#xa-channel-map--str-demux-sm) |
| `FUN_80018DB0` is a rumble cadence, not an audio one | resolved (libpad, not SsAPI; no cue to pin) | `disassembly` | [details ↓](#fun_80018db0-is-a-rumble-cadence-not-an-audio-one) |
| Key-on pitch: what does retail put in the voice pitch register? | resolved (unity on centre; the port was an octave low) | `disassembly` | [details ↓](#key-on-pitch-unity-on-centre) |
| SFX cue bank routing - the category byte selects the VAB slot | resolved (mechanism + the two pinned banks; ported) | `capture` | [details ↓](#sfx-cue-bank-routing---the-category-byte-selects-the-vab-slot) |
| Which PROT entries fill SFX VAB slots 1 / 3 / 6 / 11 | resolved (slot 6 = 0876, slot 11 = 0889; 1 / 3 are variable banks) | `disassembly` | [details ↓](#which-prot-entries-fill-sfx-vab-slots-1--3--6--11) |
| The `FUN_8006EF18` trio is a BIOS kernel-patch sequence, not an SPU init | resolved-negative | `disassembly` | [details ↓](#the-fun_8006ef18-trio-is-a-bios-kernel-patch-sequence-not-an-spu-init) |
| `_DAT_8007B910` is the live audio level, not screen brightness | resolved (both hosts' labels corrected) | `disassembly` | [details ↓](#_dat_8007b910-is-the-live-audio-level-not-screen-brightness) |
| XA clip-table writer + `(clip_id, chan)` cue census | resolved (writer pinned statically; census in `audio.md`) | `disassembly` | [details ↓](#xa-clip-table-writer--clip_id-chan-cue-census) |
| Hyper Arts fanfare selector - what audio fires when a Hyper executes | resolved (per-(char, art) coin flip over a fixed channel pair of the even-slot fanfare bank) | `disassembly` | [details ↓](#hyper-arts-fanfare-selector) |
| Op-`0x35` sub-op `0xA` - what the "unhalt-pause toggle" waits on | resolved (it is the track-swap commit; both globals pinned; ported) | `disassembly` | [details ↓](#op-0x35-sub-op-0xa-is-the-track-swap-commit) |
| What do `bse.dat`'s record columns mean? | resolved (the static SFX-table columns; `+4` is a `u8` category) | `disassembly` | [details ↓](#bsedat-record-columns-and-the-gp0x678-consumers) |
| Who consumes the `bse.dat` record-table pointer `gp+0x678` (`0x8007B990`)? | resolved (cue router `FUN_8004FE5C` + the overlay-0971 sound test, via `lui`+`lw` the word scan cannot see) | `disassembly` | [details ↓](#bsedat-record-columns-and-the-gp0x678-consumers) |
| When does `bse.dat` load? | resolved (battle-scene setup, not boot) | `disassembly` | `FUN_8001FA88`'s only caller on the disc is `0x80051A3C` in battle init `FUN_800513F0`, reached from the battle tick `FUN_80046A20` at `0x80046F74` under `ctx[+0x11] == 0`. |
| `bse.dat` 888 vs its 1195 sibling | resolved (one format, two occupants of the `>= 0x200` bank role) | `disassembly` | 888 is the battle occupant; a scene prescript's record 0 fills the same slot in the field (`FUN_8001F7C0` at `0x8001F864` repoints it). 1195 is such a prescript and the detector should keep matching it. |
| Is there a second `bse.dat` record family past the table (0888 `0x94C`, 1062 `0x51AD`)? | resolved (no - a neighbouring file's PsyQ `VagAtr` tone rows left in the sector) | `capture` | [details ↓](#no-second-bse-dat-record-family) |
| What is `_DAT_8007BA9C`? | resolved (the BGM-swap **force-reload** latch) | `disassembly` | Read at `0x8002457C` and XOR-paired with `_DAT_8007BAB8`; when the two disagree the next track request re-reads its bank instead of reusing the resident one. It is the barrier op-`0x35` sub-op `9` waits on before it makes sub-op 1's own `_DAT_8007BAC8` store. |
| What is `FUN_80065034`? | resolved (`SsUtKeyOnV`) | `disassembly` | Its arguments are `(voice, vabid, prog, tone, note, fine, voll, volr)` - the **second** is the VAB id, which is what makes the cue's bank explicit rather than implied by the resident bank: `a1` and `a2` go to the program lookup `0x80068B98` as `(vabid, prog)` at `0x800650B4..0x800650C4`, `a0` is range-checked as a voice (`sltiu 0x18`, `0x800650AC`), and the four stack words `0x50..0x5C` load as note, fine, voll, volr (`0x8006503C..0x80065074`). The `CUE_LEVEL` name an overlay port gave the argument ("channel mixer level") describes no parameter of it. |
| How is a retail VAB carried in its DATA_FIELD stream? | resolved (**two** chunks, and the bodies are the second) | `capture` (disc census, `crates/vab/tests/corpus_chunk_carriage.rs`) | The 4-byte word in front of every `pBAV` is a chunk header whose payload is the bank's **header part** only - `0x20 + 0x800 + 0x200 * ps + 0x200` - which holds in all 424 retail banks. The VAG bodies are a separate chunk of the same stream, and that chunk's own header is the "+4 skew" the decoder had recorded as a property of the format. Six entries put the SEQ chunk **before** the body chunk, so a fixed `{0, 4}` probe cannot recover their origin; `psx_vab::vag_body_origin` walks the stream for it. |
| What is the resident `monster.snd` index? | resolved | `disassembly` | `[u32 reserved][u32 count][u32 start_sector[count + 1]]` at `0x801C8980`, staged by PROT 0895's `memcpy` of `0x400` bytes at `0x801CEF74`. The reader `FUN_8003E104` bounds its argument against the count word, streams sectors `[table[i], table[i + 1])` relative to raw TOC entry `0x37D`'s start LBA, and forks on the build-mode flag for the dev filename path. The trailing entry is the archive's own sector length rather than a bank, which is what makes the span arithmetic total. |
| A VAB's VAG-body origin - is the `+4` a format property? | resolved (two wrongs that cancel on all but six carriers) | `capture` (disc census; both wrongs are the port's own parse and upload) | The parse reports a body origin four bytes early and the upload re-slices by the same four, so the pair cancels on 212 of 218 carriers and the skew read as a property of the format. Six entries break the cancellation - `0886`, `1058`, `1059`, `1063`, `1064`, `1065` - because their SEQ chunk precedes the body chunk, so the four bytes uploaded as sample data are SEQ bytes; the legal-filter share on those rises from 0.53-0.84 to 1.00 once the origin is resolved off the stream. `psx_vab::vag_body_origin_at` + `parse_in_stream` answer it; [`vab.md`](../../formats/vab.md). |
| What is in PROT 1062? | resolved (a single-chunk DATA_FIELD stream carrying a SEQ) | `capture` (disc read) | One chunk, type byte `0x02`, payload `pQES`; past it the last sector holds only zero fill and leftover tone-row bytes. It is the shape that made the stream walker's coverage of that entry read as partial rather than the entry being unparsed. |
| Where does a scene's entry BGM come from? | resolved (the scene's own script, not the loader) | `disassembly` | The BGM request word `_DAT_8007BAC8` has four `sw` sites disc-wide and all four are in PROT 0897: `0x801E012C` (field-VM op `0x35` sub-1), `0x801E0254` (sub-9), `0x801EAD1C` (the dev menu's `BGM CALL` row) and `0x801D6844` - a conditional `sw $zero` inside the per-scene field initializer `FUN_801D6704`. So the loader **clears** the id and the script installs it, and a port expecting a scene load to select the track has nothing to read. The sweep has to be `gp`-relative: 14 hits across the disc, none of them visible to an absolute-address scan. |
| What is the dev menu's `BGM CALL` arm? | resolved (it plays a track; cycling is a different routine) | `disassembly` | The arm at `0x801EACBC..0x801EAD20` inside `FUN_801EA9B0` indexes the sound-test table at `0x801F2E94` by the cursor `_DAT_801F2E90` - a 10-byte stride of `[i16 global bgm id][8-byte ASCII label]`, 71 rows plus an `OFF` row whose id reads `-1` and which raises `_DAT_8007B438` instead. The row index is **not** the id: the rows carry `2000..=2043` then `2045..=2071`, so cursor and id part company above the missing `2044`. The input half - stepping the cursor - is `FUN_801E9F64`. [details](../../subsystems/world-map/debug-menu.md#fun_801ea9b0---dev-menu-row-action-dispatcher-1000-bytes) |
| What makes a captured SPU voice audible? | resolved (the envelope **level**, not the phase word) | `capture` | Mednafen's `ADSR.Phase` has no `Off` member: it runs `0` Attack through `3` Release, and a key-off parks a voice in Release forever, so a phase test reports every voice a state ever keyed as live. The audibility predicate is `ADSR.EnvLevel != 0` (the PCSX-Redux analogue is `ADSRInfoEx.EnvelopeVol`). Over the 98-state retail corpus, 1624 of 2352 voice slots sit at level zero, and reading the level gives a median of 7.5 audible voices per state - the same order as the engine's 4-8. Everything a phase-keyed comparison concluded about retail's voice counts was the predicate talking. |
| What is BGM id `0x1000`? | resolved (a **park sentinel**, shared by both streaming slots) | `disassembly` + `capture` | `4096` is outside the `2000..=2077` pool and the resolver never tries: at `0x8002454C` it compares `_DAT_8007BAC8` against `li v0, 0x1000` and falls into `0x80024560`, which copies the pending index `_DAT_8007BAB8` onto the loaded-index barrier `_DAT_8007BA9C`, so the equality test four instructions later skips the load. The block at `0x800244C0` applies the same test to the second slot (`_DAT_8007BABC` -> `_DAT_8007BAA0`). In the catalogued corpus only the ending states carry it. [`audio/bgm-dispatch.md`](../../subsystems/audio/bgm-dispatch.md#0x1000-is-a-park-sentinel-not-a-track) |
| Does a save state's *scene* decide which BGM it holds? | resolved (**no** - `0x8007BAC8` does) | `capture` + `disassembly` | Of six catalogued `town01` PCSX-Redux states only one holds `2000`; the rest hold `2016`, the id `town01`'s own prescript selects. The `2000` state walked into the town from the world map, and `0x8007BA9C` / `0x8007BC64` corroborate through the resolver's own `base + (id - 2000)`. Pairing a retail capture with an engine trace by scene rather than by this word compares two pieces of music. |
| What is retail's reverb depth and work area? | resolved (`vLOUT` = `vROUT` = `0x3264`, `mBASE` -> `0x79020`) | `capture` + `disassembly` | The depth pair is what `SsUtSetReverbDepth` (`FUN_80065440`) writes, once, from the sound init `FUN_8002689C`, and sits **outside** the 32-register preset block, so matching the Studio C coefficients says nothing about it; the work-area size `0x6FE0` is Studio C's own, a second confirmation of the preset. Per-voice `EON` reads `0x00FFFFFF` - all 24 voices - on every frame of a 90-frame per-vsync capture, where a `.mc` freeze shows only the 15-22 a given moment has keyed. The engine's placeholder `0x4000` is replaced by the measured value. |
| Is slots-per-note a difference between the port and retail? | resolved (**no** - it is a property of the arrangement) | `capture` | Sounding voices over distinct `(sample, pitch)` pairs reads retail `1.158` / port `1.002` on track `2000` and retail `1.002` / port `1.037`-`1.061` on track `2016` - the sign reverses with the track. A second retail capture taken in the same town on the same walk reports `1.002`, which also disposes of the "town SFX in the retail window" caveat. The sequencer's three note-drop paths fire **zero** times across the window. [`audio/trace-oracle.md`](../../subsystems/audio/trace-oracle.md#comparing-per-voice) |
| Does a Muscle Dome round load the class-2 bank? | resolved (yes - PROT 0869 into slot 2, as a field battle does) | `capture` | From the arena's hub into a round, `FUN_8001DCF8(0x0C)` (from `0x80055D64`) runs with the mode word at `0x14` and closes slots 6 and 3 (`0x8001DFB4` / `0x8001DFBC`); the battle loader (`ra 0x800523B4` / `0x8005241C`) stages raw `0x367` into slot 2, and the header at `0x8008D708` turns from PROT 0876's (`0x2C090`) into 0869's (`0x2FB00`). The run starts from the one library state whose resident SCUS carries only the starting-bag seed patch ([`audio/sfx.md`](../../subsystems/audio/sfx.md#retail-capture-of-the-slot-2--slot-6-residency)). |
| What do `FUN_8001E54C`'s chunk types install? | resolved (bank and score, no LZS) | `disassembly` + disc scan | Jump table `0x80010600`: `0` releases the SEQ slot and copies the header; `1` and `3` are the VAB open and body transfer (`FUN_8002630C`, `3` budget-split); `2` detaches and closes the SEQ player, copies the payload into the slot's staging buffer and opens it through `FUN_80026410` (`SsSeqOpen`); `0xC` opens the fixed record `0x800705AC`. All 90 disc entries with a `pQES` score past offset 0 carry it as a type-2 chunk, and no stream carries `0xC` ([`audio/loading.md`](../../subsystems/audio/loading.md#vab-slots---one-installer-twelve-records)). |
| Is every `music_01` slot a `[VAB][SEQ]` pair? | resolved (75 of 81) | `capture` (disc-gated walk) | The installer walk splits 75 of the 81 slots into a bank and a score; slot 72 is a score with no bank, 76..79 are one-sector fills and 80 is a bank with no score, and the old magic hunt agrees on all 81 (`engine-scene-host/tests/seq_chunk_walk_disc.rs`, [`audio/bgm-music-01.md`](../../subsystems/audio/bgm-music-01.md)). |
| What does field-VM op `0x35` sub-5's expiry do? | resolved (a scheduled field-BGM pause) | `disassembly` | The expiry arm of `FUN_800267FC` (`0x80026828..0x8002686C`) is `FUN_800266E0`'s body inline - sub-op 2's pause on the field-BGM slot `0x8007052C`. The engine emits a BGM sub-op 2 event at expiry ([`audio.md`](../../subsystems/audio.md)). |
| What does the field init's slot-10 load serve? | resolved (the credits theme `0x814`) | `disassembly` + `capture` | `FUN_801D6704`'s two-part arm (`0x801D71A0..0x801D72D0`) stages the score from raw `0x428` (extraction 1062, one SEQ chunk) and the instruments from raw `0x422` (extraction 1056, a 53-program VAB-only bank) into sound slot 10, starts the sequence with `FUN_80026478(0x800705BC)` and sets the latch `0x8007B9B8`; while it is set `FUN_800243F0` returns at once (`0x8002440C`). The ending states hold extraction 1062's SEQ chunk in slot 10's buffer byte for byte, and all sixteen programs the score keys are defined in bank 1056. Engine: `mode_entry_init::two_part_bgm_stream` ([`audio.md`](../../subsystems/audio.md)). |
| Is `FUN_80064090` (the sequencer's channel restart) reachable? | resolved (no) | `disassembly` | Its only reference is the `jal` at `0x80063C94`, behind `channel[+0x22] != 0xFF`, and the byte's only two writers in SCUS (`0x80061DAC`, `0x80064580`) both store `0xFF`. The port is `REPLACED-BY`. |
| What does field op `0x35` sub-op 8 (`FUN_80019898`) sound? | resolved (nothing, on every catalogued state) | `disassembly` + `capture` | It replays once the sequence bound to the second sound-source record `0x8007057C` through `FUN_80026478`; that record's id is whichever of 1 / 2 the field-BGM record `0x8007052C` does not hold, and across 98 mednafen states its channel is either unstreamed (97) or inactive (`+8 == 0`, one), so the call returns before replaying. The engine's default no-op is faithful. |
| Does the port key one voice more than retail in Drake Castle? | resolved (no) | `capture` | A key-on census of track `2021` on `dolk2_field_door_hop` reads `1094` engine key-ons against `1094` retail over 2986 vsyncs, each matched. The older `358` against `357` came from `dolk2_market_noa`, a state of a patched disc ([census](../../subsystems/audio/trace-oracle.md#key-on-census)). |
| What are `FUN_80065440`, `FUN_8006ACBC` and `FUN_8006A7A4`? | resolved (`SsUtSetReverbDepth`, `SpuSetReverbModeParam`, `SpuSetNoiseVoice`) | `disassembly` | The first scales each side by `0x7FFF / 127` into a reverb attribute with mask `6` (`0x80065440..0x800654BC`); the second writes its depth fields to the SPU's `vLOUT` / `vROUT`; the third passes the halfword pair `0xCA` / `0xCB`, the `NON` register, to the shared mask body ([names](../../subsystems/audio/libspu.md#driver-functions)). |
| Are the `.MAP` / `.PCH` strings in the sound-driver cluster SoundArtist intermediates? | resolved (no - they are field files, loaded by `FUN_8001F7C0`) | `disassembly` | Each is referenced once, by the field-file loader: its dev branch builds `DATA\FIELD\<scene>.MAP` (`0x8001F834`) and `.PCH` (`0x8001F8CC`, read to buffer `+0x12000`), its retail branch reads `0x28` sectors from the scene block (`0x8001F9A4..0x8001F9B4`). They are the field map and the walk-on trigger sidecar, both on the retail disc. `.spk` is built only on `FUN_8001FC00`'s dev branch (`0x8001FC4C`). [`sound-driver.md`](../../formats/sound-driver.md#map-and-pch-are-field-files) |
| Who writes the `0x75EA` CD input volume a battle voice plays at? | resolved (the clip player's CD-ready state machine) | `disassembly` | `FUN_8003D764` state `6` loads `addiu a0,zero,0x75` at `0x8003D92C` once the drive status shows a read (bit `0x20`) and reaches the shared `jal 0x8003EE7C` at `0x8003D9F4`, which is `SsSetSerialVol(0, v, v)`: `117 * 0x102`. Every one-shot cue plays there; movies play at `0x7FFE`. The port's `XA_CUE_GAIN` is that level. [`audio/voice-shouts.md`](../../subsystems/audio/voice-shouts.md#the-cd-input-volume) |
| Who writes the positional emitter's per-row scale pair at `0x80091658`? | resolved (the boot-time mode initialiser, once) | `disassembly` + `capture` | `FUN_8001DCF8` stores `0x80`, `0x80`, `0` at `0x8001DD60..0x8001DD74`; a `$gp` / `lui` / base-displacement sweep of every image finds no other writer. The emitter arm indexes the table by the part's `+0x22` (`0x800223F0..0x80022400`), and rows past 0 hold zeros in all 98 mednafen library states. [`audio/loading.md`](../../subsystems/audio/loading.md#positional-sound-emitters) |

<a id="op-0x35-sub-op-0xa-is-the-track-swap-commit"></a>

### Op-`0x35` sub-op `0xA`, the track-swap commit

*Status:* resolved; ported. Evidence: `disassembly` (a store-offset writer census over SCUS and every based overlay image, [`address-reference-scan.md`](../../tooling/address-reference-scan.md)).

Sub-op `0xA` (arm `0x801E0264`, field overlay 0897) is the **commit** half of the sub-op 9 / `0xA` swap handshake, not a toggle: wait until the incoming track is staged, release the slot's paused occupant, acknowledge with flag bit 4 (which unstalls the poller's install), clear pause bit 1.

- **Nothing writes `_DAT_8007B868`.** Its only store in the static corpus is a read-modify-write clearing bit 1 at `0x8001E008` in the boot mode-init `FUN_8001DCF8`; a raw byte sweep over all 1233 PROT entries adds one incidental data word (`0392_map03.BIN +0x2bc40`, surrounded by non-code). The word never goes non-zero in retail play. It is the dev / dual-mode gate the whole actor-sound family (`FUN_800266E0` / `80026520` / `26740` / `26478` / `26410`) checks, so the arm's early return mirrors its callees.
- **`_DAT_8007B750` bit 3 has one setter:** `ori v1,v0,0x8` at `0x800246D0` in `FUN_800243F0`, the BGM resolver / poller's load-settle stage. It is reached only while a track swap is in flight, after the settle countdown at `gp+0x768` (armed to `0x1E` frames at load start, `0x3C` when master mode is 2) hits zero. The poller then stalls its own install while bit 0 (sub-op 9's script-owned start) is up and bit 4 is not (`0x800246E0..E8`).
- **`FUN_80026520` closes what `FUN_800266E0` only detaches.** `800266E0` resets the pan state and rewinds / stops the bound sequence (`FUN_80064370`, the `SsSeqRewind` wrapper), leaving the source active. `80026520` VSyncs, clears the source's active flag (`+0x8`), rewinds and closes the handle (`FUN_80061E94`, the `SsSeqClose` shim). Together they are a full slot release; the poller's own teardown calls both.
- **Sub-ops 2 / 3 / 4:** sub-op 2's pause sets flag bit 1; sub-op 3 also sets it and calls the voice-stop `FUN_80026740`; sub-op 4 clears it and calls the re-attach `FUN_80026478`.

Port: `SceneHost::route_bgm_events` routes sub-op 10 to `BgmDirector::unhalt_pause` (release the source only while the pause latch is set, then clear the latch unconditionally), overridden by `AudioDirector`, the one director both play hosts run; its starts also clear the pause gate, as retail's sub-op 1 arm does. Test: `crates/engine-scene-host/tests/bgm_midscene_change_disc.rs` (town01's cutscene records carry the op).

Owning pages: [`audio/bgm-swap.md`](../../subsystems/audio/bgm-swap.md#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa) (protocol + flag-word bit map), [`script-vm/opcodes-effects-music.md`](../../subsystems/script-vm/opcodes-effects-music.md#sub-op-0xa-is-the-swap-commit) (the arm). See `ghidra/scripts/funcs/800243f0.txt`, `800266e0.txt`, `80026520.txt`, `8001dcf8.txt`.

### Hyper Arts fanfare selector

*Status:* resolved - selector pinned in code and capture.

A Hyper art fires **no pool shout**: its action constant sits below the shout table's `lo` bound. Instead:

- The staged-animation materialiser `FUN_8004AD80`, on the Hyper class byte `0x1A` at `actor+0x1DA`, reads the queued art constant and fires the jingle queue (`FUN_8004FCC8` -> `FUN_8003D53C`) with `jingle_id = rand()%2*3 + base` (class test `li v0,0x1a` at `0x8004B71C`; one arm's draw at `0x8004B91C..0x8004B944`, joining the `jal` at `0x8004BB34`).
- That is a per-(character, art) coin flip between the fixed channel pair `{base, base+3}` of the character's stereo fanfare bank (the even clip slots: Vahn `XA1.XA`, Noa `XA3.XA`, Gala `XA5.XA`). There is no avoid-repeat memory, unlike the shout pool.
- Super and Miracle expansions take a sibling branch to fixed ids `0x101` / `0x111` / `0x121` (`0x8004B7AC..0x8004B7D0`), the same bank's generic channel 1. A Miracle's finisher additionally fires its anim cue track (`FUN_800508DC`, ids `0xC8..0xFF` rebased `+0x38`).

All nine per-art Hyper rows are capture-witnessed off the `FUN_8003D53C` staging globals, and every witnessed duration reproduces the `0x800788B8` table arithmetic against the real SCUS. Unwitnessed: the second pair member for seven of nine arts is rule-derived, as are the Vahn / Noa Miracle finisher cue-track ids and `XA1` channel 0.

Engine table: `legaia_art::hyper_fanfare::CAPTURED_FANFARES`. Owning page: [`battle-action.md`](../../subsystems/battle-action.md).

### XA clip-table writer + `(clip_id, chan)` cue census

*Status:* resolved - writer pinned; cue census decoded.

- **Table.** `0x801C6ED8` holds 34 `[CdlLOC][len]` slots = `XA1..XA34`; a title capture matches the disc files byte for byte.
- **Writer.** `FUN_801CFA78` in PROT 0895 `init.pak` (base `0x801CE818`, recovered from four in-blob string refs) sprintf-generates `\XA\XA%d.XA;1` per slot and fills `[BCD-MSF][size]` through the ISO9660 lookup `FUN_8005DBB4`. It is called once from the init boot tick `0x801CF500`. The two `lui 0x801c` sites in SCUS (`FUN_8003D53C` / `FUN_8003EAE4`) are the **readers**; the writer is overlay-resident, so no absolute-form scan of SCUS sees it.
- **Cues** (caller census of `FUN_8003D53C` / `FUN_8003EAE4`): menu voice `FUN_8004FCC8`; the normal-move grunt (`XA30` chan 0 / 4 / 6, overlay `0x801EEB44`); the arts shout (`FUN_8004C140` -> `XA2` / `XA4` / `XA6` per character, per-art channel pool); SM state `0x6E` (`XA9` via `0x800787AF`); slot machine `XA1`.
- **Capture.** `scripts/recomp/xa_cue_capture.py` reads live-battle fires frame-tagged off the `FUN_8003D53C` staging globals and pins the live table variant and the packed second-half spans; witnessed picks are `legaia_art::arts_voice::CAPTURED_ART_CHANNELS`.
- **Census caveat.** A PROT-entry over-read aliases call sites into neighbouring overlays; dedupe by true entry extent (gameover 0902 and world-map 0901 have zero genuine XA calls).

Owning pages: [`audio.md`](../../subsystems/audio.md) (full one-shot + streamed cue census), [`battle-action.md`](../../subsystems/battle-action.md).

<a id="sfx-cue-bank-routing---the-category-byte-selects-the-vab-slot"></a>

### SFX cue bank routing

*Status:* resolved - a cue names its own bank, and both hosts stage two banks and route by category. Which PROT entry fills each slot is [the next entry](#which-prot-entries-fill-sfx-vab-slots-1--3--6--11).

- A descriptor's `+4` byte is a **category**. It selects the 12-byte mixer record at `0x80091508 + category*12`.
- That record's `+8` is a **VAB slot id**, not a level: `FUN_80065034` hands it to `FUN_80068b98`, which rejects it unless the per-bank open-state byte `_DAT_801CE368[id] == 1` (`lbu` / `bne` at `0x80068BBC..0x80068BC8`) and then repoints the current-bank globals at that slot (`0x80068C34..0x80068C48`) before the program / tone lookup.
- Across the catalogued save states record `N` holds `+8 == N` and `+0` == slot `N`'s live `VabHdr`, in every record of every state: category `N` selects slot `N`.
- Slot 0 is **PROT 0868** (a live field state's 512-byte slot-0 `VagAtr` program-0 page occurs verbatim in that entry at VAB offset `+4`, `ps = 5` agreeing). Slot 2 is the class-2 bank **PROT 0869**, which the battle scene loader `FUN_800520F0` loads with `a1 = 2`.
- Histogram over the 100 descriptors: category `0`: 16, `2`: 53, `6`: 30, `11`: 1.

A port that fires every cue through one bank neither errors nor goes silent: both banks carry a one-VAG-per-semitone UI key map at program 0, so a category-`0` id resolves to a sibling sample (PROT 0869's is roughly twice as long and a fifth lower, because its `center` bytes are authored higher). Peak, duration and "did a voice key on" all pass; only the source entry of the samples separates the two, which is what the disc-gated oracles assert.

Port: `legaia_game_tables::sfx_table` carries the rule (`slot_for_category`, `prot_index_for_slot`, `SLOT_BANKS`, `PINNED_SLOT_BANKS`). `engine-session`'s boot and the browser play page each stage the two resident banks out of one SPU allocator over their shared reserved region and resolve every cue through its own slot; categories `6` and `11` fall back to the class-2 bank.

Owning page: [`sfx-table.md`](../../formats/sfx-table.md#category-is-a-bank-selector-and-four-banks-are-open-at-once).

<a id="which-prot-entries-fill-sfx-vab-slots-1--3--6--11"></a>

### PROT entries of SFX VAB slots 1 / 3 / 6 / 11

*Status:* resolved - slot `6` is **PROT 0876** and slot `11` **PROT 0889**; slots `1` and `3` hold banks that are re-selected at runtime, so neither has a fixed entry. Evidence: `disassembly` for the bindings, with a `capture` byte-pin and a structural cross-check.

A bank reaches a slot through one pair of calls. `FUN_8001FC00(raw_toc_index, category, buf, append, len)` streams the entry in; it ignores its second argument. `FUN_8001E54C(category, buf, len)` installs it: it indexes the same 12-byte mixer record the descriptors do, takes the header buffer from `+0` and the VAB slot from `+8`, and opens the bank via `FUN_8002630C` -> `SsVabOpenHead` (sticky, at the SPU address the per-slot table at `0x800917B0` holds) -> `SsVabTransBody`. The binding is therefore `a0` at each call site of `FUN_8001E54C`:

| Slot | Filler | Call site |
|---|---|---|
| `0` | PROT 0868 | resident system bank |
| `1` | current BGM bank (`music_01`), variable | `FUN_800243F0`, `raw = *(0x8007BC64) + id - 2000` |
| `2` | PROT 0869 (raw `0x367`) / `0875` | `FUN_800520F0`, `FUN_801CF00C` |
| `3` | a `vab_01` side-band bank, variable | `FUN_800243F0`, `raw = *(0x8007BBE4) + id - 2000` from `_DAT_8007BABC` |
| `6` | PROT 0876 (raw `0x36E`) | field init `FUN_801D6704` |
| `7` / `8` | the two `monster.snd` banks | `FUN_8003E104` from `FUN_800520F0` |
| `11` | PROT 0889 (raw `0x37B`) | battle-end reward resolution `FUN_8004E568` |

Cross-checks on the two pins:

- PROT 0889 populates exactly one `ProgAtr` slot, number **10**, and the one category-`11` descriptor (`0x50`) names program 10 with 2 voices against that program's 2 tones. The function that loads it is the one that fires the cue.
- PROT 0876 holds **30** VAGs for the 30 category-`6` descriptors, and its populated programs `1..=7` cover 29 of the 30.
- A catalogued field state's live slot-6 and slot-1 header buffers match extraction 0876 and 0998 byte for byte - unique hits across all 218 stream-carried VABs (the `scene_vab_stream` entries) once the runtime-written `ProgAtr +8..0xF` words are excluded.

Two rules from the same read:

- `FUN_8001D424` writes `+8 = record index` for all 16 mixer records, so "category is the slot" is the initialiser's own statement.
- It assigns four pairs of records one shared header buffer, which `FUN_800265E8` matches with one shared SPU base. Slot 6 and slot 2 are **the same physical bank in two modes**, so retail needs no extra SPU room for the field cues, and a host that stages once at boot cannot simply add them. The open-state array `_DAT_801CE368` holds slots `0,1,3,6` in every field-family state and `0,1,2,7` in every battle state, never 2 and 6 together.

Owning page: [`sfx-table.md`](../../formats/sfx-table.md#which-prot-entry-reaches-which-slot) (map, budget arithmetic, port surface).

<a id="the-fun_8006ef18-trio-is-a-bios-kernel-patch-sequence-not-an-spu-init"></a>

### The `FUN_8006EF18` trio

*Status:* resolved-negative - the trio touches no SPU register, voice block or libspu global. Evidence: `disassembly` (the veneer bodies and the patch payloads are both read out of the executable).

- `FUN_8006EF68` is a bare BIOS stub (`li t2,0xb0; jr t2; li t1,0x4c`) = B0 `0x4C` `StopCARD`. Its neighbours `8006EF48` / `8006EF58` are the same shape with `0x4A` `InitCARD` and `0x4B` `StartCARD`.
- `FUN_8006F088` calls `GetB0Table`, takes entry `0x5B` (`ChangeClearPAD`) as a version-stable anchor, and **swaps** five words between `+0x9C8` off it and the static block at `0x8006F058`. The shipped block is a `jalr` trampoline back to `0x8006F058`, so after the swap the kernel calls a buffer holding its own displaced instructions, falls through into a `0xC8`-iteration busy-wait at `0x8006F070`, and returns: a timing delay spliced into a kernel routine. A swap is its own inverse, so install and teardown both call it.
- `FUN_8006F118` calls `GetC0Table`, takes entry `6` (`ExceptionHandler`) and copies three words from `0x8006F180` over `+0x70..+0x78`. That blanks the immediate pair its install-side sibling `FUN_8006EFD0` reads to reconstruct a kernel address (and then patches at `+0x28` with a jump out into SCUS).
- Both are bracketed by `EnterCriticalSection` (`syscall(1)`) and `FlushCache` (A0 `0x44`).
- The install veneer is `FUN_8006EE8C(pad_enable)`: `ChangeClearPAD(0)`, `InitCARD`, then `_EFD0` + `_F088`. `FUN_8006EF18` is its teardown mirror, which the caller `FUN_8002035C` runs after closing eight kernel event handles.

Owning page: [`functions/runtime-libs.md`](../functions/runtime-libs.md#the-bios-kernel-patch-cluster-8006ee8c--8006ef18).

<a id="_dat_8007b910-is-the-live-audio-level-not-screen-brightness"></a>

### `_DAT_8007B910`, the audio level

*Status:* resolved - the cell is a **volume** and `_DAT_8008457C` is its persistent reference. Evidence: `disassembly`.

- `FUN_80062004(a, b, c)` tail-calls `FUN_80061EDC(a, 0, b, c)` (the argument shuffle at `0x8006200C..0x80062024`) = `SsSeqSetVol(slot, channel 0, vol, ...)`, so the halved cell (`(v << 15) >> 16`) that `FUN_800267A8` passes lands in the volume argument.
- `FUN_80026478` hands `v >> 1` to `FUN_8002657C`, which writes it as both channels of `FUN_80064890(slot, vol_l, vol_r)`: a symmetric level, not a directional pan.
- The dumped corpus holds **26 read sites** of the cell: `SsSeqSetVol` (six), `SpuSetCommonAttr` (`FUN_8006BCB4`, four, each building an `SpuCommonAttr` on the stack with the cell in the CD-volume pair), the audio-context volume re-apply `FUN_8002614C`, `FUN_8002657C`, and arithmetic / tween plumbing. None reaches a draw primitive.
- The cold reset `FUN_8001FFA4` seeds `0xD7` (`li a0,0xd7` at `0x8001FFE0`) into both `_DAT_8008457C` and `_DAT_8007B910`, then calls `FUN_8002614C(0)` (`0x80020020`). A `0..255` cell halved is libsnd's `0..0x7F`.

What the ramps are:

- Battle-action states `0x35` / `0x6F` / `0x70` duck the mix to 75% of the configured level (50% for spell ids `>= 0x99`); `0x51` restores it.
- The world-map sub-list halves it on open and doubles it on close.
- The field VM's `MENU_CTRL` sub-`0xD` sets it to `(input * _DAT_8008457C) >> 12`, a percentage of the player's setting.

Not brightness: a summon does dim the screen in step, but through a different scalar, `_DAT_8007B440`, ramped by `FUN_801ED308` and drawn by the wipe / curtain emitter `FUN_8003479C` (clamped `0xF2`).

Port names: `BattleActionHost::duck_audio_level`, `BattleEvent::RampAudioLevel`, `SubListEffect::ScaleAudioLevel`, `PanelActorHost::audio_level` (seeded `0xD7`). Owning page: [`battle-action-helpers.md`](../../subsystems/battle-action-helpers.md#the-_dat_8007b910-ramps-are-an-audio-duck).

<a id="key-on-pitch-unity-on-centre"></a>

### Key-on pitch

*Status:* resolved - `note == center` keys **`0x1000`**, unity, 44.1 kHz.

Both the SFX / direct key-on path (`FUN_80065034`) and the sequencer note-on path (`FUN_80066308`) reach the same arithmetic (`FUN_80066e50` / `FUN_80066d8c`) and hand the result to `FUN_80067550`, which stores it verbatim into the shadow register file at `0x801CE084 + voice*16` (voice `+4` = pitch). Nothing rescales it afterwards:

```
n     = note + 60 - center + carry        (MIPS div: truncates toward zero)
pitch = PITCH[(n % 12) * 16 + fine] << (n / 12 - 5)
```

- Checked against the listing of `FUN_80066E50`: `note + 0x3C - center + carry` at `0x80066EB4..0x80066EC0`, the divide by 12 at `0x80066ECC..0x80066EDC`, the table index at `0x80066EEC..0x80066F04`, the load at `0x80066F1C`, the `- 5` at `0x80066F08` and the two shifts at `0x80066F2C` / `0x80066F40`. `FUN_80067550` stores the pitch at `0x800678AC`.
- `PITCH` is the 192-entry table at `DAT_8007A940` (SCUS file `0x6B140`). Every entry is exactly `floor(0x1000 * 2^(k/192))` (192 of 192 verified against the disc; first entry `0x1000`, last `0x1fe2`): a one-octave table at 1/16-semitone resolution starting at unity, with the octave applied by the shift. The closed form is exact, so no disc bytes are needed to reproduce it.
- The retail cue arm passes `fine = 0x40` at every traced `FUN_80065034` call site, so a cue keys half a semitone above the sequencer for the same tone. The two paths also differ in whether the fine index saturates or carries a whole semitone.
- A 22.05 kHz VAG body is authored with `center` twelve semitones high: the sample rate is already encoded in `center`. Applying a `22050/44100` factor on top keys every voice one octave low.
- Capture: 126 of 128 voices holding a non-zero staged pitch match this rule exactly; the 2 misses are records whose bank was swapped after key-on.
- The recomp PCM oracle cannot check this rule, because it mirrors retail's captured pitch into the engine SPU rather than deriving one.

Owning page: [`audio.md` § key-on pitch law](../../subsystems/audio.md).

<a id="fun_80018db0-is-a-rumble-cadence-not-an-audio-one"></a>

### `FUN_80018DB0`, the rumble cadence

*Status:* resolved - the surrounding cluster is **libpad**, `DAT_800915DA` / `DB` are port 0's actuator bytes, and the kernel plays no sound. There is no retail footstep SFX cue id to pin. The identification is instruction-level: the `FUN_8006CE30` and `FUN_8001D230` windows are read straight out of `extracted/SCUS_942.54` at `0x800 + va - 0x80010000`.

- **`FUN_8006E2B4(buf0, buf1)` = `PadInitDirect`.** `FUN_8001D230` `bzero`s `0x44` = 2 x `0x22` bytes at `0x800840F8` and calls it with `(0x800840F8, 0x800840F8 + 0x22)` (`addiu a1,a0,0x22`), the canonical pair of 34-byte direct-mode report buffers. It clears `0x1E0` = 2 x `0xF0` at `0x801CE628` (one context per socket), stores the two buffers at each context `+0x30`, seeds each buffer `[0] = 0xFF` / `[1] = 0`, and fills six bytes at context `+0x5D` with `0xFF` (`PadSetActAlign`'s unassigned default). The pad pump `FUN_8001822C` decodes those buffers as `[status][type nibble][inverted u16 buttons]`, port 1 at `+0x22` / `+0x23`.
- **`FUN_8006CE30(socket, table, len)` = `PadSetAct`.** Three arguments in the instructions: `a0` passes untouched into the context resolver `jalr _DAT_801CE564`; `a1` / `a2` are stashed in `s0` / `s1` and forwarded. Ghidra's C drops `param_1` (artifact #1 in [`ghidra.md`](../../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims)). The tail `FUN_8006D7B4` stores `ctx+0x28 = table`, `ctx+0x34 = (u8)len`.
- **Siblings.** `FUN_8006CA7C` = `PadGetState` (report status byte through `ctx+0x30`, then normalises `ctx+0x49`). `FUN_8006CB3C` = `PadInfoMode`, whose `term = 4` branch returns the id-table length `ctx+0xE3` for `offs < 0` and otherwise the bounds-checked `((u16 *)ctx[0])[offs]`. `FUN_8006CDB0` = `PadSetActAlign`. `FUN_8006D1E0` / `FUN_8006D2AC` = `PadStartCom` / `PadStopCom` (`ChangeClearRCnt(3, 0)` vs `(3, 1)`). `FUN_8006EE8C` / `FUN_8006EEE0` call `ChangeClearPAD` (B0 `0x5B`) and wrap `InitCARD` / `StartCARD` (B0 `0x4A` / `0x4B`). `FUN_80056618` = `_bu_init`. The eight `OpenEvent` / `EnableEvent` pairs on `0xF4000001` / `0xF0000011` are the memory-card event set.
- **The bytes `FUN_80018DB0` writes are the actuator table.** It stores to `0x800915DA` / `0x800915DB`, and `FUN_80018F94` registers the same block per port with `PadSetAct(socket, block+2, 2)`, where `block = 0x800915D8 + (socket>>4)*0x40 + (socket&3)*0x10`. The `0x40` stride matches `FUN_8001D230`'s `s1+2` / `s1+0x42`, and the `0x80`-byte `bzero` matches 2 x `0x40`.
- **`DAT_8007B79C` is not a footstep-active flag.** `FUN_80018F94` sets it from `_DAT_800845A8 == 0 && PadInfoMode(socket, 2, 0) == 0` (the pad reports no extended-mode data). It selects between two actuator payload layouts: set -> `act[0] = 0x40` fixed with `act[1]` carrying the pulse; clear -> `act[0]` carries the pulse and `act[1]` is loaded with the low byte of `gp+0x618` every frame.
- **No audio call in the kernel.** Its other branch counts down ~1200 frames and calls `FUN_8005C034(9, 0)`, the retry wrapper over `CdControl` (`FUN_8005CF80`) issuing `CdlPause`: a CD-drive pause, not a voice stop or rewind.

Consequences:

- The two "per-voice trigger bytes" are one actuator payload: a per-step on / off pulse and an intensity level, transmitted by libpad every poll.
- `gp+0x614` / `gp+0x618` are vibration-intensity requests, not a locomotion speed (`+0x618` is written verbatim into an actuator level byte). With `gp = 0x8007B318` they are `_DAT_8007B92C` / `_DAT_8007B930`, whose writers are the field VM's op `0x4C` nibble-4 subs `6` / `7`, the encounter handoff, the battle intro, the battle overlay, the summon and cast modules and the options screen's Events commit ([`audio/libpad-rumble.md`](../../subsystems/audio/libpad-rumble.md#not-ssapi-the-0x801ce628-cluster-is-libpad)).
- `_DAT_8007B8A4` pinned at `2` across four field and overworld runs means nothing requests vibration while walking, as the game's Vibration options (battles / events / encounters) predict.

Not SsAPI: the `0x8006C000..0x8006F000` band does hold libspu / libsnd code and the stride-`0xF0` record array with an `0xFF` idle fill resembles a sequence-worker table, but the resolved context's `+0x30` is the button report `FUN_8001822C` decodes, `PadInfoMode`'s id-table branch has no sequencer reading, and the record count is 2 - the number of controller sockets.

Port: `legaia_engine_system::rumble` carries the `// PORT:` tag and drives the controller from the motor words, written by the field scripts and every battle-side writer ([`audio/libpad-rumble.md`](../../subsystems/audio/libpad-rumble.md#battle-side-rumble)). The old `engine-audio::footstep` copy, fed a stand-in walking speed, is retired. Owning page: [`audio/libpad-rumble.md`](../../subsystems/audio/libpad-rumble.md#not-ssapi-the-0x801ce628-cluster-is-libpad).

See `ghidra/scripts/funcs/8006e2b4.txt`, `8006ce30.txt`, `8006d7b4.txt`, `8006ca7c.txt`, `8006cb3c.txt`, `8006cdb0.txt`, `8006d1e0.txt`, `8006d2ac.txt`, `8001d230.txt`, `8001822c.txt`, `80018db0.txt`, `80018f94.txt`, `8005c034.txt`.

### XA channel map / STR demux SM

*Status:* resolved - both halves are statically decompiled from PROT 0970 at its base plus the SCUS St library.

- **No XA channel selector exists in the STR overlay.** FMV playback reads with Setmode `0xE0` (`Speed|RT|Size1`, sector filter off): the drive hardware-plays every ADPCM sector, and each `MOV/MV*.STR` interleaves exactly one XA track at `(file 1, chan 0)` (raw-subheader-verified across all six movies). The per-cue channel selector is the SCUS XA-clip sequencer `FUN_8003D764` (`CdlSetfilter {file 1, chan}`, mode `0xC8` at `0x8003D80C`), used for the `XA1..XA34` voice / music files, not for movies. Not the `\DATA\MOV.STR` container: that is a dev path in slots 11..=22 of the dispatch table, absent from the disc. See [cutscene.md § XA channel selection](../../subsystems/cutscene.md#xa-channel-selection).
- **The FMV dispatch table stride is 32 bytes** (`sll v0,v0,0x5` at `0x801CEC9C`), not 64. All nine retail slots `0..=8` resolve, every movie on the disc plays, and `MV3.STR` carries four abutting segments. The master dispatch `FUN_801CEA3C` hands each mid-game FMV off to a **return scene** (the seven-label table at `0x801CE8AC` plus a spawn word). Parser `legaia_game_tables::fmv_dispatch` (disc-gated `fmv_dispatch_real`); the engine resolver `legaia_engine_system::movie::cutscene::fmv_index_to_str_filename` mirrors the nine-slot map and the return scenes. See [str-fmv-table.md](../../formats/str-fmv-table.md#authoritative-runtime-mapping).
- **The 24-byte records at `0x801CAE08` are libcd's directory cache**: `CdlFILE` structs (`[loc][size][name[16]]`). A name-first parse pairs each name with the next record's location, which is what produces an apparent "MV1 points at disc MV2 / MV6 points at XA15" shift. See [str-fmv-table.md](../../formats/str-fmv-table.md#directory-record-cache-0x801cae08-24-b-cdlfile-records).

### SPU reverb live routing (C7-REVERB)

*Status:* resolved - retail runs **`Studio C`, master-enabled, globally**. There is no selective per-cue reverb-enable source. Evidence: the mednafen save-state corpus, read by `psx_mednafen::PsxSpu` (CLI `mednafen-state spu <state>`).

`PsxSpu` reads the SPU register shadow (`Regs` block): `reverb_master_enabled` (`SPUCNT` bit 7), `reverb_registers` (the 32 reverb coefficient / address registers at `0x1F801DC0..0x1F801DFF`), and `voice_reverb_mask` (the per-voice `EON` enable at `0x1F801D98` / `0x9A`, which mednafen also mirrors under its `Reverb_Mode` sub-entry - a byte-for-byte cross-check in every state). Across all 45 mednafen states (field / town / battle / summon / title / minigames):

- **Master reverb is always enabled** (`SPUCNT` bit 7 set everywhere). No scene toggles it.
- **The preset is `Studio C` everywhere.** The 32-register block is byte-identical in every state and matches the `StudioC` libspu preset exactly (`dAPF1=0x00E3`, `dAPF2=0x00A9`, work area `0x6FE0`). [`engine_audio::ReverbMode::identify`](../../../crates/engine-audio/src/spu/reverb.rs) resolves the captured block to `StudioC`.
- **Per-voice reverb send (`EON`) is broad**: 15-22 of 24 voices in any state, BGM and SFX alike. Reverb is the default routing, not a per-cue effect ("Spirit Arts / echo cues opt in, everything else dry" is not what the states show).

Port: the engine calls `Spu::set_retail_reverb` once at SPU init (`StreamResampler::new`): `ReverbMode::StudioC` with every voice routed. The PCM oracle's retail side reads the EON mask as a mask. The output depth is the measured `0x3264` (`reverb::RETAIL_OUTPUT_VOL`), which `FUN_8002689C` writes once at sound init (`FUN_80065440(0x32, 0x32)`); no score carries the controller-91 event that is its only other writer.

Owning page: [`audio/libspu.md`](../../subsystems/audio/libspu.md#retail-reverb-routing---studio-c-always-on-capture-confirmed).

### bse.dat record columns and the gp+0x678 consumers

*Status:* resolved - grade `disassembly`.

`gp = 0x8007B318` (`lui gp,0x8008; addiu gp,gp,-0x4ce8` at `0x80026CA8`), so
the record-table pointer `FUN_8001FA88` stores at `0x8001FBC0`
(`sw a0,0x678(gp)`) is at `0x8007B990`. Seven readers exist and every one
forms the address as `lui rX,0x8008` + `lw rY,-0x4670(rX)` - the pair the
five-form address scan does not accept, which is why the consumer read as
untraced: `0x8004FFAC` / `0x8004FFE0` / `0x80050078` in the battle SFX-cue
router `FUN_8004FE5C`, and `0x801CEE48` / `0x801CEFC0` / `0x801CF038` /
`0x801CF0A0` in the overlay-0971 debug sound test. Sweep:
`scripts/ghidra-analysis/find-gp-relative-refs.py`.

The columns are the static SFX-table columns, pinned by **shared code** rather
than analogy: `FUN_80016B6C` picks its arm at `0x80016C24` (`slti v0,s0,0x200`),
resolves either `0x8006F198 + id*8` or `record[id - 0x200]` off `gp[0x5B8]`,
and then falls into one block of field reads from `0x80016CB0` - `+0` program,
`+1` tone (`+i` per voice), `+2` note level, `+3` low-5 voice count / `0x20`
sustained, `+4` category into the 12-byte mixer record `0x80091508 + cat*12`.
`+4` is a `u8`: `+5..+7` are zero in every retail row. The router's two tinted
legs (`sb v1,-0x31c(v0)` at `0x8004FFEC`, `sb v1,0x40c(v0)` at `0x80050084`)
both reduce to `record[cue_id - 0x200] + 4`, and the sound test stores `7` at
`0xDC(gp[0x678])` before enqueuing cue `0x21B` = `0x200 + 27` - row index is
cue id minus `0x200`, and the category byte is rewritten per cue. Layout and
carriers: [`bse-dat.md`](../../formats/bse-dat.md).

<a id="no-second-bse-dat-record-family"></a>

### `bse.dat` record families

*Status:* resolved (negative) - grade `capture`

Entry 888's 1,716-byte tail is byte-identical to entries 886 and 1063 at the
same file offsets; entry 1062's 1,616-byte tail matches entry 1056 (two bytes
differ where its SEQ padding clipped a row). The builder fill `C0 00 C1 00 C2 00
C3 00` occurs in 221 entries, always at offset `≡ 0x1C (mod 0x20)` (`VagAtr +
0x18`), and only these two carry it without a `pBAV` of their own.
`bse_bank::detect` stops on a residue row's structurally-zero `vib / por` fields
- reliable, but a foreign row's field. 1062 as a whole is a SEQ-only `music_01`
entry (sound-test track 72) borrowing another entry's bank. See
[`bse-dat.md`](../../formats/bse-dat.md).

<a id="how-a-score-ends-and-what-a-loop-end-does"></a>

### Score end and loop end

*Status:* resolved - grade `disassembly`, `capture`

`FUN_8006139C` (CC 99) jumps back only while the count a
data entry stored lasts, and `FUN_80063AA8` (end-of-track) never reads a Loop Start: it
restarts from the score head or, with the play count spent, stops. The field BGM attach
plays with a count of `1`, so `2050`, `2057`, `2070` and `2071` play once; a capture of
`2050` runs off its end with its flags at `0`. A jump touches no voice, and does not wait the
delta behind the Loop Start again. See [`seq.md`](../../formats/seq.md#loop-markers).

<a id="what-a-tracks-residual-against-retail-pcm-was"></a>

### Track residual against retail PCM

*Status:* resolved - grade `capture`, `disassembly`

The `-12` to `-15` dB the track channel left once voices, volumes and pitches matched was three
defects, each read off a per-note fit of the render against mednafen's recording: a key-on's
start (seventh output, sample `3`, on real history), the flush's cost before its KON write
(`FUN_8006C048` per staged voice, `1.2` samples a voice against the recording and `1.34` under
PCSX-Redux's cycle counter), and a loop jump that re-waited the delta behind its Loop Start
(`FUN_8006139C`). See [real retail PCM](../../subsystems/audio/pcm.md).

<a id="the-level-of-the-ports-mix-against-retails"></a>

### Mix level against retail

*Status:* resolved - grade `capture`

Against mednafen's recorded output, the SPU model resumed sample for sample
reads correlation `1.000` and level within `0.003` dB, and a track from the state's read
cursor reads within `0.2` dB, under `0.1` dB per band. The recorder's own `0.75` is divided
out. See [real retail PCM](../../subsystems/audio/pcm.md).

<a id="what-a-monsters-strike-sounds-like-against-retails"></a>

### Monster strike sound

*Status:* resolved - grade `capture`

Given retail's random numbers and inputs (`--strike-deal`: the state's queue, approach terms and ATK, retail's seed word going
into each hit), most strike recordings match cue for cue: the swing, the block or flinch voice, the impact
pick and their times. The block roll, its draw order and the damage rolls are therefore right, and the
plain score is low mostly because the two runs draw different random numbers. Some of the remaining
differences are not explained: see the oracle's list of what this mode leaves out. The frame driver's discard at `0x80046D2C` runs ahead of the
hit, so a block roll's words sit one step past the frame's first word. See
[the oracle](../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack).

<a id="why-an-impact-cue-rang-on-a-block"></a>

### Impact cue on a blocked hit

`FUN_80047430` runs its three walks in the order hit kernel, effect script, cue track
(`jal` at `0x800478A0`, `0x800478B8`, `0x800478E4`), and a blocked hit steps its attacker's cue
cursor over the impact cue (`0x801EE6EC..0x801EE6F8`). Nova's clips `7` and `8` both carry cue
`0x04` (ring `0x03`) after the swing. On clip `8` it is on the hit's own keyframe, so a port
that walked the cues first sounded it two ticks ahead of every block voice. A `--sfx-callers`
recording of `battle_dohaty_nova_v2_strike` has the router called with `4` on the one swing that
lands a flinch and never on the three blocks. *Grade: disassembly + capture.*

<a id="which-bank-terras-battle-keys"></a>

### Terra's battle sound bank

`FUN_800520F0` loads raw `0x36D` (PROT 0875) over slot `2` when `DAT_8007BD11`, party seat 1's
roster id, is `4` (`0x80052378..0x800523AC`). With 0869 in its place her attack cues `0x40` / `0x41`
are silent and eleven art cues sound where 0875 holds nothing. `legaia-engine cue-differential
--battle` reads `terra_party_battle` alike on every row once the bank is the loader's.
*Grade: disassembly + capture.*

<a id="where-a-monsters-4-category-comes-from"></a>

### Source of a monster's `+4` category

`FUN_800520F0` stores `7` at node `+0x80` of every seated monster (`0x8005225C`) and then `8` on the
seats holding the formation's largest id when the formation mixes ids (`0x8005234C`); `FUN_800513F0`
stores `7` on each party node (`0x80051548`). The summon seat's node has no such store and reads `0`
(`gimard_summon_visible`, `battle_rugi_rogue_rogue_thunder_mid_cast`,
`battle_rugi_rogue_rogue_wind_mid_cast`). `cue-differential --battle` prints the bytes of every
battle state against `monster_sound_category`: the only disagreement is
`v0_1_battle_loading_tetsu`, whose loader has not reached the store. *Grade: disassembly + capture.*

<a id="where-glares-landing-cue-sits"></a>

### Glare's landing cue

*Status:* resolved - grade `disassembly` (the id and the arm), `capture` (one landed roll)

PROT 0940's `0x3C` arm 2 counts out at `0x801F6F30`, rolls the Stone test (`0x801F6F9C`), calls
`FUN_8004FE5C(0xF4, ctx[+0x13])` on a landing (`0x15B` for Zora, `0x801F7018`) ahead of the guard tests, and
steps to arm 3. Ring id `0x290`. The port rolls on that pass, not at the band's closing seam. See
[the cast module page](../../subsystems/cast-module.md).

<a id="why-son_field_door_hops-records-hold-two-0x201-voices"></a>

### The two `0x201` voices in `son_field_door_hop`

*Status:* resolved - grade `capture` (the ring writers and the records over time), `disassembly`
of the disc's sample flags (the voice length)

At the state one move-VM part stores cue `0x201` into ring slot 3 (op `0x1D`, `0x80023688`)
every `63` vsyncs, and the drainer keys it on voices 23 and 22 by turns
(`autorun_keyon_census.lua` from the state: stores at `34`, `97`, `160`, key-ons two vsyncs
later). The cue keys tone 0 of bank `2038` at note `60` against centre `84`, pitch `0x400`, and
its VAG ends at block `268` with flag `1` (end without repeat), so the voice stops about `40`
vsyncs in on hardware and in the engine (`38`), and only one voice sounds at a time. The
records' `+0x06` reading `7FFF` on both is PCSX-Redux's `ENVX`, which its SPU thread advances
on the host's audio clock ([not emulated time](../../subsystems/audio/trace-oracle.md#the-envelope-channel-is-not-on-emulated-time)):
a watch of the two records from the state holds a voice at `7FFF` for `30` to `90` vsyncs
after its key-on, varying period to period. A second part spawns `175` vsyncs past the state
(`FUN_80021B04` from `FUN_800252EC`, its first store at `0x80021DC8`) and runs the same loop
`12` vsyncs behind the first, after which two voices do overlap; the engine spawns it too, the
two streams `11` vsyncs apart, past the sweep's listening window. So the sweep's `ambient` miss
on this state is the capture's `ENVX`, not the engine.

<a id="what-sounds-at-the-end-of-zenoirs-cast"></a>

### Sound at the end of Zenoir's cast

*Status:* resolved - grade `capture` (the ring and the seats frame by frame), `disassembly` (the show loop)

`zenoir_summon_mid_cast` stepped frame by frame under mednafen shows the cue ring
`DAT_8007B6D8` take every kill-phase cue **twice** - `0x18` in slots 1 and 2 at vsync
`778`, `0x18` in slots 0 and 3 at `814`, `0x27A` in slots 1 and 2 at `856` - and two
seats react: arm 11 strikes the victim (seat 3, `3469 -> 3268`) and seat 4 (`3542 -> 3350`).
Seat 4 is struck because arm 10 showed it: the arm copies the victim's body pair onto the
creature (`(-751, 968)`) and shows every live monster seat `3..6` whose ground pair lies under
a Manhattan `0x400` of it (`0x801F7A2C..0x801F7A9C`, `+0x04 = 0x20080200`, `+0x21C = 0`);
seat 4 at `(0, 750)` is `969` away, seat 5 at `(600, 825)` is `1494`. The arm-11 splash skips
a hidden seat, so showing the victim alone strikes one seat and sounds each cue once, `4..5` dB
under the recording. The port runs the show loop
(`zenoir_bump_in_reach`), and the cast channel's level reads `+0.09` dB (`+1.38` without it). The cues
land a few vsyncs later than retail's because the module's arms run on the port's frame step
`4` where retail's alternates `3` and `4`. See
[the cast module page](../../subsystems/cast-module/notes-seru-late.md#prot-0908-zenoir).

<a id="when-does-a-ring-cue-sound-against-the-frame-that-pushed-it"></a>

### Ring cue timing against the frame that queued it

*Status:* resolved - grade `disassembly` (the frame driver's order) + `capture` (frame-stepped key-ons)

**Answer.** A ring cue keys where the frame that queued it ends. That is one frame step after the vsync its slot first shows the id, and one frame step *ahead* of that frame's picture. The port keys the cue on the tick whose picture it presents, so it is one step from retail's order. The remaining per-arm difference on the cast channel comes from the comparison and is not a delay the player hears.

**Retail's order.** The mode handler runs the ager `FUN_8001698C`, the frame body `FUN_80016444`, then `FUN_80016B6C` (`0x8001702C..0x80017068`), which does the following:

1. Drains the ring at its head (`0x80016BF8`).
2. Waits out the frame (`jal 0x8005FB84` at `0x80017088` / `0x800171C0`).
3. Swaps the display and draws the ordering table the frame built (`0x80017230`, `0x80017254`, `DrawOTag` at `0x80017288`), into the buffer the *next* frame's swap shows.

Retail therefore keys frame `N`'s cue at the end of `N` and shows `N`'s picture at the end of `N + 1`.

**Measured key-ons.** Frame-stepped under mednafen, a battle cue's voices key one game frame after the vsync its ring slot first shows the id:

| State | Step | Slot written | Voices keyed |
|---|---|---|---|
| `zeto_big_wave_mid_cast` | `4` | `351`, `391`, `399`, `407`, `419`, `483` | `355`, `395`, `403`, `411`, `423`, `487` |
| `zenoir_summon_mid_cast` | `3` | `778` | `781` |
| `son_field_door_hop`, the field part | `2` | - | two vsyncs after its store |

Big Wave's first cue keys `3.9` vsyncs after the engine's, which queues it on retail's vsync, so the lag is the whole step and not `step - 1`. The [cast channel](../../subsystems/audio/pcm-cast.md#the-cast-channel) read the same difference as four vsyncs on Big Wave's party reactions.

Where a frame's work ends well inside its step, the key is at the end of the work. The pacer reads the frame's time after the drain (`jal 0x800173BC` at `0x8001703C`) and stores it to `DAT_80084098`, and on the steal's step-`2` and step-`3` frames that time is `1.3..2.7` vsyncs. Big Wave's whole-step lag was read on step-`4` frames, where the recorded time is clamped and names no point short of the step. A frame can also overrun its step and delay its cues by the overrun. On the PCSX-Redux film of Gaza's Neo Star Slash (`gaza2_card_pre_neo_star_slash`) capture phase 3 holds the step byte `4` and the cost at its `700` clamp while the frames take `6` vsyncs rising to `15` (`48` frames in `583` vsyncs, by the frame counter `gp+0x480`). The engine runs the same phase in `240` ticks.

**Why the port does not delay the cue.** Holding a cue one step would put it a step behind its picture, two steps from retail's order. It would also use the port's own step, which differs from retail's on the arms concerned: `2` through Big Wave's reactions where retail runs `4`, and `4` through Zenoir's kill phase where retail alternates `3` and `4`. Tried on the port's step, the delay leaves every cast row's median correlation unchanged and lowers the tenth percentile on most of them:

| Cast | Tenth percentile, cue not held | Held, first trial | Held, on the arms' current cost rows |
|---|---|---|---|
| Big Wave | `0.478` | higher | `0.522` |
| Swordie | `0.774` | `0.33` | `0.332` |
| Zenoir | `0.682` | `0.33` | `0.329` |
| Theeder | `0.342` | lower | `0.308` |
| Guilty Cross | - | lower | - |

**What the comparison does instead.** The cast render holds each batch to the vsync of the frame's recorded time where its step track carries one ([ring cue timing](../../subsystems/audio/pcm-drive.md#a-ring-cue-keys-on-the-vsync-its-drain-ran-in)). The `cast_steps` channel, which runs the cast on a recording's own steps, delays each cue by retail's step on that arm ([ring cue timing](../../subsystems/audio/pcm-cast.md#a-ring-cue-keys-at-its-frames-end)). The `cast` channel, on the engine's steps, does not.

<a id="no-script-changes-the-bgm-word-inside-a-swaps-read"></a>

### The BGM word during a track swap's read

The swap poller's stage 6 latches the requested index of its own call
(`0x800247B4..0x800247C4`), so a sub-op `1` that changes the word after stage 2's
read plays the old score and reports the new one loaded, where the port starts
the newer word. Whether a script reaches that window is a property of the disc's
bytecode. `scene-formats/tests/bgm_swap_word_census_disc.rs` walks every scene MAN
record from each sub-op `1` along every control-flow path (both arms of each
conditional, the picker's table) and adds up the explicit waits, `WAIT_FRAMES`
targets and one per yield, at one vsync a frame, the shortest a frame can be. Ops
that block on other state only lengthen a path, so the sum is a lower bound.

Of 201 sites in 81 scenes, 71 reach another word with no wait between: all in a
scene's entry record, where both stores run in one VM frame, before the poller's
next call, and stage 2 reads the last one. None reaches a different word a frame
or more on inside the `66`-vsync read (`autorun_bgm_swap_latency.lua`: stage 6 at
`+66` / `+67`). Sub-op `9` re-runs its own PC while requested and loaded differ
(`0x801E0238`), so it waits the walk out. Grade `disassembly` (of the disc's
scripts). The walk cannot see two records each starting a track as separate
contexts; no such pair is known.

<a id="what-clears-the-drive-word-before-a-clip-ends"></a>

### The drive word before a clip ends

`0x8007BC20` reads `2` while a one-shot plays: the starter `FUN_8003D53C` stores it
(`0x8003D65C`) and the read callback's stop `FUN_8003EE00` zeroes it once the read
passes the clip's end sector (`0x8003DA90`, `0x8003EE2C`). The other way to zero it
is `FUN_8003ED04`, which mutes the CD input (`FUN_8003EE7C(0)`), zeroes the word
(`0x8003ED28`) and pauses the stream: the clip stops. Its callers are the starter
itself, the seek `FUN_8003EAE4` (`0x8003EB18`), the stream queue `FUN_8003DDA0`
(`0x8003DE28`), the loaders `FUN_8003E104` (`0x8003E234`) and `FUN_8003E800`
(`0x8003E850`), the mode resets `FUN_80015E90` / `FUN_80017714`, the debug menu and
PROT 0969.

In battle none of them lands on a sounding clip. The seek-ahead selector
`FUN_8004DA00` runs only while the word is `0` (`bne` at `0x8004DA14`). A summon
module seeks on an arm ahead of its head cue. The side-band applier `FUN_801F12D0`,
the battle's one stream loader, opens with `slti v0,v0,0x2` on the word
(`0x801F12E4`): while a clip sounds it stores stage `1` and returns, so its read
starts over from the base slot once the clip ends; its caller `FUN_801F17F8` runs it
only while the stage is up (`0x801F180C..0x801F181C`).

A PCSX-Redux Theeder cast (spell `0x82` from `party_basic_attack_vs_gobu_gobu`,
`cast-sequence.py --watch 0x8007BC20`) shows the word's life on that drive: the
selector's seeks (`0x8003EB78` then `0x8004DBA8`, vsyncs `278` and `428`), the
module's arm-1 seek (`0x801F6C5C`, `433`), the voice (`0x8003D65C`, `553`), and the
callback's stop (`0x8003EE2C`, `1386`): `833` vsyncs for the clip's `dur` of `807`,
with no store between. Mednafen shows the applier's hold itself: stepped frame by frame
from `theeder_summon_mid_cast` (`drive-timeline.py`), the word goes to `2` at `+229` and the cast
reaches `0x51` at `+1001` with the voice still sounding; the next turn's side-band stage stands at
`1` from there until the word drops at `+1060`, `831` vsyncs after it rose, and only then steps
(`2` a vsync later, through `6`). Both emulators hold the word about `25` vsyncs past the clip's
`dur`; with one clip measured, whether that is a constant start cost or proportional is not
separated, and the port holds `dur`. Grade `disassembly` + `capture`. Port:
`AudioState::battle_xa_busy_frames` (the word, `dur` vsyncs), the applier hold in
`World::tick_sideband_token`.


<a id="how-long-does-a-summons-seek-hold-its-voice"></a>

### Voice delay from a summon's seek

*Status:* resolved (on mednafen; the order by disassembly) - grade `disassembly` + `capture`

**Answer.** Two seeks are ahead of a summon's head cue, in an order the disassembly fixes: the
battle's seek-ahead selector `FUN_8004DA00` sends the drive to the caster's file once the
side-band stage `ctx[+0x276]` drops, and the module's seek arm polls the stage, then seeks to its
clip file with `FUN_8003EAE4` (`FUN_8005C160(2, ...)`, the `CdlSetloc`, then
`FUN_8005C034(0x15, ...)`, `CdlSeekL`, `0x8003EB50..0x8003EB6C`) and polls it on a later arm with
`FUN_8003F2B8(1)`, a bare `CdSync(1)` against `CdlComplete` (`jal 0x8005BE8C` at `0x8003F2FC`). No
constant is between them, so the hold is the drive's answer to the seek. Frame-stepped under
mednafen (`scripts/mednafen/drive-timeline.py`), every seek of the five summon states fits one rule,
`0.3` s plus a full-disc traverse a second, plus two vsyncs of logical seek, and the port runs it
([the seek before a summon's voice](../../subsystems/audio/pcm-drive.md#the-drive-holds-a-summons-voice),
`battle_cd_drive`). On it the cast channel places Theeder's, Swordie's, Gizam's, Nighto's and Orb's
voices within `3` vsyncs of mednafen's, and their arms within `2`
([both clocks, arm by arm](../../subsystems/audio/pcm-drive-late.md#where-a-voices-lateness-sits)). The `6.5` to `7.8`
vsyncs once read there were the recording's: it opened on the state's still, the frame displayed two
passes before its memory. From the cast's top the
band is retail's: a PCSX-Redux film of Theeder from `theeder_pre_cast_vs_gobu_gobu` runs `0x32`,
`0x33` and `0x34` `16`, `34` and `60` vsyncs on both sides, with the stage drop at `+106`, arm 1 at
`+110`, arm 3 at `+230` and the voice at `+231`.

PCSX-Redux is not a second drive model. Its `CdlSeekL` / `CdlSeekP` (`src/core/cdrom.cc`) complete
after `0x800` CPU cycles when the previous seek has finished and four sectors' read time otherwise,
whatever the distance, so its module poll waits `4` vsyncs where mednafen's rule holds `22` (Nova,
Freed) to `30` (Orb); mednafen's seek grows with the distance (`CalcSeekTime`). On Theeder the
two read arm 1's hold `1` vsync against `32`. The port keeps mednafen's rule, its one model of a
drive. No console has been timed: a console's seek is the one number that would move the rule, and
neither emulator is evidence about it, as for [a clip's start](#threads).

<a id="does-the-scores-calc-run-once-a-vsync-across-a-summon"></a>

### Score calc rate during a summon

*Status:* resolved - grade `capture` (mednafen, frame by frame) + `disassembly` (the lock)

The calc runs once a vsync except when the vblank lands inside a cue key-on, which costs it that vsync. `SsSeqCalc`
(`FUN_80062F98`) opens on the lock `0x801CD2B4`: set, it returns at once (`beq v0,v1,0x800631D8`
at `0x80062FCC`), so that vsync runs neither the flush `FUN_80065BAC` nor any score event, and no
later call makes it up. The one-shot cue key-on `FUN_80065034`, which the ring drainer runs from
the main loop, holds that lock from `0x800650A4` to `0x80065288` / `0x80065388`. Stepped frame by
frame from `theeder_summon_mid_cast` (`scripts/mednafen/drive-timeline.py`, whose `silent_index`
column is the flush's history index `_DAT_801CE204`, one step a flush), the index advances once a
vsync over `1079` vsyncs except at `+913` and `+919`, which are the vsyncs the ring drains cue
`0x18` and cue `0x27A` (arm `14` of the band, step `3`); the other seven cues of the run drain
without a loss. So whether a cue costs the score a calc is where the drainer's key-on falls
against the vblank, a matter of the frame's CPU time, and a lost calc lands every later score
event, and the flush of the notes the vsync before staged, one vsync late.

The emulators disagree on which drains straddle. On PCSX-Redux (`cast-sequence.py --calc-clock`
from `theeder_pre_cast_vs_gobu_gobu`, the calc's rows carrying the lock word and the flush index,
and the key-on's lock and free stores their own rows) all `1451` calcs of a Theeder cast enter
with the lock clear and step the index; the `22` key-ons hold the lock `1628` to `5421` cycles,
the nearest freeing it `41606` cycles before a vblank. The lock is the mechanism on both; the
losses are each emulator's frame cost.

The summon's duck does not move the keying. `seq-differential --duck START:FROM:TO` runs
`SsSeqSetVol` (`FUN_80064890`, which re-volumes the sounding notes through `FUN_80067E9C`) once a
vsync the level moves, as `FUN_8002657C` does, against the port's `Sequencer::set_master_vol`:
over track `2013` with ramps down to `0`, `60` and `90` every note keys on the same vsync on both
sides.

<a id="what-keyed-theeders-held-notes-apart"></a>

### Theeder's held notes

*Status:* resolved (one lost calc) - grade `capture` (the state's SPU against the replay's) + `disassembly` (the lock)

`theeder_summon_mid_cast` holds nine score voices. A replay of track `2013` from its top,
stopped where the state's sequencer is, holds the same nine, and seven of them are
`771` to `777` samples ahead of the state's, the render's own lead. The two others are the pad's
low notes (tone `0x8008`, pitches `0x272` and `0x1A2`), keyed together `813` vsyncs before the
state, and they differ from that lead by a vsync. The seven were all keyed in the last `97` vsyncs.

One calc lost between the two keyings explains this. The score's clock stops for a vsync while the
voices already sounding play on, and every later note comes a vsync late.
Replayed with one calc lost anywhere from `810` to `99` vsyncs back
(`legaia-engine pcm-retail --pass 0 --verbose --lost-calc N`), all nine voices stand `771` to `781`
samples ahead. Lost before the two low notes, the two stay off; lost at `95`, two of
the later seven go off instead. With it the plain track render's median correlation against the
recording rises from `0.455` to `0.621`, the rest being the duck and the cast, which that
render has not got.

The loss is the one [the calc's lock](#does-the-scores-calc-run-once-a-vsync-across-a-summon)
makes: a vblank inside a cue's key-on. Which cue of the fight's last `13` seconds took it is the
emulated frame's CPU time, which no state carries. The cast channel stands the
replay's held voices on the state's, so the row does not need it
([the held notes](../../subsystems/audio/pcm-cast.md#the-cast-channel-seats-the-scores-held-notes)).

The reading it replaces took each note's age from its voice's place in the tone. The pad loops
every `666` blocks, so an age read that way is good only to a loop
([falsified](../re-do-not-re-walk/audio.md#one-note-of-theeders-score-was-not-keyed-late-on-its-own)).

<a id="where-in-its-vsync-does-the-scores-calc-run"></a>

### Score calc position within the vsync

*Status:* resolved (the place and which vsyncs' rule; the vsyncs themselves are not predictable) - grade `disassembly` (the chain) + `capture` (PCSX-Redux cycle stamps, mednafen recordings)

The calc runs at one of two points in a vsync. `SsSeqCalc` is chained onto interrupt `0` behind libetc's vsync handler
(`FUN_80062D98`: `FUN_80060550`, then the word `0x8007A910`), and libetc's dispatcher
`FUN_8005FFFC` services pending bits in a loop. A vblank that enters through the exception vector
reaches the chain `16.6`k cycles in on PCSX-Redux, behind the BIOS's handlers; a vblank that lands
while the dispatcher is already looping on a CD interrupt is taken there within `1.6`k cycles. The
second happens only while a CD-XA clip plays, on about half its vsyncs in a Theeder cast, and on
mednafen it keys that vsync's notes about `31` samples ahead: the nine early flushes of
`zora_glare_petrify_pre`'s `cast` row, not a vsync of tick phase
([the sequencer's point in the vblank](../../subsystems/audio/pcm-cast-core.md#the-calcs-place-in-the-vblank)). Which
vsyncs is whether the vblank asserts inside a CD poll's service: a mednafen state stepped frame
by frame shows it on every early flush of Glare's and Theeder's casts and on none of the on-time
ones. The polls' phase against the vblank is independent from one vsync to the next (about `.28`
of a voiced span's vsyncs land in a poll), and even mednafen's own saved generator with a fitted
service time misses the next frame's interrupt by a median `2`k cycles, so neither the port nor its
oracle can say which vsyncs.

### A slot-8 monster bank that runs into the reverb work area

*Status:* resolved - grade `capture` (sound RAM of three states) + `disassembly` (the slot bases); the sound itself is not recorded

**Answer.** Retail has one 512 KiB sound RAM. A `monster.snd` bank in VAB slot `8` starts at
`0x6C810` (`FUN_800265E8`) and the reverb work area starts at `0x79020` (`mBASE` `0xF204`),
`0xC810` bytes on. Sixteen banks hold more sample bytes than that: monster ids `0x49..=0x4C`,
`0x86..=0x88`, `0x8B`, `0xA3`, `0xA5`, `0xA6`, `0xAA..=0xAC`, `0xB4` and `0xB5`, by `736` to
`7968` bytes. Slot `8` holds the largest id of a mixed formation. In such a fight the transfer
stores the bank's last bytes into the work area, the reverb network rewrites them, and a voice on
the bank's last sample reads the area from `0x79020` on, its own end block gone.

**Evidence.** Monster `0x86` is the larger id of three library states
(`battle_retockin_evil_shadow_fatal_decision_mid_cast`, `battle_retona_viguro_lv2_strike`,
`retona_viguro_v2_pre_thunder_break`). Its fourth sample starts at `0x750B0`, matches the disc
for `0x3F70` bytes of its `0x4250`, up to `0x79020`, and holds other bytes past it, different in
each state.

**Port.** The port parks the bank behind the BGM, so it carries the overlap instead of the
address: `Spu::overrun_into_work_area` stores the bytes past the reach into the reverb's work
buffer and marks the bank (`spu::ram::TailAlias`), a voice keyed in it reads the work area's bytes
once it passes the boundary, and the network's stores reach that view every step. The [cue
differential](../../subsystems/audio/differentials.md#battles) closes a sample's digest where it
enters the work area on both sides, and row `0x236` reads alike on the three states. No Mednafen
state of such a fight exists, so no recording has scored what the voice sounds there. Past the
area's end the port's read wraps inside the area, where the hardware's address wraps to the
bottom of RAM.

### A slot-7 monster bank under a slot-8 bank

*Status:* resolved - grade `capture` (sound RAM of a forced formation) + `disassembly` (the slot bases and the load order)

**Answer.** Slot `8`'s bank is stored over the tail of slot `7`'s. Slot `7`'s base is `0x65010` and
slot `8`'s `0x6C810`, `0x7800` bytes on (`FUN_800265E8`), and the battle loader streams slot `7`'s
bank first (`FUN_800520F0`, states `0` and `2`). Twenty-nine `monster.snd` banks hold more sample
bytes than `0x7800`. The smaller id's samples past that point play the larger id's bytes.

**Evidence.** `battle_town01_long_monster_bank_under_slot8_forced` is a fight of monsters `0x4A`
and `0x50`, forced by rewriting the formation row ahead of the battle's load. Bank `0x4A` holds
`0xCAF0` bytes. The state's sound RAM matches it on the disc for exactly `0x7800`, and from
`0x6C810` holds bank `0x50` to its last byte, so the third sample of slot `7` loses its second
half and the fourth all of it.

**Where it happens.** In no fight on the disc. Of the `746` formation rows with a monster in them,
`407` mix ids, and in none is the smaller id one of the twenty-nine. (Monster `0x86` is, but
always as the larger id.) A randomized or modded formation reaches it.

**A victory voice.** The results sequencer streams the pose's voice into slot `7` after both banks
are in. Four of the voice banks hold more than `0x7800` bytes, so the order turns round: the voice
is whole and slot `8`'s first samples are lost, with every monster already down.

**Port.** The two banks stand at the same distance in the port's sound RAM and are uploaded in
retail's order (`BgmTail::place_monsters`, `World::battle_monster_sound_banks`), so the later one
keeps the shared bytes on both hosts. The [cue
differential](../../subsystems/audio/differentials.md#battles) reads `140` of `140` cues alike on
the forced state, and `137` with the banks placed apart.
`engine-session/tests/monster_bank_overlap_disc.rs` pins both orders.

### Freed's reaction cues

**Question.** Retail keys the two reaction batches of Freed's cast (`0x8A`, voices `20..23`) on
vsyncs `1279` and `1353` of `freed_summon_mid_cast`; the engine's own clock keys them on `1278`
and `1351`. Is a cue rule missing?

**Answer: no, the gap is frame cost** (`capture`). Frame-stepped on mednafen
(`drive-timeline.py --vsync-steps-out`), the recording's own frame steps fed to the engine's
replay land both batches on `1279` and `1353`. One frame of the track sat `21` vsyncs over its
step in the module's own CD read. The engine's drive model already times that read, so the track
leaves the overrun out: with it counted twice the keys fall on `1284` and `1358`, and with every
overrun dropped on `1274` and `1348`.

On those steps the row reads `cast_steps` `0.994` and `cast_core_steps` `1.000`, its level
`+0.06` dB against `+0.11` on the engine's clock. What remains of the own-clock gap belongs to the
[derived frame cost](../../subsystems/engine/derived-frame-cost.md), not to the cue ring.
