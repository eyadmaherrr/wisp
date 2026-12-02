// Wisp in the browser: the skin schema, a TOML reader/writer for skin files, simulated live data,
// and a canvas renderer that draws skins the way wisp.exe does (same defaults, same geometry).
(function (root) {
  'use strict';

  // ------------------------------------------------------------------ schema
  // [key, default, kind]. Required keys have default `undefined`.
  const SKIN = [
    ['name', undefined, 'str'], ['x', 80, 'int'], ['y', 80, 'int'], ['width', undefined, 'int'], ['height', undefined, 'int'],
    ['radius', 0, 'num'], ['background', '#00000000', 'color'], ['layer', 'desktop', 'str'], ['click_through', false, 'bool'],
  ];
  const TYPES = {
    text: [['x', undefined, 'num'], ['y', undefined, 'num'], ['w', 0, 'num'], ['h', 0, 'num'], ['text', undefined, 'str'],
      ['font', 'Segoe UI', 'str'], ['size', 13, 'num'], ['weight', 'normal', 'str'], ['color', '#FFFFFF', 'color'],
      ['align', 'left', 'str'], ['valign', 'top', 'str'], ['wrap', false, 'bool'], ['on_click', null, 'str']],
    bar: [['x', undefined, 'num'], ['y', undefined, 'num'], ['w', undefined, 'num'], ['h', undefined, 'num'], ['value', undefined, 'str'],
      ['max', 100, 'num'], ['color', '#FFFFFF', 'color'], ['track', '#FFFFFF20', 'color'], ['radius', null, 'num']],
    ring: [['x', undefined, 'num'], ['y', undefined, 'num'], ['size', undefined, 'num'], ['value', undefined, 'str'],
      ['max', 100, 'num'], ['thickness', 6, 'num'], ['color', '#FFFFFF', 'color'], ['track', '#FFFFFF20', 'color']],
    graph: [['x', undefined, 'num'], ['y', undefined, 'num'], ['w', undefined, 'num'], ['h', undefined, 'num'], ['value', undefined, 'str'],
      ['max', 100, 'num'], ['color', '#FFFFFF', 'color'], ['fill', null, 'color'], ['thickness', 1.5, 'num']],
    rect: [['x', undefined, 'num'], ['y', undefined, 'num'], ['w', undefined, 'num'], ['h', undefined, 'num'],
      ['color', '#FFFFFF20', 'color'], ['radius', 0, 'num'], ['on_click', null, 'str']],
    image: [['x', undefined, 'num'], ['y', undefined, 'num'], ['w', 0, 'num'], ['h', 0, 'num'], ['path', undefined, 'str'],
      ['opacity', 1, 'num'], ['on_click', null, 'str']],
    hand: [['x', undefined, 'num'], ['y', undefined, 'num'], ['size', undefined, 'num'], ['value', undefined, 'str'],
      ['max', 60, 'num'], ['length', 0.8, 'num'], ['tail', 0.15, 'num'], ['width', 3, 'num'], ['color', '#FFFFFF', 'color']],
    calendar: [['x', undefined, 'num'], ['y', undefined, 'num'], ['w', undefined, 'num'], ['h', undefined, 'num'],
      ['font', 'Segoe UI', 'str'], ['size', 12, 'num'], ['color', '#FFFFFFCC', 'color'], ['today', '#66BFFF', 'color'],
      ['dim', '#FFFFFF55', 'color'], ['first_day', 'monday', 'str']],
    visualizer: [['x', undefined, 'num'], ['y', undefined, 'num'], ['w', undefined, 'num'], ['h', undefined, 'num'],
      ['bars', 32, 'int'], ['color', '#66BFFF', 'color'], ['gap', 2, 'num'], ['radius', 1, 'num'], ['mirror', false, 'bool']],
  };

  /// Every value a skin can show, grouped for the builder. Numbers work in bars, rings, graphs, hands and text.
  const VARS = [
    { group: 'Time', items: [
      ['time', 'Time (HH:MM)', 'text'], ['date', 'Date (Wed 2 Dec)', 'text'], ['time:%A', 'Weekday', 'text'],
      ['time:%d %B %Y', 'Long date', 'text'], ['time:%#I:%M %p', '12-hour time', 'text'], ['time:%H:%M:%S', 'Time with seconds', 'text'],
      ['utc+9:%H:%M', 'World clock (UTC+9)', 'text'], ['until:2027-01-01', 'Countdown to a date', 'text'],
      ['hour', 'Hour', 'num'], ['min', 'Minute', 'num'], ['sec', 'Second', 'num'],
      ['clockh', 'Hour (smooth, 0–12)', 'num'], ['clockm', 'Minute (smooth)', 'num']] },
    { group: 'System', items: [
      ['cpu', 'CPU %', 'num'], ['ram', 'Memory %', 'num'], ['disk', 'C: drive used %', 'num'],
      ['disk:D', 'D: drive used %', 'num'], ['diskfree:C', 'C: free space', 'text'], ['uptime', 'Uptime', 'text'],
      ['battery', 'Battery %', 'num'], ['charging', 'Charging (0/1)', 'num']] },
    { group: 'Network', items: [['netdown', 'Download speed', 'num'], ['netup', 'Upload speed', 'num']] },
    { group: 'Weather', items: [
      ['weather_icon', 'Weather icon', 'text'], ['temp', 'Temperature', 'num'], ['weather', 'Conditions', 'text'],
      ['feels', 'Feels like', 'num'], ['high', 'Today high', 'num'], ['low', 'Today low', 'num'], ['rain', 'Rain chance %', 'num'],
      ['humidity', 'Humidity %', 'num'], ['wind', 'Wind', 'num'], ['place', 'Place', 'text'],
      ['day2', 'Tomorrow (weekday)', 'text'], ['weather_icon2', 'Tomorrow icon', 'text'], ['high2', 'Tomorrow high', 'num'], ['low2', 'Tomorrow low', 'num']] },
    { group: 'Media', items: [
      ['title', 'Song / video title', 'text'], ['artist', 'Artist', 'text'], ['album', 'Album', 'text'], ['media_state', 'Playing / Paused', 'text'],
      ['position_text', 'Position (1:23)', 'text'], ['duration_text', 'Length (3:45)', 'text'],
      ['progress', 'Progress %', 'num'], ['playing', 'Playing (0/1)', 'num'], ['volume', 'Volume %', 'num'], ['muted', 'Muted', 'num']] },
  ];
  const NUMERIC_VARS = VARS.flatMap(g => g.items.filter(i => i[2] === 'num').map(i => i[0]));
  const TEXT_VARS = VARS.flatMap(g => g.items.filter(i => i[2] === 'text').map(i => i[0]));
  const LABELS = Object.fromEntries(VARS.flatMap(g => g.items.map(i => [i[0], i[1]])));

  function withDefaults(type, w) {
    const out = Object.assign({ type }, w);
    for (const [k, d] of TYPES[type]) if (out[k] === undefined && d !== undefined) out[k] = d;
    return out;
  }

  // -------------------------------------------------------------------- TOML
  function parseToml(t) {
    const doc = { '': {} };
    let cur = doc[''];
    let i = 0;
    const n = t.length;
    const blank = () => {
      while (i < n) {
        const c = t[i];
        if (c === ' ' || c === '\t' || c === '\r' || c === '\n' || c === '﻿') i++;
        else if (c === '#') { while (i < n && t[i] !== '\n') i++; }
        else break;
      }
    };
    const line = () => { while (i < n && t[i] !== '\n') i++; };
    const str = () => {
      const q = t[i];
      const multi = t.startsWith(q + q + q, i);
      i += multi ? 3 : 1;
      if (multi && t[i] === '\r') i++;
      if (multi && t[i] === '\n') i++;
      let s = '';
      while (i < n) {
        const c = t[i];
        if (multi ? t.startsWith(q + q + q, i) : c === q) { i += multi ? 3 : 1; return s; }
        if (!multi && c === '\n') throw new Error('unterminated string');
        if (q === '"' && c === '\\') {
          const e = t[i + 1];
          i += 2;
          const map = { n: '\n', t: '\t', r: '\r', b: '\b', f: '\f', '"': '"', '\\': '\\' };
          if (e === 'u' || e === 'U') { const len = e === 'u' ? 4 : 8; s += String.fromCodePoint(parseInt(t.substr(i, len), 16)); i += len; }
          else s += map[e] !== undefined ? map[e] : e;
          continue;
        }
        s += c;
        i++;
      }
      throw new Error('unterminated string');
    };
    const value = () => {
      const c = t[i];
      if (c === '"' || c === "'") return str();
      if (c === '[') {
        i++;
        const arr = [];
        for (;;) {
          blank();
          if (i >= n) throw new Error('unterminated array');
          if (t[i] === ']') { i++; return arr; }
          arr.push(value());
          blank();
          if (t[i] === ',') i++;
        }
      }
      const start = i;
      while (i < n && !',]\n\r#'.includes(t[i])) i++;
      const raw = t.slice(start, i).trim();
      if (raw === 'true') return true;
      if (raw === 'false') return false;
      const num = Number(raw.replace(/_/g, ''));
      if (raw !== '' && !Number.isNaN(num)) return num;
      throw new Error('bad value "' + raw + '"');
    };
    while (true) {
      blank();
      if (i >= n) break;
      if (t[i] === '[') {
        const arrayTable = t[i + 1] === '[';
        i += arrayTable ? 2 : 1;
        const end = t.indexOf(']', i);
        if (end < 0) throw new Error('bad table header');
        const name = t.slice(i, end).trim().replace(/^["']|["']$/g, '');
        i = end + (arrayTable ? 2 : 1);
        if (arrayTable) { (doc[name] = doc[name] || []).push(cur = {}); }
        else { cur = doc[name] = doc[name] || {}; }
        line();
        continue;
      }
      let key;
      if (t[i] === '"' || t[i] === "'") key = str();
      else { const m = /^[A-Za-z0-9_-]+/.exec(t.slice(i)); if (!m) throw new Error('bad key near "' + t.slice(i, i + 12) + '"'); key = m[0]; i += key.length; }
      while (t[i] === ' ' || t[i] === '\t') i++;
      if (t[i] !== '=') throw new Error('expected = after ' + key);
      i++;
      while (t[i] === ' ' || t[i] === '\t') i++;
      cur[key] = value();
      line();
    }
    return doc;
  }

  /// TOML text -> { skin, widgets } (throws with a readable message).
  function readSkin(text) {
    const doc = parseToml(text);
    const s = doc.skin;
    if (!s) throw new Error('No [skin] section.');
    for (const k of ['name', 'width', 'height']) if (s[k] === undefined) throw new Error('[skin] needs ' + k + '.');
    const skin = {};
    for (const [k, d] of SKIN) skin[k] = s[k] !== undefined ? s[k] : d;
    const widgets = (Array.isArray(doc.widget) ? doc.widget : []).map((w, idx) => {
      if (!TYPES[w.type]) throw new Error('widget #' + (idx + 1) + ': unknown type "' + w.type + '"');
      return withDefaults(w.type, w);
    });
    return { skin, widgets };
  }

  function q(s) {
    // Single-quoted (literal) when possible, so Windows paths need no escaping.
    if (!/['\x00-\x1f]/.test(s)) return "'" + s + "'";
    return '"' + s.replace(/[\\"]/g, m => '\\' + m).replace(/\n/g, '\\n').replace(/\t/g, '\\t') + '"';
  }
  function num(v) { return String(Math.round(v * 100) / 100); }
  function fmt(kind, v) {
    if (kind === 'bool') return v ? 'true' : 'false';
    if (kind === 'int') return String(Math.round(v));
    if (kind === 'num') return num(v);
    return q(String(v));
  }

  /// { skin, widgets } -> TOML text, leaving out values that equal Wisp's defaults.
  function writeSkin(skin, widgets) {
    let out = '# Made with the Wisp widget builder\n\n[skin]\n';
    for (const [k, d, kind] of SKIN) {
      const v = skin[k];
      if (v === undefined || v === null || v === '') continue;
      if (d !== undefined && v === d) continue;
      out += k + ' = ' + fmt(kind, v) + '\n';
    }
    for (const w of widgets) {
      out += '\n[[widget]]\ntype = "' + w.type + '"\n';
      for (const [k, d, kind] of TYPES[w.type]) {
        const v = w[k];
        if (v === undefined || v === null || v === '') continue;
        if (d !== undefined && d !== null && v === d) continue;
        out += k + ' = ' + fmt(kind, v) + '\n';
      }
    }
    return out;
  }

  // -------------------------------------------------------------------- data
  const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
  const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
  const p2 = (v, nopad) => nopad ? String(v) : String(v).padStart(2, '0');

  /// The same strftime subset as wisp.exe (and Rainmeter), including %# for no padding.
  function strftime(f, d) {
    return f.replace(/%(#?)([a-zA-Z%])/g, (all, np, c) => {
      const nopad = np === '#';
      const h12 = d.getHours() % 12 || 12;
      const doy = Math.floor((d - new Date(d.getFullYear(), 0, 0)) / 864e5);
      switch (c) {
        case 'a': return DAYS[d.getDay()].slice(0, 3);
        case 'A': return DAYS[d.getDay()];
        case 'b': case 'h': return MONTHS[d.getMonth()].slice(0, 3);
        case 'B': return MONTHS[d.getMonth()];
        case 'd': return p2(d.getDate(), nopad);
        case 'e': return String(d.getDate()).padStart(2, ' ');
        case 'H': return p2(d.getHours(), nopad);
        case 'I': return p2(h12, nopad);
        case 'j': return nopad ? String(doy) : String(doy).padStart(3, '0');
        case 'm': return p2(d.getMonth() + 1, nopad);
        case 'M': return p2(d.getMinutes(), nopad);
        case 'p': return d.getHours() < 12 ? 'AM' : 'PM';
        case 'S': return p2(d.getSeconds(), nopad);
        case 'y': return p2(d.getFullYear() % 100);
        case 'Y': return String(d.getFullYear());
        case 'w': return String(d.getDay());
        case 'u': return String(d.getDay() || 7);
        case 'x': return p2(d.getMonth() + 1) + '/' + p2(d.getDate()) + '/' + p2(d.getFullYear() % 100);
        case 'X': case 'T': return p2(d.getHours()) + ':' + p2(d.getMinutes()) + ':' + p2(d.getSeconds());
        case 'R': return p2(d.getHours()) + ':' + p2(d.getMinutes());
        case 'n': return '\n';
        case '%': return '%';
        default: return all;
      }
    });
  }

  function humanBytes(v) {
    const u = ['B', 'KB', 'MB', 'GB', 'TB'];
    let i = 0;
    while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
    return i === 0 ? Math.round(v) + ' ' + u[i] : v.toFixed(1) + ' ' + u[i];
  }
  function mmss(s) { s = Math.max(0, Math.floor(s)); return s >= 3600 ? Math.floor(s / 3600) + ':' + p2(Math.floor(s / 60) % 60) + ':' + p2(s % 60) : Math.floor(s / 60) + ':' + p2(s % 60); }

  const WEATHER = { 0: ['Clear', '☀️', '🌙'], 1: ['Mostly clear', '🌤️', '🌙'], 2: ['Partly cloudy', '⛅', '☁️'], 3: ['Overcast', '☁️', '☁️'],
    45: ['Fog', '🌫️', '🌫️'], 51: ['Drizzle', '🌦️', '🌧️'], 61: ['Rain', '🌧️', '🌧️'], 71: ['Snow', '🌨️', '🌨️'], 80: ['Showers', '🌦️', '🌧️'], 95: ['Thunderstorm', '⛈️', '⛈️'] };

  /// Believable, gently wandering values for previews (or fixed ones from the builder's sliders).
  class Sim {
    constructor() {
      this.v = { cpu: 14, ram: 47, disk: 62, battery: 81, charging: 0, netdown: 220000, netup: 32000, volume: 64, muted: 0, temp: 21 };
      this.fixed = {};
      this.animate = true;
      this.t = 0;
      this.uptime = 3 * 86400 + 5 * 3600 + 12 * 60;
      this.media = { title: 'Midnight City', artist: 'M83', album: "Hurry Up, We're Dreaming", position: 74, duration: 243, playing: true };
      this.bands = new Array(64).fill(0);
      this.phase = 0;
    }
    step() {
      this.t++;
      this.uptime++;
      if (this.media.playing) this.media.position = (this.media.position + 1) % this.media.duration;
      if (!this.animate) return;
      const v = this.v;
      const spike = Math.random() < 0.08 ? 25 + Math.random() * 35 : 0;
      v.cpu = Math.max(1, Math.min(100, v.cpu * 0.7 + (8 + Math.random() * 14) * 0.3 + spike));
      v.ram = Math.max(20, Math.min(92, v.ram + (Math.random() - 0.5) * 1.2));
      v.netdown = Math.max(0, v.netdown * 0.6 + (Math.random() < 0.15 ? 2e6 * Math.random() : 120000 * Math.random()) * 0.4);
      v.netup = Math.max(0, v.netup * 0.6 + 40000 * Math.random() * 0.4);
      if (this.t % 30 === 0) v.battery = Math.max(5, v.battery - 1);
    }
    /// Fake music for visualizer previews, advanced ~25 times a second.
    stepBands() {
      this.phase += 0.04;
      const beat = Math.pow(Math.max(0, Math.sin(this.phase * 9)), 6);
      for (let i = 0; i < 64; i++) {
        const f = i / 63;
        const shape = 0.85 - f * 0.55 + 0.2 * Math.sin(this.phase * 3 + i * 0.35);
        const target = this.media.playing ? Math.max(0, Math.min(1, shape * (0.55 + 0.45 * Math.random()) + beat * (1 - f) * 0.35)) : 0;
        this.bands[i] = target > this.bands[i] ? target : this.bands[i] * 0.82 + target * 0.18;
      }
    }
    bars(n) {
      const out = [];
      for (let i = 0; i < n; i++) {
        const a = Math.floor(i * 64 / n), z = Math.max(a + 1, Math.floor((i + 1) * 64 / n));
        out.push(Math.max(...this.bands.slice(a, Math.min(z, 64))));
      }
      return out;
    }
    weather() {
      return { temp: this.v.temp, feels: this.v.temp - 1, humidity: 48, wind: 12, code: 2, high: this.v.temp + 3, low: this.v.temp - 6, rain: 10,
        code2: 61, high2: this.v.temp - 2, low2: this.v.temp - 8, place: 'Your city' };
    }
    num(k) {
      if (k in this.fixed) return this.fixed[k];
      const d = new Date();
      if (k.startsWith('disk:')) return k.endsWith('D') ? 41 : this.v.disk;
      const w = this.weather();
      const m = this.media;
      switch (k) {
        case 'sec': return d.getSeconds();
        case 'min': return d.getMinutes();
        case 'hour': return d.getHours();
        case 'clockh': return d.getHours() % 12 + d.getMinutes() / 60;
        case 'clockm': return d.getMinutes() + d.getSeconds() / 60;
        case 'temp': case 'feels': case 'humidity': case 'wind': case 'high': case 'low': case 'rain': case 'high2': case 'low2': return w[k];
        case 'playing': return m.playing ? 1 : 0;
        case 'progress': return 100 * m.position / m.duration;
        case 'position': return m.position;
        case 'duration': return m.duration;
      }
      return this.v[k] !== undefined ? this.v[k] : null;
    }
    text(k) {
      const d = new Date();
      if (k.startsWith('time:')) return strftime(k.slice(5), d);
      const utc = /^utc([+-]?[\d.]*)(?::(.*))?$/.exec(k);
      if (utc) {
        const off = parseFloat(utc[1] || '0') || 0;
        const t = new Date(d.getTime() + d.getTimezoneOffset() * 60000 + off * 3600000);
        return strftime(utc[2] || '%H:%M', t);
      }
      if (k.startsWith('until:')) {
        const [y, mo, da] = k.slice(6).split('-').map(Number);
        if (!y || !mo || !da) return null;
        const today = Date.UTC(d.getFullYear(), d.getMonth(), d.getDate());
        const n = Math.round((Date.UTC(y, mo - 1, da) - today) / 864e5);
        return n === 0 ? 'today' : n === 1 ? '1 day' : n === -1 ? '1 day ago' : n > 0 ? n + ' days' : (-n) + ' days ago';
      }
      if (k.startsWith('diskfree:')) return k.endsWith('C') ? '99.4 GB free' : '278.6 GB free';
      if (k.startsWith('disktotal:')) return k.endsWith('C') ? '351.5 GB' : '300.0 GB';
      const w = this.weather();
      const m = this.media;
      switch (k) {
        case 'time': return p2(d.getHours()) + ':' + p2(d.getMinutes());
        case 'date': return DAYS[d.getDay()].slice(0, 3) + ' ' + d.getDate() + ' ' + MONTHS[d.getMonth()].slice(0, 3);
        case 'uptime': {
          const s = this.uptime, dd = Math.floor(s / 86400), h = Math.floor(s % 86400 / 3600), mi = Math.floor(s % 3600 / 60);
          return dd > 0 ? dd + 'd ' + h + 'h' : h > 0 ? h + 'h ' + mi + 'm' : mi + 'm';
        }
        case 'netdown': case 'netup': return humanBytes(this.num(k)) + '/s';
        case 'temp': case 'feels': case 'high': case 'low': case 'high2': case 'low2': return Math.round(w[k]) + '°';
        case 'humidity': case 'rain': return Math.round(w[k]) + '%';
        case 'wind': return Math.round(w.wind) + ' km/h';
        case 'weather': return WEATHER[w.code][0];
        case 'weather_icon': return WEATHER[w.code][1];
        case 'weather2': return WEATHER[w.code2][0];
        case 'weather_icon2': return WEATHER[w.code2][1];
        case 'day2': return DAYS[(d.getDay() + 1) % 7].slice(0, 3);
        case 'place': return w.place;
        case 'title': return m.title;
        case 'artist': return m.artist;
        case 'album': return m.album;
        case 'media_state': return m.playing ? 'Playing' : 'Paused';
        case 'position_text': return mmss(m.position);
        case 'duration_text': return mmss(m.duration);
        case 'muted': return this.v.muted ? 'Muted' : '';
      }
      const v = this.num(k);
      return v === null || v === undefined ? null : String(Math.round(v));
    }
  }

  // ------------------------------------------------------------------ render
  function color(s) {
    const m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(String(s || '').trim());
    if (!m) return 'rgba(255,0,255,1)';
    const n = parseInt(m[1], 16);
    const a = m[2] ? parseInt(m[2], 16) / 255 : 1;
    return 'rgba(' + (n >> 16 & 255) + ',' + (n >> 8 & 255) + ',' + (n & 255) + ',' + a.toFixed(3) + ')';
  }
  const WEIGHTS = { light: 300, normal: 400, semibold: 600, bold: 700 };

  function expand(text, sim) {
    return String(text).replace(/\{([^{}]*)\}/g, (all, name) => {
      const v = sim.text(name);
      return v === null || v === undefined ? all : v;
    });
  }

  function frac(w, sim, fallbackMax) {
    const v = sim.num(w.value);
    if (v === null || v === undefined) return 0;
    const max = w.max > 0 ? w.max : (fallbackMax || 100);
    return Math.max(0, Math.min(1, v / max));
  }

  function roundRect(ctx, x, y, w, h, r) {
    r = Math.max(0, Math.min(r, w / 2, h / 2));
    ctx.beginPath();
    ctx.moveTo(x + r, y);
    ctx.arcTo(x + w, y, x + w, y + h, r);
    ctx.arcTo(x + w, y + h, x, y + h, r);
    ctx.arcTo(x, y + h, x, y, r);
    ctx.arcTo(x, y, x + w, y, r);
    ctx.closePath();
  }

  /// The box a widget occupies (used for selection and hit-testing).
  function bounds(w, skin) {
    switch (w.type) {
      case 'text': {
        const ww = w.w > 0 ? w.w : skin.width - w.x;
        const hh = w.h > 0 ? w.h : w.size * 1.7;
        return { x: w.x, y: w.y, w: Math.max(4, ww), h: Math.max(4, hh) };
      }
      case 'ring': case 'hand': return { x: w.x, y: w.y, w: w.size, h: w.size };
      case 'image': return { x: w.x, y: w.y, w: w.w > 0 ? w.w : (w._iw || 48), h: w.h > 0 ? w.h : (w._ih || 48) };
      default: return { x: w.x, y: w.y, w: w.w, h: w.h };
    }
  }

  function wrapLines(ctx, s, maxW) {
    const out = [];
    for (const para of s.split('\n')) {
      let line = '';
      for (const word of para.split(/(\s+)/)) {
        const tryLine = line + word;
        if (line && ctx.measureText(tryLine.trimEnd()).width > maxW) { out.push(line.trimEnd()); line = word.trimStart(); }
        else line = tryLine;
      }
      out.push(line.trimEnd());
    }
    return out;
  }

  /// A rounded tile with the program's initial, standing in for its icon (browsers can't read app icons).
  function appIcon(ctx, b, path) {
    const name = String(path).split(/[\\/]/).pop().replace(/\.(exe|lnk|url|appref-ms)$/i, '');
    const hue = [...name].reduce((a, c) => a + c.charCodeAt(0) * 7, 0) % 360;
    const g = ctx.createLinearGradient(b.x, b.y, b.x + b.w, b.y + b.h);
    g.addColorStop(0, 'hsl(' + hue + ',70%,62%)');
    g.addColorStop(1, 'hsl(' + ((hue + 40) % 360) + ',70%,48%)');
    ctx.fillStyle = g;
    roundRect(ctx, b.x, b.y, b.w, b.h, Math.min(b.w, b.h) * 0.24);
    ctx.fill();
    ctx.fillStyle = 'rgba(255,255,255,.95)';
    ctx.font = '600 ' + Math.round(Math.min(b.w, b.h) * 0.46) + 'px "Segoe UI", system-ui, sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText((name[0] || '?').toUpperCase(), b.x + b.w / 2, b.y + b.h / 2 + 1);
  }

  function isAppPath(p) { return /\.(exe|lnk|url|appref-ms|cpl|msc)$/i.test(String(p)) || /^[a-z]:\\[^.]*$/i.test(String(p)); }

  /// Draws a skin. `history` is a Map(widget -> number[]) of graph samples, filled by pushHistory().
  function render(ctx, skin, widgets, sim, history) {
    ctx.clearRect(0, 0, skin.width, skin.height);
    ctx.fillStyle = color(skin.background);
    roundRect(ctx, 0, 0, skin.width, skin.height, skin.radius || 0);
    ctx.fill();
    const now = new Date();
    for (const w of widgets) {
      ctx.save();
      switch (w.type) {
        case 'rect':
          ctx.fillStyle = color(w.color);
          roundRect(ctx, w.x, w.y, w.w, w.h, w.radius || 0);
          ctx.fill();
          break;
        case 'text': {
          const b = bounds(w, skin);
          const s = expand(w.text, sim);
          ctx.font = (WEIGHTS[w.weight] || 400) + ' ' + w.size + 'px "' + w.font + '", "Segoe UI", "Segoe UI Emoji", system-ui, sans-serif';
          ctx.fillStyle = color(w.color);
          ctx.textAlign = w.align === 'center' ? 'center' : w.align === 'right' ? 'right' : 'left';
          const tx = w.align === 'center' ? b.x + b.w / 2 : w.align === 'right' ? b.x + b.w : b.x;
          if (w.wrap) {
            ctx.beginPath(); ctx.rect(b.x, b.y, b.w, b.h); ctx.clip();
            const lines = wrapLines(ctx, s, b.w);
            const lh = w.size * 1.33;
            const top = w.valign === 'middle' ? b.y + (b.h - lines.length * lh) / 2 : b.y;
            ctx.textBaseline = 'top';
            lines.forEach((l, k) => ctx.fillText(l, tx, top + k * lh + w.size * 0.18));
          } else if (w.valign === 'middle') { ctx.textBaseline = 'middle'; ctx.fillText(s, tx, b.y + b.h / 2); }
          // DirectWrite puts the first line's top at y with the font's line gap above the glyphs.
          else { ctx.textBaseline = 'top'; ctx.fillText(s, tx, b.y + w.size * 0.22); }
          break;
        }
        case 'bar': {
          const r = w.radius !== null && w.radius !== undefined ? w.radius : w.h / 2;
          ctx.fillStyle = color(w.track);
          roundRect(ctx, w.x, w.y, w.w, w.h, r);
          ctx.fill();
          const f = frac(w, sim);
          if (f > 0) { ctx.fillStyle = color(w.color); roundRect(ctx, w.x, w.y, w.w * f, w.h, r); ctx.fill(); }
          break;
        }
        case 'ring': {
          const r = (w.size - w.thickness) / 2, cx = w.x + w.size / 2, cy = w.y + w.size / 2;
          ctx.lineWidth = w.thickness;
          ctx.strokeStyle = color(w.track);
          ctx.beginPath(); ctx.arc(cx, cy, Math.max(0, r), 0, Math.PI * 2); ctx.stroke();
          const f = frac(w, sim);
          if (f > 0) {
            ctx.strokeStyle = color(w.color);
            ctx.lineCap = 'round';
            ctx.beginPath(); ctx.arc(cx, cy, Math.max(0, r), -Math.PI / 2, -Math.PI / 2 + f * Math.PI * 2); ctx.stroke();
          }
          break;
        }
        case 'hand': {
          const r = w.size / 2, cx = w.x + r, cy = w.y + r;
          const a = -Math.PI / 2 + frac(w, sim, 60) * Math.PI * 2;
          ctx.strokeStyle = color(w.color);
          ctx.lineWidth = w.width;
          ctx.lineCap = 'round';
          ctx.beginPath();
          ctx.moveTo(cx - Math.cos(a) * w.tail * r, cy - Math.sin(a) * w.tail * r);
          ctx.lineTo(cx + Math.cos(a) * w.length * r, cy + Math.sin(a) * w.length * r);
          ctx.stroke();
          break;
        }
        case 'calendar': {
          const y = now.getFullYear(), m = now.getMonth(), d = now.getDate();
          const days = new Date(y, m + 1, 0).getDate(), prevDays = new Date(y, m, 0).getDate();
          const firstDow = new Date(y, m, 1).getDay();
          const mon = w.first_day !== 'sunday';
          const lead = mon ? (firstDow + 6) % 7 : firstDow;
          const cw = w.w / 7, ch = w.h / 7;
          const names = mon ? ['Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa', 'Su'] : ['Su', 'Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa'];
          ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
          ctx.font = '600 ' + w.size + 'px "' + w.font + '", "Segoe UI", system-ui, sans-serif';
          ctx.fillStyle = color(w.dim);
          names.forEach((n, c) => ctx.fillText(n, w.x + c * cw + cw / 2, w.y + ch / 2));
          for (let cell = 0; cell < 42; cell++) {
            const row = Math.floor(cell / 7), col = cell % 7, n = cell - lead + 1;
            const inside = n >= 1 && n <= days;
            const label = n < 1 ? prevDays + n : n > days ? n - days : n;
            const cx = w.x + col * cw + cw / 2, cy = w.y + (row + 1) * ch + ch / 2;
            if (inside && n === d) {
              ctx.fillStyle = color(w.today);
              ctx.beginPath(); ctx.arc(cx, cy, Math.min(cw, ch) * 0.42, 0, Math.PI * 2); ctx.fill();
              ctx.fillStyle = '#fff';
              ctx.font = '600 ' + w.size + 'px "' + w.font + '", "Segoe UI", system-ui, sans-serif';
            } else {
              ctx.fillStyle = color(inside ? w.color : w.dim);
              ctx.font = '400 ' + w.size + 'px "' + w.font + '", "Segoe UI", system-ui, sans-serif';
            }
            ctx.fillText(String(label), cx, cy + 0.5);
          }
          break;
        }
        case 'visualizer': {
          const v = sim.bars(Math.max(1, Math.min(128, w.bars | 0)));
          const n = v.length;
          const bw = Math.max(1, (w.w - w.gap * (n - 1)) / n);
          ctx.fillStyle = color(w.color);
          v.forEach((x, k) => {
            const hgt = Math.max(w.mirror ? 2 : 1.5, x * w.h);
            const bx = w.x + k * (bw + w.gap);
            const by = w.mirror ? w.y + (w.h - hgt) / 2 : w.y + w.h - hgt;
            roundRect(ctx, bx, by, bw, hgt, Math.min(w.radius, bw / 2));
            ctx.fill();
          });
          break;
        }
        case 'graph': {
          const h = history && history.get(w);
          if (!h || h.length < 2) break;
          const cap = Math.max(2, Math.min(1200, Math.ceil(w.w / 2) + 1));
          const step = w.w / (cap - 1);
          const max = w.max > 0 ? w.max : Math.max(1e-9, ...h);
          const pts = h.map((v, j) => [w.x + w.w - (h.length - 1 - j) * step, w.y + w.h - Math.max(0, Math.min(1, v / max)) * w.h]);
          if (w.fill) {
            ctx.fillStyle = color(w.fill);
            ctx.beginPath(); ctx.moveTo(pts[0][0], w.y + w.h);
            for (const p of pts) ctx.lineTo(p[0], p[1]);
            ctx.lineTo(pts[pts.length - 1][0], w.y + w.h); ctx.closePath(); ctx.fill();
          }
          ctx.strokeStyle = color(w.color);
          ctx.lineWidth = w.thickness;
          ctx.lineJoin = 'round'; ctx.lineCap = 'round';
          ctx.beginPath(); ctx.moveTo(pts[0][0], pts[0][1]);
          for (const p of pts.slice(1)) ctx.lineTo(p[0], p[1]);
          ctx.stroke();
          break;
        }
        case 'image': {
          const b = bounds(w, skin);
          ctx.globalAlpha = Math.max(0, Math.min(1, w.opacity));
          if (w._img && w._img.complete) ctx.drawImage(w._img, b.x, b.y, b.w, b.h);
          else if (isAppPath(w.path)) appIcon(ctx, b, w.path);
          else {
            ctx.strokeStyle = 'rgba(255,255,255,.35)'; ctx.setLineDash([4, 3]);
            ctx.strokeRect(b.x + 0.5, b.y + 0.5, b.w - 1, b.h - 1);
          }
          break;
        }
      }
      ctx.restore();
    }
  }

  function hasVisualizer(widgets) { return widgets.some(w => w.type === 'visualizer'); }

  /// wisp://add?toml=<base64url>: Wisp Hub catches this link and offers to add the widget.
  function addLink(toml) {
    const bytes = new TextEncoder().encode(toml);
    let bin = '';
    for (let i = 0; i < bytes.length; i += 8192) bin += String.fromCharCode.apply(null, bytes.subarray(i, i + 8192));
    return 'wisp://add?toml=' + btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  }

  function pushHistory(history, widgets, sim) {
    for (const w of widgets) {
      if (w.type !== 'graph') continue;
      const cap = Math.max(2, Math.min(1200, Math.ceil(w.w / 2) + 1));
      let h = history.get(w);
      if (!h) {
        // Start full so a new graph doesn't look empty: seed with plausible past values.
        h = [];
        const base = sim.num(w.value) || 0;
        for (let i = 0; i < cap; i++) h.push(Math.max(0, base * (0.6 + Math.random() * 0.8)));
        history.set(w, h);
      }
      h.push(sim.num(w.value) || 0);
      while (h.length > cap) h.shift();
    }
  }

  root.Wisp = { SKIN, TYPES, VARS, LABELS, NUMERIC_VARS, TEXT_VARS, withDefaults, parseToml, readSkin, writeSkin, Sim, render, pushHistory,
    bounds, color, humanBytes, strftime, hasVisualizer, addLink };
})(window);
