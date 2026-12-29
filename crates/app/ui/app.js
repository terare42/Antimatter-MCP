// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

'use strict';
/* ---- language and small helpers ---- */
let words = STRINGS.tr, locale = 'tr', plural = new Intl.PluralRules('tr');
function t(key, ...fill) {
  let text = words[key] ?? STRINGS.en[key] ?? key;
  if (typeof text === 'object') text = text[plural.select(fill.find(x => typeof x === 'number') ?? 0)] ?? text.other;
  return text.replace(/\{(\d)\}/g, (_, i) => typeof fill[i] === 'number' ? number(fill[i]) : fill[i]);
}
/** The window speaks Turkish until another language is chosen in the settings. */
function speak(code) {
  locale = Object.hasOwn(LANGUAGES, code) ? code : 'tr'; words = STRINGS[locale]; plural = new Intl.PluralRules(locale);
  document.documentElement.lang = locale; document.documentElement.dir = locale === 'ar' ? 'rtl' : 'ltr';
}
const $ = (what, root = document) => root.querySelector(what);

/** Builds an element: h('p.small.soft', {title: 'x'}, 'text', child). Text always goes in as text, never as markup. */
function h(tag, props, ...kids) {
  const [name, ...classes] = tag.split('.'), el = document.createElement(name || 'div');
  if (classes.length) el.className = classes.join(' ');
  for (const [key, value] of Object.entries(props ?? {})) {
    if (value == null || (value === false && key !== 'spellcheck')) continue;
    if (key.startsWith('on')) el.addEventListener(key.slice(2), value);
    else if (key in el && !key.startsWith('aria')) el[key] = value;
    else el.setAttribute(key, value);
  }
  el.append(...kids.flat().filter(k => k != null && k !== false));
  return el;
}
const number = n => n.toLocaleString(locale);
/** 2.1B. Hindi and Indonesian have no clear short form; browsers know none for Azerbaijani. */
const short = n => {
  if (locale === 'az') {
    const [unit, name] = [[1e9, ' mlrd'], [1e6, ' mln'], [1e3, ' min']].find(([least]) => n >= least) ?? [1, ''];
    return (n / unit).toLocaleString(locale, {maximumFractionDigits: 1}) + name;
  }
  return new Intl.NumberFormat(locale, {notation: 'compact', compactDisplay: ['hi', 'id'].includes(locale) ? 'long' : 'short', maximumFractionDigits: 1}).format(n);
};
const size = b => { const i = b >= 1e9 ? 1e9 : 1e6; return (b / i).toLocaleString(locale, {maximumFractionDigits: 1}) + (i === 1e9 ? ' GB' : ' MB'); };
function when(ms) {
  if (!ms) return '';
  const d = new Date(ms), now = new Date(), time = {hour: '2-digit', minute: '2-digit'};
  if (d.toDateString() === now.toDateString()) return d.toLocaleTimeString(locale, time);
  return d.toLocaleString(locale, d.getFullYear() === now.getFullYear() ? {day: 'numeric', month: 'short', ...time} : {day: 'numeric', month: 'short', year: 'numeric'});
}
const daily = (ms, more) => new Date(ms).toLocaleDateString(locale, {day: 'numeric', month: 'long', ...more});
const clock = ms => new Date(ms).toLocaleTimeString(locale, {hour: '2-digit', minute: '2-digit'});
/** YYYY-MM-DD of the local day `days` after `ms`. */
function dayOf(ms, days = 0) {
  const d = new Date(ms); d.setHours(12, 0, 0, 0); d.setDate(d.getDate() + days);
  return [d.getFullYear(), d.getMonth() + 1, d.getDate()].map(n => String(n).padStart(2, '0')).join('-');
}
/** The archive keeps no exact token count; four characters are close to one token. */
const tokens = chars => Math.round(chars / 4);
const later = (ms, run) => { let timer; return (...a) => { clearTimeout(timer); timer = setTimeout(() => run(...a), ms); }; };
const fold = s => s.toLocaleLowerCase('tr').replaceAll('ı', 'i').normalize('NFD').replace(/\p{M}/gu, '');
const plain = s => s.replace(/\r\n?/g, '\n').trim();

/* ---- asking the native side ---- */
const PATIENCE = {import_chats: 0, summary_save: 0, private_folder_add: 0, installed_check: 0, backup: 0, connect: 0, disconnect: 0, update: 0, update_get: 0, traces: 0, purge: 0, leaks: 0, mask: 0, delete: 0, forget: 0, restore: 0, empty_trash: 0, compressible: 0, compress: 0, everything: 0, forget_everything: 0, restore_backup: 0, project_map: 0, map_about: 0, servers_find: 90, server_add: 90};
const BRAIN_CHARS = 8000;
class Trouble extends Error { constructor(code, text) { super(text); this.code = code; } }
function ask(command, args = {}) {
  const limit = PATIENCE[command] ?? 45;
  const answer = window.__TAURI__.core.invoke(command, args).catch(e => {
    const code = e?.code ?? 'failed';
    throw new Trouble(code, words[code] && code !== 'failed' ? t(code, BRAIN_CHARS) : e?.text ?? String(e));
  });
  if (!limit) return answer;
  let timer;
  const late = new Promise((_, no) => { timer = setTimeout(() => no(new Trouble('late', t('timeout', limit))), limit * 1000); });
  return Promise.race([answer, late]).finally(() => clearTimeout(timer));
}
const toasts = $('#toasts');
/** An open dialog covers everything outside it, so messages move into the topmost one. */
const raise = () => ([...document.querySelectorAll('dialog[open]')].at(-1) ?? document.body).append(toasts);
document.addEventListener('close', raise, true);
function toast(text, bad) {
  const go = () => { el.classList.add('going'); setTimeout(() => el.remove(), 220); };
  const el = h('div.toast', {role: bad ? 'alert' : null}, h('span', {}, text), h('button', {onclick: go}, t('close')));
  raise();
  toasts.append(el);
  while (toasts.children.length > 3) toasts.firstChild.remove();
  if (!bad) setTimeout(go, 7000);
}
const sorry = e => toast(t('failed', e.message), true);
/** Runs a button's work once at a time and says what went wrong. */
const press = run => async e => {
  const el = e.currentTarget;
  if (el.ariaBusy === 'true') return;
  el.ariaBusy = 'true';
  try { await run(e); } catch (x) { sorry(x); } finally { el.ariaBusy = null; }
};

/* ---- unsaved text: kept outside the page, so that nothing typed is ever lost ---- */
let general = '*', drafts = {};
const writeDrafts = later(400, () => ask('keep_drafts', {text: JSON.stringify(drafts)}).catch(e => toast(t('drafts_failed', e.message), true)));
function setDraft(key, draft) {
  if (draft) drafts[key] = draft; else if (key in drafts) delete drafts[key]; else return;
  writeDrafts(); showPlaces();
}

/* ---- parts ---- */
/** One sign for each place, drawn on 45 and 90 degrees only. `f` is a filled shape, `s` a line. */
const SIGNS = {
  general: [['s', 'M12 12V5M12 12 6 18M12 12l6 6'], ['f', 'M12 2a3 3 0 1 1 0 6 3 3 0 0 1 0-6ZM6 15a3 3 0 1 1 0 6 3 3 0 0 1 0-6ZM18 15a3 3 0 1 1 0 6 3 3 0 0 1 0-6Z']],
  chats: [['f', 'M2 3h13v10H9l-4 4v-4H2Z'], ['f', 'M17 8h5v10h-3v4l-4-4H9l3-3h5Z']],
  search: [['s', 'M10 4a6 6 0 1 1 0 12 6 6 0 0 1 0-12ZM14.5 14.5 21 21']],
  care: [['f', 'M9 2h6v3H9Z'], ['f', 'M4 4h4v2h8V4h4v18H4Z'], ['cut', 'm8 14 3 3 5-6']],
  notes: [['f', 'M4 2h10l6 6v14H4Z'], ['cut', 'M8 12h8M8 17h8']],
  catalog: [['f', 'M3 3h8v8H3ZM3 13h8v8H3ZM13 13h8v8h-8ZM17 1l5.5 5.5L17 12l-5.5-5.5Z']],
  timeline: [['s', 'M2 12h20'], ['f', 'M3 3h6v6H3ZM9 15h6v6H9ZM15 3h6v6h-6Z']],
  ledger: [['f', 'M3 2h18v20H3Z'], ['cut', 'M8 2v20M12 8h5M12 13h5']],
  servers: [['f', 'M3 2h18v8H3ZM3 14h18v8H3Z'], ['cut', 'M6 6h5M6 18h5'], ['s', 'M12 10v4']],
  map: [['s', 'M6 6h12v12M6 6l12 12'], ['f', 'M2 2h8v8H2ZM15 3h6v6h-6ZM14 14h8v8h-8Z']],
  usage: [['f', 'M2 13h5v9H2ZM9.5 7h5v15h-5ZM17 2h5v20h-5Z']],
  settings: [['s', 'M2 7h20M2 17h20'], ['f', 'M8 3a4 4 0 1 1 0 8 4 4 0 0 1 0-8ZM16 13a4 4 0 1 1 0 8 4 4 0 0 1 0-8Z']],
};
function sign(name) {
  const make = (tag, props) => { const el = document.createElementNS('http://www.w3.org/2000/svg', tag); for (const [k, v] of Object.entries(props)) el.setAttribute(k, v); return el; };
  const svg = make('svg', {viewBox: '0 0 24 24', class: 'sign', 'aria-hidden': 'true'});
  svg.append(...SIGNS[name].map(([kind, d]) => make('path', {class: kind, d})));
  return svg;
}
/** A row of choices. The highlight glides for the mouse and jumps for the keyboard. */
function pick(options, chosen, change, label) {
  const top = h('div.top', {'aria-hidden': 'true'}, options.map(([, text]) => h('span', {}, text)));
  const buttons = options.map(([value, text]) => h('button', {type: 'button', 'aria-pressed': 'false', onclick: e => { if (value === chosen) return; box.classList.toggle('slide', e.detail > 0); chosen = value; place(); change(value); }}, text));
  const box = h('div.pick', {role: 'group', 'aria-label': label}, h('div', {}, buttons), top);
  function place() {
    const at = options.findIndex(([v]) => v === chosen), b = buttons[at];
    buttons.forEach((x, i) => x.setAttribute('aria-pressed', i === at));
    if (!b || !box.offsetWidth) return;
    top.style.setProperty('--l', b.offsetLeft + 'px');
    top.style.setProperty('--r', box.offsetWidth - b.offsetLeft - b.offsetWidth + 'px');
  }
  new ResizeObserver(place).observe(box);
  box.set = value => { chosen = value; box.classList.remove('slide'); place(); };
  return box;
}
function toggle(on, label, change) {
  const el = h('button.switch', {role: 'switch', 'aria-checked': String(on), 'aria-label': label, onclick: press(async () => {
    const next = el.getAttribute('aria-checked') !== 'true';
    el.setAttribute('aria-checked', next);
    try { await change(next); } catch (e) { el.setAttribute('aria-checked', !next); throw e; }
  })});
  return el;
}
/** A button that asks in place, with the focus on the way out. `sure` may first look what it is about; without an answer nothing is asked. */
function remover(label, sure, run, cls = 'quiet', yes = t('remove'), tone = 'bad') {
  const box = h('div.act.row');
  const rest = () => { box.classList.remove('asking'); box.replaceChildren(h('button.btn.' + cls, {onclick: press(check)}, label)); };
  const check = async () => {
    let text = sure;
    if (typeof sure === 'function') { $('button', box).textContent = t('working'); try { text = await sure(); } finally { rest(); } }
    if (!text) return hold($('button', box));
    box.classList.add('asking');
    const no = h('button.btn', {onclick: () => { rest(); $('button', box).focus(); }}, t('cancel'));
    box.replaceChildren(h('span.small', {}, text), no, h('button.btn.' + tone, {onclick: press(async () => {
      try { await run(); } catch (e) { if (typeof sure === 'function') { rest(); hold($('button', box)); } throw e; }
    })}, yes));
    if (box.isConnected) no.focus();
  };
  box.addEventListener('keydown', e => { if (e.key === 'Escape' && box.classList.contains('asking')) { e.stopPropagation(); rest(); $('button', box).focus(); } });
  rest();
  return box;
}
/** Deletes everything that contains a text: counts first, then asks in place with the number. */
function sweeper(text, after) {
  const box = h('div.sweep.row');
  const rest = () => { box.classList.remove('asking'); box.replaceChildren(h('button.btn.quiet', {onclick: press(count)}, t('purge'))); };
  async function count() {
    const n = await ask('traces', {text});
    if (!n) return toast(t('purge_none'));
    const no = h('button.btn', {onclick: () => { rest(); $('button', box).focus(); }}, t('cancel'));
    box.classList.add('asking');
    box.replaceChildren(h('span.small.grow', {}, t('purge_sure', n)), no, h('button.btn.bad', {onclick: press(async () => {
      try { told(await ask('purge', {text, count: n})); } catch (e) { rest(); $('button', box).focus(); throw e; }
      await after();
    })}, t('remove')));
    if (box.isConnected) no.focus();
  }
  box.addEventListener('keydown', e => { if (e.key === 'Escape' && box.classList.contains('asking')) { e.stopPropagation(); rest(); $('button', box).focus(); } });
  rest();
  return box;
}
const binned = () => toast(t('trashed'));
const told = wiped => toast(t(wiped ? 'removed' : 'removed_later'));
function marked(text, terms) {
  const out = [];
  let from = 0;
  const flat = [...text].map(c => { const f = fold(c); return f.length === c.length ? f : c; }).join('');
  const spots = terms.filter(Boolean).flatMap(w => { const at = []; for (let i = flat.indexOf(w); i >= 0; i = flat.indexOf(w, i + w.length)) at.push([i, i + w.length]); return at; }).sort((a, b) => a[0] - b[0]);
  for (const [a, b] of spots) { if (a < from) continue; out.push(text.slice(from, a), h('mark', {}, text.slice(a, b))); from = b; }
  return [...out, text.slice(from)];
}
const openText = (title, about, text) => openBox(title, about, h('pre.code', {}, text));
function openBox(title, about, ...inside) {
  const box = h('dialog', {'aria-label': title, onclose: () => setTimeout(() => box.remove(), 200), onclick: e => { if (e.target === box) box.close(); }},
    h('header', {}, h('div.grow', {}, h('h2.line1', {}, title), about && h('p.soft.small.line1', {}, about)), h('button.btn', {onclick: () => box.close()}, t('close'))),
    h('div.body', {tabIndex: 0}, ...inside));
  document.body.append(box); box.showModal();
}

/* ---- strips: chats or messages as a skyline of flat blocks ---- */
const tip = h('div', {id: 'tip'});
let tipTimer, tipWarm = 0;
function showTip(text, x, y) {
  tip.textContent = text;
  const place = () => {
    const w = tip.offsetWidth;
    tip.style.left = Math.max(8, Math.min(innerWidth - w - 8, x - w / 2)) + 'px';
    tip.style.top = y - tip.offsetHeight - 8 + 'px';
  };
  place();
  clearTimeout(tipTimer);
  if (Date.now() - tipWarm < 300 || tip.classList.contains('on')) tip.classList.add('on'); else tipTimer = setTimeout(() => tip.classList.add('on'), 250);
}
function hideTip() { clearTimeout(tipTimer); if (tip.classList.contains('on')) tipWarm = Date.now(); tip.classList.remove('on'); }
/** items: [{height 0–1, colour, text}]. `go(i)` runs on a click and on Enter. `live` marks where the reader is. */
function strip(items, label, go, live) {
  const canvas = h('canvas', {tabIndex: 0, role: 'slider', 'aria-label': label, 'aria-valuemin': 1, 'aria-valuemax': items.length});
  let at = items.length - 1, pointer = -1, marks = [], group = 1;
  const pen = canvas.getContext('2d');
  /** More items than room: neighbours share a line as tall as the tallest and in the colour most of them have. */
  function gather(w) {
    const lines = Math.min(items.length, Math.max(1, Math.floor(w / (items.length * 2 > w ? 6 : 2))));
    if (marks.length === lines) return;
    group = items.length / lines;
    marks = Array.from({length: lines}, (_, n) => {
      const some = items.slice(Math.ceil(n * group), Math.max(Math.ceil((n + 1) * group), Math.ceil(n * group) + 1)), votes = {};
      for (const it of some) votes[it.colour] = (votes[it.colour] ?? 0) + 1;
      return {height: Math.max(...some.map(it => it.height)), colour: Object.keys(votes).reduce((a, b) => votes[b] > votes[a] ? b : a)};
    });
    if (lines === items.length) { group = 1; marks = items; }
  }
  const lineOf = i => Math.min(marks.length - 1, Math.floor(i / group));
  const middle = i => { const r = canvas.getBoundingClientRect(); return [r.left + (lineOf(i) + .5) * r.width / marks.length, r.top]; };
  function draw() {
    const w = canvas.clientWidth, tall = canvas.clientHeight, sharp = devicePixelRatio || 1;
    if (!w) return;
    gather(w);
    canvas.width = w * sharp; canvas.height = tall * sharp; pen.scale(sharp, sharp);
    const probe = {}, step = w / marks.length, wide = Math.min(step - (step >= 6 ? 1 : 0), live ? 14 : 72);
    const colour = name => probe[name] ??= (canvas.style.color = `var(--${name})`, getComputedStyle(canvas).color);
    const lit = [pointer >= 0 && lineOf(pointer), (live || document.activeElement === canvas) && lineOf(at)];
    marks.forEach((it, n) => { const high = Math.max(3, it.height * (tall - 6)); pen.fillStyle = colour(lit.includes(n) ? 'chosen' : it.colour); pen.fillRect(n * step, tall - high, wide, high); });
    if (live) { pen.fillStyle = colour('chosen'); pen.fillRect(Math.round(lineOf(at) * step + wide / 2) - 1, 0, 2, tall); }
    canvas.style.color = '';
  }
  const say = () => { canvas.setAttribute('aria-valuenow', at + 1); canvas.setAttribute('aria-valuetext', items[at]?.text ?? ''); };
  const spot = e => { const r = canvas.getBoundingClientRect(); const n = Math.max(0, Math.min(marks.length - 1, Math.floor((e.clientX - r.left) / r.width * marks.length))); return Math.min(items.length - 1, Math.ceil(n * group)); };
  canvas.addEventListener('pointermove', e => {
    pointer = spot(e); draw();
    showTip(items[pointer].text, ...middle(pointer));
  });
  canvas.addEventListener('pointerleave', () => { pointer = -1; draw(); hideTip(); });
  canvas.addEventListener('click', e => { at = spot(e); say(); draw(); hideTip(); go(at); });
  canvas.addEventListener('keydown', e => {
    const leap = Math.max(1, Math.round(items.length / 20)), step = Math.max(1, Math.round(group));
    const to = {ArrowLeft: at - step, ArrowRight: at + step, PageUp: at - leap, PageDown: at + leap, Home: 0, End: items.length - 1}[e.key];
    if (to !== undefined) {
      e.preventDefault(); at = Math.max(0, Math.min(items.length - 1, to)); say(); draw();
      showTip(items[at].text, ...middle(at));
    } else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); hideTip(); go(at); }
  });
  canvas.addEventListener('blur', () => { hideTip(); draw(); });
  canvas.addEventListener('focus', draw);
  new ResizeObserver(draw).observe(canvas);
  canvas.redraw = draw;
  canvas.move = i => { if (i !== at && i >= 0) { at = i; say(); draw(); } };
  say();
  return canvas;
}
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => document.querySelectorAll('canvas').forEach(c => c.redraw?.()));

/* ---- brain editor ---- */
/** Splits a brain into named sections. A name is a heading line or words in capitals, with or without a colon. */
function sections(text) {
  const out = [{name: '', lines: []}];
  for (const line of text.split('\n')) {
    const m = line.match(/^#{1,4}\s+(.+?):?\s*$/) ?? line.match(/^((?=.*\p{Lu}{3})[\p{Lu}\p{N}][\p{Lu}\p{N} \/&’'-]{2,40})(?::\s*(.*))?$/u);
    if (m) out.push({name: m[1], lines: m[2] ? [m[2]] : []}); else out.at(-1).lines.push(line);
  }
  return out.filter(s => s.name || s.lines.some(l => l.trim()));
}
function prose(lines) {
  const out = [];
  let ul = null, p = null;
  for (const line of lines) {
    const item = line.match(/^\s*[-*•]\s+(.*)$/);
    if (!line.trim()) { ul = p = null; continue; }
    if (item) { p = null; if (!ul) out.push(ul = h('ul')); ul.append(h('li', {dir: 'auto'}, item[1])); }
    else if (ul && /^\s/.test(line)) ul.lastChild.append(' ' + line.trim());
    else { ul = null; if (p) p.append('\n' + line); else out.push(p = h('p', {dir: 'auto'}, line)); }
  }
  return out;
}
/** One state for each brain, shared by every place that shows it. */
const brains = new Map();
function brainState(id, brain) {
  let s = brains.get(id);
  if (!s) brains.set(id, s = {base: brain, text: drafts['b:' + id]?.text ?? brain.text, theirs: null});
  // Nothing typed: the shared state follows the archive, or an old text would be shown and saved over a newer one.
  if (!dirty(s)) { s.base = brain; s.text = brain.text; s.theirs = null; }
  if (drafts['b:' + id] && drafts['b:' + id].seen !== brain.saved && brain.saved !== s.base.saved) s.theirs = brain;
  return s;
}
const dirty = s => plain(s.text) !== plain(s.base.text);
function editor(id, title, brain, hint) {
  const s = brainState(id, brain);
  const first = drafts['b:' + id];
  if (first && first.seen !== s.base.saved && dirty(s)) s.theirs = s.base;
  const area = h('textarea', {value: s.text, placeholder: hint, spellcheck: false, 'aria-label': title, oninput: () => { s.text = area.value; keep(); show(); }});
  let writing = false;
  const write = () => { writing = true; show(); area.focus({preventScroll: true}); };
  const read = () => { writing = false; show(); if (!pen.hidden) pen.focus(); };
  const sheet = h('div.sheet', {onclick: () => { if (!getSelection().toString()) write(); }});
  const pen = h('button.btn.main', {onclick: write}, t('edit')), shut = h('button.btn', {onclick: read}, t('close'));
  area.addEventListener('keydown', e => { if (e.key === 'Escape' && !dirty(s) && s.text.trim()) { e.stopPropagation(); read(); } });
  const state = h('span.soft.small.num.grow'), clash = h('div.ask', {role: 'alert', hidden: true});
  const save = h('button.btn.main', {onclick: press(() => store())}, t('save'));
  const drop = h('button.btn', {onclick: () => { put(s.base); area.focus(); }}, t('discard'));
  const undo = h('button.btn.quiet', {onclick: press(() => step(false))}, t('undo'));
  const redo = h('button.btn.quiet', {onclick: press(() => step(true))}, t('redo'));
  const keep = () => setDraft('b:' + id, dirty(s) ? {text: s.text, seen: s.base.saved, title} : null);
  /** Shows `next` as the saved text; what was typed since `sent` stays. */
  function put(next, sent = s.text) {
    const typed = s.text !== sent;
    s.base = next;
    if (!typed) { s.text = next.text; const at = area.selectionStart; area.value = s.text; if (document.activeElement === area) area.setSelectionRange(at, at); }
    keep(); show();
  }
  function show() {
    const length = [...plain(s.text)].length, changed = dirty(s);
    state.textContent = t('chars', length, BRAIN_CHARS) + ' · ' + (changed ? t('unsaved') : s.base.saved ? t('saved_at', when(s.base.saved)) : t('never'));
    save.disabled = !changed || length > BRAIN_CHARS || !!s.theirs;
    state.style.color = length > BRAIN_CHARS ? 'var(--bad)' : '';
    drop.hidden = !changed || !!s.theirs; undo.hidden = changed || !s.base.undo; redo.hidden = changed || !s.base.redo;
    clash.hidden = !s.theirs;
    const read = !writing && !changed && !s.theirs && !!s.text.trim();
    if (read && sheet.text !== s.text) {
      sheet.text = s.text; const parts = sections(s.text);
      sheet.classList.toggle('named', parts.some(x => x.name));
      sheet.replaceChildren(...parts.map(x => h('section', {}, h('h2', {dir: 'auto'}, x.name), h('div', {}, prose(x.lines)))));
    }
    sheet.hidden = !read; area.hidden = read; pen.hidden = !read; shut.hidden = read || changed || !s.text.trim(); save.hidden = read;
    if (s.theirs && clash.theirs !== s.theirs) {
      clash.theirs = s.theirs;
      clash.replaceChildren(h('p', {}, t('conflict')), h('details', {}, h('summary', {}, t('show_theirs')), h('pre', {}, s.theirs.text)),
        h('div.row', {}, h('button.btn.main', {onclick: press(() => { s.base = s.theirs; s.theirs = null; return store(); })}, t('keep_mine')),
          h('button.btn', {onclick: () => { const next = s.theirs; s.theirs = null; put(next); }}, t('take_theirs'))));
    }
  }
  async function store() {
    if (!dirty(s) || s.theirs) return;
    const sent = s.text;
    try { put(await ask('brain_save', {id, text: plain(sent), seen: s.base.saved}), sent); toast(t('saved')); if (!dirty(s)) read(); }
    catch (e) { if (e.code !== 'brain_changed') throw e; s.theirs = await ask('brain', {id}); show(); }
  }
  async function step(back) {
    const sent = s.text;
    try { put(await ask('brain_step', {id, redo: back, seen: s.base.saved}), sent); }
    catch (e) { if (e.code !== 'brain_changed') throw e; put(await ask('brain', {id}), sent); }
  }
  const box = h('div.editor', {}, h('div.row.bar1', {}, state, undo, redo, drop, shut, pen, save), clash, sheet, area);
  box.save = () => save.disabled || save.click();
  box.fresh = async () => {
    const seen = s.base, now = await ask('brain', {id});
    if (now.saved === s.base.saved || seen !== s.base) return;
    if (dirty(s)) { if (s.theirs?.saved !== now.saved) s.theirs = now; show(); } else put(now);
  };
  show();
  return box;
}

/* ---- the picture of a project ---- */
/** Files as blocks: linked ones pull each other close, all others push apart. The same project always gives the same picture. */
function drawMap({nodes, edges}, go) {
  const W = 960, H = 560, make = (tag, props) => { const el = document.createElementNS('http://www.w3.org/2000/svg', tag); for (const [k, v] of Object.entries(props)) el.setAttribute(k, v); return el; };
  const at = nodes.map((n, i) => ({x: Math.cos(i * 2.4) * (30 + 24 * Math.sqrt(i)), y: Math.sin(i * 2.4) * (30 + 24 * Math.sqrt(i))}));
  for (let step = 0; step < 300; step++) {
    const heat = 14 * (1 - step / 300) + .4, push = at.map(p => ({x: -p.x * .012, y: -p.y * .02}));
    for (let i = 0; i < at.length; i++) for (let j = i + 1; j < at.length; j++) {
      const x = at[i].x - at[j].x, y = at[i].y - at[j].y, d2 = Math.max(x * x + y * y, 25), f = 5200 / d2 / Math.sqrt(d2);
      push[i].x += x * f; push[i].y += y * f; push[j].x -= x * f; push[j].y -= y * f;
    }
    for (const [a, b] of edges) { const x = at[b].x - at[a].x, y = at[b].y - at[a].y; push[a].x += x * .016; push[a].y += y * .016; push[b].x -= x * .016; push[b].y -= y * .016; }
    at.forEach((p, i) => { const f = push[i], size = Math.hypot(f.x, f.y) || 1, go = Math.min(size * 4, heat); p.x += f.x / size * go; p.y += f.y / size * go; });
  }
  const span = k => [Math.min(...at.map(p => p[k])), Math.max(...at.map(p => p[k]))], [x0, x1] = span('x'), [y0, y1] = span('y');
  at.forEach(p => { p.x = 80 + (x1 > x0 ? (p.x - x0) / (x1 - x0) : .5) * (W - 160); p.y = 40 + (y1 > y0 ? (p.y - y0) / (y1 - y0) : .5) * (H - 96); });
  // The folder that tells the files apart: what all of them share is left out.
  const parts = nodes.map(n => n.path.split('/').slice(0, -1)); let shared = 0;
  while (parts.every(p => p.length > shared && p[shared] === parts[0][shared])) shared++;
  const folder = parts.map(p => p.slice(shared, shared + 2).join('/') || '.'), count = {};
  folder.forEach(f => { count[f] = (count[f] ?? 0) + 1; });
  const named = Object.keys(count).sort((a, b) => count[b] - count[a] || (a < b ? -1 : 1)).slice(0, 6), colour = f => `var(--c${named.indexOf(f) + 1})`;
  const most = Math.max(1, ...nodes.map(n => n.links)), size = nodes.map(n => 10 + 20 * Math.sqrt(n.links / most));
  const svg = make('svg', {viewBox: `0 0 ${W} ${H}`, class: 'map', role: 'img', 'aria-label': t('map_picture', number(nodes.length))});
  const lines = edges.map(([a, b, n]) => make('line', {x1: at[a].x, y1: at[a].y, x2: at[b].x, y2: at[b].y, 'stroke-width': Math.min(1 + n / 4, 3)}));
  const blocks = nodes.map((n, i) => {
    const el = make('rect', {x: at[i].x - size[i] / 2, y: at[i].y - size[i] / 2, width: size[i], height: size[i], rx: 2, stroke: '#003868', 'stroke-width': 2}), title = make('title', {});
    el.style.fill = colour(folder[i]); title.textContent = n.path; el.append(title); el.addEventListener('click', () => go(n.path)); return el;
  });
  const taken = at.map((p, i) => [p.x - size[i] / 2, p.y - size[i] / 2, size[i], size[i]]), free = b => taken.every(o => b[0] + b[2] < o[0] || o[0] + o[2] < b[0] || b[1] + b[3] < o[1] || o[1] + o[3] < b[1]);
  const labels = nodes.map((n, i) => i).sort((a, b) => nodes[b].links - nodes[a].links).map(i => {
    const name = nodes[i].path.split('/').at(-1), wide = name.length * 6.6, box = [at[i].x - wide / 2, at[i].y + size[i] / 2 + 3, wide, 13];
    if (box[0] < 4 || box[0] + wide > W - 4 || !free(box)) return null;
    taken.push(box); const el = make('text', {x: at[i].x, y: box[1] + 11, 'text-anchor': 'middle'}); el.textContent = name; el.at = i; return el;
  }).filter(Boolean);
  svg.append(...lines, ...blocks, ...labels);
  const mark = f => { const i = h('i'); i.style.background = colour(f); return i; };
  return {el: svg, legend: h('ul.legend.small', {}, named.map(f => h('li', {}, mark(f), h('span', {dir: 'ltr'}, f))), named.length < Object.keys(count).length && h('li', {}, mark(''), h('span', {}, t('map_others')))),
    choose(path) {
      const i = nodes.findIndex(n => n.path === path), near = new Set([i]);
      svg.classList.toggle('chosen', i >= 0);
      edges.forEach(([a, b], n) => { const on = a === i || b === i; lines[n].classList.toggle('near', on); if (on) near.add(a).add(b); });
      blocks.forEach((b, n) => b.classList.toggle('near', near.has(n))); labels.forEach(l => l.classList.toggle('near', near.has(l.at)));
    }};
}

/* ---- views ---- */
/** Each view gives {el, focus?, refresh?, save?, leave?}. `turn` tells an answer that comes too late from one that still counts. */
const PLACES = ['general', 'chats', 'timeline', 'search', 'notes', 'ledger', 'care', 'catalog', 'servers', 'map', 'usage', 'settings'];
let place = 'general', view = {}, turn = 0, info = null, list = [];
const search = {text: '', days: '', found: null, top: 0};
const filter = {chats: '', catalog: '', kind: '', off: '', ledger: '', entry: '', servers: '', map: ''};
const period = {last: '', days: 7, usage: 30}; // `last` is empty for today
let open = null; // the chat on screen: {id, tab, at, role}

function showPlaces() {
  const held = document.activeElement?.closest?.('#places') && document.activeElement.dataset.place;
  const waiting = {general: 'b:' + general in drafts, chats: Object.keys(drafts).some(k => k.startsWith('b:') && k !== 'b:' + general), notes: Object.keys(drafts).some(k => k.startsWith('n:'))};
  $('#places').replaceChildren(...PLACES.map(p => h('button', {'data-place': p, 'aria-current': p === place ? 'page' : null, onclick: () => go(p)}, h('i.tile', {}, sign(p)), h('span', {}, t(p)), waiting[p] && h('span.dot', {title: t('unsaved'), role: 'img', 'aria-label': t('unsaved')}))));
  if (held) $(`#places [data-place=${held}]`)?.focus();
}
function showGauge() {
  if (!info) return;
  const n = tokens(info.chars), bar = h('i');
  bar.style.transform = `scaleX(${Math.min(1, Math.max(n / 3e9, .012))})`;
  $('#gauge').replaceChildren(...[h('div.bar', {'aria-hidden': 'true'}, bar), h('span.num', {}, t('gauge', short(n), short(3e9))), info.paused && h('b', {}, t('paused')),
    !info.connected && h('button.link', {onclick: () => go('settings')}, t('connect') + ': Claude Code')].filter(Boolean));
}
/** Above the gauge, in every view: the update button, or how far the download is. */
let renewing = false;
const notesLink = () => h('button.link', {onclick: () => showNotes()}, t('update_notes'));
function showRenewal() {
  if (!renewing) $('#renew').replaceChildren(h('button.btn.main', {onclick: press(() => getUpdate())}, t('update')), notesLink());
}
/** `running`: the native side is already at it, so there is only something to watch. */
async function getUpdate(running) {
  if (renewing) return;
  renewing = true;
  const bar = h('i'), text = h('span.num', {role: 'status'}, t('working'));
  bar.style.transform = 'scaleX(0)';
  $('#renew').replaceChildren(text, h('div.bar', {'aria-hidden': 'true'}, bar), notesLink());
  const follow = async () => {
    while (renewing) {
      const now = await ask('update_state');
      if (!now && running) return;
      if (now?.size) { bar.style.transform = `scaleX(${now.done / now.size})`; text.textContent = now.done < now.size ? t('update_busy', size(now.done), size(now.size)) : t('working'); }
      await new Promise(ok => setTimeout(ok, 400));
    }
  };
  try {
    if (running) return await follow();
    if (!await ask('update_check')) return toast(t('update_none'));
    follow().catch(() => {});
    await ask('update_get');
  } finally { renewing = false; showRenewal(); hold($('#renew button')); }
}
function showNotes(about = `${t('f_version')}: ${version}`) {
  const code = locale === 'tr' ? 'tr' : 'en';
  openBox(t('update_notes'), about, ...NOTES.map(note => h('section.note', {lang: code, dir: 'ltr'}, h('h3', {}, note.version), h('ul', {}, note[code].map(one => h('li', {}, one))))));
}
/** Replacing a part of the page drops the focus on the body; this puts it where the reader is. */
const hold = el => { if (document.activeElement === document.body) el?.focus({preventScroll: true}); };
async function go(where, then) {
  view.leave?.(); hideTip();
  place = where; document.body.dataset.place = where; const mine = ++turn;
  showPlaces();
  const slow = setTimeout(() => { if (mine === turn) $('#view').replaceChildren(h('div.place', {}, field(where), waiting(t('working')))); }, 250);
  try {
    const next = await VIEWS[where](mine);
    if (mine !== turn) return;
    view = next; $('#view').replaceChildren(next.el); $('#view').scrollTop = 0;
    if (then) then(); else next.shown?.();
    hold($('#view'));
  } catch (e) {
    if (mine !== turn) return;
    view = {}; $('#view').replaceChildren(h('div.place', {}, field(where), problem(t('failed', e.message), () => go(where)))); hold($('#view'));
  } finally { clearTimeout(slow); }
}
const problem = (text, again) => h('div.page.problem', {role: 'alert'}, h('p', {}, text), h('div', {}, h('button.btn.main', {onclick: again}, t('retry'))));
const CHATS = 5000;
const loadChats = async () => { list = await ask('chats', {limit: CHATS}); colourProjects(); };
/** The six busiest projects get a colour each; it is the same one everywhere in the window. */
let projects = new Map();
const spent = u => u.input + u.output + u.written + u.read;
const project = c => c.cwd.split(/[\\/]/).filter(Boolean).at(-1) ?? '';
function colourProjects() {
  const busy = new Map();
  for (const c of list) if (project(c)) busy.set(project(c), (busy.get(project(c)) ?? 0) + c.count);
  projects = new Map([...busy].sort((a, b) => b[1] - a[1]).slice(0, 6).map(([name], i) => [name, 'c' + (i + 1)]));
}
const projectColour = c => projects.get(project(c)) ?? 'c0';
/** The coloured field on top of a place: its sign, its name and the control one needs first. */
const field = (name, about, ...more) => h('header.field', {}, sign(name), h('div.lane', {}, h('h1', {}, t(name)), about && h('p.about', {}, about), ...more));

const VIEWS = {
  async general() {
    const [brain] = await Promise.all([ask('brain', {id: general}), loadChats()]);
    const edit = editor(general, t('general'), brain, t('general_empty'));
    const track = h('div.strip');
    let room = 0;
    /** As many of the newest chats as fit, one block each, so that every block is a chat one can open. */
    const drawn = () => {
      room = Math.max(1, Math.floor((track.clientWidth || 600) / 6));
      const shown = list.slice(0, room).reverse(), top = Math.log(Math.max(...shown.map(c => c.count), 2));
      if (!shown.length) return track.replaceChildren(h('p', {}, t('no_chats')));
      const blocks = shown.map(c => ({height: .12 + .88 * Math.log(Math.max(c.count, 1)) / top, colour: projectColour(c), text: `${c.title} · ${t('n_messages', c.count)} · ${when(c.last)}`}));
      const seen = new Set(shown.map(projectColour));
      track.replaceChildren(strip(blocks, t('all_chats'), i => openChat(shown[i].id)), h('div.key', {}, h('p', {}, t('strip_chats')),
        h('ul', {}, [...projects].filter(([, colour]) => seen.has(colour)).map(([name, colour]) => h('li', {}, h('i.' + colour), name)), seen.has('c0') && h('li', {}, h('i.c0'), t('other_projects')))));
    };
    new ResizeObserver(() => { const fits = Math.max(1, Math.floor(track.clientWidth / 6)); if (track.clientWidth && fits !== room && (fits < list.length || room < list.length)) drawn(); }).observe(track);
    drawn();
    let had = JSON.stringify(list.slice(0, 3));
    return {el: h('div.place', {}, field('general', t('general_about'), track), h('div.page', {}, edit)), save: edit.save,
      async refresh() { await edit.fresh(); await loadChats(); const now = JSON.stringify(list.slice(0, 3)); if (now !== had && !track.contains(document.activeElement)) { had = now; drawn(); } }};
  },

  async chats(mine) {
    await loadChats();
    const input = h('input', {type: 'search', value: filter.chats, placeholder: t('filter_chats'), 'aria-label': t('filter_chats'), spellcheck: false, oninput: () => { filter.chats = input.value; fill(); }});
    const ul = h('ul'), detail = h('div.detail');
    const nothing = () => h('div.empty.body', {}, sign('chats'), h('p', {}, t('pick_chat')));
    let shown = 0, rows = [], inner = {};
    const more = new IntersectionObserver(e => { if (e.some(x => x.isIntersecting)) grow(); }, {root: ul});
    function grow() {
      const part = rows.slice(shown, shown + 80); shown += part.length;
      ul.append(...part.map(c => h('li', {}, h('button', {'data-id': c.id, 'aria-current': c.id === open?.id ? 'true' : null, onclick: () => choose({id: c.id})}, h('i.' + projectColour(c)), h('div.title.line1', {}, c.title), h('div.soft.small.num.line1', {}, [project(c), when(c.last), t('n_messages', c.count), 'b:' + c.id in drafts && t('unsaved')].filter(Boolean).join(' · '))))));
      more.disconnect(); if (shown < rows.length && ul.lastChild) more.observe(ul.lastChild);
    }
    function fill() {
      const want = fold(filter.chats).split(/\s+/).filter(Boolean), held = ul.contains(document.activeElement) && document.activeElement.dataset.id, top = ul.scrollTop, had = shown;
      rows = want.length ? list.filter(c => { const s = fold(c.title + ' ' + c.cwd); return want.every(w => s.includes(w)); }) : list;
      ul.replaceChildren(); shown = 0;
      do grow(); while (held !== undefined && shown < had && shown < rows.length);
      if (!rows.length) ul.append(h('li.empty.small', {}, list.length ? t('no_match', filter.chats) : t('no_chats')));
      ul.scrollTop = top; if (held) $(`[data-id="${CSS.escape(held)}"]`, ul)?.focus();
    }
    async function choose(what) {
      inner.leave?.(); const id = what.id, turnHere = ++choose.turn;
      open = {tab: open?.tab ?? 'brain', ...what};
      ul.querySelectorAll('button').forEach(b => b.dataset.id === id ? b.setAttribute('aria-current', 'true') : b.removeAttribute('aria-current'));
      try {
        const next = await chatDetail(id, () => { open = null; detail.classList.remove('chosen'); detail.replaceChildren(nothing()); inner = {}; hold($(`[data-id="${CSS.escape(id)}"]`, ul) ?? input); }, async () => { await loadChats(); fill(); });
        if (turnHere !== choose.turn || mine !== turn) return;
        inner = next; detail.classList.add('chosen'); detail.replaceChildren(...next.parts); next.shown?.(); hold($('.body', detail));
      } catch (e) { if (turnHere === choose.turn) { inner = {}; detail.classList.add('chosen'); detail.replaceChildren(problem(t('failed', e.message), () => choose(what))); } }
    }
    choose.turn = 0;
    detail.append(nothing());
    const el = h('div.split', {}, h('div.list', {}, h('header.field', {}, sign('chats'), h('div.lane', {}, h('h1', {}, t('chats')), input)), ul), detail);
    return {el, focus: () => input.select() || input.focus(), save: () => inner.save?.(), leave: () => { inner.leave?.(); more.disconnect(); },
      shown: () => { fill(); if (open) choose(open); }, choose,
      async refresh() { const had = JSON.stringify(list.slice(0, 40)); await loadChats(); if (JSON.stringify(list.slice(0, 40)) !== had) fill(); await inner.refresh?.(); }};
  },

  async search(mine) {
    const input = h('input', {type: 'search', value: search.text, placeholder: t('search_hint'), 'aria-label': t('search'), spellcheck: false, oninput: () => { search.text = input.value; soon(); }});
    const days = h('select', {'aria-label': t('any_time'), onchange: () => { search.days = days.value; run(); }}, [['', 'any_time'], ['1', 'last_day'], ['7', 'last_week'], ['30', 'last_month']].map(([v, k]) => h('option', {value: v, selected: v === search.days}, t(k))));
    const out = h('div', {'aria-busy': 'false'});
    let asked = 0;
    async function run() {
      const n = ++asked, text = search.text.trim();
      if (!text) { search.found = null; return show(); }
      out.setAttribute('aria-busy', 'true');
      try { const found = await ask('search', {text, days: search.days ? +search.days : null, session: null}); if (n !== asked) return; search.found = found; show(); }
      catch (e) { if (n === asked) out.replaceChildren(problem(t('failed', e.message), () => run())); }
      finally { if (n === asked) out.setAttribute('aria-busy', 'false'); }
    }
    const soon = later(220, () => { if (mine === turn) run(); });
    function show() {
      const f = search.found;
      if (!f) return out.replaceChildren(h('p.empty', {}, t('search_start')));
      const text = search.text.trim(), size = [...text].length;
      const sweep = size >= 3 && size <= 1000 && sweeper(text, async () => { await loadChats(); await run(); input.focus(); });
      if (!f.hits.length) return out.replaceChildren(h('p.empty', {}, t('no_match', text)), sweep || '');
      const names = new Map(list.map(c => [c.id, c.title]));
      out.replaceChildren(h('p.soft.small', {role: 'status'}, t(f.hits.length >= 60 ? 'results_cap' : 'results', f.hits.length), f.spellings.length + f.synonyms.length ? ' · ' + t('also_searched', [...new Set([...f.spellings, ...f.synonyms].map(s => s.meant))].join(', ')) : ''), sweep || '', h('ul', {}, f.hits.map(x => h('li', {}, h('button.hit', {onclick: () => { search.top = $('#view').scrollTop; openHit(x); }},
        h('span.soft.small.num.line1.r-' + x.role, {}, [t(x.role), when(x.ts), names.get(x.session)].filter(Boolean).join(' · ')), h('span.text', {}, marked(x.text, f.words)))))));
    }
    if (!list.length) loadChats().then(() => mine === turn && search.found && show()).catch(() => {});
    show();
    return {el: h('div.place', {}, field('search', null, h('div.row', {}, h('div.grow', {}, input), days)), h('div.page', {}, out)), focus: () => { input.focus(); input.select(); }, shown: () => { input.focus(); $('#view').scrollTop = search.top; search.top = 0; }};
  },

  async notes() {
    let all = await ask('notes');
    const ul = h('ul'), form = h('div.noteform');
    const key = id => 'n:' + (id ?? 'new');
    function write(note, box, done) {
      const id = note?.id ?? null, was = note?.text ?? '';
      const area = h('textarea', {value: drafts[key(id)]?.text ?? '', placeholder: t('note_hint'), 'aria-label': t(id ? 'edit' : 'new_note'), rows: 4, spellcheck: false});
      if (id && !drafts[key(id)]) area.value = was;
      const save = h('button.btn.main', {onclick: press(async () => {
        const sent = area.value;
        try { await ask('note_save', {id, text: sent}); }
        catch (e) { if (e.code !== 'note_gone') throw e; orphan(key(id), sent); toast(t('note_lost'), true); await again(); compose().focus(); return; }
        if (area.value === sent) { setDraft(key(id), null); area.value = ''; }
        toast(t('saved')); done?.(); await again(); hold(id ? $(`[data-note="${id}"] button`, ul) ?? first : area);
      })}, t(id ? 'save' : 'add'));
      const show = () => { save.disabled = !area.value.trim() || area.value === was; };
      area.addEventListener('input', () => { setDraft(key(id), area.value.trim() && area.value !== was ? {text: area.value, title: t(id ? 'edit' : 'new_note')} : null); show(); });
      area.addEventListener('keydown', e => { if (e.key === 'Escape' && id && area.value === was) { e.stopPropagation(); done?.(); } });
      show();
      box.replaceChildren(area, h('div.row', {}, h('span.grow'), id && h('button.btn', {onclick: () => { setDraft(key(id), null); done(); }}, t('cancel')), save));
      box.save = () => save.disabled || save.click();
      return area;
    }
    function row(note) {
      const li = h('li.note', {'data-note': note.id});
      const rest = () => li.replaceChildren(h('div.row', {}, h('span.soft.small.num.grow.line1', {}, [when(note.ts), note.everywhere ? t('everywhere') : note.cwd].filter(Boolean).join(' · ')),
        h('button.btn.quiet', {onclick: () => edit().focus()}, t('edit')), remover(t('remove'), t('remove_sure'), async () => { await ask('delete', {id: note.id}); binned(); setDraft(key(note.id), null); await again(); hold(first); })), h('p.text', {}, note.text));
      const edit = () => { const box = h('div.noteform'); li.replaceChildren(box); return write(note, box, () => { rest(); $('button', li)?.focus(); }); };
      li.save = () => $('.noteform', li)?.save();
      rest(); if (drafts[key(note.id)]) edit();
      return li;
    }
    const fill = () => ul.replaceChildren(...(all.length ? all.map(row) : [h('li.empty', {}, t('no_notes'))]));
    async function again() { all = await ask('notes'); fill(); }
    /** A note deleted elsewhere leaves its draft behind: it joins the new note, after whatever is there already. */
    const orphan = (k, text) => { setDraft('n:new', {text: [drafts['n:new']?.text, text].filter(Boolean).join('\n\n'), title: t('new_note')}); setDraft(k, null); };
    for (const k of Object.keys(drafts)) if (k.startsWith('n:') && k !== 'n:new' && !all.some(n => key(n.id) === k)) {
      orphan(k, drafts[k].text); toast(t('note_lost'), true);
    }
    let first;
    const compose = () => first = write(null, form);
    compose(); fill();
    return {el: h('div.place', {}, field('notes', null, form), h('div.page', {}, ul)), focus: () => first.focus(), save: () => (document.activeElement?.closest('li')?.save ?? form.save)(),
      async refresh() { if (ul.contains(document.activeElement) || Object.keys(drafts).some(k => k.startsWith('n:') && k !== 'n:new')) return; const had = JSON.stringify(all), now = await ask('notes'); if (JSON.stringify(now) !== had && !ul.contains(document.activeElement)) { all = now; fill(); } }};
  },

  async catalog(mine) {
    const out = h('div.entries'), input = h('input', {type: 'search', value: filter.catalog, placeholder: t('catalog_hint'), 'aria-label': t('catalog'), spellcheck: false, oninput: () => { filter.catalog = input.value; soon(); }});
    const kinds = Object.keys(STRINGS.en).filter(k => k.startsWith('k_')).map(k => k.slice(2));
    const kind = h('select', {'aria-label': t('every_kind'), onchange: () => { filter.kind = kind.value; run(); }}, h('option', {value: ''}, t('every_kind')), kinds.map(k => h('option', {value: k, selected: k === filter.kind}, t('k_' + k))));
    let asked = 0;
    async function run() {
      const n = ++asked;
      try {
        const {total, entries} = await ask('catalog', {query: filter.catalog.trim(), kind: filter.kind || null, off: filter.off ? filter.off === 'off' : null});
        if (n !== asked) return;
        out.replaceChildren(...(entries.length ? [total > entries.length && h('p.soft.small', {}, t('catalog_cap', entries.length, total)), h('ul', {}, entries.map(e => h('li', {}, h('button', {onclick: press(async () => { const [x, text] = await ask('entry', {id: e.id}); openText(x.name, t('k_' + x.kind), text); })},
          h('span', {}, h('b', {}, e.name), h('span.soft.small', {}, ' ' + t('k_' + e.kind))), h('span.soft.clamp', {dir: 'auto'}, e.about), h('span.state' + (e.off ? '.off' : ''), {}, t(e.off ? 'off' : 'on'))))))].filter(Boolean) : [h('p.empty', {}, t('catalog_none'))]));
      } catch (e) { if (n === asked) out.replaceChildren(problem(t('failed', e.message), () => run())); }
    }
    const soon = later(180, () => { if (mine === turn) run(); });
    await run();
    return {el: h('div.place', {}, field('catalog', null, h('div.row.tools', {}, h('div.grow', {}, input), kind, pick([['', t('all')], ['on', t('on')], ['off', t('off')]], filter.off, v => { filter.off = v; run(); }, t('catalog')))), h('div.page', {}, out)), focus: () => { input.focus(); input.select(); }};
  },

  async servers(mine) {
    const out = h('div.entries'), had = h('section.section');
    const input = h('input', {type: 'search', value: filter.servers, placeholder: t('servers_hint'), 'aria-label': t('servers'), spellcheck: false, oninput: () => { filter.servers = input.value; }});
    const find = async () => {
      const query = input.value.trim(); if (!query) return input.focus();
      const found = await ask('servers_find', {query}); if (mine !== turn) return;
      out.replaceChildren(found.length ? h('ul', {}, found.map(s => h('li', {}, h('button', {onclick: () => offer(s)}, h('span', {}, h('b', {}, s.name || s.origin.split('/').at(-1)), h('span.soft.small', {dir: 'ltr'}, s.origin.split('/')[0])),
        h('span.soft.clamp', {dir: 'auto'}, s.about), h('span.soft.small.num', {}, s.problem ? t('server_not') : s.version))))) : h('p.empty', {}, t('servers_nothing')));
    };
    async function own() {
      const added = await ask('servers_added'), name = id => info.apps.find(a => a.id === id)?.name ?? id;
      had.replaceChildren(h('h2', {}, t('servers_added')), added.length ? h('ul', {}, added.map(s => h('li.row', {}, h('div.grow', {}, h('b', {}, s.name), h('p.soft.small', {}, name(s.app), ' · ', h('span', {dir: 'ltr'}, s.runs))),
        remover(t('remove'), t('server_remove_sure'), async () => { await ask('server_remove', {app: s.app, name: s.name}); await own(); }))))
        : h('p.soft', {}, t('servers_added_none')));
    }
    /** Everything that would be written is on screen before the button that writes it. */
    function offer(s) {
      const about = [h('p', {dir: 'auto'}, s.about), s.repository && h('p.soft.small', {dir: 'ltr'}, s.repository)];
      if (s.problem) return openBox(s.origin, s.version, h('div.offer', {}, ...about, h('p', {}, t(s.problem))));
      const apps = info.apps.filter(a => a.found && !(s.address && a.id === 'claude-desktop'));
      const into = h('select', {}, apps.map(a => h('option', {value: a.id}, a.name)));
      const keys = s.keys.map(k => [k, h('input', {type: k.secret ? 'password' : 'text', autocomplete: 'off', spellcheck: false, dir: 'ltr'})]);
      const add = press(async () => {
        const empty = keys.find(([k, box]) => k.required && !box.value.trim()); if (empty) { empty[1].focus(); throw new Trouble('server_key', t('server_key')); }
        await ask('server_add', {origin: s.origin, app: into.value, shown: s.runs, keys: Object.fromEntries(keys.map(([k, box]) => [k.name, box.value.trim()]).filter(([, v]) => v))});
        keys.forEach(([, box]) => { box.value = ''; }); form.closest('dialog').close();
        toast(t('server_done', s.name, apps.find(a => a.id === into.value).name)); await own();
      });
      const form = h('form.offer', {onsubmit: e => e.preventDefault()}, ...about, h('div', {}, h('h3', {}, t(s.address ? 'server_opens' : 'server_runs')), h('code.runs', {dir: 'ltr'}, s.runs)), h('p', {}, t('server_trust')),
        ...(apps.length ? [h('label', {}, h('b', {}, t('server_into')), into), ...keys.map(([k, box]) => h('label', {}, h('span', {}, h('b', {dir: 'ltr'}, k.name), k.required && h('span.soft.small', {}, ' ' + t('server_needed'))), k.about && h('span.soft.small', {dir: 'auto'}, k.about), box)),
          keys.length > 0 && h('p.soft.small', {}, t('server_keys')), h('div.row', {}, h('button.btn.main', {type: 'submit', onclick: add}, t('server_add')))] : [h('p', {}, t('app_missing'))]));
      openBox(s.origin, s.version, form);
    }
    await own();
    return {el: h('div.place', {}, field('servers', t('servers_about'), h('form.row.tools', {onsubmit: e => e.preventDefault()}, h('div.grow', {}, input), h('button.btn.main', {type: 'submit', onclick: press(find)}, t('search')))), h('div.page', {}, out, had)), focus: () => { input.focus(); input.select(); }};
  },

  async map(mine) {
    if (!list.length) await loadChats();
    const folders = [...new Set(list.filter(c => c.cwd && !c.scratch).map(c => c.cwd))].slice(0, 12), out = h('div.map-out');
    const input = h('input', {type: 'text', value: filter.map, placeholder: t('map_path'), 'aria-label': t('map_path'), spellcheck: false, dir: 'ltr', oninput: () => { filter.map = input.value; }});
    const recent = () => out.replaceChildren(...(folders.length ? [h('h2', {}, t('map_recent')), h('div.entries', {}, h('ul', {}, folders.map(f => h('li', {}, h('button', {onclick: press(async () => { input.value = filter.map = f; await draw(); })}, h('span', {}, h('b', {}, project({cwd: f}))), h('span.soft.small', {dir: 'ltr'}, f))))))] : []));
    async function draw() {
      const folder = input.value.trim().replace(/^"|"$/g, ''); if (!folder) return input.focus();
      const map = await ask('project_map', {folder}); if (mine !== turn) return;
      if (!map.nodes.length) return out.replaceChildren(h('p.empty', {}, t('map_empty')));
      const said = h('div', {'aria-live': 'polite'}), words = h('input', {type: 'search', placeholder: t('map_ask'), 'aria-label': t('map_ask'), spellcheck: false, oninput: () => soon()});
      const picture = drawMap(map, path => { words.value = path; answer(); });
      let asked = 0;
      async function answer() {
        const n = ++asked, text = words.value.trim(); picture.choose(text);
        if (!text) return said.replaceChildren();
        try {
          const found = await ask('map_about', {folder, words: text}); if (n !== asked) return;
          const side = (title, places) => places.length > 0 && h('div', {}, h('h4', {}, t(title)), places.map(p => h('button', {dir: 'ltr', onclick: () => { words.value = p.name; answer(); words.focus(); }}, p.name, p.place !== p.name && h('span.soft.small', {}, ' ' + p.place))));
          said.replaceChildren(...(found.length ? found.map(d => h('section.section', {}, h('h3', {dir: 'ltr'}, d.name), h('p.soft.small', {dir: 'ltr'}, d.kind + ' · ' + d.place), h('div.sides', {}, side('map_uses', d.uses), side('map_used_by', d.used_by)))) : [h('p.empty', {}, t('map_none'))]));
        } catch (e) { if (n === asked) said.replaceChildren(problem(t('failed', e.message), answer)); }
      }
      const soon = later(220, () => { if (mine === turn) answer(); });
      const facts = [['map_files', map.files], ['map_lines', map.lines], ['map_definitions', map.definitions], ['map_links', map.links]];
      out.replaceChildren(h('section.section', {}, h('h2', {}, project({cwd: map.folder})), h('dl.facts', {}, facts.map(([k, n]) => h('div', {}, h('dt.soft', {}, t(k)), h('dd', {}, number(n))))), map.cut && h('p.soft.small', {}, t('map_cut'))),
        h('section.section', {}, h('h2', {}, t('map_picture', number(map.nodes.length))), picture.el, picture.legend), h('section.section', {}, words, said),
        h('div.entries', {}, h('ul', {}, map.nodes.map(n => h('li', {}, h('button', {onclick: () => { words.value = n.path; answer(); words.scrollIntoView({block: 'start'}); words.focus({preventScroll: true}); }}, h('span', {}, h('b', {dir: 'ltr'}, n.path.split('/').at(-1)), h('span.soft.small', {dir: 'ltr'}, n.path.split('/').slice(0, -1).join('/'))), h('span.soft.clamp', {dir: 'ltr'}, n.defines.map(d => d.name).join(', ')), h('span.soft.small.num', {}, t('map_links') + ': ' + number(n.links))))))));
    }
    recent();
    return {el: h('div.place', {}, field('map', t('map_about'), h('form.row.tools', {onsubmit: e => e.preventDefault()}, h('div.grow', {}, input), h('button.btn.main', {type: 'submit', onclick: press(draw)}, t('map_draw')))), h('div.page', {}, out)), focus: () => { input.focus(); input.select(); }};
  },

  async timeline(mine) {
    const out = h('div.days'), today = () => dayOf(Date.now()), last = () => period.last || today();
    const date = h('input', {type: 'date', 'aria-label': t('date'), onchange: () => { if (date.value) choose(date.value); else date.value = last(); }});
    const step = (sign, name) => h('button.btn', {'aria-label': t(name), title: t(name), onclick: () => choose(dayOf(new Date(last() + 'T12:00'), sign * period.days))}, sign < 0 ? '‹' : '›');
    const before = step(-1, 'earlier'), after = step(1, 'later_on');
    let asked = 0, shown = '';
    function choose(day) { period.last = day >= today() ? '' : day; run(); }
    const entry = (e, name) => h('li', {}, h('button', {onclick: () => openEntry(e.id)}, h('span.soft.small.e-' + e.kind, {}, t(name)), h('span.clamp', {dir: 'auto'}, e.what)));
    const chat = c => h('section.daychat', {}, h('h3', {}, h('button', {onclick: () => openChat(c.id)}, h('span', {dir: 'auto'}, c.title))),
      h('p.soft.small.num', {}, h('i.' + projectColour(c)), [project(c) || t('other_projects'), c.first === c.last ? clock(c.first) : clock(c.first) + ' – ' + clock(c.last), t('t_requests') + ': ' + number(c.requests)].join(' · ')),
      h('ul', {}, c.asked.map(a => h('li', {}, h('button', {onclick: () => openChat(c.id, a.id)}, h('span.clamp', {dir: 'auto'}, a.text))))),
      c.file_count > 0 && h('p.soft.small', {}, t('t_files') + ': ', h('span', {dir: 'auto', title: c.files.join('\n')}, [...new Set(c.files.map(f => f.split(/[\\/]/).at(-1)))].join(', ')), c.file_count > c.files.length && ' +' + number(c.file_count - c.files.length)));
    function show(found) {
      const {total: sum, days} = found, facts = [['chats', sum.chats], ['t_requests', sum.requests], ['t_files', sum.files], ['t_decisions', sum.decisions], ['t_lessons', sum.lessons]];
      const range = new Intl.DateTimeFormat(locale, {day: 'numeric', month: 'long', year: 'numeric'});
      if (!days.length) return out.replaceChildren(h('p.empty', {}, t('timeline_none')));
      out.replaceChildren(h('section.section', {}, h('h2', {}, period.days > 1 ? range.formatRange(found.from, found.to - 1) : daily(found.from, {weekday: 'long', year: 'numeric'})),
        h('dl.facts', {}, facts.map(([k, n]) => h('div', {}, h('dt.soft', {}, t(k)), h('dd', {}, number(n)))), h('div', {}, h('dt.soft', {}, t('u_total')), h('dd', {}, short(spent(sum.tokens)))),
          sum.busiest && h('div', {}, h('dt.soft', {}, t('t_busiest')), h('dd', {dir: 'auto'}, project({cwd: sum.busiest}))))),
        ...days.map(d => h('section.day', {}, period.days > 1 && h('h2', {}, daily(d.day, {weekday: 'long'})), d.decisions.length + d.lessons.length > 0 && h('ul.found', {}, d.decisions.map(e => entry(e, 'decision')), d.lessons.map(e => entry(e, 'lesson'))), d.chats.map(chat))));
    }
    async function run(quiet) {
      const n = ++asked; date.max = today(); date.value = last(); after.disabled = !period.last;
      try {
        const found = await ask('timeline', {first: dayOf(new Date(last() + 'T12:00'), 1 - period.days), days: period.days}), now = JSON.stringify(found);
        if (n !== asked || quiet && now === shown) return;
        shown = now; show(found);
      } catch (e) { if (n === asked && !quiet) out.replaceChildren(problem(t('failed', e.message), () => run())); }
    }
    if (!list.length) await loadChats();
    if (mine === turn) await run();
    return {el: h('div.place', {}, field('timeline', null, h('div.row.tools', {}, pick([[1, t('one_day')], [7, t('one_week')]], period.days, v => { period.days = v; run(); }, t('timeline')), before, date, after, summaryButton(() => ({first: dayOf(new Date(last() + 'T12:00'), 1 - period.days), days: period.days})))), h('div.page', {}, out)),
      focus: () => date.focus(), refresh: () => !period.last && !out.contains(document.activeElement) && run(true)};
  },

  async ledger(mine) {
    const out = h('div'), input = h('input', {type: 'search', value: filter.ledger, placeholder: t('ledger_hint'), 'aria-label': t('ledger'), spellcheck: false, oninput: () => { filter.ledger = input.value; soon(); }});
    let asked = 0, shown = '';
    const part = (name, text) => text && [h('dt.soft', {}, t(name)), h('dd', {dir: 'auto'}, text)];
    const row = e => h('li.note.entry' + (e.replaced ? '.old' : ''), {'data-entry': e.id}, h('div.row', {}, h('span.soft.small.num.grow.line1.e-' + e.kind, {}, [t(e.kind), when(e.ts), e.everywhere ? t('everywhere') : project(e)].filter(Boolean).join(' · ')),
        remover(t('remove'), t('remove_sure'), async () => { await ask('delete', {id: e.id}); binned(); await run(); hold(input); })),
      h('h3', {dir: 'auto'}, e.what), e.replaced && h('p.small.state.off', {}, t('l_replaced')),
      h('dl', {}, part('l_cause', e.cause), part(e.kind === 'lesson' ? 'l_fix' : 'l_why', e.why), e.source && [h('dt.soft', {}, t('l_source')), h('dd', {}, h('button.link.clamp', {dir: 'auto', onclick: openMessage(e.source.id)}, when(e.source.ts) + ' · ' + e.source.text))]));
    async function run(quiet) {
      const n = ++asked;
      try {
        const found = await ask('ledger', {query: filter.ledger.trim(), kind: filter.entry || null}), now = JSON.stringify(found);
        if (n !== asked || quiet && now === shown) return;
        shown = now;
        out.replaceChildren(found.length ? h('ul', {}, found.map(row)) : h('p.empty', {}, t(filter.ledger.trim() || filter.entry ? 'catalog_none' : 'ledger_empty')));
      } catch (e) { if (n === asked && !quiet) out.replaceChildren(problem(t('failed', e.message), () => run())); }
    }
    const soon = later(180, () => { if (mine === turn) run(); });
    await run();
    return {el: h('div.place', {}, field('ledger', null, h('div.row.tools', {}, h('div.grow', {}, input), pick([['', t('all')], ['decision', t('t_decisions')], ['lesson', t('t_lessons')]], filter.entry, v => { filter.entry = v; run(); }, t('ledger')))), h('div.page', {}, out)),
      focus: () => { input.focus(); input.select(); }, refresh: () => !out.contains(document.activeElement) && run(true)};
  },

  async usage() {
    const out = h('div.days');
    let asked = 0, shown = '';
    const fact = (name, value) => h('div', {}, h('dt.soft', {}, t(name)), h('dd', {}, short(value)));
    function show(u) {
      const all = spent(u.total), most = Math.max(1, ...u.days.map(d => spent(d.tokens))), top = Math.max(1, ...u.projects.map(p => spent(p.tokens)));
      const m = {given: tokens(u.memory.given), whole: tokens(u.memory.whole)};
      const text = d => daily(d.day) + ' · ' + number(spent(d.tokens));
      const chart = u.days.length > 1 && strip(u.days.map(d => ({height: spent(d.tokens) / most, colour: 'c5', text: text(d)})), t('usage_days'), i => { period.last = dayOf(u.days[i].day); period.days = 1; go('timeline'); });
      const table = h('details', {}, h('summary.link', {}, t('as_table')), h('table', {}, h('thead', {}, h('tr', {}, ['date', 'u_in', 'u_out', 'u_cached', 'u_total'].map(k => h('th', {scope: 'col'}, t(k))))),
        h('tbody', {}, [...u.days].reverse().filter(d => spent(d.tokens)).map(d => h('tr', {}, h('th', {scope: 'row'}, daily(d.day)), [d.tokens.input + d.tokens.written, d.tokens.output, d.tokens.read, spent(d.tokens)].map(n => h('td.num', {}, number(n))))))));
      out.replaceChildren(...[!u.complete && h('p.stale', {role: 'status'}, t('usage_reading')),
        ...(all ? [h('dl.facts', {}, fact('u_total', all), fact('u_in', u.total.input + u.total.written), fact('u_out', u.total.output), fact('u_cached', u.total.read)),
          chart && h('div.strip.band', {}, chart, h('div.key', {}, h('p', {}, t('usage_days')), h('p.num', {}, daily(u.days[0].day) + ' – ' + daily(u.days.at(-1).day)))), chart && table,
          h('section.section', {}, h('h2', {}, t('u_projects')), h('ul.shares', {}, u.projects.slice(0, 12).map(p => {
            const bar = h('i'); bar.style.width = Math.max(.5, spent(p.tokens) / top * 100) + '%';
            return h('li', {title: p.cwd}, h('b.line1', {dir: 'auto'}, project(p) || t('other_projects')), h('div.bar', {'aria-hidden': 'true'}, bar), h('span.num', {}, short(spent(p.tokens))), h('span.soft.small.num', {}, t('f_chats') + ': ' + number(p.chats)));
          })))] : [h('p.empty', {}, t('usage_none'))]),
        h('section.section', {}, h('h2', {}, t('saving')), h('p.soft', {}, t(m.given ? 'saving_about' : 'saving_none')), m.given > 0 && h('dl.facts', {}, fact('s_given', m.given), fact('s_whole', m.whole), m.whole > m.given && fact('s_saved', m.whole - m.given)))].filter(Boolean));
    }
    async function run(quiet) {
      const n = ++asked;
      try {
        const u = await ask('usage', {days: period.usage}), now = JSON.stringify(u);
        if (n !== asked || quiet && now === shown) return;
        shown = now; show(u);
      } catch (e) { if (n === asked && !quiet) out.replaceChildren(problem(t('failed', e.message), () => run())); }
    }
    await run();
    return {el: h('div.place', {}, field('usage', t('usage_about'), h('div.row.tools', {}, pick([[7, t('last_week')], [30, t('last_month')], [365, t('last_year')]], period.usage, v => { period.usage = v; run(); }, t('usage')))), h('div.page', {}, out)),
      refresh: () => !out.contains(document.activeElement) && !$('details[open]', out) && run(true)};
  },

  care: () => careView(),
  async settings() {
    const [now] = await Promise.all([ask('overview'), loadChats()]);
    info = now; showGauge();
    const line = (title, about, ...right) => h('div.set', {}, h('div', {}, h('h2', {}, title), h('p.soft', {}, about)), ...right);
    const link = h('div.section'), skipped = h('div.section');
    function connections() {
      const row = app => {
        const state = h('p.soft.small', {}, t(app.connected ? 'app_on' : app.found ? 'app_off' : 'app_missing'));
        const change = async on => { await ask(on ? 'connect' : 'disconnect', {app: app.id}); toast(t(on ? 'app_ready' : 'app_cut', app.name)); await renew(app.id); };
        return h('li.row', {'data-app': app.id}, h('div.grow', {}, h('b', {}, app.name), state), (app.found || app.connected) && toggle(app.connected, app.name, change));
      };
      const fresh = h('button.btn.main', {onclick: press(async () => { await ask('update'); toast(t('update_done')); await renew(); })}, t('update'));
      const all = h('button.btn.main', {onclick: press(async () => { all.textContent = t('working'); try { toast(t('app_ready', (await ask('connect_all')).join(', '))); } finally { await renew(); hold($('button', link)); } })}, t('connect_all'));
      link.replaceChildren(line(t('connections'), t('connections_about'), info.apps.some(a => a.found && !a.connected) && all),
        ...(info.outdated ? [h('div.row.stale', {}, h('p.grow', {}, t('outdated')), fresh)] : []), h('ul.apps', {}, info.apps.map(row)));
    }
    async function renew(id) { info = await ask('overview'); showGauge(); connections(); if (id) hold($(`[data-app=${id}] button`, link)); }
    function skips() {
      const off = list.filter(c => c.skip);
      skipped.replaceChildren(h('h2', {}, t('skipped')), ...(off.length ? [h('ul', {}, off.map(c => h('li.row', {}, h('span.grow.line1', {}, c.title), h('button.btn', {onclick: press(async () => { await ask('skip', {id: c.id, skip: false}); await loadChats(); skips(); })}, t('resume')))))] : [h('p.soft', {}, t('skipped_none'))]));
    }
    const renewal = h('div.section');
    const updates = () => renewal.replaceChildren(line(t('updates'), t('updates_about'),
      h('button.btn', {onclick: () => showNotes()}, t('update_notes')), h('button.btn.main', {onclick: press(() => getUpdate())}, t('update'))));
    const store = storage(line), gemini = geminiCard(line), hidden = privateFolders(line);
    const guard = h('div');
    /** Looks for secrets, then asks with the number before it hides them. */
    async function shield() {
      const state = await ask('shield');
      const check = h('button.btn', {onclick: press(async () => {
        check.textContent = t('working');
        let n;
        try { n = await ask('leaks'); } catch (e) { check.textContent = t('shield_check'); throw e; }
        if (!n) { toast(t('shield_none')); await shield(); return hold($('button', guard)); }
        const no = h('button.btn', {onclick: async () => { await shield(); $('button', guard).focus(); }}, t('cancel'));
        guard.replaceChildren(line(t('shield'), t('mask_sure', n), no, h('button.btn.bad', {onclick: press(async () => {
          try {
            const done = await ask('mask', {count: n});
            toast([t(done.wiped ? 'masked' : 'masked_later'), done.backups && t('masked_backups')].filter(Boolean).join(' '));
          } finally { await shield(); hold($('button', guard)); }
        })}, t('mask'))));
        no.focus();
      })}, t('shield_check'));
      guard.replaceChildren(line(t('shield'), !state ? t('shield_about') : state.outdated ? t('shield_old') : t('shield_clean', when(state.checked)), check));
    }
    await Promise.all([shield(), store.fresh(), gemini.fresh(), hidden.fresh()]);
    connections(); skips(); updates();
    const tongue = h('select', {'aria-label': t('language'), onchange: async () => {
      const code = tongue.value;
      try { await ask('keep_language', {code}); } catch (e) { tongue.value = locale; return sorry(e); }
      speak(code); showGauge(); showRenewal(); await go('settings', () => $('#language')?.focus());
    }, id: 'language'}, Object.entries(LANGUAGES).map(([code, name]) => h('option', {value: code, lang: code, selected: code === locale}, name)));
    const copy = h('button.btn', {onclick: press(async () => { copy.textContent = t('working'); try { toast(t('backup_done', await ask('backup'))); await store.fresh(); } finally { copy.textContent = t('backup'); } })}, t('backup'));
    const facts = [['f_messages', number(info.messages)], ['f_chats', number(info.chats)], ['f_agents', number(info.agents)], ['f_tokens', short(tokens(info.chars))], ['f_catalog', number(info.catalog)], ['f_size', size(info.bytes)], ['f_version', version]];
    return {el: h('div.place', {}, field('settings'), h('div.page', {}, h('div', {}, line(t('language'), t('language_about'), tongue),
      line(t('archiving'), t('archiving_about'), toggle(!info.paused, t('archiving'), async on => { await ask('switch', {paused: !on, recall: null}); info.paused = !on; showGauge(); })),
      line(t('recall'), t('recall_about'), toggle(info.recall, t('recall'), async on => { await ask('switch', {paused: null, recall: on}); info.recall = on; })),
      line(t('backup_title'), t('backup_about'), copy), importLine(line)), guard, gemini.el, renewal, link, hidden.el, skipped, store.el,
      h('div.section', {}, h('div.row', {}, h('h2.grow', {}, t('facts')), h('button.btn', {onclick: press(() => ask('show_folder'))}, t('open_folder'))), h('dl.facts', {}, facts.map(([k, v]) => h('div', {}, h('dt.soft.small', {}, t(k)), h('dd.num', {}, v)))), h('p.soft.small', {}, info.folder)),
      h('div.section', {}, h('h2', {}, t('keys')), h('div.keys', {}, [['Ctrl K', 'key_search'], ['Ctrl F', 'key_filter'], ['Ctrl S', 'key_save'], ['Ctrl 1 – 9', 'key_views']].flatMap(([k, v]) => [h('kbd', {}, k), h('span', {}, t(v))])))))};
  },
};

/* ---- parts of the settings ---- */
/** Shortening, the trash, the backups, and emptying the archive. */
function storage(line) {
  const el = h('div.parts'), KINDS = {chat: 'k_chat', message: 'k_message', note: 'k_note', brain: 'k_brain', compressed: 'k_compressed'};
  let days = 30, all = false;
  const again = async () => { await fresh(); hold($('button', el)); };
  /** Everything on screen may be about what was just taken away or put back. */
  const changed = async () => { info = await ask('overview'); showGauge(); await loadChats(); await again(); };
  async function fresh() {
    const [bin, copies] = await Promise.all([ask('trash'), ask('backups')]);
    const age = h('select', {'aria-label': t('compress'), onchange: () => { days = +age.value; }}, [7, 30, 90].map(n => h('option', {value: n, selected: n === days}, t('older', n))), h('option', {value: 0, selected: !days}, t('any_age')));
    const squeeze = remover(t('compress'), async () => {
      const room = await ask('compressible', {days});
      if (!room.count) { toast(t('compress_none')); return ''; }
      return t('compress_sure', room.count, short(tokens(room.chars)));
    }, async () => { const done = await ask('compress', {days}); toast(t('compress_done', done.count, short(tokens(done.chars)))); await changed(); }, 'plain', t('compress'), 'main');
    const wipe = async n => { told(await ask('empty_trash', {n})); await again(); };
    const thrown = x => h('li.row', {}, h('div.grow', {}, h('span.line1', {dir: 'auto'}, x.title || t(KINDS[x.kind])), h('p.soft.small.num', {}, [x.title && t(KINDS[x.kind]), when(x.ts), x.count > 1 && t('n_messages', x.count)].filter(Boolean).join(' · '))),
      h('button.btn', {onclick: press(async () => { const back = await ask('restore', {n: x.n}); toast(t(back.left ? 'restored_part' : 'restored', back.left)); await changed(); })}, t('restore')), remover(t('remove'), t('for_good'), () => wipe(x.n)));
    const kept = x => h('li.row', {}, h('div.grow', {}, h('span.num', {}, when(x.ts)), h('p.soft.small.num', {}, size(x.bytes))),
      remover(t('restore'), t('backup_sure'), async () => { await ask('restore_backup', {name: x.name}); brains.clear(); toast(t('backup_back')); await changed(); }, 'plain', t('restore'), 'main'),
      remover(t('remove'), t('for_good'), async () => { await ask('delete_backup', {name: x.name}); toast(t('removed')); await again(); }));
    const shown = all ? bin : bin.slice(0, 5);
    el.replaceChildren(line(t('compress'), t('compress_about'), age, squeeze),
      h('div.section', {}, h('div.row', {}, h('h2.grow', {}, t('trash')), bin.length > 0 && remover(t('trash_empty'), t('trash_sure'), () => wipe(null))), h('p.soft', {}, t(bin.length ? 'trash_about' : 'trash_none')),
        bin.length > 0 && h('ul', {}, shown.map(thrown)), bin.length > 5 && h('button.link', {onclick: press(async () => { all = !all; await fresh(); })}, t(all ? 'less' : 'more'))),
      ...!copies.length ? [] : [h('div.section', {}, h('h2', {}, t('backups')), h('p.soft', {}, t('backups_about')), h('ul', {}, copies.map(kept)))],
      line(t('everything_title'), t('everything_about'), (() => {
        let count = 0;
        return remover(t('everything_go'), async () => { count = await ask('everything'); if (!count) toast(t('everything_none')); return count ? t('everything_sure', count) : ''; },
          async () => { await ask('forget_everything', {count}); brains.clear(); drafts = {}; writeDrafts(); showPlaces(); toast(t('everything_done')); await changed(); }, 'plain');
      })()));
  }
  return {el, fresh};
}

/** How Claude reaches Gemini: the user's own Google account or API key, never one that comes with the program. */
function geminiCard(line) {
  const el = h('div.section');
  let round = 0;
  const again = async () => { await fresh(); hold($('button', el)); };
  /** Google's page is open in the browser; looks now and then whether the user is done there. */
  async function wait() {
    const n = round;
    for (let i = 0; i < 60; i++) {
      await new Promise(ok => setTimeout(ok, 3000));
      if (n !== round || !el.isConnected) return;
      if ((await ask('gemini_state')).signed_in) { toast(t('gem_in')); return again(); }
    }
  }
  function google(now) {
    const look = h('button.btn', {onclick: press(again)}, t('shield_check'));
    if (!now.program) return [h('p', {}, t('gem_no_program')), h('div.row', {}, h('button.btn.main', {onclick: press(() => ask('gemini_page', {key: false}))}, t('gem_get_program')), look)];
    if (now.signed_in) return [h('div.row', {}, h('p.grow', {}, t('gem_in')), remover(t('gem_out'), t('gem_out_sure'), async () => { await ask('gemini_sign_out'); await again(); }, 'plain', t('gem_out')))];
    return [h('p', {}, t('gem_not_in')), h('div.row', {}, h('button.btn.main', {onclick: press(async () => { await ask('gemini_sign_in'); toast(t('gem_browser')); wait().catch(() => {}); })}, t('gem_sign_in')), look)];
  }
  function key(now) {
    const box = h('input', {type: 'password', autocomplete: 'off', spellcheck: false, 'aria-label': t('way_key'), placeholder: t('way_key')});
    const form = h('form.row', {onsubmit: e => e.preventDefault()}, h('div.grow', {}, box), h('button.btn.main', {type: 'submit', onclick: press(async () => {
      const text = box.value.trim(); if (!text) return box.focus();
      await ask('gemini_key', {key: text}); box.value = ''; toast(t('gem_key_saved')); await again();
    })}, t('save')), h('button.btn', {type: 'button', onclick: press(() => ask('gemini_page', {key: true}))}, t('gem_get_key')));
    if (now.key === 'keychain') return [h('div.row', {}, h('p.grow', {}, t('gem_key_kept')), remover(t('remove'), t('for_good'), async () => { await ask('gemini_key', {key: null}); toast(t('removed')); await again(); }))];
    return [h('p', {}, t(now.key ? 'gem_key_env' : 'gem_key_none')), form];
  }
  function models(way, chosen) {
    const box = h('select', {'aria-label': t('gem_model'), onchange: () => ask('gemini_model', {id: way, model: box.value || null}).then(() => { chosen = box.value; }, e => { box.value = chosen ?? ''; sorry(e); })});
    const fill = names => { box.replaceChildren(h('option', {value: ''}, t('gem_model_auto')), ...names.map(m => h('option', {value: m}, m))); box.value = chosen ?? ''; };
    fill(chosen ? [chosen] : []);
    // The list comes over the network; without it the choice made earlier still shows.
    ask('gemini_models', {id: way}).then(names => fill(chosen && !names.includes(chosen) ? [chosen, ...names] : names), () => {});
    return h('div.row', {}, h('span.grow', {}, t('gem_model')), box);
  }
  async function fresh() {
    round++;
    const [now, talks] = await Promise.all([ask('gemini_state'), ask('gemini_chats')]), way = now.chosen ?? now.way ?? 'google', ready = way === 'google' ? now.signed_in : !!now.key;
    el.replaceChildren(h('div.row', {}, h('h2.grow', {}, 'Gemini'), pick([['google', t('way_google')], ['key', t('way_key')]], way, async id => { try { await ask('gemini_way', {id}); await fresh(); } catch (e) { sorry(e); await fresh(); } }, 'Gemini')),
      h('p.soft', {}, t('gem_about')), ...(way === 'google' ? google(now) : key(now)), ...ready ? [models(way, now.model)] : [], h('p.soft.small', {}, t(way === 'google' ? 'gem_google_reads' : 'gem_key_reads')),
      ...!talks.length ? [] : [h('h3', {}, t('gem_talks')), h('ul', {}, talks.map(c => h('li.row', {}, h('div.grow', {}, h('span.line1', {dir: 'auto'}, c.title), h('p.soft.small.num', {}, when(c.ts))),
        remover(t('remove'), t('gem_talk_sure'), async () => { await ask('gemini_delete', {id: c.id}); toast(t('removed')); await again(); }))))]);
  }
  return {el, fresh};
}

/* ---- one chat ---- */
async function chatDetail(id, closed, changed) {
  let data = await ask('chat', {id});
  const c = data.chat, body = h('div.body', {tabIndex: -1}), rail = h('div.strip.thin', {hidden: true});
  let edit = null, reader = null;
  const facts = [t('opened', when(c.first), when(c.last)), t('n_messages', c.count), data.agents && t('n_agents', data.agents), c.compactions && t('n_folds', c.compactions)].filter(Boolean).join(' · ');
  function brainTab() {
    reader?.stop(); reader = null; rail.hidden = true;
    edit = editor(id, c.title, data.brain, t('brain_empty'));
    const block = (title, rows, none) => h('section.section', {}, h('h2', {}, title), rows.length ? h('ul', {}, rows) : h('p.soft', {}, none));
    body.replaceChildren(h('div.brainpage', {}, edit,
      block(t('asked'), data.asked.map(m => h('li', {}, h('button', {onclick: () => at(m.id)}, h('span.soft.small.num', {}, when(m.ts)), h('span.clamp', {dir: 'auto'}, m.text)))), t('no_asked')),
      data.summary && h('section.section', {}, h('div.row', {}, h('h2.grow', {}, t('summary')), h('button.link', {onclick: () => openText(t('summary'), c.title, data.summary.text)}, t('more'))), h('p.clamp.soft', {}, data.summary.text)),
      data.files.length > 0 && block(t('files'), data.files.map(f => h('li.small', {}, f)), ''),
      h('section.row', {}, h('div.row.grow', {}, toggle(!c.skip, t('skip_this'), async on => { await ask('skip', {id, skip: !on}); c.skip = !on; await changed(); }), h('span', {}, t('skip_this'))),
        h('button.btn', {onclick: press(() => skillForm(id))}, t('skill_make')),
        (remover(t('remove_chat'), t('remove_chat_sure', c.count), async () => { await ask('forget', {id}); setDraft('b:' + id, null); brains.delete(id); binned(); closed(); await changed(); })))));
    body.scrollTop = 0;
  }
  function messageTab() { edit = null; reader?.stop(); reader = messages(id, body, rail, open?.at); }
  const at = message => { open.at = message; open.tab = 'messages'; tabs.set('messages'); messageTab(); };
  const tabs = pick([['brain', t('brain')], ['messages', t('messages')]], open?.tab ?? 'brain', v => { open.tab = v; open.at = null; v === 'brain' ? brainTab() : messageTab(); }, c.title);
  const top = h('header', {}, h('div', {}, h('button.btn.only-narrow', {onclick: () => { reader?.stop(); closed(); }}, t('back')), h('h1', {dir: 'auto', title: c.title}, c.title), h('p.soft.small.num', {}, h('i.' + projectColour(c)), [project(c), facts].filter(Boolean).join(' · '))), h('div.row', {}, tabs), rail);
  return {parts: [top, body], shown: () => open?.tab === 'messages' ? messageTab() : brainTab(), save: () => edit?.save(), leave: () => reader?.stop(),
    async refresh() { if (edit) await edit.fresh(); else await reader?.refresh(); }};
}

/** The messages of a chat, loaded in both directions as one scrolls. */
function messages(id, body, rail, start) {
  const NEWEST = Number.MAX_SAFE_INTEGER, KEEP = 320;
  let role = null, rows = [], first = false, last = false, busy = false, stopped = false, track = null, points = [], round = 0;
  const box = h('div', {'aria-busy': 'true'});
  const who = pick([['', t('everything')], ['user', t('only_user')], ['assistant', t('only_claude')]], '', v => { role = v || null; jump(NEWEST); }, t('messages'));
  const line = m => {
    const text = h('div.text', {dir: 'auto'}, m.text), long = m.role !== 'user' && (m.role === 'tool' || m.role === 'summary') && (m.text.length > 420 || m.text.split('\n').length > 6);
    const el = h(`article.msg.${m.role}${long ? '.fold' : ''}`, {'data-id': m.id}, h('div.who', {}, h('b', {}, t(m.role)), h('span.num', {}, when(m.ts)), remover(t('remove'), t('remove_sure'), async () => { await ask('delete', {id: m.id}); binned(); rows = rows.filter(r => r !== el); el.remove(); })), text);
    if (long) { const b = h('button.link.small', {'aria-expanded': 'false', onclick: () => { const shut = el.classList.toggle('fold'); b.setAttribute('aria-expanded', !shut); b.textContent = t(shut ? 'more' : 'less'); }}, t('more')); el.append(h('div', {}, b)); }
    if (m.cut) el.append(h('div', {}, h('button.link.small', {onclick: press(async () => { const whole = await ask('message', {id: m.id}); openText(t(m.role), when(m.ts), whole.line.text); })}, t('cut', m.size))));
    el.message = m; return el;
  };
  async function load(at, back) { return (await ask('messages', {id, at, back, role})).map(line); }
  async function jump(at, mark) {
    const n = ++round; busy = true; box.setAttribute('aria-busy', 'true');
    try {
      const past = await load(at, true), next = at === NEWEST ? [] : await load(at, false);
      if (n !== round || stopped) return;
      rows = [...past, ...next]; first = past.length < 40; last = at === NEWEST || next.length < 40;
      box.replaceChildren(...(rows.length ? rows : [h('p.empty', {}, t('no_messages'))]));
      if (next.length) { next[0].scrollIntoView({block: 'start'}); body.scrollTop -= 16; if (mark) next[0].classList.add('here'); } else body.scrollTop = body.scrollHeight;
    } catch (e) { if (n === round && !stopped) box.replaceChildren(problem(t('failed', e.message), () => jump(at, mark))); }
    finally { if (n === round) { busy = false; box.setAttribute('aria-busy', 'false'); where(); } }
  }
  async function extend(back) {
    if (busy || stopped || !rows.length || (back ? first : last)) return;
    busy = true; const n = round;
    try {
      const got = await load(back ? rows[0].message.id : rows.at(-1).message.id + 1, back);
      if (n !== round || stopped) return;
      if (back) {
        first = got.length < 40; const tall = body.scrollHeight, top = body.scrollTop;
        box.prepend(...got); body.scrollTop = top + body.scrollHeight - tall; rows = [...got, ...rows];
        while (rows.length > KEEP && !rows.at(-1).contains(document.activeElement)) { rows.pop().remove(); last = false; }
      } else {
        last = got.length < 40; box.append(...got); rows = [...rows, ...got];
        const tall = body.scrollHeight, top = body.scrollTop;
        while (rows.length > KEEP && !rows[0].contains(document.activeElement)) { rows.shift().remove(); first = false; }
        body.scrollTop = top - (tall - body.scrollHeight);
      }
    } catch (e) { sorry(e); } finally { if (n === round) busy = false; }
  }
  /** Moves the marker on the strip to the message at the top of the view. */
  function where() {
    if (!track || !rows.length) return;
    const edge = body.getBoundingClientRect().top + 40, seen = (rows.find(r => r.getBoundingClientRect().bottom > edge) ?? rows.at(-1)).message.id;
    let lo = 0, hi = points.length - 1;
    while (lo < hi) { const mid = lo + hi + 1 >> 1; points[mid][0] <= seen ? lo = mid : hi = mid - 1; }
    track.move(lo);
  }
  const scrolled = () => { if (body.scrollTop < 900) extend(true); if (body.scrollHeight - body.scrollTop - body.clientHeight < 900) extend(false); where(); };
  body.addEventListener('scroll', scrolled, {passive: true});
  body.replaceChildren(who, box);
  jump(start ?? NEWEST, start != null);
  const LOOK = {1: [.95, 'c2'], 2: [.6, 'c1'], 4: [1, 'c3'], 5: [.6, 'c5']}, NAMES = {1: 'user', 2: 'assistant', 3: 'tool', 4: 'summary', 5: 'agent'};
  ask('strip', {id}).then(got => {
    if (stopped || got.length < 2) return;
    points = got;
    track = strip(got.map(([, r]) => ({height: LOOK[r]?.[0] ?? .25, colour: LOOK[r]?.[1] ?? 'c0', text: t(NAMES[r] ?? 'tool')})), t('strip_messages'), i => jump(points[i][0]), true);
    const seen = new Set(got.map(([, r]) => NAMES[r] ? r : 3));
    rail.replaceChildren(track, h('div.key', {}, h('ul', {}, [1, 2, 3, 4, 5].filter(r => seen.has(r)).map(r => h('li', {}, h('i.' + (LOOK[r]?.[1] ?? 'c0')), t(NAMES[r]))))));
    rail.hidden = false; where();
  }).catch(sorry);
  return {stop() { stopped = true; rail.hidden = true; rail.replaceChildren(); body.removeEventListener('scroll', scrolled); },
    async refresh() { const low = body.scrollHeight - body.scrollTop - body.clientHeight < 60; if (!last) return; if (rows.length) { last = false; await extend(false); } else if (!busy) await jump(NEWEST); if (low && !box.contains(document.activeElement)) body.scrollTop = body.scrollHeight; }};
}
async function openChat(id, at, tab) {
  open = {id, tab: tab ?? (at ? 'messages' : 'brain'), at};
  await go('chats');
}
const openMessage = id => press(async () => { const {session, line} = await ask('message', {id}); openHit({id, role: line.role, session}); });
function openEntry(id) {
  filter.ledger = filter.entry = '';
  return go('ledger', () => { const el = $(`[data-entry="${id}"]`); el?.classList.add('here'); el?.scrollIntoView({block: 'center'}); });
}
function openHit(hit) {
  if (hit.role === 'note') return go('notes');
  if (hit.role === 'brain') return hit.session.slice(6) === general ? go('general') : openChat(hit.session.slice(6), null, 'brain');
  openChat(hit.session, hit.id);
}

/* ---- start, keys, keeping up to date ---- */
let version = '';
document.addEventListener('keydown', e => {
  if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return;
  const key = e.key.toLowerCase(), modal = $('dialog[open]');
  if (key === 's') { e.preventDefault(); if (!modal) view.save?.(); }
  else if (modal) return;
  else if (key === 'k') { e.preventDefault(); place === 'search' ? view.focus?.() : go('search'); }
  else if (key === 'f') { e.preventDefault(); view.focus ? view.focus() : go('search'); }
  else if (key >= '1' && key <= '9') { e.preventDefault(); go(PLACES[key - 1]); }
});
// Files or links dropped on the window must not replace the page.
for (const what of ['dragover', 'drop']) document.addEventListener(what, e => { if (!e.target.closest?.('textarea, input')) e.preventDefault(); });

async function keepUp() {
  for (;;) {
    await new Promise(ok => setTimeout(ok, 20000));
    if (document.hidden) continue;
    const mine = turn;
    try { info = await ask('overview'); showGauge(); if (mine === turn) await view.refresh?.(); } catch { /* the next round tries again; actions report their own errors */ }
  }
}
/** Blocks that stand in for a page while its answer is on the way. */
function waiting(label) { return h('div.page.wait', {role: 'status', 'aria-label': label}, ...Array.from({length: 8}, () => h('i'))); }
async function begin() {
  document.body.append(tip);
  let start;
  const slow = setTimeout(() => $('#view').replaceChildren(waiting('Antimatter')), 250);
  try {
    start = await ask('start');
    version = start.version; general = start.general;
    speak(start.language);
    try { drafts = JSON.parse(start.drafts || '{}') ?? {}; } catch { drafts = {}; }
    info = await ask('overview');
    clearTimeout(slow);
  } catch (e) {
    clearTimeout(slow);
    $('#view').replaceChildren(h('div.place', {role: 'alert'}, h('header.field', {}, sign('general'), h('div.lane', {}, h('h1', {}, t('no_open')))), problem(e.message, begin)));
    return;
  }
  showGauge(); showRenewal();
  ask('update_state').then(now => now && getUpdate(true)).catch(sorry);
  const left = Object.values(drafts).map(d => d.title).filter(Boolean);
  if (left.length) toast(t('drafts_back', left.slice(0, 3).join(', ')));
  await go(info.connected || info.messages ? 'general' : 'settings');
  if (start.updated) showNotes(t('update_done'));
  if (!begin.running) { begin.running = true; keepUp(); }
}
begin();
