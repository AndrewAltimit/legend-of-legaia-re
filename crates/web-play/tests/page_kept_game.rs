//! The play page's copy of the running game (`site/js/play-kept-game.js`)
//! over a stub storage: an ironman run whose party fell leaves no copy, and a
//! copy that did not load is not written over.
//!
//! Runs the page's script under `node`; skips (and passes) without one.

use std::process::Command;

/// A copy's bytes are `[game, run]`; `describe` names the run as the engine's
/// save summary does.
const PRELUDE: &str = r#"
const fs = require('fs'), vm = require('vm');
const store = new Map();
const node = () => ({ children: [], append(...c) { this.children.push(...c); },
  addEventListener(_, f) { this.click = f; }, set textContent(t) { this.children = []; } });
const win = { addEventListener(_, f) { win.hide = f; } };
const ctx = vm.createContext({
  window: win, setInterval() {}, console,
  document: { hidden: false, addEventListener() {}, createElement: node },
  localStorage: { getItem: (k) => store.has(k) ? store.get(k) : null,
    setItem: (k, v) => store.set(k, v), removeItem: (k) => store.delete(k) },
  LegaiaSaves: {
    list: [],
    b64encode: (b) => Array.from(b).join(','),
    b64decode: (s) => s.split(',').map(Number),
    listSessions() { return this.list.map((s) => s.meta); },
    getSession(id) { return this.list.find((s) => s.meta.id === id) || null; },
    putSession(meta, bytes) { const id = 's' + this.list.length;
      this.list.push({ meta: { ...meta, id }, bytes }); return id; },
    deleteSession(id) { this.list = this.list.filter((s) => s.meta.id !== id); },
  },
});
vm.runInContext(fs.readFileSync(process.argv[1], 'utf8'), ctx);
const saves = ctx.LegaiaSaves;
const rt = { copy: [], fallen: '', play_interrupted_copy() { return this.copy; },
  play_fallen_run() { return this.fallen; } };
const el = node();
let land = null;
const kept = win.LegaiaKeptGame.install({ el, runtime: () => rt,
  describe: (b) => ({ place: '', run: b[1] ? 'run' + b[1] : '' }),
  resume: (bytes, landed) => { land = landed; } });
const KEY = win.LegaiaKeptGame.KEY;
const now = () => store.has(KEY) ? JSON.parse(store.get(KEY)).data : 'none';
const hide = () => win.hide();
const aside = () => saves.list.map((s) => s.bytes.join(',')).join(' ');
"#;

fn page(script: &str) -> Option<Vec<String>> {
    let js = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../site/js/play-kept-game.js"
    );
    let script = format!("{PRELUDE}{script}");
    let Ok(run) = Command::new("node").args(["-e", &script, js]).output() else {
        eprintln!("[skip] no node");
        return None;
    };
    let out = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(
        run.status.success(),
        "{out}{}",
        String::from_utf8_lossy(&run.stderr)
    );
    Some(out.lines().map(str::to_owned).collect())
}

#[test]
fn a_fallen_ironman_run_leaves_no_copy() {
    let Some(out) = page(
        r#"
// Run 7 was set aside once, beside another game and another run.
for (const b of [[1, 7], [2, 0], [3, 8]]) saves.putSession({ kind: 'lgsf', name: 'Interrupted game' }, b);
saves.putSession({ kind: 'lgsf', name: 'mine' }, [4, 7]);
rt.copy = [5, 7];
kept.begin();
hide();
console.log(now());
// The party falls; the tab is closed before the title comes back.
rt.copy = []; rt.fallen = 'run7';
hide();
console.log(now());
console.log(aside());
"#,
    ) else {
        return;
    };
    assert_eq!(out, ["5,7", "none", "2,0 3,8 4,7"]);
}

#[test]
fn a_copy_that_did_not_load_is_set_aside_by_the_next_game() {
    let Some(out) = page(
        r#"
rt.copy = [1, 0];
kept.begin();
hide();
// A new page: its game never landed, and the player starts another.
const again = win.LegaiaKeptGame.install({ el, runtime: () => rt,
  describe: () => ({}), resume: (bytes, landed) => { land = landed; } });
again.offer(true);
el.children[1].click();
rt.copy = [2, 0];
again.begin();
hide();
console.log(now());
console.log(aside());
"#,
    ) else {
        return;
    };
    assert_eq!(out, ["2,0", "1,0"]);
}

#[test]
fn a_copy_that_landed_is_the_running_game() {
    let Some(out) = page(
        r#"
store.set(KEY, JSON.stringify({ updated: 0, data: '1,0' }));
kept.offer(true);
el.children[1].click();
land();
rt.copy = [2, 0];
kept.begin();
hide();
console.log(now());
console.log(aside());
"#,
    ) else {
        return;
    };
    assert_eq!(out, ["2,0", ""]);
}
