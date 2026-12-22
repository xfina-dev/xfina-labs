// Indian tax, as the page needs to speak about it.
//
// There is no arithmetic here and there must not be. Income tax is the current year's slabs with the standard
// deduction, the section 87A rebate and its marginal relief, surcharge and cess; which class a holding falls in
// is a short set of rules where region, listing and vehicle are read in a particular order. Both live in
// `engine/src/portfolio/tax.rs`, with the table of rates they feed, and this module forwards to them.
//
// It used to hold a second implementation of both, pinned to the engine's by a shared fixture. The fixture could
// only prove the two agreed, never that either was right, and they were wrong together: income tax had no
// marginal relief at the surcharge thresholds, so a hundred rupees of extra salary could cost five lakh in tax.
// One implementation is the fix for that, not a better fixture.

import { incomeTax, taxClass, taxClassLabels } from './engine.js';

export { incomeTax };

/// What share of a year's salary goes in income tax, as a percentage.
export const effectiveRate = (salaryYear) => (salaryYear > 0 ? (incomeTax(salaryYear) / salaryYear) * 100 : 0);

/// Which tax class a holding is in, from the catalogue's own words for it.
export const taxClassOf = ({ cls, region, vehicle, listing }) => taxClass(cls, region, vehicle, listing);

/// The same, from the catalogue's key for an asset (`india|gold|Gold`), the type badge its series carries, and
/// where the instrument behind it is listed. This is the form the Series screen has to hand.
export function taxClassOfKey(assetKey, vehicle, listing) {
  const [region, cls] = String(assetKey ?? '').split('|');
  return taxClass(cls, region, vehicle, listing);
}

/// What a class is, for the Assumptions panel: the engine's own sentence, so the panel cannot describe a rule the
/// run did not apply. A function rather than a constant because a constant would have to be built when this
/// module is first imported, which is before the engine has finished loading.
export const taxClassLabel = (cls) => labels()[cls];
let cached = null;
const labels = () => (cached ??= taxClassLabels());
