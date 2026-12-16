# Falsified RE readings - do not re-walk

This register lists hypotheses about Legaia's runtime that were disproved, with
the reasoning. Each was a *plausible* reading of the data, so the same idea is
likely to occur to someone else. Check here before relying on a reading that
looks obvious.

Every entry has the same three parts: **the reading** and why it looked
right, **why it is wrong** (the decisive instruction, capture or count), and
**what is true instead**, with a link to the page that holds the answer. Each area
page opens with a table of one-line entries (`Thread | Verdict | Why`, the *Why* cell
starting "Plausible: ..."); an entry that needs more room is a `###` section after
the table.

If new evidence reopens a row, move it back to
[`open-rev-eng-threads.md`](open-rev-eng-threads.md) rather than editing the
verdict in place, so that the record of why it was rejected is kept. The
answered questions are in [`re-settled-threads.md`](re-settled-threads.md).

Two causes account for many of the entries. **VA aliasing**: a virtual address
(VA) alone does not identify a function, because the overlay code images the
game loads at runtime share RAM windows, so slot-A and slot-B overlays host
different code at the same VA and a dump labelled by address can be a different
function entirely. **Ghidra's collapsed switch**: a jump table's arms can render
as bare `break`s or as fake `FUN_x` calls, which suggests opcode behaviour that
the raw table does not have.

This page is the index. The readings are on one page per area under
[`re-do-not-re-walk/`](re-do-not-re-walk/battle.md):

| Area | Pages | Covers |
|---|---|---|
| [World map / kingdom bundles](#world-map--kingdom-bundles) | [`world-map.md`](re-do-not-re-walk/world-map.md) | Kingdom bundles and the slot-4 animation bank. |
| [Battle / arts / level-up](#battle--arts--level-up) | [`battle-casts.md`](re-do-not-re-walk/battle-casts.md), [`battle-presentation.md`](re-do-not-re-walk/battle-presentation.md), [`battle.md`](re-do-not-re-walk/battle.md) | Battle load, the action state machine, damage, the HUD, Muscle Dome, boss softlocks. |
| [Audio / sound driver](#audio--sound-driver) | [`audio.md`](re-do-not-re-walk/audio.md) | Sound driver, SPU transfers, audio-level globals. |
| [Title / boot / overlays](#title--boot--overlays) | [`title-boot-overlays.md`](re-do-not-re-walk/title-boot-overlays.md) | Boot order, the title screen and overlay identity. |
| [Containers / placeholder slots](#containers--placeholder-slots) | [`containers.md`](re-do-not-re-walk/containers.md) | PROT entries, placeholder slots and stream layouts - most of them caused by an entry size that read past the end. |
| [Field / locomotion](#field--locomotion) | [`field-scripts.md`](re-do-not-re-walk/field-scripts.md), [`field.md`](re-do-not-re-walk/field.md) | Field overlay: locomotion, move-VM opcodes, the prologue grade, phantom function entries. |
| [No overlay function lives below `0x801CE818`](#no-overlay-function-lives-below-0x801ce818) | [`overlay-band.md`](re-do-not-re-walk/overlay-band.md) | Slot A begins at `0x801CE818`; a "function" printed below it belongs to no runtime image. |
| [Menus / UI](#menus--ui) | [`menus-ui.md`](re-do-not-re-walk/menus-ui.md) | The pause menu and the window-widget interpreter. |
| [Rendering / camera](#rendering--camera) | [`rendering-camera.md`](re-do-not-re-walk/rendering-camera.md) | Readings about the draw path - including a defect that was produced by the tool measuring it. |
| [Measurement readings](#measurement-readings) | [`measurement.md`](re-do-not-re-walk/measurement.md) | Claims about the project's own instruments. In several, the count was right and the explanation for it was wrong. |

The sections below list each area's detailed write-ups. The anchors on this page are the ones those
write-ups had when the register was a single page, so an older link to `re-do-not-re-walk.md#<reading>`
lands on the row that links to the write-up's current home.

## World map / kingdom bundles

Readings: [`world-map.md`](re-do-not-re-walk/world-map.md).

| Detailed write-up |
|---|
| <a id="slot-4-as-a-vertex-pool"></a><a id="slot-4-is-a-gte-vertex-pool-walked-by-an-unpinned-cluster-a-command-stream"></a>[Slot 4 as a vertex pool](re-do-not-re-walk/world-map.md#slot-4-as-a-vertex-pool) |
| <a id="consumer-of-the-lit-prim-handlers"></a><a id="the-world-map-slot-4-landmark-meshes-are-the-consumer-of-the-lit-prim-handlers"></a>[Consumer of the lit prim handlers](re-do-not-re-walk/world-map.md#consumer-of-the-lit-prim-handlers) |
| <a id="op-4c-12"></a><a id="op-4c-12-is-the-scene-entry-screen-fade"></a>[Op `4C 12`](re-do-not-re-walk/world-map.md#op-4c-12) |
| <a id="hardware-light-in-the-field"></a><a id="the-field-runs-no-hardware-light-source"></a>[Hardware light in the field](re-do-not-re-walk/world-map.md#hardware-light-in-the-field) |

## Battle / arts / level-up

Readings: [`battle-casts.md`](re-do-not-re-walk/battle-casts.md), [`battle-presentation.md`](re-do-not-re-walk/battle-presentation.md), [`battle.md`](re-do-not-re-walk/battle.md).

| Detailed write-up |
|---|
| <a id="the-dome-victory-caption"></a><a id="the-dome-victory-caption-is-not-a-prize"></a>[The dome victory caption](re-do-not-re-walk/battle-casts.md#the-dome-victory-caption) |
| <a id="the-cast-module-blocker-was-named-wrong"></a>[The cast-module blocker](re-do-not-re-walk/battle-casts.md#the-cast-module-blocker) |
| <a id="a-shared-library-tail-in-the-slot-b-modules"></a><a id="the-slot-b-module-band-shares-a-library-tail"></a>[A shared library tail in the slot-B modules](re-do-not-re-walk/battle-casts.md#a-shared-library-tail-in-the-slot-b-modules) |
| <a id="the-slot-b-band-four-readings-the-whole-band-dump-overturned"></a>[Four readings of the slot-B band](re-do-not-re-walk/battle-casts.md#four-readings-of-the-slot-b-band) |
| <a id="summon-draws-per-frame"></a><a id="the-summon-draw-runs-35-64-times-a-frame"></a>[Summon draws per frame](re-do-not-re-walk/battle-casts.md#summon-draws-per-frame) |
| <a id="iotas-dark-frame"></a><a id="iotas-dark-frame-as-a-plane-fight"></a>[Iota's dark frame](re-do-not-re-walk/battle-casts.md#iotas-dark-frame) |
| <a id="thunder-storms-bright-centre"></a><a id="thunder-storms-bright-centre-as-a-ribbon-drawn-several-times"></a>[Thunder Storm's bright centre](re-do-not-re-walk/battle-casts.md#thunder-storms-bright-centre) |
| <a id="the-flash-ramp"></a><a id="the-flash-ramp-is-the-arts-announcement-banner"></a>[The flash ramp](re-do-not-re-walk/battle-presentation.md#the-flash-ramp) |
| <a id="fill-of-the-battle-message-banner"></a><a id="the-battle-message-banner-has-no-interior-fill"></a>[Fill of the battle message banner](re-do-not-re-walk/battle-presentation.md#fill-of-the-battle-message-banner) |
| <a id="a-kind-named-by-its-seat-can-name-the-wrong-record"></a>[Widget kinds named after the wrong record](re-do-not-re-walk/battle-presentation.md#widget-kinds-named-after-the-wrong-record) |
| <a id="fun_801dbc30"></a><a id="fun_801dbc30-is-not-the-battle-name-plate"></a>[`FUN_801DBC30`](re-do-not-re-walk/battle-presentation.md#fun_801dbc30) |
| <a id="muscle-dome-as-a-card-battle"></a><a id="muscle-dome-was-never-a-card-battle"></a>[Muscle Dome as a card battle](re-do-not-re-walk/battle-presentation.md#muscle-dome-as-a-card-battle) |
| <a id="the-attack-camera"></a><a id="the-attack-camera-was-never-an-arm-choice"></a>[The attack camera](re-do-not-re-walk/battle-presentation.md#the-attack-camera) |
| <a id="the-case-6-party-arm"></a><a id="the-case-6-party-arm-is-the-battle-over-framing"></a>[The case-6 party arm](re-do-not-re-walk/battle-presentation.md#the-case-6-party-arm) |
| <a id="the-done-band"></a><a id="the-done-band-is-not-idle"></a>[The Done band](re-do-not-re-walk/battle-presentation.md#the-done-band) |
| <a id="placement-of-the-battle-intro-banner"></a><a id="the-battle-intro-banner-is-raised-from-a-top-seated-0x0303-placement-record"></a>[Placement of the battle-intro banner](re-do-not-re-walk/battle-presentation.md#placement-of-the-battle-intro-banner) |
| <a id="_dat_8007bd84"></a><a id="_dat_8007bd84-is-a-mode-word-the-melee-kernel-branches-on"></a>[`_DAT_8007BD84`](re-do-not-re-walk/battle-presentation.md#_dat_8007bd84) |
| <a id="the-arenas-object-1-dust-decal"></a><a id="a-phase-gated-effect-draw-is-the-candidate-for-the-arenas-object-1-dust-decal"></a>[The arena's object-1 dust decal](re-do-not-re-walk/battle-presentation.md#the-arenas-object-1-dust-decal) |
| <a id="the-scripted-fight-stat-boost"></a><a id="the-scripted-boost-profile-is-the-international-releases-profile-for-every-fight"></a>[The scripted-fight stat boost](re-do-not-re-walk/battle.md#the-scripted-fight-stat-boost) |
| <a id="fun_801f3d3c"></a><a id="fun_801f3d3c-installs-a-queued-magic-follow-up-routine"></a>[`FUN_801F3D3C`](re-do-not-re-walk/battle.md#fun_801f3d3c) |
| <a id="the-dynamic-slot-rewrite"></a><a id="the-dynamic-slot-rewrite-was-never-0x10-and-0x1a-only"></a>[The dynamic-slot rewrite](re-do-not-re-walk/battle.md#the-dynamic-slot-rewrite) |
| <a id="hp-and-mp-at-a-level-up"></a><a id="a-level-up-is-not-a-heal"></a>[HP and MP at a level-up](re-do-not-re-walk/battle.md#hp-and-mp-at-a-level-up) |
| <a id="record-0x9c"></a><a id="record-0x9c-is-not-a-magic-rank-counter"></a>[Record `+0x9C`](re-do-not-re-walk/battle.md#record-0x9c) |
| <a id="fun_801dbb8c"></a><a id="fun_801dbb8c-is-not-the-party-readouts-registration"></a>[`FUN_801DBB8C`](re-do-not-re-walk/battle.md#fun_801dbb8c) |
| <a id="hud-shown-with-the-item-window"></a><a id="the-item-window-shows-the-pill"></a>[HUD shown with the item window](re-do-not-re-walk/battle.md#hud-shown-with-the-item-window) |
| <a id="camera-focus-of-a-monsters-strike"></a><a id="a-monster-strikes-displayed-focus-needs-another-endpoint"></a>[Camera focus of a monster's strike](re-do-not-re-walk/battle.md#camera-focus-of-a-monsters-strike) |
| <a id="gate-of-the-magic-chip"></a><a id="the-magic-chips-gate-reads-the-weapon-byte"></a>[Gate of the magic chip](re-do-not-re-walk/battle.md#gate-of-the-magic-chip) |
| <a id="op-0x4e-sub-ops-09"></a><a id="op-0x4e-sub-op-family---every-sub-op-09-is-a-compare"></a>[Op-`0x4E` sub-ops `0..9`](re-do-not-re-walk/battle.md#op-0x4e-sub-ops-09) |
| <a id="the-gaza-2-stop-at-state-0x51"></a><a id="gaza-2-0x51-park---the-two-falsified-generators"></a>[The Gaza 2 stop at state `0x51`](re-do-not-re-walk/battle.md#the-gaza-2-stop-at-state-0x51) |
| <a id="0x801cfa48"></a><a id="0x801cfa48-is-a-mid-function-citation-aliased-to-another-overlay"></a>[`0x801CFA48`](re-do-not-re-walk/battle.md#0x801cfa48) |
| <a id="source-of-the-slot-machines-cabinet"></a><a id="the-slot-cabinet-is-in-neither-the-art-pack-nor-any-prim-a-traced-slot-function-emits"></a>[Source of the slot machine's cabinet](re-do-not-re-walk/battle.md#source-of-the-slot-machines-cabinet) |
| <a id="the-slot-machines-dat_801d4134--0x10"></a><a id="the-slots-dat_801d4134--0x10-is-a-sub-row-landing-nudge"></a>[The slot machine's `DAT_801d4134 * 0x10`](re-do-not-re-walk/battle.md#the-slot-machines-dat_801d4134--0x10) |
| <a id="ctx0x26-and-ctx0xd"></a><a id="ctx0x26-is-a-boss-phase-counter-and-ctx0xd-is-a-dead-store"></a>[`ctx[+0x26]` and `ctx[+0xD]`](re-do-not-re-walk/battle.md#ctx0x26-and-ctx0xd) |
| <a id="0x801e3a200x801e3a64"></a><a id="0x801e3a200x801e3a64-is-the-miracle-continuation"></a>[`0x801E3A20..0x801E3A64`](re-do-not-re-walk/battle.md#0x801e3a200x801e3a64) |
| <a id="source-of-the-miracle-marker"></a><a id="the-miracle-marker-is-armed-by-an-input-recognizer-fun_801e91e8s-caller"></a>[Source of the Miracle marker](re-do-not-re-walk/battle.md#source-of-the-miracle-marker) |
| <a id="dat_8007bd10"></a><a id="dat_8007bd10-is-a-per-slot-control-mode-byte"></a>[`DAT_8007BD10`](re-do-not-re-walk/battle.md#dat_8007bd10) |
| <a id="the-spell-records-0x01-byte"></a><a id="the-spell-records-0x01-effect-class-byte-is-undecoded"></a>[The spell record's `+0x01` byte](re-do-not-re-walk/battle.md#the-spell-records-0x01-byte) |

## Audio / sound driver

Readings: [`audio.md`](re-do-not-re-walk/audio.md).

| Detailed write-up |
|---|
| <a id="fun_8003de7c1-and-the-last-voice-clip"></a><a id="fun_8003de7c1-waits-out-the-last-voice-clips-span"></a>[`FUN_8003DE7C(1)` and the last voice clip](re-do-not-re-walk/audio.md#fun_8003de7c1-and-the-last-voice-clip) |
| <a id="level-of-zeto_call_wave_mid_cast"></a><a id="zeto_call_wave_mid_casts-5-db-is-not-a-volume-path"></a>[Level of `zeto_call_wave_mid_cast`](re-do-not-re-walk/audio.md#level-of-zeto_call_wave_mid_cast) |
| <a id="key-on-during-an-spu-transfer"></a><a id="retail-does-not-park-a-key-on-behind-an-spu-transfer"></a>[Key-on during an SPU transfer](re-do-not-re-walk/audio.md#key-on-during-an-spu-transfer) |
| <a id="the-cue-funnels-repeat-word"></a><a id="the-cue-funnels-de-dup-word-is-not-dead"></a>[The cue funnels' repeat word](re-do-not-re-walk/audio.md#the-cue-funnels-repeat-word) |
| <a id="silent-steps-during-a-flee"></a><a id="a-flees-silent-steps-are-not-the-0x800478c0-gate"></a>[Silent steps during a flee](re-do-not-re-walk/audio.md#silent-steps-during-a-flee) |
| <a id="start-of-the-battle-track"></a><a id="the-battle-track-does-not-start-during-the-spin"></a>[Start of the battle track](re-do-not-re-walk/audio.md#start-of-the-battle-track) |
| <a id="op-0x35-sub-op-9"></a><a id="op-0x35-sub-op-9-was-never-a-queue"></a>[Op-`0x35` sub-op 9](re-do-not-re-walk/audio.md#op-0x35-sub-op-9) |
| <a id="the-256-slot-spu-address-run-that-was-really-a-clut"></a>[A CLUT read as a 256-slot SPU-address run](re-do-not-re-walk/audio.md#a-clut-read-as-a-256-slot-spu-address-run) |
| <a id="bsedat-three-readings-the-gp0x678-trace-overturned"></a>[Three `bse.dat` readings disproved by the gp+0x678 trace](re-do-not-re-walk/audio.md#three-bsedat-readings-disproved-by-the-gp0x678-trace) |
| <a id="bsedat-carries-a-second-record-family-with-a-resident-consumer"></a>[`bse.dat` carries a second record family with a resident consumer](re-do-not-re-walk/audio.md#bsedat-carries-a-second-record-family-with-a-resident-consumer) |

## Title / boot / overlays

Readings: [`title-boot-overlays.md`](re-do-not-re-walk/title-boot-overlays.md).

| Detailed write-up |
|---|
| <a id="the-title-sub-mode-word"></a><a id="the-title-sub-mode-word-lives-at-0x801dd920-and-0x02-is-a-screen-a-player-can-see"></a>[The title sub-mode word](re-do-not-re-walk/title-boot-overlays.md#the-title-sub-mode-word) |
| <a id="arming-the-attract-sequence"></a><a id="the-attract-sequence-can-be-armed-from-any-title-sub-mode"></a>[Arming the attract sequence](re-do-not-re-walk/title-boot-overlays.md#arming-the-attract-sequence) |
| <a id="writers-of-master-mode-2"></a><a id="there-is-exactly-one-master-mode-2-writer-at-0x801dfc00"></a>[Writers of master mode `2`](re-do-not-re-walk/title-boot-overlays.md#writers-of-master-mode-2) |
| <a id="range-of-the-title-slider"></a><a id="the-title-slider-state-0xeb4-is-clamped-to-0-0x2c"></a>[Range of the title slider](re-do-not-re-walk/title-boot-overlays.md#range-of-the-title-slider) |
| <a id="load-order-of-the-title-screen"></a><a id="the-title-screen-is-loaded-before-the-mode-table-is-consulted"></a>[Load order of the title screen](re-do-not-re-walk/title-boot-overlays.md#load-order-of-the-title-screen) |
| <a id="location-of-fun_801dd35c"></a><a id="fun_801dd35c-lives-in-an-unindexed-protdat-gap-between-entries-899-and-900"></a>[Location of `FUN_801DD35C`](re-do-not-re-walk/title-boot-overlays.md#location-of-fun_801dd35c) |
| <a id="consumers-of-fun_8003eae4s-flags"></a><a id="fun_8003eae4s-flags-are-consumed-by-an-untraced-cd-driver"></a>[Consumers of `FUN_8003EAE4`'s flags](re-do-not-re-walk/title-boot-overlays.md#consumers-of-fun_8003eae4s-flags) |
| <a id="mode-16-and-0x801ce9c0"></a><a id="0x801ce9c0-is-an-entry-point-in-no-image-so-mode-16-is-a-stripped-dev-path"></a>[Mode 16 and `0x801CE9C0`](re-do-not-re-walk/title-boot-overlays.md#mode-16-and-0x801ce9c0) |
| <a id="drawing-of-the-publisher-logos"></a><a id="fun_801ce9c0-draws-the-publisher-logos"></a>[Drawing of the publisher logos](re-do-not-re-walk/title-boot-overlays.md#drawing-of-the-publisher-logos) |
| <a id="layout-of-the-scea-logo"></a><a id="scea-unfolds-as-a-2x2-grid-of-32-row-strips"></a>[Layout of the SCEA logo](re-do-not-re-walk/title-boot-overlays.md#layout-of-the-scea-logo) |
| <a id="0x801d06e0"></a><a id="0x801d06e0-is-a-shared_tail-with-no-jr-ra"></a>[`0x801D06E0`](re-do-not-re-walk/title-boot-overlays.md#0x801d06e0) |

## Containers / placeholder slots

Readings: [`containers.md`](re-do-not-re-walk/containers.md).

| Detailed write-up |
|---|
| <a id="assets-named-by-the-entry-the-over-read-window-started-in"></a>[Assets named by the entry the over-read window started in](re-do-not-re-walk/containers.md#assets-named-by-the-entry-the-over-read-window-started-in) |
| <a id="pochi-fill-slots"></a><a id="pochi-fill-slots-as-stale-mastering-scratch"></a>[Pochi-fill slots](re-do-not-re-walk/containers.md#pochi-fill-slots) |
| <a id="concatenated-sub-streams-in-a-scene_tmd_stream-entry"></a>[Concatenated sub-streams in a `scene_tmd_stream` entry](re-do-not-re-walk/containers.md#concatenated-sub-streams-in-a-scene_tmd_stream-entry) |
| <a id="completion-of-the-backdrop-shell"></a><a id="the-backdrop-shell-is-drawn-once-so-no-completion-exists"></a>[Completion of the backdrop shell](re-do-not-re-walk/containers.md#completion-of-the-backdrop-shell) |
| <a id="field-pack"></a><a id="field-pack-was-never-a-format"></a>["Field-pack"](re-do-not-re-walk/containers.md#field-pack) |
| <a id="the-prescripts-per-scene-secondary-header"></a><a id="the-prescripts-per-scene-secondary-header-is-the-next-entry"></a>[The prescript's "per-scene secondary header"](re-do-not-re-walk/containers.md#the-prescripts-per-scene-secondary-header) |
| <a id="prot-0892"></a><a id="prot-0892-a-12-mb-lzs-container-or-a-truncated-data_field-stream"></a>[PROT 0892](re-do-not-re-walk/containers.md#prot-0892) |
| <a id="loader-of-prot-1221--1222"></a><a id="prot-1221--1222-have-no-loader-because-no-image-names-raw-toc-0x4c7--0x4c8"></a>[Loader of PROT 1221 / 1222](re-do-not-re-walk/containers.md#loader-of-prot-1221--1222) |

## Field / locomotion

Readings: [`field-scripts.md`](re-do-not-re-walk/field-scripts.md), [`field.md`](re-do-not-re-walk/field.md).

| Detailed write-up |
|---|
| <a id="op-0x43-subs-36"></a><a id="op-0x43-sub-36-as-a-timed-sound-register-ramp"></a>[Op-`0x43` subs 3..6](re-do-not-re-walk/field-scripts.md#op-0x43-subs-36) |
| <a id="the-270-undumped-field-overlay-entries"></a><a id="270-undumped-field-overlay-functions-recomp-dispatch-entry-seeds"></a>[The 270 undumped field-overlay entries](re-do-not-re-walk/field-scripts.md#the-270-undumped-field-overlay-entries) |
| <a id="fun_801dfb10"></a><a id="fun_801dfb10-is-a-scripted-player-turn-state-machine"></a>[`FUN_801dfb10`](re-do-not-re-walk/field-scripts.md#fun_801dfb10) |
| <a id="scenes-with-no-0x3f-in-their-man"></a><a id="a-scene-with-no-0x3f-in-its-man-has-no-door"></a>[Scenes with no `0x3F` in their MAN](re-do-not-re-walk/field-scripts.md#scenes-with-no-0x3f-in-their-man) |
| <a id="field-vm-op-0x45-sub-0xc0"></a><a id="field-vm-op-0x45-sub-0xc0-returns-the-operand-s16-as-the-next-pc"></a>[Field-VM op `0x45` sub `0xC0`](re-do-not-re-walk/field-scripts.md#field-vm-op-0x45-sub-0xc0) |
| <a id="op-0x43-subs-01ab"></a><a id="op-0x43-subs-01ab-resume-at-an-operand-s16"></a>[Op `0x43` subs 0/1/A/B](re-do-not-re-walk/field-scripts.md#op-0x43-subs-01ab) |
| <a id="walk-record-in-the-reachable-band"></a><a id="the-reachable-bands-record-force-walks-the-player-through-the-wall"></a>[Walk record in the reachable band](re-do-not-re-walk/field.md#walk-record-in-the-reachable-band) |
| <a id="fun_801f12d0-read-from-the-overlay_0897-dump"></a>[`FUN_801F12D0` read from the `overlay_0897` dump](re-do-not-re-walk/field.md#fun_801f12d0-read-from-the-overlay_0897-dump) |
| <a id="stage-id-writer-at-0x801fd514"></a><a id="a-second-stage-id-writer-at-0x801fd514-in-the-0897-band"></a>[Stage-id writer at `0x801FD514`](re-do-not-re-walk/field.md#stage-id-writer-at-0x801fd514) |
| <a id="0x801d84b4"></a><a id="0x801d84b4-is-inter-function-padding"></a>[`0x801D84B4`](re-do-not-re-walk/field.md#0x801d84b4) |
| <a id="frontier-ladder-scenes-that-do-not-walk"></a><a id="a-frontier-ladder-scene-that-will-not-walk-is-a-scene-or-a-seat-problem"></a>[Frontier-ladder scenes that do not walk](re-do-not-re-walk/field.md#frontier-ladder-scenes-that-do-not-walk) |

## No overlay function lives below `0x801CE818`

Readings: [`overlay-band.md`](re-do-not-re-walk/overlay-band.md).

## Menus / UI

Readings: [`menus-ui.md`](re-do-not-re-walk/menus-ui.md).

| Detailed write-up |
|---|
| <a id="the-save-screens-block-grid"></a><a id="the-save-screens-block-grid-has-a-sixteenth-return-cell"></a>[The save screen's block grid](re-do-not-re-walk/menus-ui.md#the-save-screens-block-grid) |
| <a id="0x801e5ae8"></a><a id="0x801e5ae8-is-a-shared-armament-placer-that-fun_801d71f0-calls"></a>[`0x801E5AE8`](re-do-not-re-walk/menus-ui.md#0x801e5ae8) |
| <a id="filling-the-bag"></a><a id="the-discs-item-population-is-far-below-128-so-a-half-window-bag-cannot-fill"></a>[Filling the bag](re-do-not-re-walk/menus-ui.md#filling-the-bag) |
| <a id="item-effect-flag-0x40"></a><a id="item-effect-flag-0x40-is-consumed-by-the-item-info-panel-fun_801d0f1c"></a>[Item-effect flag `0x40`](re-do-not-re-walk/menus-ui.md#item-effect-flag-0x40) |

## Rendering / camera

Readings: [`rendering-camera.md`](re-do-not-re-walk/rendering-camera.md).

| Detailed write-up |
|---|
| <a id="zetos-idle-in-big-wave"></a><a id="zetos-big-wave-idle-is-not-a-pass-older"></a>[Zeto's idle in Big Wave](re-do-not-re-walk/rendering-camera.md#zetos-idle-in-big-wave) |
| <a id="length-of-big-waves-opening"></a><a id="the-engines-big-wave-opening-is-not-a-pass-longer"></a>[Length of Big Wave's opening](re-do-not-re-walk/rendering-camera.md#length-of-big-waves-opening) |

## Measurement readings

Readings: [`measurement.md`](re-do-not-re-walk/measurement.md).

| Detailed write-up |
|---|
| <a id="two-overlay-lengths"></a><a id="two-overlay-lengths-that-were-the-neighbours-sectors"></a>[Two overlay lengths](re-do-not-re-walk/measurement.md#two-overlay-lengths) |

## Related pages

- [`open-rev-eng-threads.md`](open-rev-eng-threads.md) - the live hunts.
- [`re-settled-threads.md`](re-settled-threads.md) - the answered questions, each with an evidence grade.
- [`docs/tooling/ghidra.md` § decompiler artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims) - the seven C-rendering artifacts that produced several of the readings above.
- [`docs/tooling/call-target-integrity.md`](../tooling/call-target-integrity.md) - why a decoded `jal` target is a property of the bytes, not the load base.
