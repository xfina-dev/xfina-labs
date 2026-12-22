// The investment plan: a lumpsum, then each month a share of take-home pay. The salary (before tax) and the
// savings rate (a share of what's left after tax) each move from a starting value to an ending one over the
// contribution years, along a chosen curve; income tax is the current year's slabs on that year's salary. Salary
// and rate change once a year (a raise, a new savings habit), not every month, so each contribution year has one
// salary and one monthly investment: (salary − tax) × savings rate.
//
// None of that arithmetic is here. It is `engine/src/portfolio/plan.rs`, which is what a run actually spends, and
// this module passes the plan to it. It used to be implemented twice, once here for the figures the page draws
// before a run and once in Rust for the run itself, with a test fixture holding the two together. One of them was
// always going to be wrong, and the drifting pair is why this file now only forwards.

// How a value travels from its start to its end, for the dropdown that offers them. Compound grows by the same
// percentage each year (the salary's natural curve); Linear by the same amount; Fast early covers most of the way
// in the first years; Fast late in the last; S-curve starts slow, speeds up mid-way, and settles. What each one
// does is `along` in plan.rs; these are only the names of them.
export const CURVES = ['Compound', 'Linear', 'Fast early', 'Fast late', 'S-curve'];

// The defaults, which the mock's results are built on.
export const DEFAULT_PLAN = {
  lumpsum: 1_000_000,
  salaryPer: 'year', // salaries are entered a year at a time (plans saved before this were a month at a time)
  salaryStart: 1_500_000, // a year, before tax
  salaryBy: 'Growth', // the salary's end is set by a yearly growth rate, or given as an ending salary
  salaryGrowth: 10, // % a year
  salaryEnd: 9_000_000,
  salaryCurve: 'Compound',
  rateStart: 30, // % of take-home (salary after tax) saved and invested
  rateEnd: 50,
  rateCurve: 'S-curve',
  investDay: 'First working day',
  startMonth: '2007-01',
  endMonth: '2026-09',
};

// Months from one 'YYYY-MM' to another, both included; and the contribution years they span. Date arithmetic on
// two strings, not a rule anybody can disagree about, so it stays here where the inputs are.
export const monthsBetween = (from, to) => (Number(to.slice(0, 4)) - Number(from.slice(0, 4))) * 12 + Number(to.slice(5, 7)) - Number(from.slice(5, 7)) + 1;
export const planYears = (p) => Math.max(1, Math.ceil(monthsBetween(p.startMonth, p.endMonth) / 12));

// The salary's end and its yearly growth, and one row per contribution year. Both are the engine's, called
// synchronously: the module is loaded before the page mounts (portfolio-engine/main.js), so by the time anything
// draws these are ordinary function calls.
export { planRows, salarySpan } from './engine.js';
