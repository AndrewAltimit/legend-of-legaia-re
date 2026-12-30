# BGM: the `music_01` bank

Part of [audio](../audio.md): the layout of the global track bank, the ending theme's two-entry
load, and where its bank goes in SPU RAM.

Every real music track on the disc lives in the **`music_01` bank**; scenes carry no SEQ of their
own ([which track a scene plays](bgm-dispatch.md#which-track-a-scene-plays), sound-test join in
[`reference/music-tracks.md`](../../reference/music-tracks.md)). A global-pool id (`>= 2000`) is
`2000 + slot`.

## Bank layout

A bank entry is normally one self-contained `[VAB][SEQ]` pair: a DATA_FIELD chunk stream whose
type-`0` chunk is the `pBAV` header part, type-`1` the VAG bodies and type-`2` the `pQES` score,
in `(0, 1, 2)` or `(0, 2, 1)` order. Five of the 81 slots have no pair of their own
(`engine-scene-host/tests/seq_chunk_walk_disc.rs`):

| Slot | Contents |
|---|---|
| `68` | the ending's bank, with no score |
| `74` | the ending's score, with no bank |
| `78..=80` | one-sector placeholder fills |

Slot `i` is extraction entry `988 + i` for the whole bank. The field resolver and the debug music
test in PROT 0974 use the same arithmetic ([track order on the
disc](../../reference/music-tracks.md#track-order-on-the-disc)); `music_labels::prot_entry_for_bgm_id`
is the port.

Playing a track means uploading **that entry's own VAB** into SPU RAM and running the sequencer
against it; the scene VAB of the field path is not used. Both play hosts run this through
`AudioDirector`, and the audio-trace director does the same. They split the entry with
`engine-system::chunk_install::owned_bank_offsets`, which takes the type-0 bank and the type-2
score of the [installer walk](loading.md#vab-slots---one-installer-twelve-records) and does not
search for the two magics. The disc-gated test checks that both readings agree on every slot,
including which slots have no pair.

## Minigame music

The minigames play tracks of the same bank, and on the site each game's page renders its own
(`crates/web-minigames/src/bgm.rs`): `render_music01_bgm` / `render_music01_loop` split the pair,
`VabBank::upload` uploads the VAB, and the same `Spu` + `Sequencer` as the live `AudioDirector`
render it. The sources are extraction constants pinned on the disc:

| Game | Track |
|---|---|
| Baka Fighter | extraction 1043 (#55 `M112` "Sol disco fever"), loaded by its init |
| Dance | extraction 1048/1054 (#60/#66, the Sol disco finals, selected by mode) and 1065 (#77 `M117` "Sol disco fever 2", free play), see [`minigame-dance.md`](../minigame-dance.md) |
| Slot machine, fishing, Muscle Dome | none started; they inherit their host scene's op-`0x35` BGM |

The `music01_bgm_render` WASM surface renders any bank slot for the dance's Sol-disco jukebox.

<a id="the-ending-theme-two-entries-on-sound-slot-10"></a>

## Ending theme

The ending theme, id `0x814` (`2068`, sound-test `#68` "Ending"), loads from two bank entries onto
its own **sound slot 10** (the `0x80091508 + 10*12` table row and the `0x800705BC` sequence
record). `edteien` and `edbalden` start it. The resolver cannot play it, because its arithmetic
(`990 + 68`) gives raw `0x422`, which holds the instruments with no score.

The field initialiser `FUN_801D6704` (PROT 0897) has an arm for the id. While
`_DAT_8007BAC8 == 0x814` and the one-shot latch `_DAT_8007B9B8` is clear
(`0x801D71A0..0x801D7274`), it sets the latch, detaches and closes the BGM record `0x8007052C`,
and loads the track in three steps:

1. Score: `FUN_8001FC00(0x428, ..)` reads raw TOC `0x428` (extraction `1062`, one type-2 SEQ
   chunk, bank slot `74`) into the streaming buffer `*0x8007B85C`, and `FUN_8001E54C(10, ..)`
   installs it as slot 10's sequence.
2. Bank: `FUN_8001FC00(0x422, ..)` reads raw `0x422` (extraction `1056`, slot `68`'s VAB-only bank,
   53 programs), and the same walker opens its head as VAB `10` and sends the first part of the
   body. The body is larger than the `0x39800`-byte buffer and is a type-3 chunk, which ends the
   walk, so a second read in append mode and `FUN_8002630C(.., vab 10, 1, size)` (`0x801D72A8`)
   send the rest.
3. Start: `FUN_80026478(0x800705BC)` starts the sequence, and `_DAT_8007BA9C` takes
   `_DAT_8007BAB8`, so the ordinary resolver `FUN_800243F0` treats the track as loaded and never
   fetches it.

`music_labels::prot_entry_for_bgm_id` also sends `2068` to the bank-only entry.
`SceneHost::music_bank_entry_bytes` checks the ending arm first, and that arm is the only field
path the id takes.

The credits then run on the [park id](bgm-dispatch.md#0x1000-is-a-park-sentinel-not-a-track)
`0x1000`, so the track keeps playing across the vignette scenes. The retail ending states confirm
the load ([case notes](case-notes.md#ending-theme-states)).

The engine composes the pair into one owned-VAB stream (`mode_entry_init::two_part_bgm_stream`, score first) whenever `SceneHost::music_bank_entry_bytes` is asked for `0x814`, so both play hosts stage it through the owned-VAB path; `engine-scene-host/tests/credits_two_part_bgm_disc.rs` pins it.

<a id="where-the-credits-bank-lands-in-spu-ram"></a>

## SPU RAM layout of the credits bank

The credits bank is laid over the resident sound banks, from `0x1010` up. `FUN_8002630C` with
`a3 = 0` opens a bank at its VAB id's fixed base (`jal 0x80068D34` with `a2 = 0x800917B0[vabid]`,
`0x80026344..0x80026358`); with a non-zero size it only sends more of the body (`0x80069230`).
`FUN_800265E8` sets `0x800917B0[10]` to `0x1010`, slot 0's base (`sw v1,0x28(v0)` at
`0x80026668`). With `0x631B0` bytes of bodies the bank reaches `0x641C0`, over the bases of slots
0, 1, 2 / 6 and 3 but short of slot 4 / 7's `0x65010`.

Nothing reloads the overwritten banks in that session. The latch `0x8007B9B8` keeps `FUN_800243F0`
off, and the only other store to it in a code image is a clear in the debug menu overlay (PROT
0971, `0x801CE9B4`; `find-gp-relative-refs.py` over SCUS and every PROT entry).

### Port

The play hosts split SPU RAM differently, into a BGM region `0x1000..0x43000` and a resident SFX
region at the top, and the credits bank does not fit the BGM region. Both hosts load every track
bank through `legaia_engine_audio::spu_layout::upload_owned_bank`. It places a bank that does not
fit the way retail places VAB 10, from the BGM base across the SFX region, and reports the
eviction. While such a bank is resident the hosts drop every resident SFX bank, so a cue is silent
instead of playing the credits samples, and the shared region does not refill.

The next track that fits releases the region, and the hosts reload slot 0 and the shared region
through `spu_layout::upload_resident_sfx`, the function their boot loading uses. This replaces
retail's reload at boot, because the port can leave the credits through a save load or a scene
jump.

`engine-audio/tests/credits_bank_spu_layout_disc.rs` is the evidence: all 45 bodies upload
(`0x1000..0x641B0`), the resident banks' bytes are overwritten, and the reloaded banks land at the
same addresses with the same bytes, the menu cursor cue rendering as it did at boot. The path has
no listening check.
