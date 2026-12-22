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
// What is deliberately not modelled is written down there too: the old regime.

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
//
// Two marginal reliefs, and they are different reliefs. At the rebate limit the tax is held
// down to the income above 12 lakh. At each surcharge threshold tax plus surcharge may not
// exceed what was payable at the threshold itself plus every rupee earned above it -- without
// which a hundred rupees over the fifty-lakh line would cost 1,12,354, and over the two-crore
// line 5,80,359. `tax.rs` carries the same two, and the shared figures pin them together.
export function incomeTax(salaryYear) {
  const taxable = Math.max(0, (Number(salaryYear) || 0) - STANDARD_DEDUCTION);
  const base = slabTax(taxable);
  const afterRebate = taxable <= REBATE_LIMIT
    ? Math.max(0, base - REBATE_CAP)
    : Math.min(base, taxable - REBATE_LIMIT);
  const charged = afterRebate + surchargeOn(afterRebate, taxable);
  // The highest threshold this income is over is the only one that can bite, and the list is
  // highest first. What was payable at the threshold exactly is the slabs plus the surcharge
  // band *below* this one -- at one crore that is the 10% band, because 15% needs more than a
  // crore -- and the rebate cannot reach this far up.
  const over = SURCHARGE.find(([at]) => taxable > at)?.[0];
  const relieved = over === undefined
    ? charged
    : Math.min(charged, slabTax(over) + surchargeOn(slabTax(over), over) + (taxable - over));
  return relieved * (1 + CESS);
}

/// The effective rate a salary pays, as a percentage, for showing beside the figure.
export const effectiveRate = (salaryYear) =>
  (Number(salaryYear) > 0 ? (incomeTax(salaryYear) / salaryYear) * 100 : 0);

// --- Which tax class a holding is in ----------------------------------------------------

// Three rates, and one holding that takes its period from one and its rate from another.
//
//   Equity      12.5% after twelve months, the first 1.25 lakh of the year exempt, 20% short
//   Other       12.5% after twenty-four months, no exemption, the slab rate while short
//   Debt        never long-term: every gain is ordinary income, at the slab rate
//
// Read in this order, and the order is the whole of it:
//
//   An Irish gold ETP first, because it is the one place a listing overrides everything else.
//   It is an ETC: a debt security, not a fund, however much metal stands behind it. So Debt,
//   and it never turns long-term at all.
//   Then region. Anything held abroad is Other, whatever it holds -- a US treasury ETF, a US
//   gold trust, an Indian feeder fund investing in the Nasdaq. None of them is an equity-
//   oriented Indian fund, and being abroad is what the law reads first.
//   Then, at home, a listed gold ETF: twelve months, because it is listed, but not equity, so
//   neither the exemption nor equity's 20% -- a short gain is ordinary income. The MCX spot
//   index stands in for one and follows it. An Indian gold fund of funds is not listed, so it
//   stays Other at twenty-four months.
//   Then Indian debt, and what is left is Indian equity.
//
// So gold is not one answer but three, and which one depends on where it is held and in what:
// twelve months here, twenty-four abroad, and never for the Irish notes.
//
// The keys are the engine's, and `tax.rs` holds what each one means.
export function taxClassOf({ cls, region, vehicle, listing }) {
  if (cls === 'gold' && listing === 'irish') return 'debt';
  if (region && region !== 'india') return 'other';
  // The catalogue's own word is `mf`; the Series screen's badge for the same thing is `MF`.
  if (cls === 'gold') return String(vehicle).toLowerCase() === 'mf' ? 'other' : 'gold-listed';
  if (cls === 'debt') return 'debt';
  return 'equity-in';
}

/// The same, from the catalogue's own key for an asset (`india|gold|Gold`), the type badge its
/// series carries, and where the instrument behind it is listed. This is the form the Series
/// screen has to hand. An unmatched series knows no listing, so an Irish gold note reads as
/// Other rather than Debt: twenty-four months instead of none, which is the forgiving way
/// round to be wrong.
export function taxClassOfKey(assetKey, vehicle, listing) {
  const [region, cls] = String(assetKey ?? '').split('|');
  return taxClassOf({ cls, region, vehicle, listing });
}

// What each class is, for the Assumptions panel. The rates live in `tax.rs`; these are the
// same sentences, because the panel has to say what the run did and the run reads that file.
export const TAX_CLASS_LABEL = {
  'equity-in': 'Indian equity: long after 12 months at 12.5% over ₹1.25 lakh a year, else 20%',
  'gold-listed': 'Indian gold ETF: long after 12 months at 12.5%, else at your slab rate',
  other: 'Everything else: long after 24 months at 12.5%, else at your slab rate',
  debt: 'Debt, Irish gold ETCs included: never long-term, every gain at your slab rate',
};
