import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import init, { compare_funding, funding_rules } from 'xfingine/funding';
import { EXAMPLES, INCOME_RANGES, TAX_TYPES, byYear, dayAfter, dayOf, describe, equalStages, evaluate, fromJson, givenUp, growthCases, inflationCases, keptByMonth, leads, middleOf, monthOf, nameOf, newSetup, owedByMonth, period, rateCases, scenarios, shortRupees, toJson, trueCost, trueCostSaid, withUpfront } from '../src/funding-engine/comparison.js';
import { changesFrom, inflationFrom, monthsOf, parseMonths, pathsFrom, startsIn, upToDate } from '../src/funding-engine/pastRates.js';
import { fromHash, isShared, toHash } from '../src/funding-engine/share.js';

const wasm = createRequire(import.meta.url).resolve('xfingine/funding/funding_bg.wasm');
await init({ module_or_path: readFileSync(wasm) });
const flat = { now: 5, low: [], middle: [], high: [] };
// An example with past interest rates filled in, as steady ones unless given.
const example = (id, past = flat) => { const c = EXAMPLES.find((e) => e.id === id).make(); c.rates.past = past; return c; };
const run = (c) => { const out = evaluate(c, compare_funding); return { ...out, result: middleOf(out.runs)?.result ?? null }; };
const costs = (c) => Object.fromEntries(run(c).result.setups.map((r) => [nameOf(c.setups.find((s) => s.id === r.id)), r.realCost]));

// The laptop with every way to pay upfront beside its EMI, as a comparison saved before there was only one could have.
const manyWays = () => {
  const c = example('laptop'), [neo, emi] = c.setups;
  const like = (setup, values) => newSetup({ ...setup, ...values, id: `x${values.name}` });
  const infinia = { points: 5, perSpend: 150, pointValue: 1, discount: '' }, bank = { via: 'bank', discount: '' };
  c.setups = [
    like(neo, { name: 'Axis Neo, Liquidate', type: 'liquidate' }), emi, neo,
    like(neo, { name: 'HDFC Infinia, Liquidate', type: 'liquidate', ...infinia }), like(neo, { name: 'HDFC Infinia, Cashflow', ...infinia }),
    like(neo, { name: 'Bank, Liquidate', type: 'liquidate', ...bank }), like(neo, { name: 'Bank, Cashflow', ...bank }),
  ];
  return c;
};

test('the laptop gives the agreed figures', () => {
  assert.deepEqual(costs(manyWays()), {
    'Axis Neo, Liquidate': 258192, 'Axis Neo, no-cost EMI': 255216, 'Axis Neo, Cashflow': 258192,
    'HDFC Infinia, Liquidate': 264201, 'HDFC Infinia, Cashflow': 264201, 'Bank, Liquidate': 275903, 'Bank, Cashflow': 275903,
  });
});

const steady = (rate) => ({ low: [rate - 2], average: [rate], high: [rate + 2] });
const leadsOf = (c, result, inflation) => Object.fromEntries(scenarios(c, result, inflation).options.map((o) => [o.name, o.lead]));

test('the lead is what keeping your money invested really leaves, in the rupees of the payment date', () => {
  const c = example('car');
  c.inflation.past = steady(6);
  const { result, months, inflation } = run(c), real = leadsOf(c, result, 1), nominal = leadsOf(c, result, null);
  assert.deepEqual([months, inflation[1].id], [84, 'middle']);
  // Keep the price invested at 11% and pay the EMIs from it. What is left is the lead over paying upfront.
  for (const name of ['Loan, 3 years', 'Loan, 5 years', 'Loan, 7 years']) {
    const paid = new Map(result.setups.find((r) => r.id === c.setups.find((s) => s.name === name).id).months.map((m) => [m.month, m.paid]));
    let left = 1000000 - paid.get(0);
    for (let m = 1; m <= 84; m++) left = left * 1.11 ** (1 / 12) - (paid.get(m) ?? 0);
    assert.ok(Math.abs(left - nominal[name]) < 100 && Math.abs(left / 1.06 ** 7 - real[name]) < 100, name);
  }
  // Inflation changes how much, never who.
  const order = (i) => scenarios(c, result, i).options.map((o) => o.id);
  for (const i of [null, 0, 2]) assert.deepEqual(order(i), order(1));
  assert.ok(Math.abs(nominal['Loan, 7 years'] / 1.06 ** 7 - real['Loan, 7 years']) < 2);
  // Both sums add up to the lead, and the best is first.
  const [best] = scenarios(c, result, null).options;
  assert.deepEqual([best.name, best.lead, best.extra, best.earned], ['Loan, 7 years', 81629, 357383, 439012]);
  for (const i of [null, 0, 1, 2]) for (const o of scenarios(c, result, i).options) assert.equal(o.earned - o.extra, o.lead);
  assert.equal(scenarios({ ...c, setups: c.setups.slice(1) }, { setups: result.setups.slice(1) }, null), null);
});

test('the money kept ends at the lead, as what is owed ends at nothing', () => {
  for (const { id } of EXAMPLES) {
    const c = example(id);
    c.inflation.past = steady(6);
    const { runs, at, months } = run(c);
    for (const { result } of runs) for (const inflation of [null, 1]) {
      const { upfront, options } = scenarios(c, result, inflation);
      for (const option of options) {
        const pair = { upfront, option, inflation }, kept = keptByMonth(pair), owed = owedByMonth(pair);
        assert.deepEqual([kept.length, owed.length, owed.at(-1)], [months + 1, months + 1, 0]);
        assert.ok(Math.abs(kept.at(-1) - option.lead) <= 2, `${id} ${option.name}`);
        assert.ok(kept[0] > 0 && owed[0] > 0);
      }
    }
    assert.ok(at(9, 0).setups.every((r) => !r.growthByMonth && !r.owedByMonth));
  }
  // The car: the price less the fee, then less each EMI.
  const c = example('car'), { upfront, options } = scenarios(c, run(c).result, null), pair = { upfront, option: options[0], inflation: null };
  const yearly = (list) => list.filter((_, m) => m % 12 === 0);
  assert.deepEqual(yearly(keptByMonth(pair)), [994100, 900832, 797304, 682388, 554830, 413242, 256080, 81629]);
  assert.deepEqual(yearly(owedByMonth(pair)), [1000000, 892571, 775065, 646536, 505950, 352176, 183977, 0]);
});

test('money for a card bill is kept from the day of the purchase', () => {
  const c = example('tv'), { upfront, options: [option] } = scenarios(c, run(c).result, null);
  const kept = keptByMonth({ upfront, option, inflation: null });
  assert.equal(upfront.months[0].month, 1);
  // A month's growth, at 12% a year, less than what the bill will be.
  assert.ok(Math.abs(kept[0] - upfront.paid / 1.12 ** (1 / 12)) < 2, `${kept[0]}`);
});

test('borrowing stands against the best way to pay upfront, or the one picked', () => {
  const c = manyWays(), { result } = run(c), id = (name) => c.setups.find((s) => s.name === name).id;
  const best = scenarios(c, result, null);
  // Cash flow is first of the two that are level.
  assert.deepEqual(best.upfronts.map((r) => r.name), ['Axis Neo, Cashflow', 'Axis Neo, Liquidate', 'HDFC Infinia, Cashflow', 'HDFC Infinia, Liquidate', 'Bank, Cashflow', 'Bank, Liquidate']);
  assert.deepEqual([best.upfront.name, best.upfront.behind, best.upfronts[1].behind], ['Axis Neo, Cashflow', 0, 0]);
  const bank = scenarios(c, result, null, id('Bank, Cashflow'));
  assert.equal(bank.upfront.name, 'Bank, Cashflow');
  assert.equal(bank.options[0].lead, best.options[0].lead + bank.upfront.behind);
  assert.equal(scenarios(c, result, null, 'gone').upfront.id, best.upfront.id);
  // One saved without any gets cash flow, and any other is kept as it is.
  assert.deepEqual(withUpfront({ ...c, setups: [c.setups[1]] }).setups.map((s) => s.type), ['cashflow', 'emi']);
  assert.equal(withUpfront(c), c);
});

test('every case is measured on the same day, even when a loan can run longer in some', () => {
  const c = example('education', { ...flat, high: [[30, 2]] });
  c.setups[3].rateType = 'tenure';
  const { runs, months } = run(c);
  assert.ok(months > 204);
  assert.ok(runs.every((r) => r.result.horizonMonths === months));
});

test('borrowing wins once your money grows fast enough', () => {
  const c = example('car'), { at } = run(c), [cash, , , loan] = c.setups;
  const [lead] = leads({ at, cases: 1, ahead: loan.id, behind: cash.id, inflation: null });
  assert.equal(lead.values.length, 31);
  assert.equal(lead.turns.length, 1);
  const { growth, up } = lead.turns[0];
  // Within a twentieth of a percent, the lead changes hands there.
  const ahead = (rate) => { const { setups } = at(rate, 0), of = (id) => setups.find((r) => r.id === id).realCost; return of(cash.id) - of(loan.id); };
  assert.ok(up && ahead(growth - 0.05) < 0 && ahead(growth + 0.05) > 0, `${growth}`);
  assert.equal(trueCost(lead), `${growth.toFixed(1)}%`);
  const line = (...turns) => ({ values: Array(31).fill(-1), turns }), turn = (rate, way = true) => ({ growth: rate, up: way }), free = { values: Array(31).fill(1), turns: [] };
  assert.deepEqual([line(turn(8.16)), line(), free, line(turn(3), turn(9, false))].map(trueCost), ['8.2%', 'Over 30%', 'None', '–']);
  const three = [line(turn(6.8)), line(turn(8.16)), line(turn(9.9))];
  assert.equal(trueCostSaid(three, 1, 'A'), 'A really costs about 8.2% a year, or 6.8% if interest rates stay low and 9.9% if they go high. Borrowing wins if your money grows faster.');
  assert.equal(trueCostSaid(three, 2, 'A'), 'A really costs about 9.9% a year. Borrowing wins if your money grows faster.');
  assert.equal(trueCostSaid([three[1]], 0, 'A', 'B'), 'A really costs about 8.2% a year against B. Borrowing wins if your money grows faster.');
  assert.match(trueCostSaid([line()], 0, 'A'), /^A really costs over 30% a year\. Paying upfront wins/);
  assert.match(trueCostSaid([free], 0, 'A'), /^A costs nothing extra, so/);
  assert.match(trueCostSaid([free], 0, 'A', 'B'), /^A costs nothing extra against B, so/);
  assert.match(trueCostSaid([line(turn(3), turn(9, false))], 0, 'A'), /more than once/);
});

test('the true cost of a no-cost EMI is the rate of its payments against paying upfront', () => {
  const cost = (discount) => {
    const c = { ...example('car'), price: 60000, setups: [newSetup({ discount }), newSetup({ type: 'emi', tenure: 6, rate: 15, fee: 199 })] };
    const out = run(c), [cash, emi] = c.setups, months = out.result.setups[1].months;
    // The yearly rate at which its payments are worth the upfront price, found by halving.
    let low = 0, high = 1;
    for (let k = 0; k < 60; k++) { const mid = (low + high) / 2; if (months.reduce((sum, m) => sum + m.paid / (1 + mid) ** (m.month / 12), 0) > 60000 - discount) low = mid; else high = mid; }
    const shown = trueCost(leads({ at: out.at, cases: 1, ahead: emi.id, behind: cash.id, inflation: null })[0]);
    assert.ok(Math.abs(parseFloat(shown) - low * 100) < 0.1, `${shown} ${low}`);
    return shown;
  };
  assert.deepEqual([cost(0), cost(3000)], ['4.0%', '24.3%']);
});

test('a long schedule adds up by calendar year', () => {
  const rows = [{ month: 0, paid: 5 }, { month: 1, paid: 10, principal: 4, interest: 6, owed: 96 }, { month: 2, paid: 10, principal: 5, interest: 5, owed: 91 }];
  assert.deepEqual(byYear('2026-11-30', rows), [
    { key: '2026', label: '2026', paid: 15, principal: 4, interest: 6, gst: 0, owed: 96 },
    { key: '2027', label: '2027', paid: 10, principal: 5, interest: 5, gst: 0, owed: 91 },
  ]);
});

test('money on a chart is short', () => {
  assert.deepEqual([0, 950, 20000, -150000, 12500000].map(shortRupees), ['₹0', '₹950', '₹20k', '−₹1.5 L', '₹1.25 Cr']);
});

test('the course fees use the stages and the moratorium', () => {
  const c = example('education');
  c.growth.min = 14;
  const { result } = run(c);
  assert.equal(result.horizonMonths, 204);
  assert.deepEqual(run(c).due.map((d) => [d.month, d.paid]), [[0, 425000], [6, 425000], [12, 425000], [18, 425000]]);
  assert.equal(result.setups[3].repayment.owed, 1868171);
  assert.equal(costs(c)['Loan, 15 years'], 1043723);
  // Every payment, brought back at the growth rate, with no tax on it.
  const back = result.setups[3].months.reduce((sum, m) => sum + m.paid / 1.14 ** (m.month / 12), 0);
  assert.ok(Math.abs(back - 1043723) <= result.setups[3].months.length / 2);
});

test('every example works, and every choice is one the engine knows', () => {
  for (const { id } of EXAMPLES) {
    const c = example(id, { now: 5, low: [[1, -0.25]], middle: [], high: [[1, 0.25]] });
    assert.deepEqual(run(c).problems, {});
    assert.equal(run(c).runs.length, ['education', 'home'].includes(id) ? 9 : 3);
  }
  const rules = funding_rules();
  assert.deepEqual(INCOME_RANGES.map((r) => r.value), rules.incomeRanges.map((r) => r.key));
  assert.deepEqual(TAX_TYPES.map((t) => t.value).sort(), rules.taxTypes.map((t) => t.key).sort());
});

test('an unfinished or impossible setup is left out, with the reason, and the rest compared', () => {
  const c = manyWays();
  Object.assign(c.setups[0], { profitPct: '' });
  Object.assign(c.setups[1], { tenure: 1.3, tenureUnit: 'years' });
  Object.assign(c.setups[2], { discount: 300000 });
  Object.assign(c.setups[3], { profitPct: 120 });
  const { problems, result, error } = run(c);
  assert.equal(error, null);
  assert.equal(result.setups.length, 3);
  assert.deepEqual(c.setups.slice(0, 4).map((s) => problems[s.id]), [
    'Profit in it is needed', 'Tenure must be a whole number of months',
    'Discount must be less than the price', 'Profit in it must be between 0 and 100',
  ]);
});

test('a problem with the price is said once, not on every setup', () => {
  assert.deepEqual(evaluate({ ...example('laptop'), price: '' }, compare_funding), { error: 'Price is needed', problems: {}, due: null, runs: [], months: null, inflation: [] });
});

test('growth is worked out at the lowest, the middle and the highest', () => {
  const c = example('laptop');
  c.growth.min = 8;
  assert.deepEqual(run(c).runs.map((r) => [r.id, r.growth.rate, r.rates]), [['low', 8, null], ['middle', 11, null], ['high', 14, null]]);
  assert.deepEqual(growthCases({ min: 12, max: 12 }).map((x) => x.rate), [12]);
  const problem = (min, max) => { c.growth = { min, max }; const out = run(c); assert.equal(out.runs.length, 0); return out.problems.growth; };
  assert.equal(problem(8, 80), 'Growth must be between 0 and 50');
  assert.equal(problem(9, 8), 'The highest must not be below the lowest');
  assert.equal(problem('', 8), 'The lowest is needed');
});

test('floating loans are left out until interest rates are known and possible', () => {
  const c = example('education', null), loans = c.setups.slice(1);
  const problems = () => { const out = run(c); assert.ok(out.result.setups.some((r) => r.id === c.setups[0].id)); return [out.runs.length, ...loans.map((s) => out.problems[s.id])]; };
  assert.deepEqual(problems(), [3, ...Array(3).fill('Past interest rates are not loaded')]);
  c.rates.past = { ...flat, high: [[12, 55]] };
  assert.deepEqual(problems(), [3, ...Array(3).fill('Interest rises above 60% as interest rates move')]);
  Object.assign(c.rates, { curve: 'own', own: [{ after: 24, change: 1 }, { after: 12, change: 1 }] });
  assert.deepEqual(problems(), [3, ...Array(3).fill('The interest rate changes need fixing')]);
  assert.equal(run(c).problems.rates, 'Each change must be later than the change before it');
  c.rates.own = [{ after: 12, change: '' }];
  assert.equal(run(c).problems.rates, 'A rate change is needed');
  loans[0].rateType = 'fixed';
  assert.equal(problems()[1], undefined);
});

test('a home loan pays only interest until its EMIs start', () => {
  const c = example('home'), loan = c.setups[3];
  const resultOf = () => run(c).result.setups[3];
  const { repayment, months, lines } = resultOf();
  assert.equal(repayment.owed, 6000000);
  // 20%, 30%, 30% and 20% are drawn 6 months apart, at 7.5%.
  assert.deepEqual([1, 7, 13, 19, 24].map((m) => months.find((x) => x.month === m).paid), [7500, 18750, 30000, 37500, 37500]);
  assert.equal(repayment.interestPaidBefore, 6 * (7500 + 18750 + 30000 + 37500));
  assert.equal(repayment.schedule[0].month, 25);
  assert.ok(lines.interest > repayment.interestPaidBefore);
  assert.match(describe(loan), /pre-EMI for 2 years$/);
  loan.beforeEmis = 'added';
  assert.equal(resultOf().repayment.interestPaidBefore, 0);
  assert.ok(resultOf().repayment.owed > 6000000);
  // Saved before there was a choice: the interest was added.
  const old = plain(c);
  for (const s of old.setups) delete s.beforeEmis;
  assert.equal(fromJson(JSON.stringify(old)).setups[1].beforeEmis, 'added');
});

test('what is sold grows at the same rate as the rest of the money', () => {
  const c = manyWays(), sale = (i) => evaluate(c, compare_funding).runs[i].result.setups[5].sale;
  // Six months at 10%, 12% and 14% a year.
  [1.10, 1.12, 1.14].forEach((yearly, i) => assert.ok(Math.abs(sale(i).valueAtHorizon - sale(i).sold * yearly ** 0.5) < 2));
  // Saved when each fund had a rate of its own: it still opens, and the rate is ignored.
  const old = plain(c);
  old.setups.forEach((s) => { s.fundGrowth = 6.5; });
  assert.deepEqual(costs(fromJson(JSON.stringify(old))), costs(c));
});

test('examples are loans first, then electronics, and a car loan is at a fixed rate', () => {
  assert.deepEqual(EXAMPLES.map((e) => [e.label, e.group]), [['Home Loan', undefined], ['Car Loan', undefined], ['Education Loan', undefined],
    ['Laptop', 'Electronics'], ['TV', 'Electronics'], ['Mobile', 'Electronics']]);
  const { problems, runs } = evaluate(example('car', null), compare_funding);
  assert.deepEqual([problems, runs.length, runs[0].rates], [{}, 3, null]);
  // ₹10 lakh at 9% over 3 years.
  assert.deepEqual(runs[0].result.setups[1].months.filter((m) => m.month > 0).map((m) => m.paid).slice(0, 2), [31800, 31800]);
});

test('equal stages can be shown as the engine takes them', () => {
  const c = example('education');
  assert.deepEqual(equalStages(c), [0, 6, 12, 18].map((after) => ({ after, share: 25 })));
  assert.deepEqual(equalStages(c).map((s) => s.after), run(c).due.map((d) => d.month));
  for (const wrong of [{ stageCount: '' }, { stageCount: 101 }, { stageEvery: 0 }]) assert.deepEqual(equalStages({ ...c, ...wrong }), []);
});

test('stages can be your own, and must add up to the price', () => {
  const c = { ...example('laptop'), price: 100000, paid: 'own', stages: [{ after: 0, share: 10 }, { after: 3, share: 60 }, { after: 9, share: 30 }] };
  assert.deepEqual(run(c).due.map((d) => [d.month, d.paid]), [[0, 10000], [3, 60000], [9, 30000]]);
  const error = (stages) => evaluate({ ...c, stages }, compare_funding).error;
  assert.equal(error([{ after: 0, share: 10 }, { after: 3, share: 85 }]), 'The stages add up to 95% of the price, not 100%');
  assert.equal(error([{ after: 0, share: 50 }, { after: 0, share: 50 }]), 'Each stage must be later than the one before it');
  assert.equal(error([{ after: 0, share: 100 }, { after: 3, share: 0 }]), 'The share of each stage must be more than 0%');
  assert.equal(error([{ after: 0, share: 50 }, { after: '', share: 50 }]), 'The month of each stage is needed');
  assert.equal(error([0, 1, 2].map((after) => ({ after, share: 33.33 }))), null);
  assert.equal(evaluate({ ...c, paid: 'stages', stageCount: 0 }, compare_funding).error, 'Number of payments must be between 1 and 100');
  // Saved before stages could be your own.
  const { stages, ...old } = plain(example('education'));
  assert.equal(fromJson(JSON.stringify(old)).stages.length, 4);
});

test('one set of interest rates moves every floating loan, and no fixed one', () => {
  const c = example('education', { ...flat, high: [[30, 2]] }), [, fixed, emi, tenure] = c.setups;
  for (const s of [fixed, emi, tenure]) s.tenure = 15;
  fixed.rateType = 'fixed';
  tenure.rateType = 'tenure';
  const { runs } = run(c);
  assert.deepEqual(runs.slice(0, 4).map((r) => r.id), ['low-low', 'low-middle', 'low-high', 'middle-low']);
  const loansIn = (id) => [fixed, emi, tenure].map((s) => runs.find((r) => r.id === id).result.setups.find((r) => r.id === s.id).repayment);
  const [f, e, t] = loansIn('low-high');
  assert.equal(f.highest, f.monthly);
  assert.ok(e.highest > e.monthly && e.schedule.length === 180);
  assert.ok(t.highest === t.monthly && t.schedule.length > 180);
  assert.deepEqual(loansIn('low-low').map((r) => r.schedule.length), [180, 180, 180]);
  assert.equal(runs.find((r) => r.id === 'high-high').result.horizonMonths, 24 + t.schedule.length);
});

test('interest rates follow the past, or your own changes', () => {
  const past = { now: 5, low: [[6, -1]], middle: [], high: [[3, 2]] };
  const cases = (curve, own, known = past) => rateCases({ curve, past: known, own }, 12).map((x) => [x.id, x.label, x.rate]);
  assert.deepEqual(cases('past'), [['low', 'Low', 4.5], ['middle', 'Average', 5], ['high', 'High', 6.5]]);
  assert.deepEqual(cases('past', [], null), []);
  assert.deepEqual(cases('own', [{ after: 6, change: 1 }]), [['middle', 'Custom', 5.5]]);
  assert.deepEqual(cases('own', []), [['middle', 'Custom', 5]]);
  // One time the rate was near today's can be followed. One that is not there falls back to them all.
  const starts = [{ month: '2010-04', rate: 5.25, changes: [[6, 1]] }];
  const follow = (month) => rateCases({ curve: 'past', follow: month, past: { ...past, starts }, own: [] }, 12);
  assert.deepEqual(follow('2010-04'), [{ id: 'middle', label: 'Apr 2010', rate: 5.5, changes: [{ afterMonths: 6, change: 1 }] }]);
  assert.equal(follow('2011-04').length, 3);
  // The visitor's own changes, or none, do not need the past.
  const c = example('education', null);
  c.rates.curve = 'own';
  for (const own of [[], [{ after: 6, change: 1 }]]) { c.rates.own = own; assert.deepEqual([run(c).runs.length, run(c).problems], [3, {}]); }
});

test('the past gives a low, an average and a high path', () => {
  assert.throws(() => pathsFrom(parseMonths('month,rate\n2020-01,5', 'rate')));
  for (const bad of ['', '<!doctype html>', 'month,rate\n', 'month,rate\n2009-03,\n', 'month,rate\n2009-03,x']) assert.throws(() => parseMonths(bad, 'rate'), undefined, bad);
  // 9% for 2 years, which is too far from today to count; 5% for 2, up to 8% for 5, down to 4% for 5, then 5% again.
  const rates = [...Array(24).fill(9), ...Array(24).fill(5), ...Array(60).fill(8), ...Array(60).fill(4), ...Array(61).fill(5)];
  const rows = rates.map((rate, i) => ({ month: `${2002 + Math.floor(i / 12)}-${String((i % 12) + 1).padStart(2, '0')}`, rate }));
  const { now, low, middle, high, history } = pathsFrom([{ month: '1999-01', rate: 5 }, ...rows]);
  assert.equal(now, 5);
  assert.deepEqual(high.slice(0, 3), [[1, 3], [61, -4], [121, 1]]);
  // The low one is over the last five years, at 5% throughout.
  assert.deepEqual(low, []);
  assert.deepEqual(history, [['2002-01', 9], ['2004-01', 5], ['2006-01', 8], ['2011-01', 4], ['2016-01', 5], ['2021-01', 5]]);
  assert.deepEqual(monthsOf(history), rows);
  assert.ok(middle.length && middle.every(([, change]) => change % 0.25 === 0 && change));
});

test('any past month can be the start, and the rate never goes flat for good', () => {
  const rows = upToDate(parseMonths('month,rate\n2010-01,5\n2010-02,6\n2010-03,6', 'rate'), [['2010-02', 9], ['2010-05', 7], ['2014-01', 8]]);
  assert.deepEqual(rows.slice(0, 6).map((r) => r.rate), [5, 6, 6, 6, 7, 7]); // what the file has is never replaced
  assert.deepEqual([rows.length, rows.at(-1)], [49, { month: '2014-01', rate: 8 }]);
  const history = [['2010-01', 5], ['2010-02', 6], ['2010-05', 7], ['2014-01', 8]];
  assert.deepEqual(monthsOf(history), rows);
  assert.deepEqual([startsIn(rows).at(-1).month, changesFrom(history, '2011-02'), changesFrom(history, '1999-01')], ['2011-01', null, null]);
  // Up as it was, a rest where the past ends, then back down the same steps to where it began, and round again.
  const changes = changesFrom(history, '2010-01');
  assert.deepEqual(changes.slice(0, 7), [[1, 1], [4, 1], [48, 1], [56, -1], [100, -1], [103, -1], [111, 1]]);
  let at = 5;
  for (const [, change] of changes) { at += change; assert.ok(at >= 5 && at <= 8); }
  assert.ok(changes.at(-1)[0] > 500);
  // It is kept with a comparison, and read back.
  const c = example('home', { ...flat, history });
  c.rates.follow = '2010-01';
  assert.deepEqual(rateCases(c.rates, 12).map((x) => [x.label, x.changes.length]), [['Jan 2010', changes.length]]);
  assert.deepEqual(fromJson(toJson(c)).rates, c.rates);
  assert.ok(run(c).result);
  for (const bad of [[], [['2010-13', 5]], [['2010-02', 5], ['2010-01', 5]]]) { c.rates.past.history = bad; assert.throws(() => fromJson(toJson(c))); }
});

test('past inflation is taken over every stretch of each length', () => {
  // Prices rise 10% a year for two years, then 0% for two.
  const rows = Array.from({ length: 49 }, (_, i) => ({ month: `${2002 + Math.floor(i / 12)}-${String((i % 12) + 1).padStart(2, '0')}`, index: 100 * 1.1 ** (Math.min(i, 24) / 12) }));
  const past = inflationFrom([{ month: '1990-01', index: 1 }, ...rows]);
  assert.deepEqual([past.low[0], past.high[0], past.low[1], past.high[1]], [0, 10, 0, 10]);
  assert.equal(past.low.length, 3);
  assert.ok(past.low[2] > 3 && past.high[2] < 7);
  assert.throws(() => inflationFrom(rows.slice(0, 20)));
});

test('payments are shown at past inflation, or in a range of your own', () => {
  const c = example('education'), before = run(c).result;
  assert.deepEqual(run(c).inflation, []);
  c.inflation.past = { low: [1, 3], average: [5, 6], high: [15, 9] };
  const past = run(c);
  assert.deepEqual(past.inflation, [{ id: 'low', label: 'Low', rate: 3 }, { id: 'middle', label: 'Average', rate: 6 }, { id: 'high', label: 'High', rate: 9 }]);
  assert.deepEqual(past.result.setups.map((s) => s.realCost), before.setups.map((s) => s.realCost));
  const [low, average, high] = past.result.setups[3].youPayInTodaysPrices;
  assert.ok(past.result.setups[3].lines.youPay > low && low > average && average > high);
  assert.equal(inflationCases(c.inflation, 6)[2].rate, 15);

  const own = (min, max) => { Object.assign(c.inflation, { from: 'own', min, max }); return run(c); };
  assert.deepEqual(own(4, 8).inflation.map((x) => [x.id, x.rate]), [['low', 4], ['middle', 6], ['high', 8]]);
  assert.deepEqual(own(5, 5).inflation.map((x) => x.rate), [5]);
  assert.equal(own(8, 4).problems.inflation, 'The highest must not be below the lowest');
  assert.equal(own('', 4).problems.inflation, 'The lowest is needed');
  assert.equal(own('', 4).runs.length, 9);
});

test('an EMI is refused when the price is paid in stages', () => {
  const c = { ...example('laptop'), paid: 'stages' };
  assert.equal(run(c).problems[c.setups[1].id], 'A card EMI cannot pay a price that falls due in stages');
});

test('nothing to compare is not an error', () => {
  const { error, problems, result } = run({ ...example('laptop'), setups: [] });
  assert.deepEqual({ error, problems, result }, { error: null, problems: {}, result: null });
});

test('months are counted from the payment date', () => {
  assert.equal(dayOf('2027-01-31'), '31 Jan 2027');
  assert.deepEqual([0, 1, 11, 12].map((m) => monthOf('2027-01-31', m)), ['Jan 2027', 'Feb 2027', 'Dec 2027', 'Jan 2028']);
  assert.equal(monthOf('', 3), '');
  assert.deepEqual([0, 1, 13, 14].map((m) => dayAfter('2027-01-31', m)), ['31 Jan 2027', '28 Feb 2027', '29 Feb 2028', '31 Mar 2028']);
  assert.deepEqual([dayAfter('', 1), dayAfter('2027-01-31', 1.5)], ['', '']);
  assert.equal(evaluate({ ...example('laptop'), date: '' }, compare_funding).error, 'Payment date is needed');
  assert.equal(evaluate({ ...example('education'), date: '' }, compare_funding).error, 'First payment date is needed');
});

test('a setup is described in one line', () => {
  assert.equal(describe(newSetup({ type: 'loan', tenure: 2.5, tenureUnit: 'years', rate: 9, moratorium: 24 })), 'Bank loan, 2 years 6 months at 9%, starts after 2 years');
  assert.equal(nameOf(newSetup({ via: 'card', discount: 15000 })), 'Cashflow, by credit card, ₹15,000 off');
  assert.equal(period(1), '1 month');
});

const plain = (c) => JSON.parse(toJson(c));

test('a link restores everything, names in any script and blanks included', async () => {
  const c = example('education');
  c.setups[0].name = 'அட்டை <b>&"#~ 💳';
  c.setups[1].fee = '';
  c.rates = { curve: 'past', follow: '2010-04', own: [{ after: 24, change: '' }], past: { now: 5.25, low: [[11, 0.25], [30, -1]], middle: [], high: [], starts: [{ month: '2010-04', rate: 5.25, changes: [[3, 0.5]] }] } };
  c.growth.max = '';
  const hash = await toHash(c);
  assert.match(hash, /^#deflate:[A-Za-z0-9_-]+$/);
  assert.ok(isShared(hash));
  assert.deepEqual(plain(await fromHash(hash)), plain(c));
});

test('the longest example still makes a short link', async () => {
  assert.ok((await toHash(example('laptop'))).length < 1500);
});

test('damaged links and other versions are refused, with the reason', async () => {
  const hash = await toHash(example('laptop'));
  for (const bad of [hash.slice(0, -20), '#deflate:', '#deflate:!!!', '#deflate:abcd']) await assert.rejects(fromHash(bad), /damaged or incomplete/, bad);
  const good = plain(example('laptop'));
  const reject = (change, why) => assert.throws(() => fromJson(JSON.stringify(change(structuredClone(good)))), why);
  reject((d) => ({ ...d, v: 2 }), /different version/);
  reject(({ price, ...d }) => d, /damaged/);
  for (const inflation of [undefined, { ...good.inflation, from: 'x' }, { ...good.inflation, past: { low: [1], average: [1], high: [] } }]) reject((d) => ({ ...d, inflation }), /damaged/);
  for (const date of ['2027-02-30', '27-01-01', null]) reject((d) => ({ ...d, date }), /damaged/);
  reject((d) => { d.setups[0].type = '__proto__'; return d; }, /damaged/);
  reject((d) => { d.setups[1].rate = '16'; return d; }, /damaged/);
  reject((d) => ({ ...d, setups: null }), /damaged/);
  for (const stages of [[], [{ after: 0 }], [{ after: 0, share: '9' }], 4]) reject((d) => ({ ...d, stages }), /damaged/);
  for (const growth of [undefined, { min: 1 }, { min: 1, max: '9' }]) reject((d) => ({ ...d, growth }), /damaged/);
  for (const past of [{ ...flat, low: [[1]] }, { ...flat, now: null }, [[1, 1]], { ...flat, starts: [{ month: 'x', rate: 1, changes: [] }] }]) reject((d) => ({ ...d, rates: { ...d.rates, past } }), /damaged/);
  // Saved before interest rates were chosen here: it still opens, with the usual choice.
  assert.deepEqual(fromJson(JSON.stringify({ ...good, rates: undefined })).rates, { curve: 'past', follow: 'all', past: null, own: [{ after: 24, change: 0.5 }] });
  const saved = (curve) => { const { rates } = fromJson(JSON.stringify({ ...good, rates: { ...good.rates, curve } })); return [rates.curve, rates.own.length]; };
  assert.deepEqual(['all', 'high', 'flat', 'own'].map(saved), [['past', 1], ['past', 1], ['own', 0], ['own', 1]]);
  assert.throws(() => saved('x'), /damaged/);
  assert.equal(plain(example('laptop')).rates.past, null);
});

// The comparison lives in the hash, so analytics must never read the address.
test('analytics never touches the page address', () => {
  assert.doesNotMatch(readFileSync(new URL('../src/lib/analytics.js', import.meta.url), 'utf8'), /location|document\.URL|baseURI/);
});
