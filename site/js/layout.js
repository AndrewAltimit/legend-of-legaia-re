/* layout.js - shared app-shell layout for the multi-page site.
 *
 * Each page calls injectLayout({ active: 'subsystems/script-vm' }).
 * The site is split into three zones:
 *   - EXPLORE: the interactive pages (play, viewers, tables, patcher).
 *     App chrome only - top bar + icon rail, no sidebar, full width.
 *   - GUIDES: using the tools, mods, packs, glitches, the porting method.
 *   - TECHNICAL DOCS: subsystems / formats / tooling / reference.
 *     Both: same top bar + rail, plus a zone-scoped sidebar and the in-page TOC.
 *
 * injectLayout builds:
 *   - Fixed top bar: brand, Explore / Guides / Technical docs zone pills, search, disc chip, GitHub.
 *   - Fixed left icon rail (zone shortcuts).
 *   - Docs pages only: collapsible docs sidebar + TOC rail + prev/next footer.
 *   - Search overlay (filters NAV + headings + page snippets) on every page.
 *   - Mobile drawer toggle for the docs sidebar.
 *
 * The structure of NAV below is the single source of truth for nav ordering.
 */

/* Master output trim for every page that makes sound - play, the minigames,
 * the media browser.
 *
 * This is a LOUDNESS setting, not a mix control. The pages were simply too
 * loud on arrival, and the fix belongs at the output stage rather than in the
 * per-sound levels: the visible gain sliders (1x..10x on the media browser)
 * keep their whole range and their labels, and every relative balance between
 * BGM, SFX and one-shots is preserved, because everything downstream is
 * scaled by the same factor.
 *
 * Applied at each final GainNode -> destination hop. The WASM audio path
 * (the play page) carries the same trim in `engine-audio`'s WebAudioOut, so
 * a page mixing both sources stays balanced.
 *
 * Call sites use `window.LEGAIA_MASTER_TRIM ?? 0.25` - the literal there is a
 * fallback for a page that somehow loads without this file, not a second
 * source of truth. Change the value HERE.
 */
window.LEGAIA_MASTER_TRIM = 0.25;

const NAV = [
  /* ----- Guides zone: using the tools, and the game as its players know it ----- */
  {
    label: 'guides',
    title: 'Start here',
    items: [
      { href: 'guides/index.html', text: 'Guides index', key: 'guides/index' },
      { href: 'quickstart.html', text: 'Quick start', key: 'quickstart' },
      { href: 'guides/getting-started.html', text: 'Getting started', key: 'guides/getting-started' },
      { href: 'guides/faq.html', text: 'Player FAQ', key: 'guides/faq' },
    ],
  },
  {
    label: 'using the tools',
    title: 'Play and explore',
    items: [
      { href: 'guides/desktop-apps.html', text: 'Desktop apps', key: 'guides/desktop-apps' },
      { href: 'guides/legaia-explorer.html', text: 'Legaia Explorer', key: 'guides/legaia-explorer', indent: true },
      { href: 'guides/android.html', text: 'Android', key: 'guides/android' },
      { href: 'guides/playing-and-viewing.html', text: 'Playing the game', key: 'guides/playing-and-viewing' },
      { href: 'guides/launcher.html', text: 'The launcher', key: 'guides/launcher', indent: true },
      { href: 'guides/playing-and-viewing-options.html', text: 'Options and the in-game panel', key: 'guides/playing-and-viewing-options', indent: true },
      { href: 'guides/troubleshooting.html', text: 'Troubleshooting', key: 'guides/troubleshooting', indent: true },
      { href: 'guides/playing-from-a-terminal.html', text: 'From a terminal', key: 'guides/playing-from-a-terminal', indent: true },
      { href: 'guides/extracting-assets.html', text: 'Extracting assets', key: 'guides/extracting-assets' },
      { href: 'tooling/extraction.html', text: 'Extraction CLIs', key: 'tooling/extraction', indent: true },
      { href: 'guides/vrchat-world.html', text: 'VRChat world', key: 'guides/vrchat-world' },
      { href: 'tooling/vrchat-world-export.html', text: 'World export reference', key: 'tooling/vrchat-world-export', indent: true },
    ],
  },
  {
    label: 'mods',
    title: 'Mods and translation',
    items: [
      { href: 'guides/installing-mods.html', text: 'Installing mods', key: 'guides/installing-mods' },
      { href: 'guides/contributing-mods.html', text: 'Contributing a mod', key: 'guides/contributing-mods', indent: true },
      { href: 'guides/modding-and-translation.html', text: 'Modding and translation', key: 'guides/modding-and-translation' },
      { href: 'tooling/rom-patcher-options.html', text: 'ROM patcher: every option', key: 'tooling/rom-patcher-options', indent: true },
      { href: 'tooling/randomizer.html', text: 'Randomizer and disc patcher', key: 'tooling/randomizer', indent: true },
      { href: 'guides/translating.html', text: 'Translating the game', key: 'guides/translating' },
      { href: 'tooling/translation.html', text: 'Translation packs', key: 'tooling/translation', indent: true },
    ],
  },
  {
    label: 'packs',
    title: 'Expansion packs',
    items: [
      { href: 'guides/expansion-packs.html', text: 'Expansion packs', key: 'guides/expansion-packs' },
      { href: 'guides/playing-expansion-packs.html', text: 'Playing a pack', key: 'guides/playing-expansion-packs', indent: true },
      { href: 'guides/making-expansion-packs.html', text: 'Making a pack', key: 'guides/making-expansion-packs', indent: true },
      { href: 'guides/modding-sdk.html', text: 'Modding SDK', key: 'guides/modding-sdk', indent: true },
      { href: 'guides/playing-online.html', text: 'Playing online', key: 'guides/playing-online', indent: true },
      { href: 'guides/sample-pack.html', text: 'Sample pack', key: 'guides/sample-pack', indent: true },
    ],
  },
  {
    label: 'write-ups',
    title: 'Glitches and game secrets',
    items: [
      { href: 'writeups/index.html', text: 'All write-ups', key: 'writeups/index' },
      { heading: 'Glitches and oversights' },
      { href: 'writeups/glitches/index.html', text: 'Glitches, traced', key: 'writeups/glitches/index' },
      { href: 'writeups/glitches/name-centering.html', text: 'Off-centre attack names', key: 'writeups/glitches/name-centering' },
      { href: 'writeups/glitches/turn-order-and-arts.html', text: 'Turn order and double attacks', key: 'writeups/glitches/turn-order-and-arts' },
      { href: 'writeups/glitches/status-and-damage.html', text: 'Status rolls and immunities', key: 'writeups/glitches/status-and-damage' },
      { href: 'writeups/glitches/lapis-and-cort.html', text: 'Lapis and Mystic Shield Cort', key: 'writeups/glitches/lapis-and-cort' },
      { href: 'writeups/glitches/summons-and-jette.html', text: 'Ra-Seru levels and Jette\'s Clone', key: 'writeups/glitches/summons-and-jette' },
      { href: 'writeups/glitches/items-and-equipment.html', text: 'Items, stats and equipment', key: 'writeups/glitches/items-and-equipment' },
      { href: 'writeups/glitches/field-sequence-breaks.html', text: 'Incense and door skips', key: 'writeups/glitches/field-sequence-breaks' },
      { href: 'writeups/glitches/field-oddities.html', text: 'Missing encounters and freezes', key: 'writeups/glitches/field-oddities' },
      { href: 'writeups/glitches/spikefish-freeze.html', text: 'Spikefish Flute freeze', key: 'writeups/glitches/spikefish-freeze' },
      { href: 'writeups/glitches/work-err.html', text: 'WORK ERR on Mt. Rikuroa', key: 'writeups/glitches/work-err' },
      { href: 'writeups/glitches/script-slips.html', text: 'Slips in the English script', key: 'writeups/glitches/script-slips' },
      { heading: 'Investigations' },
      { href: 'writeups/gaza-orbit-softlock.html', text: 'The endless camera orbit', key: 'writeups/gaza-orbit-softlock' },
      { href: 'writeups/spirit-fish.html', text: 'The Spirit fish gate', key: 'writeups/spirit-fish' },
      { heading: 'Names' },
      { href: 'reference/music-tracks.html', text: 'Music tracks', key: 'reference/music-tracks' },
    ],
  },
  {
    label: 'beyond legaia',
    title: 'Porting other games',
    /* Written for a general reader: how a game gets ported this way, not how
       this game works, so they sit with the guides and not the tools. */
    items: [
      { href: 'tooling/decomp-recomp-reimplementation.html', text: 'Three ways to port a game', key: 'tooling/decomp-recomp-reimplementation' },
      { href: 'tooling/porting-by-reimplementation.html', text: 'The porting method', key: 'tooling/porting-by-reimplementation' },
      { href: 'tooling/porting-by-reimplementation-example.html', text: 'The porting method: worked examples', key: 'tooling/porting-by-reimplementation-example', indent: true, kind: 'more' },
      { href: 'tooling/retail-oracle-method.html', text: 'Checking a port against the original', key: 'tooling/retail-oracle-method' },
      { href: 'tooling/reusing-for-other-ps1-games.html', text: 'Reusing the code for another PS1 game', key: 'tooling/reusing-for-other-ps1-games' },
    ],
  },
  /* ----- Technical docs zone: the reverse engineering and the port's internals ----- */
  {
    label: 'overview',
    title: 'Start here',
    items: [
      { href: 'index.html', text: 'Home', key: 'home' },
      { href: 'architecture.html', text: 'How it stacks', key: 'architecture' },
      { href: 'crates.html', text: 'Crate map', key: 'crates' },
    ],
  },
  {
    label: 'subsystems',
    title: 'How the game works',
    /* Groups follow a player's path through the game: power on, walk a town,
       the interpreters behind it, a fight, the overworld, the menus, the side
       games, then the sound and picture under all of it. Pages about the
       Rust port and the site's viewers sit apart in "The port", so the retail
       groups describe only the shipped game.

       Label rules: every label stands alone (it is also the search result and
       the prev / next text), so it names its subsystem. A companion page is
       indented under its parent, labelled "<parent>: <topic>", and carries a
       `kind` that says how it is meant to be used:
         'more'  - explains one part in depth; read after the parent
         'ref'   - tables to look something up in
         'notes' - measurements and findings about single cases
       Companions are listed in that order. The sidebar folds them under the
       parent, and the series box on each page groups them by kind. */
    items: [
      { href: 'subsystems/index.html', text: 'Subsystems index', key: 'subsystems/index' },
      { heading: 'Startup and loading' },
      { href: 'subsystems/boot.html', text: 'Boot path', key: 'subsystems/boot' },
      { href: 'subsystems/boot-internals.html', text: 'Boot path: internals', key: 'subsystems/boot-internals', indent: true, kind: 'ref' },
      { href: 'subsystems/asset-loader.html', text: 'Asset loader', key: 'subsystems/asset-loader' },
      { href: 'subsystems/asset-loader-internals.html', text: 'Asset loader: internals', key: 'subsystems/asset-loader-internals', indent: true, kind: 'ref' },
      { heading: 'Field: towns and dungeons' },
      { href: 'subsystems/field-locomotion.html', text: 'Field locomotion', key: 'subsystems/field-locomotion' },
      { href: 'subsystems/field-locomotion-internals.html', text: 'Field locomotion: internals', key: 'subsystems/field-locomotion-internals', indent: true, kind: 'ref' },
      { href: 'subsystems/field-ambient-fx.html', text: 'Field ambient effects', key: 'subsystems/field-ambient-fx' },
      { href: 'subsystems/tile-board.html', text: 'Tile-board grid mode', key: 'subsystems/tile-board' },
      { heading: 'Script engines' },
      { href: 'subsystems/vm-inventory.html', text: 'Inventory of interpreters', key: 'subsystems/vm-inventory' },
      { href: 'subsystems/script-vm.html', text: 'Field VM (event scripts)', key: 'subsystems/script-vm' },
      { href: 'subsystems/script-vm-dialogue.html', text: 'Field VM: dialogue', key: 'subsystems/script-vm-dialogue', indent: true, kind: 'more' },
      { href: 'subsystems/script-vm-internals.html', text: 'Field VM: scheduling', key: 'subsystems/script-vm-internals', indent: true, kind: 'more' },
      { href: 'subsystems/script-vm-engagement.html', text: 'Field VM: engagement and targets', key: 'subsystems/script-vm-engagement', indent: true, kind: 'more' },
      { href: 'subsystems/script-vm-screens.html', text: 'Field VM: screens a script opens', key: 'subsystems/script-vm-screens', indent: true, kind: 'more' },
      { href: 'subsystems/script-vm-flag-bank.html', text: 'Field VM: story flags', key: 'subsystems/script-vm-flag-bank', indent: true, kind: 'more' },
      { href: 'subsystems/script-vm-flag-census.html', text: 'Field VM: flag census', key: 'subsystems/script-vm-flag-census', indent: true, kind: 'ref', sub: true },
      { href: 'subsystems/script-vm-flag-cases.html', text: 'Field VM: flag case notes', key: 'subsystems/script-vm-flag-cases', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/script-vm-opcodes.html', text: 'Field VM: opcodes 0x21-0x42', key: 'subsystems/script-vm-opcodes', indent: true, kind: 'ref' },
      { href: 'subsystems/script-vm-opcodes-2.html', text: 'Field VM: opcodes 0x43-0x4F', key: 'subsystems/script-vm-opcodes-2', indent: true, kind: 'ref', sub: true },
      { href: 'subsystems/script-vm-menuctrl.html', text: 'Field VM: opcode 0x4C in full', key: 'subsystems/script-vm-menuctrl', indent: true, kind: 'ref', sub: true },
      { href: 'subsystems/script-vm-records.html', text: 'Field VM: records and contexts', key: 'subsystems/script-vm-records', indent: true, kind: 'ref' },
      { href: 'subsystems/script-vm-decoding.html', text: 'Field VM: decoder and dump notes', key: 'subsystems/script-vm-decoding', indent: true, kind: 'ref' },
      { href: 'subsystems/script-vm-overlay-0897.html', text: 'Field VM: support functions', key: 'subsystems/script-vm-overlay-0897', indent: true, kind: 'ref' },
      { href: 'subsystems/motion-vm.html', text: 'Motion VMs', key: 'subsystems/motion-vm' },
      { href: 'subsystems/move-vm.html', text: 'Move-table VM', key: 'subsystems/move-vm' },
      { href: 'subsystems/actor-tick.html', text: 'Per-actor animation tick', key: 'subsystems/actor-tick', indent: true, kind: 'more' },
      { href: 'subsystems/move-vm-overlay-ext.html', text: 'Move-table VM: opcode 0x2F', key: 'subsystems/move-vm-overlay-ext', indent: true, kind: 'ref' },
      { href: 'subsystems/actor-vm.html', text: 'Window-widget VM', key: 'subsystems/actor-vm' },
      { href: 'subsystems/effect-vm.html', text: 'Effect VM', key: 'subsystems/effect-vm' },
      { heading: 'Battle: rules' },
      { href: 'subsystems/battle.html', text: 'Battle overview', key: 'subsystems/battle' },
      { href: 'subsystems/battle-frame-step.html', text: 'Battle: how long a frame lasts', key: 'subsystems/battle-frame-step', indent: true, kind: 'more' },
      { href: 'subsystems/battle-internals.html', text: 'Battle: records and memory', key: 'subsystems/battle-internals', indent: true, kind: 'ref' },
      { href: 'subsystems/history-battle.html', text: 'Battle: capture notes', key: 'subsystems/history-battle', indent: true, kind: 'notes' },
      { href: 'subsystems/battle-round-loop.html', text: 'Battle round loop', key: 'subsystems/battle-round-loop' },
      { href: 'subsystems/battle-command-flow.html', text: 'Battle command flow', key: 'subsystems/battle-command-flow' },
      { href: 'subsystems/arts-command-gauge.html', text: 'Arts command gauge', key: 'subsystems/arts-command-gauge' },
      { href: 'subsystems/battle-action.html', text: 'Battle action state machine', key: 'subsystems/battle-action' },
      { href: 'subsystems/battle-action-exit-gates.html', text: 'Battle action: exit gates', key: 'subsystems/battle-action-exit-gates', indent: true, kind: 'more' },
      { href: 'subsystems/battle-action-helpers.html', text: 'Battle action: helper routines', key: 'subsystems/battle-action-helpers', indent: true, kind: 'ref' },
      { href: 'subsystems/battle-action-internals.html', text: 'Battle action: movement and hits', key: 'subsystems/battle-action-internals', indent: true, kind: 'ref' },
      { href: 'subsystems/battle-action-queue.html', text: 'Battle action queue', key: 'subsystems/battle-action-queue' },
      { href: 'subsystems/battle-formulas.html', text: 'Battle formulas', key: 'subsystems/battle-formulas' },
      { href: 'subsystems/battle-formulas-physical.html', text: 'Battle formulas: physical damage', key: 'subsystems/battle-formulas-physical', indent: true, kind: 'more' },
      { href: 'subsystems/battle-formulas-magic.html', text: 'Battle formulas: Seru magic', key: 'subsystems/battle-formulas-magic', indent: true, kind: 'more' },
      { href: 'subsystems/battle-formulas-rounds.html', text: 'Battle formulas: rounds and rewards', key: 'subsystems/battle-formulas-rounds', indent: true, kind: 'more' },
      { href: 'subsystems/level-up.html', text: 'Level-up', key: 'subsystems/level-up' },
      { heading: 'Battle: spells and summons' },
      { href: 'subsystems/cast-pipeline.html', text: 'How a spell is cast', key: 'subsystems/cast-pipeline' },
      { href: 'subsystems/cast-module.html', text: 'Cast modules', key: 'subsystems/cast-module' },
      { href: 'subsystems/cast-module-damage.html', text: 'Cast modules: damage', key: 'subsystems/cast-module-damage', indent: true, kind: 'more' },
      { href: 'subsystems/cast-module-effects.html', text: 'Cast modules: hit colour, draws, clips', key: 'subsystems/cast-module-effects', indent: true, kind: 'more' },
      { href: 'subsystems/cast-module-camera.html', text: 'Cast modules: camera', key: 'subsystems/cast-module-camera', indent: true, kind: 'more' },
      { href: 'subsystems/cast-module-camera-port.html', text: 'Cast modules: camera in the port', key: 'subsystems/cast-module-camera-port', indent: true, kind: 'more', sub: true },
      { href: 'subsystems/cast-module-camera-bodies.html', text: 'Cast modules: camera, cast by cast', key: 'subsystems/cast-module-camera-bodies', indent: true, kind: 'ref', sub: true },
      { href: 'subsystems/cast-module-camera-notes.html', text: 'Cast modules: camera, Hyper Crush to Thunder Storm', key: 'subsystems/cast-module-camera-notes', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-camera-notes-delilas.html', text: 'Cast modules: camera, the Delilas', key: 'subsystems/cast-module-camera-notes-delilas', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-camera-notes-bosses.html', text: 'Cast modules: camera, walk-ins to Doomsday', key: 'subsystems/cast-module-camera-notes-bosses', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-port.html', text: 'Cast modules: in the port', key: 'subsystems/cast-module-port', indent: true, kind: 'more' },
      { href: 'subsystems/cast-module-port-rules.html', text: 'Cast modules: how the port keeps time', key: 'subsystems/cast-module-port-rules', indent: true, kind: 'more', sub: true },
      { href: 'subsystems/cast-module-port-creature.html', text: 'Cast modules: the creature in the port', key: 'subsystems/cast-module-port-creature', indent: true, kind: 'more', sub: true },
      { href: 'subsystems/cast-module-port-screen.html', text: 'Cast modules: fades and washes in the port', key: 'subsystems/cast-module-port-screen', indent: true, kind: 'more', sub: true },
      { href: 'subsystems/cast-module-port-timing.html', text: 'Cast modules: measured arm timing', key: 'subsystems/cast-module-port-timing', indent: true, kind: 'more', sub: true },
      { href: 'subsystems/cast-module-internals.html', text: 'Cast modules: image layout and tick', key: 'subsystems/cast-module-internals', indent: true, kind: 'ref' },
      { href: 'subsystems/cast-module-voice.html', text: 'Cast modules: the cast voice', key: 'subsystems/cast-module-voice', indent: true, kind: 'ref' },
      { href: 'subsystems/cast-module-routines.html', text: 'Cast modules: routine catalogue', key: 'subsystems/cast-module-routines', indent: true, kind: 'ref' },
      { href: 'subsystems/cast-module-case-notes.html', text: 'Cast modules: notes by topic', key: 'subsystems/cast-module-case-notes', indent: true, kind: 'notes' },
      { href: 'subsystems/cast-module-rules.html', text: 'Cast modules: spell by spell', key: 'subsystems/cast-module-rules', indent: true, kind: 'notes' },
      { href: 'subsystems/cast-module-summon-directors.html', text: 'Cast modules: how summon directors work', key: 'subsystems/cast-module-summon-directors', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-notes.html', text: 'Cast modules: Gimard to Vera', key: 'subsystems/cast-module-notes', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-notes-gizam.html', text: 'Cast modules: Gizam to Viguro', key: 'subsystems/cast-module-notes-gizam', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-notes-swordie.html', text: 'Cast modules: Swordie to Nova', key: 'subsystems/cast-module-notes-swordie', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-evolved.html', text: 'Cast modules: Gola Gola to Barra', key: 'subsystems/cast-module-evolved', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-notes-later.html', text: 'Cast modules: Kemaro to Gilium, flutes', key: 'subsystems/cast-module-notes-later', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-summons.html', text: 'Cast modules: Juggernaut, Palma to Ozma', key: 'subsystems/cast-module-summons', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-enemy-casts.html', text: 'Cast modules: Earthquake to Bloody Horns', key: 'subsystems/cast-module-enemy-casts', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-enemy-casts-later.html', text: 'Cast modules: Fatal Decision to Death Game', key: 'subsystems/cast-module-enemy-casts-later', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-enemy-casts-last.html', text: 'Cast modules: Genocidal Cannon to Evil Seru Magic', key: 'subsystems/cast-module-enemy-casts-last', indent: true, kind: 'notes', sub: true },
      { href: 'subsystems/cast-module-enemy-casts-other.html', text: 'Cast modules: Chaos Breath, Steal, Divide and others', key: 'subsystems/cast-module-enemy-casts-other', indent: true, kind: 'notes', sub: true },
      { heading: 'Battle: on screen' },
      { href: 'subsystems/battle-frame.html', text: 'Battle frame, step by step', key: 'subsystems/battle-frame' },
      { href: 'subsystems/battle-stage-camera.html', text: 'Battle stage and camera', key: 'subsystems/battle-stage-camera' },
      { href: 'subsystems/battle-transition.html', text: 'Battle stage and camera: transition from the field', key: 'subsystems/battle-transition', indent: true, kind: 'more' },
      { href: 'subsystems/battle-smooth-camera.html', text: 'Battle stage and camera: smooth camera', key: 'subsystems/battle-smooth-camera', indent: true, kind: 'more' },
      { href: 'subsystems/battle-stage-camera-case-notes.html', text: 'Battle stage and camera: case notes', key: 'subsystems/battle-stage-camera-case-notes', indent: true, kind: 'notes' },
      { href: 'subsystems/battle-actor-rendering.html', text: 'Battle actor rendering', key: 'subsystems/battle-actor-rendering' },
      { href: 'subsystems/battle-hud.html', text: 'Battle HUD', key: 'subsystems/battle-hud' },
      { href: 'subsystems/battle-hud-numbers.html', text: 'Battle HUD: damage numbers and HP', key: 'subsystems/battle-hud-numbers', indent: true, kind: 'more' },
      { href: 'subsystems/battle-hud-phases.html', text: 'Battle HUD: what is on screen when', key: 'subsystems/battle-hud-phases', indent: true, kind: 'more' },
      { href: 'subsystems/battle-hud-action.html', text: 'Battle HUD: during an action', key: 'subsystems/battle-hud-action', indent: true, kind: 'more' },
      { href: 'subsystems/battle-hud-glides.html', text: 'Battle HUD: glides', key: 'subsystems/battle-hud-glides', indent: true, kind: 'more' },
      { href: 'subsystems/battle-hud-port.html', text: 'Battle HUD: in the port', key: 'subsystems/battle-hud-port', indent: true, kind: 'more' },
      { href: 'subsystems/battle-hud-chrome.html', text: 'Battle HUD: plates and chips', key: 'subsystems/battle-hud-chrome', indent: true, kind: 'ref' },
      { href: 'subsystems/battle-hud-tables.html', text: 'Battle HUD: tables', key: 'subsystems/battle-hud-tables', indent: true, kind: 'ref' },
      { href: 'subsystems/battle-hud-windows.html', text: 'Battle HUD: banners and windows', key: 'subsystems/battle-hud-windows', indent: true, kind: 'ref' },
      { href: 'subsystems/battle-frame-cost.html', text: 'Battle frame cost', key: 'subsystems/battle-frame-cost' },
      { href: 'subsystems/battle-frame-cost-case-notes.html', text: 'Battle frame cost: case notes', key: 'subsystems/battle-frame-cost-case-notes', indent: true, kind: 'notes' },
      { heading: 'World map and cutscenes' },
      { href: 'subsystems/world-map.html', text: 'World map', key: 'subsystems/world-map' },
      { href: 'subsystems/world-map-internals.html', text: 'World map: internals', key: 'subsystems/world-map-internals', indent: true, kind: 'ref' },
      { href: 'subsystems/world-map-case-notes.html', text: 'World map: case notes', key: 'subsystems/world-map-case-notes', indent: true, kind: 'notes' },
      { href: 'subsystems/history-world-map.html', text: 'World map: chapter-1 entrances', key: 'subsystems/history-world-map', indent: true, kind: 'notes' },
      { href: 'subsystems/cutscene.html', text: 'Cutscenes and movies', key: 'subsystems/cutscene' },
      { href: 'subsystems/cutscene-internals.html', text: 'Cutscenes: internals', key: 'subsystems/cutscene-internals', indent: true, kind: 'ref' },
      { href: 'subsystems/cutscene-case-notes.html', text: 'Cutscenes: case notes', key: 'subsystems/cutscene-case-notes', indent: true, kind: 'notes' },
      { heading: 'Menus and town services' },
      { href: 'subsystems/field-menu.html', text: 'Pause menu', key: 'subsystems/field-menu' },
      { href: 'subsystems/field-menu-internals.html', text: 'Pause menu: internals', key: 'subsystems/field-menu-internals', indent: true, kind: 'ref' },
      { href: 'subsystems/inventory.html', text: 'Inventory', key: 'subsystems/inventory' },
      { href: 'subsystems/save-screen.html', text: 'Save screen', key: 'subsystems/save-screen' },
      { href: 'subsystems/save-screen-internals.html', text: 'Save screen: internals', key: 'subsystems/save-screen-internals', indent: true, kind: 'ref' },
      { href: 'subsystems/shop.html', text: 'Shop', key: 'subsystems/shop' },
      { href: 'subsystems/inn.html', text: 'Inn', key: 'subsystems/inn' },
      { heading: 'Minigames' },
      { href: 'subsystems/minigame-fishing.html', text: 'Fishing', key: 'subsystems/minigame-fishing' },
      { href: 'subsystems/minigame-fishing-presentation.html', text: 'Fishing: presentation and code', key: 'subsystems/minigame-fishing-presentation', indent: true, kind: 'ref' },
      { href: 'subsystems/minigame-slot-machine.html', text: 'Slot machine', key: 'subsystems/minigame-slot-machine' },
      { href: 'subsystems/minigame-slot-machine-presentation.html', text: 'Slot machine: presentation and code', key: 'subsystems/minigame-slot-machine-presentation', indent: true, kind: 'ref' },
      { href: 'subsystems/minigame-baka-fighter.html', text: 'Baka Fighter', key: 'subsystems/minigame-baka-fighter' },
      { href: 'subsystems/minigame-baka-fighter-presentation.html', text: 'Baka Fighter: presentation and code', key: 'subsystems/minigame-baka-fighter-presentation', indent: true, kind: 'ref' },
      { href: 'subsystems/minigame-dance.html', text: 'Dance', key: 'subsystems/minigame-dance' },
      { href: 'subsystems/minigame-dance-presentation.html', text: 'Dance: presentation and code', key: 'subsystems/minigame-dance-presentation', indent: true, kind: 'ref' },
      { href: 'subsystems/minigame-muscle-dome.html', text: 'Muscle Dome', key: 'subsystems/minigame-muscle-dome' },
      { href: 'subsystems/minigame-muscle-dome-presentation.html', text: 'Muscle Dome: presentation and code', key: 'subsystems/minigame-muscle-dome-presentation', indent: true, kind: 'ref' },
      { heading: 'Sound and picture' },
      { href: 'subsystems/renderer.html', text: 'Renderer', key: 'subsystems/renderer' },
      { href: 'subsystems/renderer-internals.html', text: 'Renderer: internals', key: 'subsystems/renderer-internals', indent: true, kind: 'ref' },
      { href: 'subsystems/shading.html', text: 'Shading and palettes', key: 'subsystems/shading' },
      { href: 'subsystems/audio.html', text: 'Audio', key: 'subsystems/audio' },
      { href: 'subsystems/audio-internals.html', text: 'Audio: internals', key: 'subsystems/audio-internals', indent: true, kind: 'ref' },
      { href: 'subsystems/audio-case-notes.html', text: 'Audio: case notes', key: 'subsystems/audio-case-notes', indent: true, kind: 'notes' },
      { heading: 'The port' },
      { href: 'subsystems/engine.html', text: 'The engine', key: 'subsystems/engine' },
      { href: 'subsystems/engine-runtime.html', text: 'Engine: how a tick runs', key: 'subsystems/engine-runtime', indent: true, kind: 'more' },
      { href: 'subsystems/engine-field-frame-cost.html', text: 'Engine: field frame cost', key: 'subsystems/engine-field-frame-cost', indent: true, kind: 'more' },
      { href: 'subsystems/engine-derived-frame-cost.html', text: 'Engine: derived cost model', key: 'subsystems/engine-derived-frame-cost', indent: true, kind: 'ref', sub: true },
      { href: 'subsystems/engine-frame-cost-terms.html', text: 'Engine: interrupts, overworld and accuracy', key: 'subsystems/engine-frame-cost-terms', indent: true, kind: 'ref', sub: true },
      { href: 'subsystems/engine-internals.html', text: 'Engine: crates and layering', key: 'subsystems/engine-internals', indent: true, kind: 'more' },
      { href: 'subsystems/engine-view-window.html', text: 'Engine: drawn area and camera', key: 'subsystems/engine-view-window', indent: true, kind: 'more' },
      { href: 'subsystems/engine-scene-picker.html', text: 'Engine: scene picker', key: 'subsystems/engine-scene-picker', indent: true, kind: 'more' },
      { href: 'subsystems/engine-knobs.html', text: 'Engine: settings reference', key: 'subsystems/engine-knobs', indent: true, kind: 'ref' },
      { href: 'subsystems/engine-frame-pacing.html', text: 'Engine: frame-pacing settings', key: 'subsystems/engine-frame-pacing', indent: true, kind: 'ref', sub: true },
      { href: 'subsystems/renderer-port.html', text: 'Port renderer (wgpu)', key: 'subsystems/renderer-port' },
      { href: 'subsystems/renderer-port-enhancements.html', text: 'Port renderer: enhancements', key: 'subsystems/renderer-port-enhancements', indent: true, kind: 'more' },
      { href: 'subsystems/renderer-port-pixel-rules.html', text: 'Port renderer: pixel rules', key: 'subsystems/renderer-port-pixel-rules', indent: true, kind: 'ref' },
      { href: 'subsystems/renderer-port-pcsx-rules.html', text: 'Port renderer: PCSX-Redux rules', key: 'subsystems/renderer-port-pcsx-rules', indent: true, kind: 'ref' },
      { href: 'subsystems/renderer-port-bodies.html', text: 'Port renderer: placement of bodies', key: 'subsystems/renderer-port-bodies', indent: true, kind: 'ref' },
      { href: 'subsystems/renderer-port-case-notes.html', text: 'Port renderer: draw-order cases', key: 'subsystems/renderer-port-case-notes', indent: true, kind: 'notes' },
      { href: 'subsystems/browser-host.html', text: 'Browser host', key: 'subsystems/browser-host' },
      { href: 'subsystems/gameplay-tweaks.html', text: 'Gameplay tweaks', key: 'subsystems/gameplay-tweaks' },
      { href: 'subsystems/run-rules.html', text: 'Run rules', key: 'subsystems/run-rules' },
      { href: 'subsystems/expansion-modes.html', text: 'Expansion game modes', key: 'subsystems/expansion-modes' },
      { href: 'subsystems/expansion-modes-tables.html', text: 'Cards and poker', key: 'subsystems/expansion-modes-tables', indent: true, kind: 'more' },
      { href: 'subsystems/netplay.html', text: 'Netplay', key: 'subsystems/netplay' },
      { href: 'subsystems/netplay-protocol.html', text: 'Netplay protocol', key: 'subsystems/netplay-protocol', indent: true, kind: 'ref' },
      { href: 'subsystems/vr-mode.html', text: 'VR mode (WebXR)', key: 'subsystems/vr-mode' },
      { href: 'subsystems/world-overview-viewer.html', text: 'World-overview viewer', key: 'subsystems/world-overview-viewer' },
    ],
  },
  {
    label: 'formats',
    title: 'File formats',
    /* Groups follow the disc's layering, outermost first: the archive, how
       an entry is unpacked and routed, the bundles a scene or a battle loads
       as a unit, then single assets by kind, the static tables, and the
       archive entries that hold code. formats/index.html and
       docs/formats/overview.md use the same groups in the same order. */
    items: [
      { href: 'formats/index.html', text: 'Formats index', key: 'formats/index' },
      { heading: 'Disc and archive' },
      { href: 'formats/disc.html', text: 'PSX disc geometry', key: 'formats/disc' },
      { href: 'formats/prot.html', text: 'PROT.DAT archive', key: 'formats/prot' },
      { href: 'formats/cdname.html', text: 'CDNAME.TXT name map', key: 'formats/cdname' },
      { href: 'formats/dmy.html', text: 'DMY.DAT dev fixtures', key: 'formats/dmy' },
      { href: 'formats/pochi.html', text: 'Pochi fill slots', key: 'formats/pochi' },
      { heading: 'Compression and dispatch' },
      { href: 'formats/lzs.html', text: 'LZS compression', key: 'formats/lzs' },
      { href: 'formats/data-field.html', text: 'DATA_FIELD chunk stream', key: 'formats/data-field' },
      { href: 'formats/asset-type.html', text: 'Asset type dispatcher', key: 'formats/asset-type' },
      { href: 'formats/asset-descriptor.html', text: 'Asset descriptor', key: 'formats/asset-descriptor' },
      { href: 'formats/pack.html', text: 'Pack format', key: 'formats/pack' },
      { href: 'formats/tim-pack.html', text: 'TIM-pack reader', key: 'formats/tim-pack', indent: true, kind: 'more' },
      { heading: 'Scene and battle bundles' },
      { href: 'formats/scene-bundles.html', text: 'Scene bundles', key: 'formats/scene-bundles' },
      { href: 'formats/field-map.html', text: 'Field map (.MAP)', key: 'formats/field-map' },
      { href: 'formats/scene-v12-table.html', text: 'Walk-on triggers (.PCH)', key: 'formats/scene-v12-table' },
      { href: 'formats/encounter.html', text: 'Encounter record', key: 'formats/encounter' },
      { href: 'formats/battle-id-expander.html', text: 'Encounter record: battle-id expander', key: 'formats/battle-id-expander', indent: true, kind: 'notes' },
      { href: 'formats/camera-regions.html', text: 'Camera regions', key: 'formats/camera-regions' },
      { href: 'formats/man-relocation.html', text: 'MAN relocation', key: 'formats/man-relocation' },
      { href: 'formats/world-map-overlay.html', text: 'World-map animation bank', key: 'formats/world-map-overlay' },
      { href: 'formats/world-map-overlay-draw.html', text: 'World-map animation: from the bank to the screen', key: 'formats/world-map-overlay-draw', indent: true, kind: 'more' },
      { href: 'formats/str-fmv-table.html', text: 'FMV dispatch table', key: 'formats/str-fmv-table' },
      { href: 'formats/effect.html', text: 'Effect bundles', key: 'formats/effect' },
      { href: 'formats/effect-textures.html', text: 'Battle effects: textures, numerals and models', key: 'formats/effect-textures', indent: true, kind: 'more' },
      { href: 'formats/summon-readef.html', text: 'Summon and readef slots', key: 'formats/summon-readef' },
      { href: 'formats/summon-readef-playback.html', text: 'Summon and art files: streaming and playback', key: 'formats/summon-readef-playback', indent: true, kind: 'more' },
      { heading: 'Textures and models' },
      { href: 'formats/tim.html', text: 'PSX TIM', key: 'formats/tim' },
      { href: 'formats/tmd.html', text: 'Legaia TMD', key: 'formats/tmd' },
      { href: 'formats/npc-palette.html', text: 'NPC palettes (row 479)', key: 'formats/npc-palette' },
      { href: 'formats/save-icon.html', text: 'Save-slot portraits', key: 'formats/save-icon' },
      { href: 'formats/ringside-still.html', text: 'Ringside stills', key: 'formats/ringside-still' },
      { heading: 'Characters and animation' },
      { href: 'formats/character-mesh.html', text: 'Character meshes', key: 'formats/character-mesh' },
      { href: 'formats/character-mesh-battle.html', text: 'Character meshes: battle form', key: 'formats/character-mesh-battle', indent: true, kind: 'more' },
      { href: 'formats/battle-data-pack.html', text: 'Player battle files', key: 'formats/battle-data-pack' },
      { href: 'formats/battle-data-pack-animations.html', text: 'Player battle files: animations', key: 'formats/battle-data-pack-animations', indent: true, kind: 'more' },
      { href: 'formats/battle-data-pack-faces.html', text: 'Player battle files: faces and part swaps', key: 'formats/battle-data-pack-faces', indent: true, kind: 'more' },
      { href: 'formats/battle-data-pack-textures.html', text: 'Player battle files: textures', key: 'formats/battle-data-pack-textures', indent: true, kind: 'more' },
      { href: 'formats/battle-data-pack-items.html', text: 'Player battle files: cutting out an item', key: 'formats/battle-data-pack-items', indent: true, kind: 'more' },
      { href: 'formats/anm.html', text: 'ANM animation', key: 'formats/anm' },
      { href: 'formats/mdt.html', text: 'MDT clip bank', key: 'formats/mdt' },
      { href: 'formats/monster-animation.html', text: 'Monster animation', key: 'formats/monster-animation' },
      { href: 'formats/monster-animation-playback.html', text: 'Monster animation: playback', key: 'formats/monster-animation-playback', indent: true, kind: 'more' },
      { href: 'formats/art-data.html', text: 'Art data', key: 'formats/art-data' },
      { href: 'formats/art-data-cues.html', text: 'Tactical Arts: hit effects during play', key: 'formats/art-data-cues', indent: true, kind: 'more' },
      { heading: 'Sound' },
      { href: 'formats/vab.html', text: 'VAB sound bank', key: 'formats/vab' },
      { href: 'formats/seq.html', text: 'SEQ sequences', key: 'formats/seq' },
      { href: 'formats/xa.html', text: 'XA-ADPCM audio', key: 'formats/xa' },
      { href: 'formats/sfx-table.html', text: 'SFX table', key: 'formats/sfx-table' },
      { href: 'formats/sfx-table-playback.html', text: 'Sound effects: open banks and playback', key: 'formats/sfx-table-playback', indent: true, kind: 'more' },
      { href: 'formats/bse-dat.html', text: 'bse.dat battle SFX bank', key: 'formats/bse-dat' },
      { href: 'formats/sound-driver.html', text: 'Sound-driver files', key: 'formats/sound-driver' },
      { heading: 'Text' },
      { href: 'formats/mes.html', text: 'MES dialog', key: 'formats/mes' },
      { href: 'formats/mes-pager.html', text: 'MES: dialogue window', key: 'formats/mes-pager', indent: true, kind: 'ref' },
      { href: 'formats/dialog-font.html', text: 'Dialog font', key: 'formats/dialog-font' },
      { href: 'formats/dialog-font-lines.html', text: 'Dialog font: line width and typing speed', key: 'formats/dialog-font-lines', indent: true, kind: 'more' },
      { href: 'formats/dialog-font-accents.html', text: 'Dialog font: accented letters', key: 'formats/dialog-font-accents', indent: true, kind: 'more' },
      { href: 'formats/place-names.html', text: 'Place names', key: 'formats/place-names' },
      { heading: 'Static tables' },
      { href: 'formats/item-table.html', text: 'Item-name table', key: 'formats/item-table' },
      { href: 'formats/item-effect-table.html', text: 'Item-effect table', key: 'formats/item-effect-table' },
      { href: 'formats/equipment-table.html', text: 'Equipment stats table', key: 'formats/equipment-table' },
      { href: 'formats/accessory-passive-table.html', text: 'Accessory passives', key: 'formats/accessory-passive-table' },
      { href: 'formats/spell-table.html', text: 'Spell table', key: 'formats/spell-table' },
      { href: 'formats/steal-table.html', text: 'Steal table', key: 'formats/steal-table' },
      { href: 'formats/move-power.html', text: 'Move-power table', key: 'formats/move-power' },
      { href: 'formats/move-power-effects.html', text: 'Move effects', key: 'formats/move-power-effects', indent: true, kind: 'more' },
      { href: 'formats/battle-attack-camera-table.html', text: 'Attack-camera table', key: 'formats/battle-attack-camera-table' },
      { href: 'formats/new-game-table.html', text: 'New-game party', key: 'formats/new-game-table' },
      { href: 'formats/save-record.html', text: 'Character save record', key: 'formats/save-record' },
      { href: 'formats/window-script.html', text: 'Window widget scripts', key: 'formats/window-script' },
      { heading: 'Code overlays' },
      { href: 'formats/mips-overlay.html', text: 'MIPS overlay code', key: 'formats/mips-overlay' },
      { href: 'formats/overlay-ptr-table.html', text: 'Overlay pointer tables', key: 'formats/overlay-ptr-table' },
      { href: 'formats/slot-b-module-layout.html', text: 'Slot-B module layout', key: 'formats/slot-b-module-layout' },
      { heading: "The port's own formats" },
      { href: 'formats/expansion-pack.html', text: 'Expansion pack format', key: 'formats/expansion-pack' },
      { href: 'formats/expansion-pack-battle.html', text: 'Packs: battles and progression', key: 'formats/expansion-pack-battle', indent: true, kind: 'more' },
      { href: 'formats/expansion-pack-boss-scripts.html', text: 'Packs: boss scripts', key: 'formats/expansion-pack-boss-scripts', indent: true, kind: 'more', sub: true },
      { href: 'formats/expansion-pack-quests.html', text: 'Packs: quests and dialogue', key: 'formats/expansion-pack-quests', indent: true, kind: 'more' },
      { href: 'formats/expansion-pack-cutscenes.html', text: 'Packs: cutscenes', key: 'formats/expansion-pack-cutscenes', indent: true, kind: 'more' },
      { href: 'formats/expansion-pack-maps.html', text: 'Packs: maps', key: 'formats/expansion-pack-maps', indent: true, kind: 'more' },
      { href: 'formats/expansion-pack-map-objects.html', text: 'Packs: NPCs and props', key: 'formats/expansion-pack-map-objects', indent: true, kind: 'more', sub: true },
      { href: 'formats/expansion-pack-map-running.html', text: 'Packs: checking and running a map', key: 'formats/expansion-pack-map-running', indent: true, kind: 'more', sub: true },
      { href: 'formats/expansion-pack-map-dressing.html', text: 'Packs: map dressing', key: 'formats/expansion-pack-map-dressing', indent: true, kind: 'more', sub: true },
      { href: 'formats/expansion-pack-map-atmosphere.html', text: 'Packs: light, motion and air', key: 'formats/expansion-pack-map-atmosphere', indent: true, kind: 'more', sub: true },
      { href: 'formats/expansion-pack-map-terrain.html', text: 'Packs: map terrain', key: 'formats/expansion-pack-map-terrain', indent: true, kind: 'more', sub: true },
      { href: 'formats/expansion-pack-items.html', text: 'Packs: items and shops', key: 'formats/expansion-pack-items', indent: true, kind: 'more' },
      { href: 'formats/expansion-pack-arts.html', text: 'Packs: arts and Seru', key: 'formats/expansion-pack-arts', indent: true, kind: 'more' },
      { href: 'formats/expansion-pack-audio.html', text: 'Packs: audio', key: 'formats/expansion-pack-audio', indent: true, kind: 'more' },
      { href: 'formats/expansion-pack-modes.html', text: 'Packs: cards and game modes', key: 'formats/expansion-pack-modes', indent: true, kind: 'more' },
      { href: 'formats/expansion-pack-bundle.html', text: 'Packs: sharing and updating', key: 'formats/expansion-pack-bundle', indent: true, kind: 'more' },
      { href: 'formats/expansion-pack-saves.html', text: 'Packs: saves', key: 'formats/expansion-pack-saves', indent: true, kind: 'ref' },
      { heading: 'Names that are not formats' },
      { href: 'formats/field-pack.html', text: 'Field-pack: a chunk header', key: 'formats/field-pack' },
      { href: 'formats/navmesh.html', text: 'Navmesh: a scratch buffer', key: 'formats/navmesh' },
    ],
  },
  {
    label: 'tooling',
    title: 'Tools and methods',
    /* Task groups, in the order tooling/index.html presents them. That index
       is the directory's own and also lists the how-to pages (extraction, the
       randomizer, language packs), which the sidebar files under Guides. The
       in-browser tools are explore pages and live in the rail. */
    items: [
      { href: 'tooling/index.html', text: 'Tooling index', key: 'tooling/index' },
      { heading: 'Patch a disc' },
      { href: 'writeups/disc-patching/index.html', text: 'Patching a sealed disc', key: 'writeups/disc-patching/index' },
      { href: 'writeups/disc-patching/a-static-tables.html', text: 'Tier A: static tables', key: 'writeups/disc-patching/a-static-tables', indent: true, kind: 'more' },
      { href: 'writeups/disc-patching/b-lzs-slots.html', text: 'Tier B: editing inside LZS', key: 'writeups/disc-patching/b-lzs-slots', indent: true, kind: 'more' },
      { href: 'writeups/disc-patching/c-field-vm-operands.html', text: 'Tier C: field-VM bytecode', key: 'writeups/disc-patching/c-field-vm-operands', indent: true, kind: 'more' },
      { href: 'writeups/disc-patching/d-man-relocation.html', text: 'Tier D: MAN relocation', key: 'writeups/disc-patching/d-man-relocation', indent: true, kind: 'more' },
      { href: 'writeups/disc-patching/e-rodata-gap-code.html', text: 'Tier E: rodata-gap code', key: 'writeups/disc-patching/e-rodata-gap-code', indent: true, kind: 'more' },
      { href: 'writeups/disc-patching/f-overlay-dead-region.html', text: 'Tier F: overlay dead region', key: 'writeups/disc-patching/f-overlay-dead-region', indent: true, kind: 'more' },
      { href: 'writeups/disc-patching/g-ram-payload-carrier.html', text: 'Tier G: RAM-patch carrier', key: 'writeups/disc-patching/g-ram-payload-carrier', indent: true, kind: 'more' },
      { href: 'tooling/randomizer-internals.html', text: 'Randomizer: internals', key: 'tooling/randomizer-internals' },
      { href: 'tooling/randomizer-code-hooks.html', text: 'Randomizer: code hooks and free space', key: 'tooling/randomizer-code-hooks', indent: true, kind: 'more' },
      { href: 'tooling/randomizer-delilas.html', text: 'Delilas Challenge and party swap', key: 'tooling/randomizer-delilas' },
      { href: 'tooling/randomizer-delilas-challenge.html', text: 'Delilas: the Challenge course', key: 'tooling/randomizer-delilas-challenge', indent: true, kind: 'more' },
      { href: 'tooling/randomizer-delilas-models.html', text: 'Delilas: models, poses and voices', key: 'tooling/randomizer-delilas-models', indent: true, kind: 'more' },
      { href: 'tooling/randomizer-delilas-arts.html', text: 'Delilas: the signature arts', key: 'tooling/randomizer-delilas-arts', indent: true, kind: 'more' },
      { href: 'tooling/pal-localizations.html', text: 'Official PAL localizations', key: 'tooling/pal-localizations' },
      { heading: 'Read the code' },
      { href: 'tooling/ghidra.html', text: 'Ghidra in Docker', key: 'tooling/ghidra' },
      { href: 'tooling/static-overlay-pipeline.html', text: 'Static overlay pipeline', key: 'tooling/static-overlay-pipeline' },
      { href: 'tooling/address-reference-scan.html', text: 'Address-reference scan', key: 'tooling/address-reference-scan' },
      { heading: 'Record the original game' },
      { href: 'tooling/overlay-capture.html', text: 'Overlay capture', key: 'tooling/overlay-capture' },
      { href: 'tooling/mednafen-automation.html', text: 'Mednafen automation', key: 'tooling/mednafen-automation' },
      { href: 'tooling/pcsx-redux-automation.html', text: 'PCSX-Redux automation', key: 'tooling/pcsx-redux-automation' },
      { href: 'tooling/spine-flag-writers-capture.html', text: 'Example: story-flag writers', key: 'tooling/spine-flag-writers-capture', indent: true, kind: 'notes' },
      { href: 'tooling/playthrough-coverage.html', text: 'Playthrough coverage', key: 'tooling/playthrough-coverage' },
      { heading: 'Measuring: start here' },
      { href: 'tooling/measuring-parity.html', text: 'Measuring against retail', key: 'tooling/measuring-parity' },
      { href: 'tooling/verification-ladder.html', text: 'The verification ladder', key: 'tooling/verification-ladder' },
      { href: 'tooling/porting-by-reimplementation-checks.html', text: 'The verification ladder: table of checks', key: 'tooling/porting-by-reimplementation-checks', indent: true, kind: 'ref' },
      { href: 'tooling/score-distribution.html', text: 'Score distribution', key: 'tooling/score-distribution' },
      { href: 'tooling/pixel-reasons.html', text: 'Pixel reasons', key: 'tooling/pixel-reasons' },
      { heading: 'Measuring: what is covered' },
      { href: 'tooling/port-catalog.html', text: 'Port catalog', key: 'tooling/port-catalog' },
      { href: 'tooling/port-provenance.html', text: 'Port provenance', key: 'tooling/port-provenance' },
      { href: 'tooling/execution-census.html', text: 'Execution census', key: 'tooling/execution-census' },
      { href: 'tooling/disc-coverage.html', text: 'Disc coverage', key: 'tooling/disc-coverage' },
      { href: 'tooling/byte-accounting.html', text: 'Byte accounting', key: 'tooling/byte-accounting' },
      { href: 'tooling/byte-accounting-residue.html', text: 'Byte accounting: what the residue was', key: 'tooling/byte-accounting-residue', indent: true, kind: 'notes' },
      { href: 'tooling/field-op-census.html', text: 'Field-op census', key: 'tooling/field-op-census' },
      { href: 'tooling/capture-coverage.html', text: 'Capture coverage', key: 'tooling/capture-coverage' },
      { heading: 'Measuring: one routine' },
      { href: 'tooling/retail-kernel-differential.html', text: 'Retail kernel differential', key: 'tooling/retail-kernel-differential' },
      { href: 'tooling/retail-kernel-differential-findings.html', text: 'Differential: battle and minigames', key: 'tooling/retail-kernel-differential-findings', indent: true, kind: 'notes' },
      { href: 'tooling/retail-kernel-differential-findings-field.html', text: 'Differential: field and system', key: 'tooling/retail-kernel-differential-findings-field', indent: true, kind: 'notes' },
      { href: 'tooling/retail-kernel-differential-cast-walks.html', text: 'Differential: whole casts', key: 'tooling/retail-kernel-differential-cast-walks', indent: true, kind: 'notes' },
      { href: 'tooling/retail-kernel-differential-frame-steps.html', text: 'Differential: frame steps', key: 'tooling/retail-kernel-differential-frame-steps', indent: true, kind: 'notes' },
      { heading: 'Measuring: one moment' },
      { href: 'tooling/retail-compare.html', text: 'Retail comparison corpus', key: 'tooling/retail-compare' },
      { href: 'tooling/retail-compare-seeding.html', text: 'Corpus: from save state to session', key: 'tooling/retail-compare-seeding', indent: true, kind: 'more' },
      { href: 'tooling/retail-compare-battle-seed.html', text: 'Corpus: battle captures', key: 'tooling/retail-compare-battle-seed', indent: true, kind: 'more' },
      { href: 'tooling/retail-compare-battle-drive.html', text: 'Corpus: replaying to the moment', key: 'tooling/retail-compare-battle-drive', indent: true, kind: 'more' },
      { href: 'tooling/retail-compare-image.html', text: 'Corpus: comparing the picture', key: 'tooling/retail-compare-image', indent: true, kind: 'more' },
      { href: 'tooling/retail-compare-reference.html', text: 'Corpus: commands and channels', key: 'tooling/retail-compare-reference', indent: true, kind: 'ref' },
      { href: 'tooling/retail-compare-divergence.html', text: 'Corpus: causes of low scores', key: 'tooling/retail-compare-divergence', indent: true, kind: 'notes' },
      { href: 'tooling/retail-compare-case-notes.html', text: 'Corpus: case notes', key: 'tooling/retail-compare-case-notes', indent: true, kind: 'notes' },
      { heading: 'Measuring: a stretch of play' },
      { href: 'tooling/cast-sequence-oracle.html', text: 'Cast-sequence oracle', key: 'tooling/cast-sequence-oracle' },
      { href: 'tooling/cast-sequence-oracle-alignment.html', text: 'Cast-sequence oracle: one fight on both sides', key: 'tooling/cast-sequence-oracle-alignment', indent: true, kind: 'more' },
      { href: 'tooling/cast-sequence-oracle-scores.html', text: 'Cast-sequence oracle: sound, strict score, ratchets', key: 'tooling/cast-sequence-oracle-scores', indent: true, kind: 'more' },
      { href: 'tooling/cast-sequence-oracle-notes.html', text: 'Cast-sequence oracle: case notes', key: 'tooling/cast-sequence-oracle-notes', indent: true, kind: 'notes' },
      { href: 'tooling/walk-film.html', text: 'Field walk film', key: 'tooling/walk-film' },
      { href: 'tooling/walk-film-sets.html', text: 'Field walk film: film sets', key: 'tooling/walk-film-sets', indent: true, kind: 'more' },
      { href: 'tooling/walk-film-sound.html', text: 'Field walk film: sound and menus', key: 'tooling/walk-film-sound', indent: true, kind: 'more' },
      { href: 'tooling/walk-film-state.html', text: 'Field walk film: state from the save', key: 'tooling/walk-film-state', indent: true, kind: 'ref' },
      { href: 'tooling/walk-film-phase.html', text: 'Field walk film: frame phase and cost', key: 'tooling/walk-film-phase', indent: true, kind: 'ref' },
      { href: 'tooling/walk-film-findings.html', text: 'Field walk film: camera and placements', key: 'tooling/walk-film-findings', indent: true, kind: 'notes' },
      { href: 'tooling/walk-film-findings-scripts.html', text: 'Field walk film: talks and scripts', key: 'tooling/walk-film-findings-scripts', indent: true, kind: 'notes' },
      { href: 'tooling/minigame-film.html', text: 'Minigame film', key: 'tooling/minigame-film' },
      { href: 'tooling/gate-replay.html', text: 'Gate replay', key: 'tooling/gate-replay' },
      { href: 'tooling/free-run.html', text: 'Free-running comparison', key: 'tooling/free-run' },
      { href: 'tooling/recomp-differential.html', text: 'Recomp differential', key: 'tooling/recomp-differential' },
      { heading: 'Checking the port alone' },
      { href: 'tooling/determinism-replay.html', text: 'Determinism replay', key: 'tooling/determinism-replay' },
      { href: 'tooling/frame-hash.html', text: 'Browser frame hash', key: 'tooling/frame-hash' },
      { href: 'tooling/host-drift.html', text: 'Host drift', key: 'tooling/host-drift' },
      { href: 'tooling/full-game-ladder.html', text: 'Full-game ladder', key: 'tooling/full-game-ladder' },
      { href: 'tooling/soak-harness.html', text: 'Soak harness', key: 'tooling/soak-harness' },
      { heading: 'Upkeep and releases' },
      { href: 'tooling/ratchet-integrity.html', text: 'Ratchet integrity', key: 'tooling/ratchet-integrity' },
      { href: 'tooling/frame-bench.html', text: 'Frame benchmark', key: 'tooling/frame-bench' },
      { href: 'tooling/build-and-test-speed.html', text: 'Build and test speed', key: 'tooling/build-and-test-speed' },
      { href: 'tooling/releases.html', text: 'Tagged releases', key: 'tooling/releases' },
    ],
  },
  {
    label: 'reference',
    title: 'Reference',
    items: [
      { href: 'reference/index.html', text: 'Reference index', key: 'reference/index' },
      { href: 'reference/glossary.html', text: 'Glossary', key: 'reference/glossary' },
      { heading: 'Code and memory' },
      { href: 'reference/functions.html', text: 'Key functions', key: 'reference/functions' },
      { href: 'reference/memory-map.html', text: 'PSX RAM map', key: 'reference/memory-map' },
      { href: 'reference/builds.html', text: 'Builds and debug features', key: 'reference/builds' },
      { href: 'reference/pal-builds.html', text: 'PAL builds', key: 'reference/pal-builds' },
      { heading: 'Names and labels' },
      { href: 'reference/gamedata.html', text: 'Game-data tables', key: 'reference/gamedata' },
      { href: 'reference/cheats.html', text: 'Cheat databases', key: 'reference/cheats' },
      { href: 'reference/scene-names.html', text: 'Scene names', key: 'reference/scene-names' },
      { heading: 'State of the research' },
      { href: 'reference/open-rev-eng-threads.html', text: 'Open questions', key: 'reference/open-rev-eng-threads' },
      { href: 'reference/re-settled-threads.html', text: 'Settled questions', key: 'reference/re-settled-threads' },
      { href: 'reference/re-do-not-re-walk.html', text: 'Falsified readings', key: 'reference/re-do-not-re-walk' },
    ],
  },
  /* ----- Explore zone: the interactive pages (grouped by EXPLORE_GROUPS) ----- */
  {
    label: 'explore',
    title: 'Explore',
    items: [
      { href: 'play.html',                      text: 'Play the port',            key: 'play' },
      { href: 'viewer.html',                    text: 'Asset viewer',             key: 'viewer' },
      { href: 'media.html',                     text: 'Media browser',            key: 'media' },
      { href: 'tooling/rom-patcher.html',       text: 'ROM patcher',              key: 'tooling/rom-patcher' },
      { href: 'tooling/save-editor.html',       text: 'Save editor',              key: 'tooling/save-editor' },
      { href: 'tooling/translation-workbench.html', text: 'Translation workbench', key: 'tooling/translation-workbench' },
      { href: 'tooling/expansion-workbench.html', text: 'Expansion workbench',   key: 'tooling/expansion-workbench' },
      { href: 'world.html',                     text: 'Game world',               key: 'world' },
      { href: 'shops.html',                     text: 'Shops & vendors',          key: 'shops' },
      { href: 'minigames.html',                 text: 'Minigames',                key: 'minigames' },
      { href: 'modes.html',                     text: 'Custom game modes',        key: 'modes' },
      { href: 'arts.html',                      text: 'Tactical Arts',            key: 'arts' },
      { href: 'magic.html',                     text: 'Seru magic & summons',     key: 'magic' },
      { href: 'monsters.html',                  text: 'Enemy table',              key: 'monsters' },
      { href: 'characters.html',                text: 'Characters',               key: 'characters' },
      { href: 'npcs.html',                      text: 'NPCs',                     key: 'npcs' },
      { href: 'world-overview.html',            text: 'World overview',           key: 'world-overview' },
      { href: 'disc-map.html',                  text: 'Disc map',                 key: 'disc-map' },
    ],
  },
];

/* ---------- Zones ---------- */
/* Interactive pages get app chrome; everything else is read: a guide or a technical doc. */
const EXPLORE_KEYS = new Set([
  'home', 'play', 'viewer', 'media', 'tooling/rom-patcher', 'tooling/save-editor', 'tooling/translation-workbench', 'tooling/expansion-workbench', 'world', 'shops',
  'minigames', 'modes', 'arts', 'magic', 'monsters', 'characters', 'npcs', 'world-overview', 'disc-map',
]);
/* The two reading zones, each a list of NAV section labels. A page's zone is
   the zone of the section that lists it, never its URL: tooling/ holds both
   how-to pages (Guides) and instruments (Technical docs). */
const READING_ZONES = {
  guides: { title: 'Guides', landing: 'guides/index', sections: ['guides', 'using the tools', 'mods', 'packs', 'write-ups', 'beyond legaia'] },
  docs: { title: 'Technical docs', landing: 'architecture', sections: ['overview', 'subsystems', 'formats', 'tooling', 'reference'] },
};
/* Sections that open collapsed unless they hold the current page (or the
   reader opened them before): each is a long reference list, and all of them
   expanded at once bury the short section a newcomer wants first. */
const COLLAPSED_BY_DEFAULT = new Set(['subsystems', 'formats', 'tooling', 'reference']);

/* NAV sections of one reading zone, in NAV order. The 'explore' section is in
   neither - those pages live in the rail + home grid. */
function zoneSections(zone) {
  const z = READING_ZONES[zone];
  return z ? NAV.filter(s => z.sections.includes(s.label)) : [];
}

function readingSections() {
  return Object.keys(READING_ZONES).flatMap(zoneSections);
}

function zoneForKey(key) {
  if (EXPLORE_KEYS.has(key || 'home')) return 'explore';
  return zoneSections('guides').some(s => s.items.some(i => i.key === key)) ? 'guides' : 'docs';
}

/* Explore sidebar: every interactive page, grouped like the home launcher,
   so each one is reachable from the left nav on any explore page. */
const EXPLORE_GROUPS = [
  { label: 'play',           title: 'Play', keys: ['play', 'minigames'] },
  { label: 'modding',        title: 'Mod your disc', keys: ['tooling/rom-patcher', 'tooling/save-editor', 'tooling/translation-workbench'] },
  { label: 'expansion packs', title: 'Expansion Packs', keys: ['modes', 'tooling/expansion-workbench'] },
  { label: 'browse the disc', title: 'Explore the game data', keys: [
    '#Viewers', 'viewer', 'media', 'world-overview', 'disc-map',
    '#Game guide', 'world', 'characters', 'npcs', 'monsters', 'arts', 'magic', 'shops',
  ] },
];

function exploreNavSections() {
  const byKey = new Map();
  for (const section of NAV) for (const item of section.items) if (item.key) byKey.set(item.key, item);
  return EXPLORE_GROUPS.map(g => ({
    label: g.label,
    title: g.title,
    /* A '#Name' key opens a group, as a docs `{ heading }` row does. */
    items: g.keys.map(k => (k.startsWith('#') ? { heading: k.slice(1) } : byKey.get(k))).filter(Boolean),
  }));
}

/* Icon rail: one entry per zone shortcut. `match` marks the entry active. */
const RAIL = [
  { label: 'Home',   href: 'index.html',              match: k => k === 'home',
    icon: '<path d="M4 11.5 12 5l8 6.5"/><path d="M6.5 10.5V19h11v-8.5"/>' },
  { label: 'Play',   href: 'play.html',               match: k => k === 'play' || k === 'minigames' || k === 'modes',
    icon: '<rect x="3" y="8" width="18" height="9" rx="4.5"/><path d="M8 11v3M6.5 12.5h3"/><circle cx="15.5" cy="11.5" r="0.9"/><circle cx="17.8" cy="13.4" r="0.9"/>' },
  { label: 'Mods',   href: 'tooling/rom-patcher.html', match: k => k === 'tooling/rom-patcher' || k === 'tooling/save-editor' || k === 'tooling/translation-workbench' || k === 'tooling/expansion-workbench',
    icon: '<path d="M4 8h4c3.5 0 4.5 8 8 8h4M4 16h4c1.4 0 2.4-1.1 3.2-2.3M12.8 10.2C13.8 9 14.8 8 16 8h4"/><path d="M18 6l2.5 2L18 10M18 14l2.5 2-2.5 2"/>' },
  { label: 'Browse', href: 'viewer.html',             match: k => ['viewer', 'media', 'world', 'world-overview', 'characters', 'npcs', 'monsters', 'shops', 'arts', 'magic', 'disc-map'].includes(k),
    icon: '<path d="M7 9 12 6l5 3v6l-5 3-5-3z"/><path d="M7 9l5 3 5-3M12 12v6"/>' },
  { label: 'Guides', href: 'guides/index.html',       match: (k, zone) => zone === 'guides',
    icon: '<path d="M4 6.5C5.5 5.5 7.5 5 9 5s3 .5 3 .5V19s-1.5-.5-3-.5-3.5.5-5 1.5zM20 6.5C18.5 5.5 16.5 5 15 5s-3 .5-3 .5V19s1.5-.5 3-.5 3.5.5 5 1.5z"/>' },
  { label: 'Docs',   href: 'architecture.html',       match: (k, zone) => zone === 'docs',
    icon: '<path d="M7 3h7l4 4v14H7z"/><path d="M14 3v4h4M11 12l-2 2.5 2 2.5M14 12l2 2.5-2 2.5"/>' },
];

/* ---------- Helpers ---------- */
function resolveHref(href, depth) {
  if (depth === 0) return href;
  if (/^https?:/.test(href)) return href;
  return '../'.repeat(depth) + href;
}

function depthFromKey(key) {
  if (!key || key === 'home') return 0;
  return key.split('/').length - 1;
}

function flattenNav() {
  const out = [];
  for (const section of NAV) for (const item of section.items) if (item.key) out.push(item);
  return out;
}

function findSiblings(activeKey) {
  /* Prev/next stays within the page's own zone: walking off the end of the
     guides into a RAM map (or an interactive page) is no reading order. */
  const flat = [];
  for (const section of zoneSections(zoneForKey(activeKey))) {
    for (const item of section.items) if (item.key && item.key !== 'home') flat.push(item);
  }
  const idx = flat.findIndex(x => x.key === activeKey);
  if (idx < 0) return { prev: null, next: null };
  return {
    prev: idx > 0 ? flat[idx - 1] : null,
    next: idx < flat.length - 1 ? flat[idx + 1] : null,
  };
}

function slugify(s) {
  return s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');
}

/* ---------- Zone sidebar (docs tree, or grouped explore pages) ---------- */
function buildSidebar(active, depth, zone) {
  const sidebar = document.createElement('aside');
  sidebar.className = 'sidebar';
  sidebar.id = 'sidebar';

  /* Zone shortcuts, mirroring the icon rail. The rail is a different
     destination set from the page list below it, and the rail is hidden at
     the drawer breakpoint - so without this strip a phone loses every
     top-level destination. Hidden by CSS while the rail is on screen. */
  sidebar.appendChild(buildZoneShortcuts(active, zone, depth));

  /* Everything below the strip. On a desktop it is `display: contents` and
     the sidebar itself scrolls; in the phone drawer it is the scroller, so
     the strip above it stays put without relying on `position: sticky`,
     which some phone browsers let scroll up under the top bar. */
  const list = document.createElement('div');
  list.className = 'sidebar-list';
  sidebar.appendChild(list);

  const head = document.createElement('div');
  head.className = 'sidebar-head';
  head.textContent = zone === 'explore' ? 'Explore' : READING_ZONES[zone].title;
  list.appendChild(head);

  const sections = zone === 'explore'
    ? exploreNavSections()
    : zoneSections(zone);
  for (const section of sections) {
    const sec = document.createElement('div');
    sec.className = 'sidebar-section';
    sec.dataset.section = section.label;

    const hasActive = section.items.some(item => item.key === active);
    if (hasActive) sec.classList.add('has-active');

    /* Section header (toggle) */
    const tog = document.createElement('button');
    tog.type = 'button';
    tog.className = 'sidebar-section-toggle';
    tog.innerHTML = '<span class="arrow">▾</span>' + (section.title || section.label);
    tog.setAttribute('aria-expanded', 'true');
    tog.addEventListener('click', () => {
      sec.classList.toggle('collapsed');
      tog.setAttribute('aria-expanded', String(!sec.classList.contains('collapsed')));
      rememberFold(section.label, sec.classList.contains('collapsed'));
    });
    sec.appendChild(tog);

    /* Item list */
    const nav = document.createElement('nav');
    nav.className = 'sidebar-nav';
    nav.setAttribute('aria-label', section.title || section.label);
    /* A `{ heading }` row opens a group: the subhead plus every item up to
       the next heading sit in one .sidebar-group, so CSS can draw the group
       as a tree branch (guide rail down the left of its items). */
    let parent = nav;
    /* The companions of the last unindented row: { row, item, list }, with the
       last companion (`last`) and the list folded under it (`sub`). */
    let family = null;
    for (const item of section.items) {
      if (!item.indent) family = null;
      if (item.heading) {
        /* A group inside a long section: its title folds the pages under it.
           Nothing in this list may be plain text; it reads as a dead link. */
        const group = document.createElement('div');
        group.className = 'sidebar-group';
        parent = document.createElement('div');
        parent.className = 'sidebar-group-items';
        group.append(groupToggle(group, section.label + '/' + item.heading, item.heading), parent);
        nav.appendChild(group);
        continue;
      }
      if (item.key === 'home') continue; /* Home lives in the rail, not the docs tree */
      const a = document.createElement('a');
      a.href = resolveHref(item.href, depth);
      a.textContent = item.text;
      a.dataset.key = item.key;
      if (item.key === active) { a.classList.add('active'); a.setAttribute('aria-current', 'page'); }
      if (item.indent) a.classList.add('nav-child');
      if (item.kind && family) {
        if (!family.list) openFamily(family, section, active);
        /* Under its subject the row drops the prefix; the full name stays the
           label everywhere it stands alone (search, prev / next, breadcrumb). */
        const own = shortLabel(item);
        a.textContent = own.charAt(0).toUpperCase() + own.slice(1);
        if (item.sub) {
          /* One level deeper: folded under the companion it details. */
          if (!family.sub) {
            const subs = subsOf(section.items, family.last.item.key);
            const inside = family.last.item.key === active || subs.some(k => k.key === active);
            family.sub = foldUnder(family.last.row, subs.length, family.last.item.text, inside);
          }
          family.sub.appendChild(a);
        } else {
          family.list.appendChild(a);
          family.last = { row: a, item };
          family.sub = null;
        }
      } else {
        parent.appendChild(a);
      }
      if (!item.indent) family = { row: a, item };
      if (item.key === active && parent !== nav) openActiveGroup(parent.parentNode);
    }
    sec.appendChild(nav);

    /* Restore collapsed state from localStorage (don't collapse the active section) */
    const collapsed = foldOf(section.label, COLLAPSED_BY_DEFAULT.has(section.label));
    if (collapsed && !hasActive) {
      sec.classList.add('collapsed');
      tog.setAttribute('aria-expanded', 'false');
    }

    list.appendChild(sec);
  }

  const foot = document.createElement('div');
  foot.className = 'sidebar-foot';
  foot.innerHTML =
    '<a href="https://github.com/AndrewAltimit/legend-of-legaia-re" target="_blank" rel="noopener">GitHub →</a><br>' +
    'Tooling: MIT or Unlicense.<br>' +
    'No Sony bytes shipped.';
  list.appendChild(foot);

  return sidebar;
}

/* Which sections and groups the reader folded, kept between pages. */
function savedFolds() {
  try { return JSON.parse(localStorage.getItem('sidebar-collapsed') || '{}') || {}; } catch (e) { return {}; }
}
function foldOf(name, otherwise) {
  const saved = savedFolds();
  return name in saved ? !!saved[name] : otherwise;
}
function rememberFold(name, collapsed) {
  try { localStorage.setItem('sidebar-collapsed', JSON.stringify(Object.assign(savedFolds(), { [name]: collapsed }))); } catch (e) {}
}

/* The title of a group of pages: a button that folds them. */
function groupToggle(group, name, title) {
  const btn = document.createElement('button');
  btn.type = 'button';
  btn.className = 'sidebar-subhead';
  btn.innerHTML = '<span class="arrow" aria-hidden="true">▾</span>';
  btn.append(title);
  const set = (collapsed) => {
    group.classList.toggle('collapsed', collapsed);
    btn.setAttribute('aria-expanded', String(!collapsed));
  };
  set(foldOf(name, false));
  btn.addEventListener('click', () => {
    set(!group.classList.contains('collapsed'));
    rememberFold(name, group.classList.contains('collapsed'));
  });
  return btn;
}

/* The group that holds the page being read is open, whatever was saved. */
function openActiveGroup(group) {
  group.classList.add('has-active');
  group.classList.remove('collapsed');
  group.querySelector('.sidebar-subhead').setAttribute('aria-expanded', 'true');
}

/* What a companion page is for (NAV `kind`), as the series box says it. */
const KIND_TITLES = { more: 'In depth', ref: 'Reference', notes: 'Case notes' };

/* "Cast modules: damage" -> "damage", for a list already headed by the subject.
   "Tier A: static tables" keeps its prefix: that one is an order, not a subject. */
function shortLabel(item) { return /^Tier /.test(item.text) ? item.text : item.text.replace(/^[^:]+: /, ''); }

/* The pages of one subject: an unindented NAV row and the companions (rows
   with a `kind`) under it. Null for a page that has none. */
function familyOf(items, key) {
  const at = items.findIndex(i => i.key === key);
  if (at < 0) return null;
  let head = at;
  while (head > 0 && items[head].indent) head--;
  const kids = [];
  for (let i = head + 1; i < items.length && items[i].indent; i++) if (items[i].kind) kids.push(items[i]);
  if (!kids.length || (at !== head && !items[at].kind)) return null;
  return { parent: items[head], kids };
}

/* A list folded behind a button on `row`: the button shows how many pages it
   holds and opens it. Returns the list, which sits right after the row. */
function foldUnder(row, count, label, open) {
  const wrap = document.createElement('div');
  wrap.className = 'nav-row';
  row.replaceWith(wrap);
  wrap.appendChild(row);
  const btn = document.createElement('button');
  btn.type = 'button';
  btn.className = 'nav-more';
  btn.setAttribute('aria-label', count + ' more pages: ' + label);
  const list = document.createElement('div');
  list.className = 'nav-kids';
  const set = (on) => {
    list.hidden = !on;
    btn.setAttribute('aria-expanded', String(on));
    btn.textContent = on ? '\u2212' : '+' + count;
  };
  set(open);
  btn.addEventListener('click', () => set(list.hidden));
  wrap.appendChild(btn);
  wrap.after(list);
  return list;
}

/* The `sub` rows that hang off a companion: the rows right after it. */
function subsOf(items, key) {
  const out = [];
  for (let i = items.findIndex(x => x.key === key) + 1; i < items.length && items[i].sub; i++) out.push(items[i]);
  return out;
}

/* The companion a `sub` row hangs off; the row itself for any other. */
function hubOf(items, item) {
  let i = items.indexOf(item);
  while (items[i].sub) i--;
  return items[i];
}

/* Fold a parent's companions behind a button on its row. Nearly half the
   subsystem rows are companions, and with all of them listed a newcomer could
   not see the subjects. Open when the reader is on one of the pages. */
function openFamily(family, section, active) {
  const fam = familyOf(section.items, family.item.key);
  const open = family.item.key === active || fam.kids.some(k => k.key === active);
  family.list = foldUnder(family.row, fam.kids.length, family.item.text, open);
}

/* ---------- Series box ----------
 * A subject split over several pages needs each page to say which part it is.
 * Built from NAV, so it cannot drift: a companion gets it under its header, the
 * subject's main page at its foot. */
function buildSeriesBox(active, depth) {
  const content = document.querySelector('.content');
  const header = content && content.querySelector('.page-header');
  const section = readingSections().find(s => s.items.some(i => i.key === active));
  const fam = section && familyOf(section.items, active);
  if (!header || !fam) return;
  const main = fam.parent.key === active;
  let box = document.createElement('nav');
  box.className = 'series-box';
  box.setAttribute('aria-label', 'Pages on this subject');
  const link = (item) => {
    if (item.key === active) {
      const b = document.createElement('strong');
      b.setAttribute('aria-current', 'page');
      b.textContent = item === group ? 'overview' : short(item);
      return b;
    }
    const a = document.createElement('a');
    a.href = resolveHref(item.href, depth);
    a.textContent = item === group ? 'overview' : short(item);
    return a;
  };
  /* Inside the box the subject is already named, so the prefix goes. */
  const short = (item) => (item === fam.parent ? item.text : shortLabel(item));
  let group = null; /* the companion whose group of pages has a line of its own */
  const line = (title, items, counts) => {
    if (!items.length) return;
    const dt = document.createElement('dt');
    dt.textContent = title;
    const dd = document.createElement('dd');
    items.forEach((item) => {
      const el = link(item);
      const subs = counts ? subsOf(section.items, item.key).length : 0;
      if (subs) {
        const n = document.createElement('span');
        n.className = 'series-count';
        n.textContent = ' +' + subs;
        n.title = subs + ' more pages under this one';
        const pair = document.createElement('span');
        pair.append(el, n);
        dd.appendChild(pair);
      } else dd.appendChild(el);
    });
    list.append(dt, dd);
  };
  const list = document.createElement('dl');
  if (!main) {
    line('Start with', [fam.parent]);
    /* The group the page is in, if it hangs off a companion or has pages of
       its own under it; the other groups show as their first page and a count. */
    const hub = hubOf(section.items, fam.kids.find(k => k.key === active));
    const subs = subsOf(section.items, hub.key);
    if (subs.length) {
      const name = short(hub);
      group = hub;
      line(name.charAt(0).toUpperCase() + name.slice(1), [hub, ...subs]);
    }
  }
  for (const kind of Object.keys(KIND_TITLES)) line(KIND_TITLES[kind], fam.kids.filter(k => k.kind === kind && !k.sub && k !== group), true);
  if (main) {
    const p = document.createElement('p');
    p.className = 'series-title';
    p.textContent = 'More on this subject';
    box.appendChild(p);
  }
  box.appendChild(list);
  if (main) {
    content.appendChild(box);
    return;
  }
  /* A long list closes on a phone, where it would push the page off the first
     screen; it is open from the width at which its lines run side by side. */
  if (fam.kids.length > 6) {
    const fold = document.createElement('details');
    fold.className = 'series-box';
    fold.open = window.matchMedia('(min-width: 701px)').matches;
    const summary = document.createElement('summary');
    summary.textContent = 'More pages on this subject: ' + fam.parent.text;
    box.classList.remove('series-box');
    fold.append(summary, box);
    box = fold;
  }
  header.after(box);
}

/* ---------- Breadcrumb ----------
 * Every docs page's header carries a hand-written `.breadcrumb`, the no-JS
 * fallback. Written by hand, the trails drifted: some linked their section and
 * some did not, and the leaf text was whatever the page's first draft called
 * itself. Rebuilt here from NAV, every trail reads the same way - Home, the
 * zone, the section (linked to its index page when it has one), any index page the page
 * sits under (a write-up series, an indented companion's parent), then the
 * page's own sidebar label. */
function syncBreadcrumb(active, depth) {
  const crumb = document.querySelector('.page-header .breadcrumb');
  if (!crumb) return;
  const section = readingSections().find(s => s.items.some(i => i.key === active));
  if (!section) return;
  const pages = section.items.filter(i => i.key);
  const byKey = new Map(pages.map(i => [i.key, i]));
  const sectionIndex = pages.find(i => /^[^/]+\/index$/.test(i.key));
  /* The trail follows the sidebar, not the path: zone, section, page. One
     directory can serve two zones (tooling/ holds how-to pages and
     instruments), so a trail built from the path would lead a reader out of
     the zone they are in. A zone's first section is its landing page's own
     and adds no crumb. */
  const zone = READING_ZONES[zoneForKey(active)];
  const trail = [{ text: 'Home', href: 'index.html' }];
  if (active !== zone.landing) trail.push({ text: zone.title, href: zone.landing + '.html' });
  const named = section.label !== zone.sections[0];
  if (active === zone.landing) {
    trail.push({ text: zone.title });
  } else if (sectionIndex && sectionIndex.key === active) {
    trail.push({ text: section.title });
  } else {
    if (named) trail.push({ text: section.title, href: sectionIndex && sectionIndex.href });
    /* A nested series index: writeups/glitches/x sits under writeups/glitches/index. */
    const parts = active.split('/');
    for (let n = 2; n < parts.length; n++) {
      const parentKey = parts.slice(0, n).join('/') + '/index';
      const parent = byKey.get(parentKey);
      if (parent && parentKey !== active) trail.push({ text: parent.text, href: parent.href });
    }
    /* An indented companion page: its parent is the nearest unindented row above it. */
    const at = section.items.findIndex(i => i.key === active);
    const self = section.items[at];
    if (self.indent) {
      for (let j = at - 1; j >= 0; j--) {
        const up = section.items[j];
        if (!up.key || up.indent) continue;
        if (!trail.some(t => t.href === up.href)) trail.push({ text: up.text, href: up.href });
        break;
      }
    }
    trail.push({ text: self.text });
  }
  crumb.textContent = '';
  trail.forEach((step, k) => {
    if (k) crumb.appendChild(document.createTextNode(' · '));
    if (step.href) {
      const a = document.createElement('a');
      a.href = resolveHref(step.href, depth);
      a.textContent = step.text;
      crumb.appendChild(a);
    } else {
      crumb.appendChild(document.createTextNode(step.text));
    }
  });
}

/* ---------- Wide tables ----------
 * A bare <table> is `display: table`, and overflow does not create a scroll
 * container on a table box - so a wide reference table pushes the whole page
 * sideways on a phone. `.table-wrap` is the scrolling container the generated
 * pages already use; give every prose table the same one. Runs at layout time,
 * before any page script builds its own tables, so it only ever touches the
 * static markup. */
function wrapWideTables() {
  const content = document.querySelector('.content');
  if (!content) return;
  content.querySelectorAll('table').forEach(table => {
    const parent = table.parentElement;
    if (!parent || parent.classList.contains('table-wrap')) return;
    const wrap = document.createElement('div');
    wrap.className = 'table-wrap';
    parent.insertBefore(wrap, table);
    wrap.appendChild(table);
  });
}

/* ---------- Table column kinds ----------
 * Auto table layout shrinks every column toward its longest word before the
 * wrapper starts to scroll, so on a phone a table with one unbreakable column
 * (an offset, an address) left its prose column a word wide. CSS cannot tell a
 * column of sentences from a column of numbers; the text can. Each body cell
 * is classed by the longest cell of its column:
 *   .tc-prose  sentences (60+ characters)   - keeps a readable minimum width
 *   .tc-text   a phrase  (24..59)           - keeps a short minimum width
 *   .tc-long   on a FIRST column whose cells run past an offset or a name
 *              (28+): `table.layout` stops holding it on one line
 * and a two-column table whose first column is a command line (a lone
 * `<code>` of 24+ characters) is classed `.cmd`, which stacks its rows on a
 * phone; `data-no-stack` on the table opts it out.
 * The widths live in styles.css ("Phone tables"). A table that cannot give
 * its columns those widths scrolls inside its `.table-wrap`. Docs zone only,
 * static markup only, and never the register cards (`.reg-table`).
 *
 * A table of up to ten columns with one of phrases or sentences is marked
 * `data-may-stack`; fitTables() gives it `.stack` when it does not fit a
 * phone. A byte layout gets `.stack.fields`: offset, size and type on one
 * line, the meaning under it. Tables of numbers and `data-no-stack` tables
 * keep scrolling, with their first column held in place (doc-figures.js). */
const TC_PROSE = 60, TC_TEXT = 24, TC_LONG_FIRST = 28, TC_CMD = 24;
function classifyTableColumns() {
  document.querySelectorAll('.zone-docs .content .table-wrap > table:not(.reg-table)').forEach(table => {
    const longest = [];
    const cellsByCol = [];
    const rows = [];
    if (table.tHead) rows.push(...table.tHead.rows);
    for (const body of table.tBodies) rows.push(...body.rows);
    rows.forEach(row => {
      let col = 0;
      for (const cell of row.cells) {
        const span = cell.colSpan || 1;
        if (span === 1) {
          (cellsByCol[col] = cellsByCol[col] || []).push(cell);
          if (cell.tagName === 'TD') {
            const n = (cell.textContent || '').replace(/\s+/g, ' ').trim().length;
            if (n > (longest[col] || 0)) longest[col] = n;
          }
        }
        col += span;
      }
    });
    cellsByCol.forEach((cells, col) => {
      const n = longest[col] || 0;
      const kind = n >= TC_PROSE ? 'tc-prose' : (n >= TC_TEXT ? 'tc-text' : null);
      cells.forEach(cell => {
        if (kind) cell.classList.add(kind);
        if (col === 0 && n >= TC_LONG_FIRST) cell.classList.add('tc-long');
      });
    });
    /* A command table: two columns, the first holding a command line that the
       stylesheet keeps on one line (`td:first-child > code:only-child`). At
       TC_CMD characters that line is wider than half a phone, so the table
       takes `.cmd` and its rows stack there (see `table.cmd`). */
    if (cellsByCol.length === 2 && !table.hasAttribute('data-no-stack') && !table.classList.contains('keys') && !table.classList.contains('stack')) {
      const cmd = (cellsByCol[0] || []).some(cell => {
        if (cell.tagName !== 'TD' || cell.children.length !== 1 || cell.firstElementChild.tagName !== 'CODE') return false;
        const text = (cell.textContent || '').trim();
        return text === cell.firstElementChild.textContent.trim() && text.length >= TC_CMD;
      });
      if (cmd) table.classList.add('cmd');
    }
    const free = !table.matches('.keys, .cmd, .stack, .dg-has-alt, [data-no-stack]') && !table.querySelector('[rowspan]');
    if (free && table.matches('.layout, .byte-layout')) {
      const n = cellsByCol.length;
      if (n >= 2 && n <= 7) table.dataset.mayStack = n <= 4 && longest[n - 1] >= TC_TEXT ? 'fields' : '';
    } else if (free && cellsByCol.length >= 2 && cellsByCol.length <= 10 && longest.some(n => n >= TC_TEXT)) table.dataset.mayStack = '';
    /* `table.stack`: each body cell past the first is labelled with its
       column's header, which the phone layout prints above it. A two-column
       table needs none: the second cell reads as the first one's text. */
    if (table.matches('.stack, [data-may-stack]') && cellsByCol.length > 2 && table.tHead && table.tHead.rows.length) {
      const heads = [...table.tHead.rows[0].cells].map(th => (th.textContent || '').replace(/\s+/g, ' ').trim());
      for (const body of table.tBodies) {
        for (const row of body.rows) {
          [...row.cells].forEach((cell, col) => {
            if (col > 0 && !cell.hasAttribute('data-label') && heads[col]) {
              cell.setAttribute('data-label', heads[col]);
              if (cell.textContent.trim().length <= 20) cell.classList.add('tc-brief');
            }
          });
        }
      }
    }
  });
}

/* ---------- Sticky table headers ----------
 * A header can stick to the page only if no ancestor of the table is a scroll
 * container - and `.table-wrap` is one, by design. So a wrapper is told when
 * its table FITS (`.fits` drops the scroller and turns on the sticky header)
 * and keeps the horizontal scroller only when the table is really too wide.
 * Before that a phone gets the stacked form where the table allows it, and any
 * width gets `.squeeze`: closer cells, and long code that may break.
 * Docs zone only: the interactive pages build and size their own tables.
 * Measured against the wrapper's own box, so it stays right across the
 * breakpoints; re-run on resize, once fonts have settled, and whenever a
 * table changes size (a ResizeObserver in injectLayout). */
function fitTables() {
  const wraps = document.querySelectorAll('.zone-docs .content .table-wrap');
  const phone = window.matchMedia('(max-width: 560px)').matches;
  wraps.forEach(wrap => {
    const table = wrap.querySelector(':scope > table');
    if (!table) return;
    if (phone && 'mayStack' in table.dataset && wrap.clientWidth > 0 && table.scrollWidth > wrap.clientWidth + 1) {
      table.classList.add('stack');
      if (table.dataset.mayStack) table.classList.add(table.dataset.mayStack);
    }
    /* A long path or signature may break in the middle before the table scrolls. */
    if (wrap.clientWidth > 0 && table.scrollWidth > wrap.clientWidth + 1 && !table.classList.contains('squeeze')) {
      table.querySelectorAll('td code').forEach(c => { if (c.textContent.length > 18) c.classList.add('may-break'); });
      table.querySelectorAll('td').forEach(c => { if (c.textContent.trim().length > 18) c.classList.add('may-wrap'); });
      table.classList.add('squeeze');
    }
    wrap.classList.toggle('fits', table.scrollWidth <= wrap.clientWidth + 1);
  });
}

/* ---------- Theme toggle ----------
 * The page template's head script has already applied a stored choice before
 * first paint; this only wires the button. Dark is the default. */
function buildThemeToggle() {
  const btn = document.createElement('button');
  btn.type = 'button';
  btn.className = 'tb-theme';
  const sun = '<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M18.4 5.6 17 7M7 17l-1.4 1.4"/>';
  const moon = '<path d="M20 14.5A8 8 0 0 1 9.5 4a7 7 0 1 0 10.5 10.5z"/>';
  function current() {
    return document.documentElement.getAttribute('data-theme') === 'light' ? 'light' : 'dark';
  }
  function render() {
    const light = current() === 'light';
    btn.innerHTML = railSvg(light ? moon : sun);
    btn.setAttribute('aria-label', light ? 'Switch to dark theme' : 'Switch to light theme');
    btn.title = light ? 'Dark theme' : 'Light theme';
  }
  btn.addEventListener('click', () => {
    const next = current() === 'light' ? 'dark' : 'light';
    if (next === 'light') document.documentElement.setAttribute('data-theme', 'light');
    else document.documentElement.removeAttribute('data-theme');
    try { localStorage.setItem('site-theme', next); } catch (e) {}
    render();
  });
  render();
  return btn;
}

/* ---------- Heading ID assignment (before anchors / TOC) ---------- */
/* A heading's own words: a tooltip inside it (`.info-tip` and its pop-up, on the
   patcher's option headings) is not part of the name, or the slug and the TOC
   entry carry the whole tooltip. */
function headingText(h) {
  if (!h.querySelector('.info-tip, .tip-pop')) return (h.textContent || '').trim();
  const c = h.cloneNode(true);
  c.querySelectorAll('.info-tip, .tip-pop').forEach((e) => e.remove());
  return (c.textContent || '').trim();
}

function assignHeadingIds() {
  const content = document.querySelector('.content');
  if (!content) return;
  content.querySelectorAll('section.doc-section h2, section.doc-section h3, section.doc-section h4').forEach(h => {
    if (h.id) return;
    const sec = h.closest('section.doc-section');
    if (h.tagName === 'H2' && sec && sec.id) {
      h.id = sec.id;
    } else {
      h.id = slugify(headingText(h)) || ('h-' + Math.random().toString(36).slice(2, 8));
    }
  });
}

/* ---------- TOC rail ---------- */
function buildTocRail() {
  const content = document.querySelector('.content');
  if (!content) return null;

  /* Only consider h2 and h3 inside doc-section (not the page-header h1). An h4
     is a sub-topic of an h3: it gets an id and a § anchor, and search indexes
     it when the fragment gives it an id (site/_gen.py), but a third level in
     the rail turns a long page's outline into a second scroll. */
  const headings = content.querySelectorAll('section.doc-section h2, section.doc-section h3');
  if (headings.length < 2) return null;

  const rail = document.createElement('aside');
  rail.className = 'toc-rail';
  rail.setAttribute('aria-label', 'On this page');

  const title = document.createElement('div');
  title.className = 'toc-title';
  title.textContent = 'On this page';
  rail.appendChild(title);
  rail.appendChild(tocList(headings));
  return rail;
}

/* The same list as a closed box under the page header. The stylesheet shows
   it wherever the rail is hidden, so a phone or a 1280px laptop still has the
   page's outline. */
function buildTocInline() {
  const content = document.querySelector('.content');
  if (!content) return;
  const header = content.querySelector('.page-header + .series-box') || content.querySelector('.page-header');
  if (!header) return;
  const headings = content.querySelectorAll('section.doc-section h2, section.doc-section h3');
  if (headings.length < 4) return;
  const box = document.createElement('details');
  box.className = 'toc-inline';
  const sum = document.createElement('summary');
  sum.textContent = 'On this page';
  box.appendChild(sum);
  box.appendChild(tocList(headings));
  /* Following a link closes the box, or the target lands under a long list. */
  box.addEventListener('click', e => { if (e.target.closest('a')) box.open = false; });
  header.after(box);
}

function tocList(headings) {
  const list = document.createElement('ul');
  list.className = 'toc-list';

  headings.forEach(h => {
    const li = document.createElement('li');
    const a = document.createElement('a');
    a.href = '#' + h.id;
    a.textContent = headingText(h);
    a.dataset.target = h.id;
    if (h.tagName === 'H3') a.classList.add('h3');
    li.appendChild(a);
    list.appendChild(li);
  });
  return list;
}

/* ---------- Heading anchor links (clickable § on h2/h3/h4) ---------- */
/* Call AFTER assignHeadingIds() and AFTER buildTocRail() so the § isn't
   captured into TOC link text. */
function injectHeadingAnchors() {
  const content = document.querySelector('.content');
  if (!content) return;
  content.querySelectorAll('section.doc-section h2, section.doc-section h3, section.doc-section h4').forEach(h => {
    if (h.querySelector('.h-anchor') || !h.id) return;
    const a = document.createElement('a');
    a.className = 'h-anchor';
    a.href = '#' + h.id;
    a.setAttribute('aria-label', 'Anchor link');
    a.textContent = '§';
    h.appendChild(a);
  });
}

/* ---------- Prev/next footer ---------- */
function buildPageNav(active, depth) {
  const { prev, next } = findSiblings(active);
  if (!prev && !next) return null;

  const nav = document.createElement('nav');
  nav.className = 'page-nav';
  nav.setAttribute('aria-label', 'Previous and next page');

  if (prev) {
    const a = document.createElement('a');
    a.href = resolveHref(prev.href, depth);
    a.className = 'pn-prev';
    a.innerHTML =
      '<div class="pn-label">Previous</div>' +
      '<div class="pn-title">' + prev.text + '</div>';
    nav.appendChild(a);
  }
  if (next) {
    const a = document.createElement('a');
    a.href = resolveHref(next.href, depth);
    a.className = 'pn-next';
    a.innerHTML =
      '<div class="pn-label">Next</div>' +
      '<div class="pn-title">' + next.text + '</div>';
    nav.appendChild(a);
  }
  return nav;
}

/* ---------- Mobile toggle button ----------
 * Lives inside the top bar rather than floating over the page, so the content
 * column needs no reserved strip and the button can never sit on top of a
 * paragraph. */
function buildMobileToggle() {
  const toggle = document.createElement('button');
  toggle.type = 'button';
  toggle.className = 'sidebar-toggle';
  toggle.setAttribute('aria-label', 'Toggle navigation');
  toggle.setAttribute('aria-expanded', 'false');
  toggle.setAttribute('aria-controls', 'sidebar');
  toggle.innerHTML = '&#9776;';
  return toggle;
}

/* ---------- Top bar ---------- */
function railSvg(paths) {
  return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" ' +
         'stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + paths + '</svg>';
}

function buildTopbar(active, zone, depth) {
  const bar = document.createElement('header');
  bar.className = 'topbar';
  bar.innerHTML =
    '<a class="tb-brand" href="' + resolveHref('index.html', depth) + '">' +
      '<span class="tb-mark">LR</span>' +
      '<span class="tb-name">Legend of Legaia <em>RE</em></span>' +
    '</a>' +
    '<nav class="tb-zones" aria-label="Site zones">' +
      '<a class="tb-zone' + (zone === 'explore' ? ' active' : '') + '" href="' + resolveHref('index.html', depth) + '">Explore</a>' +
      '<a class="tb-zone' + (zone === 'guides' ? ' active' : '') + '" href="' + resolveHref('guides/index.html', depth) + '">Guides</a>' +
      '<a class="tb-zone' + (zone === 'docs' ? ' active' : '') + '" href="' + resolveHref('architecture.html', depth) + '">Technical docs</a>' +
    '</nav>' +
    '<div class="tb-spacer"></div>' +
    '<button type="button" class="tb-search" id="open-search" aria-label="Open search">' +
      railSvg('<circle cx="11" cy="11" r="6.5"/><path d="m20 20-4.2-4.2"/>') + '<span class="label">Search</span><span class="kbd">/</span>' +
    '</button>' +
    '<button type="button" class="disc-chip" id="disc-chip" title="The disc is read locally and cached in this browser - nothing is uploaded.">' +
      '<span class="dot"></span><span class="txt">Checking disc…</span>' +
    '</button>' +
    '<a class="tb-gh" href="https://github.com/AndrewAltimit/legend-of-legaia-re" target="_blank" rel="noopener" aria-label="GitHub">' +
      railSvg('<path d="M12 3a9 9 0 0 0-2.85 17.55c.45.08.62-.2.62-.44v-1.7c-2.5.55-3.03-1.06-3.03-1.06-.41-1.04-1-1.32-1-1.32-.82-.56.06-.55.06-.55.9.06 1.38.93 1.38.93.8 1.38 2.11.98 2.63.75.08-.58.31-.98.57-1.2-2-.23-4.1-1-4.1-4.45 0-.98.35-1.78.93-2.41-.1-.23-.4-1.15.08-2.4 0 0 .76-.24 2.48.92a8.6 8.6 0 0 1 4.51 0c1.72-1.16 2.47-.92 2.47-.92.49 1.25.19 2.17.1 2.4.58.63.92 1.43.92 2.41 0 3.47-2.1 4.22-4.11 4.44.32.28.61.83.61 1.67v2.47c0 .24.16.53.62.44A9 9 0 0 0 12 3z"/>') +
    '</a>';
  return bar;
}

/* ---------- Disc chip: global cached-disc state, insertable from any page ----------
 * The chip peeks at the shared IndexedDB cache (via RomCache when the page
 * loads it, else a self-contained read of the same store) and doubles as a
 * global "insert disc" control: clicking it picks a .bin and stores it, so
 * every disc-driven page auto-loads from then on. */
function peekDiscMeta() {
  if (window.RomCache && window.RomCache.meta) return window.RomCache.meta();
  return new Promise(function (resolve) {
    if (typeof indexedDB === 'undefined') return resolve(null);
    let req;
    try { req = indexedDB.open('legaia-rom-cache', 1); } catch (e) { return resolve(null); }
    req.onupgradeneeded = function () {
      const db = req.result;
      if (!db.objectStoreNames.contains('disc')) db.createObjectStore('disc');
    };
    req.onerror = function () { resolve(null); };
    req.onsuccess = function () {
      const db = req.result;
      try {
        const get = db.transaction('disc', 'readonly').objectStore('disc').get('current');
        get.onsuccess = function () {
          const rec = get.result;
          db.close();
          resolve(rec ? { name: rec.name, size: rec.size } : null);
        };
        get.onerror = function () { db.close(); resolve(null); };
      } catch (e) { db.close(); resolve(null); }
    };
  });
}

/* What is wrong with a picked file, '' when it looks like the game's disc
 * (js/rom-cache.js `problem`; a page without that script asks the same). */
function discProblem(file) {
  if (window.RomCache && window.RomCache.problem) return window.RomCache.problem(file);
  if (!window.LegaiaWasm) return Promise.resolve('');
  return window.LegaiaWasm.load().then(function (mod) {
    return file.slice(0, mod.disc_problem_head_len()).arrayBuffer().then(function (head) {
      return mod.disc_image_problem(file.name || '', new Uint8Array(head), file.size);
    });
  }).catch(function () { return ''; });
}

function storeDisc(file) {
  if (window.RomCache && window.RomCache.put) return window.RomCache.put(file);
  return new Promise(function (resolve, reject) {
    let req;
    try { req = indexedDB.open('legaia-rom-cache', 1); } catch (e) { return reject(e); }
    req.onupgradeneeded = function () {
      const db = req.result;
      if (!db.objectStoreNames.contains('disc')) db.createObjectStore('disc');
    };
    req.onerror = function () { reject(req.error); };
    req.onsuccess = function () {
      const db = req.result;
      const t = db.transaction('disc', 'readwrite');
      t.objectStore('disc').put({
        name: file.name || 'disc.bin', size: file.size,
        type: file.type || '', savedAt: Date.now(), blob: file,
      }, 'current');
      t.oncomplete = function () { db.close(); resolve(); };
      t.onerror = function () { db.close(); reject(t.error); };
    };
  });
}

function wireDiscChip() {
  const chip = document.getElementById('disc-chip');
  if (!chip) return;
  const dot = chip.querySelector('.dot');
  const txt = chip.querySelector('.txt');

  function render(meta) {
    if (meta && meta.name) {
      chip.classList.add('loaded');
      chip.classList.remove('empty');
      txt.textContent = meta.name;
      chip.title = meta.name + ' is cached in this browser and used on every page. Click to change the disc. Nothing is uploaded.';
      /* The label text is hidden on a small phone, leaving only the status
         dot - so the accessible name has to be stated, not inferred. */
      chip.setAttribute('aria-label', 'Disc loaded: ' + meta.name + '. Click to change the disc.');
    } else {
      chip.classList.add('empty');
      chip.classList.remove('loaded');
      txt.textContent = 'Insert disc image (.bin)';
      chip.title = 'Pick your Legend of Legaia .bin once. This browser keeps it and every page uses it. Nothing is uploaded.';
      chip.setAttribute('aria-label', 'No disc loaded. Click to insert a disc image (.bin).');
    }
    /* The home page's prominent disc slot mirrors the same state. */
    const slot = document.getElementById('disc-slot');
    if (slot) {
      slot.classList.toggle('loaded', !!(meta && meta.name));
      const line = slot.querySelector('.slot-line');
      const browse = slot.querySelector('.browse');
      if (meta && meta.name) {
        if (line) line.innerHTML = '<b>' + window.escapeHtml(meta.name) + '</b> is in the drive.' +
          '<span class="sub">It is kept in this browser and every page below uses it. Nothing is uploaded.</span>';
        if (browse) browse.textContent = 'Swap disc';
        /* Identity card (js/disc-info.js, home page only): what the cached
           image actually is - serial, region, build, PROT layout. */
        if (window.DiscInfo) window.DiscInfo.intoCached(slot);
      }
    }
  }

  /* A page's own disc input caches through RomCache, after this first read:
     follow its put / clear (js/rom-cache.js) so the chip never contradicts
     the page. A first read that settles after such an event is stale. */
  let followed = false;
  window.addEventListener('legaia-disc-cache', function (e) { followed = true; render(e.detail); });
  peekDiscMeta()
    .then(function (meta) { if (!followed) render(meta); })
    .catch(function () { if (!followed) render(null); });

  const input = document.createElement('input');
  input.type = 'file';
  input.accept = '.bin,.img,.iso,.dat';
  input.style.display = 'none';
  document.body.appendChild(input);
  chip.addEventListener('click', function () { input.click(); });
  const slotBrowse = document.querySelector('#disc-slot .browse');
  if (slotBrowse) slotBrowse.addEventListener('click', function () { input.click(); });
  input.addEventListener('change', function () {
    const f = input.files && input.files[0];
    if (!f) return;
    const before = txt.textContent;
    txt.textContent = 'Checking…';
    discProblem(f).then(function (why) {
      if (why) {
        /* The disc that was in stays in. */
        txt.textContent = before;
        input.value = '';
        window.alert((f.name || 'That file') + " can't be used. " + why);
        return undefined;
      }
      txt.textContent = 'Caching…';
      return storeDisc(f).then(function () {
        /* Reload so the page's own RomCache.attach auto-load path picks it up. */
        window.location.reload();
      });
    }).catch(function (e) {
      console.warn('disc chip: cache failed -', e);
      render(null);
    });
  });
}

/* ---------- Icon rail ---------- */
function buildRail(active, zone, depth) {
  const rail = document.createElement('nav');
  rail.className = 'rail';
  rail.setAttribute('aria-label', 'Site areas');
  for (const item of RAIL) {
    const a = document.createElement('a');
    a.className = 'rail-item';
    a.href = resolveHref(item.href, depth);
    if (item.match(active, zone)) a.classList.add('active');
    a.innerHTML = railSvg(item.icon) + '<span>' + item.label + '</span>';
    rail.appendChild(a);
  }
  return rail;
}

/* The same destinations as the rail, rendered as a strip at the top of the
   drawer. Built on every page; CSS shows it only where the rail is hidden. */
function buildZoneShortcuts(active, zone, depth) {
  const nav = document.createElement('nav');
  nav.className = 'sidebar-zones';
  nav.setAttribute('aria-label', 'Site areas');
  for (const item of RAIL) {
    const a = document.createElement('a');
    a.className = 'sidebar-zone';
    a.href = resolveHref(item.href, depth);
    if (item.match(active, zone)) a.classList.add('active');
    a.innerHTML = railSvg(item.icon) + '<span>' + item.label + '</span>';
    nav.appendChild(a);
  }
  return nav;
}

/* ---------- Search overlay ---------- */
function buildSearchOverlay(depth) {
  const overlay = document.createElement('div');
  overlay.className = 'search-overlay';
  overlay.id = 'search-overlay';
  overlay.innerHTML = `
    <div class="search-box" role="dialog" aria-label="Search">
      <div class="search-input-wrap">
        <span class="icon">⌕</span>
        <input type="text" class="search-input" id="search-input" placeholder="Search pages, sections, formats, functions..." aria-label="Search query">
        <button type="button" class="search-close" aria-label="Close">esc</button>
      </div>
      <ul class="search-results" id="search-results" role="listbox"></ul>
      <div class="search-foot">
        <span><kbd>↑</kbd><kbd>↓</kbd> navigate</span>
        <span><kbd>↵</kbd> open</span>
        <span><kbd>esc</kbd> close</span>
      </div>
    </div>
  `;
  overlay.dataset.depth = String(depth);
  return overlay;
}

/* ---------- Sidebar scroll persistence ---------- */
/* The site is multi-page: every nav click loads a fresh document and rebuilds
   the sidebar, which would otherwise snap back to the top. We stash the
   sidebar's scrollTop in sessionStorage (per-tab, cleared on tab close) and
   restore it before the first paint so the nav stays where the reader left it
   while only the middle/right panels change. */
const SIDEBAR_SCROLL_KEY = 'sidebar-scroll';

/* The element that scrolls the page list: the drawer's list on a phone, the
   sidebar itself where the list is `display: contents`. */
function sidebarScroller(sidebar) {
  const list = sidebar.querySelector('.sidebar-list');
  if (list && /auto|scroll/.test(getComputedStyle(list).overflowY)) return list;
  return sidebar;
}

function restoreSidebarScroll(sidebar) {
  try {
    const saved = parseInt(sessionStorage.getItem(SIDEBAR_SCROLL_KEY) || '', 10);
    if (!isNaN(saved)) sidebarScroller(sidebar).scrollTop = saved;
  } catch (e) {}

  /* Both candidates listen: the viewport can cross the drawer breakpoint
     (a phone rotating) after the page loads. */
  let raf = 0;
  const save = (ev) => {
    if (raf) return;
    const el = ev.currentTarget;
    raf = requestAnimationFrame(() => {
      raf = 0;
      try {
        sessionStorage.setItem(SIDEBAR_SCROLL_KEY, String(el.scrollTop));
      } catch (e) {}
    });
  };
  sidebar.addEventListener('scroll', save, { passive: true });
  const list = sidebar.querySelector('.sidebar-list');
  if (list) list.addEventListener('scroll', save, { passive: true });
}

/* The current page's row, scrolled into the sidebar's view when the restored
   position (or the top, on a first visit) leaves it off screen. On a phone the
   drawer opens with the two always-expanded sections first, so without this
   the reader's own page sat below the fold of the drawer that is meant to show
   where they are. */
function revealActiveRow(sidebar) {
  /* Scoped to the page list: the zone strip above it marks its own entry
     active too, and that one is always at the top. */
  const row = sidebar.querySelector('.sidebar-nav a.active');
  if (!row) return;
  const scroller = sidebarScroller(sidebar);
  const box = scroller.getBoundingClientRect();
  const r = row.getBoundingClientRect();
  /* Where the sidebar itself scrolls (desktop), the zone strip has no
     height; in the phone drawer the strip sits outside the scroller. */
  if (r.top < box.top || r.bottom > box.bottom) {
    scroller.scrollTop += (r.top - box.top) - box.height / 3;
  }
}

/* ---------- Shell probe ---------- */
/* What a phone actually does with the fixed chrome, read off the phone itself:
   a browser with a collapsing address bar has a visual viewport, a `vh` and a
   fixed containing block that no desktop emulation reproduces, and a tab kept
   open across a deploy can still be running the previous shell. Adding
   `?shell-probe` to any page URL pins a readout of the build, the viewports
   and the chrome's rectangles to the bottom of the screen; it follows the tab
   from page to page until `?shell-probe=off`. Nothing here runs without it. */
const SHELL_PROBE_KEY = 'shell-probe';

function shellProbeWanted() {
  try {
    const q = new URLSearchParams(location.search);
    if (q.has(SHELL_PROBE_KEY)) {
      if (q.get(SHELL_PROBE_KEY) === 'off') sessionStorage.removeItem(SHELL_PROBE_KEY);
      else sessionStorage.setItem(SHELL_PROBE_KEY, '1');
    }
    return sessionStorage.getItem(SHELL_PROBE_KEY) === '1';
  } catch (e) {
    return /[?&]shell-probe(?!=off)/.test(location.search);
  }
}

/* The readout as text: one line per fact, short enough for a phone. */
function shellProbeReport() {
  const n = (v) => Math.round(v * 10) / 10;
  const rect = (el) => {
    if (!el) return 'none';
    const r = el.getBoundingClientRect();
    return n(r.left) + ',' + n(r.top) + ' ' + n(r.width) + 'x' + n(r.height);
  };
  const ver = (sel, attr) => {
    const el = document.querySelector(sel);
    const m = el && /[?&]v=([0-9a-f]+)/.exec(el.getAttribute(attr) || '');
    return m ? m[1] : '?';
  };
  /* A viewport unit resolved to pixels, through a box of that height. */
  const unit = (u) => {
    const d = document.createElement('div');
    d.style.cssText = 'position:fixed;left:-9px;top:0;width:1px;visibility:hidden;height:100' + u;
    document.body.appendChild(d);
    const h = d.getBoundingClientRect().height;
    d.remove();
    return n(h);
  };
  const sb = document.getElementById('sidebar');
  const bar = document.querySelector('.topbar');
  const strip = sb && sb.querySelector('.sidebar-zones');
  const zone = sb && sb.querySelector('.sidebar-zone');
  const list = sb && sb.querySelector('.sidebar-list');
  const vv = window.visualViewport;
  const lines = [
    'build css ' + ver('link[href*="styles.css"]', 'href') + ' js ' + ver('script[src*="layout.js"]', 'src'),
    'inner ' + innerWidth + 'x' + innerHeight + ' client ' + document.documentElement.clientWidth + 'x' + document.documentElement.clientHeight +
      ' screen ' + screen.width + 'x' + screen.height + ' dpr ' + n(devicePixelRatio),
    'visual ' + (vv ? n(vv.offsetLeft) + ',' + n(vv.offsetTop) + ' ' + n(vv.width) + 'x' + n(vv.height) + ' scale ' + n(vv.scale) : 'none'),
    'vh ' + unit('vh') + ' svh ' + unit('svh') + ' lvh ' + unit('lvh') + ' dvh ' + unit('dvh'),
    'page scroll ' + n(scrollX) + ',' + n(scrollY) + ' doc ' + document.documentElement.scrollWidth + 'x' + document.documentElement.scrollHeight +
      ' body overflow ' + getComputedStyle(document.body).overflowY,
    'bar ' + rect(bar),
  ];
  if (sb) {
    const cs = getComputedStyle(sb);
    lines.push('drawer ' + rect(sb) + ' ' + cs.position + (sb.classList.contains('open') ? ' open' : ' closed') +
      ' scroll ' + n(sb.scrollTop) + '/' + sb.scrollHeight + '/' + sb.clientHeight);
    lines.push('strip ' + rect(strip) + ' list ' + rect(list) + ' scroll ' + (list ? n(list.scrollTop) + '/' + list.scrollHeight + '/' + list.clientHeight : '-'));
    if (zone) {
      const r = zone.getBoundingClientRect();
      const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
      lines.push('first tab ' + rect(zone) + ' hit ' + (hit ? (zone.contains(hit) ? 'itself' : hit.tagName.toLowerCase() + '.' + String(hit.className).split(' ')[0]) : 'nothing'));
    }
    /* An ancestor with any of these is the drawer's fixed containing block,
       and the drawer then scrolls with the page. */
    for (let a = sb.parentElement; a; a = a.parentElement) {
      const as = getComputedStyle(a);
      const why = ['transform', 'filter', 'backdropFilter', 'perspective', 'contain', 'willChange', 'containerType']
        .filter((k) => as[k] && !/^(none|auto|normal)$/.test(as[k])).map((k) => k + ':' + as[k]);
      if (why.length) lines.push('holds fixed: ' + a.tagName.toLowerCase() + ' ' + why.join(' '));
    }
  }
  lines.push(navigator.userAgent);
  return lines.join('\n');
}

function wireShellProbe() {
  if (!shellProbeWanted()) return;
  const box = document.createElement('div');
  box.id = 'shell-probe';
  box.style.cssText = 'position:fixed;left:0;right:0;bottom:0;z-index:2000;max-height:45%;overflow:auto;' +
    'padding:4px 6px;background:rgba(0,0,0,.86);color:#9f9;font:10px/1.3 monospace;white-space:pre-wrap;overflow-wrap:anywhere';
  const copy = document.createElement('button');
  copy.type = 'button';
  copy.textContent = 'copy';
  copy.style.cssText = 'float:right;font:inherit;color:#000;background:#9f9;border:0;border-radius:3px;padding:3px 8px';
  const text = document.createElement('span');
  copy.addEventListener('click', () => {
    if (navigator.clipboard) navigator.clipboard.writeText(text.textContent).catch(() => {});
  });
  box.appendChild(copy);
  box.appendChild(text);
  document.body.appendChild(box);
  const draw = () => { text.textContent = shellProbeReport(); };
  for (const ev of ['scroll', 'resize', 'click', 'touchend', 'orientationchange']) {
    window.addEventListener(ev, () => requestAnimationFrame(draw), { passive: true, capture: true });
  }
  if (window.visualViewport) {
    window.visualViewport.addEventListener('resize', draw);
    window.visualViewport.addEventListener('scroll', draw);
  }
  setInterval(draw, 500);
  draw();
}

/* ---------- Main ---------- */
function injectLayout(opts) {
  const { active } = opts || {};
  /* The play page framed by another page shows its picture alone. */
  if (document.documentElement.classList.contains('play-framed')) return;
  const depth = depthFromKey(active);
  const zone = zoneForKey(active);

  /* Guides and technical docs share one page layout; `zone-docs` names it. */
  document.body.classList.add(zone === 'explore' ? 'zone-explore' : 'zone-docs');
  if (active === 'home') document.body.classList.add('page-home');

  /* Shell chrome on every page */
  const topbar = buildTopbar(active, zone, depth);
  const rail = buildRail(active, zone, depth);
  const overlay = buildSearchOverlay(depth);
  document.body.insertBefore(rail, document.body.firstChild);
  document.body.insertBefore(topbar, document.body.firstChild);
  document.body.appendChild(overlay);

  const app = document.querySelector('.app');

  /* Both zones get a left sidebar: the docs tree, or the grouped explore
     page list - so every page is reachable from the left nav. */
  const sidebar = buildSidebar(active, depth, zone);
  const toggle = buildMobileToggle();
  const scrim = document.createElement('div');
  scrim.className = 'sidebar-overlay';
  scrim.id = 'sidebar-scrim';

  function setDrawer(open) {
    sidebar.classList.toggle('open', open);
    toggle.setAttribute('aria-expanded', String(open));
    scrim.classList.toggle('show', open);
    /* Lock the page behind the drawer so a swipe scrolls the nav, not the
       article underneath it. */
    document.body.classList.toggle('nav-open', open);
    if (open) revealActiveRow(sidebar);
  }

  toggle.addEventListener('click', () => setDrawer(!sidebar.classList.contains('open')));
  scrim.addEventListener('click', () => setDrawer(false));
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && sidebar.classList.contains('open')) setDrawer(false);
  });
  /* Growing past the drawer breakpoint brings the rail back; drop the lock so
     the page is not left unscrollable. The breakpoint is read off the toggle's
     own computed style rather than restated here - one width literal, and it
     lives in the stylesheet. */
  window.addEventListener('resize', () => {
    if (!sidebar.classList.contains('open')) return;
    if (getComputedStyle(toggle).display === 'none') setDrawer(false);
  });

  if (app) app.insertBefore(sidebar, app.firstChild);
  else document.body.insertBefore(sidebar, document.body.firstChild);
  topbar.insertBefore(toggle, topbar.firstChild);
  topbar.insertBefore(buildThemeToggle(), topbar.querySelector('.tb-gh'));
  document.body.appendChild(scrim);
  restoreSidebarScroll(sidebar);
  revealActiveRow(sidebar);

  if (zone !== 'explore') {
    syncBreadcrumb(active, depth);
    buildSeriesBox(active, depth);
  }
  wrapWideTables();
  classifyTableColumns();

  /* Order matters: assign IDs first → build TOC (clean text) → add § anchors */
  assignHeadingIds();
  if (zone !== 'explore') {
    const toc = buildTocRail();
    if (toc && app) app.appendChild(toc);
    else if (app) app.classList.add('no-toc');
    buildTocInline();
  } else if (app) {
    app.classList.add('no-toc');
  }
  injectHeadingAnchors();

  if (zone !== 'explore') {
    const content = document.querySelector('.content');
    if (content) {
      const pn = buildPageNav(active, depth);
      if (pn) content.appendChild(pn);
    }
  }

  wireDiscChip();
  wireShellProbe();

  fitTables();
  window.addEventListener('resize', fitTables);
  window.addEventListener('load', fitTables);
  if (document.fonts && document.fonts.ready) document.fonts.ready.then(fitTables);
  /* A table a page script fills after load (the scene-name table) fitted while
     it was only a header; it has to be measured again when it grows, or it
     keeps `.fits` and runs past the screen with no scroller. */
  if (window.ResizeObserver) {
    const grown = new ResizeObserver(fitTables);
    document.querySelectorAll('.zone-docs .content .table-wrap > table').forEach(t => grown.observe(t));
  }

  /* Wire search trigger */
  const openSearch = document.getElementById('open-search');
  if (openSearch) openSearch.addEventListener('click', () => window.openSearch && window.openSearch());

  /* Global keyboard shortcut for search */
  document.addEventListener('keydown', (e) => {
    if (e.target && (e.target.tagName === 'INPUT' || e.target.tagName === 'TEXTAREA' || e.target.isContentEditable)) return;
    if (e.key === '/') {
      e.preventDefault();
      window.openSearch && window.openSearch();
    }
  });
}

window.injectLayout = injectLayout;
window.SITE_NAV = NAV;
