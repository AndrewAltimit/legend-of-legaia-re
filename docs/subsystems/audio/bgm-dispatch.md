# BGM: track ids and the resolver

Part of [audio](../audio.md): how a BGM id becomes a disc entry, the ids that load something else
or nothing, and which track a scene plays.

A field script selects a track with op `0x35`, which writes a BGM id to `_DAT_8007BAC8`. The
per-frame asset poller `FUN_800243F0` converts the id to a PROT index by arithmetic; retail has no
table of tracks. The op's decoder is on [`script-vm.md`](../script-vm.md#bgm-lookup-table), each
track's sound-test id, scene and OST title on
[`reference/music-tracks.md`](../../reference/music-tracks.md), and the swap that loads the
resolved index on [the swap page](bgm-swap.md).

## Resolver arithmetic

`FUN_800243F0` reads the id at `_DAT_8007BAC8` and branches on `slti … 0x7d0`, so ids below 2000
are scene-local and the rest index the global pool:

| Branch | Resolved PROT index | Globals |
|---|---|---|
| `bgm_id < 2000` (scene-local) | stored: `*(0x80084540) + 6 + bgm_id`; loaded: `*(0x8007BC64) + 2` | `0x80084540` = scene block base |
| `bgm_id >= 2000` (global pool) | `*(0x8007BC64) + (bgm_id - 2000)` | `0x8007BC64` = `music_01` bank base |
| `bgm_id == 0x1000` | none - the load is suppressed | see below |

The result is stored to `0x8007BAB8` and compared with the loaded index at `0x8007BA9C`, so
selecting the track that is already playing does nothing.

On a running retail image `0x8007BC64` holds `990`, the **raw** TOC index of the pool's base.
Extraction indices run two below raw (the +2 filename skew,
[`cdname.md`](../../formats/cdname.md)), so the bank's low range starts at extraction `988`. The
engine maps a sound-test index to its extraction entry with
`legaia_engine_system::music_labels::prot_entry_for_bgm_id`, which is piecewise because of a
2-entry gap at extraction `1056`/`1057` ([`music_01`](bgm-music-01.md)).

<a id="a-scene-local-id-loads-a-fallback-track-not-a-scene-bank"></a>

### Scene-local ids

A scene-local id plays a fixed fallback track, global slot `2` (the track id `2002` plays). It
does not load a bank of the scene's own. The resolver forms two indexes for it:

- The index stored to `_DAT_8007BAB8` (`0x80024458`) is the scene block's
  `*(0x80084540) + 6 + id`. It is used only for the change test.
- The index handed to the loader is overwritten. The arm at `0x800245A4..0x800245BC`
  (`slti v0,v1,0x7d0` / `beq v0,zero,0x800245C0` with `move s1,a0` in the delay slot) sets
  `s1 = *(0x8007BC64) + 2` for an id below 2000, and the stage-1 arm loads `s1` into category 1
  (`move a0,s1` / `li a1,0x1` at `0x80024668`). The id itself goes to `gp+0x728`, whose only
  reader is the `WARNING BGM NO %d` debug print (`0x800164EC`, format string at `0x8001010C`).

With `0x8007BC64 = 990` (twelve of twelve catalogued mednafen states sampled), the fallback is raw
`992` = extraction `990`. The side-band resolver's scene-local arms end the same way
(`vab_01 + 2`,
[`sfx-table.md`](../../formats/sfx-table.md#the-side-band-bank-a-field-script-selects)).

No shipped scene uses this branch: the disc-wide op-`0x35` census has no scene-local start, and
only `teien` among the field scenes has a VAB-bearing entry in its block. The field initialiser's
only bank loads are slot 6 (PROT 0876) and [the ending
arm](bgm-music-01.md#the-ending-theme-two-entries-on-sound-slot-10). Both play hosts still
implement it. `SceneHost::route_bgm_events` plays a scene-local id through the owned-VAB path on
`SCENE_LOCAL_BGM_FALLBACK_ID`'s entry and keeps the id itself for the same-track test, as retail
keeps its own index for the change test (`engine-scene-host/tests/global_bgm_owned_vab_disc.rs`).

<a id="0x1000-is-a-park-sentinel-not-a-track"></a>

### The park id `0x1000`

The id `0x1000` (`4096`) means "leave this slot as it is": the resolver marks it loaded and loads
nothing. It lies outside the `2000..=2077` pool. At `0x8002454C` the resolver compares
`_DAT_8007BAC8` against `li v0, 0x1000`; on equality it falls into `0x80024560`, which copies the
pending index `_DAT_8007BAB8` onto the loaded index `_DAT_8007BA9C`, and the equality test four
instructions later skips the load. The side-band slot has the same test: the block at `0x800244C0`
copies its id `_DAT_8007BABC` onto `_DAT_8007BAA0`. These pages call a start of `0x1000` a park.

A park still writes an index, because the pool arithmetic runs before the test: `_DAT_8007BAB8`
and `_DAT_8007BA9C` both read `990 + (0x1000 - 2000) = 3086`, which names no track. In the
catalogued mednafen corpus only the ending states hold it, three on the BGM slot and three on the
side-band slot; every other state carries a `2000..=2068` id.

The port routes a park to no director, so the host stores the word itself.
`SceneHost::bgm_track_word` takes every sub-op `1` / `9` id as the start arm stores it, the park
included, and the retail comparison corpus compares it with a state's `0x8007BAC8`
(`engine-scene-host/tests/bgm_track_word_disc.rs`).

<a id="a-park-behind-a-start-in-the-install-slice-sounds-nothing"></a>

### A start followed by a park in an entry script

An entry script that starts a track and then parks before its first yield plays nothing. The field
init calls the swap poller only after the MAN loader has run the entry's first slice, the install
slice ([`FUN_801D6704`,
`0x801D72D4..0x801D7320`](bgm-swap.md#a-door-keeps-its-music-only-behind-sub-op-6)), so the poller
reads the track word once, as the slice left it. The park makes the indexes equal and the start is
never loaded. Behind an ordinary door the init has already closed the slot, and the scene is
silent.

The engine routes both words of the slice in one drain, and a park there takes back the start
attached in that drain (`SceneHost::route_bgm_events`). A scene-picker entry is an exception,
described next (`FieldVmState::picker_start_kept`).
`engine-scene-host/tests/door_keep_bgm_disc.rs` pins the rule on `juui1` ([case
notes](case-notes.md#start-then-park-in-juui1)).

<a id="a-picked-scene-that-parks-inherits-its-doors-track"></a>

### Scene-picker entries into a scene that parks

A scene whose entry script only parks takes its music from the scene before it: the previous track
if the door raised sub-op 6, silence otherwise ([music across a
door](bgm-swap.md#a-door-keeps-its-music-only-behind-sub-op-6)). A scene-picker entry has no
previous scene, so a bare park would be silent on a first pick and would keep the previously
picked scene's track on a later one. Several field entry scripts open with a park and select their
own track only under a story or position test ([case
notes](case-notes.md#scenes-whose-entry-script-parks)).

The port treats a picker entry as arriving through a door of another scene
([`PickerSeat::Arrival`](../../../crates/engine-scene-host/src/scene_host/scene_entry/entry_seat.rs)),
and that scene's entry script names the track. `ArrivalCatalog::home_bgm` is the first pool start
of its MAN partition-1 record `0`, past any leading park. The entry arms
`FieldVmState::picker_bgm_inherit`; the first park inside the free-roam entry window plays that
track instead, and any real start before it clears the flag, so a scene that starts its own track
and then parks over it (`son`) keeps its own.

Door entries, resumes and the opening chain run the park as retail does. An entry placed from the
scene's own scripts (an `OwnSeat` arrival,
[engine.md](../engine/picker-arrivals.md#picker-door-arrivals)) involves no door and arms nothing.
Both play hosts use the shared scene host. Tests:
`engine-scene-host/tests/picker_park_bgm_disc.rs` and, over the whole picker list in sequence,
`web-play/tests/play_scene_select_bgm.rs`.

## Which track a scene plays

The scene's own event script selects the track with an op-`0x35` operand, so a scene's track is
found by running its prescript and reading the id it emits.
`crates/engine-session/tests/bgm_scene_resolution.rs` does this across the CDNAME corpus.

**Every scene that starts BGM selects a global-pool id.** No field scene takes the resolver's
scene-local branch, and a scene's own `scene_vab_stream`-wrapped SEQ
(`SceneAssets::seq_in_stream_entries`) is not its music source, so comparing a playing track with
the scene-local corpus searches the wrong bank. The prescript has to be run: a linear disassembly
of a scene's event records decodes data bytes as instructions and yields ids far outside the
`2000..=2077` band among the real ones.

An entry script can start two tracks in one pass, and the last one is the scene's. `town0e` is the
case on the disc ([case notes](case-notes.md#two-starts-in-town0e)).

<a id="the-sweep-sees-a-scenes-entry-track-and-nothing-else"></a>

### Tracks started by cutscenes

The sweep finds only the entry track. A prescript emits op `0x35` sub-op 1, while a scene's
cutscenes change music with sub-op 9 from partition-2 timeline records the sweep does not reach. A
scene can therefore play more than one track, and a defect limited to the sub-op 9 path does not
show in the sweep. See
[`script-vm/opcodes-effects-music.md`](../script-vm/opcodes-effects-music.md#sub-op-9-selects-its-commit-starts-the-track).
