/* Filter box over the tables of a reference page (RAM map, key functions).
 *
 * A page includes this script and an empty `.knob-find[hidden]` box with
 * data-rows. Typing keeps the rows of the tables below the box whose text holds
 * every word typed, opens a closed fold that holds one, and hides a fold, a
 * heading or a section with none left. The box's data-noun names the rows.
 *
 * With data-regions (a selector for list items that each hold a link and the
 * region's first address in a <code>), a RAM address also reports its region,
 * and an address with no row of its own shows the last row that starts before it.
 */
(function () {
  const box = document.querySelector('.knob-find[data-rows]');
  if (!box) return;
  const input = box.querySelector('input');
  const count = box.querySelector('output');
  const after = (el) => box.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING;
  const rows = [...document.querySelectorAll('.doc-section tbody > tr')].filter(after);
  const sections = [...new Set(rows.map((r) => r.closest('.doc-section')))];
  if (!rows.length) return;
  box.hidden = false;

  const text = new Map(rows.map((r) => [r, r.textContent.toLowerCase()]));
  const noun = ' ' + (box.dataset.noun || 'rows');
  const ADDRESS = /^(?:0x|fun_|dat_)?(80[0-9a-f]{6}|1f80[0-9a-f]{4})$/;
  const start = (s) => {
    const m = /(?:0x)(80[0-9a-f]{6}|1f80[0-9a-f]{4})/i.exec(s);
    return m ? parseInt(m[1], 16) : NaN;
  };
  const regions = (box.dataset.regions ? [...document.querySelectorAll(box.dataset.regions)] : [])
    .map((li) => ({ at: start(li.textContent), link: li.querySelector('a') }))
    .filter((r) => !Number.isNaN(r.at))
    .sort((a, b) => a.at - b.at);
  const starts = regions.length
    ? rows.map((r) => ({ row: r, at: start(r.cells[0].textContent) })).filter((r) => !Number.isNaN(r.at))
    : [];

  /* The parts a section is made of: its h3 groups, or the whole section. */
  function groups(section) {
    const out = [];
    let cur = null;
    for (const el of section.children) {
      if (el.tagName === 'H3') out.push((cur = [el]));
      else if (cur) cur.push(el);
    }
    return out;
  }
  const has = (el) => el.matches('tr') ? !el.hidden : [...el.querySelectorAll('tbody > tr')].some((r) => !r.hidden);
  const opened = new Set();

  function apply() {
    const words = input.value.toLowerCase().split(/\s+/).filter(Boolean)
      .map((w) => { const m = ADDRESS.exec(w); return m ? m[1] : w; });
    const on = words.length > 0;
    let shown = 0;
    for (const r of rows) {
      r.hidden = !words.every((w) => text.get(r).includes(w));
      if (!r.hidden) shown += 1;
    }
    let note = (on ? shown + ' of ' : '') + rows.length + noun;
    const typed = words.length === 1 && regions.length && ADDRESS.exec(words[0]);
    if (typed) {
      const at = parseInt(typed[1], 16);
      const region = regions.filter((r) => r.at <= at).pop();
      const next = regions[regions.indexOf(region) + 1];
      if (!shown && region) {
        const near = starts.filter((r) => r.at <= at && r.at >= region.at && (!next || r.at < next.at))
          .sort((a, b) => a.at - b.at).pop();
        if (near) near.row.hidden = false;
        note = 'no row for this address' + (near ? '; the last row before it is shown' : '');
      }
      if (region) note += '. Region: ' + region.link.textContent;
    }
    for (const f of opened) f.open = false;
    opened.clear();
    for (const s of sections) {
      s.hidden = on && !s.contains(box) && !has(s);
      for (const g of groups(s)) {
        const empty = on && !g.some(has);
        for (const el of g) el.hidden = empty;
      }
      for (const f of s.querySelectorAll('details')) {
        if (!f.querySelector('tbody > tr')) continue;
        f.hidden = on && !has(f);
        if (on && !f.hidden && !f.open) { f.open = true; opened.add(f); }
      }
      for (const t of s.querySelectorAll('table')) t.hidden = on && !has(t);
    }
    count.textContent = note;
  }
  input.addEventListener('input', apply);
  /* A link into a part the filter hides clears the filter. */
  window.addEventListener('hashchange', () => {
    const el = document.getElementById(decodeURIComponent(location.hash.slice(1)));
    if (!el || !el.closest('[hidden]')) return;
    input.value = '';
    apply();
    el.scrollIntoView();
  });
  apply();
})();
