// The widget library: live previews of every preset, with Add to Wisp / Download / Edit.
(function () {
  'use strict';
  const $ = id => document.getElementById(id);
  const sim = new Wisp.Sim();
  const cards = [];
  let filter = 'All';

  function toast(msg) { const t = $('toast'); t.textContent = msg; t.classList.add('show'); clearTimeout(toast.t); toast.t = setTimeout(() => t.classList.remove('show'), 2400); }

  function el(tag, cls, text) { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; }

  function card(p, toml) {
    const { skin, widgets } = Wisp.readSkin(toml);
    const c = el('article', 'card');
    const pv = el('div', 'preview');
    pv.dataset.n = 'No. ' + String(cards.length + 1).padStart(2, '0');
    const cv = document.createElement('canvas');
    pv.appendChild(cv);
    const body = el('div', 'body');
    body.appendChild(el('div', 'cat', p.category));
    body.appendChild(el('h3', '', p.name));
    body.appendChild(el('p', '', p.description));
    const row = el('div', 'row');
    const add = el('a', 'btn small primary', 'Add to Wisp');
    add.href = Wisp.addLink(toml);
    add.onclick = () => toast('Opening Wisp Hub… If nothing happens, install Wisp first.');
    const dl = el('button', 'btn small', 'Download');
    dl.onclick = () => {
      const a = document.createElement('a');
      a.href = URL.createObjectURL(new Blob([toml], { type: 'application/toml' }));
      a.download = p.id + '.toml';
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 2000);
    };
    const edit = el('a', 'btn small', 'Edit in builder');
    edit.href = '/builder?preset=' + encodeURIComponent(p.id);
    row.append(add, dl, edit);
    body.appendChild(row);
    c.append(pv, body);

    // Fit the widget into the preview area.
    const scale = Math.min(1.4, 290 / skin.width, 190 / skin.height);
    const dpr = window.devicePixelRatio || 1;
    cv.style.width = skin.width * scale + 'px';
    cv.style.height = skin.height * scale + 'px';
    cv.width = Math.round(skin.width * scale * dpr);
    cv.height = Math.round(skin.height * scale * dpr);
    const ctx = cv.getContext('2d');
    ctx.setTransform(scale * dpr, 0, 0, scale * dpr, 0, 0);
    const item = { p, el: c, ctx, skin, widgets, hist: new Map(), visible: false, viz: Wisp.hasVisualizer(widgets) };
    for (let i = 0; i < 2; i++) Wisp.pushHistory(item.hist, widgets, sim);
    Wisp.render(ctx, skin, widgets, sim, item.hist);
    return item;
  }

  function apply() {
    for (const c of cards) c.el.style.display = filter === 'All' || c.p.category === filter ? '' : 'none';
    for (const b of $('filters').children) b.classList.toggle('on', b.textContent === filter);
  }

  fetch('/presets/index.json').then(r => r.json()).then(async list => {
    const cats = ['All'].concat([...new Set(list.map(p => p.category))]);
    for (const c of cats) {
      const b = el('button', '', c);
      b.onclick = () => { filter = c; apply(); };
      $('filters').appendChild(b);
    }
    const texts = await Promise.all(list.map(p => fetch('/presets/' + p.id + '.toml').then(r => r.text())));
    list.forEach((p, i) => {
      try { const c = card(p, texts[i]); cards.push(c); $('cards').appendChild(c.el); }
      catch (e) { console.warn(p.id, e); }
    });
    apply();
    // Only animate cards that are on screen.
    const io = new IntersectionObserver(es => es.forEach(e => { const c = cards.find(x => x.el === e.target); if (c) c.visible = e.isIntersecting; }));
    cards.forEach(c => io.observe(c.el));
  }).catch(() => { $('cards').textContent = 'The library couldn\'t load. Check your connection and refresh.'; });

  const draw = c => Wisp.render(c.ctx, c.skin, c.widgets, sim, c.hist);
  setInterval(() => {
    sim.step();
    for (const c of cards) { Wisp.pushHistory(c.hist, c.widgets, sim); if (c.visible && !c.viz) draw(c); }
  }, 1000);
  setInterval(() => {
    if (document.hidden) return;
    sim.stepBands();
    for (const c of cards) if (c.visible && c.viz) draw(c);
  }, 40);
})();
