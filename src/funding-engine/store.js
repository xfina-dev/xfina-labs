// The comparison on screen, the runs made of it, and where both are kept. The visitor's own is saved in this browser
// as it changes. A shared link opens beside it, unsaved, until they choose to keep it.
import { computed, reactive, ref, watch } from 'vue';
import { compare_funding, funding_rules } from 'xfingine/funding';
import { borrows, evaluate, firstExample, fromJson, isFloating, isStaged, middleOf, monthOf, newSetup, scenarios, toJson, usesPast, withUpfront } from './comparison.js';
import { changesFrom, pastInflation, pastRates } from './pastRates.js';
import { fromHash, isShared } from './share.js';

const STORAGE_KEY = 'xfina_labs_funding_engine';
const HISTORY_KEY = 'xfina_labs_funding_engine_history';
export const MAX_HISTORY = 50;
const read = (key) => { try { return localStorage.getItem(key); } catch { return null; } };
const write = (key, text) => { try { localStorage.setItem(key, text); } catch { /* blocked storage: it lasts for this visit only */ } };

export let rules; // the engine's tax rates, read by start() once the engine is loaded
export const comparison = reactive(firstExample());
export const open = ref(null); // the id of the one unfolded setup
export const shared = ref(false); // what is shown came from a link and is not saved
export const linkError = ref('');
export const hasOwn = ref(false);
export const outcome = computed(() => evaluate(comparison, compare_funding));

// The steps fold to a line each. Run folds them all, so the results come up near the top.
export const steps = reactive({ purchase: true, ways: true, outlook: true });
const fold = (unfolded) => Object.keys(steps).forEach((id) => { steps[id] = unfolded; });

const show = (next) => { Object.assign(comparison, withUpfront(next)); open.value = null; };
const clearHash = () => history.replaceState(null, '', location.pathname + location.search);

// ----- runs -----
// A run is a copy of the comparison as it was, and what it came to. Changing a setting leaves the results as they are
// until the next run.
export const run = ref(null);
export const tab = ref('result');
function makeRun(id, at, from) {
  const { error, problems, due, ...made } = evaluate(from, compare_funding);
  const pair = made.runs.length > 0 && !!scenarios(from, made.runs[0].result, null); // else there is nothing to compare
  return { ...made, work: made.at, id, at, comparison: from, pair };
}

// Every run of the visitor's own, newest first. Only the inputs are kept, with the few figures the list shows: the
// engine works the rest out again when a run is opened.
export const runs = ref(readHistory());
function readHistory() {
  try {
    const list = JSON.parse(read(HISTORY_KEY)) ?? [];
    return list.filter((e) => { try { fromJson(e.text); return true; } catch { return false; } });
  } catch { return []; }
}
const saveHistory = () => write(HISTORY_KEY, JSON.stringify(runs.value));

// Whether amounts are shown as the money moves, or with inflation taken out: one switch for every result.
export const unit = ref('Real');
// The inflation shown until another is picked: the average, or the middle of the visitor's own range.
export const usualInflation = ({ inflation }) => Math.max(0, inflation.findIndex((c) => c.id === 'middle'));
// Which scenario wins in the middle case, by how much, real and nominal, and in how many of the cases.
function lead(made) {
  const of = (r, inflation) => scenarios(made.comparison, r.result, inflation).options[0];
  const middle = scenarios(made.comparison, middleOf(made.runs).result, null), best = middle.options[0], side = Math.sign(best.lead);
  return {
    choice: side > 0 ? best.name : side ? (middle.upfronts.length > 1 ? middle.upfront.name : 'Pay upfront') : 'Both the same', nominal: Math.abs(best.lead),
    ahead: made.inflation.length ? Math.abs(of(middleOf(made.runs), usualInflation(made)).lead) : null, by: monthOf(made.comparison.date, made.months),
    choiceIn: made.runs.filter((r) => Math.sign(of(r, null).lead) === side).length, cases: made.runs.length,
  };
}
function remember(made) {
  runs.value = [{ id: made.id, at: made.at, taxYear: made.runs[0].result.taxYear, text: toJson(made.comparison), ...lead(made) }, ...runs.value].slice(0, MAX_HISTORY);
  saveHistory();
}

export function runNow() {
  const at = Date.now();
  run.value = makeRun(at, at, JSON.parse(JSON.stringify(comparison)));
  if (!shared.value) remember(run.value);
  open.value = null;
  tab.value = 'result';
  fold(false);
}
export async function openRun(entry) {
  const from = withUpfront(fromJson(entry.text));
  // Saved without the past rates its loans need.
  if (!from.rates.past && usesPast(from.rates) && from.setups.some(isFloating)) from.rates.past = structuredClone(await pastRates());
  const made = makeRun(entry.id, entry.at, from);
  if (!made.runs.length) return;
  run.value = made;
  tab.value = 'result';
  // Listed before the list was of two scenarios.
  if (entry.choice === undefined && made.pair) { Object.assign(entry, lead(made)); saveHistory(); }
}
const openLatest = () => { if (runs.value.length) openRun(runs.value[0]); else run.value = null; };
export function removeRun(entry) {
  runs.value = runs.value.filter((e) => e.id !== entry.id);
  saveHistory();
  if (run.value?.id === entry.id && !shared.value) { openLatest(); tab.value = 'history'; }
}
export function clearRuns() {
  runs.value = [];
  saveHistory();
  if (!shared.value) run.value = null;
}

export const blocked = computed(() => {
  const { error, runs: worked, problems } = outcome.value;
  if (error) return error;
  const works = (s) => !problems[s.id], loans = comparison.setups.filter(borrows);
  const upfronts = comparison.setups.filter((s) => !borrows(s));
  if (worked.length && !upfronts.some(works)) return `Paying upfront: ${problems[upfronts[0].id]}`;
  if (worked.length && loans.some(works)) return '';
  if (!loans.length) return 'Add a way for the bank to pay';
  return problems.growth ? `Growth: ${problems.growth}` : 'Every EMI and loan has something to fix';
});

// Which steps differ from the run on screen.
const parts = (c) => {
  const { setups, growth, inflation, rates, incomeRange, ...purchase } = JSON.parse(toJson(c));
  for (const key of ['starts', 'history']) delete rates.past?.[key]; // only what could be chosen, and an older run has none
  return { purchase, ways: [incomeRange, setups], outlook: [growth, inflation, rates] };
};
export const changed = computed(() => {
  if (!run.value) return { any: true };
  const now = parts(comparison), then = parts(run.value.comparison);
  const by = Object.fromEntries(Object.keys(now).map((id) => [id, JSON.stringify(now[id]) !== JSON.stringify(then[id])]));
  return { ...by, any: Object.values(by).some(Boolean) };
});

// ----- the visitor's own, and shared links -----
function openOwn() {
  const text = read(STORAGE_KEY);
  hasOwn.value = text !== null;
  try { show(text === null ? firstExample() : fromJson(text)); } catch { show(firstExample()); }
}

async function openHash() {
  if (!isShared(location.hash)) return;
  try {
    const next = await fromHash(location.hash);
    linkError.value = '';
    undoText.value = null;
    shared.value = true;
    show(next);
    // Whoever opens a link came for the answer, so it is already run.
    run.value = null;
    if (!blocked.value) runNow();
  } catch (error) {
    linkError.value = `This link can't be opened: ${error.message}. ${hasOwn.value ? 'Your own comparison is below, unchanged.' : 'An example is below.'}`;
    if (shared.value) leaveShared();
    clearHash();
  }
}

// Past figures are filled in once they are known. A failure is left for the visitor to retry. The visitor's own comparison
// is brought up to the latest when the page opens. A shared one keeps what it was made with.
export async function fillRates() {
  const past = structuredClone(await pastRates());
  const { rates } = comparison; // read now, as another may have been opened meanwhile
  if (!past || (shared.value && rates.past?.history)) return;
  rates.past = past;
  if (rates.follow !== 'all' && !changesFrom(past.history, rates.follow)) rates.follow = 'all';
}
export async function fillInflation() {
  const { inflation } = comparison;
  if (inflation.from !== 'past' || inflation.past) return;
  const past = await pastInflation();
  if (past) inflation.past = structuredClone(past);
}

export async function start() {
  rules = funding_rules();
  openOwn();
  openLatest();
  await openHash();
  window.addEventListener('hashchange', openHash);
  if (!shared.value) fillRates();
  watch(() => !comparison.rates.past, (none) => { if (none) fillRates(); }, { immediate: true });
  watch(() => comparison.inflation.from === 'past' && !comparison.inflation.past, fillInflation, { immediate: true });
  // Only a real change is saved, so a visitor who only looked at the example has nothing of their own yet.
  let last = toJson(comparison);
  watch(comparison, () => {
    const text = toJson(comparison);
    if (shared.value || text === last) { if (!shared.value) last = text; return; }
    // Past figures arriving are not an edit either.
    if (!hasOwn.value && withoutPast(text) === withoutPast(last)) { last = text; return; }
    last = text;
    // Undo takes back an example or an old run, never the edits made since.
    if (withoutPast(text) !== replacedBy) undoText.value = null;
    hasOwn.value = true;
    write(STORAGE_KEY, text);
  });
}

export function keepShared() {
  write(STORAGE_KEY, toJson(comparison));
  hasOwn.value = true;
  shared.value = false;
  if (run.value) remember(run.value);
  clearHash();
}
export function leaveShared() {
  shared.value = false;
  clearHash();
  openOwn();
  openLatest();
  fold(true);
}

// ----- replacing the whole comparison -----
const undoText = ref(null); // what was replaced
let replacedBy = null; // and what by, but for past figures, which arrive on their own
const withoutPast = (text) => JSON.stringify(JSON.parse(text), (key, value) => (key === 'past' ? undefined : value));
export const canUndo = computed(() => undoText.value !== null);

function replace(next) {
  undoText.value = toJson(comparison);
  show(next);
  replacedBy = withoutPast(toJson(comparison));
  fold(true);
}
export const showExample = (example) => replace(example.make());
export function editRun(entry) {
  if (shared.value) leaveShared();
  replace(fromJson(entry.text));
  openRun(entry);
}
export function undoReplace() {
  show(fromJson(undoText.value));
  undoText.value = null;
}

// ----- ways to pay -----
export function addUpfront() {
  const s = newSetup({ via: 'card' }); // the usual other way, after a bank payment
  comparison.setups.push(s);
  open.value = s.id;
}
export function addSetup() {
  // A card EMI cannot pay a price that falls due in stages, and a loan's EMIs start once the last is paid.
  const s = newSetup(isStaged(comparison) ? { type: 'loan', tenure: 5, tenureUnit: 'years', rate: 9, moratorium: outcome.value.due?.at(-1)?.month ?? '' } : { type: 'emi' });
  comparison.setups.push(s);
  open.value = s.id;
}
export function copySetup(s) {
  const { id, ...values } = JSON.parse(JSON.stringify(s));
  const copy = newSetup({ ...values, name: s.name && `${s.name} (copy)` });
  comparison.setups.splice(comparison.setups.indexOf(s) + 1, 0, copy);
  open.value = copy.id;
}
export function removeSetup(s) {
  comparison.setups.splice(comparison.setups.indexOf(s), 1);
}
