// The Wisp widget builder: design a skin visually, preview it with live data, export it to Wisp.
(function () {
  'use strict';
  const $ = id => document.getElementById(id);
  const STORE = 'wisp-builder-v2';
  const BLANK = `[skin]\nname = "My widget"\nwidth = 240\nheight = 120\nradius = 16\nbackground = "#121420D1"\n`;

  // ------------------------------------------------------------ palette
  // Basics add one element. Widgets add a ready-made group of elements.
  const BASICS = {
    text: { label: 'Text', hint: 'Labels and values', glyph: 'T', make: () => [{ type: 'text', x: 16, y: 12, text: '{time}', size: 22, weight: 'semibold' }] },
    bar: { label: 'Bar', hint: 'Fills with a value', glyph: '▬', make: () => [{ type: 'bar', x: 16, y: 60, w: 160, h: 6, value: 'cpu', color: '#66BFFF' }] },
    ring: { label: 'Ring', hint: 'Circular meter', glyph: '◯', make: () => [{ type: 'ring', x: 16, y: 16, size: 72, value: 'ram', thickness: 7, color: '#A68CFF' }] },
    graph: { label: 'Graph', hint: 'History over time', glyph: '∿', make: () => [{ type: 'graph', x: 16, y: 40, w: 200, h: 48, value: 'cpu', color: '#66BFFF', fill: '#66BFFF30' }] },
    rect: { label: 'Box', hint: 'Panels, dividers', glyph: '▢', make: () => [{ type: 'rect', x: 12, y: 12, w: 100, h: 40, color: '#FFFFFF14', radius: 10 }] },
    image: { label: 'Image', hint: 'PNG, JPG, icon', glyph: '◩', make: () => [{ type: 'image', x: 16, y: 16, w: 48, h: 48, path: 'image.png' }] },
  };
  const WIDGETS = {
    analog: { label: 'Analog clock', glyph: '🕒', size: [150, 150], make: () => [
      { type: 'ring', x: 5, y: 5, size: 140, value: 'sec', max: 60, thickness: 2, color: '#FFFFFF30', track: '#FFFFFF10' },
      { type: 'hand', x: 5, y: 5, size: 140, value: 'clockh', max: 12, length: 0.5, width: 5 },
      { type: 'hand', x: 5, y: 5, size: 140, value: 'clockm', length: 0.78, width: 3.5 },
      { type: 'hand', x: 5, y: 5, size: 140, value: 'sec', length: 0.86, tail: 0.2, width: 1.5, color: '#FF5F57' }] },
    calendar: { label: 'Calendar', glyph: '📅', size: [250, 220], make: () => [
      { type: 'text', x: 14, y: 10, w: 222, text: '{time:%B %Y}', size: 16, weight: 'semibold' },
      { type: 'calendar', x: 10, y: 40, w: 230, h: 170 }] },
    weather: { label: 'Weather', glyph: '⛅', size: [240, 100], make: () => [
      { type: 'text', x: 14, y: 8, text: '{weather_icon}', size: 38 },
      { type: 'text', x: 72, y: 10, text: '{temp}', size: 32, weight: 'semibold' },
      { type: 'text', x: 72, y: 52, w: 150, text: '{weather}', size: 13, color: '#FFFFFFCC' },
      { type: 'text', x: 14, y: 76, w: 212, text: '{place} · H {high}  L {low}', size: 11, color: '#FFFFFF80' }] },
    nowplaying: { label: 'Now playing', glyph: '♫', size: [300, 110], make: () => [
      { type: 'text', x: 14, y: 10, w: 272, text: '{title}', size: 15, weight: 'semibold' },
      { type: 'text', x: 14, y: 34, w: 272, text: '{artist}', size: 12, color: '#FFFFFFA0' },
      { type: 'bar', x: 14, y: 62, w: 272, h: 4, value: 'progress', color: '#A68CFF' },
      { type: 'text', x: 14, y: 70, text: '{position_text}', size: 10, color: '#FFFFFF80' },
      { type: 'text', x: 14, y: 70, w: 272, text: '{duration_text}', size: 10, color: '#FFFFFF80', align: 'right' },
      { type: 'text', x: 96, y: 76, w: 36, h: 28, text: '', font: 'Segoe MDL2 Assets', size: 14, align: 'center', valign: 'middle', on_click: 'media:previous' },
      { type: 'text', x: 132, y: 76, w: 36, h: 28, text: '', font: 'Segoe MDL2 Assets', size: 16, align: 'center', valign: 'middle', on_click: 'media:playpause' },
      { type: 'text', x: 168, y: 76, w: 36, h: 28, text: '', font: 'Segoe MDL2 Assets', size: 14, align: 'center', valign: 'middle', on_click: 'media:next' }] },
    visualizer: { label: 'Visualizer', glyph: '▮▯', size: [300, 80], make: () => [
      { type: 'visualizer', x: 10, y: 10, w: 280, h: 60, bars: 40, color: '#66BFFF', gap: 2, radius: 2 }] },
    shortcut: { label: 'App shortcut', glyph: '⧉', size: [76, 84], make: () => [
      { type: 'image', x: 18, y: 10, w: 40, h: 40, path: 'C:\\Windows\\explorer.exe', on_click: 'explorer.exe' },
      { type: 'text', x: 0, y: 56, w: 76, text: 'Explorer', size: 10, color: '#FFFFFFB0', align: 'center' }] },
    note: { label: 'Note', glyph: '✎', size: [200, 150], make: () => [
      { type: 'text', x: 14, y: 12, w: 172, h: 126, wrap: true, text: 'Write your note here. It wraps onto as many lines as fit.', size: 13 }] },
    worldclock: { label: 'World clock', glyph: '🌐', size: [120, 70], make: () => [
      { type: 'text', x: 0, y: 8, w: 120, text: 'Tokyo', size: 11, color: '#FFFFFF90', align: 'center' },
      { type: 'text', x: 0, y: 26, w: 120, text: '{utc+9:%H:%M}', size: 24, weight: 'semibold', align: 'center' }] },
    countdown: { label: 'Countdown', glyph: '⏳', size: [200, 80], make: () => [
      { type: 'text', x: 14, y: 10, w: 172, text: 'New Year', size: 12, color: '#FFFFFF90' },
      { type: 'text', x: 14, y: 30, w: 172, text: '{until:2027-01-01}', size: 26, weight: 'semibold' }] },
  };

  const ACTIONS = [
    ['', 'Nothing'], ['url', 'Open a website…'], ['run', 'Open a program, file or folder…'],
    ['media:playpause', 'Play / pause'], ['media:next', 'Next track'], ['media:previous', 'Previous track'],
    ['volume:mute', 'Mute / unmute'], ['volume:up', 'Volume up'], ['volume:down', 'Volume down'],
  ];
  const MAX_FOR = { sec: 60, min: 60, clockm: 60, hour: 24, clockh: 12, charging: 1, playing: 1, muted: 1, wind: 60, temp: 45, feels: 45, high: 45, low: 45, high2: 45, low2: 45 };
  const FONTS = ['Segoe UI', 'Segoe UI Variable Display', 'Segoe UI Semibold', 'Segoe UI Light', 'Bahnschrift', 'Cascadia Mono', 'Consolas', 'Arial', 'Georgia', 'Trebuchet MS', 'Verdana', 'Impact'];

  // ------------------------------------------------------------------- state
  let skin, widgets, sel = -1;
  let past = [], future = [];
  let zoom = 2;
  let library = [];
  const sim = new Wisp.Sim();
  let hist = new Map();
  const cv = $('cv');
  let ctx = cv.getContext('2d');

  function snapshot() {
    return JSON.stringify({ skin, widgets: widgets.map(w => { const c = Object.assign({}, w); delete c._img; delete c._iw; delete c._ih; return c; }) });
  }
  function restore(json) {
    const s = JSON.parse(json);
    skin = s.skin;
    widgets = s.widgets.map(w => { if (w._src) loadImage(w, w._src); return Wisp.withDefaults(w.type, w); });
    hist = new Map();
    if (sel >= widgets.length) sel = widgets.length - 1;
  }
  function loadImage(w, src) {
    const img = new Image();
    img.onload = () => { w._iw = img.naturalWidth; w._ih = img.naturalHeight; draw(); overlay(); };
    img.src = src;
    w._img = img;
    w._src = src;
  }
  function commit() {
    const s = snapshot();
    if (past[past.length - 1] !== s) {
      past.push(s);
      if (past.length > 150) past.shift();
      future = [];
    }
    try { localStorage.setItem(STORE, s); } catch (e) { /* storage full or blocked */ }
    refresh();
  }
  function undo() { if (past.length < 2) return; future.push(past.pop()); restore(past[past.length - 1]); refresh(); }
  function redo() { if (!future.length) return; const s = future.pop(); past.push(s); restore(s); refresh(); }

  function load(toml, keepHistory) {
    const r = Wisp.readSkin(toml);
    skin = r.skin;
    widgets = r.widgets;
    sel = -1;
    hist = new Map();
    if (!keepHistory) { past = []; future = []; }
    commit();
  }

  // --------------------------------------------------------------- drawing
  function size() {
    const dpr = window.devicePixelRatio || 1;
    cv.style.width = skin.width * zoom + 'px';
    cv.style.height = skin.height * zoom + 'px';
    cv.width = Math.round(skin.width * zoom * dpr);
    cv.height = Math.round(skin.height * zoom * dpr);
    ctx = cv.getContext('2d');
    ctx.setTransform(zoom * dpr, 0, 0, zoom * dpr, 0, 0);
  }
  function draw() {
    if (!hist.size) for (let i = 0; i < 2; i++) Wisp.pushHistory(hist, widgets, sim);
    Wisp.render(ctx, skin, widgets, sim, hist);
  }
  function overlay() {
    const box = $('sel');
    if (sel < 0 || !widgets[sel]) { box.style.display = 'none'; return; }
    const b = Wisp.bounds(widgets[sel], skin);
    box.style.display = 'block';
    box.style.left = b.x * zoom - 1 + 'px';
    box.style.top = b.y * zoom - 1 + 'px';
    box.style.width = b.w * zoom + 2 + 'px';
    box.style.height = b.h * zoom + 2 + 'px';
  }
  function refresh() {
    size();
    draw();
    overlay();
    layers();
    inspector();
    code();
    $('undo').disabled = past.length < 2;
    $('redo').disabled = !future.length;
  }
  function live() { draw(); overlay(); code(); }

  // ----------------------------------------------------------------- panels
  const TYPE_NAME = { rect: 'box', visualizer: 'viz' };
  function describe(w) {
    if (w.type === 'text') return /^[-]+$/.test(w.text) ? 'Icon (' + w.font + ')' : (w.text || '(empty)');
    if (w.type === 'image') return w.path.split(/[\\/]/).pop();
    if (w.type === 'rect') return w.w + ' × ' + w.h;
    if (w.type === 'calendar') return 'This month';
    if (w.type === 'visualizer') return w.bars + ' bars';
    return Wisp.LABELS[w.value] || w.value;
  }
  function layers() {
    const el = $('layers');
    el.innerHTML = '';
    if (!widgets.length) { el.innerHTML = '<div class="empty">Nothing yet. Add something above.</div>'; return; }
    widgets.forEach((w, i) => {
      const row = document.createElement('div');
      row.className = 'layer' + (i === sel ? ' on' : '');
      row.innerHTML = '<span class="t"></span><span class="n"></span><span class="mini-btns">' +
        '<button data-a="up" title="Move up">↑</button><button data-a="down" title="Move down">↓</button>' +
        '<button data-a="dup" title="Duplicate">⧉</button><button data-a="del" title="Delete">✕</button></span>';
      row.querySelector('.t').textContent = TYPE_NAME[w.type] || w.type;
      row.querySelector('.n').textContent = describe(w);
      row.onclick = e => {
        const a = e.target.dataset && e.target.dataset.a;
        if (a === 'up' && i < widgets.length - 1) { widgets.splice(i + 1, 0, widgets.splice(i, 1)[0]); sel = i + 1; commit(); return; }
        if (a === 'down' && i > 0) { widgets.splice(i - 1, 0, widgets.splice(i, 1)[0]); sel = i - 1; commit(); return; }
        if (a === 'dup') { duplicate(i); return; }
        if (a === 'del') { remove(i); return; }
        sel = i;
        refresh();
      };
      el.prepend(row); // top of the list = drawn last
    });
  }

  function highlight(t) {
    return t.split('\n').map(l => {
      const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
      if (/^\s*#/.test(l)) return '<span class="c">' + esc(l) + '</span>';
      if (/^\s*\[/.test(l)) return '<span class="h">' + esc(l) + '</span>';
      const m = /^(\s*[\w-]+)(\s*=\s*)(.*)$/.exec(l);
      if (!m) return esc(l);
      const v = m[3];
      const cls = /^["']/.test(v) ? 's' : 'n';
      return '<span class="k">' + esc(m[1]) + '</span>' + esc(m[2]) + '<span class="' + cls + '">' + esc(v) + '</span>';
    }).join('\n');
  }
  function toml() { return Wisp.writeSkin(skin, widgets); }
  function code() { $('code').innerHTML = highlight(toml()); }

  // -------------------------------------------------------------- inspector
  const h = (tag, attrs, kids) => {
    const e = document.createElement(tag);
    if (attrs) for (const k in attrs) { if (k === 'text') e.textContent = attrs[k]; else if (k in e && k !== 'list') e[k] = attrs[k]; else e.setAttribute(k, attrs[k]); }
    (kids || []).forEach(k => k && e.appendChild(typeof k === 'string' ? document.createTextNode(k) : k));
    return e;
  };
  function row(label, control, help) {
    const r = h('div', { className: 'row' + (label ? '' : ' full') }, [label ? h('span', { text: label }) : null, control]);
    if (help) return h('div', {}, [r, h('div', { className: 'help', text: help })]);
    return r;
  }
  function group(title, rows) { return h('div', { className: 'group' }, [h('div', { className: 'gt', text: title })].concat(rows)); }

  function bind(input, obj, key, kind) {
    const read = () => {
      if (kind === 'num') { const v = parseFloat(input.value); return Number.isFinite(v) ? v : 0; }
      if (kind === 'int') { const v = parseInt(input.value, 10); return Number.isFinite(v) ? v : 0; }
      if (kind === 'bool') return input.checked;
      return input.value;
    };
    input.addEventListener('input', () => { obj[key] = read(); if (obj === skin) size(); live(); layers(); });
    input.addEventListener('change', () => { obj[key] = read(); commit(); });
    return input;
  }
  function numInput(obj, key, kind, step) {
    return bind(h('input', { type: 'number', value: obj[key] === null || obj[key] === undefined ? '' : obj[key], step: step || 1 }), obj, key, kind || 'num');
  }
  function textInput(obj, key, placeholder) { return bind(h('input', { type: 'text', value: obj[key] || '', placeholder: placeholder || '' }), obj, key, 'str'); }
  function checkInput(obj, key, label) { return h('label', { className: 'check-inline' }, [bind(h('input', { type: 'checkbox', checked: !!obj[key] }), obj, key, 'bool'), ' ' + label]); }
  function selectInput(obj, key, options) {
    const s = h('select');
    for (const o of options) {
      const [v, l] = Array.isArray(o) ? o : [o, o];
      s.appendChild(h('option', { value: v, text: l, selected: obj[key] === v }));
    }
    return bind(s, obj, key, 'str');
  }
  function quad(obj, keys) {
    return h('div', { className: 'quad' }, keys.map(([k, l, st]) => h('label', {}, [l, numInput(obj, k, 'num', st)])));
  }

  function splitColor(c) {
    const m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(c || '');
    return m ? { rgb: '#' + m[1].toLowerCase(), a: m[2] ? parseInt(m[2], 16) : 255 } : { rgb: '#ffffff', a: 255 };
  }
  function colorInput(obj, key) {
    const parts = splitColor(obj[key]);
    const pick = h('input', { type: 'color', value: parts.rgb });
    const alpha = h('input', { type: 'range', min: 0, max: 255, value: parts.a, title: 'Opacity' });
    const hex = h('input', { type: 'text', value: obj[key] || '', spellcheck: false });
    const set = (fromHex) => {
      if (fromHex) {
        if (!/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(hex.value)) return;
        obj[key] = hex.value.toUpperCase();
        const p = splitColor(hex.value);
        pick.value = p.rgb;
        alpha.value = p.a;
      } else {
        const a = parseInt(alpha.value, 10);
        obj[key] = (pick.value + (a < 255 ? a.toString(16).padStart(2, '0') : '')).toUpperCase();
        hex.value = obj[key];
      }
      live();
    };
    pick.addEventListener('input', () => set(false));
    alpha.addEventListener('input', () => set(false));
    hex.addEventListener('input', () => set(true));
    [pick, alpha, hex].forEach(e => e.addEventListener('change', commit));
    return h('div', { className: 'colorf' }, [pick, alpha, hex]);
  }
  function optionalColor(obj, key, label, fallback) {
    const on = h('input', { type: 'checkbox', checked: !!obj[key] });
    const holder = h('div');
    const paint = () => { holder.innerHTML = ''; if (obj[key]) holder.appendChild(colorInput(obj, key)); };
    on.addEventListener('change', () => { obj[key] = on.checked ? fallback : null; paint(); commit(); });
    paint();
    return h('div', {}, [h('label', { className: 'check-inline' }, [on, ' ' + label]), holder]);
  }
  /// Numbers grouped by category (Time, System, Weather, Media...).
  function valueSelect(w) {
    const s = h('select');
    for (const g of Wisp.VARS) {
      const nums = g.items.filter(i => i[2] === 'num');
      if (!nums.length) continue;
      const og = h('optgroup', { label: g.group });
      for (const [k, l] of nums) og.appendChild(h('option', { value: k, text: l, selected: w.value === k }));
      s.appendChild(og);
    }
    bind(s, w, 'value', 'str');
    s.addEventListener('change', () => {
      const v = w.value;
      if (MAX_FOR[v]) w.max = MAX_FOR[v];
      else if (v === 'netdown' || v === 'netup') w.max = w.type === 'graph' ? 0 : 12500000;
      else w.max = 100;
      commit();
    });
    return s;
  }
  /// "On click": friendly choices that write Wisp's on_click syntax.
  function clickInput(w) {
    const cur = w.on_click || '';
    const kind = !cur ? '' : ACTIONS.some(a => a[0] === cur) ? cur : /^https?:/i.test(cur) ? 'url' : 'run';
    const s = h('select');
    for (const [v, l] of ACTIONS) s.appendChild(h('option', { value: v, text: l, selected: v === kind }));
    const extra = h('input', { type: 'text', value: kind === 'url' || kind === 'run' ? cur : '',
      placeholder: kind === 'url' ? 'https://example.com' : 'notepad.exe or C:\\Folder' });
    extra.style.display = kind === 'url' || kind === 'run' ? '' : 'none';
    extra.style.marginTop = '6px';
    s.addEventListener('change', () => {
      const v = s.value;
      if (v === 'url' || v === 'run') {
        extra.style.display = '';
        extra.placeholder = v === 'url' ? 'https://example.com' : 'notepad.exe or C:\\Folder';
        w.on_click = extra.value || null;
      } else { extra.style.display = 'none'; w.on_click = v || null; }
      commit();
    });
    extra.addEventListener('input', () => { w.on_click = extra.value || null; code(); });
    extra.addEventListener('change', commit);
    return row('On click', h('div', {}, [s, extra]));
  }

  function inspector() {
    const el = $('inspector');
    el.innerHTML = '';
    if (sel < 0 || !widgets[sel]) {
      el.appendChild(h('div', { className: 'insp-title' }, [h('b', { text: 'Widget' }), h('span', { className: 'badge', text: 'skin' })]));
      el.appendChild(group('General', [
        row('Name', textInput(skin, 'name'), 'Unique among your widgets. Wisp remembers positions by name.'),
        row('Size', h('div', { className: 'pair' }, [numInput(skin, 'width', 'int'), numInput(skin, 'height', 'int')])),
        row('Corners', numInput(skin, 'radius', 'num')),
        row('Background', colorInput(skin, 'background')),
      ]));
      el.appendChild(group('On the desktop', [
        row('Layer', selectInput(skin, 'layer', [['desktop', 'Desktop (behind windows)'], ['top', 'Always on top']])),
        row('Start at', h('div', { className: 'pair' }, [numInput(skin, 'x', 'int'), numInput(skin, 'y', 'int')]), 'Screen position in pixels, until you drag the widget.'),
        row('', checkInput(skin, 'click_through', 'Click-through (clicks pass to the desktop)')),
      ]));
      el.appendChild(h('p', { className: 'help', text: 'Select an element on the canvas or in Layers to edit it. Drag the purple corner to resize the widget.' }));
      return;
    }
    const w = widgets[sel];
    const names = { rect: 'Box', hand: 'Clock hand', visualizer: 'Visualizer' };
    const name = names[w.type] || w.type[0].toUpperCase() + w.type.slice(1);
    const del = h('button', { className: 'btn small danger', text: 'Delete' });
    del.onclick = () => remove(sel);
    el.appendChild(h('div', { className: 'insp-title' }, [h('b', { text: name }), h('span', { className: 'badge', text: '#' + (sel + 1) }), h('span', { className: 'spacer' }), del]));

    if (w.type === 'text') {
      const ta = bind(h('textarea', { value: w.text, spellcheck: false }), w, 'text', 'str');
      const insert = v => {
        const s = ta.selectionStart || ta.value.length, e = ta.selectionEnd || s;
        ta.value = ta.value.slice(0, s) + '{' + v + '}' + ta.value.slice(e);
        w.text = ta.value;
        commit();
      };
      const groups = Wisp.VARS.map(g => h('div', {}, [h('div', { className: 'chip-group', text: g.group }),
        h('div', { className: 'chips' }, g.items.map(([k, l]) => { const b = h('button', { text: l, title: '{' + k + '}' }); b.onclick = () => insert(k); return b; }))]));
      el.appendChild(group('Text', [row('', h('div', {}, [ta].concat(groups)),
        'Click a value to insert it. Formats: {time:%A} weekday, {utc+9:%H:%M} another time zone, {until:2027-01-01} countdown, {diskfree:D} any drive.')]));
      const font = textInput(w, 'font');
      font.setAttribute('list', 'fonts');
      el.appendChild(group('Style', [
        row('Font', h('div', {}, [font, h('datalist', { id: 'fonts' }, FONTS.map(f => h('option', { value: f })))])),
        row('Size / weight', h('div', { className: 'pair' }, [numInput(w, 'size'), selectInput(w, 'weight', ['light', 'normal', 'semibold', 'bold'])])),
        row('Color', colorInput(w, 'color')),
        row('Align', h('div', { className: 'pair' }, [selectInput(w, 'align', ['left', 'center', 'right']), selectInput(w, 'valign', ['top', 'middle'])])),
        row('', checkInput(w, 'wrap', 'Wrap onto several lines (set W and H)')),
      ]));
      el.appendChild(group('Position', [quad(w, [['x', 'X'], ['y', 'Y'], ['w', 'W (0 = auto)'], ['h', 'H (0 = auto)']])]));
      el.appendChild(group('Click', [clickInput(w)]));
    } else if (['bar', 'ring', 'graph', 'hand'].includes(w.type)) {
      const maxHelp = w.type === 'graph' ? '0 = scale to the highest value shown.' : w.type === 'hand' ? 'One full turn. 12 for hours, 60 for minutes and seconds.' : 'The value that fills it completely.';
      el.appendChild(group('Value', [row('Shows', valueSelect(w)), row('Max', numInput(w, 'max'), maxHelp)]));
      const style = [row(w.type === 'graph' ? 'Line' : 'Color', colorInput(w, 'color'))];
      if (w.type === 'bar' || w.type === 'ring') style.push(row('Track', colorInput(w, 'track')));
      if (w.type === 'ring' || w.type === 'graph') style.push(row('Thickness', numInput(w, 'thickness', 'num', 0.5)));
      if (w.type === 'graph') style.push(row('Fill', optionalColor(w, 'fill', 'Fill under the line', '#66BFFF30')));
      if (w.type === 'bar') style.push(row('Corners', numInput(w, 'radius'), 'Empty = fully round.'));
      if (w.type === 'hand') {
        style.push(row('Width', numInput(w, 'width', 'num', 0.5)));
        style.push(row('Length', numInput(w, 'length', 'num', 0.05), 'Share of the radius: 0.5 for hours, 0.8 for minutes.'));
        style.push(row('Tail', numInput(w, 'tail', 'num', 0.05), 'How far it sticks out past the centre.'));
      }
      el.appendChild(group('Style', style));
      el.appendChild(group('Position', [w.type === 'ring' || w.type === 'hand' ? quad(w, [['x', 'X'], ['y', 'Y'], ['size', 'Size']]) : quad(w, [['x', 'X'], ['y', 'Y'], ['w', 'W'], ['h', 'H']])]));
    } else if (w.type === 'calendar') {
      const font = textInput(w, 'font');
      font.setAttribute('list', 'fonts');
      el.appendChild(group('Style', [
        row('Font / size', h('div', { className: 'pair' }, [h('div', {}, [font, h('datalist', { id: 'fonts' }, FONTS.map(f => h('option', { value: f })))]), numInput(w, 'size')])),
        row('Days', colorInput(w, 'color')),
        row('Today', colorInput(w, 'today')),
        row('Other', colorInput(w, 'dim'), 'Weekday names and days of other months.'),
        row('Week starts', selectInput(w, 'first_day', [['monday', 'Monday'], ['sunday', 'Sunday']])),
      ]));
      el.appendChild(group('Position', [quad(w, [['x', 'X'], ['y', 'Y'], ['w', 'W'], ['h', 'H']])]));
    } else if (w.type === 'visualizer') {
      el.appendChild(group('Bars', [
        row('Bars', numInput(w, 'bars', 'int')),
        row('Color', colorInput(w, 'color')),
        row('Gap / corners', h('div', { className: 'pair' }, [numInput(w, 'gap', 'num', 0.5), numInput(w, 'radius', 'num', 0.5)])),
        row('', checkInput(w, 'mirror', 'Mirrored (grow from the middle)')),
      ]));
      el.appendChild(h('p', { className: 'help', text: 'Moves with whatever your PC is playing. Wisp only animates it while there is sound, so it costs nothing when quiet.' }));
      el.appendChild(group('Position', [quad(w, [['x', 'X'], ['y', 'Y'], ['w', 'W'], ['h', 'H']])]));
    } else if (w.type === 'rect') {
      el.appendChild(group('Style', [row('Color', colorInput(w, 'color')), row('Corners', numInput(w, 'radius'))]));
      el.appendChild(group('Position', [quad(w, [['x', 'X'], ['y', 'Y'], ['w', 'W'], ['h', 'H']])]));
      el.appendChild(group('Click', [clickInput(w)]));
    } else if (w.type === 'image') {
      const file = h('input', { type: 'file', accept: 'image/*' });
      file.onchange = () => {
        const f = file.files[0];
        if (!f) return;
        const r = new FileReader();
        r.onload = () => { w.path = f.name; loadImage(w, r.result); commit(); };
        r.readAsDataURL(f);
      };
      el.appendChild(group('Image', [
        row('Picture', file),
        row('Path', textInput(w, 'path'), 'An image next to the skin, or a program, shortcut or folder (like C:\\Windows\\notepad.exe) to show its icon.'),
        row('Opacity', numInput(w, 'opacity', 'num', 0.05)),
      ]));
      el.appendChild(group('Position', [quad(w, [['x', 'X'], ['y', 'Y'], ['w', 'W (0 = file)'], ['h', 'H (0 = file)']])]));
      el.appendChild(group('Click', [clickInput(w)]));
    }
  }

  // ------------------------------------------------------------------ edits
  function addGroup(list, size) {
    // Make room if the ready-made widget is bigger than the current one.
    if (size) {
      const grow = !widgets.length;
      if (grow || skin.width < size[0]) skin.width = Math.max(grow ? size[0] : skin.width, size[0]);
      if (grow || skin.height < size[1]) skin.height = Math.max(grow ? size[1] : skin.height, size[1]);
    }
    const off = size || !widgets.length ? 0 : (widgets.length % 5) * 6;
    const first = widgets.length;
    for (const raw of list) {
      const w = Wisp.withDefaults(raw.type, raw);
      w.x = Math.min(Math.max(0, skin.width - 20), w.x + off);
      w.y = Math.min(Math.max(0, skin.height - 12), w.y + off);
      widgets.push(w);
    }
    sel = first;
    commit();
  }
  function duplicate(i) {
    const c = JSON.parse(JSON.stringify(widgets[i], (k, v) => k === '_img' ? undefined : v));
    c.x += 8; c.y += 8;
    if (c._src) loadImage(c, c._src);
    widgets.splice(i + 1, 0, c);
    sel = i + 1;
    commit();
  }
  function remove(i) { widgets.splice(i, 1); sel = Math.min(sel, widgets.length - 1); if (sel === i) sel = -1; commit(); }

  // ------------------------------------------------------------ canvas input
  const snapOn = () => $('snap').checked;
  const snap = (v, e) => (snapOn() && !(e && e.altKey)) ? Math.round(v / 2) * 2 : Math.round(v);
  function point(e) { const r = cv.getBoundingClientRect(); return { x: (e.clientX - r.left) / zoom, y: (e.clientY - r.top) / zoom }; }
  function inside(i, p) { const b = Wisp.bounds(widgets[i], skin); return p.x >= b.x && p.y >= b.y && p.x < b.x + b.w && p.y < b.y + b.h; }
  function hit(p) {
    for (let i = widgets.length - 1; i >= 0; i--) if (inside(i, p)) return i;
    return -1;
  }
  let drag = null;
  cv.addEventListener('pointerdown', e => {
    const p = point(e);
    // Clicking the selected element again keeps it, even if a smaller one sits on top.
    if (sel >= 0 && inside(sel, p)) { startMove(e, p); return; }
    sel = hit(p);
    refresh();
    if (sel >= 0) startMove(e, p);
  });
  cv.addEventListener('dblclick', e => {
    // Double-click cycles through stacked elements (e.g. the hands of a clock).
    const p = point(e);
    const under = widgets.map((w, i) => i).filter(i => inside(i, p));
    if (under.length > 1) { const k = under.indexOf(sel); sel = under[(k - 1 + under.length) % under.length]; refresh(); }
  });
  cv.addEventListener('pointermove', e => { if (!drag) cv.style.cursor = hit(point(e)) >= 0 ? 'move' : 'default'; });
  function startMove(e, p) {
    const w = widgets[sel];
    drag = { mode: 'move', p, x: w.x, y: w.y };
    cv.setPointerCapture(e.pointerId);
  }
  $('handle').addEventListener('pointerdown', e => {
    e.stopPropagation();
    const w = widgets[sel];
    const b = Wisp.bounds(w, skin);
    drag = { mode: 'resize', p: point(e), w: b.w, h: b.h, size: w.size };
    $('handle').setPointerCapture(e.pointerId);
  });
  $('skinHandle').addEventListener('pointerdown', e => {
    e.stopPropagation();
    drag = { mode: 'skin', p: point(e), w: skin.width, h: skin.height };
    $('skinHandle').setPointerCapture(e.pointerId);
  });
  function onMove(e) {
    if (!drag) return;
    const p = point(e);
    const dx = p.x - drag.p.x, dy = p.y - drag.p.y;
    if (drag.mode === 'skin') {
      skin.width = Math.max(8, Math.min(4000, snap(drag.w + dx, e)));
      skin.height = Math.max(8, Math.min(4000, snap(drag.h + dy, e)));
      size(); live(); return;
    }
    const w = widgets[sel];
    if (!w) return;
    if (drag.mode === 'move') { w.x = snap(drag.x + dx, e); w.y = snap(drag.y + dy, e); }
    else if (w.type === 'ring' || w.type === 'hand') w.size = Math.max(8, snap(drag.size + Math.max(dx, dy), e));
    else { w.w = Math.max(2, snap(drag.w + dx, e)); w.h = Math.max(2, snap(drag.h + dy, e)); }
    live();
  }
  function onUp() { if (drag) { drag = null; commit(); } }
  [cv, $('handle'), $('skinHandle')].forEach(el => { el.addEventListener('pointermove', onMove); el.addEventListener('pointerup', onUp); el.addEventListener('pointercancel', onUp); });
  $('stage').addEventListener('pointerdown', e => { if (e.target === $('stage')) { sel = -1; refresh(); } });

  document.addEventListener('keydown', e => {
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement.tagName);
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key.toLowerCase() === 'z' && !typing) { e.preventDefault(); e.shiftKey ? redo() : undo(); return; }
    if (mod && e.key.toLowerCase() === 'y' && !typing) { e.preventDefault(); redo(); return; }
    if (typing) return;
    if (e.key === 'Escape') { if (!$('modal').hidden) closeModal(); else { sel = -1; refresh(); } return; }
    if (sel < 0) return;
    if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); remove(sel); return; }
    if (mod && e.key.toLowerCase() === 'd') { e.preventDefault(); duplicate(sel); return; }
    const step = e.shiftKey ? 10 : 1;
    const mv = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
    if (mv) { e.preventDefault(); widgets[sel].x += mv[0]; widgets[sel].y += mv[1]; commit(); }
  });

  // ------------------------------------------------------------- data panel
  function sliders() {
    const defs = [['cpu', 'CPU', 0, 100, 1, v => Math.round(v) + '%'], ['ram', 'Memory', 0, 100, 1, v => Math.round(v) + '%'],
      ['battery', 'Battery', 0, 100, 1, v => Math.round(v) + '%'], ['volume', 'Volume', 0, 100, 1, v => Math.round(v) + '%'],
      ['temp', 'Temp', -10, 45, 1, v => Math.round(v) + '°'], ['netdown', 'Down', 0, 5e6, 1e4, v => Wisp.humanBytes(v)]];
    const box = $('sliders');
    const outs = [];
    for (const [k, label, min, max, step, show] of defs) {
      const r = h('input', { type: 'range', min, max, step, value: sim.v[k] });
      const o = h('output', { text: show(sim.v[k]) });
      r.addEventListener('input', () => {
        if (k !== 'volume' && k !== 'temp') { $('animate').checked = false; sim.animate = false; }
        sim.v[k] = parseFloat(r.value);
        o.textContent = show(sim.v[k]);
        Wisp.pushHistory(hist, widgets, sim);
        draw();
      });
      outs.push(() => { r.value = sim.v[k]; o.textContent = show(sim.v[k]); });
      box.appendChild(h('label', {}, [label, r, o]));
    }
    const music = h('input', { type: 'checkbox', checked: sim.media.playing });
    music.addEventListener('change', () => { sim.media.playing = music.checked; draw(); });
    box.appendChild(h('label', { className: 'check-inline music' }, [music, ' Music playing']));
    $('animate').addEventListener('change', () => { sim.animate = $('animate').checked; });
    return () => outs.forEach(f => f());
  }

  // ----------------------------------------------------------------- export
  function slug(s) { return (s || 'widget').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'widget'; }
  function toast(msg) { const t = $('toast'); t.textContent = msg; t.classList.add('show'); clearTimeout(toast.t); toast.t = setTimeout(() => t.classList.remove('show'), 2400); }
  function openModal(html) { $('modalBody').innerHTML = html; $('modal').hidden = false; }
  function closeModal() { $('modal').hidden = true; }
  $('modalClose').onclick = closeModal;
  $('modal').addEventListener('pointerdown', e => { if (e.target === $('modal')) closeModal(); });

  function download() {
    const blob = new Blob([toml()], { type: 'application/toml' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = slug(skin.name) + '.toml';
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 2000);
  }
  function addToWisp() {
    const opens = widgets.filter(w => w.on_click && !/^(media|volume):/i.test(w.on_click)).length;
    const hasImages = widgets.some(w => w.type === 'image' && !/\.(exe|lnk|url)$/i.test(w.path));
    const needsWeather = widgets.some(w => /\{(temp|weather|place|high|low|feels|rain|wind|humidity|day2)/.test(w.text || '') || /^(temp|feels|high|low|rain|wind|humidity)/.test(w.value || ''));
    openModal(
      '<h3>Add "' + skin.name.replace(/</g, '&lt;') + '" to your desktop</h3>' +
      '<p>Your browser will ask to open <b>Wisp Hub</b>. Allow it, confirm, and the widget appears right away.</p>' +
      '<ol><li>Needs Wisp 0.2 or newer. <a href="/download/WispSetup.exe" download>Get Wisp</a> if you haven\'t.</li>' +
      (opens ? '<li>This widget opens programs or links when clicked. Wisp Hub lists them and asks before keeping them.</li>' : '') +
      (needsWeather ? '<li>Weather: pick your city in Wisp Hub › Settings › Weather.</li>' : '') +
      (hasImages ? '<li>Pictures don\'t travel in the link: copy the image files into your Wisp skins folder afterwards.</li>' : '') +
      '</ol><div class="btns"><a class="btn primary" id="go">Open Wisp Hub</a><button class="btn" id="dl">Download .toml instead</button></div>' +
      '<p class="help" style="margin-top:14px">Without Wisp Hub: save the file into <code>%USERPROFILE%\\Wisp\\skins</code>. Wisp loads it within a second.</p>');
    $('go').href = Wisp.addLink ? Wisp.addLink(toml()) : '#';
    $('go').onclick = () => setTimeout(closeModal, 400);
    $('dl').onclick = () => { download(); closeModal(); };
  }
  function importDialog() {
    openModal('<h3>Import a Wisp skin</h3><p>Paste the contents of a <code>.toml</code> skin file, or open one.</p>' +
      '<textarea id="imp" spellcheck="false" placeholder="[skin]&#10;name = &quot;…&quot;"></textarea><div class="err" id="imperr"></div>' +
      '<div class="btns"><button class="btn primary" id="impgo">Import</button><label class="btn">Open file…<input type="file" id="impfile" accept=".toml,text/plain" hidden></label></div>');
    const go = () => {
      try { load($('imp').value, true); closeModal(); toast('Imported "' + skin.name + '"'); }
      catch (e) { $('imperr').textContent = e.message; }
    };
    $('impgo').onclick = go;
    $('impfile').onchange = () => { const f = $('impfile').files[0]; if (f) f.text().then(t => { $('imp').value = t; go(); }); };
  }
  function loadPreset(id, ask) {
    const p = library.find(x => x.id === id);
    if (ask && widgets.length && !confirm('Replace your current widget with "' + (p ? p.name : id) + '"? (You can undo.)')) return Promise.resolve(false);
    return fetch('/presets/' + encodeURIComponent(id) + '.toml').then(r => { if (!r.ok) throw new Error(r.status); return r.text(); })
      .then(t => { load(t, true); return true; })
      .catch(() => { toast('Couldn\'t load that preset.'); return false; });
  }

  // ------------------------------------------------------------------- init
  const pal = $('palette');
  const addButtons = (title, map, composite) => {
    pal.appendChild(h('div', { className: 'pal-title', text: title }));
    const grid = h('div', { className: 'pal-grid' });
    for (const k in map) {
      const d = map[k];
      const b = h('button', {}, [h('span', { className: 'glyph', text: d.glyph }), h('b', { text: d.label })].concat(d.hint ? [h('span', { text: d.hint })] : []));
      b.onclick = () => addGroup(d.make(), composite ? d.size : null);
      grid.appendChild(b);
    }
    pal.appendChild(grid);
  };
  addButtons('Basics', BASICS, false);
  addButtons('Ready-made', WIDGETS, true);

  const tpl = $('template');
  tpl.appendChild(h('option', { value: '', text: 'Choose a template…' }));
  tpl.appendChild(h('option', { value: '__blank', text: 'Blank widget' }));
  tpl.onchange = () => {
    const v = tpl.value;
    tpl.value = '';
    if (!v) return;
    if (v === '__blank') { if (!widgets.length || confirm('Start a blank widget? (You can undo.)')) load(BLANK, true); return; }
    loadPreset(v, true);
  };
  fetch('/presets/index.json').then(r => r.json()).then(list => {
    library = list;
    const cats = [...new Set(list.map(p => p.category))];
    for (const c of cats) {
      const og = h('optgroup', { label: c });
      for (const p of list.filter(x => x.category === c)) og.appendChild(h('option', { value: p.id, text: p.name }));
      tpl.appendChild(og);
    }
  }).catch(() => { /* offline: templates just won't be listed */ });

  $('zoom').onchange = () => { zoom = parseFloat($('zoom').value); refresh(); };
  const stage = $('stage');
  $('wall').onchange = () => { stage.className = 'stage ' + $('wall').value; };
  stage.classList.add('sunset');
  $('undo').onclick = undo;
  $('redo').onclick = redo;
  $('copy').onclick = () => navigator.clipboard.writeText(toml()).then(() => toast('Skin copied. Paste it into a .toml file in your Wisp skins folder.'));
  $('download').onclick = download;
  $('add').onclick = addToWisp;
  $('import').onclick = importDialog;
  document.querySelectorAll('.tab').forEach(t => t.onclick = () => {
    document.querySelectorAll('.tab').forEach(x => x.classList.toggle('on', x === t));
    $('tab-design').hidden = t.dataset.tab !== 'design';
    $('tab-code').hidden = t.dataset.tab !== 'code';
  });
  const syncSliders = sliders();

  zoom = window.innerWidth < 1300 ? 1.5 : 2;
  $('zoom').value = String(zoom);

  // ?preset=<id> opens a library preset (from the library page or Wisp Hub).
  const wanted = new URLSearchParams(location.search).get('preset');
  let saved = null;
  try { saved = localStorage.getItem(STORE); } catch (e) { /* ignore */ }
  load(BLANK);
  if (wanted) {
    fetch('/presets/index.json').then(r => r.json()).then(l => { library = l; }).catch(() => {}).then(() => loadPreset(wanted, false))
      .then(ok => { if (ok) { past = [snapshot()]; future = []; refresh(); history.replaceState(null, '', '/builder'); } });
  } else if (saved) {
    try { restore(saved); past = [saved]; refresh(); } catch (e) { load(BLANK); }
  } else {
    loadPreset('clock-system', false).then(ok => { if (ok) { past = [snapshot()]; refresh(); } });
  }

  setInterval(() => {
    sim.step();
    Wisp.pushHistory(hist, widgets, sim);
    if (!drag) draw();
    if (sim.animate) syncSliders();
  }, 1000);
  // Visualizers animate at ~25 fps in the preview, only when there is one.
  setInterval(() => {
    if (!Wisp.hasVisualizer(widgets) || document.hidden) return;
    sim.stepBands();
    if (!drag) draw();
  }, 40);
})();
