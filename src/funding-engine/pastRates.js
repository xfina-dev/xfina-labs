// What has happened before, from Xfina Data: how interest rates moved, and how fast prices rose.
//
// India's policy rate is given as three paths a floating loan can follow: the lowest, the average and the highest of
// what has happened before. Only the movement is used: the loan keeps its own rate and is moved by as much as the RBI
// moved its own.
import { ref } from 'vue';

const RATES = 'https://data.xfina.dev/v1/rates/bis-policy-rate-in.csv';
const PRICES = 'https://data.xfina.dev/v1/inflation/in-cpi-imf.csv';

// Reads a file of one figure a month: [{ month, [column] }].
export function parseMonths(csv, column) {
  const [head, ...lines] = csv.trim().split(/\r?\n/);
  if (head !== `month,${column}`) throw new Error('unexpected columns');
  const rows = lines.map((line) => { const [month, value] = line.split(','); return { month, [column]: value === '' ? NaN : Number(value) }; });
  if (!rows.length || rows.some((r) => !/^\d{4}-\d{2}$/.test(r.month) || !Number.isFinite(r[column]))) throw new Error('unexpected values');
  return rows;
}

// What the RBI has decided since the file was last brought up to date, by month. A month the file has is taken from it.
// https://rbi.org.in: 7 October 2026 and 4 December 2026.
const SINCE = [['2026-10', 5.5], ['2026-12', 6]];
const next = (month) => { const [y, m] = month.split('-').map(Number); return m === 12 ? `${y + 1}-01` : `${y}-${String(m + 1).padStart(2, '0')}`; };
export function upToDate(rows, since = SINCE) {
  const all = [...rows];
  for (const [month, rate] of since) {
    while (all.at(-1).month < month) { const last = all.at(-1), m = next(last.month); all.push({ month: m, rate: m === month ? rate : last.rate }); }
  }
  return all;
}

const FIRST = '2001-04'; // the repo rate; the series before it is the bank rate, which worked differently
const NEAR = 1; // a period counts if it began this close to today's rate: the falls from 9% cannot happen from 5%
const JUDGED = 60; // months a period is judged by, and must have. Early changes matter most, when most is still owed
const FOLLOWED = 36; // months a start must have after it, for the visitor to pick it
const PAUSE = 6; // months the rate rests where the past runs out, before going back over it
const LENGTH = 600; // months a path covers: the longest loan
const QUARTER = 0.25; // the RBI's usual step
const round = (x) => Math.round(x * 100) / 100;

// The rate in each month from a start in the past. Where the past runs out, it is gone back over the other way, and so
// on: the rate never goes flat for good, never jumps, and never leaves the levels it has really been at.
function from(rates, start) {
  const there = rates.slice(start), rest = (rate) => Array(PAUSE).fill(rate);
  const lap = [...there, ...rest(there.at(-1)), ...there.toReversed(), ...rest(there[0])];
  return Array.from({ length: LENGTH + 1 }, (_, m) => lap[m % lap.length]);
}
const changesIn = (levels) => levels.flatMap((rate, m) => (m && round(rate - levels[m - 1]) ? [[m, round(rate - levels[m - 1])]] : []));

// The history as it is kept: [[month, rate], …], the first month, each month the rate changed, and the last.
const kept = (rows) => rows.filter((r, i) => !i || i === rows.length - 1 || r.rate !== rows[i - 1].rate).map((r) => [r.month, r.rate]);
// Every month of it again: [{ month, rate }].
export function monthsOf(history) {
  const rows = [];
  history.forEach(([month, rate], i) => {
    const until = history[i + 1]?.[0];
    let m = month;
    do { rows.push({ month: m, rate }); m = next(m); } while (until && m < until);
  });
  return rows;
}
// The months a visitor can start from, and how the rate moved from one of them.
export const startsIn = (rows) => rows.slice(0, Math.max(0, rows.length - FOLLOWED));
export function changesFrom(history, month) {
  const rows = monthsOf(history), i = startsIn(rows).findIndex((r) => r.month === month);
  return i < 0 ? null : changesIn(from(rows.map((r) => r.rate), i));
}

// { now, low, middle, high, history }: the latest rate, and each path as [[months from the start, percentage points added], …].
// The series holds each month's closing rate, so a change made in a month is charged from the next.
export function pathsFrom(rows) {
  const known = rows.filter((r) => r.month >= FIRST);
  const rates = known.map((r) => r.rate), last = rates.length - 1;
  const starts = rates.flatMap((rate, i) => (last - i >= JUDGED && Math.abs(rate - rates[last]) <= NEAR ? [i] : []));
  if (!starts.length) throw new Error('no past period to go by');
  const moves = starts.map((i) => from(rates, i).map((rate) => rate - rates[i]));
  const early = (move) => move.slice(1, JUDGED + 1).reduce((sum, x) => sum + x, 0);
  const ranked = moves.toSorted((a, b) => early(a) - early(b));

  // The mean of all of them, in quarter points as a lender would charge it. It moves only once it is clearly past
  // half way, so that it does not flicker between two steps.
  let at = 0;
  const middle = moves[0].map((_, m) => {
    const mean = moves.reduce((sum, move) => sum + move[m], 0) / moves.length;
    if (m && Math.abs(mean - at) >= QUARTER * 0.7) at = Math.round(mean / QUARTER) * QUARTER;
    return at;
  });
  return { now: rates[last], low: changesIn(ranked[0]), middle: changesIn(middle), high: changesIn(ranked.at(-1)), history: kept(known) };
}

// Yearly inflation over every stretch of 1, 2, … 20 years since 2001: the lowest, the average and the highest, as
// { low: [% over 1 year, over 2, …], average, high }. The longer the stretch, the closer they are: prices have
// risen 16% in a year, but never by that much a year for ten.
const LONGEST = 20;
const FEWEST = 12; // stretches a length must have, to say anything
export function inflationFrom(rows) {
  const prices = rows.filter((r) => r.month >= FIRST).map((r) => r.index);
  const past = { low: [], average: [], high: [] };
  const tenth = (x) => Math.max(0, Math.round(x * 10) / 10);
  for (let years = 1; years <= LONGEST && prices.length - years * 12 >= FEWEST; years++) {
    const yearly = prices.slice(years * 12).map((price, i) => ((price / prices[i]) ** (1 / years) - 1) * 100);
    past.low.push(tenth(Math.min(...yearly)));
    past.average.push(tenth(yearly.reduce((sum, x) => sum + x, 0) / yearly.length));
    past.high.push(tenth(Math.max(...yearly)));
  }
  if (!past.low.length) throw new Error('too few months');
  return past;
}

// Each file is fetched once, when it is first needed. A failure is forgotten, so that it can be tried again.
function source(url, read) {
  const state = ref(''); // '' | 'loading' | 'failed'
  let loading = null;
  const get = async () => {
    state.value = 'loading';
    loading ??= fetch(url).then((r) => { if (!r.ok) throw new Error(`HTTP ${r.status}`); return r.text(); }).then(read);
    try {
      const result = await loading;
      state.value = '';
      return result;
    } catch {
      loading = null;
      state.value = 'failed';
      return null;
    }
  };
  return [state, get];
}
export const [ratesState, pastRates] = source(RATES, (csv) => pathsFrom(upToDate(parseMonths(csv, 'rate'))));
export const [inflationState, pastInflation] = source(PRICES, (csv) => inflationFrom(parseMonths(csv, 'index')));
