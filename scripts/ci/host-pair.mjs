#!/usr/bin/env node
// Host pair: the same scene on the same pad script in the native window and in the
// browser play page, paired by world frame, frame against frame and state against state.
//
//   scripts/ci/host-pair.mjs --site site --engine target/release-test/legaia-engine --out DIR
//       [--scene town_walk,menu,...] [--mode retail,enhanced,night,...] [--every n] [--ticks n]
//       [--gl swiftshader|egl] [--threshold 32] [--keep-all] [--from n] [--page-init js] [--msaa]
//       [--audio]
//
// The native side is `play-window`'s own capture sweep (`--screenshot-every`, `--pad-script`)
// with `LEGAIA_SWEEP_TRACE` writing `engine-session::host_trace` beside each PNG. The page side
// steps the page's frame by hand as frame-hash-web.mjs does, keys the same script through the
// page's own listeners, and at each frame the native run captured composites the GL canvas and
// the overlay canvas and reads the same trace through `debug_host_trace_text`.
//
// The page's GL context is asked for without multisampling unless `--msaa` says otherwise
// (`--no-msaa` is accepted and is the default): on a real GPU a multisampled canvas copied
// after its draws comes back black or stale on a few frames in a few hundred even behind a
// finish and a read, and the copy, not the picture, then scores as a difference. PSX mode
// draws into a single-sample target of its own either way.
//
// `--audio` also compares the two mixes sample by sample: each host gives one tick's worth of
// output (735 stereo frames at 44.1 kHz) after every tick, the window through
// `LEGAIA_CAPTURE_AUDIO_WAV` and the page through its script-processor callback, which the run
// calls by hand. The summary names the first tick that differs and how many do.
//
// Each pair is reduced to 320x240 and scored: the share of pixels off by more than the threshold
// in any channel. A trace difference names its first differing lines. Pairs over `--report` land
// in DIR as `<scene>-<mode>-<tick>-{native,page,diff}.png`. Everything in DIR is Sony-derived:
// scratch only, never committed. See docs/tooling/host-drift.md#the-host-pair-run.

import { spawnSync } from 'child_process';
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { launchChromium, playBundle, serveSite } from './browser-session.mjs';

const argv = process.argv;
const arg = (name, dflt) => {
  const i = argv.indexOf('--' + name);
  return i < 0 ? dflt : (argv[i + 1] && !argv[i + 1].startsWith('--') ? argv[i + 1] : true);
};
const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

const KEY = { Up: 'ArrowUp', Down: 'ArrowDown', Left: 'ArrowLeft', Right: 'ArrowRight', Cross: 'KeyZ', Circle: 'KeyX', Triangle: 'KeyC', Square: 'KeyV', Start: 'Enter', L1: 'KeyQ', R1: 'KeyE', Select: 'ShiftRight' };

/* `Mapping::web_default` (engine-system `input.rs`), the layout the page starts on. */
const PAGE_KEYS = { Up: 'Up', Down: 'Down', Left: 'Left', Right: 'Right', W: 'Up', A: 'Left', S: 'Down', D: 'Right', Z: 'Cross', X: 'Circle', C: 'Triangle', V: 'Square', Q: 'L1', E: 'R1', 1: 'L2', 2: 'R2', Enter: 'Start', Space: 'Start', RShift: 'Select' };

/* The PSX pad word's bits (`PadButton::mask`), for a screen stepped with no key. */
const PAD_BIT = { Select: 0x0001, Start: 0x0008, Up: 0x0010, Right: 0x0020, Down: 0x0040, Left: 0x0080, L2: 0x0100, R2: 0x0200, L1: 0x0400, R1: 0x0800, Triangle: 0x1000, Circle: 0x2000, Cross: 0x4000, Square: 0x8000 };

const walk = [[30, 110, 'Down'], [120, 200, 'Up'], [210, 290, 'Left']];
/* The pause press waits for the scene's arrival to hand the pad back: a Start in the first
 * second of a door entry reaches no accept, and a scene that never opens its menu pairs two
 * hosts walking in place (`reach` below says so). */
const MENU_AT = 90;
/* The pause press, held over a game frame (a scene's `hold`): under `--retail` the field reads
 * the pad once a game frame and a press between two samples is never seen (engine-core
 * `world::pad_latency`). A one-tick tap at tick 90 fell between two on the overworld, the pack
 * map and every card landing, and a hold over ticks 100..104 on the pack map's long frames; ten
 * ticks span one. The presses after it go to the open menu, which takes the pad every tick. */
const PAUSE_PRESS = [MENU_AT, MENU_AT + 9, 'Start'];
/* The first tick a press reaches the open menu. Under `--retail` its fade, load and slide-in run to
 * about tick 205, and a tap before that is dropped: a row count that starts early walks another row
 * on both hosts alike. */
const MENU_READY = MENU_AT + 140;
/* A menu scene's presses, counted from its first one: `0` lands on `MENU_READY`. */
const inMenu = (taps) => taps.map(([n, ...b]) => [MENU_READY + n, ...b]);
const menuTaps = () => {
  const t = [];
  for (let row = 0; row < 7; row++) {
    const at = MENU_READY + row * 120;
    t.push([at, 'Cross'], [at + 60, 'Circle'], [at + 90, 'Down']);
  }
  return t;
};

const arts = (from, to) => {
  const cyc = ['Cross', 'Left', 'Right', 'Up', 'Down', 'Left', 'Cross', 'Cross'];
  const t = [];
  for (let n = from, i = 0; n <= to; n += 12, i++) t.push([n, cyc[i % cyc.length]]);
  return t;
};
const savePause = () => {
  const t = [];
  for (let i = 0; i < 6; i++) t.push([MENU_READY + i * 15, 'Down']); /* Items .. Save, the seventh row */
  /* The row, the card port, then a free block once the card check is over (some 250 ticks). */
  for (const n of [110, 200, 500]) t.push([MENU_READY + n, 'Cross']);
  t.push([MENU_READY + 560, 'Up'], [MENU_READY + 590, 'Cross']); /* the confirm starts on No */
  return t; /* the save closes the menu; `slot_save` resumes a window-written save on both */
};
const every = (from, to, step, b) => { const t = []; for (let n = from; n <= to; n += step) t.push([n, b]); return t; };

/* What a scene is for, as a line of the trace some paired frame must show on both hosts. A scene
 * whose pad no longer reaches its screen still pairs perfectly, so its line says VACUOUS. */
const PAUSE_MENU = { what: 'the pause menu', re: /^\s*menu: \(\s*true,/m };
const OPEN_SHOP = { what: 'an open shop', re: /^\s*shop: \(\s*\w+,\s*true,/m };

/* `hold` [from, to, button], `taps` [tick, button], `env` for the native side with the page's
 * twin in `at` (tick -> a call on the runtime), `args` extra native switches. */
export const SCENES = {
  town_walk: { scene: 'town01', ticks: 300, every: 30, hold: walk },
  map_walk: { scene: 'map01', ticks: 300, every: 30, hold: walk },
  /* A scene with a ground-fog bank (the Ravine), for `--mode fog_bloom`. */
  fog_walk: { scene: 'keikoku', ticks: 85, every: 10, hold: walk }, /* the walk leaves the scene at about tick 90 */
  /* Walk ground whose cells fold over themselves on screen, under `--mode retail --threshold 4`:
   * a fold's second half read off the wrong plane is one 5-bit step off. */
  fold_retock: { scene: 'retock', ticks: 300, every: 30, hold: walk },
  fold_ropeway: { scene: 'ropeway', ticks: 300, every: 30, hold: walk },
  /* Far-bucket ground where a farther cell paints over a nearer one (the emitter's walk order). */
  far_ground: { scene: 'rikuroa', ticks: 300, every: 30, hold: walk },
  /* The PlayStation pixel look switched on the field, and through a fight: the scene's meshes
   * are built for one of the two looks, and a switch in a fight waits for the field. */
  psx_switch: { scene: 'keikoku', ticks: 85, every: 10, hold: walk, psxAt: [[25, true], [45, false], [65, true]] },
  psx_switch_fight: { scene: 'keikoku', ticks: 2700, every: 50, battle: 30, psxAt: [[700, true]], taps: every(300, 2690, 20, 'Cross') },
  /* Torches on posts, MAN props whose light set is read from their clip's first-frame pose. */
  lamp_walk: { scene: 'rugi', ticks: 300, every: 30, hold: walk },
  menu: { scene: 'town01', ticks: 1100, every: 30, hold: [PAUSE_PRESS], taps: menuTaps(), reach: PAUSE_MENU },
  dialog: { scene: 'town01', ticks: 600, every: 30, talk: { tick: 30, slot: 0 }, taps: every(120, 590, 40, 'Cross') },
  shop: { scene: 'bylon', ticks: 420, every: 15, reach: OPEN_SHOP, shop: { tick: 30, idx: 0 }, taps: [[90, 'Cross'], [150, 'Down'], [200, 'Cross'], [260, 'Circle'], [320, 'Circle']] },
  battle: { scene: 'map01', ticks: 900, every: 30, battle: 30, taps: every(300, 890, 40, 'Cross') },
  /* Ground shadows and a backdrop's trunks on one ordering-table entry (Vozz Forest): a shadow
   * links with its body, ahead of the shell. */
  battle_vozz: { scene: 'vozz', ticks: 900, every: 15, battle: 30, taps: every(300, 890, 40, 'Cross') },
  results: { scene: 'map01', ticks: 3600, every: 60, battle: 30, taps: every(300, 3590, 20, 'Cross') },
  cast: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 138, 3] },
  /* Seru casts whose arms persist the frame under PSX mode (the armed wash, the ring two
   * battle frames back) and whose band wash is opaque Gouraud quads: Big Wave (0x56),
   * Genocidal Cannon (0xB3, an arm at span 5) and Thunder Storm (0x77). */
  cast_big_wave: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x56, 9] },
  /* Genocidal Cannon in its own fight: Songi's third form (monster 179) on `noaru`'s formation
   * row 4, casting from the first prompt. Songi's AI latch streams the cannon's starfield page
   * (`readef.DAT` group 0x17), where a party seat's seeded cast left the dev placeholder page.
   * Begin on the round prompt opens the first command prompt, which the cast takes. */
  cast_cannon: { scene: 'noaru', ticks: 2400, every: 40, battle: 30, row: 4, monsterCast: [3, 0xB3], taps: [[450, 'Cross']] },
  /* Doomsday (PROT 0965): arm 0x0A's planet is an opaque disc and an additive one on one
   * ordering-table entry, which only the link order inside the entry draws as retail does. */
  cast_doomsday: { scene: 'map01', ticks: 2000, every: 40, battle: 30, monsterCast: [3, 0xB6], taps: [[450, 'Cross']] },
  /* Cross Beam (PROT 0948): the beam builder's draw-mode packet at entry 0x400 leaves the
   * scene nearer than it undithered (World::dither_cut), the mesh passes' cut. */
  cast_cross_beam: { scene: 'map01', ticks: 2000, every: 40, battle: 30, monsterCast: [3, 0x58], taps: [[450, 'Cross']] },
  cast_thunder: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x77, 9] },
  /* The player Seru casts whose creature, trail ring and packets each stage their own arms:
   * Theeder (0x82), Viguro (0x87), Nova (0x8B), Mushura (0x8D), Barra (0x8F), Kemaro (0x90),
   * Slippery (0x92), and the Ra-Seru summon Mule (0x9B). */
  /* Gimard's Burning Attack (0x81): its flame puffs are the effect pool's billboards, which
   * link ahead of the bodies and reach the page as a stream of their own. */
  cast_gimard: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x81, 3] },
  /* The rest of the player Seru block (0x83..0x89 less Viguro), each with its struck target
   * on screen, and two monster moves seated on a map01 monster (Fire Breath 0x25, Tail Fire
   * 0x27): the sweep that reads whether a summon's or a target's body leaves a host's frame. */
  cast_83: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x83, 3] },
  cast_84: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x84, 3] },
  cast_85: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x85, 3] },
  cast_86: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x86, 3] },
  cast_88: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x88, 3] },
  cast_89: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x89, 3] },
  cast_fire_breath: { scene: 'map01', ticks: 1200, every: 30, battle: 30, monsterCast: [3, 0x25], taps: [[450, 'Cross']] },
  cast_tail_fire: { scene: 'map01', ticks: 1200, every: 30, battle: 30, monsterCast: [3, 0x27], taps: [[450, 'Cross']] },
  cast_theeder: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x82, 3] },
  cast_viguro: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x87, 3] },
  cast_nova: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x8B, 3] },
  cast_mushura: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x8D, 3] },
  cast_barra: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x8F, 3] },
  cast_kemaro: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x90, 3] },
  /* The same ring and light column on Sol Tower's yard, whose floor and gate posts they reach
   * into: a clean frame draws both over the stage by link (webgl-stage-keys.js, stage_links.rs). */
  cast_kemaro_yard: { scene: 'kor5', ticks: 900, every: 20, battle: 30, inflight: [0, 0x90, 3] },
  cast_slippery: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x92, 3] },
  cast_mule: { scene: 'map01', ticks: 900, every: 30, battle: 30, inflight: [0, 0x9B, 3] },
  /* Juggernaut (0x99): its body rises out of the ground through the table renderer's slab clip
   * (node +0x42 raised), which PSX mode runs on the CPU on both hosts. */
  cast_juggernaut: { scene: 'map01', ticks: 1800, every: 30, battle: 30, inflight: [0, 0x99, 3] },
  /* The round prompt's Begin, then the command ring's Item window (Up), its cursor,
   * back out, the Magic direction, and an item picked: engine-screens' battle windows. */
  battle_menus: { scene: 'map01', ticks: 640, every: 10, battle: 30, taps: [[380, 'Cross'], [420, 'Up'], [450, 'Down'], [470, 'Down'], [500, 'Circle'], [530, 'Right'], [560, 'Circle'], [590, 'Up'], [620, 'Cross']] },
  /* A whole command round, for the pieces that slide in from and out past the stage's sides
   * (`ui_layout::SideSlide`; `--mode wide169_large,wide219_large`): Begin, an arts entry under
   * Command, two automatic attacks, Reselect, the item window and back, Spirit, Begin. */
  hud_slides: { scene: 'map01', ticks: 1230, every: 10, battle: 30, taps: [[380, 'Left'], [420, 'Left'], [460, 'Right'], [500, 'Left'], [520, 'Right'], [540, 'Cross'], [600, 'Cross'], [660, 'Left'], [700, 'Left'], [740, 'Cross'], [800, 'Left'], [840, 'Left'], [880, 'Cross'], [960, 'Right'], [1020, 'Up'], [1070, 'Circle'], [1120, 'Down'], [1180, 'Left']] },
  /* The Equip row down to a candidate list and back: the character picker (its party hand
   * bobbing), the slot browse with the worn item's panel beside each row, a slot's candidates. */
  equip: { scene: 'town01', ticks: 740, every: 10, reach: PAUSE_MENU, hold: [PAUSE_PRESS], taps: inMenu([[0, 'Down'], [20, 'Down'], [50, 'Cross'], [110, 'Cross'], [160, 'Down'], [190, 'Down'], [220, 'Down'], [260, 'Cross'], [330, 'Down'], [380, 'Circle'], [430, 'Circle'], [470, 'Circle']]) },
  /* A direction held on a list: the pause menu's root, then a shop's stock list. The hand steps
   * once on the press and then on the window kernel's auto-repeat, which a screen that owns its
   * ticks gets only if the host pumps the pad under it. */
  menu_hold: { scene: 'town01', ticks: 500, every: 10, reach: PAUSE_MENU, hold: [PAUSE_PRESS, [270, 390, 'Down']], taps: [[440, 'Circle']] },
  shop_hold: { scene: 'bylon', ticks: 380, every: 10, reach: OPEN_SHOP, shop: { tick: 30, idx: 0 }, hold: [[130, 250, 'Down']], taps: [[70, 'Cross'], [290, 'Circle'], [330, 'Circle']] },
  /* Arts input: open the command ring, then direction presses and confirms on a cycle. */
  arts: { scene: 'map01', ticks: 1500, every: 30, battle: 30, taps: arts(300, 1490) },
  /* The retock innkeeper (placement 26, the 240 G stay): the field-VM inn record's prompt,
   * picker and rest fade, stepped on Cross. */
  inn: { scene: 'retock', ticks: 900, every: 30, talk: { tick: 30, slot: 26 }, taps: every(90, 890, 30, 'Cross') },
  /* Rim Elm's save point (placement 52): its `49 01` opens the pause menu straight on the save
   * screen, with no tick of the root menu's windows on their parks; then out on Circle. */
  /* A fight forced while the place-name banner is up (system flag 2 raised ahead of the entry):
   * the encounter transition's capture holds the banner, so it shatters with the field. */
  banner_fight: { scene: 'cave01', flags: [2], ticks: 240, every: 2, battle: 40 },
  save_point: { scene: 'town01', ticks: 300, every: 2, reach: PAUSE_MENU, talk: { tick: 30, slot: 52 }, taps: [[200, 'Circle'], [240, 'Circle']] },
  /* Pause menu Save on the world map (saving works anywhere there): slot, block, Yes. */
  save: { scene: 'map01', ticks: 1260, every: 30, hold: [PAUSE_PRESS], taps: savePause(), reach: PAUSE_MENU },
  /* Off retail's vantage over sloped ground: the player seated at town01 tile (30, 22) and
   * the follow knobs held at orbit 2.7, tilt -0.5, the view past the plateau ramp toward the
   * sea (the field ground's dropped-floor rule, docs/subsystems/renderer.md). */
  town_slope: { scene: 'town01', ticks: 120, every: 10, seat: [30 * 128 + 0x40, 22 * 128 + 0x40], knobs: [2.7, -0.5, 1.0] },
  /* Under Rim Elm's east wall, where the map's last sheet of grass ends inside a widened view:
   * under `--mode wide169,wide219` the grass runs on (`engine-scene::ground_sheet`). */
  town_wall: { scene: 'town01', ticks: 120, every: 10, seat: [40 * 128 + 0x40, 40 * 128 + 0x40] },
  /* The opening's shot of Rim Elm from the air: under `--mode wide169,wide219` the sea runs on past
   * its last sheet in the lower right corner (`GroundSheets::water_copies`). */
  town_sea: { scene: 'town01', record: [2, 3], ticks: 900, every: 60 },
  /* `korb3`'s gate panels with both gates open (flags 0x41B / 0x41C): their spawn pass re-stages
   * them (`4C 50 38` / `37`) and binds no clip, so both hosts draw the swapped model unposed. */
  korb3_panels: { scene: 'korb3', flags: [0x41B, 0x41C], seat: [4736, 3072], ticks: 120, every: 10 },
  /* ... and the far switch pressed with its gate shut: `P0[18]` re-stages the panel mid-life and
   * binds its clip again (`CC 13 50 37`, `A2 13 02`), so the swapped model draws posed. */
  korb3_switch: { scene: 'korb3', seat: [4800, 4980], ticks: 540, every: 10, hold: [[30, 130, 'Down']], taps: [[150, 'Cross']] },
  town_seat: { scene: 'town01', ticks: 120, every: 10, seat: [30 * 128 + 0x40, 22 * 128 + 0x40] },
  /* Dungeons: Snowdrift Cave and Drake Castle's mist entrance. */
  cave_walk: { scene: 'cave01', ticks: 300, every: 30, hold: walk },
  dolk_walk: { scene: 'dolk', ticks: 300, every: 30, hold: walk },
  /* Ending vignettes under the cutscene's own camera lock (no picker entry: the page enters
   * them from its running scene). */
  ed_bylon: { scene: 'edbylon', viaTown: true, ticks: 900, every: 30 },
  ed_korout: { scene: 'edkorout', viaTown: true, ticks: 900, every: 30 },
  /* The Soren camp's vignette: under `--mode wide169,wide219` the evening sky an actor carries runs
   * on past its panel (`ground_sheet::backdrop_sides`). */
  ed_son: { scene: 'edson', viaTown: true, ticks: 540, every: 30 },
  /* Mt. Rikuroa's summit beat in Noa's chapter (issue #582): the chapter's flags raised before
   * the entry on both hosts - the summit's entry script picks Noa as the lead only when they are
   * up at entry time, so a pair that raised them on one host after its entry drew Vahn there -
   * then the walk onto the beat's tile and its dialogue paged. */
  /* King Drake's audience in Drake Castle (dolk2 P2[7], after Caruban): the seat puts him on the
   * throne's tile in the near buckets, so he paints over the throne's back on both hosts. */
  dolk2_audience: { scene: 'dolk2', flags: [0x142], record: [2, 7], ticks: 4000, every: 60, taps: every(200, 3990, 25, 'Cross') },
  /* Noa's first dream (dream P2[1]): the light her mother's voice hangs on a scale-zero marker. */
  dream_light: { scene: 'dream', record: [2, 1], ticks: 1200, every: 30, taps: every(120, 1190, 24, 'Cross') },
  /* Title cards, the pager's box under its automatic press: `map01` P2[38]'s is frameless at
   * the seat its `4F 01 38 5A` names, and `dream` P2[3]'s, whose record writes no `4F`, is a
   * framed box at the top over the white-out. */
  card_map01: { scene: 'map01', record: [2, 38], ticks: 480, every: 40 },
  card_dream: { scene: 'dream', record: [2, 3], ticks: 3700, every: 20, taps: every(200, 3690, 45, 'Cross') },
  /* West Voz Forest's Bridge Grass (issue #629): with the first-visit beat seen, the Fertilizer
   * swaps the sprout for the bridge model and grows it across the river; on the first visit the
   * cutscene turns Vahn toward the grass, then toward Noa. */
  grass629: { scene: 'vell', flags: [0x460, 0x078], seat: [2112, 4672], ticks: 1500, every: 50, hold: [[150, 153, 'Up']], taps: every(200, 1000, 40, 'Cross') },
  grass629_cut: { scene: 'vell', flags: [0x078], seat: [2112, 4672], ticks: 1500, every: 50, hold: [[150, 153, 'Up']], taps: every(200, 1490, 40, 'Cross') },
  /* Vahn's front door with the measuring beat armed (flag 0x226): the door spawns the beat as a
   * concurrent record whose own shot walks Vahn in behind the wall, and the see-through-walls
   * fade stands down on both hosts while it holds him (`field_occlusion::host_fade_arming`). */
  door_beat: { scene: 'town01', flags: [0x226], seat: [4824, 3110], ticks: 1500, every: 30, hold: [[30, 270, 'Up']], taps: every(300, 1490, 30, 'Cross') },
  /* Mei's house after her father is brought home (town01 P2[20]): the shot's tile window starts
   * three rows past its focus, so a widened view (`--mode wide169,wide219`) that scaled the near
   * edge inward drew the ground before the door black (`field_view_window::widened_window`). */
  mei_house: { scene: 'town01', record: [2, 20], ticks: 2640, every: 120, taps: every(45, 2630, 40, 'Cross') },
  /* The field ripple over a live picture (ropeway P2[31]), and a boss fight's particle transition
   * (teien P2[1]): under `--mode wide169,wide219` both run on into the margins. */
  ripple_ropeway: { scene: 'ropeway', record: [2, 31], ticks: 240, every: 20, taps: every(45, 230, 40, 'Cross') },
  boss_transition: { scene: 'teien', record: [2, 1], ticks: 1780, every: 10, taps: every(45, 1770, 40, 'Cross') },
  summit582: { scene: 'rikuroa', flags: [0x2FB, 0x281, 0x282, 0x283, 0x284, 0x285], seat: [7300, 9792], ticks: 1500, every: 60, hold: [[30, 55, 'Right']], taps: every(250, 1490, 20, 'Cross') },
};
/* A party wipe through to the title: Songi's cannon on `noaru`'s row 4 (as `cast_cannon`) with
 * the loss window paged, the exit fade, the hold's black through the loads, then the title on
 * its NEW GAME / CONTINUE rows under the white entry wash. The world's frame count stands still
 * from the wipe on; `--from 3060 --every 1` pairs the wash frame for frame. No press after the
 * hold: the first one the title reads would start a new game. */
SCENES.wipe = { scene: 'noaru', ticks: 3400, every: 20, battle: 30, row: 4, monsterCast: [3, 0xB3], taps: [[450, 'Cross'], ...every(1240, 2600, 40, 'Cross')] };
/* A dialogue paged a box at a time, sampled every fourth tick: the pager's rest between boxes
 * and the press it reads in the state it entered. */
SCENES.dialog_dense = { scene: 'town01', ticks: 600, every: 4, talk: { tick: 30, slot: 0 }, taps: every(120, 590, 40, 'Cross') };
/* The front end from a cold boot (`--boot-ui`, the page's own title loop): the logos skipped, the
 * title, then the New Game rules screen through every tab, a value held, the seed editor and
 * the confirm. Enhanced only: No enhancements has no rules screen. */
SCENES.rules = { scene: 'town01', boot: true, ticks: 1080, every: 10, hold: [[430, 490, 'Right']], taps: [
  [20, 'Cross'], [140, 'Start'], [190, 'Cross'],
  [250, 'R1'], [270, 'Down'], [290, 'Right'], [310, 'Down'], [330, 'Right'],
  [360, 'R1'], [390, 'Down'], [410, 'Down'], [520, 'R1'], [540, 'Down'], [560, 'Right'],
  [590, 'R1'], [620, 'R1'], [640, 'Cross'], [670, 'Down'], [690, 'Cross'],
  ...every(710, 890, 12, 'Cross'), [900, 'Right'], [912, 'Cross'], [930, 'Start'], [980, 'Start'], [1040, 'Circle']] };
/* A New Game from a cold boot: the title, the rules screen begun at once, then on through the
 * opening (its movie, the hand-off to the first scene and the naming prompt) on a Cross a
 * second. */
SCENES.new_game = { scene: 'town01', boot: true, ticks: 3000, every: 30, taps: [
  [20, 'Cross'], [140, 'Start'], [190, 'Cross'], [260, 'Start'], [300, 'Cross'], [330, 'Cross'], ...every(400, 2990, 60, 'Cross')] };
/* The rules screen's Random tab from a cold boot: the randomizer on, then down its parts to the
 * last four (spell costs, gear stats, gear owners, weapon skill), each turned on. */
SCENES.rules_random = { scene: 'town01', boot: true, ticks: 760, every: 20, taps: [
  [20, 'Cross'], [140, 'Start'], [190, 'Cross'],
  ...[250, 270, 290, 310, 330].map((t) => [t, 'R1']), [360, 'Cross'],
  ...Array.from({ length: 13 }, (_, i) => [390 + i * 16, 'Down']),
  [610, 'Cross'], [630, 'Down'], [650, 'Cross'], [670, 'Down'], [690, 'Cross'], [710, 'Down'], [730, 'Cross']] };
/* Five accessory slots (a run rule), through the Equip screen and the Status pages: the save is
 * made on the page's rules screen, so each also carries the run's rules to the window. */
const FIVE_SLOTS = { scene: 'town01', rules: ['R1', 'R1', 'Down', 'Down', 'Down', 'Right', 'Right'],
  cheats: [['level', 20], ['item', 2, 'Life Ring'], ['item', 2, 'Power Ring'], ['item', 1, 'Speed Ring'], ['item', 1, 'Magic Ring'], ['item', 1, 'Guardian Ring'], ['item', 5, 'Door of Wind'], ['item', 3, 'Healing Leaf'], ['seru', 3], ['travel', 1]] };
SCENES.slots5_equip = { make: FIVE_SLOTS, ticks: 980, every: 10, reach: PAUSE_MENU, hold: [PAUSE_PRESS], taps: inMenu([[0, 'Down'], [20, 'Down'], [50, 'Cross'], [110, 'Cross'],
  ...every(150, 290, 20, 'Down'), [330, 'Cross'], [370, 'Cross'], [420, 'Up'], [450, 'Cross'], [490, 'Down'], [520, 'Cross'], [570, 'Circle'], [610, 'Circle'], [650, 'Circle']]) };
SCENES.slots5_status = { make: FIVE_SLOTS, ticks: 780, every: 10, reach: PAUSE_MENU, hold: [PAUSE_PRESS], taps: inMenu([[0, 'Down'], [20, 'Down'], [40, 'Down'], [60, 'Cross'], [120, 'Cross'], [180, 'Right'], [240, 'Right'], [300, 'Down'], [360, 'Right'], [420, 'Circle'], [480, 'Circle']]) };
/* Load off a card that holds no save of the game's: the notice over the unlit grid, and Square back
 * to the card ports. */
SCENES.load_blank = { scene: 'map01', ticks: 880, every: 10, reach: PAUSE_MENU, hold: [PAUSE_PRESS], taps: inMenu([...every(0, 60, 15, 'Down'), [110, 'Cross'], [200, 'Cross'], [350, 'Down'], [560, 'Down'], [600, 'Square']]) };
/* A Door of Wind from the bag: the item list, its confirm, the destinations and the warp. */
/* A tab hidden and a window unfocused under the music and under a fight (`--audio`). */
SCENES.away_town = { ...SCENES.town_walk, away: [[112, 90, 'hidden'], [205, 45, 'blur']] };
SCENES.away_fight = { ...SCENES.battle, away: [[200, 120, 'hidden'], [420, 60, 'blur'], [610, 30, 'hidden']] };
SCENES.door_of_wind = { make: { scene: 'map01', rules: ['R1', 'R1', 'R1', 'Down', 'Right', 'Down', 'Right'] }, ticks: 1280, every: 20, reach: PAUSE_MENU, hold: [PAUSE_PRESS], taps: inMenu([[0, 'Cross'], [60, 'Cross'], [100, 'Down'], [140, 'Cross'], [210, 'Down'], [230, 'Down'], [260, 'Cross'], [330, 'Up'], [360, 'Cross'], [430, 'Cross']]) };
/* Magic growth at x10 (a run rule): every spell at level 1, the first cast from the Magic window. */
SCENES.magic_growth = { make: { scene: 'map01', rules: ['R1', 'R1', 'Down', 'Down', ...Array(52).fill('Right')], cheats: [['level', 20], ['seru', 1]] },
  ticks: 2400, every: 30, battle: 30, taps: [[380, 'Cross'], [430, 'Right'], [480, 'Cross'], [530, 'Cross'], [600, 'Cross'], ...every(1900, 2390, 40, 'Cross')] };
/* Void Accessories on a party member who wears five: the bar names what went (the spell flips a
 * coin for it, which `seed` settles). */
const wearFive = () => {
  const t = [];
  let at = 190;
  const go = (...keys) => { for (const k of keys) { t.push([at, k]); at += 24; } at += 24; };
  t.push([90, 'Start'], [140, 'Down'], [164, 'Down']);
  go('Cross'); go('Cross'); go('Down', 'Down', 'Down', 'Down', 'Down');
  for (const downs of [0, 1, 2, 2, 2]) { go('Cross'); go(...Array(downs).fill('Down'), 'Cross'); }
  go('Circle'); go('Circle'); go('Circle');
  return t;
};
SCENES.steal5 = { make: { ...FIVE_SLOTS, scene: 'map01', taps: wearFive() }, seed: 1000, ticks: 1500, every: 30, battle: 30, monsterCast: [1, 0x73], taps: [[450, 'Cross'], [1000, 'Cross']] };
SCENES.steal5_after = { make: { ...FIVE_SLOTS, scene: 'map01', taps: wearFive() }, ticks: 500, every: 20, reach: PAUSE_MENU, hold: [PAUSE_PRESS], taps: inMenu([[0, 'Down'], [20, 'Down'], [50, 'Cross'], [110, 'Cross'], [170, 'Down']]) };
/* The passive badge over the lead's head: a Good Luck Bell put on from the Equip screen. */
SCENES.badge = { make: { scene: 'map01', rules: [], cheats: [['item', 1, 'Good Luck Bell']] }, ticks: 1000, every: 20, reach: PAUSE_MENU, hold: [PAUSE_PRESS, [900, 960, 'Down']],
  taps: [[230, 'Down'], [250, 'Down'], [280, 'Cross'], [340, 'Cross'], ...every(380, 460, 20, 'Down'), [510, 'Cross'], [560, 'Cross'], [610, 'Circle'], [650, 'Circle'], [690, 'Circle']] };
/* A summon flute from the battle's Item window. */
SCENES.flute = { make: { scene: 'map01', rules: [], cheats: [['level', 20], ['item', 2, 'Lippian Flute']] }, ticks: 1500, every: 30, battle: 30, taps: [[380, 'Cross'], [430, 'Up'], [470, 'Down'], [500, 'Cross'], [550, 'Cross'], [620, 'Cross']] };
/* The casino's prize counter: the list, a pick, its confirm and the refusal past the purse. */
SCENES.prizes = { scene: 'koin1', viaTown: true, coins: 20000, prize: { tick: 900, block: 0 }, ticks: 1540, every: 10, taps: [...every(60, 800, 20, 'Cross'), [970, 'Cross'], [1030, 'Down'], [1070, 'Cross'], [1130, 'Up'], [1160, 'Cross'], [1220, 'Cross'], [1280, 'Down'], [1320, 'Cross'], [1380, 'Circle'], [1440, 'Circle']] };
/* The cast speed controls: Cross a moment into a summon doubles it, Triangle skips it. A doubled
 * frame runs two ticks on both hosts and is paired on the tick it ends on. */
SCENES.cast_double = { scene: 'map01', ticks: 1100, every: 30, battle: 30, inflight: [0, 138, 3], taps: [[430, 'Cross']] };
SCENES.cast_skip = { scene: 'map01', ticks: 1100, every: 10, battle: 30, inflight: [0, 138, 3], taps: [[430, 'Triangle']] };
/* The five minigames from the picker's own entries, on a rhythm of presses. */
const mgPad = () => {
  const t = [];
  for (let n = 40; n < 700; n += 16) t.push([n, ['Cross', 'Square', 'Circle'][((n / 16) | 0) % 3]]);
  t.push([700, 'Start'], [760, 'Start']);
  return t;
};
for (const [name, sub, key] of [['slots', 3, 'O'], ['baka', 4, 'B'], ['dance', 6, 'K'], ['muscle', 5, 'M'], ['fishing', 0, 'L']]) {
  SCENES[name] = { scene: 'town01', ticks: 840, every: 30, warp: { tick: 20, sub, key }, coins: 300, taps: mgPad() };
}
/* Fishing's return to the shore: a cast pressed and its wind-up given up (Circle), which goes
 * back through retail's states 10 / 0xB, black and then the shore fading in under the wash
 * with its HUD; a second round further on. */
SCENES.fishing_shore = { scene: 'town01', ticks: 420, every: 2, warp: { tick: 20, sub: 0, key: 'L' }, coins: 300, taps: [[200, 'Cross'], [230, 'Circle'], [320, 'Cross'], [350, 'Circle']] };

/* A retail save off a card: the page lands it and writes the LGSF the window then resumes, so
 * every one of these also crosses a save from one host to the other. `card` is under saves/library/cards. */
/* A save carries no RNG state, and the page lands a card (or enters a scene the picker does not
 * list) from the scene it had running while the window enters it cold, so both seed one stream
 * after the entry (LEGAIA_RNG_SEED / debug_seed_rng). */
const CARD_RNG_SEED = 0x12345678;
const CARD = { late: 'playthrough-endgame-7saves.mcr', ladder: 'playthrough-ladder-pro00-14.mcr' };
const cardScenes = (key, card, block) => ({
  [`${key}_walk`]: { card, block, ticks: 300, every: 30, hold: walk },
  [`${key}_menu`]: { card, block, ticks: 1100, every: 30, hold: [PAUSE_PRESS], taps: menuTaps(), reach: PAUSE_MENU },
  [`${key}_fight`]: { card, block, ticks: 900, every: 30, battle: 30, inflight: [0, 138, 3], taps: every(300, 890, 40, 'Cross') },
});
Object.assign(SCENES, cardScenes('late', CARD.late, 1), cardScenes('late4', CARD.late, 4), cardScenes('ladder', CARD.ladder, 3));

/* A save made inside a scripted countdown (`4C D3`; `chitei2`'s collapse arms 2400 vsyncs): the
 * load restarts the clock, and both hosts draw it over the field from the first frames. */
SCENES.countdown = { make: { card: CARD.late, block: 1, scene: 'chitei2', clock: [2400, 910, 0x04C704C7] }, ticks: 900, every: 20, hold: walk };

/* The overworld's placed actors: Karisto's fishing sign, and Zora's Floating Castle drifting
 * over the player on a new game's story word. */
SCENES.overworld_sign = { scene: 'map03', viaTown: true, seat: [12650, 7350], ticks: 180, every: 30 };
SCENES.overworld_castle = { scene: 'map03', viaTown: true, seat: [8256, 2900], ticks: 420, every: 30 };

/* A catch: Vahn with Meta (a retail card) against a Nighto of East Voz Forest, the catch tweak
 * at 100%, fought to its results. A level: a New Game's Vahn under the EXP tweak's x5. */
SCENES.catch = { make: { card: CARD.ladder, block: 1, scene: 'vozz', run: [['set_seru_catch_rate', 100]] }, ticks: 3480, every: 30, battle: 30, row: 2, taps: every(300, 3470, 20, 'Cross') };
SCENES.level_up = { make: { scene: 'map01', rules: [], cheats: [], run: [['set_exp_rate_permille', 5000]] }, ticks: 3900, every: 30, battle: 30, taps: every(300, 3890, 20, 'Cross') };
/* A save written on the overworld and loaded back from the same menu, one row up. */
SCENES.save_load = { scene: 'map01', ticks: 2000, every: 20, reach: PAUSE_MENU, hold: [PAUSE_PRESS], taps: [...savePause(), [1050, 'Up'], [1080, 'Cross'], [1170, 'Cross'], [1470, 'Cross'], [1530, 'Up'], [1560, 'Cross']] };
/* An Art keyed in arrow by arrow and an item used on its holder, by a New Game's Vahn alone:
 * Spirit for the AP, a Healing Leaf, then Hyper Elbow (Left Right Left) under Command. */
SCENES.art_item = { make: { scene: 'map01', rules: [], cheats: [['level', 20], ['item', 3, 'Healing Leaf']] }, ticks: 3200, every: 20, battle: 30, taps: [
  [380, 'Left'], [430, 'Down'], [500, 'Left'],
  [1000, 'Left'], [1050, 'Up'], [1100, 'Cross'], [1150, 'Cross'], [1210, 'Left'],
  [1900, 'Left'], [1950, 'Left'], [2000, 'Right'], [2050, 'Left'], [2070, 'Right'], [2090, 'Left'], [2130, 'Cross'], [2180, 'Cross'], [2240, 'Left'], [3100, 'Cross']] };
/* Doors: Vahn's front door in and out, and Rim Elm's gate off the overworld and back onto it. */
SCENES.door_house = { scene: 'town01', seat: [4824, 3110], ticks: 500, every: 5, hold: [[30, 130, 'Up'], [260, 400, 'Down']] };
SCENES.door_gate = { scene: 'map01', ticks: 700, every: 5, hold: [[30, 200, 'Down'], [420, 560, 'Up']] };
/* Mt. Rikuroa's arena, whose mist ribbon a wide view thins out before its edge. */
SCENES.battle_rikuroa = { scene: 'rikuroa', ticks: 1500, every: 15, battle: 30, taps: every(380, 1490, 40, 'Left') };
/* The crowd in late Rim Elm: `town0d` P2[31] gathers the village round Songi. The arrival's
 * narration (flag 0x3AE) and the night before (0x3B9) are behind it. */
SCENES.rim_elm_crowd = { scene: 'town0d', viaTown: true, flags: [0x3AE, 0x3B9], record: [2, 31], ticks: 5820, every: 60, taps: every(100, 5820, 20, 'Cross') };
/* A seeded rhythm of presses over the whole pad: both hosts reach whichever screens it reaches,
 * and agreeing is the point, not where it goes. */
const monkey = (seed, from, to, step) => {
  const pad = ['Up', 'Down', 'Left', 'Right', 'Cross', 'Circle', 'Triangle', 'Cross', 'Square', 'Start', 'Cross', 'L1', 'R1'];
  const t = [];
  let s = seed >>> 0;
  for (let n = from; n < to; n += step) {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    t.push([n, pad[(s >>> 16) % pad.length]]);
  }
  return t;
};
/* Start with the party readout up: the field darkens under the wipe with no readout on
 * either host, as retail draws none after the accept tick (field-menu.md, "The party readout
 * under the pause wipe"). */
SCENES.pause_hud = { scene: 'town01', ticks: 200, every: 1, taps: [[150, 'Start']], reach: PAUSE_MENU };
SCENES.monkey_town = { scene: 'town01', ticks: 1800, every: 30, taps: monkey(1, 30, 1790, 11) };
SCENES.monkey_map = { scene: 'map01', ticks: 1800, every: 30, taps: monkey(2, 30, 1790, 13) };
SCENES.monkey_shop = { scene: 'bylon', ticks: 1200, every: 30, shop: { tick: 30, idx: 0 }, taps: monkey(3, 60, 1190, 17) };
SCENES.monkey_fight = { card: CARD.late, block: 1, ticks: 1800, every: 30, battle: 30, taps: monkey(4, 240, 1790, 19) };
SCENES.monkey_menu = { card: CARD.late, block: 4, ticks: 1800, every: 30, taps: [[MENU_AT, 'Start'], ...monkey(5, 120, 1790, 23)] };
/* The entrance record of the Soren camp, which flies the party there before the scene change, and
 * the door to Jiji, whose arrival shows the place-name plate. */
SCENES.soren_flight = { scene: 'map03', viaTown: true, seat: [5824, 10816], record: [2, 13], ticks: 1500, every: 15 };
SCENES.place_name = { scene: 'map01', seat: [11712, 13856], ticks: 700, every: 5, hold: [[30, 90, 'Up']] };
/* A Door of Light from the bag, out of the first dungeon. */
SCENES.door_of_light = { make: { scene: 'kor', rules: [], cheats: [['item', 2, 'Door of Light']] }, ticks: 1100, every: 10, reach: PAUSE_MENU, hold: [PAUSE_PRESS], taps: inMenu([[0, 'Cross'], [60, 'Cross'], [100, 'Down'], [140, 'Cross'], [210, 'Cross'], [270, 'Cross']]) };
/* A fish hooked, then reeled in without a pause until the line breaks, the gauges up through it. */
SCENES.fishing_break = { scene: 'town01', ticks: 2400, every: 10, warp: { tick: 20, sub: 0, key: 'L' }, coins: 300, taps: [[200, 'Cross'], [330, 'Cross'], [362, 'Cross']], hold: [...every(470, 860, 65, 0).map(([n]) => [n, n + 25, 'Cross']), [935, 2400, 'Cross']] };

/* An expansion pack's map (`packs/sample`): the native `--expansion DIR --map ID` against the
 * page's library load (`load_expansion` on the `.lxpack` the asset CLI bundles) and its map entry.
 * The pack's own maps, props, NPCs and walls; a walk, then a pause menu over the pack's scene. */
const PACK = path.join(REPO, 'packs/sample');
SCENES.pack_village = { pack: { dir: PACK, map: 'isles_village' }, ticks: 300, every: 30, hold: walk };
SCENES.pack_tower = { pack: { dir: PACK, map: 'genesis_1f' }, ticks: 300, every: 30, hold: walk };
SCENES.pack_menu = { pack: { dir: PACK, map: 'isles_village' }, ticks: 1100, every: 30, hold: [PAUSE_PRESS], taps: menuTaps(), reach: PAUSE_MENU };
/* A save the window wrote, resumed on both. */
SCENES.slot_save = { lgsfPath: path.join(REPO, 'saves/slot_00.bin'), card: 'native', ticks: 300, every: 30, hold: walk };

/* Mei's house after her father is brought home: the shot's visible-tile window holds its near
 * edge past the focus, for the widened modes (`wide169`, `wide219`, `psx169`). */
SCENES.mei_house = { scene: 'town01', viaTown: true, record: [2, 20], ticks: 1000, every: 60 };
/* The credits' walk out of Rim Elm (map01 P2[40]): the Gate Bridge and its second, golden deck,
 * parked landmarks a script seats. */
SCENES.ed_walkaway = { scene: 'map01', viaTown: true, record: [2, 40], ticks: 900, every: 30 };
/* The credits' Usha vignette: the lab's tube turns to the camera by its record's yaw flag. */
SCENES.ed_doman = { scene: 'eddoman', viaTown: true, ticks: 900, every: 30 };
/* Sol Tower's rooms E, whose placed objects turn to the camera too; up and along, since the door
 * is a step down from the arrival. */
/* Down Sol Tower's stairwell, where the Far distance preset holds its eye out of the flight behind
 * retail's lens; and juui1's tunnel, whose long wall panels a widened view keeps (`--mode wide219`). */
const loop = [[130, 210, 'Down'], [215, 295, 'Left'], [300, 380, 'Up'], [385, 465, 'Right']];
SCENES.koin6_stairs = { scene: 'koin6', viaTown: true, ticks: 480, every: 20, hold: loop };
SCENES.juui1_tunnel = { scene: 'juui1', seat: [4768, 672], ticks: 480, every: 20, hold: loop };
SCENES.koin6_walk = { scene: 'koin6', viaTown: true, ticks: 300, every: 10, hold: [[30, 130, 'Up'], [140, 210, 'Left'], [220, 290, 'Right']] };
/* East Voz Forest's Genesis Tree: the trunk before its revival, and with the revival's flags up
 * the grown tree, whose crown turns to the camera. */
SCENES.vozz_tree = { scene: 'vozz', viaTown: true, seat: [13280, 12768], ticks: 300, every: 10, hold: walk };
SCENES.vozz_tree_grown = { scene: 'vozz', viaTown: true, flags: [0x2AC, 0x193], seat: [13280, 12768], ticks: 300, every: 10, hold: walk };
/* Conkram's ceremony (conc3 P2[10]): placed objects a script re-stages on another model, the Mist
 * pillar and the monsters. */
SCENES.conc3_ceremony = { scene: 'conc3', viaTown: true, record: [2, 10], ticks: 15000, every: 150, taps: every(100, 14990, 20, 'Cross') };
/* Arts in the strike loop: a Hyper Art, a Super Art and a Miracle Art of Vahn's, then one each of
 * Noa's and Gala's off a late save (`LEGAIA_DIAG_INFLIGHT_ART` / `debug_seed_inflight_art`). */
SCENES.art_hyper = { scene: 'map01', ticks: 1100, every: 30, battle: 30, art: [0, '23131', 3] };
SCENES.art_super = { scene: 'map01', ticks: 1500, every: 30, battle: 30, art: [0, '3243431', 3] };
SCENES.art_miracle = { scene: 'map01', ticks: 1800, every: 30, battle: 30, art: [0, '231414231', 3] };
SCENES.art_noa = { card: CARD.late, block: 1, ticks: 1800, every: 30, battle: 30, art: [1, '142341432', 3] };
SCENES.art_gala = { card: CARD.late, block: 1, ticks: 1800, every: 30, battle: 30, art: [2, '223434311', 3] };
/* Noa's lowered eyes in win pose 0x17: a one-monster fight ends with the held-button pose select
 * down (Start + R1 + Cross + Select, `victory_pose_pad_select`), the pose Songi's two late fights
 * force. The pose is hers on the seat that lands the last hit. */
SCENES.noa_sorrow = { make: { card: CARD.late, block: 1, scene: 'map01' }, ticks: 1740, every: 15, battle: 30, row: 0, taps: every(300, 700, 40, 'Cross'), hold: ['Start', 'R1', 'Cross', 'Select'].map((b) => [760, 1530, b]) };
/* The heart's flash in `jou` (P2[2]): the stager record fades the field's clear colour. */
SCENES.jou_heart = { scene: 'jou', viaTown: true, record: [2, 2], ticks: 900, every: 6, taps: every(100, 890, 40, 'Cross') };
/* Baka Fighter past a match's end, by the pad alone: Circle every exchange loses the first
 * opponent's match (the wipe and GAME OVER), Square wins it with Noa and with Gala (the special's
 * low camera, PERFECT!!, the tally) and L1, the confirm no fighter throws, takes NEXT GAME.
 * `baka_secret` seats the first secret challenger's announcement, four won matches in. */
const bakaPlay = (pick, throws, last) => {
  const t = [[60, 'Cross'], ...(pick ? [[120, pick], [136, pick]] : []), [180, 'Cross']];
  for (let n = 480, i = 1; n < last; n += 15, i++) {
    t.push([n, throws]);
    if (i % 6 === 0) t.push([n + 7, 'L1']);
  }
  return t;
};
/* The overworld's map display: L1 fades to it, the d-pad pans it, Square steps the place
 * cursor, Circle leaves. Each press is held past a display frame, which reads the pad once. */
SCENES.map_display = { scene: 'map01', ticks: 620, every: 10, hold: [[60, 80, 'L1'], [240, 300, 'Left'], [320, 360, 'Up'], [400, 407, 'Square'], [460, 470, 'Circle']] };
const baka = (ticks, taps, more) => ({ scene: 'town01', ticks, every: 30, warp: { tick: 20, sub: 4, key: 'B' }, coins: 300, taps, ...more });
SCENES.baka_lost = baka(3000, bakaPlay(null, 'Circle', 2600));
SCENES.baka_noa = baka(3000, bakaPlay('Right', 'Square', 3000));
SCENES.baka_gala = baka(2000, bakaPlay('Left', 'Square', 2000));
SCENES.baka_secret = baka(1300, bakaPlay(null, 'Square', 500), { bakaSecret: 600, every: 8 });

/* A scene by its name's shape, for a sweep wider than the table: `seru_93` (a party cast of spell
 * id 0x93), `enemy_5d` (a map01 monster's cast of 0x5D from the first prompt), `walk_map02` (a
 * door entry and the walk), `cut_town01_6` (partition-2 record 6 played, its boxes paged). */
function sceneByShape(name) {
  let m;
  if ((m = /^seru_([0-9a-f]{2})$/.exec(name))) return { scene: 'map01', ticks: 1200, every: 30, battle: 30, inflight: [0, parseInt(m[1], 16), 3] };
  if ((m = /^enemy_([0-9a-f]{2})$/.exec(name))) return { scene: 'map01', ticks: 1500, every: 30, battle: 30, monsterCast: [3, parseInt(m[1], 16)], taps: [[450, 'Cross']] };
  if ((m = /^walk_(\w+)$/.exec(name))) return { scene: m[1], viaTown: true, ticks: 300, every: 30, hold: walk };
  if ((m = /^cut_(\w+)_(\d+)$/.exec(name))) return { scene: m[1], viaTown: true, record: [2, +m[2]], ticks: 1500, every: 30, taps: every(100, 1490, 30, 'Cross') };
  return null;
}

const MODES = {
  retail: { native: ['--retail', '--psx-render'], boxes: ['play-retail-mode', 'play-psx-render'] },
  enhanced: { native: [], boxes: [] },
  psx_only: { native: ['--psx-render'], boxes: ['play-psx-render'] },
  retail_only: { native: ['--retail'], boxes: ['play-retail-mode'] },
  /* PSX rasterisation with one enhanced pass off, where `psx_only` parts and `retail` does not. */
  psx_no_lighting: { native: ['--psx-render', '--no-dynamic-lighting'], boxes: ['play-psx-render'], unboxes: ['play-dyn-light'] },
  psx_no_ssao: { native: ['--psx-render', '--no-ssao'], boxes: ['play-psx-render'], unboxes: ['play-ssao'] },
  /* Enhanced with one pass off on both hosts: splits a pixel difference by the pass behind it. */
  no_ssao: { native: ['--no-ssao'], boxes: [], unboxes: ['play-ssao'] },
  no_lighting: { native: ['--no-dynamic-lighting'], boxes: [], unboxes: ['play-dyn-light'] },
  no_fog: { native: ['--no-volumetric-fog'], boxes: [], unboxes: ['play-ground-fog'] },
  no_fade: { native: ['--no-occlusion-fade'], boxes: [], unboxes: ['play-see-through'] },
  no_shadows: { native: ['--no-dyn-shadows'], boxes: [], unboxes: ['play-dyn-shadows'] },
  /* The two passes that default off, on for both hosts: the window has no switch that turns
   * either on, so its run reads them from the options file in its own working directory. */
  fog_bloom: { native: [], options: 'volumetric_fog = true\nbloom = true\n', boxes: ['play-ground-fog', 'play-bloom'] },
  /* Enhanced lighting under a forced time of day (`F8` natively, the page's selector): the
   * lamps, lit windows and halos `auto` leaves off in a daylight scene. */
  dusk: { native: [], options: 'lighting_time_of_day = "dusk"\n', boxes: [], selects: { 'play-time-of-day': 'dusk' } },
  night: { native: [], options: 'lighting_time_of_day = "night"\n', boxes: [], selects: { 'play-time-of-day': 'night' } },
  /* The spatial post chain and the texture filters, all off by default. */
  smaa: { native: ['--spatial-aa', 'smaa'], boxes: [], selects: { 'play-spatial-aa': 'smaa' } },
  fxaa: { native: ['--spatial-aa', 'fxaa'], boxes: [], selects: { 'play-spatial-aa': 'fxaa' } },
  taa: { native: ['--temporal-aa', 'taa'], boxes: [], selects: { 'play-temporal-aa': 'taa' } },
  /* The temporal pass upscaling: the 3D half drawn at 1 / 1.5 and 1 / 2 of the shown size. */
  taa_quality: { native: ['--temporal-aa', 'taa', '--temporal-aa-quality', 'quality'], boxes: [],
    selects: { 'play-temporal-aa': 'taa', 'play-temporal-aa-quality': 'quality' } },
  taa_performance: { native: ['--temporal-aa', 'taa', '--temporal-aa-quality', 'performance'], boxes: [],
    selects: { 'play-temporal-aa': 'taa', 'play-temporal-aa-quality': 'performance' } },
  sharpen_vivid: { native: ['--sharpen', '50', '--color-grade', 'vivid'], boxes: [], selects: { 'play-sharpen': '50', 'play-color-grade': 'vivid' } },
  /* Each enhancement on its own, for the sweep that pairs them one at a time. */
  bloom: { native: [], options: 'bloom = true\n', boxes: ['play-bloom'] },
  fog: { native: [], options: 'volumetric_fog = true\n', boxes: ['play-ground-fog'] },
  sharpen: { native: ['--sharpen', '50'], boxes: [], selects: { 'play-sharpen': '50' } },
  grade_vivid: { native: ['--color-grade', 'vivid'], boxes: [], selects: { 'play-color-grade': 'vivid' } },
  sharp_bilinear: { native: ['--display-filter', 'sharp-bilinear'], boxes: [], selects: { 'play-display-filter': 'sharp-bilinear' } },
  scanlines: { native: ['--display-filter', 'scanlines'], boxes: [], selects: { 'play-display-filter': 'scanlines' } },
  crt: { native: ['--display-filter', 'crt'], boxes: [], selects: { 'play-display-filter': 'crt' } },
  lcd: { native: ['--display-filter', 'lcd'], boxes: [], selects: { 'play-display-filter': 'lcd' } },
  no_precise: { native: [], options: 'free_angle_movement = false\n', boxes: [], unboxes: ['play-precise-move'] },
  bilinear: { native: ['--texture-filter', 'bilinear'], boxes: [], selects: { 'play-texture-filter': 'bilinear' } },
  xbr: { native: ['--texture-filter', 'xbr'], boxes: [], selects: { 'play-texture-filter': 'xbr' } },
  /* Widescreen at a fixed shape: a scripted window and an automated page both draw 4:3 unless
   * told otherwise, so both are told (`--aspect` / `?aspect=`). The fixed 3x render scale gives
   * both a 720-line target of the view's shape, whatever the native window's own size. */
  wide169: { native: ['--aspect', '16:9', '--render-scale', '3x'], query: 'aspect=16:9&render-scale=3x', boxes: [] },
  wide219: { native: ['--aspect', '21:9', '--render-scale', '3x'], query: 'aspect=21:9&render-scale=3x', boxes: [] },
  /* The widened frames under the Wide Large UI layout. A scripted window and an automated page
   * both draw the Original layout unless told, so both are told (`--ui-layout` /
   * `?ui-layout=`): the battle HUD, the dialogue windows, the pause menu and the shops placed by
   * the preset's rules on each host. */
  wide169_large: { native: ['--aspect', '16:9', '--render-scale', '3x', '--ui-layout', 'wide-large'], query: 'aspect=16:9&render-scale=3x&ui-layout=wide-large', boxes: [] },
  wide219_large: { native: ['--aspect', '21:9', '--render-scale', '3x', '--ui-layout', 'wide-large'], query: 'aspect=21:9&render-scale=3x&ui-layout=wide-large', boxes: [] },
  /* 16:9 with *Pillarbox cutscenes* on, for a scene a script frames (`door_beat`, the endings). */
  wide169_pillar: { native: ['--aspect', '16:9', '--render-scale', '3x', '--pillarbox-cutscenes'], query: 'aspect=16:9&render-scale=3x', boxes: ['play-pillarbox-cutscenes'] },
  /* PSX rasterisation on a widened view: both hosts draw the 240 lines at the view's ratio as
   * a native target, the stage as wide as the frame (engine-render's `psx_stage_w`). */
  psx169: { native: ['--psx-render', '--aspect', '16:9'], query: 'aspect=16:9', boxes: ['play-psx-render'] },
  psx219: { native: ['--psx-render', '--aspect', '21:9'], query: 'aspect=21:9', boxes: ['play-psx-render'] },
};

/* The `asset` CLI that bundles a pack's `.lxpack` for the page: beside the engine, else the
 * first profile under target/ that built one. */
function assetBin(engine) {
  const dirs = [path.dirname(engine), ...['release-test', 'release', 'dev-fast', 'debug'].map((p) => path.join(REPO, 'target', p))];
  for (const d of dirs) {
    const f = path.join(d, process.platform === 'win32' ? 'asset.exe' : 'asset');
    if (fs.existsSync(f)) return f;
  }
  return null;
}

function nativeRun(engine, name, sc, mode, dir, opts) {
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  const script = [
    ...(sc.hold || []).map(([a, b, k]) => `${a}-${b}:${k}`),
    ...(sc.taps || []).map(([t, k]) => `${t}:${k}`),
  ].join(',');
  const a = ['play-window', '--disc', process.env.LEGAIA_DISC_BIN,
    ...(sc.pack ? ['--expansion', sc.pack.dir, '--map', sc.pack.map, ...(sc.pack.spawn ? ['--spawn', sc.pack.spawn] : [])] : ['--scene', sc.scene || sc.landed]),
    ...MODES[mode].native,
    '--screenshot-every', String(opts.every || sc.every), '--screenshot-dir', dir,
    '--screenshot-last-tick', String(opts.ticks || sc.ticks)];
  if (script) a.push('--pad-script', script);
  if (sc.coins) a.push('--cheat-coins', String(sc.coins));
  if (sc.record) a.push('--play-record', sc.record.join(':'));
  for (const f of sc.flags || []) a.push('--set-flag', '0x' + f.toString(16));
  if (sc.warp) a.push('--key-script', `${sc.warp.tick}:Ctrl+${sc.warp.key}`);
  if (sc.lgsfPath) a.push('--resume-save', sc.lgsfPath);
  if (sc.boot) a.push('--boot-ui');
  const env = { ...process.env, LEGAIA_SWEEP_TRACE: '1', LEGAIA_CAPTURE_NO_PRESENT: '1', LEGAIA_AUDIO_DETACHED: '1', LEGAIA_DIAG_CAST_PACE: '1' };
  if (sc.talk) env.LEGAIA_CAPTURE_TALK = `${sc.talk.slot}@${sc.talk.tick}`;
  if (sc.shop) env.LEGAIA_CAPTURE_SHOP = `${sc.shop.idx}@${sc.shop.tick}`;
  if (sc.prize) env.LEGAIA_SEAT_PRIZE = `${sc.prize.tick}:${sc.prize.block}`;
  if (sc.bakaSecret) env.LEGAIA_SEAT_BAKA_SECRET = String(sc.bakaSecret);
  if (sc.seat) env.LEGAIA_SEAT = sc.seat.join(',');
  if (sc.psxAt) env.LEGAIA_DIAG_PSX_LOOK = sc.psxAt.map(([t, on]) => `${t}:${on ? 'on' : 'off'}`).join(',');
  if (sc.knobs) env.LEGAIA_DIAG_FOLLOW_KNOBS = sc.knobs.join(',');
  if (sc.battle) env.LEGAIA_CAPTURE_BATTLE = [sc.battle, ...(sc.inflight || [])].join(',') + (sc.row !== undefined ? `@${sc.row}` : '');
  if (sc.monsterCast) env.LEGAIA_BATTLE_MONSTER_CAST = `${sc.monsterCast[0]},${sc.monsterCast[1]},p`;
  if (sc.art) env.LEGAIA_DIAG_INFLIGHT_ART = sc.art.join(',');
  if (sc.lgsfPath || sc.viaTown || sc.pack) env.LEGAIA_RNG_SEED = String(sc.seed || CARD_RNG_SEED);
  if (opts.audio) env.LEGAIA_CAPTURE_AUDIO_WAV = path.join(dir, 'mix.wav');
  const cwd = fs.mkdtempSync(path.join(dir, 'cwd-')); /* a clean options file on each run */
  if (MODES[mode].options) fs.writeFileSync(path.join(cwd, 'legaia-options.toml'), MODES[mode].options);
  /* The page's key layout, so a key hint (the cast speed line, the rules screen) names one key on both. */
  fs.writeFileSync(path.join(cwd, 'legaia-input.toml'), '[bindings]\n' + Object.entries(PAGE_KEYS).map(([k, b]) => `"${k}" = "${b}"\n`).join(''));
  const r = spawnSync(engine, a, { env, cwd, encoding: 'utf8', timeout: 1200000 });
  if (r.status !== 0) console.error(`[host-pair] native ${name}/${mode}: exit ${r.status} ${r.signal || ''}\n${(r.stderr || '').slice(-1500)}`);
  return fs.readdirSync(dir).filter((f) => /^tick_\d+\.png$/.test(f)).sort();
}

const traceFrame = (text) => { const m = /^\s*frames?: (\d+),/m.exec(text || ''); return m ? +m[1] : null; };

/* In the page: step, and at each wanted tick hand back the composite and the trace. */
async function pageRun(cfg) {
  const rt = window.__playRuntime;
  const sc = cfg.sc;
  /* A boot scene opens the page's own front end: the rules screen suggests a seed off the clock,
   * and a scripted window off a fixed word, which a clock at zero gives here too. */
  if (sc.boot) Date.now = () => 0;
  /* A scene the picker does not list (the ending vignettes) is entered from town01's. */
  const pick = document.querySelector(`[data-scene="${sc.scene || 'town01'}"]`);
  const btn = pick || document.querySelector('[data-scene="town01"]');
  if (!btn) throw new Error('no scene button ' + sc.scene);
  for (const id of cfg.boxes) { const el = document.getElementById(id); if (!el) throw new Error('no box ' + id); if (!el.checked) el.click(); }
  for (const id of cfg.unboxes) { const el = document.getElementById(id); if (!el) throw new Error('no box ' + id); if (el.checked) el.click(); }
  for (const [id, v] of Object.entries(cfg.selects)) {
    const el = document.getElementById(id); if (!el) throw new Error('no select ' + id);
    el.value = v; el.dispatchEvent(new Event('change', { bubbles: true }));
    if (el.value !== v) throw new Error(`select ${id} refused ${v}`);
  }
  const P = (window.__pair = window.__pair);
  P.vt = 1e6; P.virtual = true;
  /* The window seeds ahead of its scene entry and again after its seeds: this page seeds ahead of
   * the entry that lands where the window does, and again after it. */
  const seedRng = () => { if (sc.lgsfPath || sc.viaTown || sc.pack) { if (!rt.debug_seed_rng(cfg.rngSeed)) throw new Error('rng seed refused'); } };
  if (pick) seedRng();
  /* The window raises `--set-flag` ahead of its scene entry, so this page does too. */
  for (const f of sc.flags || []) { if (!rt.set_system_flag(f, true)) throw new Error('flag refused ' + f); }
  if (sc.boot) window.__playBootNewGame(); else btn.click();
  let view = window.__playView;
  /* The page's own loop stands still: this run steps it. A New Game off the title starts one. */
  const takeView = () => {
    view = window.__playView;
    if (view && (view.raf || !view.paused)) { view.stop(); view.setPaused(true); }
  };
  takeView();
  if (cfg.lxpack) {
    const bin = atob(cfg.lxpack);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    const info = JSON.parse(rt.load_expansion(bytes));
    if (info.errors && info.errors.length) throw new Error('pack refused: ' + info.errors.join('; '));
    seedRng();
    view.enterExpansionMap(sc.pack.map, sc.pack.spawn || '');
  } else if (!pick) { seedRng(); view.enter(sc.scene); }
  if (sc.viaTown || sc.pack) seedRng();
  /* ... and again once it has entered (`seed_debug_story_flags` after `--seed-party`), so a
   * flag the scene's loader consumes - system flag 2, the place-name banner's gate - stays
   * raised on both. */
  for (const f of sc.flags || []) rt.set_system_flag(f, true);
  /* The window's `--play-record`, once the scene is entered. */
  if (sc.record && !rt.debug_play_record(sc.record[0], sc.record[1])) throw new Error('record refused');
  if (sc.seat && !rt.play_debug_seat(sc.seat[0], sc.seat[1])) throw new Error('seat refused');
  /* The native side's LEGAIA_DIAG_FOLLOW_KNOBS: the knobs written raw, every frame. */
  const holdKnobs = () => {
    if (!sc.knobs) return;
    rt.play_camera_set_orbit(sc.knobs[0]);
    rt.play_camera_tilt_by(sc.knobs[1] - rt.play_camera_tilt());
    rt.play_camera_zoom_by(sc.knobs[2] / rt.play_camera_zoom());
  };
  if (cfg.ssaoView) view.renderer.ssaoDebug = true;
  if (cfg.lgsf) {
    const bin = atob(cfg.lgsf);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    rt.import_save(bytes);
    seedRng();
    view.resumeSave();
    seedRng();
  }
  if (sc.coins) rt.cheat_apply('coins', sc.coins, '');
  const send = (type, code) => window.dispatchEvent(new KeyboardEvent(type, { code, key: code, bubbles: true }));
  /* The buttons the script holds on tick n, as the window reads them off its table. */
  let held = new Set();
  const padAt = (n) => {
    const now = new Set();
    for (const [from, to, b] of sc.hold || []) if (n >= from && n <= to) now.add(cfg.key[b]);
    for (const [at, b] of sc.taps || []) if (n === at) now.add(cfg.key[b]);
    for (const k of held) if (!now.has(k)) send('keyup', k);
    for (const k of now) if (!held.has(k)) send('keydown', k);
    held = now;
  };
  const canvas = document.getElementById('play-canvas');
  const syncPx = new Uint8Array(4);
  const comp = document.createElement('canvas');
  comp.width = 320; comp.height = 240;
  const cx = comp.getContext('2d', { willReadFrequently: true });
  const load = (b64) => new Promise((res, rej) => { const i = new Image(); i.onload = () => res(i); i.onerror = rej; i.src = 'data:image/png;base64,' + b64; });
  const out = [];
  /* One tick of the page. A party wipe hands the screen to the page's own title loop (the view
   * stops and `runBootTitle` paints the overlay canvas from requestAnimationFrame, a tick per
   * sixtieth of a second of `performance.now`): from there a step is the clock moved on a tick
   * and one animation frame let through, and the view, whose world the hold left frozen, is not
   * stepped again. */
  const titleLoop = () => canvas.parentNode.classList.contains('pad-band');
  const ticksRun = () => JSON.parse(rt.state_json()).ticks || 0;
  /* Answers how many ticks the step ran: more than one only while a cast runs at double speed
   * or skips, where the window's counter runs on by as many. */
  const stepPage = async () => {
    P.vt += 1000 / 60;
    if (titleLoop()) {
      await new Promise((res) => requestAnimationFrame(res));
      takeView();
      return 1;
    }
    const before = cfg.paced ? ticksRun() : 0;
    view.step();
    view._frame();
    return cfg.paced ? Math.max(1, ticksRun() - before) : 1;
  };
  const wanted = new Set(cfg.ticks.map((t) => t - 1)); /* the page's step n ends on world frame n + 1 */
  const last = Math.max(...cfg.ticks) - 1;
  const missed = [];
  for (let n = 0, ran = 1; n <= last; n += ran) {
    ran = 1;
    for (const [t, on] of sc.psxAt || []) {
      const box = document.getElementById('play-psx-render');
      if (t === n + 1 && box.checked !== on) box.click();
    }
    if (sc.battle === n + 1) {
      if (sc.art && !rt.debug_seed_inflight_art(...sc.art)) throw new Error('art refused');
      if (sc.inflight) rt.debug_seed_inflight_cast(...sc.inflight);
      if (sc.monsterCast) rt.debug_seed_monster_cast(sc.monsterCast[0], sc.monsterCast[1], true);
      if (!rt.debug_force_battle(sc.row !== undefined ? sc.row : -1) && sc.row !== undefined) throw new Error('battle row refused ' + sc.row);
    }
    if (sc.talk && sc.talk.tick === n + 1) rt.debug_talk_to_placement(sc.talk.slot);
    if (sc.shop && sc.shop.tick === n + 1) rt.debug_arm_scene_shop(sc.shop.idx);
    if (sc.prize && sc.prize.tick === n + 1 && !rt.debug_arm_prize_exchange(sc.prize.block)) throw new Error('prize counter refused');
    if (sc.bakaSecret === n + 1 && !rt.debug_seat_baka_secret()) throw new Error('no duel for the secret challenger');
    if (sc.warp && sc.warp.tick === n + 1) {
      if (sc.warp.sub === 0) rt.play_fishing_start(); else rt.play_mg_debug_warp(sc.warp.sub);
    }
    holdKnobs();
    padAt(n + 1); /* the native script names the world frame the tick ends on, and step n ends on n + 1 */
    ran = await stepPage();
    if (cfg.audio) {
      /* A step takes no wall time here, so a voice clip the tick asked for has its sectors read
       * before the tick's sound is taken, as they would be within the frame on a page that runs. */
      for (let k = 0; k < 400 && JSON.parse(rt.play_xa_stage_requests_json()).length; k++) {
        view._serveXaStage(rt);
        await new Promise((res) => setTimeout(res, 2));
      }
      /* One display step is 1/60 s of sound however many ticks the cast speed controls ran in it,
       * as an output device takes it and as the window records it (`record_capture_audio`). */
      window.__pairMix.pull(735);
      /* The player looks away: the tab hidden, or the window unfocused under *Pause when not
       * focused*. The game stands still and so must its sound, which picks up on the same sample:
       * what the output plays meanwhile is silence, and the mix kept on either side of it is the
       * window's, which never looked away. */
      for (const [at, ticks, how] of sc.away || []) {
        if (at !== n + 1) continue;
        const leave = (gone) => {
          if (how === 'blur') { rt.set_pause_on_focus_loss(true); window.dispatchEvent(new Event(gone ? 'blur' : 'focus')); return; }
          Object.defineProperty(document, 'hidden', { configurable: true, get: () => gone });
          document.dispatchEvent(new Event('visibilitychange'));
        };
        leave(true);
        const peak = window.__pairMix.pull(ticks * 735, false);
        leave(false);
        if (peak > 0) throw new Error(`the page sounds while ${how} at tick ${at}, peak ${peak}`);
      }
    }
    /* The tick the step ended on, and the native frames it ran past. */
    for (let k = n; k < n + ran - 1; k++) if (wanted.has(k)) missed.push(k + 1);
    const at = n + ran - 1;
    if (wanted.has(at)) {
      const o = document.getElementById('play-menu-canvas');
      /* The page's picture: the GL canvas, what stacks on it, at the GL canvas's own size.
       * The run's first native frame does not fix it: the slot machine's PSX frame is
       * 640 x 240 on both hosts while the scene's is 320 x 240, and a copy drawn
       * nearest-neighbour at the first frame's size dropped every other column of the
       * 640-wide display that the native frame then averaged down to the compare size,
       * so every edge of the machine read as a difference. */
      const page = document.createElement('canvas');
      page.width = canvas.width || cfg.size[0]; page.height = canvas.height || cfg.size[1];
      const pc = page.getContext('2d');
      pc.imageSmoothingEnabled = false;
      /* A finish and a read of the drawing buffer ahead of the copy. On a real GPU (ANGLE over
       * an NVIDIA driver) a multisampled canvas copied straight after its draws comes back
       * black on a share of frames, one in three in a fight, while the buffer itself holds the
       * frame and a display shows it. Nothing the page left bound or masked (the state at the
       * end of a black frame is the default one), and no frame without multisampling does it. */
      const syncGl = view && canvas.getContext('webgl2');
      if (syncGl) { syncGl.finish(); syncGl.readPixels(0, 0, 1, 1, syncGl.RGBA, syncGl.UNSIGNED_BYTE, syncPx); }
      pc.drawImage(canvas, 0, 0, page.width, page.height);
      /* Every layer stacked over it, in stacking order: the menu overlay and a minigame's hub layer. */
      const layers = [...canvas.parentNode.querySelectorAll('canvas')];
      const shown = (c) => !c.hidden && c.style.visibility !== 'hidden' && c.style.display !== 'none';
      /* While the presenting canvas is up it covers the menu overlay, which that frame already
       * holds: stacking it again doubled the alpha of a fading line. */
      const presented = layers.some((c) => c.dataset.displayFilter && shown(c));
      for (const c of layers) {
        if (presented && view && c === view.menuOverlay) continue;
        /* A frame that composites its layers into GL hides their canvases by visibility. The display
         * filter's canvas is the frame as shown, not a layer of it: a PSX frame between two whole
         * scales is magnified through it, which mixed neighbouring columns of a 640-wide one. */
        if (c !== canvas && !c.dataset.displayFilter && shown(c)) pc.drawImage(c, 0, 0, page.width, page.height);
      }
      const trace = rt.debug_host_trace_text();
      const nativeB64 = await window.__pairNative(at + 1);
      const img = await load(nativeB64);
      cx.imageSmoothingEnabled = true; cx.imageSmoothingQuality = 'high';
      cx.drawImage(img, 0, 0, 320, 240);
      const na = cx.getImageData(0, 0, 320, 240).data;
      cx.drawImage(page, 0, 0, 320, 240);
      const pa = cx.getImageData(0, 0, 320, 240).data;
      let off = 0, sum = 0, x0 = 320, y0 = 240, x1 = -1, y1 = -1;
      for (let i = 0, p = 0; i < na.length; i += 4, p++) {
        const d = Math.max(Math.abs(na[i] - pa[i]), Math.abs(na[i + 1] - pa[i + 1]), Math.abs(na[i + 2] - pa[i + 2]));
        sum += d;
        if (d > cfg.threshold) {
          off++;
          const x = p % 320, y = (p / 320) | 0;
          if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y;
        }
      }
      const score = off / (320 * 240);
      const titleUp = titleLoop();
      const r = { tick: at + 1, titleUp, score, mean: sum / (320 * 240), box: x1 < 0 ? null : [x0, y0, x1, y1], native: img.width + 'x' + img.height, page: `${canvas.width}x${canvas.height}+${o ? o.width + 'x' + o.height : '-'}`, trace };
      if (score > cfg.report || cfg.keepAll) {
        const d = cx.createImageData(320, 240);
        for (let i = 0; i < na.length; i += 4) {
          const v = Math.max(Math.abs(na[i] - pa[i]), Math.abs(na[i + 1] - pa[i + 1]), Math.abs(na[i + 2] - pa[i + 2]));
          d.data[i] = d.data[i + 1] = d.data[i + 2] = Math.min(255, v * 3); d.data[i + 3] = 255;
        }
        cx.putImageData(d, 0, 0);
        await window.__pairShot(at + 1, 'page', page.toDataURL('image/png'));
        await window.__pairShot(at + 1, 'diff', comp.toDataURL('image/png'));
      }
      out.push(r);
    }
    if ((n % 20) + ran > 19) await new Promise((res) => setTimeout(res, 0));
    if ((n % 300) + ran > 299) await window.__pairProgress(at + 1, last + 1);
  }
  const mix = cfg.audio ? window.__pairMix.base64() : null;
  return { out, missed, mix, audio: JSON.parse(rt.audio_stats_json ? rt.audio_stats_json() : 'null'), stats: rt.state_json() };
}

/* Ahead of the page's own scripts under `--audio`: the output takes its script-processor path at
 * the console's 44.1 kHz on a node of ours, whose callback the run calls once a tick. Nothing
 * reaches a device; the frames are the ones the page would have played. */
function tapPageMix() {
  window.__LEGAIA_AUDIO_PATH = 'script';
  const Ctx = window.AudioContext;
  const nodes = [];
  window.AudioContext = class extends Ctx {
    constructor(o) { super({ ...(o || {}), sampleRate: 44100 }); }
    createScriptProcessor() {
      const node = { onaudioprocess: null, connect: (to) => { node.out = to; }, disconnect: () => undefined };
      nodes.push(node);
      return node;
    }
  };
  const kept = [];
  window.__pairMix = {
    pull(frames, keep = true) {
      const ch = [new Float32Array(frames), new Float32Array(frames)];
      const live = nodes.filter((n) => n.onaudioprocess);
      const node = live[live.length - 1];
      if (node) node.onaudioprocess({ outputBuffer: { length: frames, copyToChannel: (src, i) => ch[i].set(src) } });
      const pcm = new Int16Array(frames * 2);
      /* The page's volume is the gain node behind the mix; the window scales its own samples. */
      const gain = (node && node.out && node.out.gain ? node.out.gain.value : 1) * 32767;
      for (let i = 0; i < frames; i++) { pcm[i * 2] = Math.round(ch[0][i] * gain); pcm[i * 2 + 1] = Math.round(ch[1][i] * gain); }
      if (keep) kept.push(pcm);
      return pcm.reduce((m, v) => Math.max(m, Math.abs(v)), 0);
    },
    base64() {
      let s = '';
      for (const p of kept) { const b = new Uint8Array(p.buffer); for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode.apply(null, b.subarray(i, i + 0x8000)); }
      return btoa(s);
    },
  };
}

/* The two mixes tick by tick. The window's recorder pulls from its first redraw on, so the page's
 * may stand a whole number of ticks off it: the shift (a few ticks at most) under which the most
 * ticks are equal is taken, and named. */
function mixDiff(wav, page) {
  const a = new Int16Array(wav.buffer.slice(wav.byteOffset + 44, wav.byteOffset + wav.length - (wav.length - 44) % 4));
  const b = new Int16Array(page.buffer.slice(page.byteOffset, page.byteOffset + page.length));
  const T = 735 * 2;
  const tick = (x, n) => (n < 0 ? null : x.subarray(n * T, n * T + T));
  const peak = (p, q) => { let m = 0; for (let i = 0; i < T; i++) m = Math.max(m, Math.abs(p[i] - q[i])); return m; };
  const run = (shift) => {
    const off = []; let loud = 0, n = 0, worst = 0;
    for (let t = Math.max(0, -shift); (t + 1) * T <= a.length && (t + shift + 1) * T <= b.length; t++, n++) {
      const p = tick(a, t), q = tick(b, t + shift);
      if (p.some((v) => v !== 0) || q.some((v) => v !== 0)) loud++;
      const d = peak(p, q);
      if (d > 1) { off.push(t); /* one unit is the two volumes' rounding */ worst = Math.max(worst, d); }
    }
    return { shift, n, loud, off, worst };
  };
  let best = null;
  for (let s = -4; s <= 4; s++) { const r = run(s); if (!best || r.off.length < best.off.length || (r.off.length === best.off.length && Math.abs(r.shift) < Math.abs(best.shift))) best = r; }
  return best;
}

function traceDiff(a, b) {
  const la = (a || '').split('\n'), lb = (b || '').split('\n');
  const diffs = [];
  for (let i = 0; i < Math.max(la.length, lb.length); i++) {
    if (la[i] !== lb[i]) diffs.push(`${(la[i] || '').trim().slice(0, 300)}  |  ${(lb[i] || '').trim().slice(0, 300)}`);
  }
  return diffs;
}

/* The page lands a retail card save and writes it back as LGSF: what both hosts then resume. */
async function cardToLgsf(browser, port, sc, file) {
  const cardPath = path.join(REPO, 'saves/library/cards', sc.card);
  const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
  const page = await context.newPage();
  await page.goto(`http://127.0.0.1:${port}/play.html`);
  await (await page.$('input[type=file]')).setInputFiles(process.env.LEGAIA_DISC_BIN);
  await page.waitForFunction(() => !!window.__playRuntime, null, { timeout: 300000 });
  const r = await page.evaluate(async ({ b64, block }) => {
    const rt = window.__playRuntime;
    document.querySelector('[data-scene="town01"]').click();
    const view = window.__playView;
    view.stop();
    view.setPaused(true);
    const bin = atob(b64);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    const sum = JSON.parse(rt.import_card_save(bytes, block));
    const land = view.resumeSave();
    view.step(); view._frame();
    const out = rt.export_save();
    let s = '';
    for (let i = 0; i < out.length; i += 0x8000) s += String.fromCharCode.apply(null, out.subarray(i, i + 0x8000));
    return { lgsf: btoa(s), scene: land.scene, sum };
  }, { b64: fs.readFileSync(cardPath).toString('base64'), block: sc.block });
  await context.close();
  fs.writeFileSync(file, Buffer.from(r.lgsf, 'base64'));
  return r;
}

/* The escape clock's four words in a card image's block, and the block's checksum over them
 * (`legaia_save::card::write_retail_escape_clock`, `restamp_sc_block_checksum`). */
function armClock(card, block, [duration, threshold, flags]) {
  const sc = card.subarray(block * 0x2000, (block + 1) * 0x2000);
  for (const [at, word] of [[0x460, duration], [0x478, duration], [0x47c, threshold], [0x480, flags]]) sc.writeUInt32LE(word, at);
  let sum = 0;
  for (let i = 0; i < 0x1ffc; i += 4) sum = (sum + sc.readUInt32LE(i)) >>> 0;
  sc.writeUInt32LE(sum, 0x1ffc);
  return card;
}

/* A save with run rules and a bag: the page stands a New Game on its rules screen (or lands a
 * retail card's block, `card` and `block`, with `clock` armed in it), takes it to `sc.make.scene`, cheats the bag in and writes the LGSF both hosts then resume. */
const cardImage = (make) => {
  const card = fs.readFileSync(path.join(REPO, 'saves/library/cards', make.card));
  return make.clock ? armClock(card, make.block, make.clock) : card;
};
async function makeLgsf(browser, port, sc, file) {
  const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
  const page = await context.newPage();
  await page.goto(`http://127.0.0.1:${port}/play.html`);
  await (await page.$('input[type=file]')).setInputFiles(process.env.LEGAIA_DISC_BIN);
  await page.waitForFunction(() => !!window.__playRuntime, null, { timeout: 300000 });
  const b64 = await page.evaluate(({ make, pad, key, card }) => {
    const rt = window.__playRuntime;
    /* The button starts the view; its scene is left for the rules' own New Game. */
    document.querySelector(`[data-scene="${make.scene}"]`).click();
    const view = window.__playView;
    view.stop();
    view.setPaused(true);
    if (card) {
      rt.import_card_save(Uint8Array.from(atob(card), (c) => c.charCodeAt(0)), make.block);
      view.resumeSave();
    } else {
      if (!rt.play_run_rules_open()) throw new Error('no rules screen');
      for (const b of make.rules) { rt.play_run_rules_step(pad[b], pad[b]); rt.play_run_rules_step(0, 0); }
      let step = rt.play_run_rules_button(true);
      if (step !== 'start') step = rt.play_run_rules_step(pad.Cross, pad.Cross);
      if (step !== 'start') throw new Error('the rules did not begin: ' + step);
      rt.play_new_game();
      rt.play_abandon_opening_chain();
    }
    view.enter(make.scene);
    if (!rt.debug_seed_rng(0x12345678)) throw new Error('rng seed refused');
    /* The run's own values (the page's rows change the run in play), saved with it. */
    for (const [fn, v] of make.run || []) rt[fn](v);
    for (const [key, n, text] of make.cheats || []) rt.cheat_apply(key, n, text || '');
    const taps = new Map(make.taps || []);
    const send = (type, code) => window.dispatchEvent(new KeyboardEvent(type, { code, key: code, bubbles: true }));
    const last = Math.max(90, ...taps.keys()) + 60; /* the arrival's hold, then the presses */
    for (let i = 0; i < last; i++) {
      const k = taps.get(i);
      if (k) send('keydown', key[k]);
      view.step(); view._frame();
      if (k) send('keyup', key[k]);
    }
    const out = rt.export_save();
    let s = '';
    for (let i = 0; i < out.length; i += 0x8000) s += String.fromCharCode.apply(null, out.subarray(i, i + 0x8000));
    return btoa(s);
  }, { make: sc.make, pad: PAD_BIT, key: KEY, card: sc.make.card && cardImage(sc.make).toString('base64') });
  await context.close();
  fs.writeFileSync(file, Buffer.from(b64, 'base64'));
}

async function main() {
  const site = path.resolve(arg('site', path.join(REPO, 'site')));
  const engine = path.resolve(arg('engine', path.join(REPO, 'target/release-test/legaia-engine')));
  const out = path.resolve(arg('out', 'host-pair-out'));
  if (!process.env.LEGAIA_DISC_BIN || !fs.existsSync(process.env.LEGAIA_DISC_BIN) || !playBundle(site) || !fs.existsSync(engine)) {
    console.log('[skip] host-pair needs LEGAIA_DISC_BIN, a built play bundle and legaia-engine');
    return;
  }
  const names = arg('scene') ? arg('scene').split(',') : Object.keys(SCENES);
  const modes = arg('mode') ? arg('mode').split(',') : ['retail'];
  const opts = { every: +arg('every', 0), ticks: +arg('ticks', 0), threshold: +arg('threshold', 32), report: +arg('report', 0.01), from: +arg('from', 0), audio: !!arg('audio'), keepAll: !!arg('keep-all') };
  const { port, stop } = await serveSite(site);
  const browser = await launchChromium({ gl: arg('gl', 'swiftshader'), vsync: false });
  const lines = [];
  for (const name of names) for (const mode of modes) {
    const sc = SCENES[name] || sceneByShape(name);
    if (!sc) throw new Error('unknown scene ' + name);
    const dir = path.join(out, `${name}-${mode}`);
    fs.mkdirSync(dir, { recursive: true });
    if (sc.card === 'native') {
      sc.landed = 'town01';
    }
    if (sc.card && !sc.lgsfPath) {
      /* Beside the run, not under native/, which each run clears. */
      sc.lgsfPath = path.join(dir, 'landed.lgsf');
      const c = await cardToLgsf(browser, port, sc, sc.lgsfPath);
      sc.landed = c.scene;
      console.error(`[host-pair] ${name}: ${sc.card} block ${sc.block} lands on ${c.scene}`);
    }
    if (sc.make && !sc.lgsfPath) {
      const file = path.join(dir, 'made.lgsf');
      await makeLgsf(browser, port, sc, file);
      Object.assign(sc, { lgsfPath: file, landed: sc.make.scene });
    }
    console.error(`[host-pair] ${name}/${mode}: native`);
    const shots = nativeRun(engine, name, sc, mode, path.join(dir, 'native'), opts);
    if (!shots.length) { lines.push(`${name}/${mode}: NO NATIVE FRAMES`); continue; }
    /* `--from n` pairs only the native frames from tick n on (the page still steps from 0). */
    const ticks = shots.map((f) => +/\d+/.exec(f)[0]).filter((t) => t >= opts.from);
    const first = fs.readFileSync(path.join(dir, 'native', shots[0]));
    const size = [first.readUInt32BE(16), first.readUInt32BE(20)];
    console.error(`[host-pair] ${name}/${mode}: ${ticks.length} native frames ${size.join('x')}, page`);
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
    /* `--page-init <js>`: a script the page runs ahead of its own, for a switch an
     * experiment reads off `window` (a pass drawn another way on the page alone). */
    if (arg('page-init')) await context.addInitScript(String(arg('page-init')));
    const page = await context.newPage();
    const problems = [];
    page.on('pageerror', (e) => problems.push('page error: ' + e.message));
    await page.exposeFunction('__pairNative', (t) => fs.readFileSync(path.join(dir, 'native', `tick_${String(t).padStart(5, '0')}.png`)).toString('base64'));
    /* The page draws every tick, paired or not (a frame can read the one before it), and the
     * software rasteriser takes a third of a second over an enhanced battle frame: a long scene
     * is quiet for many minutes, so it says how far it is. */
    const pageStart = Date.now();
    await page.exposeFunction('__pairProgress', (n, of) => console.error(`[host-pair] ${name}/${mode}: page tick ${n}/${of}, ${((Date.now() - pageStart) / 1000).toFixed(0)} s`));
    await page.exposeFunction('__pairShot', (t, kind, url) => fs.writeFileSync(path.join(dir, `${String(t).padStart(5, '0')}-${kind}.png`), Buffer.from(url.split(',')[1], 'base64')));
    await page.addInitScript((noMsaa) => {
      const P = (window.__pair = { virtual: false, vt: 0 });
      const real = performance.now.bind(performance);
      performance.now = () => (P.virtual ? P.vt : real());
      const get = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (kind, attrs) {
        return get.call(this, kind, /^webgl/.test(kind) ? { ...attrs, preserveDrawingBuffer: true, ...(noMsaa ? { antialias: false } : {}) } : (kind === '2d' ? { ...attrs, willReadFrequently: true } : attrs));
      };
    }, !arg('msaa'));
    if (opts.audio) await page.addInitScript(tapPageMix);
    await page.goto(`http://127.0.0.1:${port}/play.html${MODES[mode].query ? '?' + MODES[mode].query : ''}`);
    await (await page.$('input[type=file]')).setInputFiles(process.env.LEGAIA_DISC_BIN);
    await page.waitForFunction(() => !!window.__playRuntime, null, { timeout: 300000 });
    await page.waitForFunction(() => window.__playDisc && (window.__playDisc.fillMs !== undefined || !window.__playDisc.startFill), null, { timeout: 120000 });
    const lgsf = sc.lgsfPath ? fs.readFileSync(sc.lgsfPath).toString('base64') : null;
    let lxpack = null;
    if (sc.pack) {
      const bundle = path.join(dir, 'pack.lxpack');
      const asset = assetBin(engine);
      const b = asset && spawnSync(asset, ['expansion', 'bundle', '--out', bundle, sc.pack.dir], { encoding: 'utf8' });
      if (!b || b.error || b.status !== 0) {
        /* One scene's missing tool is that scene's line, not the end of the sweep. */
        const why = !b ? `no \`asset\` binary beside ${engine} or under target/ (cargo build -p legaia-asset --bin asset)`
          : b.error ? `${asset}: ${b.error.message}` : `${asset} exit ${b.status}: ${(b.stderr || '').slice(-600)}`;
        await context.close();
        lines.push(`${name}/${mode}: NOT RUN, the pack bundle failed: ${why}`);
        console.log(lines[lines.length - 1]);
        continue;
      }
      lxpack = fs.readFileSync(bundle).toString('base64');
    }
    const r = await page.evaluate(pageRun, { audio: opts.audio, lgsf, lxpack, sc, ticks, paced: !!sc.battle, boxes: MODES[mode].boxes, unboxes: MODES[mode].unboxes || [], selects: MODES[mode].selects || {}, ssaoView: !!process.env.LEGAIA_SSAO_VIEW, key: KEY, rngSeed: sc.seed || CARD_RNG_SEED, size, threshold: opts.threshold, report: opts.report, keepAll: opts.keepAll });
    await context.close();
    let worst = null, sum = 0, offFrames = 0, firstTrace = null, traceOff = 0;
    let titleFrames = 0;
    let reached = [!sc.reach, !sc.reach];
    const rows = [];
    for (const f of r.out) {
      const nt = fs.readFileSync(path.join(dir, 'native', `tick_${String(f.tick).padStart(5, '0')}.trace`), 'utf8');
      if (sc.reach) reached = [reached[0] || sc.reach.re.test(nt), reached[1] || sc.reach.re.test(f.trace)];
      /* A card landing, or a scene the picker does not list, enters from the page's
       * running scene first, so the audio record starts a command apart and the pad
       * pump's vsync count and repeat phase run on from that scene; those fields say
       * only that. */
      /* Under the page's title the world's pad record stands still: the page steps its front
       * end from its own loop, outside `BootSession::claim_tick`, where the window's boot UI is
       * a host-held screen of it and pumps the pad on every tick. Nothing reads the record
       * there; the line says only that, and the summary counts the frames it was dropped on. */
      if (f.titleUp) titleFrames++;
      const d = traceDiff(nt, f.trace).filter((l) => !(f.titleUp && /^pad_pump:/.test(l)))
        .filter((l) => !(sc.card || sc.make || sc.viaTown || sc.pack) || !/^audio_recent|^pad_pump:|^seat_edges:|^\d+,\s+\|\s+\d+,$|^\d{10,},\s+\|\s+\d{10,},$/.test(l));
      fs.writeFileSync(path.join(dir, `${String(f.tick).padStart(5, '0')}-page.trace`), f.trace);
      if (d.length) { traceOff++; if (!firstTrace) firstTrace = { tick: f.tick, d }; }
      sum += f.score;
      if (f.score > opts.report) offFrames++;
      if (!worst || f.score > worst.score) worst = f;
      rows.push(`${f.tick}\tframe ${traceFrame(nt)}/${traceFrame(f.trace)}\tpix ${(f.score * 100).toFixed(2)}%\tmean ${f.mean.toFixed(2)}\tbox ${f.box ? f.box.join(',') : '-'}\ttrace ${d.length}`);
    }
    fs.writeFileSync(path.join(dir, 'frames.tsv'), rows.join('\n') + '\n');
    const say = `${name}/${mode}: ${r.out.length} pairs (native ${r.out[0]?.native}, page ${r.out[0]?.page}); mean ${(100 * sum / r.out.length).toFixed(2)}% off, ${offFrames} over ${(opts.report * 100).toFixed(1)}%, worst tick ${worst?.tick} ${(100 * (worst?.score || 0)).toFixed(2)}%; trace differs on ${traceOff}${firstTrace ? `, first tick ${firstTrace.tick}: ${firstTrace.d.slice(0, 4).join(' ;; ')}` : ''}${titleFrames ? `; ${titleFrames} frames under the page's title (pad_pump not compared)` : ''}${r.missed.length ? `; ${r.missed.length} native frames inside a page step, first ${r.missed[0]}` : ''}${problems.length ? '; ' + problems.join('; ') : ''}${reached[0] && reached[1] ? '' : `; VACUOUS: ${sc.reach.what} never seen ${reached[0] ? 'on the page' : reached[1] ? 'in the window' : 'on either host'}`}`;
    console.log(say);
    lines.push(say);
    if (opts.audio) {
      const wavPath = path.join(dir, 'native', 'mix.wav');
      const pcm = Buffer.from(r.mix, 'base64');
      let heard = 'the window wrote no mix';
      if (fs.existsSync(wavPath)) {
        const wav = fs.readFileSync(wavPath);
        fs.writeFileSync(path.join(dir, 'page-mix.wav'), Buffer.concat([wav.subarray(0, 40), Buffer.from(new Uint32Array([pcm.length]).buffer), pcm]));
        const m = mixDiff(wav, pcm);
        heard = `${m.n} ticks, ${m.loud} with sound, ${m.off.length} differ` +
          (m.off.length ? `, first at tick ${m.off[0] + 1}, peak ${m.worst} (${m.off.slice(0, 12).map((t) => t + 1).join(' ')}${m.off.length > 12 ? ' ...' : ''})` : '') +
          (m.shift ? `, page ${m.shift} ticks on` : '') + `; page output ${r.audio ? r.audio.path : 'closed'}`;
      }
      const line = `${name}/${mode}: mix ${heard}`;
      console.log(line);
      lines.push(line);
    }
  }
  await browser.close();
  stop();
  fs.mkdirSync(out, { recursive: true });
  fs.writeFileSync(path.join(out, 'summary.txt'), lines.join('\n') + '\n');
}

main().catch((e) => { console.error(e); process.exit(1); });
