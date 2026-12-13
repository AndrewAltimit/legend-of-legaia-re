# Falsified RE readings - do not re-walk

Hypotheses about Legaia's runtime that were disproved, kept with their
reasoning intact. The reasoning is the deliverable: each of these is a
*plausible* reading of the bytes, and knowing why it is wrong is worth more
than the row it occupies. Check here when a reading looks obvious - somebody may
already have spent a week disproving it.

Every entry has the same three parts: the **tempting reading** and why it is
tempting, **why it is wrong** (the decisive instruction, capture or count), and
**what is true instead**, with a link to the page that owns the answer. Each
area page opens with a table of one-line entries (`Thread | Verdict | Why`, the *Why*
cell starting "Plausible: ..."); an entry that needs more room is a `###`
section after the table.

Rows here are terminal. If new evidence reopens one, move it back to
[`open-rev-eng-threads.md`](open-rev-eng-threads.md) rather than editing the
verdict in place - the falsification trail is what makes the row useful. The
answered questions are in [`re-settled-threads.md`](re-settled-threads.md).

Two falsification classes recur often enough to name up front. **VA aliasing**:
a bare virtual address (VA) is not an identity, because the overlay code images
the game loads at runtime share RAM windows, so slot-A and slot-B overlays host
different code at the same VA and a dump labelled by address can be a different
function entirely. **Ghidra's collapsed switch**: a jump table's arms can render
as bare `break`s or as fake `FUN_x` calls, inventing opcode semantics that the
raw table does not have. Both have produced multiple entries in the area pages.

This page is the index. The readings themselves live in one page per area under
[`re-do-not-re-walk/`](re-do-not-re-walk/battle.md):

| Area | Pages | Covers |
|---|---|---|
| [World map / kingdom bundles](#world-map--kingdom-bundles) | [`world-map.md`](re-do-not-re-walk/world-map.md) | Kingdom bundles and the slot-4 animation bank. |
| [Battle / arts / level-up](#battle--arts--level-up) | [`battle-casts.md`](re-do-not-re-walk/battle-casts.md), [`battle-presentation.md`](re-do-not-re-walk/battle-presentation.md), [`battle.md`](re-do-not-re-walk/battle.md) | Battle load, the action state machine, damage, the HUD, Muscle Dome, boss softlocks. |
| [Audio / sound driver](#audio--sound-driver) | [`audio.md`](re-do-not-re-walk/audio.md) | Sound driver, SPU transfers, audio-level globals. |
| [Title / boot / overlays](#title--boot--overlays) | [`title-boot-overlays.md`](re-do-not-re-walk/title-boot-overlays.md) | Boot order, the title screen and overlay identity. |
| [Containers / placeholder slots](#containers--placeholder-slots) | [`containers.md`](re-do-not-re-walk/containers.md) | PROT entries, placeholder slots and stream layouts - most born of the over-reading entry size. |
| [Field / locomotion](#field--locomotion) | [`field-scripts.md`](re-do-not-re-walk/field-scripts.md), [`field.md`](re-do-not-re-walk/field.md) | Field overlay: locomotion, move-VM opcodes, the prologue grade, phantom function entries. |
| [No overlay function lives below `0x801CE818`](#no-overlay-function-lives-below-0x801ce818) | [`overlay-band.md`](re-do-not-re-walk/overlay-band.md) | Slot A begins at `0x801CE818`; a "function" printed below it belongs to no runtime image. |
| [Menus / UI](#menus--ui) | [`menus-ui.md`](re-do-not-re-walk/menus-ui.md) | The pause menu and the window-widget interpreter. |
| [Rendering / camera](#rendering--camera) | [`rendering-camera.md`](re-do-not-re-walk/rendering-camera.md) | Readings about the draw path - including one where the instrument measuring a defect was producing it. |
| [Measurement readings](#measurement-readings) | [`measurement.md`](re-do-not-re-walk/measurement.md) | Claims about the project's own instruments. A count can be right while the story attached to it is wrong. |

The sections below list each area's detailed write-ups. The anchors on this page are the ones those
write-ups had when the register was a single page, so an older link to `re-do-not-re-walk.md#<reading>`
lands on the row that links to the write-up's current home.

## World map / kingdom bundles

Readings: [`world-map.md`](re-do-not-re-walk/world-map.md).

| Detailed write-up |
|---|
| <a id="slot-4-is-a-gte-vertex-pool-walked-by-an-unpinned-cluster-a-command-stream"></a>[Slot 4 is a GTE vertex pool walked by an unpinned "cluster-A command stream"](re-do-not-re-walk/world-map.md#slot-4-is-a-gte-vertex-pool-walked-by-an-unpinned-cluster-a-command-stream) |
| <a id="the-world-map-slot-4-landmark-meshes-are-the-consumer-of-the-lit-prim-handlers"></a>[The world-map slot-4 landmark meshes are the consumer of the lit prim handlers](re-do-not-re-walk/world-map.md#the-world-map-slot-4-landmark-meshes-are-the-consumer-of-the-lit-prim-handlers) |
| <a id="op-4c-12-is-the-scene-entry-screen-fade"></a>[Op `4C 12` is the scene-entry screen fade](re-do-not-re-walk/world-map.md#op-4c-12-is-the-scene-entry-screen-fade) |
| <a id="the-field-runs-no-hardware-light-source"></a>[The field runs no hardware light source](re-do-not-re-walk/world-map.md#the-field-runs-no-hardware-light-source) |

## Battle / arts / level-up

Readings: [`battle-casts.md`](re-do-not-re-walk/battle-casts.md), [`battle-presentation.md`](re-do-not-re-walk/battle-presentation.md), [`battle.md`](re-do-not-re-walk/battle.md).

| Detailed write-up |
|---|
| <a id="the-dome-victory-caption-is-not-a-prize"></a>[The dome victory caption is not a prize](re-do-not-re-walk/battle-casts.md#the-dome-victory-caption-is-not-a-prize) |
| <a id="the-cast-module-blocker-was-named-wrong"></a>[The cast-module blocker was named wrong](re-do-not-re-walk/battle-casts.md#the-cast-module-blocker-was-named-wrong) |
| <a id="the-slot-b-module-band-shares-a-library-tail"></a>[The slot-B module band shares a library tail](re-do-not-re-walk/battle-casts.md#the-slot-b-module-band-shares-a-library-tail) |
| <a id="the-slot-b-band-four-readings-the-whole-band-dump-overturned"></a>[The slot-B band: four readings the whole-band dump overturned](re-do-not-re-walk/battle-casts.md#the-slot-b-band-four-readings-the-whole-band-dump-overturned) |
| <a id="the-summon-draw-runs-35-64-times-a-frame"></a>[The summon draw runs 35-64 times a frame](re-do-not-re-walk/battle-casts.md#the-summon-draw-runs-35-64-times-a-frame) |
| <a id="iotas-dark-frame-as-a-plane-fight"></a>[Iota's dark frame as a plane fight](re-do-not-re-walk/battle-casts.md#iotas-dark-frame-as-a-plane-fight) |
| <a id="thunder-storms-bright-centre-as-a-ribbon-drawn-several-times"></a>[Thunder Storm's bright centre as a ribbon drawn several times](re-do-not-re-walk/battle-casts.md#thunder-storms-bright-centre-as-a-ribbon-drawn-several-times) |
| <a id="the-flash-ramp-is-the-arts-announcement-banner"></a>[The flash ramp is the Arts announcement banner](re-do-not-re-walk/battle-presentation.md#the-flash-ramp-is-the-arts-announcement-banner) |
| <a id="the-battle-message-banner-has-no-interior-fill"></a>[The battle message banner has no interior fill](re-do-not-re-walk/battle-presentation.md#the-battle-message-banner-has-no-interior-fill) |
| <a id="a-kind-named-by-its-seat-can-name-the-wrong-record"></a>[A kind named by its seat can name the wrong record](re-do-not-re-walk/battle-presentation.md#a-kind-named-by-its-seat-can-name-the-wrong-record) |
| <a id="fun_801dbc30-is-not-the-battle-name-plate"></a>[`FUN_801DBC30` is not the battle name plate](re-do-not-re-walk/battle-presentation.md#fun_801dbc30-is-not-the-battle-name-plate) |
| <a id="muscle-dome-was-never-a-card-battle"></a>[Muscle Dome was never a card battle](re-do-not-re-walk/battle-presentation.md#muscle-dome-was-never-a-card-battle) |
| <a id="the-attack-camera-was-never-an-arm-choice"></a>[The attack camera was never an arm choice](re-do-not-re-walk/battle-presentation.md#the-attack-camera-was-never-an-arm-choice) |
| <a id="the-case-6-party-arm-is-the-battle-over-framing"></a>[The case-6 party arm is the battle-over framing](re-do-not-re-walk/battle-presentation.md#the-case-6-party-arm-is-the-battle-over-framing) |
| <a id="the-done-band-is-not-idle"></a>[The Done band is not idle](re-do-not-re-walk/battle-presentation.md#the-done-band-is-not-idle) |
| <a id="the-battle-intro-banner-is-raised-from-a-top-seated-0x0303-placement-record"></a>[The battle-intro banner is raised from a top-seated `0x0303` placement record](re-do-not-re-walk/battle-presentation.md#the-battle-intro-banner-is-raised-from-a-top-seated-0x0303-placement-record) |
| <a id="_dat_8007bd84-is-a-mode-word-the-melee-kernel-branches-on"></a>[`_DAT_8007BD84` is a mode word the melee kernel branches on](re-do-not-re-walk/battle-presentation.md#_dat_8007bd84-is-a-mode-word-the-melee-kernel-branches-on) |
| <a id="a-phase-gated-effect-draw-is-the-candidate-for-the-arenas-object-1-dust-decal"></a>[A phase-gated effect draw is the candidate for the arena's object-1 dust decal](re-do-not-re-walk/battle-presentation.md#a-phase-gated-effect-draw-is-the-candidate-for-the-arenas-object-1-dust-decal) |
| <a id="the-scripted-boost-profile-is-the-international-releases-profile-for-every-fight"></a>[The scripted boost profile is "the international release's" profile for every fight](re-do-not-re-walk/battle.md#the-scripted-boost-profile-is-the-international-releases-profile-for-every-fight) |
| <a id="fun_801f3d3c-installs-a-queued-magic-follow-up-routine"></a>[`FUN_801F3D3C` installs a queued-magic follow-up routine](re-do-not-re-walk/battle.md#fun_801f3d3c-installs-a-queued-magic-follow-up-routine) |
| <a id="the-dynamic-slot-rewrite-was-never-0x10-and-0x1a-only"></a>[The dynamic-slot rewrite was never "`0x10` and `0x1A` only"](re-do-not-re-walk/battle.md#the-dynamic-slot-rewrite-was-never-0x10-and-0x1a-only) |
| <a id="a-level-up-is-not-a-heal"></a>[A level-up is not a heal](re-do-not-re-walk/battle.md#a-level-up-is-not-a-heal) |
| <a id="record-0x9c-is-not-a-magic-rank-counter"></a>[Record `+0x9C` is not a magic-rank counter](re-do-not-re-walk/battle.md#record-0x9c-is-not-a-magic-rank-counter) |
| <a id="fun_801dbb8c-is-not-the-party-readouts-registration"></a>[`FUN_801DBB8C` is not the party readout's registration](re-do-not-re-walk/battle.md#fun_801dbb8c-is-not-the-party-readouts-registration) |
| <a id="the-item-window-shows-the-pill"></a>[The item window shows the pill](re-do-not-re-walk/battle.md#the-item-window-shows-the-pill) |
| <a id="a-monster-strikes-displayed-focus-needs-another-endpoint"></a>[A monster strike's displayed focus needs another endpoint](re-do-not-re-walk/battle.md#a-monster-strikes-displayed-focus-needs-another-endpoint) |
| <a id="the-magic-chips-gate-reads-the-weapon-byte"></a>[The magic chip's gate reads the weapon byte](re-do-not-re-walk/battle.md#the-magic-chips-gate-reads-the-weapon-byte) |
| <a id="op-0x4e-sub-op-family---every-sub-op-09-is-a-compare"></a>[Op-0x4E sub-op family - every sub-op 0..9 is a compare](re-do-not-re-walk/battle.md#op-0x4e-sub-op-family---every-sub-op-09-is-a-compare) |
| <a id="gaza-2-0x51-park---the-two-falsified-generators"></a>[Gaza 2 0x51 park - the two falsified generators](re-do-not-re-walk/battle.md#gaza-2-0x51-park---the-two-falsified-generators) |
| <a id="0x801cfa48-is-a-mid-function-citation-aliased-to-another-overlay"></a>[`0x801CFA48` is a mid-function citation aliased to another overlay](re-do-not-re-walk/battle.md#0x801cfa48-is-a-mid-function-citation-aliased-to-another-overlay) |
| <a id="the-slot-cabinet-is-in-neither-the-art-pack-nor-any-prim-a-traced-slot-function-emits"></a>[The slot cabinet is in neither the art pack nor any prim a traced slot function emits](re-do-not-re-walk/battle.md#the-slot-cabinet-is-in-neither-the-art-pack-nor-any-prim-a-traced-slot-function-emits) |
| <a id="the-slots-dat_801d4134--0x10-is-a-sub-row-landing-nudge"></a>[The slot's `DAT_801d4134 * 0x10` is a sub-row landing nudge](re-do-not-re-walk/battle.md#the-slots-dat_801d4134--0x10-is-a-sub-row-landing-nudge) |
| <a id="ctx0x26-is-a-boss-phase-counter-and-ctx0xd-is-a-dead-store"></a>[`ctx[+0x26]` is a boss phase counter and `ctx[+0xD]` is a dead store](re-do-not-re-walk/battle.md#ctx0x26-is-a-boss-phase-counter-and-ctx0xd-is-a-dead-store) |
| <a id="0x801e3a200x801e3a64-is-the-miracle-continuation"></a>[`0x801E3A20..0x801E3A64` is the Miracle continuation](re-do-not-re-walk/battle.md#0x801e3a200x801e3a64-is-the-miracle-continuation) |
| <a id="the-miracle-marker-is-armed-by-an-input-recognizer-fun_801e91e8s-caller"></a>[The Miracle marker is armed by an input recognizer (`FUN_801E91E8`'s caller)](re-do-not-re-walk/battle.md#the-miracle-marker-is-armed-by-an-input-recognizer-fun_801e91e8s-caller) |
| <a id="dat_8007bd10-is-a-per-slot-control-mode-byte"></a>[`DAT_8007BD10` is a per-slot control-mode byte](re-do-not-re-walk/battle.md#dat_8007bd10-is-a-per-slot-control-mode-byte) |
| <a id="the-spell-records-0x01-effect-class-byte-is-undecoded"></a>[The spell record's `+0x01` effect-class byte is undecoded](re-do-not-re-walk/battle.md#the-spell-records-0x01-effect-class-byte-is-undecoded) |

## Audio / sound driver

Readings: [`audio.md`](re-do-not-re-walk/audio.md).

| Detailed write-up |
|---|
| <a id="fun_8003de7c1-waits-out-the-last-voice-clips-span"></a>[`FUN_8003DE7C(1)` waits out the last voice clip's span](re-do-not-re-walk/audio.md#fun_8003de7c1-waits-out-the-last-voice-clips-span) |
| <a id="zeto_call_wave_mid_casts-5-db-is-not-a-volume-path"></a>[`zeto_call_wave_mid_cast`'s `+5` dB is not a volume path](re-do-not-re-walk/audio.md#zeto_call_wave_mid_casts-5-db-is-not-a-volume-path) |
| <a id="retail-does-not-park-a-key-on-behind-an-spu-transfer"></a>[Retail does not park a key-on behind an SPU transfer](re-do-not-re-walk/audio.md#retail-does-not-park-a-key-on-behind-an-spu-transfer) |
| <a id="the-cue-funnels-de-dup-word-is-not-dead"></a>[The cue funnels' de-dup word is not dead](re-do-not-re-walk/audio.md#the-cue-funnels-de-dup-word-is-not-dead) |
| <a id="a-flees-silent-steps-are-not-the-0x800478c0-gate"></a>[A flee's silent steps are not the `0x800478C0` gate](re-do-not-re-walk/audio.md#a-flees-silent-steps-are-not-the-0x800478c0-gate) |
| <a id="the-battle-track-does-not-start-during-the-spin"></a>[The battle track does not start during the spin](re-do-not-re-walk/audio.md#the-battle-track-does-not-start-during-the-spin) |
| <a id="op-0x35-sub-op-9-was-never-a-queue"></a>[Op-`0x35` sub-op 9 was never a queue](re-do-not-re-walk/audio.md#op-0x35-sub-op-9-was-never-a-queue) |
| <a id="the-256-slot-spu-address-run-that-was-really-a-clut"></a>[The 256-slot SPU-address run that was really a CLUT](re-do-not-re-walk/audio.md#the-256-slot-spu-address-run-that-was-really-a-clut) |
| <a id="bsedat-three-readings-the-gp0x678-trace-overturned"></a>[bse.dat: three readings the gp+0x678 trace overturned](re-do-not-re-walk/audio.md#bsedat-three-readings-the-gp0x678-trace-overturned) |
| <a id="bsedat-carries-a-second-record-family-with-a-resident-consumer"></a>[`bse.dat` carries a second record family with a resident consumer](re-do-not-re-walk/audio.md#bsedat-carries-a-second-record-family-with-a-resident-consumer) |

## Title / boot / overlays

Readings: [`title-boot-overlays.md`](re-do-not-re-walk/title-boot-overlays.md).

| Detailed write-up |
|---|
| <a id="the-title-sub-mode-word-lives-at-0x801dd920-and-0x02-is-a-screen-a-player-can-see"></a>[The title sub-mode word lives at `0x801DD920`, and `0x02` is a screen a player can see](re-do-not-re-walk/title-boot-overlays.md#the-title-sub-mode-word-lives-at-0x801dd920-and-0x02-is-a-screen-a-player-can-see) |
| <a id="the-attract-sequence-can-be-armed-from-any-title-sub-mode"></a>[The attract sequence can be armed from any title sub-mode](re-do-not-re-walk/title-boot-overlays.md#the-attract-sequence-can-be-armed-from-any-title-sub-mode) |
| <a id="there-is-exactly-one-master-mode-2-writer-at-0x801dfc00"></a>[There is exactly one master-mode-`2` writer, at `0x801DFC00`](re-do-not-re-walk/title-boot-overlays.md#there-is-exactly-one-master-mode-2-writer-at-0x801dfc00) |
| <a id="the-title-slider-state-0xeb4-is-clamped-to-0-0x2c"></a>[The title slider `state[-0xEB4]` is clamped to `[0, 0x2C]`](re-do-not-re-walk/title-boot-overlays.md#the-title-slider-state-0xeb4-is-clamped-to-0-0x2c) |
| <a id="the-title-screen-is-loaded-before-the-mode-table-is-consulted"></a>[The title screen is loaded before the mode table is consulted](re-do-not-re-walk/title-boot-overlays.md#the-title-screen-is-loaded-before-the-mode-table-is-consulted) |
| <a id="fun_801dd35c-lives-in-an-unindexed-protdat-gap-between-entries-899-and-900"></a>[`FUN_801DD35C` lives in an unindexed PROT.DAT gap between entries 899 and 900](re-do-not-re-walk/title-boot-overlays.md#fun_801dd35c-lives-in-an-unindexed-protdat-gap-between-entries-899-and-900) |
| <a id="fun_8003eae4s-flags-are-consumed-by-an-untraced-cd-driver"></a>[`FUN_8003EAE4`'s flags are consumed by an untraced CD driver](re-do-not-re-walk/title-boot-overlays.md#fun_8003eae4s-flags-are-consumed-by-an-untraced-cd-driver) |
| <a id="0x801ce9c0-is-an-entry-point-in-no-image-so-mode-16-is-a-stripped-dev-path"></a>[`0x801CE9C0` is an entry point in no image, so mode 16 is a stripped dev path](re-do-not-re-walk/title-boot-overlays.md#0x801ce9c0-is-an-entry-point-in-no-image-so-mode-16-is-a-stripped-dev-path) |
| <a id="fun_801ce9c0-draws-the-publisher-logos"></a>[`FUN_801CE9C0` draws the publisher logos](re-do-not-re-walk/title-boot-overlays.md#fun_801ce9c0-draws-the-publisher-logos) |
| <a id="scea-unfolds-as-a-2x2-grid-of-32-row-strips"></a>[SCEA unfolds as a 2x2 grid of 32-row strips](re-do-not-re-walk/title-boot-overlays.md#scea-unfolds-as-a-2x2-grid-of-32-row-strips) |
| <a id="0x801d06e0-is-a-shared_tail-with-no-jr-ra"></a>[`0x801D06E0` is a SHARED_TAIL with no `jr ra`](re-do-not-re-walk/title-boot-overlays.md#0x801d06e0-is-a-shared_tail-with-no-jr-ra) |

## Containers / placeholder slots

Readings: [`containers.md`](re-do-not-re-walk/containers.md).

| Detailed write-up |
|---|
| <a id="assets-named-by-the-entry-the-over-read-window-started-in"></a>[Assets named by the entry the over-read window started in](re-do-not-re-walk/containers.md#assets-named-by-the-entry-the-over-read-window-started-in) |
| <a id="pochi-fill-slots-as-stale-mastering-scratch"></a>[Pochi-fill slots as stale mastering scratch](re-do-not-re-walk/containers.md#pochi-fill-slots-as-stale-mastering-scratch) |
| <a id="concatenated-sub-streams-in-a-scene_tmd_stream-entry"></a>[Concatenated sub-streams in a `scene_tmd_stream` entry](re-do-not-re-walk/containers.md#concatenated-sub-streams-in-a-scene_tmd_stream-entry) |
| <a id="the-backdrop-shell-is-drawn-once-so-no-completion-exists"></a>["The backdrop shell is drawn once, so no completion exists"](re-do-not-re-walk/containers.md#the-backdrop-shell-is-drawn-once-so-no-completion-exists) |
| <a id="field-pack-was-never-a-format"></a>["Field-pack" was never a format](re-do-not-re-walk/containers.md#field-pack-was-never-a-format) |
| <a id="the-prescripts-per-scene-secondary-header-is-the-next-entry"></a>[The prescript's "per-scene secondary header" is the next entry](re-do-not-re-walk/containers.md#the-prescripts-per-scene-secondary-header-is-the-next-entry) |
| <a id="prot-0892-a-12-mb-lzs-container-or-a-truncated-data_field-stream"></a>[PROT 0892: a 12 MB LZS container, or a truncated DATA_FIELD stream](re-do-not-re-walk/containers.md#prot-0892-a-12-mb-lzs-container-or-a-truncated-data_field-stream) |
| <a id="prot-1221--1222-have-no-loader-because-no-image-names-raw-toc-0x4c7--0x4c8"></a>[PROT 1221 / 1222 have no loader, because no image names raw TOC `0x4C7` / `0x4C8`](re-do-not-re-walk/containers.md#prot-1221--1222-have-no-loader-because-no-image-names-raw-toc-0x4c7--0x4c8) |

## Field / locomotion

Readings: [`field-scripts.md`](re-do-not-re-walk/field-scripts.md), [`field.md`](re-do-not-re-walk/field.md).

| Detailed write-up |
|---|
| <a id="op-0x43-sub-36-as-a-timed-sound-register-ramp"></a>[Op-0x43 sub-3..6 as a timed sound-register ramp](re-do-not-re-walk/field-scripts.md#op-0x43-sub-36-as-a-timed-sound-register-ramp) |
| <a id="270-undumped-field-overlay-functions-recomp-dispatch-entry-seeds"></a>[270 undumped field-overlay functions (recomp dispatch-entry seeds)](re-do-not-re-walk/field-scripts.md#270-undumped-field-overlay-functions-recomp-dispatch-entry-seeds) |
| <a id="fun_801dfb10-is-a-scripted-player-turn-state-machine"></a>[`FUN_801dfb10` is a scripted player-turn state machine](re-do-not-re-walk/field-scripts.md#fun_801dfb10-is-a-scripted-player-turn-state-machine) |
| <a id="a-scene-with-no-0x3f-in-its-man-has-no-door"></a>[A scene with no `0x3F` in its MAN has no door](re-do-not-re-walk/field-scripts.md#a-scene-with-no-0x3f-in-its-man-has-no-door) |
| <a id="field-vm-op-0x45-sub-0xc0-returns-the-operand-s16-as-the-next-pc"></a>[Field-VM op `0x45` sub `0xC0` returns the operand `s16` as the next PC](re-do-not-re-walk/field-scripts.md#field-vm-op-0x45-sub-0xc0-returns-the-operand-s16-as-the-next-pc) |
| <a id="op-0x43-subs-01ab-resume-at-an-operand-s16"></a>[Op `0x43` subs 0/1/A/B resume at an operand `s16`](re-do-not-re-walk/field-scripts.md#op-0x43-subs-01ab-resume-at-an-operand-s16) |
| <a id="the-reachable-bands-record-force-walks-the-player-through-the-wall"></a>[The reachable band's record force-walks the player through the wall](re-do-not-re-walk/field.md#the-reachable-bands-record-force-walks-the-player-through-the-wall) |
| <a id="fun_801f12d0-read-from-the-overlay_0897-dump"></a>[`FUN_801F12D0` read from the `overlay_0897` dump](re-do-not-re-walk/field.md#fun_801f12d0-read-from-the-overlay_0897-dump) |
| <a id="a-second-stage-id-writer-at-0x801fd514-in-the-0897-band"></a>[A second stage-id writer "at `0x801FD514` in the 0897 band"](re-do-not-re-walk/field.md#a-second-stage-id-writer-at-0x801fd514-in-the-0897-band) |
| <a id="0x801d84b4-is-inter-function-padding"></a>[`0x801D84B4` is inter-function padding](re-do-not-re-walk/field.md#0x801d84b4-is-inter-function-padding) |
| <a id="a-frontier-ladder-scene-that-will-not-walk-is-a-scene-or-a-seat-problem"></a>[A frontier-ladder scene that will not walk is a scene or a seat problem](re-do-not-re-walk/field.md#a-frontier-ladder-scene-that-will-not-walk-is-a-scene-or-a-seat-problem) |

## No overlay function lives below `0x801CE818`

Readings: [`overlay-band.md`](re-do-not-re-walk/overlay-band.md).

## Menus / UI

Readings: [`menus-ui.md`](re-do-not-re-walk/menus-ui.md).

| Detailed write-up |
|---|
| <a id="the-save-screens-block-grid-has-a-sixteenth-return-cell"></a>[The save screen's block grid has a sixteenth Return cell](re-do-not-re-walk/menus-ui.md#the-save-screens-block-grid-has-a-sixteenth-return-cell) |
| <a id="0x801e5ae8-is-a-shared-armament-placer-that-fun_801d71f0-calls"></a>[`0x801E5AE8` is a shared armament placer that `FUN_801D71F0` calls](re-do-not-re-walk/menus-ui.md#0x801e5ae8-is-a-shared-armament-placer-that-fun_801d71f0-calls) |
| <a id="the-discs-item-population-is-far-below-128-so-a-half-window-bag-cannot-fill"></a>[The disc's item population is far below 128, so a half-window bag cannot fill](re-do-not-re-walk/menus-ui.md#the-discs-item-population-is-far-below-128-so-a-half-window-bag-cannot-fill) |
| <a id="item-effect-flag-0x40-is-consumed-by-the-item-info-panel-fun_801d0f1c"></a>[Item-effect flag `0x40` is consumed by the item-info panel `FUN_801D0F1C`](re-do-not-re-walk/menus-ui.md#item-effect-flag-0x40-is-consumed-by-the-item-info-panel-fun_801d0f1c) |

## Rendering / camera

Readings: [`rendering-camera.md`](re-do-not-re-walk/rendering-camera.md).

| Detailed write-up |
|---|
| <a id="zetos-big-wave-idle-is-not-a-pass-older"></a>[Zeto's Big Wave idle is not a pass older](re-do-not-re-walk/rendering-camera.md#zetos-big-wave-idle-is-not-a-pass-older) |
| <a id="the-engines-big-wave-opening-is-not-a-pass-longer"></a>[The engine's Big Wave opening is not a pass longer](re-do-not-re-walk/rendering-camera.md#the-engines-big-wave-opening-is-not-a-pass-longer) |

## Measurement readings

Readings: [`measurement.md`](re-do-not-re-walk/measurement.md).

| Detailed write-up |
|---|
| <a id="two-overlay-lengths-that-were-the-neighbours-sectors"></a>[Two overlay lengths that were the neighbour's sectors](re-do-not-re-walk/measurement.md#two-overlay-lengths-that-were-the-neighbours-sectors) |

## Related pages

- [`open-rev-eng-threads.md`](open-rev-eng-threads.md) - the live hunts.
- [`re-settled-threads.md`](re-settled-threads.md) - the answered questions, each with an evidence grade.
- [`docs/tooling/ghidra.md` § decompiler artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims) - the seven C-rendering artifacts that produced several of the readings above.
- [`docs/tooling/call-target-integrity.md`](../tooling/call-target-integrity.md) - why a decoded `jal` target is a property of the bytes, not the load base.
