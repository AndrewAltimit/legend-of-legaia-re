# BGM: the resolver and which track a scene plays

Part of [audio](../audio.md): the BGM id resolver's arithmetic, the fallback and park sentinels and the scene's track pick.

The field VM's op `0x35` writes the BGM id to `_DAT_8007BAC8`, and the per-frame asset poller `FUN_800243F0` resolves it to a PROT index by arithmetic - there is no literal BGM table. Resolver code: [`script-vm.md`](../script-vm.md#bgm-lookup-table). Each track's sound-test id, scene and OST title: [`reference/music-tracks.md`](../../reference/music-tracks.md). The swap that loads the resolved index is on [the swap page](bgm-swap.md).

## Resolver arithmetic

`FUN_800243F0` reads the id at `_DAT_8007BAC8` and branches on `slti … 0x7d0`:

| Branch | Resolved PROT index | Globals |
|---|---|---|
| `bgm_id < 2000` (scene-local) | stored: `*(0x80084540) + 6 + bgm_id`; loaded: `*(0x8007BC64) + 2` | `0x80084540` = scene block base |
| `bgm_id >= 2000` (global pool) | `*(0x8007BC64) + (bgm_id - 2000)` | `0x8007BC64` = `music_01` bank base |
| `bgm_id == 0x1000` | none - the load is suppressed | see below |

The result is stored to `0x8007BAB8` and compared against the loaded index at `0x8007BA9C`, so re-selecting the playing track is a no-op. On a running retail image `0x8007BC64` holds `990`, the **raw** in-RAM TOC pool base; extraction-frame indices run two below raw (the +2 filename skew, [`cdname.md`](../../formats/cdname.md)), so the bank's low range sits at extraction `988`. The engine maps a sound-test index to its extraction entry through the piecewise `legaia_engine_system::music_labels::prot_entry_for_bgm_id` (a 2-entry gap at extraction `1056`/`1057` splits it, [`music_01`](bgm-music-01.md)).

### A scene-local id loads a fallback track, not a scene bank

The scene-local row forms two indexes. The one stored to `_DAT_8007BAB8` (`0x80024458`) is the scene block's `*(0x80084540) + 6 + id`, and it only drives the change test. The one handed to the loader is overwritten: the arm at `0x800245A4..0x800245BC` (`slti v0,v1,0x7d0` / `beq v0,zero,0x800245C0` with `move s1,a0` in the delay slot) sets `s1 = *(0x8007BC64) + 2` for an id below 2000 and parks the id in `gp+0x728`, whose only reader is the `WARNING BGM NO %d` debug print (`0x800164EC`, format string at `0x8001010C`).
`s1` is what the stage-1 arm loads into category 1 (`move a0,s1` / `li a1,0x1` at `0x80024668`). With `0x8007BC64 = 990` (twelve of twelve catalogued mednafen states sampled), that is raw `992` = extraction `990` = global slot `2`, the track id `2002` plays. The side-band resolver's scene-local arms end the same way (`vab_01 + 2`, [`sfx-table.md`](../../formats/sfx-table.md#the-side-band-bank-a-field-script-selects)).

So retail stages no scene bank: the field initialiser's only bank loads are slot 6 (PROT 0876) and [the ending arm](bgm-music-01.md#the-ending-theme-two-entries-on-sound-slot-10), and the BGM slot changes only when the resolved track does. Only `teien` among the field scenes has a VAB-bearing entry in its block, and the disc-wide op-`0x35` census has no scene-local start.
Both play hosts match: `SceneHost::route_bgm_events` plays a scene-local id through the owned-VAB path on `SCENE_LOCAL_BGM_FALLBACK_ID`'s entry and keeps the id itself for the directors' same-track test, as retail's change test keeps its own index (`engine-scene-host/tests/global_bgm_owned_vab_disc.rs`).

### `0x1000` is a park sentinel, not a track

`4096` is outside the `2000..=2077` pool, and the resolver never resolves it: at `0x8002454C` it compares `_DAT_8007BAC8` against `li v0, 0x1000` and on equality falls into `0x80024560`, which copies the pending index `_DAT_8007BAB8` onto the loaded-index barrier `_DAT_8007BA9C`; the equality test four instructions later then skips the load. So the id means **leave this slot parked**, for *both* streaming slots: the block at `0x800244C0` applies the same test to the side-band id `_DAT_8007BABC`, copying it onto its barrier `_DAT_8007BAA0`.

Across the catalogued mednafen corpus the sentinel appears only in the ending states - three on the BGM slot and three on the side-band slot; every other state carries a `2000..=2068` id. The globals, not a state's scene, decide it.

A park still writes an index: the resolver's pool arithmetic runs on the sentinel before the test, so `_DAT_8007BAB8` and `_DAT_8007BA9C` both read `990 + (0x1000 - 2000) = 3086`, the barrier pair the ending states hold. It names no track and loads nothing. The credits' walk-away is one: `map01`'s entry parks behind `town0e` `P2[6]`, the pair settles on `3086` under the black, and the track the epilogue started (`2001`) plays on through the scene change, its sequence offset advancing without a break (PCSX-Redux film `town0e_p2_6`). The port keeps the playing track there too.

The port routes a sentinel start to no director, so the host keeps the word itself: `SceneHost::bgm_track_word` takes every sub-op `1` / `9` id as the start arm stores it, the sentinel included, and the retail comparison corpus compares it against a state's `0x8007BAC8` (`engine-scene-host/tests/bgm_track_word_disc.rs`).

### A park behind a start in the install slice sounds nothing

The field init calls the swap poller in a loop only after the MAN loader has run the entry's install slice ([`FUN_801D6704`, `0x801D72D4..0x801D7320`](bgm-swap.md#a-door-keeps-its-music-only-behind-sub-op-6)), so the poller reads the track word once, as the slice left it. A slice that starts a track and then parks loads nothing: the park levels the indexes and the start is never heard; behind a plain door the init has closed the slot, and the scene is silent.
`juui1`'s entry starts `2011` (`+0x0C`) and, arriving through `conc2`'s vortex with `0x445` up, parks (`+0x21`) before its first `0x21`; every `juui1_vortex_*` state holds the word `4096`, the barrier pair on the park's index (`3086`) and the slot silent. The engine routes both words of the slice in one drain, and a park there takes back the start attached in that drain (`SceneHost::route_bgm_events`). A picker entry is the exception below (`FieldVmState::picker_start_kept`). Pinned by `engine-scene-host/tests/door_keep_bgm_disc.rs`.

### A picked scene that parks inherits its door's track

Several field entry scripts open with a park start and select their own track only under a story or position test: `bylon` parks, then starts `2019` only inside its monastery box; `retockin` and `station` park on the free-roam story state. A park keeps whatever the slot holds - the door's music behind sub-op 6 (`retock`'s rec-18 door into `retockin` raises it), silence behind a plain door ([a door keeps its music only behind sub-op 6](bgm-swap.md#a-door-keeps-its-music-only-behind-sub-op-6)). A scene-picker entry has no previous scene, so a bare park would be silent on a first pick and keep the previously picked scene's track on a later one.

The port's picker seat is a door of another scene ([`PickerSeat::Arrival`](../../../crates/engine-scene-host/src/scene_host/scene_entry/entry_seat.rs)), and that scene's entry script names the track the door brings (`ArrivalCatalog::home_bgm`: the first pool start of MAN partition-1 record `0`, past any leading park). The seat arms `FieldVmState::picker_bgm_inherit`; the first park start inside the free-roam entry window plays it instead, and any real start before it drops it, so a scene that starts its own track and then parks over it (`son`) keeps its own.
Door entries, resumes and the opening chain run the park as retail does. Both play hosts get it through the shared scene host; pinned by `engine-scene-host/tests/picker_park_bgm_disc.rs` and, over the whole picker list in sequence, `web-play/tests/play_scene_select_bgm.rs`. A seat out of the scene's own scripts (an `OwnSeat` arrival, [engine.md](../engine/picker-arrivals.md#picker-door-arrivals)) is no door and arms nothing.

An entry script can start two tracks in one pass, and the second is the scene's. `town0e`'s `P1[0]` starts `2016`, raises a side-band bank request (`36 01 80 ..`, op `0x36` sub `1`), raises a second one, which halts until the poller acknowledges the first ([script-vm.md](../script-vm/opcodes-effects-music.md#the-stream-gates-on-op-0x36)), then starts `2070`, the scene's home track: its cutscene records `P2[7]` and `P2[8]` each switch to their own track and back to `2070`.
The engine requests both starts on the first frame and sounds `2070`, on a picker visit and on the FMV 8 hand-off alike. `2070` is sound-test track 70, `M122` "Blessed Rim Elm" (extraction `1058`), the ending's arrangement, not the town theme `M14B` (`2016`) that `town01` plays ([music tracks](../../reference/music-tracks.md)).

## Which track a scene plays

The track is **script-selected, not table-driven**: the scene's own event script picks it with an op-`0x35` operand, so the resolution is recovered by running the scene's prescript and observing the emitted id - `crates/engine-session/tests/bgm_scene_resolution.rs` does this across the CDNAME corpus.

The law that sweep establishes: **every scene that starts BGM selects a global-pool id.** No field scene takes the resolver's scene-local branch, and a scene's own `scene_vab_stream`-wrapped SEQ (`SceneAssets::seq_in_stream_entries`) is *not* its music source, so fingerprinting a playing track against the scene-local corpus searches the wrong bank. A linear disassembly walk over a scene's event records is no substitute for running the prescript: it decodes data bytes as instructions and yields ids far outside the `2000..=2077` band among the real ones.

### The sweep sees a scene's entry track and nothing else

A prescript emits op `0x35` sub-op 1; a scene's *cutscenes* change music with sub-op 9, from partition-2 timeline records the sweep never reaches. So a scene can play more than one track, and a defect confined to the sub-op 9 path is invisible here - see [`script-vm/opcodes-effects-music.md`](../script-vm/opcodes-effects-music.md#sub-op-9-selects-its-commit-starts-the-track).
