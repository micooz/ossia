const test = require('node:test');
const assert = require('node:assert/strict');
const { stamp, nearest, drumName } = require('../../../benchmarks/suite/audition.js');

void test('playback labels are absolute seconds, including long recordings', () => {
  assert.equal(stamp(59.99), '0:59');
  assert.equal(stamp(3601), '60:01');
});

void test('nearest root preserves manifest order for ties and handles keys outside the bank', () => {
  const bank = [
    [60, 'middle'],
    [64, 'higher'],
  ];
  assert.equal(nearest(bank, 62)[1], 'middle');
  assert.equal(nearest(bank, 1)[0], 60);
  assert.equal(nearest(bank, 100)[0], 64);
  assert.equal(drumName(42), '闭镲');
  assert.equal(drumName(38), '军鼓');
});
