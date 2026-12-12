# BGM: the global pool's `music_01` bank

Part of [audio](../audio.md): the global-pool bank, the ending theme and where the credits bank lands in SPU RAM.

Every real music track on the disc lives in the **`music_01` bank**, not in scene-local
slots - scenes carry no SEQ of their own (see
[`reference/music-tracks.md`](../../reference/music-tracks.md) for the sound-test join). A
global-pool id (`>= 2000`) is `2000 + slot`, and a bank entry is normally one
self-contained `[VAB][SEQ]` pair - a DATA_FIELD chunk stream whose type-`0` chunk is the
`pBAV` header part, whose type-`1` chunk carries the VAG bodies and whose type-`2` chunk
is the `pQES` score, in `(0, 1, 2)` or `(0, 2, 1)` order. Not every slot is one: of the
81, slot `72` carries a score and no bank, slots `76..=79` are one-sector placeholder
fills, and slot `80` is a bank with no score, so those six have no pair to play
(`engine-scene-host/tests/seq_chunk_walk_disc.rs`). The bank is **piecewise** in extraction
space (`988 + i` for index `i <= 67`, `990 + i` for `i >= 68`, a 2-entry gap at
`1056`/`1057`); `music_labels::prot_entry_for_bgm_id` owns that map. Playing one means
uploading **that entry's own VAB** into SPU RAM and driving the sequencer against it,
rather than the scene VAB the field path stages. Every owned-VAB staging
(`AudioDirector`, which both play hosts run, and the audio-trace director) splits the entry with `engine-system::chunk_install::owned_bank_offsets` - the
installer walk's type-0 bank and type-2 score - rather than hunting it for the two magics;
the disc-gated test pins that the two readings agree on every slot, including which six
have no pair.

The site's minigame pages take exactly this path per game (`crates/web-minigames/src/bgm.rs`): `render_music01_bgm` / `render_music01_loop` split the pair, `VabBank::upload` the VAB, and render through the from-scratch `Spu` + `Sequencer` - the same components the live `AudioDirector` uses. Minigame BGM sources are disc-pinned extraction constants (base-independent): the Baka Fighter init loads extraction 1043 (#55 `M112` "Sol disco fever"); the dance overlay loads extraction 1048/1054 (#60/#66, the Sol disco finals, mode-selected, see [`minigame-dance.md`](../minigame-dance.md)); the slot machine and fishing/Muscle Dome start **no** track and inherit their host scene's op-`0x35` BGM. The `music01_bgm_render` WASM surface renders any bank slot for the dance's Sol-disco jukebox.

## The ending theme: two entries on sound slot 10

One id does not play from a bank entry at all. The field initialiser `FUN_801D6704` (PROT 0897) special-cases `0x814` (`2068`, sound-test `#68` "Ending"), which `edteien` and `edbalden` start: while `_DAT_8007BAC8 == 0x814` and the one-shot latch `_DAT_8007B9B8` is clear (`0x801D71A0..0x801D7274`), it sets the latch, detaches and closes the BGM record `0x8007052C`, and stages the track on **sound slot 10** - the `0x80091508 + 10*12` table row and the `0x800705BC` sequence record:

1. `FUN_8001FC00(0x428, ..)` reads raw TOC `0x428` - extraction `1062`, one type-2 SEQ chunk (the "slot `72`" above that carries a score and no bank) - into the streaming buffer `*0x8007B85C`, and `FUN_8001E54C(10, ..)` installs it as slot 10's sequence.
2. `FUN_8001FC00(0x422, ..)` reads raw `0x422` - extraction `1056`, the gap's VAB-only bank (53 programs) - and the same walker opens its head as VAB `10` and sends the first part of the body. The body is larger than the `0x39800`-byte buffer and is a type-3 chunk, which ends the walk, so a second read in append mode and `FUN_8002630C(.., vab 10, 1, size)` send the rest. That split is the "two part".
3. `FUN_80026478(0x800705BC)` starts the sequence, and `_DAT_8007BA9C` takes `_DAT_8007BAB8`, so the ordinary resolver `FUN_800243F0` treats the track as loaded and never fetches it.

So the slot-10 load is not a sound-effect bank: it is the credits music. Raw `0x422` is also what the resolver's own law gives `2068` (`990 + 68`) - the instruments with no score - which is why the id needs the arm; `music_labels::prot_entry_for_bgm_id` sends `2068` there too, and the arm (`SceneHost::music_bank_entry_bytes` checks it first) is the only field path that id takes.

The mednafen ending states confirm the staging (`ending_banner_mask_closed`, `ending_vignette_fullscreen`, `ending_panel_corner` in `edteien`; `ending_vignette_biron` in `edbylon`): slot 10's sequence record is open (`+8 = 1`, VAB id `+0xC = 10`) while the BGM record is closed, its sequence buffer holds extraction `1062`'s SEQ chunk byte for byte, VAB 10's SPU base is slot 0's (`0x800917B0[10] == 0x1010`), and the sounding voices start inside the region that bank was sent to. Every program change in the score names a program only `1056` defines. The credits then run on the park sentinel `0x1000`, so the track keeps playing across the vignette scenes.

The engine composes the pair into one owned-VAB stream (`mode_entry_init::two_part_bgm_stream`, score first) whenever `SceneHost::music_bank_entry_bytes` is asked for `0x814`, so both play hosts stage it through the path above; `engine-scene-host/tests/credits_two_part_bgm_disc.rs` pins it. Where the bank lands is the next section.

## Where the credits bank lands in SPU RAM

`FUN_8002630C` with `a3 = 0` opens a bank at its VAB id's fixed base (`jal
0x80068D34` with `a2 = 0x800917B0[vabid]`, `0x80026344..0x80026358`); with a
non-zero size it only sends more of the body (`0x80069230`). `FUN_800265E8`
seeds `0x800917B0[10]` with `0x1010`, slot 0's base (`sw v1,0x28(v0)` at
`0x80026668`). The ending arm opens the credits bank through the ordinary
walker as VAB 10 and sends the rest of its body with `FUN_8002630C(.., 10, 1,
size)` (`0x801D72A8`). So the bank is laid over the resident banks from
`0x1010` up; by its size (`0x631B0` bytes of bodies) it reaches `0x641C0`,
over the bases of slots 0, 1, 2 / 6 and 3 but short of slot 4 / 7's `0x65010`.
Nothing re-stages them inside the session: the latch `0x8007B9B8` keeps
`FUN_800243F0` off, and the only other store to it in a code image is a clear
in the debug menu overlay (PROT 0971, `0x801CE9B4`; `find-gp-relative-refs.py`
over SCUS and every PROT entry), so no BGM bank loads again in that session.

The play hosts split SPU RAM differently - a BGM region `0x1000..0x43000`
under a resident SFX region at the top - and the credits bank does not fit the
BGM region. Both hosts stage every track bank through one kernel,
`legaia_engine_audio::spu_layout::upload_owned_bank`, which places a bank that
does not fit the BGM region the way retail places VAB 10: from the BGM base
straight across the SFX region, reporting the eviction. While such a bank is
resident the hosts drop every resident SFX bank, so a cue is silent rather
than keyed against the credits samples, and the shared region does not refill.
The next track that fits hands the region back and the hosts re-stage slot 0
and the shared region through `spu_layout::upload_resident_sfx`, the same
kernel their boot staging uses - the port's version of the boot reload, for a
host that can leave the credits (a save load, a scene jump).
`engine-audio/tests/credits_bank_spu_layout_disc.rs` is the evidence: all 45
bodies upload (`0x1000..0x641B0`), the resident banks' bytes are overwritten,
and the re-staged banks land at the same addresses with the same bytes, the
menu cursor cue rendering as it did at boot. That test is the
evidence; the path has no listening check.
