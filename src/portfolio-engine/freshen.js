// Filling today's date into a download address.
//
// Some publishers' download addresses have to name the last day they should cover. That date cannot be written
// into tree.json: the tree is generated and committed, so whatever date the script wrote freezes there. Nasdaq's
// index export sat at endDate=2026-09-28 from the end of September until 2026-12-12, so every download in that
// stretch stopped on 28 September -- indistinguishable, from the outside, from Nasdaq having stopped publishing.
// WSJ's sat at 2026-10-02 the same way.
//
// So build-tree.mjs writes a token and this fills it in, each time the page loads:
//
//   {today}             2026-12-12    Nasdaq, in endDate=<date>T00:00:00.000
//   {todayMdy}          12/12/2026    WSJ
//   {todayEnd}          1797033600    Yahoo: the midnight AFTER the last day it should include
//   {daysSince:<date>}  6174          WSJ's row count, which has to grow with the range
//
// WSJ asks for a row count as well as a range, and serves the smaller of the two, so a frozen count cuts the
// file short even when the dates are right.
//
// Local date, never UTC. `toISOString()` reads yesterday before 05:30 IST, and these sites mean their own
// calendar day, so a UTC date asks the publisher for a day that has not started where the user is.
const two = (n) => String(n).padStart(2, '0');
const utcDay = (y, m, d) => Date.UTC(y, m, d) / 864e5;
const dayOf = (d) => utcDay(d.getFullYear(), d.getMonth(), d.getDate());

const TOKENS = {
  today: (d) => `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`,
  todayMdy: (d) => `${two(d.getMonth() + 1)}/${two(d.getDate())}/${d.getFullYear()}`,
  todayEnd: (d) => String((dayOf(d) + 1) * 86400),
};

export const freshen = (url, now = new Date()) =>
  url
    .replace(/\{(today|todayMdy|todayEnd)\}/g, (_, k) => TOKENS[k](now))
    .replace(/\{daysSince:(\d{4})-(\d{2})-(\d{2})\}/g, (_, y, m, d) =>
      String(dayOf(now) - utcDay(+y, +m - 1, +d) + 1));

// Every address on an instrument and on its alternatives.
export const freshenLinks = (o, now) =>
  (o.links ? { ...o, links: o.links.map((l) => ({ ...l, url: freshen(l.url, now) })) } : o);
