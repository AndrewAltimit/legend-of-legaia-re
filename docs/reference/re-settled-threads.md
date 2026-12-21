# Settled reverse-engineering threads

Reverse-engineering questions about Legaia's runtime that have an answer, with
the evidence that answer rests on. Each thread is a question, its answer, an
evidence grade, a provenance citation (function or instruction address, PROT
entry, capture) and a link to the format or subsystem page that holds the
detail. Questions still open are on
[`open-rev-eng-threads.md`](open-rev-eng-threads.md), and disproved readings are
on [`re-do-not-re-walk.md`](re-do-not-re-walk.md).

This page is the index. The threads themselves are in one page per area under
[`re-settled-threads/`](re-settled-threads/battle.md):

| Area | Page | Covers |
|---|---|---|
| [World map / kingdom bundles](#world-map--kingdom-bundles) | [`world-map.md`](re-settled-threads/world-map.md) | Overworld ground, fog and decoration rendering; kingdom bundle slots |
| [Battle / arts / level-up](#battle--arts--level-up) | [`actions`](re-settled-threads/battle/actions.md), [`damage-status`](re-settled-threads/battle/damage-status.md), [`arts`](re-settled-threads/battle/arts.md), [`records`](re-settled-threads/battle/records.md), [`hud`](re-settled-threads/battle/hud.md), [`camera-stage`](re-settled-threads/battle/camera-stage.md), [`timing`](re-settled-threads/battle/timing.md), [`casts`](re-settled-threads/battle/casts.md), [`casts-films`](re-settled-threads/battle/casts-films.md), [`casts-films-arts`](re-settled-threads/battle/casts-films-arts.md), [`scripts`](re-settled-threads/battle/scripts.md) | Battle flow, HUD, camera, damage and status rules, arts, casts and summons, spoils |
| [Field / locomotion](#field--locomotion) | [`menus-minigames`](re-settled-threads/field/menus-minigames.md), [`scenes-assets`](re-settled-threads/field/scenes-assets.md), [`camera-render`](re-settled-threads/field/camera-render.md), [`movement-doors`](re-settled-threads/field/movement-doors.md), [`story-flags`](re-settled-threads/field/story-flags.md), [`scripts`](re-settled-threads/field/scripts.md) | Movement, collision, doors, scene scripts and story flags, field camera, menus, shops, minigames |
| [Text / fonts / dialog](#text--fonts--dialog) | [`text-dialog.md`](re-settled-threads/text-dialog.md) | Dialog boxes, pickers, fonts, the pause Items / Magic screens |
| [Animation](#animation) | [`animation.md`](re-settled-threads/animation.md) | ANM records, clip playback, move-VM animation ops |
| [Audio](#audio) | [`audio.md`](re-settled-threads/audio.md) | BGM sequencing, SFX bank routing, SPU pitch and reverb, XA streams |
| [Title / boot / overlays](#title--boot--overlays) | [`title-boot-overlays.md`](re-settled-threads/title-boot-overlays.md) | Boot and title flow, game modes, overlay identity and load bases, new-game seed, save data |
| [Rendering / camera](#rendering--camera) | [`rendering-camera.md`](re-settled-threads/rendering-camera.md) | Primitive dispatch, lighting, depth cue, ordering table, camera roll |
| [Measurement + corpus](#measurement--corpus) | [`measurement-corpus.md`](re-settled-threads/measurement-corpus.md) | What the dump corpus, coverage instruments and audits do and do not show |

Read a row before starting work that depends on it. `resolved` answers can
still be wrong, so check the evidence column before relying on one.

## Index by subject

Start from what you want to know about. Each subject links to the pages that hold
its threads. On the [site's copy of this register](https://andrewaltimit.github.io/legend-of-legaia-re/reference/re-settled-threads.html)
all areas are on one page with a filter box, which is quicker for an address or a
scene name.

| Subject | Pages |
|---|---|
| Damage, status effects, drops | [damage and status](re-settled-threads/battle/damage-status.md) |
| Tactical Arts, AP, Spirit | [arts and AP](re-settled-threads/battle/arts.md), [art and enemy films](re-settled-threads/battle/casts-films-arts.md) |
| Summons and Seru magic | [cast modules](re-settled-threads/battle/casts.md), [summon films](re-settled-threads/battle/casts-films.md) |
| Boss and monster special attacks | [cast modules](re-settled-threads/battle/casts.md), [art and enemy films](re-settled-threads/battle/casts-films-arts.md) |
| Battle camera and stage | [camera and stage](re-settled-threads/battle/camera-stage.md), [rendering](re-settled-threads/rendering-camera.md) |
| Pace of a battle frame | [frame timing](re-settled-threads/battle/timing.md) |
| HUD, banners, Muscle Dome | [HUD](re-settled-threads/battle/hud.md) |
| Encounters and scripted fights | [encounters](re-settled-threads/battle/scripts.md) |
| Doors, warps, collision | [movement and doors](re-settled-threads/field/movement-doors.md), [scene loading](re-settled-threads/field/scenes-assets.md) |
| Story flags and locked areas | [story flags](re-settled-threads/field/story-flags.md) |
| Cutscenes and scene scripts | [scene scripts](re-settled-threads/field/scripts.md), [field camera](re-settled-threads/field/camera-render.md) |
| Field camera, fog, lighting | [field camera](re-settled-threads/field/camera-render.md), [rendering](re-settled-threads/rendering-camera.md) |
| Overworld | [world map](re-settled-threads/world-map.md) |
| Pause menu, shops, inns, saves | [menus and minigames](re-settled-threads/field/menus-minigames.md), [text](re-settled-threads/text-dialog.md) |
| Minigames | [menus and minigames](re-settled-threads/field/menus-minigames.md), [HUD](re-settled-threads/battle/hud.md) |
| Music and sound effects | [audio](re-settled-threads/audio.md) |
| Voices and CD audio | [audio](re-settled-threads/audio.md), [frame timing](re-settled-threads/battle/timing.md) |
| Dialogue, fonts, PAL text | [text](re-settled-threads/text-dialog.md) |
| Character and monster animation | [animation](re-settled-threads/animation.md), [action state machine](re-settled-threads/battle/actions.md) |
| Boot, title screen, overlays | [title, boot, overlays](re-settled-threads/title-boot-overlays.md) |
| Layout of the disc archive | [scene loading](re-settled-threads/field/scenes-assets.md), [measurement](re-settled-threads/measurement-corpus.md) |
| What a tool or a save state can show | [measurement](re-settled-threads/measurement-corpus.md) |

## The evidence column

Every row is graded by what its own stated evidence rests on. Where a row
cites more than one kind, it is graded by the weakest claim its conclusion
depends on.

| Grade | The row cites |
|---|---|
| `disassembly` | Instructions, addresses, opcode encodings, branch or store sequences. The strongest grade. |
| `capture` | A runtime capture, save state, probe, firehose, or disc-derived oracle. |
| `decompiled-C` | Ghidra's C output, a `FUN_x(...)` call signature, a Ghidra label or plate comment, or a claim about store order / store count / a boolean operator with no instruction behind it. |
| `inference` | Reasoning from surrounding facts, corpus absence, or analogy, with no direct evidence cited. |

`decompiled-C` marks a claim that nobody has yet confirmed against the instructions; it does not
mean the claim is wrong. Most are probably right, but none has been checked, and the claims that
re-audits have falsified were of this grade. Three kinds of claim carry most of that risk:
evidence citing a `FUN_x(a, b)` call signature or a `funcs/<addr>.txt` dump rather than
instructions; any claim about store *order* or store *count*; and any claim about which boolean
operator a predicate uses. The artifact catalogue is [`ghidra.md` § decompiler
artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims).

A `disassembly` grade needs the instruction addresses in its cell. A row that
names a `FUN_x` and a behaviour without an instruction address should be
treated as unchecked: re-audits of such rows have found a "nothing increments
it" beside an `addiu 1`, a "neither subtracts HP" beside two `sh 0x14c` stores,
and a pad test in a gap in a function dump. A checked row gives the addresses
that prove it; read any other against the listing before work depends on it.

`inference` is not necessarily weaker than `decompiled-C`. An inference row
usually states its reasoning ("the structural rule supersedes the snapshot",
"no image claims them as functions"), and it fails when a counter-example was
missed rather than when an instruction was misread.

## How a thread is laid out

Each area page opens with a short summary and a list of its detailed write-ups,
then one table of threads: `Thread | Status | Evidence | Answer`. A thread whose
answer needs more than a table cell keeps its one-liner in the table and links
to a `###` section further down the same page via **[details ↓]**. Such a
section carries a *Status:* line, the answer, the load-bearing addresses and
constants, the port location where one exists, and the owning page.

The sections below list each area's detailed write-ups. The anchors on this page
are the ones those write-ups had when the register was a single page, so an
older link to `re-settled-threads.md#<thread>` lands on the row that links to
the write-up's current home.

---

## World map / kingdom bundles

Threads: [`re-settled-threads/world-map.md`](re-settled-threads/world-map.md).

| Detailed write-up |
|---|
| <a id="world-map-walk-view-continent-ground-render"></a>[World-map walk-view continent ground render](re-settled-threads/world-map.md#world-map-walk-view-continent-ground-render) |
| <a id="field-decorations-and-the-ncc-light-handlers"></a><a id="field-decoration-path---does-it-dispatch-the-ncc-light-handlers"></a>[Field decorations and the NCC light handlers](re-settled-threads/world-map.md#field-decorations-and-the-ncc-light-handlers) |
| <a id="kingdom-slot-4---per-record-semantic"></a>[Kingdom slot 4 - per-record semantic](re-settled-threads/world-map.md#kingdom-slot-4---per-record-semantic) |
| <a id="dat_8007c018-liveness-rule"></a>[DAT_8007C018 liveness rule](re-settled-threads/world-map.md#dat_8007c018-liveness-rule) |

## Battle / arts / level-up

Threads: [`re-settled-threads/battle.md`](re-settled-threads/battle.md).

| Detailed write-up |
|---|
| <a id="battle-hit-tint"></a><a id="the-battle-hit-tint---what-a-landing-hit-writes-and-how-it-reaches-the-pixel"></a>[Battle hit tint](re-settled-threads/battle/camera-stage.md#battle-hit-tint) |
| <a id="battle-end-results-timeline-and-victory-pose"></a><a id="battle-end---the-results-sequencers-timeline-and-who-strikes-the-pose"></a>[Battle end: results timeline and victory pose](re-settled-threads/battle/actions.md#battle-end-results-timeline-and-victory-pose) |
| <a id="sound-of-a-normal-party-attack"></a><a id="what-a-normal-party-attack-sounds-like"></a>[Sound of a normal party attack](re-settled-threads/battle/camera-stage.md#sound-of-a-normal-party-attack) |
| <a id="fun_8003eae4-and-the-cd-driver"></a><a id="fun_8003eae4-is-a-seek-plus-bookkeeping---and-the-driver-is-not-untraced"></a>[`FUN_8003EAE4` and the CD driver](re-settled-threads/battle/timing.md#fun_8003eae4-and-the-cd-driver) |
| <a id="formation-species-limit"></a><a id="formation-species-limit---what-the-battle-setup-does-with-3-distinct-monster-ids"></a>[Formation species limit](re-settled-threads/battle/actions.md#formation-species-limit) |
| <a id="damage-timing-within-an-attack"></a><a id="attack-band-damage-pacing---the-hit-event-model"></a>[Damage timing within an attack](re-settled-threads/battle/damage-status.md#damage-timing-within-an-attack) |
| <a id="battle-hud-surfaces-by-phase"></a><a id="the-battle-huds-per-phase-surfaces-are-the-sub-draw-script-table"></a>[Battle HUD surfaces by phase](re-settled-threads/battle/hud.md#battle-hud-surfaces-by-phase) |
| <a id="element-chip-of-the-command-ring"></a><a id="the-rings-element-chip-reads---or-the-ra-seru-and-the-gate-is-the-equipment-byte"></a>[Element chip of the command ring](re-settled-threads/battle/casts.md#element-chip-of-the-command-ring) |
| <a id="movement-of-the-combo-counter"></a><a id="the-combo-counters-glide-is-placement-record-80s"></a>[Movement of the combo counter](re-settled-threads/battle/hud.md#movement-of-the-combo-counter) |
| <a id="the-kind-byte-of-a-hud-widget"></a><a id="the-chrome-kind-byte-is-an-index-into-the-widget-class-table"></a>[The `kind` byte of a HUD widget](re-settled-threads/battle/hud.md#the-kind-byte-of-a-hud-widget) |
| <a id="the-element-badge-palette-selector"></a>[The element-badge palette selector](re-settled-threads/battle/hud.md#the-element-badge-palette-selector) |
| <a id="the-status-element-badge-sheet-0x180x20"></a>[The status-element badge sheet (`0x18..=0x20`)](re-settled-threads/battle/hud.md#the-status-element-badge-sheet-0x180x20) |
| <a id="battle-intro-tile-shatter---the-side-face-shade-page"></a>[Battle-intro tile shatter - the side-face shade page](re-settled-threads/battle/camera-stage.md#battle-intro-tile-shatter---the-side-face-shade-page) |
| <a id="battle-intro-transition-length---dat_801d2458"></a>[Battle-intro transition length - `DAT_801D2458`](re-settled-threads/battle/camera-stage.md#battle-intro-transition-length---dat_801d2458) |
| <a id="battle-ground-grid-depth-cue---the-far-colour"></a>[Battle ground grid depth cue - the far colour](re-settled-threads/battle/camera-stage.md#battle-ground-grid-depth-cue---the-far-colour) |
| <a id="callers-of-the-on-screen-test-fun_8005126c"></a><a id="who-calls-the-battle-on-screen-test-fun_8005126c"></a>[Callers of the on-screen test `FUN_8005126C`](re-settled-threads/battle/actions.md#callers-of-the-on-screen-test-fun_8005126c) |
| <a id="action-state-0xff"></a><a id="action-sm-state-0xff-treated-as-battle-end-by-the-port"></a>[Action state `0xFF`](re-settled-threads/battle/actions.md#action-state-0xff) |
| <a id="endless-camera-orbit---the-0x19-attack-approach-park"></a>[Endless camera orbit - the `0x19` attack-approach park](re-settled-threads/battle/camera-stage.md#endless-camera-orbit---the-0x19-attack-approach-park) |
| <a id="the-in-fight-action-framing-and-the-yaw-counter-ladder"></a>[The in-fight action framing and the yaw-counter ladder](re-settled-threads/battle/actions.md#the-in-fight-action-framing-and-the-yaw-counter-ladder) |
| <a id="the-done-band-framing-and-the-two-orbit-writers"></a>[The Done band framing and the two orbit writers](re-settled-threads/battle/camera-stage.md#the-done-band-framing-and-the-two-orbit-writers) |
| <a id="trigger-of-the-summon-then-melee-softlock"></a><a id="the-summon-then-melee-park-trigger---the-stale-field-is-0x1dc-bit-2"></a>[Trigger of the summon-then-melee softlock](re-settled-threads/battle/casts.md#trigger-of-the-summon-then-melee-softlock) |
| <a id="super--miracle-arts-trigger-chain"></a>[Super / Miracle Arts trigger chain](re-settled-threads/battle/arts.md#super--miracle-arts-trigger-chain) |
| <a id="super-art-connectors-and-physical-inputs"></a><a id="super-art-connectors-and-physical-inputs---the-tokenizer-keeps-the-leading-arrows"></a>[Super Art connectors and physical inputs](re-settled-threads/battle/arts.md#super-art-connectors-and-physical-inputs) |
| <a id="runtime-art-record-lookup"></a><a id="the-runtime-art-record-chase---the-4-and-the---0x10-grid-origin"></a>[Runtime art-record lookup](re-settled-threads/battle/arts.md#runtime-art-record-lookup) |
| <a id="character-record-hpmpap-pair-order"></a>[Character-record HP/MP/AP pair order](re-settled-threads/battle/arts.md#character-record-hpmpap-pair-order) |
| <a id="effect-vm-pass-1-state-token-algebra-fun_801e0088"></a>[Effect-VM pass-1 "state token algebra" (`FUN_801E0088`)](re-settled-threads/battle/timing.md#effect-vm-pass-1-state-token-algebra-fun_801e0088) |
| <a id="battle-face-stamp-issuing-site"></a>[Battle face-stamp issuing site](re-settled-threads/battle/hud.md#battle-face-stamp-issuing-site) |
| <a id="spine-flag-0x142-caruban-beat--dolk-dolk2-switch-writer"></a>[Spine flag `0x142` (Caruban beat / dolk-dolk2 switch) writer](re-settled-threads/battle/casts-films-arts.md#spine-flag-0x142-caruban-beat--dolk-dolk2-switch-writer) |
| <a id="drake-castle-deep-interiors-jouincjouind-depth-decode"></a>[Drake Castle deep interiors (`jouinc`/`jouind`) depth decode](re-settled-threads/battle/casts-films-arts.md#drake-castle-deep-interiors-jouincjouind-depth-decode) |
| <a id="uru-mais-warp-pad-flags-0x1380x13f"></a><a id="kor-family-op-0x49-flag-window-0x1380x13f---uru-mais-warp-pad-picker"></a>[Uru Mais warp-pad flags `0x138..0x13F`](re-settled-threads/battle/scripts.md#uru-mais-warp-pad-flags-0x1380x13f) |
| <a id="encounter-man-sub-section-layout"></a>[Encounter MAN sub-section layout](re-settled-threads/battle/scripts.md#encounter-man-sub-section-layout) |
| <a id="seru-magic-summon-visual-eg-tail-fire"></a>[Seru-magic summon visual (e.g. Tail Fire)](re-settled-threads/battle/casts-films.md#seru-magic-summon-visual-eg-tail-fire) |
| <a id="the-party-cast-trigger"></a><a id="the-party-cast-trigger-is-a-params-stager"></a>[The party cast trigger](re-settled-threads/battle/casts.md#the-party-cast-trigger) |
| <a id="player-summon-presentation"></a>[Player-summon presentation](re-settled-threads/battle/casts.md#player-summon-presentation) |
| <a id="the-fade-actors-hold-word"></a>[The fade actor's hold word](re-settled-threads/battle/actions.md#the-fade-actors-hold-word) |
| <a id="summondat--readefdat-side-band-streaming"></a>[`summon.dat` / `readef.DAT` side-band streaming](re-settled-threads/battle/casts.md#summondat--readefdat-side-band-streaming) |
| <a id="monster-steal-item-evil-god-icon"></a>[Monster steal item (Evil God Icon)](re-settled-threads/battle/casts-films.md#monster-steal-item-evil-god-icon) |
| <a id="per-spell-magic-power--multiplier"></a>[Per-spell magic power / multiplier](re-settled-threads/battle/actions.md#per-spell-magic-power--multiplier) |
| <a id="stat-growth-rate-source"></a>[Stat growth-rate source](re-settled-threads/battle/records.md#stat-growth-rate-source) |
| <a id="monster-stat-record-archive-source"></a>[Monster stat-record archive source](re-settled-threads/battle/records.md#monster-stat-record-archive-source) |
| <a id="monster-mesh--texture-pool"></a>[Monster mesh + texture pool](re-settled-threads/battle/records.md#monster-mesh--texture-pool) |
| <a id="terra-slot-3--story-flag-overlap"></a>[Terra slot-3 / story-flag overlap](re-settled-threads/battle/casts-films.md#terra-slot-3--story-flag-overlap) |
| <a id="source-of-the-battle-party-meshes"></a><a id="battle-party-meshes--assembled-from-the-player-battle-files-prot-1204--baka-fighter--default-equipment-sibling"></a>[Source of the battle party meshes](re-settled-threads/battle/hud.md#source-of-the-battle-party-meshes) |
| <a id="mp-cost-ability-bit-priority-half-vs-quarter"></a>[MP-cost ability-bit priority (half vs quarter)](re-settled-threads/battle/actions.md#mp-cost-ability-bit-priority-half-vs-quarter) |
| <a id="scripted-tetsu-encounter--battle-v01-oracle-battle-leg"></a>[Scripted Tetsu encounter → Battle (v0.1 oracle Battle leg)](re-settled-threads/battle/scripts.md#scripted-tetsu-encounter--battle-v01-oracle-battle-leg) |
| <a id="the-battle-intro-enemy-name-banner"></a>[The battle-intro enemy-name banner](re-settled-threads/battle/hud.md#the-battle-intro-enemy-name-banner) |
| <a id="port-coverage-of-the-slot-b-modules"></a><a id="what-a-port-owes-the-slot-b-module-band"></a>[Port coverage of the slot-B modules](re-settled-threads/battle/casts.md#port-coverage-of-the-slot-b-modules) |
| <a id="readef-groups-1921-and-monster-record-0x1c"></a>[readef groups 19..21 and monster record `+0x1C`](re-settled-threads/battle/records.md#readef-groups-1921-and-monster-record-0x1c) |
| <a id="the-dome-panel-still-arming"></a>[The dome panel-still arming](re-settled-threads/battle/hud.md#the-dome-panel-still-arming) |
| <a id="the-miracle-marker"></a><a id="the-miracle-marker-is-an-equipment-byte"></a>[The Miracle marker](re-settled-threads/battle/arts.md#the-miracle-marker) |
| <a id="two-battle-context-bytes"></a><a id="two-battle-context-bytes-read-wrong"></a>[Two battle-context bytes](re-settled-threads/battle/actions.md#two-battle-context-bytes) |
| <a id="stone-and-curse-in-the-scus-effect-applier"></a>[Stone and Curse in the SCUS effect applier](re-settled-threads/battle/damage-status.md#stone-and-curse-in-the-scus-effect-applier) |
| <a id="attack-x2-the-swing-class-and-the-apply-mode-arms"></a>[Attack x2, the swing class and the apply-mode arms](re-settled-threads/battle/arts.md#attack-x2-the-swing-class-and-the-apply-mode-arms) |
| <a id="from-a-cast-to-its-slot-b-module"></a><a id="how-a-cast-reaches-its-slot-b-module"></a>[From a cast to its slot-B module](re-settled-threads/battle/casts.md#from-a-cast-to-its-slot-b-module) |
| <a id="ap-cost-of-an-art"></a><a id="what-an-art-body-costs-in-ap"></a>[AP cost of an art](re-settled-threads/battle/arts.md#ap-cost-of-an-art) |
| <a id="tutorial-prompt-machine-exclusivity"></a>[Tutorial prompt machine exclusivity](re-settled-threads/battle/camera-stage.md#tutorial-prompt-machine-exclusivity) |
| <a id="census-of-_dat_8007ba78"></a><a id="the-_dat_8007ba78-census-is-closed"></a>[Census of `_DAT_8007BA78`](re-settled-threads/battle/scripts.md#census-of-_dat_8007ba78) |
| <a id="the-0xf8-halt-acquire-handshake"></a>[The 0xF8 halt-acquire handshake](re-settled-threads/battle/scripts.md#the-0xf8-halt-acquire-handshake) |
| <a id="growing-a-scene-tmd-pack-member"></a>[Growing a scene TMD pack member](re-settled-threads/battle/records.md#growing-a-scene-tmd-pack-member) |
| <a id="data-and-code-in-a-signature-cast"></a><a id="what-of-a-signature-cast-is-data"></a>[Data and code in a signature cast](re-settled-threads/battle/casts.md#data-and-code-in-a-signature-cast) |
| <a id="target-of-op-0x23-move_to"></a><a id="op-0x23-move_to-keys-on-ctx-identity"></a>[Target of op `0x23` MOVE_TO](re-settled-threads/battle/scripts.md#target-of-op-0x23-move_to) |
| <a id="dome-ringside-panel-stills-prot-1221-and-1222"></a>[Dome ringside panel stills PROT 1221 and 1222](re-settled-threads/battle/records.md#dome-ringside-panel-stills-prot-1221-and-1222) |
| <a id="the-display-objects-sound-bank-category"></a>[The display object's sound-bank category](re-settled-threads/battle/camera-stage.md#the-display-objects-sound-bank-category) |
| <a id="evolved-corts-battle-intro"></a><a id="the-evolved-cort-flow-park"></a>[Evolved Cort's battle intro](re-settled-threads/battle/casts-films-arts.md#evolved-corts-battle-intro) |

## Field / locomotion

Threads: [`re-settled-threads/field.md`](re-settled-threads/field.md).

| Detailed write-up |
|---|
| <a id="opdeene-after-its-apply-4800-camera-move"></a><a id="opdeene-runs-long-after-its-apply-4800-camera-move"></a>[`opdeene` after its `apply 4800` camera move](re-settled-threads/field/camera-render.md#opdeene-after-its-apply-4800-camera-move) |
| <a id="the-field-follow-cameras-pose-chain"></a>[The field follow camera's pose chain](re-settled-threads/field/camera-render.md#the-field-follow-cameras-pose-chain) |
| <a id="chapter-1-scene-frontier"></a>[Chapter-1 scene frontier](re-settled-threads/field/scenes-assets.md#chapter-1-scene-frontier) |
| <a id="the-uru-mais-chain-and-jouine-exits"></a>[The Uru Mais chain and jouine exits](re-settled-threads/field/scenes-assets.md#the-uru-mais-chain-and-jouine-exits) |
| <a id="the-upper-case-destination-fold"></a>[The upper-case destination fold](re-settled-threads/field/scenes-assets.md#the-upper-case-destination-fold) |
| <a id="the-count-5-asset-tables"></a>[The count-5 asset tables](re-settled-threads/field/scenes-assets.md#the-count-5-asset-tables) |
| <a id="the-ledge-hop-lock-leak"></a>[The ledge-hop lock leak](re-settled-threads/field/scenes-assets.md#the-ledge-hop-lock-leak) |
| <a id="clip-end-latch-for-cross-context-clip-pokes"></a>[Clip-end latch for cross-context clip pokes](re-settled-threads/field/movement-doors.md#clip-end-latch-for-cross-context-clip-pokes) |
| <a id="ambient-render-mode-4"></a><a id="ambient-render-mode-4---the-vram-rect-scroller"></a>[Ambient render mode 4](re-settled-threads/field/camera-render.md#ambient-render-mode-4) |
| <a id="op-0x34-sub-3-installs-at-scene-entry"></a><a id="which-op-0x34-sub-3-installs-fire-at-scene-entry"></a>[Op-`0x34` sub-3 installs at scene entry](re-settled-threads/field/scripts.md#op-0x34-sub-3-installs-at-scene-entry) |
| <a id="master-ambient-record-0"></a><a id="master-ambient-record-0---the-per-scene-sfx-descriptor-bank"></a>[Master ambient record 0](re-settled-threads/field/camera-render.md#master-ambient-record-0) |
| <a id="rim-elms-south-gate"></a>[Rim Elm's south gate](re-settled-threads/field/movement-doors.md#rim-elms-south-gate) |
| <a id="townfield-free-movement-locomotion"></a>[Town/field free-movement locomotion](re-settled-threads/field/movement-doors.md#townfield-free-movement-locomotion) |
| <a id="field-collision-map-source"></a>[Field collision-map source](re-settled-threads/field/movement-doors.md#field-collision-map-source) |
| <a id="field-map-prot-resolution"></a><a id="field-map-prot-resolution---define--2-universal"></a>[Field `.MAP` PROT resolution](re-settled-threads/field/scenes-assets.md#field-map-prot-resolution) |
| <a id="game_mode-0x03--fieldtown-gameplay"></a>[game_mode 0x03 = field/town gameplay](re-settled-threads/field/scenes-assets.md#game_mode-0x03--fieldtown-gameplay) |
| <a id="engine-vram-byte-exactness-for-town01"></a>[Engine VRAM byte-exactness for town01](re-settled-threads/field/scenes-assets.md#engine-vram-byte-exactness-for-town01) |
| <a id="world-map-clut-cycling"></a><a id="world-map-clut-cycling-beyond-the-ocean-head---closed-operand-table--emitter--cadence-all-pinned"></a>[World-map CLUT cycling](re-settled-threads/field/scenes-assets.md#world-map-clut-cycling) |
| <a id="init_data-ui-tile-pages-and-the-map03-texture-column"></a><a id="init_data-ui-tile-pages---journey-dependent-residency-resolved-map03-texture-column-resolved---not-uploaded-premise-falsified"></a>[`init_data` UI-tile pages and the `map03` texture column](re-settled-threads/field/scenes-assets.md#init_data-ui-tile-pages-and-the-map03-texture-column) |
| <a id="contents-of-clut-row-510"></a><a id="clut-row-510-population-boot-resident-system-ui-strip-band"></a>[Contents of CLUT row 510](re-settled-threads/field/scenes-assets.md#contents-of-clut-row-510) |
| <a id="scene-transition-0x3f-door-destination-indexing"></a>[Scene-transition (`0x3F` door) destination indexing](re-settled-threads/field/scenes-assets.md#scene-transition-0x3f-door-destination-indexing) |
| <a id="intra-town-house--interior-door-mechanism"></a>[Intra-town (house / interior) door mechanism](re-settled-threads/field/movement-doors.md#intra-town-house--interior-door-mechanism) |
| <a id="fieldtown-environment-geometry-placement"></a>[Field/town environment-geometry placement](re-settled-threads/field/movement-doors.md#fieldtown-environment-geometry-placement) |
| <a id="region-story-flag-gate-families"></a>[Region story-flag gate families](re-settled-threads/field/story-flags.md#region-story-flag-gate-families) |
| <a id="the-play-order-residual"></a>[The play-order residual](re-settled-threads/field/story-flags.md#the-play-order-residual) |
| <a id="face-frame-pixels-of-prot-0874-section-2-playerlzs"></a><a id="extraction-0874-2-playerlzs-f-variant-pixels---a-one-shot-opening-face-frame-stamp-not-a-menu-writer"></a>[Face-frame pixels of PROT 0874 section 2 (`player.lzs`)](re-settled-threads/field/scenes-assets.md#face-frame-pixels-of-prot-0874-section-2-playerlzs) |
| <a id="the-op-0x49-entry-context-kind-byte"></a><a id="what-the-op-0x49-entry-context-kind-byte-is-and-which-screens-it-selects"></a>[The op-`0x49` entry-context kind byte](re-settled-threads/field/scripts.md#the-op-0x49-entry-context-kind-byte) |
| <a id="spine-flag-0x482-drake-mist-wall-writer"></a>[Spine flag `0x482` (Drake mist-wall) writer](re-settled-threads/field/story-flags.md#spine-flag-0x482-drake-mist-wall-writer) |
| <a id="flag-0x63a-the-vell--vozz-p27-gate"></a><a id="flag-0x63a---the-vellvozz-p27-gate-with-no-script-writer"></a>[Flag `0x63A`, the `vell` / `vozz` `P2[7]` gate](re-settled-threads/field/story-flags.md#flag-0x63a-the-vell--vozz-p27-gate) |
| <a id="the-cave01-p216-spawner"></a><a id="cave01-p216-spawner---the-slot-counted-interact-chain"></a>[The `cave01` `P2[16]` spawner](re-settled-threads/field/story-flags.md#the-cave01-p216-spawner) |
| <a id="npc-facing"></a><a id="npc-dynamic-facing---two-laws-and-an-execution-order"></a>[NPC facing](re-settled-threads/field/movement-doors.md#npc-facing) |
| <a id="byte-3-of-op-4c-51"></a><a id="0x4c-0x51-byte-3-reconcile---facing-wins-no-motion-bytecode-synthesis"></a>[Byte `+3` of op `4C 51`](re-settled-threads/field/story-flags.md#byte-3-of-op-4c-51) |

## Text / fonts / dialog

Threads: [`re-settled-threads/text-dialog.md`](re-settled-threads/text-dialog.md).

| Detailed write-up |
|---|
| <a id="pause-menu-items-and-magic-sub-flows"></a><a id="pause-itemsmagic-screens---remaining-sub-flows"></a>[Pause menu Items and Magic sub-flows](re-settled-threads/text-dialog.md#pause-menu-items-and-magic-sub-flows) |
| <a id="inline-dialog-box-format-0x1f-lead-segments"></a>[Inline dialog-box format (`0x1F`-lead segments)](re-settled-threads/text-dialog.md#inline-dialog-box-format-0x1f-lead-segments) |
| <a id="prot-0892-the-card-screen-kanji-font"></a><a id="prot-0892-is-the-card-screen-kanji-font"></a>[PROT 0892, the card-screen kanji font](re-settled-threads/text-dialog.md#prot-0892-the-card-screen-kanji-font) |

## Animation

Threads: [`re-settled-threads/animation.md`](re-settled-threads/animation.md).

| Detailed write-up |
|---|
| <a id="player-anm-per-record-layout"></a>[Player ANM per-record layout](re-settled-threads/animation.md#player-anm-per-record-layout) |

## Audio

Threads: [`re-settled-threads/audio.md`](re-settled-threads/audio.md).

| Detailed write-up |
|---|
| <a id="op-0x35-sub-op-0xa-the-track-swap-commit"></a><a id="op-0x35-sub-op-0xa-is-the-track-swap-commit"></a>[Op-`0x35` sub-op `0xA`, the track-swap commit](re-settled-threads/audio.md#op-0x35-sub-op-0xa-the-track-swap-commit) |
| <a id="hyper-arts-fanfare-selector"></a>[Hyper Arts fanfare selector](re-settled-threads/audio.md#hyper-arts-fanfare-selector) |
| <a id="xa-clip-table-writer--clip_id-chan-cue-census"></a>[XA clip-table writer + `(clip_id, chan)` cue census](re-settled-threads/audio.md#xa-clip-table-writer--clip_id-chan-cue-census) |
| <a id="sfx-cue-bank-routing"></a><a id="sfx-cue-bank-routing---the-category-byte-selects-the-vab-slot"></a>[SFX cue bank routing](re-settled-threads/audio.md#sfx-cue-bank-routing) |
| <a id="prot-entries-of-sfx-vab-slots-1--3--6--11"></a><a id="which-prot-entries-fill-sfx-vab-slots-1--3--6--11"></a>[PROT entries of SFX VAB slots 1 / 3 / 6 / 11](re-settled-threads/audio.md#prot-entries-of-sfx-vab-slots-1--3--6--11) |
| <a id="the-fun_8006ef18-trio"></a><a id="the-fun_8006ef18-trio-is-a-bios-kernel-patch-sequence-not-an-spu-init"></a>[The `FUN_8006EF18` trio](re-settled-threads/audio.md#the-fun_8006ef18-trio) |
| <a id="_dat_8007b910-the-audio-level"></a><a id="_dat_8007b910-is-the-live-audio-level-not-screen-brightness"></a>[`_DAT_8007B910`, the audio level](re-settled-threads/audio.md#_dat_8007b910-the-audio-level) |
| <a id="key-on-pitch"></a><a id="key-on-pitch-unity-on-centre"></a>[Key-on pitch](re-settled-threads/audio.md#key-on-pitch) |
| <a id="fun_80018db0-the-rumble-cadence"></a><a id="fun_80018db0-is-a-rumble-cadence-not-an-audio-one"></a>[`FUN_80018DB0`, the rumble cadence](re-settled-threads/audio.md#fun_80018db0-the-rumble-cadence) |
| <a id="xa-channel-map--str-demux-sm"></a>[XA channel map / STR demux SM](re-settled-threads/audio.md#xa-channel-map--str-demux-sm) |
| <a id="spu-reverb-live-routing-c7-reverb"></a>[SPU reverb live routing (C7-REVERB)](re-settled-threads/audio.md#spu-reverb-live-routing-c7-reverb) |
| <a id="bsedat-record-columns-and-the-gp0x678-consumers"></a>[bse.dat record columns and the gp+0x678 consumers](re-settled-threads/audio.md#bsedat-record-columns-and-the-gp0x678-consumers) |
| <a id="bsedat-record-families"></a><a id="no-second-bse-dat-record-family"></a>[`bse.dat` record families](re-settled-threads/audio.md#bsedat-record-families) |

## Title / boot / overlays

Threads: [`re-settled-threads/title-boot-overlays.md`](re-settled-threads/title-boot-overlays.md).

| Detailed write-up |
|---|
| <a id="title-sub-mode-after-a-cold-boot"></a><a id="a-cold-boot-always-shows-title-sub-mode-0x10"></a>[Title sub-mode after a cold boot](re-settled-threads/title-boot-overlays.md#title-sub-mode-after-a-cold-boot) |
| <a id="_dat_8007b98f-and-the-debug-mode-word"></a><a id="_dat_8007b98f-is-byte-3-of-the-debug-mode-word-_dat_8007b98c"></a>[`_DAT_8007B98F` and the debug-mode word](re-settled-threads/title-boot-overlays.md#_dat_8007b98f-and-the-debug-mode-word) |
| <a id="new-game-opening-chain--narration-roller"></a>[New-Game opening chain + narration roller](re-settled-threads/title-boot-overlays.md#new-game-opening-chain--narration-roller) |
| <a id="overlay-loader-index-offset-of-2"></a><a id="overlay-loader-index-off-by-2---remaining-ripple"></a>[Overlay-loader index offset of 2](re-settled-threads/title-boot-overlays.md#overlay-loader-index-offset-of-2) |
| <a id="muscle-dome-match-structure"></a><a id="muscle-dome-match-shape-an-ordinary-battle-ladder-not-a-card-battle"></a>[Muscle Dome match structure](re-settled-threads/title-boot-overlays.md#muscle-dome-match-structure) |
| <a id="the-muscle-domes-two-state-machines"></a><a id="the-dome-runs-two-state-machines-the-outer-one-is-the-contest"></a>[The Muscle Dome's two state machines](re-settled-threads/title-boot-overlays.md#the-muscle-domes-two-state-machines) |
| <a id="battle-arts-input-ui"></a><a id="battle-arts-input-ui-decomposition-dome--standard-battle-input"></a>[Battle arts-input UI](re-settled-threads/title-boot-overlays.md#battle-arts-input-ui) |
| <a id="slot-b-overlay-cluster-09000969-per-entry-identity"></a>[Slot-B overlay cluster (`0900..0969`) per-entry identity](re-settled-threads/title-boot-overlays.md#slot-b-overlay-cluster-09000969-per-entry-identity) |
| <a id="0x80010390-the-slot-b-overlay-destination-pointer"></a><a id="0x80010390-is-the-slot-b-overlay-destination-pointer"></a>[`0x80010390`, the slot-B overlay destination pointer](re-settled-threads/title-boot-overlays.md#0x80010390-the-slot-b-overlay-destination-pointer) |
| <a id="prot-0968---the-cort-battle-stage-overlay"></a>[PROT 0968 - the Cort battle stage overlay](re-settled-threads/title-boot-overlays.md#prot-0968---the-cort-battle-stage-overlay) |
| <a id="prot-0977--0978-extraction--the-dump-re-key"></a>[PROT 0977 / 0978 extraction + the dump re-key](re-settled-threads/title-boot-overlays.md#prot-0977--0978-extraction--the-dump-re-key) |
| <a id="slot-b-capture-module-band-09350966-per-entry-identity"></a>[Slot-B capture-module band `0935..0966` per-entry identity](re-settled-threads/title-boot-overlays.md#slot-b-capture-module-band-09350966-per-entry-identity) |
| <a id="new-game-world-state-seed-store-widths"></a>[New-game world-state seed store widths](re-settled-threads/title-boot-overlays.md#new-game-world-state-seed-store-widths) |
| <a id="_dat_8007b8c2-polarity-and-writer"></a><a id="_dat_8007b8c2-polarity-and-its-writer"></a>[`_DAT_8007B8C2` polarity and writer](re-settled-threads/title-boot-overlays.md#_dat_8007b8c2-polarity-and-writer) |
| <a id="key-item-area-consumers"></a>[Key-item area consumers](re-settled-threads/title-boot-overlays.md#key-item-area-consumers) |
| <a id="titlepak-prot-entry"></a>[`title.pak` PROT entry](re-settled-threads/title-boot-overlays.md#titlepak-prot-entry) |
| <a id="title-screen-mode-table-prot"></a>[Title screen mode-table PROT](re-settled-threads/title-boot-overlays.md#title-screen-mode-table-prot) |
| <a id="xp-table-source--reader"></a>[XP-table source + reader](re-settled-threads/title-boot-overlays.md#xp-table-source--reader) |
| <a id="overlay-identity-from-the-disc-static-extraction"></a>[Overlay identity from the disc (static extraction)](re-settled-threads/title-boot-overlays.md#overlay-identity-from-the-disc-static-extraction) |
| <a id="prot-0896-bat_back_dat-identity"></a>[PROT 0896 (`bat_back_dat`) identity](re-settled-threads/title-boot-overlays.md#prot-0896-bat_back_dat-identity) |
| <a id="scus-recomp-gap---rendergte--bootinit-clusters"></a>[SCUS recomp gap - render/GTE + boot/init clusters](re-settled-threads/title-boot-overlays.md#scus-recomp-gap---rendergte--bootinit-clusters) |
| <a id="full-window-item-add-oob-reachability"></a>[Full-window item-add OOB reachability](re-settled-threads/title-boot-overlays.md#full-window-item-add-oob-reachability) |
| <a id="phantom-va-sweep-of-the-prot-0897-imports"></a>[Phantom-VA sweep of the PROT 0897 imports](re-settled-threads/title-boot-overlays.md#phantom-va-sweep-of-the-prot-0897-imports) |
| <a id="the-publisher-logo-quads"></a>[The publisher-logo quads](re-settled-threads/title-boot-overlays.md#the-publisher-logo-quads) |
| <a id="the-title-menus-law"></a>[Rules of the title menu](re-settled-threads/title-boot-overlays.md#rules-of-the-title-menu) |
| <a id="fun_801e5a08-the-per-slot-equip-applier"></a>[`FUN_801E5A08`, the per-slot equip applier](re-settled-threads/title-boot-overlays.md#fun_801e5a08-the-per-slot-equip-applier) |
| <a id="the-dead-return-view-mode"></a>[The dead Return view mode](re-settled-threads/title-boot-overlays.md#the-dead-return-view-mode) |

## Rendering / camera

Threads: [`re-settled-threads/rendering-camera.md`](re-settled-threads/rendering-camera.md).

| Detailed write-up |
|---|
| <a id="field-op-4c-ed-in-a-psx-mode-frame"></a><a id="what-does-field-op-4c-ed-do-to-a-psx-mode-frame"></a>[Field op `4C ED` in a PSX-mode frame](re-settled-threads/rendering-camera.md#field-op-4c-ed-in-a-psx-mode-frame) |
| <a id="coincident-curved-shells-in-retail"></a><a id="does-retail-stack-coincident-curved-shells"></a>[Coincident curved shells in retail](re-settled-threads/rendering-camera.md#coincident-curved-shells-in-retail) |
| <a id="camera-roll-in-retail-shots"></a><a id="does-any-retail-shot-author-a-non-zero-camera-roll"></a>[Camera roll in retail shots](re-settled-threads/rendering-camera.md#camera-roll-in-retail-shots) |

## Measurement + corpus

Threads: [`re-settled-threads/measurement-corpus.md`](re-settled-threads/measurement-corpus.md).

| Detailed write-up |
|---|
| <a id="live-ports-that-cover-part-of-their-routine"></a><a id="which-live-ports-cover-only-part-of-their-routine"></a>[Live ports that cover part of their routine](re-settled-threads/measurement-corpus.md#live-ports-that-cover-part-of-their-routine) |
| <a id="the-scus_94254-code-gap"></a><a id="what-is-in-the-scus_94254-code-gap"></a>[The `SCUS_942.54` code gap](re-settled-threads/measurement-corpus.md#the-scus_94254-code-gap) |

## Related pages

- [`open-rev-eng-threads.md`](open-rev-eng-threads.md) - the live hunts, and the page to move a row back to if new evidence reopens it.
- [`re-do-not-re-walk.md`](re-do-not-re-walk.md) - the falsified hypotheses.
- [`docs/reference/functions.md`](functions.md) - canonical function directory; the place to learn what a `FUN_<addr>` mentioned in a row actually does.
- [`docs/tooling/ghidra.md` § decompiler artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims) - the grading rubric behind the `decompiled-C` column.
- [`docs/tooling/port-catalog.md`](../tooling/port-catalog.md) - per-function dumped x documented x ported x ignored axes; the function-level companion to this page's question-level index.
