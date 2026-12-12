// Download addresses that have to end at today.
//
// tree.json is generated and committed, so a date written into it at build time stays there. That is not a
// hypothetical: Nasdaq's index export carried endDate=2026-09-28 from late September to 2026-12-12, and every
// download taken in those ten weeks ended on 28 September. The data was there the whole time.
//
// So the tree carries tokens and freshen.js fills them in at page load. These check both halves: that the
// resolver is right, and that no address in the real tree has gone back to carrying a date.

import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { freshen, freshenLinks } from '../src/portfolio-engine/freshen.js';

const tree = JSON.parse(readFileSync(new URL('../src/portfolio-engine/tree.json', import.meta.url), 'utf8'));
const urls = tree.nodes.flatMap((n) =>
  n.instruments.flatMap((i) => [i, ...(i.alts || [])].flatMap((g) => (g.links || []).map((l) => l.url))));

// Noon, so a local-vs-UTC slip cannot hide: IST is +5:30, so 12:00 local is 06:30 UTC and both agree.
const noon = new Date(2026, 11, 12, 12, 0, 0);

test('each token becomes the day the page is loaded', () => {
  assert.equal(freshen('e={today}', noon), 'e=2026-12-12');
  assert.equal(freshen('e={todayMdy}', noon), 'e=12/12/2026');
  // The midnight after 12 Dec 2026 UTC.
  assert.equal(freshen('p={todayEnd}', noon), `p=${Date.UTC(2026, 11, 13) / 1000}`);
  assert.equal(freshen('n={daysSince:2026-12-01}', noon), 'n=12');
  assert.equal(freshen('n={daysSince:1985-01-31}', noon), 'n=15291');
});

test('a token appearing twice is filled in both times', () => {
  assert.equal(freshen('a={daysSince:2026-12-10}&b={daysSince:2026-12-10}', noon), 'a=3&b=3');
});

test('an address with no token is left exactly as it is', () => {
  const plain = 'https://indexes.nasdaq.com/Index/History/NDX';
  assert.equal(freshen(plain, noon), plain);
});

// Before 05:30 IST the UTC day is still yesterday. The date these sites want is the user's own calendar day,
// so an address built from toISOString() asks for a day that has not started yet where the user is.
test('an early-morning load uses the local day, not the UTC one', () => {
  const earlyIST = new Date(2026, 11, 12, 1, 30, 0);
  assert.equal(freshen('{today}', earlyIST), '2026-12-12');
});

test('every tokenised address in the tree resolves, leaving no braces behind', () => {
  const tokened = urls.filter((u) => u.includes('{'));
  assert.ok(tokened.length >= 7, `expected the Nasdaq, WSJ and Yahoo addresses, found ${tokened.length}`);
  for (const u of tokened) {
    const out = freshen(u, noon);
    assert.ok(!/[{}]/.test(out), `unresolved token in ${out}`);
    assert.doesNotThrow(() => new URL(out), `not a URL after filling in: ${out}`);
  }
});

// The whole point. A date left in the tree is the bug this file exists to catch.
test('no download address carries a hard-coded end date', () => {
  for (const u of urls) {
    const m = u.match(/(?:endDate|period2)=(?!\{)([^&]+)/);
    assert.equal(m, null, `${m?.[1]} is frozen into ${u}`);
  }
});

test('freshenLinks rewrites every link and keeps the rest of the instrument', () => {
  const i = { name: 'x', how: 'nasdaqIndex', links: [{ label: 'a', url: 'e={today}' }, { label: 'b', url: 'plain' }] };
  const out = freshenLinks(i, noon);
  assert.equal(out.name, 'x');
  assert.deepEqual(out.links.map((l) => l.url), ['e=2026-12-12', 'plain']);
  assert.deepEqual(i.links.map((l) => l.url), ['e={today}', 'plain'], 'the tree itself must not be mutated');
});

test('an instrument with no links is returned untouched', () => {
  const i = { name: 'x' };
  assert.equal(freshenLinks(i, noon), i);
});
