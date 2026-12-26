/* The two picture scores, on a drawing of 48 x 32 pixels (tooling/retail-oracle-method.html).
 *
 * A house stands in both pictures; the slider moves it in the port's. `exact` is the share
 * of identical pixels, `image` the share of 8 x 8 blocks whose mean colour is within 24 of
 * the original's on every channel: the rules of crates/parity's image channel, on made-up
 * pictures. The page carries the drawing for one pixel, so it reads with scripts off. */
(function () {
  const W = 48, H = 32, B = 8, NEAR = 24;
  const C = { sky: [120, 170, 220], grass: [96, 140, 84], wall: [186, 126, 92], roof: [120, 62, 58], door: [70, 50, 48], pane: [214, 214, 170] };

  function colourAt(x, y, dx) {
    const u = x - dx;
    if (y >= 8 && y < 14 && u >= 16 - (y - 8) / 2 && u < 32 + (y - 8) / 2) return C.roof;
    if (y >= 14 && y < 26 && u >= 16 && u < 32) {
      if (u >= 26 && u < 30 && y >= 18) return C.door;
      if (u >= 18 && u < 23 && y >= 17 && y < 21) return C.pane;
      return C.wall;
    }
    return y >= 24 ? C.grass : C.sky;
  }

  /* One path per colour, a rectangle for each run of pixels. */
  function paths(at) {
    const d = new Map();
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W;) {
        const c = at(x, y);
        let n = 1;
        while (x + n < W && at(x + n, y) === c) n++;
        if (c) d.set(c, (d.get(c) || '') + `M${x} ${y}h${n}v1h-${n}z`);
        x += n;
      }
    }
    return [...d].map(([c, p]) => (c === 'off' ? `<path class="px-off" d="${p}"/>` : `<path fill="rgb(${c})" d="${p}"/>`)).join('');
  }

  function compare(dx) {
    let same = 0, near = 0, bad = '';
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) same += colourAt(x, y, dx) === colourAt(x, y, 0);
    for (let by = 0; by < H; by += B) {
      for (let bx = 0; bx < W; bx += B) {
        const sum = [0, 0, 0];
        for (let y = by; y < by + B; y++) for (let x = bx; x < bx + B; x++) {
          const a = colourAt(x, y, dx), b = colourAt(x, y, 0);
          for (let i = 0; i < 3; i++) sum[i] += a[i] - b[i];
        }
        if (sum.every((s) => Math.abs(s) / (B * B) <= NEAR)) near++;
        else bad += `<rect class="px-block" x="${bx + 0.4}" y="${by + 0.4}" width="${B - 0.8}" height="${B - 0.8}"/>`;
      }
    }
    return {
      port: paths((x, y) => colourAt(x, y, dx)),
      off: paths((x, y) => (colourAt(x, y, dx) === colourAt(x, y, 0) ? null : 'off')) + bad,
      exact: same / (W * H), image: near / ((W / B) * (H / B)),
    };
  }

  document.querySelectorAll('.two-scores').forEach((fig) => {
    const slider = fig.querySelector('input[type="range"]');
    const show = () => {
      const dx = +slider.value;
      const r = compare(dx);
      fig.querySelector('[data-px="port"]').innerHTML = r.port;
      fig.querySelector('[data-px="off"]').innerHTML = r.off;
      const text = dx === 0 ? '0 pixels' : dx === 1 ? '1 pixel' : `${dx} pixels`;
      fig.querySelector('[data-out="shift"]').textContent = text;
      slider.setAttribute('aria-valuetext', text);
      for (const k of ['image', 'exact']) {
        fig.querySelector(`[data-out="${k}"]`).textContent = r[k].toFixed(3);
        fig.querySelector(`[data-bar="${k}"]`).style.width = `${r[k] * 100}%`;
      }
    };
    fig.querySelector('.px-control').hidden = false;
    slider.addEventListener('input', show);
    show();
  });
})();
