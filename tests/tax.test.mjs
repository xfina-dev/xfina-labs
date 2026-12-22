// What a salary pays in income tax, and which tax class a holding is in.
//
// The page works out the contributions itself, in `plan.js`, so it has its own copy of the
// slabs. Two implementations of one law drift unless something holds them together, so both
// read `tests/data/income-tax.json`: the engine's test writes it, this one checks the page
// against it. Change a slab on one side only and one of the two fails.

import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { incomeTax, taxClassOf, TAX_CLASS_LABEL } from '../src/portfolio-engine/tax.js';

const shared = JSON.parse(readFileSync(new URL('./data/income-tax.json', import.meta.url), 'utf8'));
const LAKH = 100_000;

test('the page agrees with the engine on every shared salary', () => {
  assert.ok(shared.rows.length >= 16, 'the shared figures should cover every edge');
  for (const { salary, tax } of shared.rows) {
    assert.ok(Math.abs(incomeTax(salary) - tax) < 0.01, `${salary} should pay ${tax}, paid ${incomeTax(salary)}`);
  }
});

test('a salary of 12.75 lakh pays nothing, and a rupee more does not cost 60,000', () => {
  assert.equal(incomeTax(12.75 * LAKH), 0);
  // Marginal relief: 15,000 over the limit can cost at most that, plus cess.
  assert.ok(incomeTax(12.9 * LAKH) <= 15_000 * 1.04 + 1);
});

test('tax rises with salary and never exceeds it', () => {
  let last = -1;
  for (let s = 0; s <= 60 * LAKH; s += 25_000) {
    const t = incomeTax(s);
    assert.ok(t >= last, `tax fell at ${s}`);
    assert.ok(t < s || s === 0, `tax exceeded the salary at ${s}`);
    last = t;
  }
});

test('a missing or junk salary pays nothing rather than NaN', () => {
  for (const bad of [undefined, null, '', 'abc', NaN]) {
    assert.equal(incomeTax(bad), 0, `${bad}`);
  }
});

// Region is read before class: a US treasury ETF is a foreign holding, not Indian debt.
test('the tax class is decided by where a holding is before what it holds', () => {
  assert.equal(taxClassOf({ cls: 'debt', region: 'us', vehicle: 'etf' }), 'foreign');
  assert.equal(taxClassOf({ cls: 'gold', region: 'us', vehicle: 'etf' }), 'foreign');
  assert.equal(taxClassOf({ cls: 'equity', region: 'global', vehicle: 'index' }), 'foreign');
  assert.equal(taxClassOf({ cls: 'debt', region: 'india', vehicle: 'mf' }), 'debt');
  assert.equal(taxClassOf({ cls: 'equity', region: 'india', vehicle: 'etf' }), 'equity-in');
});

test('an Indian gold ETF and an Indian gold fund are not the same class', () => {
  assert.equal(taxClassOf({ cls: 'gold', region: 'india', vehicle: 'etf' }), 'gold-listed');
  assert.equal(taxClassOf({ cls: 'gold', region: 'india', vehicle: 'index' }), 'gold-listed');
  assert.equal(taxClassOf({ cls: 'gold', region: 'india', vehicle: 'mf' }), 'gold-fund');
});

test('every class the deriver can return has something to say in the panel', () => {
  const classes = new Set();
  for (const cls of ['equity', 'debt', 'gold']) {
    for (const region of ['india', 'us', 'global']) {
      for (const vehicle of ['index', 'etf', 'mf']) classes.add(taxClassOf({ cls, region, vehicle }));
    }
  }
  for (const c of classes) assert.ok(TAX_CLASS_LABEL[c], `no label for ${c}`);
  assert.equal(classes.size, Object.keys(TAX_CLASS_LABEL).length, 'a label with no class, or the other way');
});
