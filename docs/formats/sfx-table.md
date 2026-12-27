# Sound-effect descriptor table

Every sound effect in the game is named by a small integer cue id, and each id
resolves to an 8-byte descriptor. The descriptor says which program and tone of
a VAB sound bank to play, how many SPU (sound chip) voices to spread the cue
over, and - through its category byte - **which of the open sound banks** the
cue keys. Ids `0x00..=0x63` live in a static table in the executable
`SCUS_942.54`; ids `>= 0x200` use the same row layout in a bank loaded at
runtime. This page covers the table, the routing from category to bank, and the
cue ring that carries ids to the voice programmer.

## At a glance

| | |
|---|---|
| Static table | `DAT_8006F198`, file offset `0x5F998` in `SCUS_942.54` |
| Index | `DAT_8006F198 + sound_id * 8` |
| Stride / count | 8 bytes, 100 descriptors (ids `0x00..=0x63`) |
| Runtime rows | ids `>= 0x200`: record 0 of the bundle at `_DAT_8007B8D0` |
| Readers | `FUN_800250D4` (per-actor trigger), `FUN_80016B6C` (plays the queued cues) |
| Parser | `legaia_game_tables::sfx_table` (`crates/game-tables/src/sfx_table.rs`) |
| CLI | `asset sfx-table <SCUS> [--json]` |
| Confidence | Confirmed - disc parse is byte-identical to the same window in live save-state RAM |

```mermaid
flowchart LR
    P["producers: field op 0x36, motion op 0x09, move op 0x1D, FUN_8004FCC8"] --> R["cue ring DAT_8007B6D8 (4 slots)"]
    R --> D["drainer FUN_80016B6C"]
    D -->|"id < 0x200"| T["static table DAT_8006F198"]
    D -->|"id >= 0x200"| B["bundle record 0 (_DAT_8007B8D0)"]
    T --> C["+4 category"]
    B --> C
    C --> M["mixer record 0x80091508 + cat*12"]
    M -->|"+0xB enable = 0"| S["silent"]
    M -->|"+8 VAB slot"| V["FUN_80065034: key voices"]
```

<a id="table-base--record-layout"></a>

## Table base and record layout

| Offset | Size | Name | Meaning | Confidence |
|---|---|---|---|---|
| `+0` | u8 | `p` | program / VAG index - selects the bank's program-attr entry | Confirmed |
| `+1` | u8 | `t` | tone / ADSR-region base; voice `i` of a multi-voice cue uses region `t + i` | Confirmed |
| `+2` | u8 | `l` | note for the voice (as in MIDI, mostly near `60`) | Confirmed |
| `+3` | u8 | `n` | low 5 bits = **voice count**; bit `0x20` = sustained / continuous | Confirmed |
| `+4` | u8 | `id` | category: selects the 12-byte mixer record, and through its `+8` the VAB slot | Confirmed |
| `+5..7` | 3 | - | zero across the whole table; no observed reader | Confirmed (zero) |

The field names are the original ones, from the debug format string
`"setbl p:%d t:%d l:%d n:%d id:%d"`.

The readers test `sound_id < 0x200`, but the table is smaller than that bound.
Only ids `0x00..=0x63` are descriptors (all populated: voice count `1..=3`,
trailing bytes zero). Id `0x64` onward is unrelated rodata, starting with the
`\PSX.EXE` dev-path string.

<a id="ids--0x200-come-from-the-current-bundles-record-0"></a>

<a id="ids--0x200-come-from-the-current-bundles-record-0"></a>

### Ids `0x200` and above

For ids `≥ 0x200` both readers use the current bundle at `_DAT_8007B8D0`:

```text
id <  0x200:  desc = DAT_8006F198 + id*8              ; the static table
id >= 0x200:  desc = _DAT_8007B8D0 + offsets[0]       ; the bundle's record 0
                     + (id - 0x200)*8
```

`FUN_800250D4` (`0x800250F4..0x8002514C`): `slti v0,a2,0x200` picks the arm; the
`>= 0x200` side loads `0x8007B8D0`, applies the bundle header's `+0x02` word to
reach `offsets[0]`, and adds `(id - 0x200) * 8`. `FUN_80016B6C`
(`0x80016C24..0x80016CB0`) does the same, then prints the `setbl` line with `+0..+4`. The row layout is the one above.

The slot holds whatever loaded last:

| Context | Bundle | Set by |
|---|---|---|
| Field | the scene's own prescript bundle, record 0 (per scene: jou reserves 96 rows and fills 40, `rugi` has 21) | `FUN_8001F7C0` at `0x8001F864`, on every field load |
| Battle | `bse.dat` ([`bse-dat.md`](bse-dat.md)) | `FUN_8001FA88`; its single caller on the disc is `0x80051A3C` in battle init `FUN_800513F0`, so it loads per battle, not at boot |
| Slot machine | the overlay's own `efect.dat` (extraction 1199) | overlay init |
| Muscle Dome arena | extraction 542; its category-3 rows use the arena's slot-3 side bank | overlay init ([`minigame-muscle-dome.md`](../subsystems/minigame-muscle-dome.md#the-tally-cues-key-the-arenas-own-bank)) |

The field bank is neither `bse.dat` nor a `.dpk` / `monster.snd`; why record 0 must not be started as a move-VM effect is in
[`field-ambient-fx.md`](../subsystems/field-ambient-fx.md#the-master-ambient-record-0---the-per-scene-sfx-descriptor-bank).

In battle the category column is not static. Before enqueueing a cue, the battle
cue router `FUN_8004FE5C` overwrites byte `+4` of `record[cue_id - 0x200]` from
a per-actor byte, reaching the bank through `gp+0x678` (the record-table pointer
`FUN_8001FA88` saved at load). A live cue's VAB slot is chosen by the actor that
fired it; the authored category is a default. See
[`bse-dat.md`](bse-dat.md#row-index--cue-id--0x200-and-4-is-rewritten-per-cue).

## Consumers

- `FUN_800250D4(sound_id, voice)` - the per-actor SFX trigger, from the
  actor tick `FUN_80021DF4`. Uses only the voice count (`n & 0x1F`) and
  `SpuKeyOn`s (`FUN_800653C8`) that many consecutive voices.
- `FUN_80016B6C` - the per-frame cue-ring drainer. For each ready cue it
  programs `voice_count` voices via `FUN_80065034` (similar to libsnd's `SpuSetVoiceAttr`), passing program (`+0`), region (`+1` `+ i`),
  attr (`+2`) and the VAB slot for the category (`+4`).

The SPU programming below `FUN_80065034` is libsnd; the engine has its own SPU
and ports the static data and the routing.

<a id="the-ring-is-two-arrays-aged-by-one-function-and-drained-by-another"></a>

### Cue ring

`DAT_8007B6D8[4]` holds `i16` cue ids; its sibling `DAT_8007C338[4]` holds a
`u32` **countdown in vsyncs** per slot. The per-frame mode handlers run
`FUN_8001698C` → `FUN_80016444` → `FUN_80016B6C` in that order.

| Step | Function | What it does |
|---|---|---|
| Count down | `FUN_8001698C` (`0x80016AF4..0x80016B54`) | timer zero: clear the id to `-1`. Otherwise subtract the adaptive frame step `DAT_1F800393`, floored at zero (retail stores the difference, then overwrites a negative with zero, so a slot cannot skip past zero) |
| Produce | `FUN_80035B50(id)` | write `id` + `timer = 0` into slot `gp+0x158`, store that slot in `gp+0x15A`, and move the cursor to the next slot; no free-slot search |
| | `FUN_80035BAC(delay)` | write the countdown of the last slot written |
| | `FUN_80035BD0(id)` | overwrite the cue in the last slot written and set its countdown to zero; the cursor does not move |
| Play | `FUN_80016B6C` (`0x80016BF8`) | a slot is played only when its timer is **zero** and its id is `>= 0` |

The drain sits behind a gate the age does not: `FUN_80016B6C` walks no slot
on a frame whose side-band request and acknowledge words differ
(`bne v1,v0,0x80016EA4` at `0x80016BD4`), which is every frame of a side-band
bank load ([`audio/bgm-swap.md`](../subsystems/audio/bgm-swap.md#the-side-band-slots-walk)). The
next frame's ager still clears a slot whose countdown reads zero, so a cue that
comes due behind the gate is dropped, not deferred; one still counting down
plays if the load ends first. Port: `SfxScheduler::hold_ring_drain`, raised
through `SfxRingOp::HoldDrain` on each frame the world's pair is apart, and
held against the drainer by `retail-exec`'s `sfx_drain`.

A scene load loses cues the same way. The field init (mode `2`) neither ages nor
drains the ring, and the first field frame ages it before it drains, so a cue a
load-time prologue pushes with no countdown is cleared unheard. A write watch on
the ring over the door into `jouine` shows `0x20C` stored during the load, cleared
by the ager on the first field frame, and no voice keyed. One pushed with a
countdown survives the load. Port: `World::settle_load_cues`.

The contract is a one-shot scheduled delay, not a queue. The countdown is in
vsyncs (at the field cadence floor of 2, `timer = 4` plays after two game
ticks), and with four slots a fifth pending cue replaces one.

Port: `legaia_engine_audio::sfx_ring` (`SfxCueRing::push_cue` /
`set_last_delay` / `replace_last`). The scheduler's `enqueue` is a delay queue of the port without a size limit and does not correspond to `FUN_80035B50`.

<a id="the-ring-value-is-the-descriptor-index"></a>

### Ring values

`FUN_80016B6C` indexes `&DAT_8006F198 + ring_value * 8` directly, so the value in the ring is the table index. Overlay code often does not use the dispatcher `FUN_8004FCC8` (which stores `id - 1` for `id < 0x40`) and writes the
ring itself: the Baka Fighter overlay's cues are plain
`_DAT_8007b6d8 = 9` / `0x20` / `0x21` / `0x37` stores
([`minigame-baka-fighter.md`](../subsystems/minigame-baka-fighter.md#sound)).

`0x20` confirm / `0x21` cursor / `0x23` disabled-row buzz / `0x37` cancel are the
**shared UI** cues, which the duel also uses. The kind-4 list code in SCUS, `FUN_80032A44`, writes them (`li a2,0x21` at `0x80032b9c`, `li a1,0x20` at
`0x80032d24`, `li a1,0x23` at `0x80032d0c`, `li a2,0x37` at `0x80032d74`), but it
has one caller, the widget walk's kind dispatch at `0x800323AC`. The pause menu's
own rows are paged by the menu overlay's picker `FUN_801D688C` (21 callers in PROT
0899), which queues **`0x36`** for Cross (`0x801D68C8`), `0x37` for Circle and `0x21` for a step.
A screen that accepts the row overwrites the ring's last slot through
`FUN_80035BD0`, `0x20` for most and `0x23` for a refusal; the root picker
`FUN_801D6B20` does so only for Load and Save, so its rows from Items to Options play `0x36`. A test in retail gives the same: root Items `0x36`, then the
Items window's Use `0x36` overwritten by `0x20`.

<a id="the-fields-producers-op-0x36-and-the-motion-vms-op-0x09"></a>

### Field cues: op `0x36` and motion op `0x09`

Two field scripts reach `FUN_80035B50`, passing the cue id straight from their
bytecode. A third producer, the move VM running a scene's ambient effect parts,
stores into slot 3 directly.

| Source | Called at | Argument |
|---|---|---|
| field VM op `0x36`, `word0 = 0x8000` (sub `0`) | `jal 0x80035B50` at `0x801E0348` (PROT 0897) | `a0 = (s16)word1` |
| field VM op `0x36`, `word0 = 0x8004` (sub `4`) | `jal 0x80035BAC` at `0x801E03D8` | `a0 = (s16)word1`, the countdown in vsyncs |
| motion VM (`FUN_80038158`) op `0x09` `[09 lo hi]` | `jal 0x80035B50` at `0x80039178` | `a0 = (s16)(lo + (hi << 8))` |
| move VM (`FUN_80023070`) op `0x1D` `[1D v1]`, an ambient effect script's part | `sh v0,-0x4922(at)` at `0x80023688`: a store into slot 3 (`DAT_8007B6DE`), without the cursor and countdown | `v1`, the cue id |

Sub `0` runs only when no side-band request is pending (`_DAT_8007BABC == _DAT_8007BAA0`, `0x801E032C..0x801E0340`); otherwise the
script halts at PC. Scripts pair the subs as `36 00 80 <id>` then
`36 04 80 <delay>`, so the delay applies to the cue that was just queued.

In an idle `kor5` state, the only cues come from the move VM: a three-voice cue every 63 vsyncs, stored at `0x80023688` and played two vsyncs later.

The field scripts on the disc (`asset field-op-census --only 36`) have 3 828 uses of sub `0` and 2 690 of sub `4` in 133 scripts. Static ids are in `0x0E..=0x47`, all of them category-`6` or category-`0` rows (`0x2C`, `0x29`, `0x2D`, `0x2A` are the most frequent); per-scene ids are in `0x200..=0x25F`. `rugi` alone has 587 uses; `opdeene`'s cutscene timeline plays `0x2A` and `0x29` with no input.

Port: each call queues a `legaia_engine_system::sound_state::SfxRingOp`
(`World::take_sfx_ring_ops`). The native `BootSession` and the play page copy these to their `SfxScheduler`'s ring every tick. Ids in the ring do not go through `classify_cue`. A per-scene id uses the row from `World::runtime_sfx_descriptor` and the bank given by that row's `+4`, with no other bank as a substitute. The ring ages by the vsyncs one host tick spans.

<a id="voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7"></a>

### Voice allocation

`FUN_80016B6C` has two loops with separate voice ranges.

| Branch | Voices | State |
|---|---|---|
| One-shot (`flags & 0x20 == 0`) | `23 - cursor`, descending | rolling cursor `gp+0x4BC`, wrapped when it *exceeds* the limit (so the limit value is used). Limit `3`, or `1` in game modes `3` and `0x17` |
| Sustained (`flags & 0x20`) | `7 .. 7 + count - 1`, ascending | held count `gp+0x5D0`; the previous run is released first; the cue's ring id latches into `gp+0x40C` ([the funnels drop a repeat against it](#a-held-sustained-cue-drops-its-repeat)) |

- A one-shot stops each voice (`FUN_800653C8`) just before reprogramming it
  (`0x80016D38`, then `FUN_80065034` at `0x80016D94`). The stop raises the voice's KOFF
  bit and clears its pending KON (`FUN_80067480`), and nothing reaches the chip before
  the flush, so a voice that is used twice in one cue plays the last tone, or is only stopped if that tone does not exist. Under the field's limit of `1` a four-voice row lands on voices 23 and 22
  twice; `jouina`'s row `0x214` (program 0, tone 9, four voices, past the program's
  tones from the third) keys nothing in retail. The port resolves the passes first
  and keys after (`SfxBank::play_entry`).
- The sustained held-count write is inside the key-on loop, so a sustained cue
  with voice count zero releases the old run but leaves `gp+0x5D0` unchanged.
  The port's `SfxBank::play_descriptor` does the same for a per-scene row.
- The static table has 100 rows, but the drainer indexes it for every id below
  `0x200`, so an id past row `99` keys whatever the bytes after the table read
  (199 of those 412 rows carry a voice count). No shipped producer is known to
  push one; the port keys nothing for it.
- One-shots sit at the top of the voice file, away from the sequencer's
  ascending first-idle scan. A cue is never dropped for want of an idle voice:
  the fifth hit in battle re-keys voice 23 and cuts the first.
- The key-on rewrites the voice's libsnd note record (`+0x10 = 0x21`), so the note-off of the earlier sequencer note no longer applies to this voice.
- While `_DAT_8007BA88` is non-zero every cue is forced onto channel `6`. The
  swap poller raises it when a side-band load into slot 6 lands (`0x80024B04`),
  and only the side-band teardown lowers it
  ([`audio/sfx.md`](../subsystems/audio/sfx.md#a-slot-6-side-band-bank-takes-every-cue)).
- A sustained run loops until something keys it off: the next sustained cue,
  or the teardown `FUN_80017910`, which the mode init and the battle anim
  commit call
  ([`audio/sfx.md`](../subsystems/audio/sfx.md#sustained-cues-loop-until-the-teardown-releases-them)).

<a id="a-held-sustained-cue-drops-its-repeat"></a>

A held sustained cue drops its repeat. The drainer stores the sustained cue's
ring id in `gp+0x40C` (`0x8007B724`, `sw s0,0x40c(gp)` at `0x80016DC8`, before the voices are started), and two functions that queue battle sounds read it. `FUN_8004FE5C` compares it with `id - 1` for ids below `0x48` and with `id + 0x19C` for higher ones (`0x80050038`, `0x8004FF50`);
`FUN_8004FCC8` does the same with the limit `0x40` (`0x8004FDF4`, `0x8004FDAC`). If they are equal, nothing is written to the ring, the cursor or the category. The value stays until the next sustained cue, or until `FUN_80017910` writes `-1`, however long the voice sounds. A walk clip starts again in every cycle and requests its sounds again. Because of this test, Nova's Scythe Wind walk (cue `0xB7`, per-scene row `0x253`) starts its sound once although its cursor `+0x1F6` moves twice (`tunnelb_nova_pre_scythe_wind`). `FUN_80035B50`, which scripts use, has no such test. Port:
`SfxRingOp::PushUnlessSustained`, `SfxBank::latch_sustained_cue`.

So which pushes of a sustained cue sound depends on which commits fall between them. A
summon that knocks down three monsters rings `0x27A` on each knockdown: the second push
comes while the first still holds the word and is dropped, and the third comes after the
first victim's hand-off to idle tore the run down, and keys
([audio](../subsystems/audio/sfx.md#a-reactions-commits-release-the-run)).

Port: `legaia_engine_audio::SfxBank` carries the cursor, limit and held count
(`set_field_family` selects the limit, called per tick from the world's mode);
the sequencer drops a note whose voice was re-keyed under it
(`Voice::key_on_count`).

<a id="a-cue-names-its-tone-by-index-not-by-key-range"></a>

### Tone selection

`FUN_80065034` receives the descriptor's fields directly - program `+0`,
tone `+1` (`+ i` for voice `i`), note attr `+2` - so the tone is an explicit
index into the program's tone list. A sequencer NoteOn instead looks up which
tone's `min..=max` key range contains the note. Several retail cues have a note
outside their tone's window (menu cancel `0x37` is program 0 / tone 5 / note 64
against a `[65,65]` window, disc-measured), so a lookup by key range gives silence. The engine has both shapes:
[`VabBank::play_tone`](../../crates/engine-audio/src/vab_bind.rs) (explicit
index, SFX) and `play_note` (key range, sequencer).

## Category routing

### The mixer record

Each category has a 12-byte mixer record at `0x80091508 + category * 12`:

| Offset | Field |
|---|---|
| `+0` | `VabHdr` pointer (the slot's header buffer) |
| `+8` | **VAB slot id**, the second argument to `FUN_80065034` |
| `+0xB` | enable byte; with zero the cue is skipped |

`DAT_80091510` and `DAT_80091513` are record 0's `+8` and `+0xB`; they are not separate byte arrays.

``+8` is a bank id.
`FUN_80065034`` passes it to `FUN_80068b98`, which refuses it unless it is `< 0x10` and the bank's open byte `_DAT_801CE368[id] == 1`, then repoints
the libsnd current-bank globals at that slot:
`_DAT_801ce33c` (VAB-header base), `_DAT_801ce334` (`ProgAtr` at `+0x20`, stride `0x10`), `_DAT_801ce340` (`VagAtr` at `+0x820`, stride `0x20`).
The sequencer uses the same globals, so a save state made after a BGM note shows the music bank there. A cue still uses the bank of its own record.

`FUN_8001D424` (sound-system init, from boot init `FUN_80015E90`) builds the 16
records: it clears `+0` / `+9` / `+0xB` and writes **`+8 = record index`**
(`sb a3,0x8(t0)` with `addiu t0,t0,0xc`, `0x8001D68C`). The category is
therefore the slot number, set by the initialiser, and every record in every catalogued save state agrees (`+8 == N`, `+0` == slot `N`'s `VabHdr`).

<a id="category-is-a-bank-selector-and-four-banks-are-open-at-once"></a>

### Bank selection

| Category | Descriptors | Bank it keys |
|---|---|---|
| `0` | 16 | Slot-0 system bank = **PROT 0868**. Shared UI cues (`0x1A`, `0x20`, `0x21`, `0x23`, `0x37`) |
| `2` | 53 | Slot-2 class-2 bank = **PROT 0869** (`0875` when `DAT_8007BD11 == 4`). Battle / duel (`0x09`, `0x4C`) |
| `6` | 30 | Slot-6 field bank = **PROT 0876**. Field script cues (`0x2E`, `0x2F`) and the rest of the field / player set |
| `11` | 1 | Slot-11 battle-reward bank = **PROT 0889**. The single cue `0x50` |

The other open slots carry no descriptors. Slots `1` and `3` hold **variable**
banks - the scene's current BGM bank and a script-selected side-band bank, both
refilled by `FUN_800243F0`. Slots `7` / `8` hold the battle's two `monster.snd`
banks. The scene's music VAB is in slot 1, which no descriptor uses.

Evidence for the pins:

- PROT 0868 is a byte match: in a field save state, the slot-0 `VagAtr` program-0 page (512 bytes) is identical to extraction 0868 at VAB offset `+4`, and
  the header's `ps = 5` matches. (Its CDNAME label reads `battle_data` and
  0869's `monster_data`; labels are only hints.)
- PROT 0876 has 30 VAGs for the 30 category-`6` descriptors and uses program slots `1..=7`, and 29 of the 30 descriptors use one of these programs.
- PROT 0889 is a one-program bank whose only used `ProgAtr` slot is 10, the program of cue `0x50`, with 2 voices for 2 tones. Its loader `FUN_8004E568` also plays `0x50`.
- PROT 0875 as the other bank for slot 2: descriptors `0x40` / `0x41` use program 10, which 0869 does not have and 0875 does. It is used when Terra is in party slot 1. Port: `SharedRegionBank::CLASS2_ALT`, chosen by
  `World::sync_sfx_residency`.
- Slots 6 and 1 are byte-pinned: in a catalogued field state the live header
  buffers match extraction 0876 and (for that state's track) 0998 exactly over
  all 218 stream-carried VABs (the `scene_vab_stream`
  entries), once the runtime-written `ProgAtr +8..0xF` words are
  excluded. For a `music_01`-scene state the live slot-1 bank equals disc PROT
  1004 at offset `+4` in the same way. Across catalogued captures the slot-1
  bank is 13 distinct VABs (used-program counts `1..=16`).

<a id="which-prot-entry-reaches-which-slot"></a>

### PROT entries and slots

Two calls load a bank into a slot. `FUN_8001FC00(raw_toc_index, category, buf, append, len)` reads the entry into a temporary buffer, and **`FUN_8001E54C(category, buf, len)`** installs it. The second uses the same mixer record (`0x80091508 + category*12`), takes the header buffer from `+0` and the VAB slot from `+8`, and goes through the chunks:
chunk type `1` / `3` goes to `FUN_8002630C` → `FUN_80068D34` (`SsVabOpenHead`,
sticky, SPU address from the per-slot table at `0x800917B0`) → `FUN_80069170`
(`SsVabTransBody`). Raw TOC indices run two above extraction indices
([numbering](cdname.md#numbering-space)).

| Slot | Bank | Loaded by |
|---|---|---|
| `0` | PROT 0868 | resident system bank |
| `1` | the scene's BGM bank (`music_01`, variable) | `FUN_800243F0`, index `*(0x8007BC64) + id - 2000` |
| `2` | PROT 0869 (raw `0x367`), `0875` (raw `0x36D`) alternate | battle scene loader `FUN_800520F0` (`a1 = 2`), Baka init `FUN_801CF00C` |
| `2` | a minigame's own bank: PROT 1197 (fishing), 1198 (slot machine), 1231 (dance) | overlay inits at `0x801CF29C` (PROT 0972), `0x801CF064` (0975), `0x801CF428` (0980) |
| `3` | a `vab_01` side-band bank (variable) | `FUN_800243F0`, index `*(0x8007BBE4) + id - 2000` from `_DAT_8007BABC` |
| `6` | PROT 0876 (raw `0x36E`) | field init `FUN_801D6704` |
| `7` / `8` | the two `monster.snd` banks | `FUN_8003E104` + `FUN_8001E54C(7\|8, …)` from `FUN_800520F0` |
| `11` | PROT 0889 (raw `0x37B`) | battle-end reward resolution `FUN_8004E568` |
| `10` | raw `0x428` then `0x422`, over slot 0's SPU base | field init `FUN_801D6704` `0x801D71A0..0x801D7274`, only while `*(0x8007BAC8) == 0x814` and the flag `0x8007B9B8` is clear |

Slot `5` (slot 1's alias) takes the minigames' music banks (arena `0x3F8`, Baka
`0x415`, dance `0x41A`, fishing `0x3EF` / `0x3F9`, battle intro `0x36F` plus an
index). Slot `3` also takes the arena's and the debug menu's side banks. They all use the same two calls.

<a id="the-side-band-bank-a-field-script-selects"></a>

### Side-band bank (slot 3)

A per-scene runtime row names category `3`. Op `0x36` sub `1` picks which
`vab_01` bank fills that slot: the script stores a request id into
`_DAT_8007BABC`, and `FUN_800243F0`'s second streaming slot resolves it at
`0x800248B4..0x8002494C`. The arms run in sequence, later ones overwriting
earlier ones:

| Request id | PROT raw index | Slot |
|---|---|---|
| `< 1000` | `*(0x8007BBE4) + 2` | `3` |
| `1000..=1999` | `*(0x8007BBE4) + 2` | `6` |
| `2000..=2999` | `*(0x8007BBE4) + id - 2000` | `3` |
| `>= 3000` | `*(0x8007BBE4) + id - 3000` | `6` |
| `0x1000` | none: the request is only acknowledged, and nothing is loaded | - |

The code for the first two rows first computes a bank of the scene (`*(0x80084540) + id` and `+ id - 1000`), but the test for `id < 2000` at `0x80024938` then replaces the index with `vab_01 + 2`, so only the choice of slot remains.
`*(0x8007BBE4)` reads `1072` (CDNAME `#define vab_01 1072`, the raw index) in
every catalogued mednafen state checked, so `town01`'s request `2002` streams
extraction entry `1072`. The field overlay sets the request to `8` (`0x801D6880`), which gives the same entry. Of the disc's 275 sub-`1`
operands, 248 are `2000..=2999`, 21 are `>= 3000` and 6 are `0x1000`.

Port: `legaia_engine_core::world::side_band_bank_for_request`. In field modes, the port loads the bank into the free end of the BGM region with `legaia_engine_audio::bgm_tail` ([`audio/sfx.md`](../subsystems/audio/sfx.md#the-banks-that-borrow-the-bgm-regions-tail)).
A slot-6 side-band bank is staged in the shared slot-2 / slot-6 region instead.

## Slot residency

<a id="the-slots-are-aliased-in-pairs"></a>

### Shared sound RAM

`FUN_8001D424` gives each mixer record a header buffer, and four pairs of records share one: records `0`/`10`, `1`/`5`, `2`/`6`, `8`/`11`.
`FUN_800265E8` installs the per-slot SPU addresses at `0x800917B0`:

| Slot | SPU base | Gap to the next base | Bank's VAG bodies |
|---|---|---|---|
| `0` / `10` | `0x1010` | 61 440 | PROT 0868 - 59 136 |
| `1` / `5` | `0x10010` | 143 360 | current BGM bank |
| `2` / `6` | `0x33010` | 184 320 | PROT 0869 - 188 128 / PROT 0876 - 174 192 |
| `3` | `0x60010` | 20 480 | side-band bank |
| `4` / `7` | `0x65010` | 30 720 | `monster.snd` bank A |
| `8` | `0x6C810` | 10 240 | `monster.snd` bank B |
| `11` | `0x6F010` | 69 616 | PROT 0889 - 19 344 |

The **field bank (slot 6) and the class-2 battle bank (slot 2) are one physical
bank** used by two categories in two modes; they are never resident together,
and neither are BGM slot 1 and its alias 5. The gaps are allocation, not
enforcement: a bank larger than its gap overruns the next base, which is legal
while that neighbour is closed. PROT 0869 is 3 808 bytes larger than the gap
below slot 3, and the largest `music_01` bank is nearly three times slot 1's
gap.

The per-bank open-state array `_DAT_801CE368` (`0` free, `1` open) has two patterns in the catalogued save states:

| Game mode | Slots open |
|---|---|
| `1` / `2` / `3` / `0x11` (field family) | `0`, `1`, `3`, `6` (+ `5`) |
| `0x0F` (battle) | `0`, `1`, `2`, `7` (+ `5`, `8`) |

Slot 2 is never open in the field and slot 6 never in battle. Slot 11 is not open in any of them, because the bank for the battle reward is loaded later than the point at which these states were made.

<a id="one-region-per-mode-slot-2-and-slot-6"></a>

### Slots 2 and 6

Every mode's initialiser loads its own bank into the shared region. A flag, called the latch below (`0x8007BAFC`, also addressed as `gp+0x7E4`), shows whether the field bank is loaded. Read off every `FUN_8001FC00` / `FUN_8001E54C` pair, every
`FUN_8001FF58` (VAB close) call, and the latch's three writers:

| Step | Site | Slots 2 / 6 |
|---|---|---|
| field init | `FUN_801D6704` `0x801D684C..0x801D68B8`, `0x801D6FF4..0x801D7048` (PROT 0897) | closes `2`, `7`, `8`, `11`; loads PROT 0876 into `6` and sets the flag, only if the flag is clear |
| battle mode init | `FUN_8001DCF8` `0x8001DF74..0x8001DFC0`, next mode `0x14` | closes `6` and `3`, clears the flag |
| battle scene loader | `FUN_800520F0` `0x80052378..0x800523AC` | loads PROT 0869 (or 0875) into `2` |
| minigame warp | `FUN_80025980` `0x800259A4` (`sw zero,0x7e4(gp)`) | clears the flag, closes nothing |
| minigame overlay init | table above | loads the minigame's bank into `2` |
| side-band release | `FUN_801D8450` (field-VM op `0x36` sub `3`) | closes `6`, clears the flag |
| side-band request `>= 3000` | `FUN_800243F0` | loads a `vab_01` bank into `6`, does not change the flag |

```mermaid
stateDiagram-v2
    [*] --> Field
    Field: slot 6 open (PROT 0876), flag set
    Battle: slot 2 open (PROT 0869 / 0875), slot 6 closed
    Minigame: slot 2 = minigame bank, slot 6 header stale
    Closed: slot 6 closed, flag clear
    Field --> Field: scene change, no reload
    Field --> Battle: mode 0x14 init closes 6 and 3
    Battle --> Field: field init reloads 0876
    Field --> Minigame: warp clears latch, overlay loads slot 2
    Minigame --> Field: field init reloads 0876
    Field --> Closed: op 0x36 sub 3
    Closed --> Field: next field init
```

The field bank survives a field-to-field scene change without a reload, comes
back on the first field init after a battle, minigame or teardown, and is gone
between a teardown and that next init. The world map is the field overlay's own
subsystem and takes the same init.

A closed slot is **silent**, not rerouted. The code that plays the queue tests the mixer record's `+0xB` enable byte and skips the cue when it is zero (`lb v0,0xb(v1)` /
`beq v0,zero` at `0x80016CE4..0x80016CEC`), and `FUN_8001FF58` sets that byte to zero when it closes a slot. A category-6 cue in battle and a category-2 cue in the field make no
sound. For the same reason `FUN_80035BD0(0)`, which the field and menu overlays call before they queue a cue, cancels the last cue in those modes: descriptor `0x00` is category 2.

The battle mode init's close arm is keyed on the **mode word**, not its
argument: `FUN_8001DCF8` reads `0x8007B83C` and runs the arm only when it holds
`0x14` (`0x8001DF74..0x8001DF80`). A minigame overlay calls it under `0x18`, so
the arm is skipped; after the overlay's own slot-2 load, both slots are enabled
over the one region, with slot 6's header (PROT 0876's) over slot 2's samples.
Retail captures show this ([audio.md](../subsystems/audio/sfx.md#retail-capture-of-the-slot-2--slot-6-residency)):

- Baka Fighter has this old header in slot 6 as soon as the overlay is loaded.
- The Muscle Dome hub (mode `0x19`) has slot 2 **closed** and slot 6 open with PROT 0876, the field bank that was loaded before the warp.
- A Muscle Dome round is an ordinary battle, entered by the arena's store of
  mode word `0x14` (`0x801D15B8`, PROT 0977,
  [minigame-muscle-dome.md](../subsystems/minigame-muscle-dome.md#what-ends-a-leg-a-knockout-and-nothing-else)).
  A capture shows it taking the battle arm: slots 6 and 3 closed, PROT 0869
  staged into slot 2.
- The dance's PROT 1231 (234 400 bytes of samples) continues past slot 3's base, which works while slot 3 is closed.

Port: `legaia_engine_core::world::World::sync_sfx_residency` follows the flag, which slots are open (`SfxBankResidency::slot_open`) and which bank is in the region, whenever the world's mode changes; op `0x36` sub `3` calls `World::release_field_audio`.
Every tick, `AudioDirector::sync_shared_region` loads the right bank into the region, above the slot-0 bank in the memory reserved for SFX. A cue is played from its own slot or not at all. Known differences from retail:

- The port's Muscle Dome mode is a single fight and is treated as a battle; there is no hub mode.
- When a slot is open but its samples were replaced (`SfxBankResidency::stale_open_slot`, slot 6 in a minigame), the port plays nothing for its cues, while retail plays wrong samples.
- The dance's bank does not fit the port's window. The overflow goes in the BGM
  region's free tail (`spu_layout::upload_shared_region_spilled`; a voice
  addresses each sample on its own, so a bank need not be contiguous). The tail
  half is a `BgmTail` borrower: a track that reaches it drops the bank, and the
  director re-stages it once the free tail has moved.

<a id="spu-budget---both-banks-in-one-region"></a>

### SPU budget

The port has the slot-0 bank and the bank of the shared region in one reserved SFX region; the BGM region is the rest of the 512 KiB. The largest bank that is loaded completely is PROT 0869; PROT 0876 (174 192), 1197 (52 928) and 1198
(101 504) fit under it, and the dance's 1231 (234 400) spills as above.

| | Bytes |
|---|---|
| PROT 0868 VAG bodies | 59 136 |
| PROT 0869 VAG bodies | 188 128 |
| Reserved SFX region (`SFX_BANK_SPU_BYTES`) | 249 856 (`0x3D000`) |
| BGM region (512 KiB − `0x1000` scratch − the above) | 270 336 |
| Largest scene BGM VAB on the disc that is played as BGM | 269 632 |

Every VAG in both banks is a multiple of the 16-byte ADPCM block, so no space is lost between samples and 2 592 bytes stay free. The figure is tight
on both sides: `0x3E000` drops the BGM region to 266 240 and silences music,
and one step smaller does not fit slot 0 plus PROT 0869. Both hosts use the
same constant. Retail avoids the sum because slot 6 shares slot 2's base
([above](#the-slots-are-aliased-in-pairs)).

<a id="the-ui-cues-and-the-two-program-0-key-maps"></a>

## UI cues and program-0 key maps

<a id="the-ui-cues-live-in-program-0-of-the-class-2-bank"></a>
<a id="the-class-2-sound-bank-prot-0869"></a>

Program `0` of both PROT 0868 and PROT 0869 is a purpose-built SFX key map: one
VAG per semitone with single-note windows `min == max == 60 + i`. In 0869 the
UI descriptors' note bytes line up 1:1 (`0x20` → tone 0 / note 60, `0x21` →
tone 1 / note 61, `0x23` → tone 3 / note 63, `0x09` → tone 9 / note 69); `0x37`
is the exception (tone 5, note 64, window `[65,65]`).

- Which bank a UI cue keys. `0x20` / `0x21` / `0x23` / `0x37` are category
  `0`, so the field menu keys them in **PROT 0868**. The class-2 copy in 0869
  is the one minigame overlays key directly
  (`FUN_80065034(voice, 2, 0, 0, 0x3c, 0x40, ...)` = vab 2 / program 0 / tone 0
  / note 60). The sound in 0869 is about twice as long.
- Retail pitches them down: the pitch a cue keys at is
  `0x1000 * 2^((note - center + fine/128)/12)` - unity at `note == center`, no
  sample-rate factor
  ([`audio/sequencer-voices.md`](../subsystems/audio/sequencer-voices.md#the-key-on-pitch-law---note-against-the-tones-center),
  confirmed with retail's pitch values in save-state RAM). 0869's
  program-0 `center` bytes are `79..=88` against notes `60..=69`, so `0x20`
  (note 60, center 83) plays at ×0.28. 0868's are `72..=90`, which gives ×0.53 for `0x20`, a shorter and brighter sound. Multiplying by a nominal `22050/44100`
  as well keys them an octave too low.
- PROT 0869's loaders: the battle scene loader `FUN_800520F0` streams raw
  `0x367` with `a1 = 2` (raw `0x36D` = extraction 0875 when
  `DAT_8007BD11 == 4`); Baka Fighter init `FUN_801CF00C` loads the same
  `0x367`. Its programs `0` and `3` have the cues used in battle and in the duel.

<a id="what-a-single-bank-port-gets-wrong-and-why-it-is-silent"></a>

### Single-bank ports

A port that stages one resident SFX bank resolves one category correctly and
fails quietly on the rest. Because 0868 and 0869 both carry a UI key map at
program 0, a category-`0` id fired through the class-2 bank resolves to a
sibling sample: a genuine retail blip, about twice as long and a fifth
lower. Peak, duration and "did a voice key on" all pass. Only the source PROT
entry of the samples separates the two.

## Port

<a id="program-bank---selected-by-the-cues-category"></a>

The desktop game and the play page load slot 0 and the bank of the current mode into the shared region, and choose the bank of each cue with `slot_for_category(descriptor.category)`:

- `AudioDirector::stage_resident_slot0` uploads the slot-0 bank into the
  bottom of the reserved top region of SPU RAM; the scene BGM can use only the memory below that region.
- `AudioDirector::tick_sfx_frame` plays each cue from the bank in its slot, or nothing if that slot is closed. It uses the scene's BGM `VabBank` only when no bank is loaded.
- The 30 category-`6` descriptors key PROT 0876 in the field and are silent in
  battle. The strike cue `0x1A` sounds out of the system bank; the Baka Fighter
  exchange-hit cue `0x09` out of PROT 0869.
- The category-`11` cue (`0x50`, the level-up jingle) is loaded with the results screen: `AudioDirector::ensure_reward_bank` uploads PROT 0889 into the free end of the BGM region when the cue is queued; before that it is silent. The bank is removed when a track's samples need the space or the world returns to a field mode (whose init closes slot `11`), not on every
  track change
  ([`audio/sfx.md`](../subsystems/audio/sfx.md#the-banks-that-borrow-the-bgm-regions-tail)).
- `SfxBank::from_descriptors` carries the playback fields (program, tone index,
  note, voice count) and `SfxTable::cue_slots` the routing;
  `SfxBank::play_one_shot(spu, vab)` fires via `VabBank::play_tone` across the
  cue's `voices` consecutive regions.
- The site's cue player (`crates/web-viewer/src/sfx_view.rs`) reads this table from SCUS and the bank of each cue's category from PROT, and plays the descriptor once on the project's SPU model.

Tests (disc-gated): `sfx_cue_resident_bank` (engine-session) - cues start a voice by tone index, and both banks fit in the reserved region.
`sfx_shared_region` (engine-session) - changes between field, battle and three minigames, checks that every bank fits above slot 0, and plays `0x2E` / `0x2F` from PROT 0876. `play_sfx_channel` (web-play) - in town a category-`0` cue comes from PROT 0868 and a category-`6` cue from PROT 0876, while a category-`2` cue has no bank; in a forced battle the region has PROT 0869.

<a id="walking-fires-no-cue---retail-has-no-footstep-sound"></a>

## Walking

A player walking a field scene plays nothing through any path above. This is a
measured contrast:
[`autorun_footstep_cue.lua`](../../scripts/pcsx-redux/autorun_footstep_cue.lua)
watches both ring producers, the dispatcher, the per-actor trigger, the voice
programmer and the four ring slots, and runs one save state twice for the same
number of vsyncs - standing still, then with the D-pad held.

- Standing still, a house interior, the kingdom overworld: nothing is queued, and neither `FUN_800250D4` nor `FUN_80065034` is called.
- One walk produces two cues, `0x2E` then `0x2F`, hundreds of vsyncs apart, both
  from the op-`0x36` sub-`0` site `0x801E0348` in the field VM `FUN_801DE840`
  ([`script-vm.md`](../subsystems/script-vm.md)): a script plays them when the player crosses triggers. They are not repeated, so they are not footsteps. The same run also records a `FUN_800250D4` call and several voices, so the script does detect sounds.
- `FUN_80018DB0`, the per-frame field cadence, never reaches the code for a step:
  `_DAT_8007B8A4` stays at `2` (the `0xF - (speed >> 4) >= 0xB` else-branch), so
  the speed words `gp+0x614` / `gp+0x618` never reach the `0x30` needed for a step.
- Its output bytes `DAT_800915DA` / `DAT_800915DB` are not cue traffic: no
  descriptor is read for them, no voice is keyed, and they sit
  two-bytes-per-port inside the `0x80`-byte block the pad init `FUN_8001D230`
  zeroes and registers beside the libpad report buffers `0x800840F8` /
  `0x8008411A`. They do not change while the player walks.

This agrees with the static reading in
[`functions/audio.md`](../reference/functions/audio.md) ("the step loop is
silent"). A port that wants footsteps has to add its own sound. See
`ghidra/scripts/funcs/80018db0.txt`, `80035b50.txt`, `800250d4.txt`,
`8001d230.txt`.

<a id="the-dialog-box-cues-its-picker-not-its-text"></a>

## Dialogue picker cues

The dialog pager `FUN_801D84D0` (field overlay, PROT 0897) calls `FUN_80035B50`, which queues a sound, twice, both times in the option picker's cursor handler (`0x801D941C..0x801D95A8`):

| Site | Cue | When |
|---|---|---|
| `0x801D9510` | `0x21` | The cursor `+0xC` of the box differs from the value the handler loaded on entry (`beq s0,v0` at `0x801D9508`): an Up / Down edge that moved it. A press at either end of a `0x2A` menu that does not move the cursor is silent. |
| `0x801D9530` | `0x20` | The edge word has a bit of the confirm mask `0x800846D0` - the press that commits the choice. |

Nothing else in the routine plays a sound: there is no store into `0x8007B6D8..DE` and no other call to a function that queues one. The typewriter effect, page turns and closing a
box are therefore silent.
`see ghidra/scripts/funcs/overlay_world_map_801d84d0.txt` (the capture is the
0897 image at the same addresses).

Port: `legaia_engine_dialog::dialog::{PICKER_MOVE_CUE, PICKER_CONFIRM_CUE}`.
`OwnedDialogPanel::move_picker_cursor` reports whether the cursor moved, and the three places that use a picker (the inline interaction script, the prop interaction and the script-context dialog) queue the cue with `World::push_sfx_cue`.

<a id="a-door-has-no-cue-of-its-own"></a>

## Doors

A scene change plays nothing by itself. The field overlay's every producer call is one of: the
pause-menu open (`0x801D02D8` / `0x801D02E8`), the map display (`0x801D0220`), the ledge hop's
take-off and landing (`0x801D230C` / `0x801D23E8`), the scripted-scene actor behind the travel
arts (`0x801D4BB4`, `0x801D4CD8`, `0x801D533C`), the dialog picker above, the field VM's op `0x36`
(`0x801E0348`), the unused equip function (`0x801E5B28`), and the panel / name-entry / save
screens `0x801E9E08` and higher. None is in the code for warp tiles or walk-on triggers or in the scene-change routine `FUN_8001FD44`, and the overlay does not write to the queue directly. A door
that makes a sound does so because its script record has an op `0x36` ahead of the `0x3F`, like
the two trigger cues of the walk capture above.

## Provenance

The table is decoded from the disc and cross-checked byte-for-byte against live
RAM: the window at `0x8006F198` in a catalogued mednafen state parses to the
identical 100 descriptors as `SCUS_942.54`. Anchor ids: `0x1A` = program 3 /
tone 0 / note 67, and `0x4C` = program 3 / tone 8 (voice count 2).

## Parser

`legaia_game_tables::sfx_table::SfxTable::from_scus` reads the table from a `SCUS_942.54` image (with the PSX-EXE `t_addr` → file-offset conversion, as for the [item-name table](item-table.md)); `from_table_bytes` parses bytes from save-state RAM. `SfxDescriptor` has the fields and also
`voice_count()` / `sustained()` / `is_active()` / `vab_slot()`.

The module also carries the routing law:

| Item | Use |
|---|---|
| `slot_for_category` | category → VAB slot (identity) |
| `prot_index_for_slot` / `prot_index_for_category` | slot → fixed PROT entry; `None` for the variable-bank slots |
| `SLOT_BANKS` | every fixed-entry slot (`0`, `2`, `6`, `11`) |
| `PINNED_SLOT_BANKS` | slots 0 and 2, which the site's cue player loads |
| `spu_base_for_slot`, `SLOT_ALIASES` | retail's SPU addresses and the pairs of slots that share a region |
| `FALLBACK_VAB_SLOT` | used only for an id without a known slot |
| `SfxTable::cue_slots` / `slots_used` | the slots per cue and for the whole table |

Which bank is in the shared region is engine state
(`World::sync_sfx_residency`).

Tests: `sfx_table_real` checks the layout and known rows against the real executable;
`sfx_table_live` (parity) checks the parsed table against RAM, and `SfxBank::from_descriptors`; `sfx_vab_bank` (parity) checks the slot-1
side - SFX programs resolve in the `music_01` bank, the live bank is
byte-identical to the disc bank, and the bank varies per scene.

## See also

- [`subsystems/audio.md`](../subsystems/audio.md) - the SFX bank + scheduler and the per-actor SFX trigger.
- [`subsystems/audio.md`](../subsystems/audio/voice-clips.md) - `FUN_8004FCC8` / `FUN_8004FE5C` are dual-purpose: an id `< 0x100` queues this ring, an id `>= 0x100` routes to the CD-XA voice-clip player `FUN_8003D53C` (table `0x801C6ED8`).
- [Move-power table](move-power.md) - the `+0x0d` sound cue that feeds this table through `FUN_8004FCC8`.
- [`bse.dat`](bse-dat.md) - the battle occupant of the runtime rows.
- [VAB sound bank](vab.md) - the program / tone data the `p` / `t` fields index.
