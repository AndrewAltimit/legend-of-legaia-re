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

#[test]
fn a_press_between_two_frames_is_a_press_of_its_own() {
    let js = concat!(env!("CARGO_MANIFEST_DIR"), "/../../site/js/");
    let Ok(run) = Command::new("node").args(["-e", SCRIPT, js]).output() else {
        eprintln!("[skip] no node");
        return;
    };
    let out = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(
        run.status.success(),
        "{out}{}",
        String::from_utf8_lossy(&run.stderr)
    );
    // Each call's `edge/pad`; the idle one ran no tick, so its press is offered again.
    assert_eq!(
        out.lines().collect::<Vec<_>>(),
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
