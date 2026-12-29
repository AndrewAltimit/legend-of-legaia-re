//! The browser's copy of the visitor's disc (`site/js/rom-cache.js`) over a
//! stub database and page: which pick reaches the page, which one the browser
//! keeps, and what is left after a file that is no disc of the game.
//!
//! Runs the page's script under `node`; skips (and passes) without one.

use std::process::Command;

/// `page(opts)` opens a page over the browser's one database. `pick(name)`
/// chooses a file on it; `state()` is `kept disc | discs handed to the page |
/// the line under the input`. A name on `bad` is no disc of the game, and one
/// on `refused` is a disc the page's own loader turns down (on `emptied` too,
/// one it turns down after it has let go of the disc before it).
const PRELUDE: &str = r#"
const fs = require('fs'), vm = require('vm');
const code = fs.readFileSync(process.argv[1], 'utf8');
const rows = new Map(), events = [], delays = [], loads = [];
/* The scripts' own clock, so that a busy machine reorders nothing. */
let now = 0, due = [];
const later = (f, ms) => due.push({ at: now + ms, f });
const settle = () => new Promise((r) => setImmediate(r));
async function wait(ms = 25) {
  const end = now + ms;
  for (await settle(); ; await settle()) {
    const next = due.filter((d) => d.at <= end).sort((a, b) => a.at - b.at)[0];
    if (!next) break;
    due = due.filter((d) => d !== next);
    now = Math.max(now, next.at);
    next.f();
  }
  now = end;
}
const sleep = (ms) => new Promise((r) => later(r, ms));
class Blob {
  constructor(parts, o = {}) { this.size = parts.join('').length; this.type = o.type || ''; }
  slice() { return this; }
  async arrayBuffer() { return new ArrayBuffer(0); }
}
class File extends Blob { constructor(parts, name, o) { super(parts, o); this.name = name; } }
const indexedDB = { open() {
  const req = {};
  const db = { objectStoreNames: { contains: () => true }, close() {}, transaction() {
    const t = { objectStore: () => ({
      put: (v, k) => { rows.set(k, v); return done(); },
      get: (k) => done(rows.get(k)),
      delete: (k) => { rows.delete(k); return done(); },
    }) };
    function done(result) {
      const r = { result };
      later(() => { if (r.onsuccess) r.onsuccess(); t.oncomplete(); }, 1);
      return r;
    }
    return t;
  } };
  later(() => { req.result = db; req.onsuccess(); }, 1);
  return req;
} };
function el(tag) {
  return { tag, style: {}, children: [], hidden: false, text: '', on: {},
    classList: { toggle() {} }, setAttribute() {}, insertAdjacentElement(_, e) { below.push(e); },
    appendChild(c) { this.children.push(c); }, addEventListener(n, f) { this.on[n] = f; },
    get textContent() { return this.text + this.children.map((c) => c.textContent).join(''); },
    set textContent(t) { this.text = t; this.children = []; } };
}
let below = [];
const bad = new Set(), refused = new Set(), emptied = new Set();
const file = (name) => new File([name], name);
function page(opts = {}) {
  below = [];
  const mine = below, given = [];
  let busy = false;
  const window = { dispatchEvent: (e) => events.push(e.detail ? e.detail.name : 'none'),
    LegaiaWasm: { load: async () => { await sleep(delays.shift() || 0); return {
      disc_problem_head_len: () => 16,
      disc_image_problem: (name) => bad.has(name) ? 'It is no disc.' : '' }; } } };
  const document = { getElementById: () => null, head: el('head'), createElement: el,
    createTextNode: (t) => ({ textContent: t }) };
  vm.runInContext(code, vm.createContext({ window, document, indexedDB, Blob, File, Promise, Uint8Array,
    CustomEvent: class { constructor(_, o) { this.detail = o.detail; } }, console: { warn() {} } }));
  const input = el('input');
  input.files = [];
  window.RomCache.attach(input, { ...opts, onLoad: async (src) => {
    given.push(busy ? src.name + ' over another' : src.name);
    busy = true;
    await sleep(loads.shift() || 0);
    busy = false;
    return { rejected: refused.has(src.name), emptied: emptied.has(src.name) };
  } });
  return { given, input, cache: window.RomCache, chip: mine[0],
    pick(name) { input.files = [file(name)]; input.value = name; input.on.change(); },
    state() {
      const kept = rows.get('current');
      const note = mine.find((e) => e.tag === 'p' && !e.hidden);
      return [kept ? kept.name : '-', given.join(','), note ? note.textContent : ''].join(' | ');
    } };
}
"#;

fn run(script: &str) -> Option<Vec<String>> {
    let js = concat!(env!("CARGO_MANIFEST_DIR"), "/../../site/js/rom-cache.js");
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

/// One pick serves the whole site: the next page starts on the kept disc, and
/// picking that same file there does not load it a second time.
#[test]
fn a_picked_disc_is_kept_for_the_next_page_and_loaded_once() {
    let Some(out) = run(r#"
const a = page();
await wait();
a.pick('usa.bin');
await wait(80);
console.log(a.state());
console.log(events.join(','));
const b = page();
await wait(80);
console.log(b.state(), b.chip.textContent);
b.pick('usa.bin');
await wait(80);
console.log(b.state());
b.pick('fr.bin');
await wait(80);
console.log(b.state());
"#)
    else {
        return;
    };
    assert_eq!(
        out,
        [
            "usa.bin | usa.bin | ",
            "usa.bin",
            "usa.bin | usa.bin |  Auto-loaded cached disc: usa.bin (0.0 MB)Forget",
            "usa.bin | usa.bin | ",
            "fr.bin | usa.bin,fr.bin | ",
        ]
    );
}

/// A file that is no disc of the game is refused by name: the disc that was in
/// stays kept and loaded, and the input is emptied so the same file can be
/// picked again.
#[test]
fn a_file_that_is_no_disc_leaves_the_kept_one_alone() {
    let Some(out) = run(r#"
bad.add('notes.bin');
const a = page();
await wait();
a.pick('notes.bin');
await wait(80);
console.log(a.state());
a.pick('usa.bin');
await wait(80);
a.pick('notes.bin');
await wait(80);
console.log(a.state(), JSON.stringify(a.input.value));
const said = [];
const b = page({ onRefused: (src, why) => said.push(src.name + ': ' + why) });
await wait(80);
b.pick('notes.bin');
await wait(80);
console.log(b.state(), said.join());
"#)
    else {
        return;
    };
    assert_eq!(
        out,
        [
            "- |  | notes.bin can't be used. It is no disc.",
            "usa.bin | usa.bin | notes.bin can't be used. It is no disc. \
             The disc you had loaded is still in. \"\"",
            "usa.bin | usa.bin |  notes.bin: It is no disc.",
        ]
    );
}

/// A disc the page's own loader turns down is not kept either: the one before
/// it comes back, whichever of the two orders the page checks in, and with
/// none before it the browser keeps nothing.
#[test]
fn a_disc_the_page_turns_down_puts_the_one_before_back() {
    let Some(out) = run(r#"
refused.add('jp.bin');
for (const check of [true, false]) {
  rows.clear();
  const a = page({ check });
  await wait();
  a.pick('jp.bin');
  await wait(120);
  console.log(a.state());
  a.pick('usa.bin');
  await wait(120);
  a.pick('jp.bin');
  await wait(120);
  console.log(a.state(), a.chip.textContent);
  // The page still holds the first disc, so a pick of it loads nothing.
  a.pick('usa.bin');
  await wait(120);
  console.log(a.state());
}
"#)
    else {
        return;
    };
    let one = [
        "- | jp.bin | ",
        "usa.bin | jp.bin,usa.bin,jp.bin |  Cached disc ready: usa.bin (0.0 MB)Forget",
        "usa.bin | jp.bin,usa.bin,jp.bin | ",
    ];
    assert_eq!(out, [one, one].concat());
}

/// A page that ended its game before it found the new disc unplayable holds no
/// disc at all, so the first one picked again is loaded again.
#[test]
fn a_disc_that_ended_the_game_lets_the_one_before_be_picked_again() {
    let Some(out) = run(r#"
refused.add('jp.bin');
emptied.add('jp.bin');
const a = page({ check: false });
await wait();
a.pick('usa.bin');
await wait(120);
a.pick('jp.bin');
await wait(120);
a.pick('usa.bin');
await wait(120);
console.log(a.state());
"#)
    else {
        return;
    };
    assert_eq!(out, ["usa.bin | usa.bin,jp.bin,usa.bin | "]);
}

/// A page that checks in its own loader (the play page) keeps a disc once the
/// loader has taken it, and `whenStored` waits for the copy to be in.
#[test]
fn an_unchecked_pick_is_kept_once_the_page_has_taken_it() {
    let Some(out) = run(r#"
loads.push(60);
const a = page({ check: false });
await wait();
a.pick('usa.bin');
await wait(40);
console.log(a.state());
await wait(60);
console.log(a.state());
a.cache.put(file('fr.bin'));
let stored = '';
a.cache.whenStored().then(() => { stored = rows.get('current').name; });
await wait(0);
console.log(rows.get('current').name, stored || 'not yet');
await wait();
console.log(rows.get('current').name, stored);
"#)
    else {
        return;
    };
    assert_eq!(
        out,
        [
            "- | usa.bin | ",
            "usa.bin | usa.bin | ",
            "usa.bin not yet",
            "fr.bin fr.bin"
        ]
    );
}

/// The last file picked wins, however long the first one's check runs, and a
/// pick made while the kept disc is still being read is not overtaken by it.
#[test]
fn the_last_pick_wins_over_a_slower_check() {
    let Some(out) = run(r#"
const a = page();
await wait();
delays.push(80);
a.pick('slow.bin');
a.pick('usa.bin');
await wait(200);
console.log(a.state());
delays.push(80);
const b = page();
await wait(10);
b.pick('fr.bin');
await wait(200);
console.log(b.state());
"#)
    else {
        return;
    };
    assert_eq!(out, ["usa.bin | usa.bin | ", "fr.bin | fr.bin | "]);
}

/// A kept file that fails today's check leaves the browser with its reason,
/// and a page's other files (a patch beside a disc) are never kept.
#[test]
fn a_kept_file_that_fails_is_dropped_and_other_files_are_not_kept() {
    let Some(out) = run(r#"
const a = page({ uncached: /\.ppf$/ });
await wait();
a.pick('mod.ppf');
await wait(80);
console.log(a.state());
a.pick('old.bin');
await wait(80);
bad.add('old.bin');
const b = page();
await wait(80);
console.log(b.state());
"#)
    else {
        return;
    };
    assert_eq!(
        out,
        [
            "- | mod.ppf | ",
            "- |  | old.bin can't be used. It is no disc.",
        ]
    );
}

/// Two picks in a row on a page still loading the first: the page gets them one
/// after the other, and only the last is kept.
#[test]
fn a_pick_waits_for_the_load_in_progress() {
    let Some(out) = run(r#"
const a = page({ check: false });
await wait();
loads.push(60);
a.pick('usa.bin');
await wait(20);
a.pick('fr.bin');
await wait(200);
console.log(a.state());
console.log(events.join(','));
"#)
    else {
        return;
    };
    assert_eq!(out, ["fr.bin | usa.bin,fr.bin | ", "fr.bin"]);
}

/// A kept disc the page turns down does not come back on the next visit. A page
/// that loads on a button only says the disc is there, and Forget empties the
/// browser and tells the top bar.
#[test]
fn a_kept_disc_can_be_turned_down_held_ready_or_forgotten() {
    let Some(out) = run(r#"
const a = page();
await wait();
a.pick('jp.bin');
await wait(120);
const b = page({ autoLoad: false });
await wait(80);
console.log(b.state(), b.chip.textContent);
refused.add('jp.bin');
const c = page();
await wait(120);
console.log(c.state(), c.chip.style.display);
c.pick('usa.bin');
await wait(120);
c.chip.children.find((e) => e.tag === 'button').on.click();
await wait(80);
console.log(c.state(), c.chip.style.display, events.pop());
"#)
    else {
        return;
    };
    assert_eq!(
        out,
        [
            "jp.bin |  |  Cached disc ready: jp.bin (0.0 MB)Forget",
            "- | jp.bin |  none",
            "- | jp.bin,usa.bin |  none none",
        ]
    );
}
