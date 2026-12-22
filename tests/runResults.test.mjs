// The results shaping, where it has to hold up on its own: which months carry
// an allocation to show, and what total drift comes to.
//
// Regression (xfina-labs): a run whose first contribution falls after its first
// year-end holds nothing until then. The engine returns a row of zeros for such
// a month, truthfully; read as an allocation it said every asset was its whole
// target below target while the total drift read 0% -- the row with nothing in
// it looked like the best-behaved row in the table.

import test from 'node:test';
import assert from 'node:assert/strict';
import { weightRows, driftRows, startYearOf, yearEnds } from '../src/portfolio-engine/runResults.js';

// A run of `months` months from 2009-01, holding nothing until `first`.
function run(months, first, targets) {
  const labels = Array.from({ length: months }, (_, m) => `${2009 + Math.floor(m / 12)}-${String((m % 12) + 1).padStart(2, '0')}`);
  const weights = Array.from({ length: months }, (_, m) => (m < first ? targets.map(() => 0) : targets.slice()));
  const value = Array.from({ length: months }, (_, m) => (m < first ? 0 : 1_000_000));
  return [{ months, monthLabels: labels }, { weights, value }];
}

const TARGETS = [0.2, 0.1, 0.1, 0.05, 0.15, 0.4];

test('a year end before the first contribution carries no allocation row', () => {
  const [data, res] = run(36, 13, TARGETS); // nothing invested through 2009
  assert.deepEqual(yearEnds(data).map((m) => Number(data.monthLabels[m].slice(0, 4))), [2009, 2010, 2011]);

  const yearly = weightRows(data, res, 'Yearly');
  assert.deepEqual(yearly.map((r) => r.label), ['2010', '2011']);
  assert.equal(startYearOf(yearly, 2009), 2010);

  const monthly = weightRows(data, res, 'Monthly');
  assert.equal(monthly.length, 36 - 13);
  assert.equal(monthly[0].label, '2010-02');
  assert.equal(startYearOf(monthly, 2009), 2010);
  // Every row shown holds something.
  for (const r of [...yearly, ...monthly]) {
    assert.ok(r.w.reduce((a, w) => a + w, 0) > 0.999, `${r.label} holds nothing`);
  }
});

test('a row reports each asset against its target, and takes the total from the engine', () => {
  // The per-asset figures are a subtraction and are worked out here. The total is not: it is the
  // engine's own figure for that month, the same one the typical and worst-month figures printed
  // above the chart are taken from. What the total means (half the sum of the distances, which is
  // the share sitting in the wrong asset) is tested in `metrics.rs`, where it is defined.
  const targets = [0.5, 0.3, 0.2];
  const [row] = driftRows([{ label: '2012', month: 47, w: [0.56, 0.26, 0.18] }], targets, { 47: 0.06 });
  assert.deepEqual(row.drift.map((d) => Number(d.toFixed(10))), [0.06, -0.04, -0.02]);
  assert.equal(row.total, 0.06);
});

test('a month the engine said nothing about reads as no drift, not as a missing value', () => {
  // A chart row with `undefined` for its height draws nothing and takes the axis with it, so an
  // absent month is zero. The engine reports zero for the months before the first rupee goes in,
  // and `weightRows` drops those rows anyway, so in practice this is belt and braces.
  const [row] = driftRows([{ label: '2009', month: 11, w: TARGETS.map(() => 0) }], TARGETS, []);
  assert.deepEqual(row.drift, TARGETS.map((t) => -t));
  assert.equal(row.total, 0);
});

test('a run that never invests has no allocation to show at all', () => {
  const [data, res] = run(24, 24, TARGETS);
  assert.deepEqual(weightRows(data, res, 'Yearly'), []);
  assert.deepEqual(weightRows(data, res, 'Monthly'), []);
  assert.equal(startYearOf([], 2009), 2009);
});
