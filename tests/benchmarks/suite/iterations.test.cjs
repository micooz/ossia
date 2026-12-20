const assert = require('node:assert/strict');
const test = require('node:test');
const compare = require('../../../benchmarks/suite/iterations.js');
const row = (key, work, scores, extra) => ({
  key,
  work,
  scores,
  case: key,
  controls: 'same',
  group: ['audio', 'verified'],
  ok: true,
  ...extra,
});

void test('common support, work weights, changed coverage and reversing A/B', () => {
  const a = [
    row('1', 'a', { f1: 0, other: 1 }),
    row('2', 'a', { f1: 1 }),
    row('3', 'b', { f1: 1 }),
    row('4', 'c', { f1: 0 }),
  ];
  const b = [
    row('2', 'a', { f1: 1 }),
    row('1', 'a', { f1: 1 }),
    row('3', 'b', { f1: 0 }),
    row('4', 'c', { added: 0 }, { ok: false }),
  ];
  const result = compare(a, b);
  const f1 = result.groups.find((m) => m.name === 'f1');
  assert.equal(f1.a, 0.75);
  assert.equal(f1.b, 0.5);
  assert.equal(f1.delta, -0.25);
  assert.equal(f1.works.size, 2);
  assert.equal(result.groups.find((m) => m.name === 'added').delta, null);
  assert.equal(result.lost, 2);
  assert.equal(result.gained, 1);
  assert.equal(result.failed, 1);
  const reverse = compare(b, a);
  assert.equal(reverse.recovered, 1);
  assert.equal(reverse.groups.find((m) => m.name === 'f1').delta, 0.25);
});

void test('unmatched cases, control changes and separate cohorts', () => {
  const one = row('1', 'work', { f1: 0 }),
    two = row('2', 'work', { f1: 1 }, { group: ['audio', 'real-regression'] });
  const a = [one, two, row('3', 'a', { f1: 1 }), row('4', 'b', {})];
  const b = [
    one,
    two,
    row('3', 'a', { f1: 0 }, { controls: 'other', ok: false }),
    row('5', 'c', {}),
  ];
  const result = compare(a, b);
  assert.equal(result.pairs, 2);
  assert.equal(result.groups.length, 2);
  assert.equal(result.audit.length, 3);
  assert.equal(result.failed, 0);
  assert.deepEqual(
    result.groups.map((g) => g.delta),
    [0, 0],
  );
});
