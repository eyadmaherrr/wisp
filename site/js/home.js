// Homepage: real Wisp skins on a draggable desktop, three live demos of how Wisp
// stays light, and the builder's blueprint drawing.
(function () {
  'use strict';
  const sim = new Wisp.Sim();
  const live = [];
  const SKINS = {};

  function mountCanvas(parent, toml, scale) {
    const { skin, widgets } = Wisp.readSkin(toml);
    const c = document.createElement('canvas');
    parent.appendChild(c);
    const item = { c, skin, widgets, hist: new Map(), scale, viz: Wisp.hasVisualizer(widgets) };
    for (let i = 0; i < 2; i++) Wisp.pushHistory(item.hist, widgets, sim);
    live.push(item);
    size(item);
    return item;
  }
  function size(it) {
    const dpr = window.devicePixelRatio || 1;
    it.c.style.width = it.skin.width * it.scale + 'px';
    it.c.style.height = it.skin.height * it.scale + 'px';
    it.c.width = Math.round(it.skin.width * it.scale * dpr);
    it.c.height = Math.round(it.skin.height * it.scale * dpr);
    it.ctx = it.c.getContext('2d');
    it.ctx.setTransform(it.scale * dpr, 0, 0, it.scale * dpr, 0, 0);
    draw(it);
  }
  function draw(it) {
    if (it.paused) return;
    Wisp.render(it.ctx, it.skin, it.widgets, sim, it.hist);
    if (it.after) it.after();
  }
  // Largest scale (up to max) at which a skin fits a box with some margin.
  const fit = (skin, box, max, padX, padY) =>
    Math.max(0.5, Math.min(max, (box.clientWidth - padX) / skin.width, (box.clientHeight - padY) / skin.height));

  // ---------------------------------------------------------- the desktop
  const desk = document.getElementById('desk');
  const narrow = () => desk.clientWidth < 520;
  // [preset, x %, y %] — where each widget starts on the wallpaper.
  const LAYOUT = desk && desk.clientWidth < 520
    ? [['big-clock', 6, 6], ['rings', 44, 40], ['visualizer-mirror', 6, 62]]
    : [['big-clock', 4, 6], ['rings', 66, 5], ['analog-clock', 36, 40], ['now-playing', 4, 58], ['visualizer-mirror', 50, 62]];
  const deskScale = () => narrow() ? Math.max(0.5, Math.min(0.7, desk.clientWidth / 560)) : Math.max(0.55, Math.min(0.85, desk.clientWidth / 820));

  function place(it, xp, yp) {
    const W = desk.clientWidth, H = desk.clientHeight;
    const w = it.skin.width * it.scale, h = it.skin.height * it.scale;
    it.x = Math.max(0, Math.min(W - w, xp / 100 * W));
    it.y = Math.max(0, Math.min(H - h - 34, yp / 100 * H));
    it.c.style.left = it.x + 'px';
    it.c.style.top = it.y + 'px';
  }

  function draggable(it) {
    let start = null;
    it.c.addEventListener('pointerdown', e => {
      start = { px: e.clientX, py: e.clientY, x: it.x, y: it.y };
      it.c.setPointerCapture(e.pointerId);
      it.c.classList.add('dragging');
      it.c.style.zIndex = String(++draggable.z);
    });
    it.c.addEventListener('pointermove', e => {
      if (!start) return;
      const W = desk.clientWidth, H = desk.clientHeight;
      const w = it.c.offsetWidth, h = it.c.offsetHeight;
      it.x = Math.max(-w * 0.4, Math.min(W - w * 0.6, start.x + e.clientX - start.px));
      it.y = Math.max(-h * 0.4, Math.min(H - h * 0.6, start.y + e.clientY - start.py));
      it.c.style.left = it.x + 'px';
      it.c.style.top = it.y + 'px';
      it.moved = true;
    });
    const end = () => { start = null; it.c.classList.remove('dragging'); };
    it.c.addEventListener('pointerup', end);
    it.c.addEventListener('pointercancel', end);
  }
  draggable.z = 10;

  // -------------------------------------------- demo 1: dirty rectangles
  // Each second, render the skin off-screen at 1x, compare it with the last
  // frame, and outline the changed regions in pink, the way Wisp's renderer
  // only copies changed pixels to the window.
  function dirtyDemo(stage, toml) {
    const holder = document.createElement('div');
    holder.style.position = 'relative';
    stage.appendChild(holder);
    const it = mountCanvas(holder, toml, 1);
    const resize = () => { it.scale = fit(it.skin, stage, 1.9, 40, 70); size(it); };
    it.fit = resize;
    const pct = document.getElementById('dirty-pct');
    const W = it.skin.width, H = it.skin.height;
    const off = document.createElement('canvas');
    off.width = W; off.height = H;
    const octx = off.getContext('2d', { willReadFrequently: true });
    let prev = null;
    const T = 6; // tile size in skin pixels
    it.after = () => {
      octx.clearRect(0, 0, W, H);
      Wisp.render(octx, it.skin, it.widgets, sim, it.hist);
      const px = octx.getImageData(0, 0, W, H).data;
      if (prev) {
        const cols = Math.ceil(W / T), rows = Math.ceil(H / T);
        const tile = new Uint8Array(cols * rows);
        for (let y = 0; y < H; y++) {
          for (let x = 0; x < W; x++) {
            const i = (y * W + x) * 4;
            if (px[i] !== prev[i] || px[i + 1] !== prev[i + 1] || px[i + 2] !== prev[i + 2] || px[i + 3] !== prev[i + 3]) tile[((y / T) | 0) * cols + ((x / T) | 0)] = 1;
          }
        }
        // Merge touching tiles into boxes.
        const seen = new Uint8Array(cols * rows), boxes = [];
        for (let s = 0; s < tile.length; s++) {
          if (!tile[s] || seen[s]) continue;
          let x0 = cols, y0 = rows, x1 = 0, y1 = 0;
          const q = [s]; seen[s] = 1;
          while (q.length) {
            const k = q.pop(), cx = k % cols, cy = (k / cols) | 0;
            x0 = Math.min(x0, cx); y0 = Math.min(y0, cy); x1 = Math.max(x1, cx); y1 = Math.max(y1, cy);
            for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
              const nx = cx + dx, ny = cy + dy, n = ny * cols + nx;
              if (nx >= 0 && ny >= 0 && nx < cols && ny < rows && tile[n] && !seen[n]) { seen[n] = 1; q.push(n); }
            }
          }
          boxes.push([x0 * T, y0 * T, Math.min(W, (x1 + 1) * T) - x0 * T, Math.min(H, (y1 + 1) * T) - y0 * T]);
        }
        let area = 0;
        for (const [x, y, w, h] of boxes) {
          area += w * h;
          const d = document.createElement('div');
          d.className = 'dirty-box';
          d.style.cssText = `left:${x * it.scale}px;top:${y * it.scale}px;width:${w * it.scale}px;height:${h * it.scale}px`;
          holder.appendChild(d);
          setTimeout(() => d.classList.add('fade'), 30);
          setTimeout(() => d.remove(), 950);
        }
        if (pct) pct.textContent = (area / (W * H) * 100).toFixed(1) + ' %';
      }
      prev = px;
    };
    resize();
  }

  // ------------------------------------------------- demo 2: auto-pause
  function coverDemo(stage, toml) {
    const it = mountCanvas(stage, toml, 1);
    it.fit = () => { it.scale = fit(it.skin, stage, 1.4, 40, 80); const p = it.paused; it.paused = false; size(it); it.paused = p; };
    it.fit();
    const cover = document.getElementById('cover');
    const badge = document.getElementById('cover-badge');
    let on = false;
    setInterval(() => {
      if (document.hidden) return;
      on = !on;
      cover.classList.toggle('in', on);
      if (on) {
        setTimeout(() => { it.paused = true; badge.innerHTML = 'Wisp: <b>paused</b> · 0 % CPU'; }, 500);
      } else {
        it.paused = false; draw(it);
        badge.innerHTML = 'Wisp: <b class="g">updating</b>';
      }
    }, 3600);
  }

  // ------------------------------------------- demo 3: music and spectrum
  function mediaDemo(stack) {
    const stage = stack.parentElement;
    const a = mountCanvas(stack, SKINS['now-playing'], 1);
    const b = mountCanvas(stack, SKINS['visualizer-mirror'], 1);
    const resize = () => {
      const s = Math.max(0.5, Math.min(1.15, (stage.clientWidth - 40) / 320, (stage.clientHeight - 50) / (112 + 90 + 14)));
      a.scale = s; b.scale = s; size(a); size(b);
    };
    a.fit = resize;
    resize();
  }

  // ------------------------------------------- the blueprint drawing
  function drawing(host, toml) {
    const plate = document.createElement('div');
    plate.className = 'plate';
    host.appendChild(plate);
    const s = Math.min(2, (host.clientWidth - 420) / 260);
    const it = mountCanvas(plate, toml, Math.max(1.1, s));
    const W = 260, H = 190;
    const add = (cls, html, top, len) => {
      const d = document.createElement('div');
      d.className = 'callout ' + cls;
      d.innerHTML = html;
      d.style.top = top * it.scale + 'px';
      d.style.setProperty('--len', len + 'px');
      plate.appendChild(d);
    };
    add('l', '<b>ring</b> · value = cpu · thickness 8', 50, 44);
    add('l', '<b>text</b> · "{cpu}%" · semibold, centred', 58, 44 + 18);
    add('l', '<b>graph</b> · cpu · fill #66BFFF30', 150, 44);
    add('r', '<b>ring</b> · value = ram · #A68CFF', 50, 44);
    add('r', '<b>text</b> · "{date}" · right-aligned', 107, 44);
    add('r', '<b>skin</b> · radius 16 · #121420D1', 182, 44);
    const w = document.createElement('div'); w.className = 'dim w'; w.textContent = W + ' px'; plate.appendChild(w);
    const h = document.createElement('div'); h.className = 'dim h'; h.textContent = H + ' px'; plate.appendChild(h);
  }

  // The ticker scrolls by half its width, so it needs two copies to loop.
  const ticker = document.getElementById('ticker');
  if (ticker) ticker.innerHTML += ticker.innerHTML.replace(/<span>/g, '<span aria-hidden="true">');

  Promise.all(['big-clock', 'rings', 'now-playing', 'visualizer-mirror', 'analog-clock', 'clock-system', 'seconds-ring']
    .map(id => fetch('/presets/' + id + '.toml').then(r => r.text()).then(t => { SKINS[id] = t; })))
    .then(() => {
      if (desk) {
        for (const [id, x, y] of LAYOUT) {
          const it = mountCanvas(desk, SKINS[id], deskScale());
          it.start = [x, y];
          place(it, x, y);
          draggable(it);
        }
      }
      const d1 = document.getElementById('demo-dirty');
      if (d1) dirtyDemo(d1, SKINS['clock-system']);
      const d2 = document.getElementById('demo-cover');
      if (d2) coverDemo(d2, SKINS.rings);
      const d3 = document.getElementById('demo-media');
      if (d3) mediaDemo(d3);
      const dr = document.getElementById('drawing');
      if (dr) drawing(dr, SKINS.rings);
    });

  let rt = 0;
  window.addEventListener('resize', () => {
    clearTimeout(rt);
    rt = setTimeout(() => {
      for (const it of live) {
        if (it.start) { it.scale = deskScale(); size(it); if (!it.moved) place(it, it.start[0], it.start[1]); }
        else if (it.fit) it.fit();
      }
    }, 120);
  });
  setInterval(() => {
    sim.step();
    for (const it of live) { Wisp.pushHistory(it.hist, it.widgets, sim); if (!it.viz) draw(it); }
  }, 1000);
  setInterval(() => {
    if (document.hidden) return;
    sim.stepBands();
    for (const it of live) if (it.viz) draw(it);
  }, 40);
})();
