// The engine: one WASM module, loaded once, that does both halves of the work.
//
// `xfina` reads each publisher's download into a price series; `xfingine` is
// the computation layer. Neither depends on the other, so the module that puts
// them together lives here, in Labs, and is built from `engine/` by
// `npm run build:wasm`. See engine/src/lib.rs for the surface and
// engine/src/portfolio/mod.rs for where the computation half will move to once
// xfina-dev/xfingine#15 publishes its portfolio engine API.
//
// Everything runs in this tab. The files a user imports are read here, the
// parsed series stay inside the module, and nothing is uploaded.
import init, { readFile as wasmReadFile, dropFile, clearFiles, fileCsv, seriesCsv, run as wasmRun, version,
  planRows as wasmPlanRows, salarySpan as wasmSalarySpan, incomeTax as wasmIncomeTax,
  taxClass as wasmTaxClass, taxClassLabels as wasmTaxClassLabels } from './engine-pkg/engine.js';

/// What the module was built from, for the footer and the exported JSON, and
/// for telling a stored reading of a file apart from what this build would
/// make of it. Filled once the module loads; until then the page has not
/// needed it.
export const versions = { engine: null, xfina: null, xfingine: null, engineApi: null, parserRevision: null };

let loading = null;
let ready = false;
// The module used to be fetched on first use, because it is a megabyte and
// nothing needed it to draw. That stopped being true: the Plan step's own
// figures are the engine's salary curves and tax slabs, and the page had a
// second copy of both to avoid waiting for this. Two implementations of one set
// of rules is worse than a megabyte, so the page waits for the module once,
// before it mounts, and there is one implementation of everything.
//
// Everything the module exports is an ordinary synchronous call once this has
// resolved. Only the loading is asynchronous, which is why waiting for it once
// at the entry point costs the page nothing afterwards.
export function engineReady() {
  // The versions are filled here, not by each caller: anything that waits for
  // the module can then ask what it is, and `versions` is never half-set.
  loading ||= init().then(() => {
    ready = true;
    Object.assign(versions, version());
    return versions;
  });
  return loading;
}
/// Whether the module is loaded, for the few calls that are pointless before it
/// is: there is nothing to clear in a module that was never started.
export const engineLoaded = () => ready;

/// Reads one file's bytes. Resolves to the module's report, or to `{ error }`.
export async function readBytes(bytes, filename, modifiedTimestamp) {
  await engineReady();
  return wasmReadFile(bytes, { filename, modifiedTimestamp });
}

export { dropFile, clearFiles, fileCsv, seriesCsv };

/// Runs a backtest. Resolves to the run, or to `{ error }`.
export async function runBacktest(request) {
  await engineReady();
  return wasmRun(request);
}

// --- Reference series -------------------------------------------------------
// USD/INR and inflation come from Xfina Data as two-column CSVs, fetched here
// and handed to the engine as points: they are published files, not imports, so
// the parsers have nothing to work out about them.
const DATA = 'https://data.xfina.dev';
const cache = new Map();

export async function referencePoints(path) {
  if (!path) return [];
  if (cache.has(path)) return cache.get(path);
  const points = (async () => {
    const text = await (await fetch(`${DATA}/${path}`)).text();
    return parsePoints(text);
  })();
  cache.set(path, points);
  try {
    return await points;
  } catch (e) {
    cache.delete(path);
    throw e;
  }
}

// `date,value` with a heading row; a rate sheet has a buy and a sell column, in
// which case their mid-point is the rate. Anything unparseable is skipped
// rather than passed on as a zero.
export function parsePoints(text) {
  const lines = text.trim().split(/\r?\n/);
  if (!lines.length) return [];
  const head = lines[0].split(',').map((h) => h.trim().toLowerCase());
  const dateAt = Math.max(0, head.findIndex((h) => h === 'date' || h === 'month'));
  const columns = head.map((h, i) => (i === dateAt ? -1 : i)).filter((i) => i >= 0);
  const out = [];
  for (const line of lines.slice(1)) {
    const cells = line.split(',');
    const date = (cells[dateAt] || '').trim();
    if (!/^\d{4}-\d{2}(-\d{2})?$/.test(date)) continue;
    const values = columns.map((i) => Number(cells[i])).filter((v) => Number.isFinite(v) && v > 0);
    if (!values.length) continue;
    out.push([date, values.reduce((a, b) => a + b, 0) / values.length]);
  }
  return out;
}

// -----------------------------------------------------------------------------
// The engine's own arithmetic, for the figures the page draws before a run
// -----------------------------------------------------------------------------
//
// These are synchronous, and may only be called once `engineReady()` has
// resolved -- which `portfolio-engine/main.js` waits for before mounting, so by
// the time anything renders they are safe. They exist so that `plan.js` and
// `tax.js` have no arithmetic of their own.

/// One row per contribution year: the salary, the tax on it, the savings rate
/// and what goes in each month.
export const planRows = (plan) => wasmPlanRows(plan);
/// The salary the plan ends at, and the growth that gets it there.
export const salarySpan = (plan) => wasmSalarySpan(plan);
/// What a year's salary pays in income tax, under the current year's rules.
export const incomeTax = (salaryYear) => wasmIncomeTax(salaryYear);
/// Which tax class a holding is in. An unknown listing is passed as empty.
export const taxClass = (cls, region, vehicle, listing) =>
  wasmTaxClass(cls ?? '', region ?? '', vehicle ?? '', listing ?? '');
/// Every class and what it means, for the assumptions panel.
export const taxClassLabels = () => wasmTaxClassLabels();
