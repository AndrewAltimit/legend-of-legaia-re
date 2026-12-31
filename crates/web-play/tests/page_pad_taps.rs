//! The play page's pad between two display frames: a button let go and pressed
//! again before the page polls is a press of its own, on the touch pad
//! (`site/js/pad-bindings.js`) and through to the ticks
//! (`PlayView::_frameTicks`), whose readers compare the pad's levels.
//!
//! Runs the page's scripts under `node`; skips (and passes) without one.

use std::process::Command;

const SCRIPT: &str = r#"
const fs = require('fs'), vm = require('vm');
const win = { addEventListener() {}, dispatchEvent() {} };
class PlayView {}
win.PlayView = PlayView;
win.LegaiaUtil = { installMethods(to, from) {
  for (const n of Object.getOwnPropertyNames(from.prototype)) if (n !== 'constructor') to.prototype[n] = from.prototype[n];
} };
const BIT = { 'Gamepad:Cross': 0x4000, KeyZ: 0x4000, 'Gamepad:Up': 0x10 };
const padMaskOf = (keys) => { let m = 0; for (const k of keys) m |= BIT[k] || 0; return m; };
win.LegaiaPlayShared = new Proxy({ padMaskOf }, { get: (o, k) => (k in o ? o[k] : () => 0) });
const document = { readyState: 'loading', addEventListener() {} };
const ctx = vm.createContext({ window: win, document, navigator: {}, console, performance, CustomEvent: class {} });
for (const f of ['pad-bindings.js', 'play-view-frame.js']) {
  vm.runInContext(fs.readFileSync(process.argv[1] + f, 'utf8'), ctx);
}
const seen = [];
const rt = { set_camera_azimuth() {}, play_frame_ticks(steps, edge, pad) {
  seen.push(edge.toString(16) + '/' + pad.toString(16));
  return JSON.stringify({ ticks: steps });
} };
const view = Object.assign(new PlayView(), { held: new Set(), pulse: new Set(), cam: { vp: 1 }, rt, _serveXaStage() {},
  _repack() { this.pad = padMaskOf(this.held) | padMaskOf(this.pulse); }, pad: 0 });
const frame = (steps = 1) => {
  if (win.legaiaPollGamepad(view.held, view.pulse)) view._repack();
  view._frameTicks(rt, steps);
};
const touch = win.legaiaVirtualPad;
const say = (name) => { console.log(name + ': ' + seen.join(' ')); seen.length = 0; };
touch.press('Cross'); frame(); frame(); say('held');
touch.release('Cross'); touch.press('Cross'); frame(); frame(); frame(); say('again');
touch.release('Cross'); frame(); say('up');
touch.press('Cross'); touch.release('Cross'); frame();
touch.press('Cross'); touch.release('Cross'); frame(); frame(); frame(); say('taps');
/* A frame that runs no tick keeps the press for the one that does. */
touch.press('Cross'); touch.release('Cross'); frame(0); frame(); frame(); say('idle');
/* A key, and a second key of one button already held: no new press. */
view.held.add('KeyZ'); view.pulse.add('KeyZ'); view._repack(); frame();
view.pulse.add('KeyZ'); view._repack(); frame(); frame(); say('key');
"#;

/// `script`'s output lines, `None` without a `node`.
fn node(script: &str) -> Option<Vec<String>> {
    let js = concat!(env!("CARGO_MANIFEST_DIR"), "/../../site/js/");
    let Ok(run) = Command::new("node").args(["-e", script, js]).output() else {
        eprintln!("[skip] no node");
        return None;
    };
    let out = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(
        run.status.success(),
        "{out}{}",
        String::from_utf8_lossy(&run.stderr)
    );
    Some(out.lines().map(str::to_string).collect())
}

/// Controllers coming, going and being rebound beside each other. The fold
/// names its bits by standard index.
const PADS: &str = r#"
const fs = require('fs'), vm = require('vm');
const win = { addEventListener() {}, dispatchEvent() {} };
let pads = [];
const navigator = { getGamepads: () => pads };
let look = null, hide = null;
const doc = { readyState: 'loading', hidden: false, addEventListener(name, f) { if (name === 'visibilitychange') hide = f; } };
const setInterval = (f) => { look = f; return 1; }, clearInterval = () => {};
const ctx = vm.createContext({ window: win, document: doc, navigator, console, performance, setInterval, clearInterval, CustomEvent: class {} });
vm.runInContext(fs.readFileSync(process.argv[1] + 'pad-bindings.js', 'utf8'), ctx);
const names = ['Cross', 'Circle', 'Square', 'Triangle'];
win.legaiaAdoptPadBindings({
  pad_bindings_json: () => '{"KeyZ":16384}',
  pad_buttons_json: () => JSON.stringify({ Cross: 1, Circle: 2, Square: 4, Triangle: 8 }),
  gamepad_layout_json: () => JSON.stringify({ buttons: names, stick_dead_zone: 0.5, press_threshold: 0.5 }),
  gamepad_read: (index, std, id, ua, vals) => vals.map((v, i) => (v > 0.5 ? 'Pad' + i : '')).filter(Boolean).join(','),
  gamepad_forget() {},
  gamepad_fold: (std, held) => held.split(',').filter(Boolean).reduce((m, n) => m | (1 << +n.slice(3)), 0),
  stick_dead_zone: () => 50,
});
const pad = (index, ...down) => ({ index, id: 'pad', connected: true, mapping: 'standard', axes: [0, 0],
  buttons: names.map((_, i) => ({ pressed: down.includes(i), value: down.includes(i) ? 1 : 0 })) });
const held = new Set();
const poll = () => { const pulse = new Set(); win.legaiaPollGamepad(held, pulse);
  const s = (x) => [...x].map((k) => k.slice(8)).sort().join('+') || '-'; return s(pulse) + '/' + s(held); };
const say = (name, ...steps) => console.log(name + ': ' + steps.map((p) => { pads = p; return poll(); }).join(' '));
say('hot plug', [], [pad(0)], [pad(0, 0)], [pad(0, 0)], [], [], [pad(0)], [pad(0, 0)]);
say('two pads', [pad(0), pad(1)], [pad(0, 0), pad(1, 1)], [pad(0), pad(1, 1)], [null, pad(1, 1)], [null, pad(1)]);
/* The looks between two polls, run by hand. */
const between = (...steps) => { for (const p of steps) { pads = p; look(); } };
console.log('between: ' + [
  () => { between([pad(0, 0)], [pad(0)]); return poll(); }, poll,
  () => { between([pad(0, 0)]); return poll(); },
  () => { between([pad(0)], [pad(0, 0)]); return poll(); }, poll,
  () => { between([pad(0)], [pad(0, 1)], [pad(0)]); return poll(); }, poll,
  () => { between([pad(0, 1)], [pad(0)]); doc.hidden = true; hide(); doc.hidden = false; return poll(); },
].map((f) => f()).join(' '));
for (const order of [[0, 1], [1, 0]]) {
  const both = (...down) => { const p = [pad(0), pad(1)]; p[order[0]] = pad(order[0], ...down); return p; };
  pads = both(); win.legaiaPadCaptureStart();
  pads = both(3); console.log('bind by pad ' + order[0] + ': ' + win.legaiaPadCapturePoll());
  say('the bind stays out', both(3), both(3), both(), both(3), both());
}
"#;

/// A controller that leaves lets its buttons go, two play side by side, and
/// the button that made a bind stays out of the game until it is let go,
/// whichever controller it is on.
#[test]
fn controllers_come_go_and_rebind_beside_each_other() {
    let Some(out) = node(PADS) else { return };
    assert_eq!(
        out,
        [
            "hot plug: -/- -/- Cross/Cross -/Cross -/- -/- -/- Cross/Cross",
            "two pads: -/- Circle+Cross/Circle+Cross -/Circle -/Circle -/-",
            "between: Cross/Cross -/- Cross/Cross Cross/Cross -/Cross Circle/Circle -/- -/-",
            "bind by pad 0: Pad3",
            "the bind stays out: -/- -/- -/- Triangle/Triangle -/-",
            "bind by pad 1: Pad3",
            "the bind stays out: -/- -/- -/- Triangle/Triangle -/-",
        ]
    );
}

#[test]
fn a_press_between_two_frames_is_a_press_of_its_own() {
    let Some(out) = node(SCRIPT) else { return };
    // Each call's `edge/pad`; the idle one ran no tick, so its press is offered again.
    assert_eq!(
        out,
        [
            "held: 4000/4000 0/4000",
            "again: 0/0 4000/4000 0/4000",
            "up: 0/0",
            "taps: 4000/4000 0/0 4000/4000 0/0",
            "idle: 4000/4000 4000/4000 0/0",
            "key: 4000/4000 0/0 4000/4000",
        ]
    );
}
