// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

'use strict';
/* Checks ui/care.js without a window: node crates/app/dev/care_test.js */
const assert = require('node:assert'), fs = require('node:fs'), path = require('node:path'), {test} = require('node:test'), vm = require('node:vm');

class Part {
  constructor(tag, props, kids) { this.tag = tag; this.kids = kids.flat(9).filter(k => k != null && k !== false); this.on = {}; for (const [k, v] of Object.entries(props ?? {})) if (k.startsWith('on')) this.on[k.slice(2)] = v; else this[k] = v; }
  replaceChildren(...kids) { this.kids = kids.flat(9); }
  addEventListener(name, run) { this.on[name] = run; }
  closest() { return {close() {}}; }
  get text() { return this.kids.map(k => k.text ?? String(k)).join(''); }
  all(tag) { return this.kids.filter(k => k instanceof Part).flatMap(k => [...k.tag.split('.')[0] === tag ? [k] : [], ...k.all(tag)]); }
  button(label) { return this.all('button').find(b => b.text === label); }
  type(value) { this.value = value; this.on.input?.({target: this}); }
}
/** care.js with a stub of the helpers it takes from app.js; `answers` stands for the program behind the window. */
function load(answers) {
  const world = {boxes: [], toast() {}, when: String, openMessage: () => () => {}, problem: text => new Part('p', {}, [text]), t: (key, ...more) => [key, ...more].join(' '),
    h: (tag, props, ...kids) => new Part(tag, props, kids), press: run => run, remover: (label, sure, run) => new Part('button', {onclick: run}, [label]),
    ask: async (name, args) => structuredClone(await answers[name](args)), openBox: (title, about, inside) => world.boxes.push(inside)};
  const source = fs.readFileSync(path.join(__dirname, '../ui/care.js'), 'utf8');
  vm.runInNewContext(source + '\nObject.assign(globalThis, {habitBlock, installedBlock});', world);
  return world;
}

test('answering one proposal keeps what was typed in another', async () => {
  let list = [1, 2].map(id => ({id, text: 'rule ' + id, said: []}));
  const block = load({habits: () => list, habit_dismiss: ({id}) => { list = list.filter(h => h.id !== id); }}).habitBlock();
  await block.fresh();
  block.el.all('textarea')[1].type('My own words');
  await block.el.button('care_rule_no').on.click();
  assert.deepEqual(block.el.all('textarea').map(a => a.value), ['My own words']);
});

test('a dangerous skill stays in sight after the first look', async () => {
  const danger = {level: 'danger', what: 'download_run', file: 'SKILL.md', line: 4, quote: 'x'};
  const all = [{kind: 'skill', name: 'bad-one', state: 'same', findings: [danger]}, {kind: 'skill', name: 'small', state: 'same', findings: [{...danger, level: 'warning'}]}];
  const block = load({installed_check: () => all}).installedBlock();
  await block.el.button('scan_now').on.click();
  assert.match(block.el.text, /bad-one/);
  assert.doesNotMatch(block.el.text, /small/);
  assert.equal(block.el.button('scan_trust'), undefined, 'there is nothing new to accept');
});

test('a skill that is being written survives closing the dialog', async () => {
  let kept;
  const world = load({skill_draft: ({id}) => ({name: id, description: 'd', text: 'draft'}), skill_save: args => { kept = args; }});
  const open = async id => { await world.skillForm(id); return world.boxes.at(-1); };
  (await open('a')).all('textarea')[1].type('Written for an hour');
  assert.equal((await open('b')).all('textarea')[1].value, 'draft');
  const again = await open('a');
  assert.equal(again.all('textarea')[1].value, 'Written for an hour');
  await again.button('save').on.click();
  assert.equal(kept.text, 'Written for an hour');
  assert.equal((await open('a')).all('textarea')[1].value, 'draft', 'a kept skill begins anew');
});
