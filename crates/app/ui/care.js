// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

'use strict';
/* Upkeep: proposed rules, open ends, outdated notes and the check of what is installed; also private folders,
   the import of other chats, the summary page and the making of a skill. Uses the helpers of app.js. */

/** A block that fills itself: heading with a line about it, then its rows. `load` gives the rows, or a text when there are none. */
function careBlock(title, about, load, button) {
  const body = h('div.section'), el = h('section.section', {}, h('div.row', {}, h('div.grow', {}, h('h2', {}, title), h('p.soft', {}, about)), button), body);
  async function fresh() {
    try { const rows = await load(fresh); body.replaceChildren(typeof rows === 'string' ? h('p.soft', {}, rows) : rows); }
    catch (e) { body.replaceChildren(problem(t('failed', e.message), fresh)); }
  }
  return {el, fresh};
}

/** Rules drawn from what the user corrected more than once. Nothing is kept before the user says so. */
const habitBlock = () => { const typed = new Map(); return careBlock(t('care_rules'), t('care_rules_about'), async again => {
  const found = await ask('habits');
  if (!found.length) return t('care_rules_none');
  return h('ul', {}, found.map(habit => {
    const text = h('textarea', {rows: 2, value: typed.get(habit.id) ?? habit.text, oninput: e => typed.set(habit.id, e.target.value), dir: 'auto', 'aria-label': t('care_rule')});
    return h('li', {}, h('div.section', {}, text,
      h('details', {}, h('summary', {}, t('care_said', habit.said.length)), h('ul', {}, habit.said.map(line => h('li', {}, h('button', {onclick: openMessage(line.id)}, h('span.soft.small.num', {}, when(line.ts)), h('span.clamp', {dir: 'auto'}, line.text)))))),
      h('div.row', {}, h('button.btn.main', {onclick: press(async () => { await ask('habit_accept', {id: habit.id, text: text.value}); toast(t('care_rule_kept')); await again(); })}, t('care_rule_keep')),
        h('button.btn', {onclick: press(async () => { await ask('habit_dismiss', {id: habit.id}); await again(); })}, t('care_rule_no')))));
  }));
}); };

/** Work that was put off and not taken up again, by project. */
const openBlock = () => careBlock(t('care_open'), t('care_open_about'), async again => {
  const groups = Map.groupBy(await ask('open_ends'), end => end.scratch ? '' : project(end));
  if (!groups.size) return t('care_open_none');
  return h('div.section', {}, [...groups].map(([name, ends]) => h('div', {}, h('h3', {dir: 'auto'}, name || t('other_projects')), h('ul', {}, ends.map(end =>
    h('li.row', {}, h('button.grow.said', {onclick: openMessage(end.id)}, h('span.clamp', {dir: 'auto'}, end.text), h('span.soft.small.num', {}, [when(end.ts), end.planned && t('care_planned')].filter(Boolean).join(' · '))),
      h('button.btn', {onclick: press(async () => { await ask('open_end_close', {key: end.key}); await again(); })}, t('care_done'))))))));
});

/** Notes about files that are gone, and notes that say the opposite of a newer one. */
const staleBlock = () => careBlock(t('care_stale'), t('care_stale_about'), async again => {
  const found = await ask('stale');
  if (!found.length) return t('care_stale_none');
  return h('ul', {}, found.map(note => h('li.row', {}, h('div.grow', {}, h('span.clamp', {dir: 'auto'}, note.text),
    note.why.missing ? h('p.soft.small', {}, t('care_missing') + ' ', h('span', {dir: 'auto'}, note.why.missing.join(', '))) : h('p.soft.small', {}, t('care_against') + ' ', h('span', {dir: 'auto'}, note.why.contradicts.text)),
    h('p.soft.small.num', {}, [when(note.ts), note.brain && t('brain')].filter(Boolean).join(' · '))),
  h('button.btn', {onclick: press(async () => { await ask('stale_right', {key: note.key}); await again(); })}, t('care_right')),
  !note.brain && remover(t('remove'), t('remove_sure'), async () => { await ask('delete', {id: note.id}); binned(); await again(); }))));
});

/** Looks through every installed skill and MCP server. Runs only when asked, because it reads all of their files. */
function installedBlock() {
  let looked = false;
  const about = found => found.findings.map(f => h('li.small', {}, h('b.' + f.level, {}, t(f.level === 'danger' ? 'scan_danger' : 'scan_warn')), ' ', t('scan_' + f.what),
    h('span.soft', {dir: 'auto'}, ` · ${f.file}${f.line ? ':' + f.line : ''}`), f.quote && h('code.line1', {dir: 'auto'}, f.quote)));
  const button = h('button.btn', {onclick: press(async () => { button.textContent = t('working'); looked = true; try { await block.fresh(); } finally { button.textContent = t('scan_now'); } })}, t('scan_now'));
  const danger = found => found.findings.some(f => f.level === 'danger'), rank = found => found.state === 'changed' ? 0 : danger(found) ? 1 : 2;
  const block = careBlock(t('care_check'), t('care_check_about'), async again => {
    if (!looked) return t('scan_not_yet');
    const all = await ask('installed_check'), shown = all.filter(i => i.state === 'changed' || danger(i) || i.state !== 'same' && i.findings.length).sort((a, b) => rank(a) - rank(b));
    if (!shown.length) return t('scan_fine', all.length);
    return h('div.section', {}, h('p.soft', {}, t('scan_count', all.length, shown.length)), h('ul', {}, shown.map(i => h('li.row', {}, h('div.grow', {},
      h('b', {dir: 'auto'}, i.name), h('span.soft.small', {}, ' · ' + t(i.kind === 'server' ? 'scan_server' : 'scan_skill')), i.state === 'changed' && h('p.small.warn', {}, t('scan_changed')),
      i.findings.length > 0 && h('details', {open: rank(i) < 2}, h('summary', {}, t('scan_found', i.findings.length)), h('ul', {}, about(i)))),
    i.state !== 'same' && remover(t('scan_trust'), t('scan_trust_sure'), async () => { await ask('installed_trust', {kind: i.kind, name: i.name}); await again(); }, 'quiet', t('scan_trust'), 'main')))));
  }, button);
  return block;
}

async function careView() {
  const blocks = [habitBlock(), openBlock(), staleBlock(), installedBlock()];
  await Promise.all(blocks.map(b => b.fresh()));
  return {el: h('div.place', {}, field('care', t('care_about')), h('div.page', {}, blocks.map(b => b.el)))};
}

/* ---- parts of the settings ---- */
/** Folders whose chats are never archived. */
function privateFolders(line) {
  const el = h('div.section');
  const show = folders => el.replaceChildren(line(t('private'), t('private_about'), h('button.btn', {onclick: press(async () => { const now = await ask('private_folder_add'); if (now) { show(now); hold($('button', el)); } })}, t('private_add'))),
    ...folders.length ? [h('ul', {}, folders.map(folder => h('li.row', {}, h('span.grow', {dir: 'ltr'}, folder), h('button.btn', {onclick: press(async () => { show(await ask('private_folder_remove', {folder})); hold($('button', el)); })}, t('private_end')))))] : []);
  return {el, fresh: async () => show(await ask('private_folders'))};
}

/** Takes in what ChatGPT, claude.ai or Gemini gave out as an export. */
function importLine(line) {
  const NAMES = {chatgpt: 'ChatGPT', claude: 'claude.ai', gemini: 'Gemini'};
  const button = h('button.btn', {onclick: press(async () => {
    button.textContent = t('working');
    try {
      const got = await ask('import_chats');
      if (got) { toast([t('import_done', NAMES[got.source], number(got.chats), number(got.messages)), got.already > 0 && t('import_already', number(got.already)), got.skipped > 0 && t('import_skipped', number(got.skipped))].filter(Boolean).join(' ')); await loadChats(); }
    } finally { button.textContent = t('import_choose'); }
  })}, t('import_choose'));
  return line(t('import_title'), t('import_about'), button);
}

/* ---- the summary page ---- */
function summaryWords() {
  const day = new Intl.DateTimeFormat(locale, {weekday: 'short', timeZone: 'UTC'});
  return {lang: locale, dir: document.documentElement.dir || 'ltr', title: t('sum_title'), day: t('one_day'), weekdays: Array.from({length: 7}, (_, i) => day.format(Date.UTC(2024, 0, 1 + i))),
    chats: t('chats'), requests: t('t_requests'), days: t('sum_days'), projects: t('u_projects'), no_project: t('other_projects'), decisions: t('t_decisions'), reason: t('sum_reason'), lessons: t('t_lessons'), fix: t('sum_fix'),
    files: t('sum_files'), files_changed: t('t_files'), tokens: t('u_total'), input: t('u_in'), output: t('u_out'), cache_written: t('sum_written'), cache_read: t('u_cached'), more: t('sum_more', '{n}'),
    nothing: t('timeline_none'), incomplete: t('sum_incomplete'), footer: t('sum_footer')};
}
/** `first` and `days` are asked for at the click, because the period on screen may have changed. */
const summaryButton = span => {
  const button = h('button.btn', {title: t('sum_about'), onclick: press(async () => {
    button.textContent = t('working');
    try { const file = await ask('summary_save', {...span(), words: summaryWords()}); if (file) toast(t('sum_done', file)); } finally { button.textContent = t('sum_save'); }
  })}, t('sum_save'));
  return button;
};

/* ---- a skill out of a chat ---- */
/** Text of skills not yet kept, by chat: closing the dialog must not lose it. */
const unmade = new Map();
async function skillForm(id) {
  const draft = unmade.get(id) ?? await ask('skill_draft', {id});
  const name = h('input', {type: 'text', value: draft.name, dir: 'auto'}), about = h('textarea', {rows: 2, value: draft.description, dir: 'auto'}), text = h('textarea', {rows: 16, value: draft.text, dir: 'auto'});
  for (const box of [name, about, text]) box.addEventListener('input', () => unmade.set(id, {name: name.value, description: about.value, text: text.value}));
  const put = async replace => { await ask('skill_save', {name: name.value, description: about.value, text: text.value, replace}); unmade.delete(id); toast(t('skill_made')); foot.closest('dialog').close(); };
  const save = h('button.btn.main', {onclick: press(async () => {
    try { await put(false); } catch (e) {
      if (e.code !== 'skill_exists') throw e;
      foot.replaceChildren(h('span.small.grow', {}, t('skill_exists')), h('button.btn', {onclick: rest}, t('cancel')), h('button.btn.bad', {onclick: press(() => put(true))}, t('skill_replace')));
    }
  })}, t('save'));
  const foot = h('div.row'), rest = () => foot.replaceChildren(save);
  rest();
  const part = (label, box) => h('label.section', {}, h('b', {}, label), box);
  openBox(t('skill_make'), t('skill_make_about'), h('div.section.form', {}, part(t('skill_name'), name), part(t('skill_when'), about), part(t('skill_text'), text), foot));
}
