/* Old heading anchors whose section is on another page now. The page keeps an
 * empty span per id inside a [data-moved="page.html"] element, next to a
 * link that works with scripts off; this leads a visitor to the new place. */
(function () {
  function follow() {
    const id = decodeURIComponent(location.hash.slice(1));
    const el = id && document.getElementById(id);
    const moved = el && el.closest('[data-moved]');
    if (moved) location.replace(moved.dataset.moved + '#' + id);
  }
  window.addEventListener('hashchange', follow);
  follow();
})();
