// A comparison as the page holds it: what is being paid for, about the payer, and any number of ways to pay, at
// the growth, the inflation and the interest rates the payer expects.
// Plain data and pure functions, so it can be saved, shared and tested without a page. The maths is not here:
// it is xfingine's, and so are the rules on what a value may be.
import { changesFrom } from './pastRates.js';

// A setup carries every field, whatever its type, so switching type and back loses nothing. '' is a blank box.
const NEW_SETUP = {
  name: '', type: 'cashflow', discount: '',
  via: 'bank', reward: 'points', points: 1, perSpend: 100, pointValue: 1, rewardPct: 1,
  taxType: 'equity1y', longTerm: 'yes', profitPct: 10, exemptionUsed: '',
  kind: 'noCost', tenure: 6, tenureUnit: 'months', rate: 16, rateType: 'fixed', fee: '', moratorium: '', beforeEmis: 'added',
};

let nextId = 1;
export const newSetup = (values = {}) => ({ id: `s${nextId++}`, ...structuredClone(NEW_SETUP), ...values });

// What could happen later, from the past or as the visitor sees it. `past` holds the past figures once they are
// known, so that a saved or shared comparison keeps its own copy and always gives the same answer.
//   inflation  shows payments in day-one prices
//   rates      the RBI's repo rate, which moves every floating loan
const newInflation = () => ({ from: 'past', past: null, min: 4, max: 8 });
const newRates = () => ({ curve: 'past', follow: 'all', past: null, own: [{ after: 24, change: 0.5 }] });

// When the price falls due. Equal stages need only how many and how far apart; the visitor's own each have a month and a
// percentage of the price. The first is always on the payment date.
export const PAID = [{ value: 'once', label: 'All at once' }, { value: 'stages', label: 'Equal Stages' }, { value: 'own', label: 'Custom Stages' }];
const newStages = () => [[0, 20], [6, 30], [12, 30], [18, 20]].map(([after, share]) => ({ after, share }));
export const totalShare = (stages) => Math.round(stages.reduce((sum, s) => sum + (Number(s.share) || 0), 0) * 100) / 100;
export const isStaged = (c) => c.paid !== 'once';
export const stageCount = (c) => (c.paid === 'own' ? c.stages.length : c.stageCount);

export const TYPES = [
  { value: 'cashflow', label: 'Cashflow' }, { value: 'liquidate', label: 'Liquidate' },
  { value: 'emi', label: 'Card EMI' }, { value: 'loan', label: 'Bank loan' },
];
export const INCOME_RANGES = [
  { value: 'upto50l', label: 'Up to 50 lakh' }, { value: '50lto1cr', label: '50 lakh to 1 crore' },
  { value: '1crto2cr', label: '1 to 2 crore' }, { value: 'above2cr', label: 'Above 2 crore' },
];
export const TAX_TYPES = [
  { value: 'equity1y', label: '1-year equity LTCG', examples: 'Indian shares, equity and arbitrage funds.' },
  { value: 'nonEquity1y', label: '1-year non-equity LTCG', examples: 'Gold, silver and overseas ETFs in India.' },
  { value: 'other2y', label: '2-year LTCG', examples: 'Gold funds, physical gold, foreign shares.' },
  { value: 'slab', label: 'Slab rate', examples: 'Liquid funds, debt funds.' },
];

export const RATE_TYPES = [
  { value: 'fixed', label: 'Fixed' }, { value: 'emi', label: 'Floating EMI' }, { value: 'tenure', label: 'Floating tenure' },
];
// What happens to a loan's interest in the months before its EMIs start.
export const BEFORE_EMIS = [{ value: 'added', label: 'Added to the loan' }, { value: 'paid', label: 'Paid monthly' }];
// How the repo rate is expected to move: as it has before (see pastRates.js), or by the visitor's own changes, if any.
const PAST_CURVES = [['low', 'Low'], ['middle', 'Average'], ['high', 'High']];
const CURVES = [{ value: 'past' }, { value: 'own' }];
// The past as a whole, or from one month of it. As the visitor picks them: one choice of three.
export const RATE_PATHS = [{ value: 'all', label: 'Low to high' }, { value: 'from', label: 'Past start' }, { value: 'own', label: 'Custom' }];
export const ratePath = ({ curve, follow }) => (curve === 'own' ? 'own' : follow === 'all' ? 'all' : 'from');
// How the rate moved from the month picked, or null. A comparison saved before every month could be picked holds a few.
const followed = ({ past, follow }) => (past?.history ? changesFrom(past.history, follow) : past?.starts?.find((s) => s.month === follow)?.changes) ?? null;
export const usesPast = (rates) => rates.curve === 'past';
export const INFLATION_FROM = [{ value: 'past', label: 'From the past' }, { value: 'own', label: 'Custom range' }];
export const isFloating = (s) => s.type === 'loan' && s.rateType !== 'fixed';

export const rupees = (x) => `₹${Math.round(x).toLocaleString('en-IN')}`;
// For a chart's scale: ₹12 L, −₹1.5 Cr.
export const shortRupees = (x) => {
  const [size, unit] = [[1e7, ' Cr'], [1e5, ' L'], [1e3, 'k']].find(([n]) => Math.abs(x) >= n) ?? [1, ''];
  return `${x < 0 ? '−' : ''}₹${Math.round((Math.abs(x) / size) * 100) / 100}${unit}`;
};
export const period = (months) => {
  const y = Math.floor(months / 12), m = months % 12;
  const some = (n, unit) => (n ? `${n} ${unit}${n > 1 ? 's' : ''}` : '');
  return [some(y, 'year'), some(m, 'month')].filter(Boolean).join(' ') || '0 months';
};
// Dates are kept as the date box gives them, 'YYYY-MM-DD', or '' for a blank one.
const pad = (n) => String(n).padStart(2, '0');
export const today = () => { const d = new Date(); return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`; };
const isDate = (v) => typeof v === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(v) && new Date(`${v}T00:00:00Z`).toJSON()?.slice(0, 10) === v;
const shown = (options) => (time) => new Date(time).toLocaleDateString('en-IN', { timeZone: 'UTC', month: 'short', year: 'numeric', ...options });
const asDay = shown({ day: 'numeric' }), asMonth = shown({});
export const dayOf = (date) => (isDate(date) ? asDay(`${date}T00:00:00Z`) : '');
// The calendar month that falls `months` after a date.
export const monthOf = (date, months) => (isDate(date) ? asMonth(Date.UTC(Number(date.slice(0, 4)), Number(date.slice(5, 7)) - 1 + months)) : '');
// The day that falls `months` after a date: 31 Jan and one month is 28 Feb.
export function dayAfter(date, months) {
  if (!isDate(date) || !Number.isInteger(months) || months < 0 || months > 1200) return '';
  const [y, m, d] = date.split('-').map(Number);
  return asDay(Date.UTC(y, m - 1 + months, Math.min(d, new Date(Date.UTC(y, m + months, 0)).getUTCDate())));
}
const tenureMonths = (s) => Number(s.tenure) * (s.tenureUnit === 'years' ? 12 : 1);
export const usesCard = (s) => s.via === 'card' && (s.type === 'cashflow' || s.type === 'liquidate');

// What a setup is, in one line: its folded card, and its name until it is given one.
export function describe(s) {
  const months = tenureMonths(s);
  const over = s.tenure === '' ? '' : `, ${period(months)}`;
  const at = s.rate === '' ? '' : ` at ${s.rate}%`;
  const what = {
    cashflow: () => `Cashflow, by ${s.via === 'card' ? 'credit card' : 'UPI or bank'}`,
    liquidate: () => `Liquidate, by ${s.via === 'card' ? 'credit card' : 'UPI or bank'}`,
    emi: () => `${s.kind === 'noCost' ? 'No-cost card' : 'Card'} EMI${over}${at}`,
    loan: () => `Bank loan${over}${at}${isFloating(s) ? ' floating' : ''}${Number(s.moratorium) ? `, ${s.beforeEmis === 'paid' ? 'pre-EMI for' : 'starts after'} ${period(Number(s.moratorium))}` : ''}`,
  }[s.type]();
  return Number(s.discount) ? `${what}, ${rupees(s.discount)} off` : what;
}
// ----- the two scenarios: pay upfront, or let the bank pay and pay it back -----
export const borrows = (s) => s.type === 'emi' || s.type === 'loan';
// What a way's payments would have grown to had they been kept, by the day all are measured on. It is real, in the rupees of
// the payment date, at one of the inflation cases, or nominal, in those of that last day, if `inflation` is null.
export const givenUp = (r, inflation) => (inflation === null ? r.wealthGivenUp : r.wealthGivenUpInTodaysPrices[inflation]);

// One result as paying upfront beside borrowing, or null without both. The ways to pay upfront are best first, each with how far
// `behind` the best it is. Every way to borrow, best first too, is set against the one picked, else the best:
//   extra   what is paid over paying upfront, in all; negative if less
//   earned  what the money not paid upfront earned while it was kept
//   lead    the one less the other: how far borrowing is ahead of paying upfront, or behind if negative
export function scenarios(comparison, result, inflation, pick = null) {
  const all = result.setups.map((r) => {
    const setup = comparison.setups.find((s) => s.id === r.id);
    return { ...r, setup, name: nameOf(setup), paid: inflation === null ? r.lines.youPay : r.youPayInTodaysPrices[inflation], givenUp: givenUp(r, inflation) };
  });
  // Level ones keep their order, but for cash flow, which is the simplest.
  const upfronts = all.filter((r) => !borrows(r.setup)).sort((a, b) => a.wealthGivenUp - b.wealthGivenUp || (b.setup.type === 'cashflow') - (a.setup.type === 'cashflow'))
    .map((r, _, [best]) => ({ ...r, behind: r.givenUp - best.givenUp }));
  const upfront = upfronts.find((r) => r.id === pick) ?? upfronts[0];
  const options = !upfront ? [] : all.filter((r) => borrows(r.setup)).sort((a, b) => a.rank - b.rank).map((r) => {
    const lead = upfront.givenUp - r.givenUp, extra = r.paid - upfront.paid;
    return { ...r, lead, extra, earned: lead + extra };
  });
  return options.length ? { upfront, upfronts, options } : null;
}

// Month by month, the money still kept by borrowing: what was not paid upfront, with its growth, less each payment to the
// bank. A credit card is billed a month after the purchase, so the money for it is taken as kept from the start.
export function keptByMonth({ upfront, option, inflation }) {
  const worth = (r) => r.growthByMonth.map((m) => (inflation === null ? m.worth : m.worthInTodaysPrices[inflation]));
  const whole = worth(upfront), paid = worth(option), first = whole.findIndex(Boolean);
  if (first > 0 && !upfront.months.some((m) => m.month === first + 1) && whole[first + 1]) {
    for (let m = first - 1; m >= 0; m--) whole[m] = whole[m + 1] * (whole[first] / whole[first + 1]);
  }
  return whole.map((w, m) => w - paid[m]);
}
export const owedByMonth = ({ option, inflation }) => option.owedByMonth.map((m) => (inflation === null ? m.owed : m.owedInTodaysPrices[inflation]));

// A comparison always has a way to pay upfront: one saved without any gets cash flow.
export const withUpfront = (comparison) => (comparison.setups.every(borrows) ? { ...comparison, setups: [newSetup(), ...comparison.setups] } : comparison);
export const nameOf = (s) => s.name.trim() || describe(s);

// ----- examples: real purchases, so the figures mean something -----
const neo = { via: 'card', points: 1, perSpend: 200, pointValue: 0.2, discount: 15000 };
const infinia = { via: 'card', points: 5, perSpend: 150, pointValue: 1 };
const base = () => ({ inflation: newInflation(), rates: newRates(), date: today(), paid: 'once', stageCount: 4, stageEvery: 6, stages: newStages(), incomeRange: 'upto50l' });
// In the order they are offered. Those of one `group` are together, after its name.
export const EXAMPLES = [
  // Under construction: the bank pays the builder in stages, and only interest is paid until possession.
  { id: 'home', label: 'Home Loan', make: () => ({ ...base(), price: 6000000, paid: 'own', growth: { min: 8, max: 14 }, setups: [
    newSetup({ name: 'Cashflow' }),
    ...[10, 15, 20].map((y) => newSetup({ name: `Loan, ${y} years`, type: 'loan', tenure: y, tenureUnit: 'years', rate: 7.5, rateType: 'emi', fee: 10000, moratorium: 24, beforeEmis: 'paid' })),
  ] }) },
  // Priced on the road, with insurance and registration, and all of it on loan. Car loans are at a fixed rate.
  { id: 'car', label: 'Car Loan', make: () => ({ ...base(), price: 1000000, growth: { min: 8, max: 14 }, setups: [
    newSetup({ name: 'Cashflow' }),
    ...[3, 5, 7].map((y) => newSetup({ name: `Loan, ${y} years`, type: 'loan', tenure: y, tenureUnit: 'years', rate: 9, fee: 5000 })),
  ] }) },
  { id: 'education', label: 'Education Loan', make: () => ({ ...base(), price: 1700000, paid: 'stages', growth: { min: 8, max: 14 }, setups: [
    newSetup({ name: 'Cashflow' }),
    ...[5, 10, 15].map((y) => newSetup({ name: `Loan, ${y} years`, type: 'loan', tenure: y, tenureUnit: 'years', rate: 7.5, rateType: 'emi', moratorium: 24 })),
  ] }) },
  { id: 'laptop', label: 'Laptop', group: 'Electronics', make: () => ({ ...base(), price: 275903, growth: { min: 10, max: 14 }, setups: [
    newSetup({ name: 'Axis Neo, Cashflow', ...neo }),
    newSetup({ name: 'Axis Neo, no-cost EMI', type: 'emi', tenure: 6, rate: 16, fee: 599, discount: 15000 }),
    newSetup({ name: 'HDFC Infinia, Cashflow', ...infinia }),
    newSetup({ name: 'Bank, Cashflow' }),
  ] }) },
  { id: 'tv', label: 'TV', group: 'Electronics', make: () => ({ ...base(), price: 71099, growth: { min: 10, max: 14 }, setups: [
    newSetup({ name: 'HDFC Infinia, Cashflow', ...infinia }),
    newSetup({ name: 'HDFC, no-cost EMI', type: 'emi', tenure: 6, rate: 15, fee: 199 }),
    newSetup({ name: 'Bank, Cashflow' }),
  ] }) },
  { id: 'mobile', label: 'Mobile', group: 'Electronics', make: () => ({ ...base(), price: 63999, growth: { min: 10, max: 14 }, setups: [
    newSetup({ name: 'HDFC Infinia, Cashflow', ...infinia }),
    newSetup({ name: 'HDFC, no-cost EMI', type: 'emi', tenure: 12, rate: 17, fee: 199 }),
    newSetup({ name: 'Bank, Cashflow' }),
  ] }) },
];
// What a first visit opens with: small, and it needs no past rates.
export const firstExample = () => EXAMPLES.find((e) => e.id === 'tv').make();

// ----- to the engine -----
const LABELS = {
  price: 'Price', growthRate: 'Growth rate', stageCount: 'Number of payments', stageEvery: 'Months between payments', stageAfter: 'The month of each stage', share: 'The share of each stage',
  discount: 'Discount', months: 'Tenure', interestRate: 'Interest', processingFee: 'Processing fee', moratoriumMonths: 'Months before EMIs start',
  'fund.profitPct': 'Profit in it', 'fund.exemptionUsed': 'Exemption already used',
  'payVia.reward.percent': 'Reward', 'payVia.reward.points': 'Points', 'payVia.reward.perSpend': 'Rupees spent', 'payVia.reward.pointValue': 'Value of a point',
  'payVia.reward': 'The reward', type: 'Type', min: 'The lowest', max: 'The highest', change: 'A rate change', afterMonths: 'Each change',
};

// A blank box that the engine needs. Thrown while a request is built, and shown beside what it belongs to.
class Blank extends Error {}
const need = (value, field) => {
  if (value === '' || !Number.isFinite(Number(value))) throw new Blank(`${LABELS[field]} is needed`);
  return Number(value);
};
const orZero = (value) => Number(value) || 0;
const whole = (value, field) => {
  const n = need(value, field);
  // 2.5 years is a whole number of months; 1.3 years is not.
  if (Math.abs(n - Math.round(n)) > 1e-6 || n < 0) throw new Blank(`${LABELS[field]} must be a whole number of months`);
  return Math.round(n);
};

function toSetup(s, rateChanges) {
  const common = { id: s.id, type: s.type, discount: orZero(s.discount) };
  if (s.type === 'emi' || s.type === 'loan') {
    need(s.tenure, 'months');
    const debt = { ...common, months: whole(tenureMonths(s), 'months'), interestRate: need(s.rate, 'interestRate'), processingFee: orZero(s.fee) };
    return s.type === 'emi' ? { ...debt, kind: s.kind } : { ...debt, moratoriumMonths: whole(orZero(s.moratorium), 'moratoriumMonths'), moratoriumInterest: s.beforeEmis, ...(isFloating(s) && { onRateChange: s.rateType, rateChanges }) };
  }
  const payVia = s.via === 'bank' ? { type: 'bank' } : { type: 'card', reward: s.reward === 'percent'
    ? { type: 'percent', percent: need(s.rewardPct, 'payVia.reward.percent') }
    : { type: 'points', points: need(s.points, 'payVia.reward.points'), perSpend: need(s.perSpend, 'payVia.reward.perSpend'), pointValue: need(s.pointValue, 'payVia.reward.pointValue') } };
  if (s.type === 'cashflow') return { ...common, payVia };
  return { ...common, payVia, fund: {
    taxType: s.taxType, longTerm: s.longTerm === 'yes', profitPct: need(s.profitPct, 'fund.profitPct'), growthRate: 0, // see growing
    exemptionUsed: s.taxType === 'equity1y' && s.longTerm === 'yes' ? orZero(s.exemptionUsed) : 0,
  } };
}

// What is sold would have grown like the rest of the visitor's money.
const growing = (rate) => (setup) => (setup.fund ? { ...setup, fund: { ...setup.fund, growthRate: rate } } : setup);

// The stages as the engine takes them, whose shares are in proportion to each other.
const MOST_STAGES = 100;
function stagesOf(c) {
  if (c.paid === 'stages') {
    const count = whole(c.stageCount, 'stageCount'), every = whole(c.stageEvery, 'stageEvery');
    if (count < 1 || count > MOST_STAGES) throw new Blank(`${LABELS.stageCount} must be between 1 and ${MOST_STAGES}`);
    if (!every) throw new Blank(`${LABELS.stageEvery} must be 1 or more`);
    return Array.from({ length: count }, (_, i) => ({ afterMonths: i * every, share: 1 }));
  }
  const stages = c.stages.map((s) => ({ afterMonths: whole(s.after, 'stageAfter'), share: need(s.share, 'share') }));
  if (stages.some((s) => s.share <= 0)) throw new Blank(`${LABELS.share} must be more than 0%`);
  if (stages.some((s, i) => i && s.afterMonths <= stages[i - 1].afterMonths)) throw new Blank('Each stage must be later than the one before it');
  const total = totalShare(c.stages);
  if (Math.abs(total - 100) > 0.05) throw new Blank(`The stages add up to ${total}% of the price, not 100%`);
  return stages;
}

// Equal stages in the form of custom ones, to be shown. None while the fields are unfinished.
export function equalStages(c) {
  try { return stagesOf({ ...c, paid: 'stages' }).map(({ afterMonths }, _, all) => ({ after: afterMonths, share: 100 / all.length })); } catch { return []; }
}

function toBase(c) {
  if (!isDate(c.date)) throw new Blank(`${isStaged(c) ? 'First payment' : 'Payment'} date is needed`);
  return {
    price: need(c.price, 'price'), incomeRange: c.incomeRange,
    ...(isStaged(c) && { stages: stagesOf(c) }),
  };
}

// The two ends of a range the visitor gave.
function ends({ min, max }, what) {
  const [low, high] = [need(min, 'min'), need(max, 'max')];
  if (low < 0 || high > 50) throw new Blank(`${what} must be between 0 and 50`);
  if (high < low) throw new Blank('The highest must not be below the lowest');
  return [low, high];
}

// A range as cases to work everything out at: [{ id, label, rate }], lowest first. The middle is there because what is
// cheapest between the two ends may be cheapest at neither.
function spread([low, high]) {
  const middle = { id: 'middle', label: 'Middle', rate: Math.round((low + high) * 50) / 100 };
  return low === high ? [middle] : [{ id: 'low', label: 'Lowest', rate: low }, middle, { id: 'high', label: 'Highest', rate: high }];
}
export const growthCases = (growth) => spread(ends(growth, 'Growth'));

// How the repo rate could move: [{ id, label, rate, changes }], lowest first, or none until the past is known. One set
// for every loan, as they would all live through the same years. `rate` is its average over the comparison, or null while
// today's rate is not known. Throws when the visitor's own changes are unfinished.
export function rateCases(rates, months) {
  const { curve, past, own } = rates;
  const as = (id, label, changes) => {
    const added = changes.reduce((sum, c) => sum + c.change * Math.max(0, months - c.afterMonths), 0) / months;
    return { id, label, rate: past && Math.round((past.now + added) * 10) / 10, changes };
  };
  if (curve === 'own') {
    const changes = own.map((row) => ({ afterMonths: whole(row.after, 'afterMonths'), change: need(row.change, 'change') }));
    if (changes.some((c, i) => i && c.afterMonths <= changes[i - 1].afterMonths)) throw new Blank('Each change must be later than the change before it');
    return [as('middle', 'Custom', changes)];
  }
  if (!past) return [];
  const asAdded = (path) => path.map(([afterMonths, change]) => ({ afterMonths, change }));
  const changes = followed(rates);
  if (changes) return [as('middle', monthOf(`${rates.follow}-01`, 0), asAdded(changes))];
  return PAST_CURVES.map(([id, label]) => as(id, label, asAdded(past[id])));
}
export const middleOf = (runs) => runs.find((r) => r.growth.id === 'middle' && (!r.rates || r.rates.id === 'middle'));

// The inflation to take out of future amounts: [{ id, label, rate }], lowest first. The past is taken over a stretch as long as the
// comparison. Throws when the visitor's own range is unfinished.
export function inflationCases(inflation, months) {
  const { from, past } = inflation;
  if (from === 'own') {
    return spread(ends(inflation, 'Inflation'));
  }
  if (!past) return [];
  const i = pastYears(past, months) - 1;
  return [{ id: 'low', label: 'Low', rate: past.low[i] }, { id: 'middle', label: 'Average', rate: past.average[i] }, { id: 'high', label: 'High', rate: past.high[i] }];
}
export const pastYears = (past, months) => Math.min(Math.max(1, Math.round(months / 12)), past.low.length);

// The engine names a field as a request does: "invalid input: setups[0].interestRate must be …".
function readable(error) {
  if (error instanceof Blank) return error.message;
  const text = String(error?.message ?? error).replace(/^invalid input: /, '').replace(/^setups\[\d+\]\./, '').replace(/ with rateChanges$/, '% as interest rates move');
  if (/^type cannot be emi/.test(text)) return 'A card EMI cannot pay a price that falls due in stages';
  const field = Object.keys(LABELS).filter((k) => text.startsWith(`${k} `)).sort((a, b) => b.length - a.length)[0];
  return field ? LABELS[field] + text.slice(field.length) : text[0].toUpperCase() + text.slice(1);
}

// Works out a comparison with the engine's `compare`: every way to pay, at every growth rate and, if a loan floats, for
// every way interest rates could move. All of them are measured at one date, when the last loan of any run ends.
// Whatever is unfinished or out of range is left out with the reason, by id, and the rest are still compared.
//   problems  why a way to pay is left out, by its id, and what is wrong with `growth`, `rates` or `inflation`
//   due       when the price itself falls due
//   runs      [{ id, growth, rates, result }], one for each pair of cases; `rates` is null if no loan floats
//   months    how long the comparison runs, or null
//   inflation the cases amounts are shown at, in the order of each result's figures in today's prices
//   price     the price itself in day-one prices, at each of them
//   at        works out any other growth rate the same way: at(growth rate, index of the interest rate case)
export function evaluate(comparison, compare) {
  const problems = {};
  const none = (error, due = null) => ({ error, problems, due, runs: [], months: null, inflation: [] });
  // A setup that cannot itself be wrong, so an error with it is about the price or the payer. Paid from
  // the bank, it pays the price exactly as it falls due.
  const probe = { id: 'probe', type: 'cashflow', payVia: { type: 'bank' } };
  let request, due;
  try {
    request = toBase(comparison);
    due = compare({ ...request, growthRate: 0, setups: [probe] }).setups[0].months;
  } catch (error) {
    return none(readable(error));
  }
  const attempt = (id, work) => {
    try { return [work()]; } catch (error) { problems[id] = readable(error); return []; }
  };
  const [growths = []] = attempt('growth', () => growthCases(comparison.growth));
  // A loan's length does not depend on how the past is averaged, so any length will do until the real one is known.
  const [moves = []] = attempt('rates', () => rateCases(comparison.rates, 12));
  const setups = comparison.setups.flatMap((s) => attempt(s.id, () => {
    if (isFloating(s) && !moves.length) throw new Blank(problems.rates ? 'The interest rate changes need fixing' : 'Past interest rates are not loaded');
    return (isFloating(s) ? moves : [null]).map((move) => {
      const setup = toSetup(s, move?.changes);
      compare({ ...request, growthRate: 0, setups: [setup] });
      return setup;
    });
  }));
  if (!setups.length) return none(null, due);
  const floats = setups.some((each) => each.length > 1 || each[0].rateChanges);
  const at = (i) => setups.map((each) => each[i] ?? each[0]);
  const months = Math.max(...(floats ? moves : [null]).map((_, i) => compare({ ...request, growthRate: 0, setups: at(i) }).horizonMonths));
  const [inflation = []] = attempt('inflation', () => inflationCases(comparison.inflation, months));
  const inflationRates = inflation.map((c) => c.rate);
  const rates = floats ? rateCases(comparison.rates, months) : [null];
  const work = (growthRate, i, more) => compare({ ...request, growthRate, inflationRates, horizonMonths: months, setups: at(i).map(growing(growthRate)), ...more });
  const runs = growths.flatMap((growth) => rates.map((move, i) => ({
    id: move ? `${growth.id}-${move.id}` : growth.id, growth, rates: move, result: work(growth.rate, i, { growthByMonth: true }),
  })));
  const price = compare({ ...request, growthRate: 0, inflationRates, setups: [probe] }).setups[0].youPayInTodaysPrices ?? [];
  return { error: null, problems, due, months, inflation, price, runs, at: work };
}

// ----- what borrowing really costs -----
// How far one way to pay is ahead of another at each whole growth rate, for each way interest rates could move, and where
// the lead changes hands. `at` is a run's own. Between whole rates the lead is close to a straight line.
export function leads({ at, cases, ahead, behind, inflation, upTo = 30 }) {
  return Array.from({ length: cases }, (_, i) => {
    const values = Array.from({ length: upTo + 1 }, (_, growth) => {
      const { setups } = at(growth, i), of = (id) => givenUp(setups.find((s) => s.id === id), inflation);
      return of(behind) - of(ahead);
    });
    const turns = values.flatMap((v, g) => (g && (values[g - 1] > 0) !== (v > 0) ? [{ growth: g - 1 + values[g - 1] / (values[g - 1] - v), up: v > 0 }] : []));
    return { values, turns };
  });
}
// The growth rate at which borrowing breaks even is what it really costs a year: interest, GST, fees and any discount missed by
// not paying upfront, as one rate. There is none if borrowing wins, or loses, at every rate, or the lead changes hands twice.
const costsNothing = ({ values, turns }) => !turns.length && values.at(-1) > 0;
const hasCost = ({ turns }) => turns.length === 1 && turns[0].up;
export function trueCost(lead) {
  if (hasCost(lead)) return `${lead.turns[0].growth.toFixed(1)}%`;
  return lead.turns.length ? '–' : costsNothing(lead) ? 'None' : `Over ${lead.values.length - 1}%`;
}
// In words, for one of the ways interest rates could move. The middle of three says the other two as well.
export function trueCostSaid(all, shown, name, upfront = '') {
  const lead = all[shown], cost = trueCost(lead), against = upfront && ` against ${upfront}`;
  if (costsNothing(lead)) return `${name} costs nothing extra${against}, so borrowing wins however fast your money grows.`;
  if (!lead.turns.length) return `${name} really costs ${cost.toLowerCase()} a year${against}. Paying upfront wins unless your money grows faster than that.`;
  if (!hasCost(lead)) return 'The winner changes more than once as your money grows faster, so there is no one yearly cost.';
  const others = all.length === 3 && shown === 1 && all.every(hasCost) ? `, or ${trueCost(all[0])} if interest rates stay low and ${trueCost(all[2])} if they go high` : '';
  return `${name} really costs about ${cost} a year${against}${others}. Borrowing wins if your money grows faster.`;
}

// A long schedule by calendar year: what was paid in each, and what was still owed at its end.
export function byYear(date, rows) {
  const years = new Map();
  for (const row of rows) {
    const year = monthOf(date, row.month).slice(-4);
    const sum = years.get(year) ?? { key: year, label: year, paid: 0, principal: 0, interest: 0, gst: 0, owed: null };
    for (const key of ['paid', 'principal', 'interest', 'gst']) sum[key] += row[key] ?? 0;
    sum.owed = row.owed ?? sum.owed;
    years.set(year, sum);
  }
  return [...years.values()];
}

// ----- saved and shared form -----
const VERSION = 1;
const number = (v) => v === '' || (typeof v === 'number' && Number.isFinite(v));
const oneOf = (...values) => (v) => values.includes(v);
const values = (list) => oneOf(...list.map((o) => o.value));
const text = (v) => typeof v === 'string' && v.length <= 200;
const listOf = (ok) => (v) => Array.isArray(v) && v.length <= 600 && v.every(ok);
const COMPARISON = {
  price: number, date: (v) => v === '' || isDate(v), paid: values(PAID), stageCount: number, stageEvery: number, incomeRange: values(INCOME_RANGES),
  stages: (v) => listOf((s) => s && number(s.after) && number(s.share))(v) && v.length > 0 && v.length <= MOST_STAGES,
};
const isYears = (v) => Array.isArray(v) && v.length > 0 && v.length <= 50 && v.every(Number.isFinite);
const INFLATION = {
  from: values(INFLATION_FROM), min: number, max: number,
  past: (v) => v === null || (isYears(v?.low) && ['average', 'high'].every((k) => isYears(v[k]) && v[k].length === v.low.length)),
};
const isChanges = listOf((c) => Array.isArray(c) && c.length === 2 && c.every(Number.isFinite));
const isMonth = (v) => typeof v === 'string' && /^\d{4}-(0[1-9]|1[0-2])$/.test(v);
const RATES = {
  curve: values(CURVES), follow: (v) => v === 'all' || isMonth(v), own: listOf((c) => c && number(c.after) && number(c.change)),
  past: (v) => v === null || (Number.isFinite(v?.now) && ['low', 'middle', 'high'].every((k) => isChanges(v[k]))
    && (v.starts === undefined || listOf((s) => isMonth(s?.month) && Number.isFinite(s.rate) && isChanges(s.changes))(v.starts))
    && (v.history === undefined || (listOf((h) => Array.isArray(h) && h.length === 2 && isMonth(h[0]) && Number.isFinite(h[1]))(v.history)
      && v.history.length > 0 && v.history[0][0] >= '1946-01' && v.history.at(-1)[0] < '2200-01' && v.history.every((h, i) => !i || h[0] > v.history[i - 1][0])))),
};
const GROWTH = { min: number, max: number };
const SETUP = {
  name: text, type: values(TYPES), discount: number,
  via: oneOf('bank', 'card'), reward: oneOf('points', 'percent'), points: number, perSpend: number, pointValue: number, rewardPct: number,
  taxType: values(TAX_TYPES), longTerm: oneOf('yes', 'no'), profitPct: number, exemptionUsed: number,
  kind: oneOf('noCost', 'card'), tenure: number, tenureUnit: oneOf('months', 'years'), rate: number, rateType: values(RATE_TYPES), fee: number, moratorium: number, beforeEmis: values(BEFORE_EMIS),
};
const pick = (from, shape) => Object.fromEntries(Object.keys(shape).map((key) => [key, from[key]]));

// Past rates are long, so they are kept only where a loan uses them.
export const toJson = (c) => JSON.stringify({
  v: VERSION, ...pick(c, COMPARISON), inflation: pick(c.inflation, INFLATION),
  rates: { ...pick(c.rates, RATES), ...(!(usesPast(c.rates) && c.setups.some(isFloating)) && { past: null }) },
  growth: pick(c.growth, GROWTH), setups: c.setups.map((s) => pick(s, SETUP)),
});

// Interest rates saved before they were chosen here, or when there were more choices.
function currentRates(saved) {
  if (saved?.curve === undefined) return newRates();
  const rates = { follow: 'all', ...saved };
  if (rates.curve === 'flat') return { ...rates, curve: 'own', own: [] };
  return ['all', 'low', 'middle', 'high'].includes(rates.curve) ? { ...rates, curve: 'past' } : rates;
}

// Reads what toJson wrote, in full or not at all: a comparison with a value missing would look right and be wrong.
export function fromJson(json) {
  let data;
  try { data = JSON.parse(json); } catch { throw new Error('it is damaged or incomplete'); }
  if (data?.v !== VERSION) throw new Error(Number.isInteger(data?.v) ? 'it was made by a different version of Funding Engine' : 'it is damaged or incomplete');
  const check = (from, shape) => {
    for (const [key, ok] of Object.entries(shape)) if (!from || !ok(from[key])) throw new Error('it is damaged or incomplete');
    return pick(from, shape);
  };
  if (!Array.isArray(data.setups)) throw new Error('it is damaged or incomplete');
  return {
    ...check({ stages: newStages(), ...data }, COMPARISON), inflation: check(data.inflation, INFLATION),
    rates: check(currentRates(data.rates), RATES),
    growth: check(data.growth, GROWTH), setups: data.setups.map((s) => newSetup(check({ beforeEmis: 'added', ...s }, SETUP))),
  };
}
