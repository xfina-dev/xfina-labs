// Indian tax, as it stands in the current year, applied to every year a run covers.
//
// The page's twin of `engine/src/portfolio/tax.rs`, and for the same reason `plan.js` and
// `plan.rs` are twins: the Plan Investments step shows what goes in each month, and the engine
// spends it. If the two disagreed about the tax, the table above the Run button would describe
// a plan that was never run.
//
// They are two implementations of one law, so they are pinned together rather than trusted:
// `tests/data/income-tax.json` holds salaries and what each pays, and both sides' tests read
// it. Change a slab here without changing it there and the Rust test fails, and the other way
// round. The year is named in the Rust file, once, and it is FY 2026-27 under the new regime.
//
// What is deliberately not modelled is written down there too: the old regime, and marginal
// relief at the surcharge thresholds.

const LAKH = 100_000;
const CRORE = 10_000_000;

const STANDARD_DEDUCTION = 75_000;
// [the top of each band, the rate inside it], the last one open-ended.
const SLABS = [
  [4 * LAKH, 0.0],
  [8 * LAKH, 0.05],
  [12 * LAKH, 0.1],
  [16 * LAKH, 0.15],
  [20 * LAKH, 0.2],
  [24 * LAKH, 0.25],
  [Infinity, 0.3],
];
const REBATE_LIMIT = 12 * LAKH;
const REBATE_CAP = 60_000;
const CESS = 0.04;
// [the income above which it applies, the rate], highest first.
const SURCHARGE = [
  [2 * CRORE, 0.25],
  [1 * CRORE, 0.15],
  [50 * LAKH, 0.1],
];

const slabTax = (taxable) => {
  let tax = 0, floor = 0;
  for (const [ceiling, rate] of SLABS) {
    if (taxable <= floor) break;
    tax += (Math.min(taxable, ceiling) - floor) * rate;
    floor = ceiling;
  }
  return tax;
};

const surchargeOn = (tax, taxable) => {
  for (const [over, rate] of SURCHARGE) if (taxable > over) return tax * rate;
  return 0;
};

/// What a salary pays in income tax for one year.
export function incomeTax(salaryYear) {
  const taxable = Math.max(0, (Number(salaryYear) || 0) - STANDARD_DEDUCTION);
  const base = slabTax(taxable);
  // The rebate, then the marginal relief that stops the cliff just past the limit.
  const afterRebate = taxable <= REBATE_LIMIT
    ? Math.max(0, base - REBATE_CAP)
    : Math.min(base, taxable - REBATE_LIMIT);
  return (afterRebate + surchargeOn(afterRebate, taxable)) * (1 + CESS);
}

/// The effective rate a salary pays, as a percentage, for showing beside the figure.
export const effectiveRate = (salaryYear) =>
  (Number(salaryYear) > 0 ? (incomeTax(salaryYear) / salaryYear) * 100 : 0);

// --- Which tax class a holding is in ----------------------------------------------------

// Region is read first, and that is the whole point: a US treasury ETF is not Indian debt and
// a US gold trust is not an Indian gold ETF. Being held abroad decides the treatment, whatever
// the holding is made of.
//
// The keys are the engine's, and `tax.rs` holds what each one means.
export function taxClassOf({ cls, region, vehicle }) {
  if (region && region !== 'india') return 'foreign';
  if (cls === 'debt') return 'debt';
  // A fund of funds is not listed, so it needs two years where an ETF needs one. `vehicle`
  // arrives either as the catalogue's own word (`mf`) or as the badge the Series screen shows
  // for what the file turned out to be (`MF`), so both are read.
  if (cls === 'gold') return String(vehicle).toLowerCase() === 'mf' ? 'gold-fund' : 'gold-listed';
  return 'equity-in';
}

/// The same, from the catalogue's own key for an asset (`india|gold|Gold`) and the type badge
/// its series carries. This is the form the Series screen has to hand.
export function taxClassOfKey(assetKey, vehicle) {
  const [region, cls] = String(assetKey ?? '').split('|');
  return taxClassOf({ cls, region, vehicle });
}

// What each class is, for the Assumptions panel. The rates live in `tax.rs`; these are the
// same sentences, because the panel has to say what the run did and the run reads that file.
export const TAX_CLASS_LABEL = {
  'equity-in': 'Indian equity: long after 12 months at 12.5% over ₹1.25 lakh a year, else 20%',
  foreign: 'Held abroad: long after 24 months at 12.5%, else at your slab rate',
  debt: 'Debt: never long-term, every gain at your slab rate',
  'gold-listed': 'Gold ETF: long after 12 months at 12.5%, else at your slab rate',
  'gold-fund': 'Gold fund: long after 24 months at 12.5%, else at your slab rate',
};
