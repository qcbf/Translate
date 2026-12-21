// Run the exact script injected by WebView2, without loading the dictionary.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('web/pinyin.js', 'utf8');
const guide = vm.runInNewContext(source + '\nipaToPinyin');

assert.equal(guide('/ ˈwɔːtə(r) /'), 'wò te');
assert.equal(guide('/ ˈwɔːtər /'), 'wò te er');
assert.equal(guide('[riːd, red]'), 'lì de / rè de');
assert.equal(guide('/ˌɪntəˌnæʃnəlaɪˈzeɪʃn/'), 'yīn te nāi shi ne lai zèi shen');
assert.equal(guide('test'), 'tè si te');
assert.equal(guide(''), '');
assert.equal(guide('nǐ hǎo'), '');
assert.equal(guide('riːd / ?'), '');
console.log('Pinyin examples passed.');
