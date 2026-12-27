//! The play page's settings sheet and the controller
//! (`site/js/play-settings-panel.js`): `Select` + `Start` opens it, the game is
//! given no button while it is open, and the button that closes it reaches the
//! game only once it has been let go.
//!
//! Runs the page's script under `node` on a stand-in document; skips (and
//! passes) without one.

use std::process::Command;

const SCRIPT: &str = r#"
const fs = require('fs'), vm = require('vm');
class El {
  constructor(tag) { this.tagName = tag.toUpperCase(); this.kids = []; this.style = {}; this.on = {}; this.isConnected = true;
    this.classList = { add() {}, remove() {} }; }
  append(...els) { for (const e of els) { e.parent = this; this.kids.push(e); } }
  replaceWith(e) { const k = this.parent.kids; k[k.indexOf(this)] = e; e.parent = this.parent; }
  all() { return this.kids.flatMap((k) => [k, ...k.all()]); }
  contains(e) { return this === e || this.all().includes(e); }
  querySelectorAll() { return this.all().filter((e) => ['INPUT', 'SELECT', 'BUTTON', 'SUMMARY'].includes(e.tagName)); }
  matches(sel) { return sel.includes(this.tagName.toLowerCase()); }
  getClientRects() { return [1]; }
  getBoundingClientRect() { return { height: 10 }; }
  setAttribute() {} scrollIntoView() {} focus() {} dispatchEvent() {}
  addEventListener(t, f) { this.on[t] = f; }
  click() { this.clicks = (this.clicks || 0) + 1; if (this.on.click) this.on.click(); }
}
let now = new Set(), last = new Set(), clock = 0;
const win = { addEventListener() {}, legaiaPollGamepad(held, pulse) {
  for (const b of now) { held.add('Gamepad:' + b); if (!last.has(b)) pulse.add('Gamepad:' + b); }
  for (const b of last) if (!now.has(b)) held.delete('Gamepad:' + b);
  last = new Set(now);
  return true;
} };
const document = { createElement: (t) => new El(t), addEventListener() {} };
vm.runInContext(fs.readFileSync(process.argv[1] + 'play-settings-panel.js', 'utf8'), vm.createContext({
  window: win, document, performance: { now: () => clock }, Element: El, Event: class {}, setTimeout() {}, clearTimeout() {}, queueMicrotask() {} }));
const screen = new El('div'), body = new El('div'), part = new El('div');
const a = new El('button'), b = new El('button');
part.append(a, b); body.append(screen, part);
const sheet = win.LegaiaPlaySettings.install({ screen, canvas: new El('canvas'), parts: [part], onToggle() {} });
const held = new Set(), pulse = new Set();
const poll = (...names) => {
  now = new Set(names); pulse.clear(); clock += 16;
  win.legaiaPollGamepad(held, pulse);
  const plain = (s) => [...s].map((k) => k.slice(8)).join('+') || '-';
  console.log((sheet.isOpen() ? 'open ' : 'shut ') + plain(held) + ' ' + plain(pulse));
};
poll('Start'); poll();
poll('L1', 'R1', 'Select'); poll('L1', 'R1', 'Select', 'Start'); poll();
poll('Select'); poll('Select', 'Start');
/* The canvas losing the focus makes the page's poll start over. */
last = new Set(); poll('Select', 'Start'); poll();
poll('Down'); poll(); poll('Cross'); poll();
console.log('clicks ' + (a.clicks || 0) + ' ' + (b.clicks || 0) + ' home ' + body.kids.includes(part));
poll('Circle'); poll('Circle'); poll(); poll('Circle');
console.log('home ' + body.kids.includes(part));
"#;

#[test]
fn the_settings_sheet_takes_the_pad_and_gives_it_back() {
    let js = concat!(env!("CARGO_MANIFEST_DIR"), "/../../site/js/");
    let Ok(run) = Command::new("node").args(["-e", SCRIPT, js]).output() else {
        eprintln!("[skip] no node");
        return;
    };
    let out = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let got: Vec<&str> = out.lines().collect();
    let want = [
        "shut Start Start",
        "shut - -",
        "shut L1+R1+Select L1+R1+Select",
        "shut L1+R1+Select+Start Start",
        "shut - -",
        "shut Select Select",
        "open - -",
        "open - -",
        "open - -",
        "open - -",
        "open - -",
        "open - -",
        "open - -",
        "clicks 0 1 home false",
        "shut - -",
        "shut - -",
        "shut - -",
        "shut Circle Circle",
        "home true",
    ];
    assert_eq!(got, want);
}
