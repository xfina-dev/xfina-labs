// What a salary pays in income tax, and which tax class a holding is in.
//
// The page works out the contributions itself, in `plan.js`, so it has its own copy of the
// slabs. Two implementations of one law drift unless something holds them together, so both
// read `tests/data/income-tax.json` and neither writes it: every figure in it was derived by
// hand from the Act, with the working beside it. Change a slab on one side only and that side
// fails against the table rather than both agreeing on the same mistake.

import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { incomeTax, taxClassOf, taxClassOfKey, TAX_CLASS_LABEL } from '../src/portfolio-engine/tax.js';

const shared = JSON.parse(readFileSync(new URL('./data/income-tax.json', import.meta.url), 'utf8'));
const LAKH = 100_000;
const CRORE = 10_000_000;

test('the page agrees with the figures derived by hand', () => {
  assert.ok(shared.rows.length >= 25, 'the table should still cover every edge');
  for (const { salary, tax, working } of shared.rows) {
    assert.ok(Math.abs(incomeTax(salary) - tax) < 0.01, `${salary} should pay ${tax}, paid ${incomeTax(salary)}\n  ${working}`);
  }
});

test('a salary of 12.75 lakh pays nothing, and a rupee more does not cost 60,000', () => {
  assert.equal(incomeTax(12.75 * LAKH), 0);
  // Marginal relief: 15,000 over the limit can cost at most that, plus cess.
  assert.ok(incomeTax(12.9 * LAKH) <= 15_000 * 1.04 + 1);
});

// Both marginal reliefs exist to keep this true, and the step is 100 rupees so the sweep
// lands inside every relief band rather than stepping over it. Before surcharge relief was
// modelled this failed at 50,75,100, where 100 rupees more salary cost 1,12,354.
test('tax rises with salary, never overtakes it, and never jumps', () => {
  let last = 0;
  for (let s = 0; s <= 2.6 * CRORE; s += 100) {
    const t = incomeTax(s);
    assert.ok(t >= last - 1e-6, `tax fell at ${s}: ${last} then ${t}`);
    // A rupee more costs at most a rupee and the cess on it. That is the whole of relief.
    assert.ok(t - last <= 100 * 1.04 + 1e-6, `a 100-rupee rise cost ${t - last} at ${s}`);
    assert.ok(t < s || s === 0, `tax exceeded the salary at ${s}`);
    last = t;
  }
});

test('a missing or junk salary pays nothing rather than NaN', () => {
  for (const bad of [undefined, null, '', 'abc', NaN]) {
    assert.equal(incomeTax(bad), 0, `${bad}`);
  }
});

// Gold is read before region, because its period is the listed one wherever it is listed.
test('an Indian gold ETF is twelve months; gold held abroad is not, and nor is a gold fund', () => {
  assert.equal(taxClassOf({ cls: 'gold', region: 'india', vehicle: 'etf' }), 'gold-listed');
  // Being abroad is read before being listed: a US gold trust takes twenty-four months like
  // anything else held abroad, whatever an Indian gold ETF does.
  for (const region of ['us', 'global']) {
    assert.equal(taxClassOf({ cls: 'gold', region, vehicle: 'etf' }), 'other', region);
  }
  // The MCX spot index stands in for an ETF and follows it.
  assert.equal(taxClassOf({ cls: 'gold', region: 'india', vehicle: 'index' }), 'gold-listed');
  // A fund of funds is not listed: twenty-four months, like everything else that is not.
  assert.equal(taxClassOf({ cls: 'gold', region: 'india', vehicle: 'mf' }), 'other');
  assert.equal(taxClassOf({ cls: 'gold', region: 'india', vehicle: 'MF' }), 'other');
});

// An Irish gold ETP is an ETC: a debt security, not a fund. It is the one place a listing
// changes the answer, so it is read before the vehicle.
test('Irish gold is taxed as debt, whatever its vehicle says', () => {
  assert.equal(taxClassOf({ cls: 'gold', region: 'global', vehicle: 'etf', listing: 'irish' }), 'debt');
  // The listing beats the region, which is why it is read first: the Swiss and Canadian ones
  // sit in the same region and are Other, not Debt.
  assert.equal(taxClassOf({ cls: 'gold', region: 'global', vehicle: 'etf', listing: 'switzerland' }), 'other');
  assert.equal(taxClassOf({ cls: 'gold', region: 'global', vehicle: 'etf', listing: 'canada' }), 'other');
});

// Region is read before class for everything that is not gold.
test('held abroad beats what it holds', () => {
  assert.equal(taxClassOf({ cls: 'debt', region: 'us', vehicle: 'etf' }), 'other');
  assert.equal(taxClassOf({ cls: 'equity', region: 'global', vehicle: 'index' }), 'other');
  // An Indian feeder fund investing abroad is not an equity-oriented Indian fund.
  assert.equal(taxClassOf({ cls: 'equity', region: 'us', vehicle: 'mf' }), 'other');
  assert.equal(taxClassOf({ cls: 'debt', region: 'india', vehicle: 'mf' }), 'debt');
  assert.equal(taxClassOf({ cls: 'equity', region: 'india', vehicle: 'etf' }), 'equity-in');
});

test('the key form reads the region and class out of the asset key', () => {
  assert.equal(taxClassOfKey('india|equity|Nifty 50', 'ETF'), 'equity-in');
  assert.equal(taxClassOfKey('us|debt|Long duration', 'ETF'), 'other');
  assert.equal(taxClassOfKey('global|gold|Gold', 'ETF', 'irish'), 'debt');
  assert.equal(taxClassOfKey('global|gold|Gold', 'ETF', 'us'), 'other');
  assert.equal(taxClassOfKey('india|gold|Gold', 'ETF', undefined), 'gold-listed');
  // An unmatched series knows no listing, so an Irish one reads as Other rather than Debt:
  // twenty-four months instead of none, which is the forgiving way round to be wrong.
  assert.equal(taxClassOfKey('global|gold|Gold', 'ETF', undefined), 'other');
});

test('every class the deriver can return has something to say in the panel', () => {
  const classes = new Set();
  for (const cls of ['equity', 'debt', 'gold']) {
    for (const region of ['india', 'us', 'global']) {
      for (const vehicle of ['index', 'etf', 'mf']) {
        for (const listing of [undefined, 'irish', 'us', 'india']) classes.add(taxClassOf({ cls, region, vehicle, listing }));
      }
    }
  }
  for (const c of classes) assert.ok(TAX_CLASS_LABEL[c], `no label for ${c}`);
  assert.equal(classes.size, Object.keys(TAX_CLASS_LABEL).length, 'a label with no class, or the other way');
});

// The whole catalogue, every instrument, against the three rates. This is the check that the
// rules cover what is actually there rather than what they were written against.
test('all 121 catalogue instruments fall into the three rates', () => {
  const tree = JSON.parse(readFileSync(new URL('../src/portfolio-engine/tree.json', import.meta.url), 'utf8'));
  const counts = {};
  let n = 0;
  for (const node of tree.nodes) {
    const c = taxClassOf({ cls: node.class, region: node.region, vehicle: node.vehicle, listing: node.listing });
    assert.ok(TAX_CLASS_LABEL[c], `${node.region}/${node.class}/${node.vehicle} fell outside the rules`);
    counts[c] = (counts[c] ?? 0) + node.instruments.length;
    n += node.instruments.length;
  }
  assert.equal(n, 121, 'the catalogue changed size: check the split still reads right');
  assert.deepEqual(counts, { 'equity-in': 40, other: 55, debt: 22, 'gold-listed': 4 });
});
