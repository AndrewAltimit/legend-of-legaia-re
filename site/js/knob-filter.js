/* Filter box over a list of details.knob entries (engine settings pages, the
 * field VM opcode reference, the kernel differential's findings). An entry too
 * short to fold is a div.knob.
 *
 * A page includes this script and an empty `.knob-find[hidden]` box. Typing
 * keeps the entries whose text holds every word typed, and hides a group with
 * none left: the h3 above the entries, or the whole section when they stand
 * directly under its h2. The box's data-noun names what is counted ("settings"
 * by default). A link to a heading inside a closed entry opens the entry: browsers do that only for an id in the folded part, and
 * the heading is in the summary. */
(function () {
  const knobs = [...document.querySelectorAll('.knob')];

  function openHash() {
    const id = decodeURIComponent(location.hash.slice(1));
    const el = id && document.getElementById(id);
    const knob = el && el.closest('.knob');
    if (!knob) return;
    knob.hidden = false;
    const section = knob.closest('.doc-section');
    if (section) section.hidden = false;
    if (knob.matches('details')) knob.open = true;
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
  const folds = knobs.filter((k) => k.matches('details'));
  const text = new Map(knobs.map((k) => [k, k.textContent.toLowerCase()]));
  const noun = ' ' + (box.dataset.noun || 'settings');
  const groups = new Map();
  const sections = new Map();
  for (const k of knobs) {
    let n = k.previousElementSibling;
    while (n && n.tagName !== 'H3') n = n.previousElementSibling;
    const section = k.closest('.doc-section');
    if (n) groups.set(n, (groups.get(n) || []).concat(k));
    else if (section) sections.set(section, (sections.get(section) || []).concat(k));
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
        if (!n.matches('.knob')) n.hidden = empty;
        n = n.nextElementSibling;
      }
    }
    for (const [s, list] of sections) s.hidden = words.length > 0 && list.every((k) => k.hidden);
    count.textContent = (words.length ? shown + ' of ' : '') + knobs.length + noun;
  }
  input.addEventListener('input', apply);
  all.addEventListener('click', () => {
    const open = folds.some((k) => !k.open);
    for (const k of folds) k.open = open;
    all.textContent = open ? 'Close all' : 'Open all';
  });
  apply();
})();
