//! The play page's copy of the running game (`site/js/play-kept-game.js`)
//! over a stub storage: two tabs keep a copy each, an ironman run whose party
//! fell leaves none, and a copy that did not load is not written over.
//!
//! Runs the page's script under `node`; skips (and passes) without one.

use std::process::Command;

/// A copy's bytes are `[game, run]`; `describe` names the run as the engine's
/// save summary does. `tab()` opens one more tab of the page over the browser's
/// one storage and one lock manager; `close()` ends it as a crash would.
const PRELUDE: &str = r#"
const fs = require('fs'), vm = require('vm');
const code = fs.readFileSync(process.argv[1], 'utf8');
const store = new Map(), locks = new Map(), tabs = [];
const wait = () => new Promise((r) => setTimeout(r, 5));
const node = () => ({ children: [], hidden: true, append(...c) { this.children.push(...c); },
  addEventListener(_, f) { this.click = f; }, set textContent(t) { this.children = []; this.text = t; } });
const saves = {
  list: [],
  b64encode: (b) => Array.from(b).join(','),
  b64decode: (s) => s.split(',').map(Number),
  listSessions() { return this.list.map((s) => s.meta); },
  getSession(id) { return this.list.find((s) => s.meta.id === id) || null; },
  putSession(meta, bytes) { const id = 's' + this.list.length;
    this.list.push({ meta: { ...meta, id }, bytes }); return id; },
  deleteSession(id) { this.list = this.list.filter((s) => s.meta.id !== id); },
};
function tab({ noLocks } = {}) {
  const t = { on: {}, copy: [], fallen: '', over: 0, el: node(), alive: true, loads: true };
  const told = (key) => { for (const o of tabs) if (o !== t && o.alive) (o.on.storage || (() => {}))({ key }); };
  const manager = {
    async request(name, _, f) {
      if (locks.has(name)) return f(null);
      locks.set(name, t);
      await f({ name });
      locks.delete(name);
    },
    async query() { return { held: [...locks.keys()].map((name) => ({ name })) }; },
  };
  const win = { navigator: noLocks ? {} : { locks: manager }, addEventListener(n, f) { t.on[n] = f; } };
  const ctx = vm.createContext({
    window: win, setInterval() {}, clearInterval() {}, console,
    document: { hidden: false, addEventListener() {}, createElement: node },
    localStorage: { getItem: (k) => store.has(k) ? store.get(k) : null, get length() { return store.size; },
      key: (i) => [...store.keys()][i] ?? null,
      setItem: (k, v) => { store.set(k, v); told(k); }, removeItem: (k) => { store.delete(k); told(k); } },
    LegaiaSaves: saves,
  });
  vm.runInContext(code, ctx);
  t.kept = win.LegaiaKeptGame.install({ el: t.el,
    runtime: () => ({ play_interrupted_copy: () => t.copy, play_fallen_run: () => t.fallen }),
    describe: (b) => ({ place: '', run: b[1] ? 'run' + b[1] : '' }),
    resume: (bytes, landed) => { t.got = bytes.join(','); t.land = landed; return t.loads; },
    fell: () => { t.over++; } });
  t.KEY = win.LegaiaKeptGame.KEY;
  /* The game goes on to `copy`, and its tab is hidden. */
  t.play = async (copy) => { t.copy = copy; t.on.pagehide(); await wait(); };
  t.title = async () => { t.kept.offer(true); await wait(); return t.el.children.length; };
  t.press = async (row, which) => { t.el.children[row].children[which].click(); await wait(); };
  t.close = () => { t.alive = false; for (const [n, o] of locks) if (o === t) locks.delete(n); };
  tabs.push(t);
  return t;
}
const CONTINUE = 1, DISCARD = 2;
const now = () => [...store].filter(([k]) => k.startsWith('legaia.saves.v1.interrupted'))
  .map(([, v]) => JSON.parse(v).data).sort().join(' ') || 'none';
const aside = () => saves.list.map((s) => s.bytes.join(',')).join(' ');
"#;

fn page(script: &str) -> Option<Vec<String>> {
    let js = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../site/js/play-kept-game.js"
    );
    let script = format!("{PRELUDE}(async () => {{{script}}})();");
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
const a = tab();
a.kept.begin();
await a.play([5, 7]);
console.log(now());
// The party falls; the tab is closed before the title comes back.
a.fallen = 'run7';
await a.play([]);
console.log(now());
console.log(aside());
"#,
    ) else {
        return;
    };
    assert_eq!(out, ["5,7", "none", "2,0 3,8 4,7"]);
}

#[test]
fn a_copy_that_did_not_load_is_kept() {
    let Some(out) = page(
        r#"
const a = tab();
a.kept.begin();
await a.play([1, 0]);
a.close();
// A new page: the copy is refused, and stays on offer.
const b = tab();
b.loads = false;
await b.title();
await b.press(0, CONTINUE);
console.log(b.got, b.el.children.length);
// The next one loads but its game never lands, and the player starts another.
b.loads = true;
await b.press(0, CONTINUE);
b.kept.begin();
await wait();
await b.play([2, 0]);
console.log(now());
console.log(aside());
"#,
    ) else {
        return;
    };
    assert_eq!(out, ["1,0 1", "2,0", "1,0"]);
}

#[test]
fn a_copy_that_landed_is_the_running_game() {
    let Some(out) = page(
        r#"
// Stored by a page that knew one copy only.
const b = tab();
store.set(b.KEY, JSON.stringify({ updated: 0, data: '1,0' }));
console.log(await b.title());
await b.press(0, CONTINUE);
b.land();
b.kept.begin();
await b.play([2, 0]);
console.log(now());
console.log(aside());
"#,
    ) else {
        return;
    };
    assert_eq!(out, ["1", "2,0", ""]);
}

#[test]
fn two_tabs_keep_a_copy_each() {
    let Some(out) = page(
        r#"
const a = tab(), b = tab();
a.kept.begin();
await a.play([1, 0]);
// The other tab's title offers no game that is being played.
console.log(await b.title());
b.kept.offer(false);
b.kept.begin();
await b.play([2, 0]);
await a.play([3, 0]);
await b.play([4, 0]);
console.log(now(), '/', aside());
// Both tabs die: both games are on offer, and one is left by choice.
a.close(); b.close();
const c = tab();
console.log(await c.title());
await c.press(1, DISCARD);
console.log(c.el.children.length, now());
"#,
    ) else {
        return;
    };
    assert_eq!(out, ["0", "3,0 4,0 / ", "2", "1 4,0"]);
}

#[test]
fn one_copy_goes_on_in_one_tab() {
    let Some(out) = page(
        r#"
const a = tab();
a.kept.begin();
await a.play([1, 0]);
a.close();
const b = tab(), c = tab();
await b.title(); await c.title();
const late = c.el.children[0].children[CONTINUE];
await b.press(0, CONTINUE);
b.land();
b.kept.begin();
late.click();
await wait();
console.log(b.got, c.got, c.el.children.length);
"#,
    ) else {
        return;
    };
    assert_eq!(out, ["1,0 undefined 0"]);
}

/// Without Web Locks the title cannot tell a running tab from a closed one.
/// Going on from a running tab's copy then makes two games of it.
#[test]
fn a_copy_taken_over_without_locks_loses_no_game() {
    let Some(out) = page(
        r#"
const a = tab({ noLocks: true }), b = tab({ noLocks: true });
a.kept.begin();
await a.play([1, 0]);
await b.title();
await b.press(0, CONTINUE);
b.land();
b.kept.begin();
await a.play([2, 0]);
await b.play([3, 0]);
console.log([now(), aside()].join(' ').trim().split(' ').sort().join(' '));
"#,
    ) else {
        return;
    };
    let kept: Vec<&str> = out[0].split(' ').collect();
    assert!(kept.contains(&"2,0") && kept.contains(&"3,0"), "{out:?}");
}

#[test]
fn a_run_that_fell_in_one_tab_ends_in_the_other() {
    let Some(out) = page(
        r#"
const a = tab(), b = tab();
for (const t of [a, b]) t.kept.begin();
await a.play([1, 7]);
await b.play([2, 7]);
a.fallen = 'run7';
await a.play([]);
console.log(now(), a.over, b.over);
await b.play([3, 7]);
console.log(now(), aside());
// A tab that slept through it writes nothing back either.
const c = tab();
c.kept.begin();
await c.play([4, 7]);
console.log(now(), c.over);
// Another run is not touched.
c.kept.begin();
await c.play([5, 8]);
console.log(now(), c.over);
"#,
    ) else {
        return;
    };
    assert_eq!(out, ["none 0 1", "none ", "none 1", "5,8 1"]);
}
