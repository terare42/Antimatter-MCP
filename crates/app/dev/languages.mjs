// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Checks every translation against English: node crates/app/dev/languages.mjs [code…]
import fs from 'node:fs';
import vm from 'node:vm';
const ui = new URL('../ui/', import.meta.url), read = name => fs.readFileSync(new URL(name, ui), 'utf8');
const box = vm.createContext({});
vm.runInContext(read('strings.js'), box);
const page = read('index.html'), codes = vm.runInContext('Object.keys(LANGUAGES)', box), wanted = process.argv.slice(2), faults = [];
const holes = text => [...new Set(text.match(/\{\d\}/g) ?? [])].sort().join();
for (const code of codes) {
  if (wanted.length && !wanted.includes(code)) continue;
  const say = text => faults.push(`${code}: ${text}`);
  if (code !== 'en' && code !== 'tr') {
    if (!wanted.length && !page.includes(`lang/${code}.js`)) say('not loaded by index.html');
    try { vm.runInContext(read(`lang/${code}.js`), box); } catch (e) { say(e.message); continue; }
  }
  const {en, own} = vm.runInContext(`({en: STRINGS.en, own: STRINGS.${code}})`, box);
  const forms = new Intl.PluralRules(code).resolvedOptions().pluralCategories;
  for (const key of Object.keys(own)) if (!(key in en)) say(`${key} does not exist in English`);
  for (const [key, source] of Object.entries(en)) {
    const text = own[key], need = holes(source.other ?? source);
    if (text == null) { say(`${key} is missing`); continue; }
    if (typeof text === 'object') {
      for (const form of forms) if (!text[form]) say(`${key} has no form "${form}"`);
      for (const form of Object.keys(text)) if (!forms.includes(form)) say(`${key} has the unknown form "${form}"`);
    }
    for (const [form, one] of typeof text === 'object' ? Object.entries(text) : [['', text]]) {
      if (!one.trim()) say(`${key} is empty`);
      if (holes(one) !== need && !['zero', 'one', 'two'].includes(form)) say(`${key} ${form} has the holes ${holes(one) || 'none'} instead of ${need || 'none'}`);
    }
  }
}
console.log(faults.join('\n') || 'every language is complete');
process.exitCode = faults.length ? 1 : 0;
