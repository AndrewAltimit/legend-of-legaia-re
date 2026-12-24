/* Step-through figures: figure.step-figure > ol.sf-steps > li.
 * With scripts off every step is shown, one under the other. With scripts on
 * one step shows at a time, with Previous / Next buttons under the list. */
(function () {
  document.querySelectorAll('figure.step-figure').forEach((fig) => {
    const list = fig.querySelector('.sf-steps');
    const steps = list ? Array.from(list.children) : [];
    if (steps.length < 2) return;
    let at = 0;
    const bar = document.createElement('div');
    bar.className = 'sf-bar';
    const button = (label, delta) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = label;
      b.addEventListener('click', () => show(at + delta));
      return b;
    };
    const prev = button('Previous', -1);
    const next = button('Next', 1);
    const where = document.createElement('output');
    where.setAttribute('aria-live', 'polite');
    const all = document.createElement('button');
    all.type = 'button';
    all.textContent = 'Show all';
    all.setAttribute('aria-pressed', 'false');
    all.addEventListener('click', () => {
      const on = all.getAttribute('aria-pressed') !== 'true';
      all.setAttribute('aria-pressed', String(on));
      show(at);
    });
    function show(i) {
      at = Math.max(0, Math.min(steps.length - 1, i));
      const every = all.getAttribute('aria-pressed') === 'true';
      steps.forEach((s, k) => { s.hidden = !every && k !== at; });
      /* aria-disabled keeps keyboard focus on a button at the end of the run */
      prev.setAttribute('aria-disabled', String(every || at === 0));
      next.setAttribute('aria-disabled', String(every || at === steps.length - 1));
      where.textContent = every ? steps.length + ' steps' : 'Step ' + (at + 1) + ' of ' + steps.length;
    }
    bar.append(prev, next, where, all);
    list.after(bar);
    show(0);
  });
})();
