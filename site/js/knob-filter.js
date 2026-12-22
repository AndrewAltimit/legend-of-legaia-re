/* Filter box over a list of details.knob entries (engine settings pages).
 *
 * A page includes this script and an empty `.knob-find[hidden]` box. Typing
 * keeps the entries whose text holds every word typed, and hides a group
 * heading (h3) with none left. A link to a heading inside a closed entry
 * opens the entry: browsers do that only for an id in the folded part, and
 * the heading is in the summary. */
(function () {
  const knobs = [...document.querySelectorAll('details.knob')];

  function openHash() {
    const id = decodeURIComponent(location.hash.slice(1));
    const el = id && document.getElementById(id);
    const knob = el && el.closest('details.knob');
    if (!knob) return;
    knob.hidden = false;
    knob.open = true;
    el.scrollIntoView();
  }
  window.addEventListener('hashchange', openHash);
  openHash();

  const box = document.querySelector('.knob-find');
  if (!box || !knobs.length) return;
  box.hidden = false;
  const input = box.querySelector('input');
  const count = box.querySelector('output');
  const all = box.querySelector('button');
  const text = new Map(knobs.map((k) => [k, k.textContent.toLowerCase()]));
  const groups = new Map();
  for (const k of knobs) {
    let n = k.previousElementSibling;
    while (n && n.tagName !== 'H3') n = n.previousElementSibling;
    if (n) groups.set(n, (groups.get(n) || []).concat(k));
  }

  function apply() {
    const words = input.value.toLowerCase().split(/\s+/).filter(Boolean);
    let shown = 0;
    for (const k of knobs) {
      k.hidden = !words.every((w) => text.get(k).includes(w));
      if (!k.hidden) shown += 1;
    }
    for (const [h, list] of groups) {
      const empty = words.length > 0 && list.every((k) => k.hidden);
      let n = h;
      while (n && !(n !== h && n.tagName === 'H3')) {
        if (!n.matches('details.knob')) n.hidden = empty;
        n = n.nextElementSibling;
      }
    }
    count.textContent = words.length ? shown + ' of ' + knobs.length + ' settings' : knobs.length + ' settings';
  }
  input.addEventListener('input', apply);
  all.addEventListener('click', () => {
    const open = knobs.some((k) => !k.open);
    for (const k of knobs) k.open = open;
    all.textContent = open ? 'Close all' : 'Open all';
  });
  apply();
})();
