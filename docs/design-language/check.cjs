// Run with Node. This checks token contracts, not browser rendering or usability.
const assert = require('node:assert/strict');
const {readFileSync, readdirSync} = require('node:fs');
const {join} = require('node:path');
const read = file => readFileSync(join(__dirname, file), 'utf8');
const tokens = read('tokens.css');
const declared = new Set([...tokens.matchAll(/--([\w-]+):/g)].map(match => match[1]));

for (const file of readdirSync(__dirname).filter(f => /\.(css|html|js)$/.test(f))) {
  const source = read(file);
  for (const [,role] of source.matchAll(/var\(--([\w-]+)/g)) {
    assert(declared.has(role), file + ' references an unknown role ' + role);
  }
  if (file !== 'tokens.css') {
    assert(!/#[\da-f]{3,8}\b|\b(?:rgba?|hsla?|oklch)\(/i.test(source),
      file + ' must use palette roles');
  }
}

function luminance(hex) {
  const [r,g,b] = hex.match(/../g).map(channel => parseInt(channel, 16) / 255)
    .map(c => c <= .04045 ? c / 12.92 : ((c + .055) / 1.055) ** 2.4);
  return .2126 * r + .7152 * g + .0722 * b;
}

const pairs = [
  ['ink text muted accent', 'canvas surface raised chrome hover selected sky sea'],
  ['positive caution negative', 'surface raised chrome sky sea selected hover'],
  ['positive ink text muted accent caution', 'positive-surface'],
  ['negative ink text muted accent caution positive', 'negative-surface'],
  ['caution ink text muted', 'caution-surface'],
  ['on-primary', 'primary primary-hover'],
  ['focus boundary', 'canvas surface raised chrome hover selected sky sea', 3],
  ['focus', 'positive-surface negative-surface caution-surface', 3]
];
let roles;
for (const mode of ['light','dark']) {
  const body = tokens.split('[data-theme="' + mode + '"] {')[1].split('}')[0];
  const colors = Object.fromEntries([...body.matchAll(/--([\w-]+): #([\da-f]{6});/g)]
    .map(([,name,hex]) => [name, luminance(hex) + .05]));
  roles ??= Object.keys(colors).sort();
  assert.deepEqual(Object.keys(colors).sort(), roles, 'Palette roles must match');
  let count = 0;
  for (const [fg,bg,minimum = 4.5] of pairs) {
    for (const a of fg.split(' ')) for (const b of bg.split(' ')) {
      const ratio = Math.max(colors[a]/colors[b], colors[b]/colors[a]);
      if (!(ratio >= minimum)) {
        console.error(mode, a, 'on', b, ratio.toFixed(2), 'requires', minimum);
        process.exitCode = 1;
      }
      count++;
    }
  }
  console.log(mode, roles.length, 'colours and', count, 'contrast pairs checked');
}
