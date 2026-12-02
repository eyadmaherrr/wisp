// Live Wisp widgets on the homepage, drawn with the same renderer the builder uses.
(function () {
  'use strict';
  const RINGS = `[skin]
name = "Rings"
width = 260
height = 190
radius = 16
background = "#121420D1"
[[widget]]
type = "ring"
x = 35
y = 14
size = 80
value = "cpu"
thickness = 8
color = "#66BFFF"
[[widget]]
type = "text"
x = 35
y = 14
w = 80
h = 80
text = "{cpu}%"
size = 16
weight = "semibold"
align = "center"
valign = "middle"
[[widget]]
type = "ring"
x = 145
y = 14
size = 80
value = "ram"
thickness = 8
color = "#A68CFF"
[[widget]]
type = "text"
x = 145
y = 14
w = 80
h = 80
text = "{ram}%"
size = 16
weight = "semibold"
align = "center"
valign = "middle"
[[widget]]
type = "text"
x = 18
y = 102
w = 112
text = "CPU history"
size = 11
color = "#FFFFFF99"
[[widget]]
type = "text"
x = 130
y = 102
w = 112
text = "{date}"
size = 11
color = "#FFFFFF99"
align = "right"
[[widget]]
type = "graph"
x = 18
y = 124
w = 224
h = 50
value = "cpu"
color = "#66BFFF"
fill = "#66BFFF30"`;

  const CLOCK = `[skin]
name = "Big clock"
width = 300
height = 110
[[widget]]
type = "text"
x = 0
y = 0
w = 300
h = 80
text = "{time}"
font = "Segoe UI Variable Display"
size = 64
weight = "light"
align = "center"
[[widget]]
type = "text"
x = 0
y = 78
w = 300
text = "{date}"
size = 15
color = "#FFFFFFB0"
align = "center"`;

  const NET = `[skin]
name = "Network"
width = 220
height = 92
radius = 14
background = "#0E0F17C8"
[[widget]]
type = "text"
x = 14
y = 10
text = "↓ {netdown}"
size = 13
weight = "semibold"
color = "#66BFFF"
[[widget]]
type = "text"
x = 14
y = 10
w = 192
text = "↑ {netup}"
size = 13
color = "#A68CFF"
align = "right"
[[widget]]
type = "graph"
x = 14
y = 38
w = 192
h = 40
value = "netdown"
max = 0
color = "#66BFFF"
fill = "#66BFFF26"`;

  const sim = new Wisp.Sim();
  const live = [];

  function mount(parent, toml, place) {
    const { skin, widgets } = Wisp.readSkin(toml);
    const c = document.createElement('canvas');
    parent.appendChild(c);
    const item = { c, skin, widgets, hist: new Map(), place };
    live.push(item);
    return item;
  }

  function layout() {
    for (const it of live) {
      const host = it.c.parentElement;
      const scale = it.place.scale(host);
      const dpr = window.devicePixelRatio || 1;
      it.scale = scale;
      it.c.style.width = it.skin.width * scale + 'px';
      it.c.style.height = it.skin.height * scale + 'px';
      it.c.width = Math.round(it.skin.width * scale * dpr);
      it.c.height = Math.round(it.skin.height * scale * dpr);
      it.ctx = it.c.getContext('2d');
      it.ctx.setTransform(scale * dpr, 0, 0, scale * dpr, 0, 0);
      it.place.at(it.c, host);
    }
  }

  function draw() {
    for (const it of live) Wisp.render(it.ctx, it.skin, it.widgets, sim, it.hist);
  }

  const desk = document.getElementById('desk');
  if (desk) {
    const s = h => Math.min(1, h.clientWidth / 560);
    mount(desk, CLOCK, { scale: s, at: (c) => { c.style.left = '6%'; c.style.top = '9%'; } });
    mount(desk, RINGS, { scale: s, at: (c) => { c.style.right = '5%'; c.style.top = '7%'; } });
    mount(desk, NET, { scale: s, at: (c) => { c.style.left = '7%'; c.style.top = '47%'; } });
  }
  const teaser = document.getElementById('teaser-stage');
  if (teaser) mount(teaser, RINGS, { scale: h => Math.min(0.9, (h.clientWidth - 24) / 260), at: () => {} });

  for (const it of live) for (let i = 0; i < 3; i++) Wisp.pushHistory(it.hist, it.widgets, sim);
  layout();
  draw();
  window.addEventListener('resize', () => { layout(); draw(); });
  setInterval(() => {
    sim.step();
    for (const it of live) Wisp.pushHistory(it.hist, it.widgets, sim);
    draw();
  }, 1000);
})();
