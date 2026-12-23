//! What must hold for every run, whatever the prices did.
//!
//! The other test files check figures that were worked out by hand, one case at a time. This
//! one checks statements that are true of *any* run -- the weights add up, the value is the
//! units times the price, no unit appears or vanishes -- against a few thousand generated
//! ones. A worked example proves the arithmetic right in the case somebody thought of; these
//! are what catch the case nobody did.
//!
//! The price paths include the ones a real series rarely supplies and a bug loves: a series
//! that only falls, one that never moves, one that doubles and then halves back to where it
//! started. Those are where sign errors, divisions by a vanished balance and lots that are
//! sold twice turn up.
//!
//! No property-testing crate: the engine's dependency tree has none, and adding one to
//! generate a handful of f64 vectors would be more machinery than the job needs. The cases
//! come from a small fixed-seed generator instead, so a failure names a case that can be
//! reproduced by running the same test again.
//!
//! **Tolerances.** Every comparison here is stated as a share of the quantity rather than a
//! number of rupees, because the quantities range over nine orders of magnitude -- a few
//! thousand rupees of contribution to a portfolio worth crores. `REL` is 1e-9, which is about
//! four decimal digits of headroom inside f64's sixteen: enough to absorb the reassociation
//! between the simulation's running totals and this file's recomputation of them, and far too
//! tight to absorb a lost lot or a double-counted sale. Where a quantity is a share of the
//! portfolio and so already of order 1 -- a weight, a drift -- the tolerance is absolute, at
//! 1e-9, for the same reason.

use xfina_labs_engine::portfolio::metrics::{self, Context};
use xfina_labs_engine::portfolio::model::{Band, Strategy};
use xfina_labs_engine::portfolio::sim::{self, SimInput};
use xfina_labs_engine::portfolio::tax::{self, Treatment};

const REL: f64 = 1e-9;
const LAKH: f64 = 100_000.0;

/// A small deterministic generator. Fixed seed, so a failing case is the same case next run.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        // xorshift64*: short, and more than random enough to shuffle price paths about.
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A fraction in `[0, 1)`.
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[(self.next_u64() % xs.len() as u64) as usize]
    }
}

/// The shapes a price path can take. The first four are the adversarial ones: a bug that
/// assumes prices rise, or that a balance is never zero, shows up in these and nowhere else.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    /// Never moves. Every return is zero, so every annualised figure must be too.
    Flat,
    /// Only falls. Every sale is at a loss, so every charge goes to the carried-loss path.
    OnlyFalls,
    /// Doubles over the first half and halves back over the second, ending where it began.
    UpThenDown,
    /// One month of collapse in the middle, then flat: a discontinuity, not a trend.
    Crash,
    Rising,
    Noisy,
}

/// `months + 1` prices: the month's buying price, and the next entry is what it is marked at.
fn path(shape: Shape, months: usize, start: f64, rng: &mut Rng) -> Vec<f64> {
    let n = months + 1;
    let mut out = Vec::with_capacity(n);
    let mut p = start;
    for m in 0..n {
        out.push(p);
        p *= match shape {
            Shape::Flat => 1.0,
            Shape::OnlyFalls => 0.98,
            Shape::UpThenDown => {
                if m < n / 2 {
                    2.0_f64.powf(1.0 / (n / 2).max(1) as f64)
                } else {
                    0.5_f64.powf(1.0 / (n - n / 2).max(1) as f64)
                }
            }
            Shape::Crash => {
                if m == n / 2 {
                    0.4
                } else {
                    1.0
                }
            }
            Shape::Rising => 1.0 + rng.range(0.002, 0.02),
            Shape::Noisy => 1.0 + rng.range(-0.12, 0.14),
        };
        // A price is a price: nothing here is allowed to reach zero and divide by it.
        p = p.max(1e-6);
    }
    out
}

struct Case {
    names: Vec<String>,
    targets: Vec<f64>,
    buy: Vec<Vec<f64>>,
    mark: Vec<Vec<f64>>,
    contribution: Vec<f64>,
    treatments: Vec<Treatment>,
    salary: Vec<f64>,
    months: usize,
    start_month_of_year: u32,
    shapes: Vec<Shape>,
    strategy: Strategy,
    label: String,
}

const CLASSES: [&str; 4] = ["equity-in", "other", "debt", "gold-listed"];
const SHAPES: [Shape; 6] = [
    Shape::Flat,
    Shape::OnlyFalls,
    Shape::UpThenDown,
    Shape::Crash,
    Shape::Rising,
    Shape::Noisy,
];

fn strategies(rng: &mut Rng) -> Strategy {
    match rng.next_u64() % 4 {
        0 => Strategy::Hold,
        1 => Strategy::Calendar {
            frequency: (*rng.pick(&["Annual", "Half-yearly"])).into(),
            month: (*rng.pick(&["January", "April", "January and July"])).into(),
        },
        2 => Strategy::Threshold {
            band_type: (*rng.pick(&["Absolute", "Relative"])).into(),
            band_all: rng.range(1.0, 15.0),
            range_own: Default::default(),
        },
        _ => Strategy::Perpetual {
            max_drift: rng.range(4.0, 15.0),
            min_drift: rng.range(0.0, 3.0),
            sell_months: rng.range(1.0, 12.0),
            ltcg_only: (*rng.pick(&["Yes", "No"])).into(),
        },
    }
}

fn case(rng: &mut Rng) -> Case {
    let n = 1 + (rng.next_u64() % 5) as usize;
    let months = 6 + (rng.next_u64() % 120) as usize;
    let mut weights: Vec<f64> = (0..n).map(|_| rng.range(0.05, 1.0)).collect();
    // One case in five is lopsided: a 95/5 split finds the overweight arithmetic that an
    // even allocation never exercises.
    if rng.unit() < 0.2 {
        weights[0] *= 20.0;
    }
    let sum: f64 = weights.iter().sum();
    let targets: Vec<f64> = weights.iter().map(|w| w / sum).collect();

    let shapes: Vec<Shape> = (0..n).map(|_| *rng.pick(&SHAPES)).collect();
    let paths: Vec<Vec<f64>> = shapes
        .iter()
        .map(|s| path(*s, months, rng.range(10.0, 5000.0), rng))
        .collect();
    let buy: Vec<Vec<f64>> = paths.iter().map(|p| p[..months].to_vec()).collect();
    let mark: Vec<Vec<f64>> = paths.iter().map(|p| p[1..=months].to_vec()).collect();

    // A lumpsum, a monthly amount, or both; and sometimes a plan that starts contributing
    // only part way in, which leaves the opening months holding nothing at all.
    let monthly = if rng.unit() < 0.15 { 0.0 } else { rng.range(1_000.0, 5.0 * LAKH) };
    let lumpsum = if rng.unit() < 0.3 { 0.0 } else { rng.range(1.0 * LAKH, 5e7) };
    let first = if rng.unit() < 0.2 { (rng.next_u64() % months as u64) as usize } else { 0 };
    let mut contribution = vec![0.0; months];
    for (m, c) in contribution.iter_mut().enumerate() {
        if m >= first {
            *c = monthly;
        }
    }
    if lumpsum > 0.0 {
        contribution[first] += lumpsum;
    }
    // Nothing at all going in is a run of its own, and the invariants must survive it.
    if rng.unit() < 0.05 {
        contribution = vec![0.0; months];
    }

    let classes: Vec<&str> = (0..n).map(|_| *rng.pick(&CLASSES)).collect();
    let treatments: Vec<Treatment> = classes.iter().map(|c| tax::treatment(Some(c))).collect();
    // The year's salary. 0 and 12 lakh sit inside the rebate band; 50.75 lakh and 1.0091 crore
    // sit inside surcharge relief bands, where the marginal rate at a point exceeds 1 and a
    // slab-rate gain used to be charged the whole of itself.
    let slab = *rng.pick(&[0.0, 1_200_000.0, 3_000_000.0, 5_075_000.0, 10_091_250.0, 21_000_000.0]);
    let strategy = strategies(rng);
    let label = format!(
        "{n} assets, {months} months, {shapes:?}, classes {classes:?}, salary {slab}, {}",
        strategy.id()
    );

    Case {
        names: (0..n).map(|k| format!("Asset {k}")).collect(),
        targets,
        buy,
        mark,
        contribution,
        treatments,
        salary: vec![slab; months],
        months,
        start_month_of_year: 1 + (rng.next_u64() % 12) as u32,
        shapes,
        strategy,
        label,
    }
}

impl Case {
    fn input(&self) -> SimInput<'_> {
        SimInput {
            buy: &self.buy,
            mark: &self.mark,
            names: &self.names,
            ids: &self.names,
            targets: &self.targets,
            contribution: &self.contribution,
            months: self.months,
            start_month_of_year: self.start_month_of_year,
            treatments: &self.treatments,
            salary: &self.salary,
        }
    }

    /// The units of each asset held at the end of month `m`, rebuilt from the transactions
    /// alone. The simulation keeps its own running total; this is the independent recount
    /// that it is checked against.
    fn units_from_transactions(&self, out: &sim::SimOut, upto: usize) -> Vec<f64> {
        let mut units = vec![0.0; self.names.len()];
        for t in &out.transactions {
            if t.month > upto || t.event == "Contribution" {
                continue;
            }
            let k = self.names.iter().position(|n| *n == t.asset).expect("a named asset");
            // A sale is recorded as a negative amount, so one sum covers both directions.
            units[k] += t.amount / self.buy[k][t.month];
        }
        units
    }
}

/// Every invariant, over every generated case. One test rather than a dozen, because each
/// case is expensive to build and every statement below is cheap to check on it.
#[test]
fn every_run_obeys_the_invariants() {
    let mut rng = Rng(0x5EED_1234_ABCD_0001);
    let mut cases = 0;
    let mut with_trades = 0;
    let mut with_tax = 0;

    for _ in 0..1500 {
        let c = case(&mut rng);
        let input = c.input();
        let out = sim::simulate(&input, &c.strategy);
        let ctx_invested: Vec<f64> = c
            .contribution
            .iter()
            .scan(0.0, |a, x| {
                *a += x;
                Some(*a)
            })
            .collect();
        let to_today = vec![1.0; c.months];

        let where_ = || format!("case: {}", c.label);

        // --- Shape -------------------------------------------------------------------
        assert_eq!(out.value.len(), c.months, "{}", where_());
        assert_eq!(out.weights.len(), c.months, "{}", where_());

        for m in 0..c.months {
            let v = out.value[m];
            assert!(v.is_finite() && v >= 0.0, "month {m} is worth {v}. {}", where_());

            // --- The weights add up ---------------------------------------------------
            // In every month the portfolio held anything. Months before the first rupee went
            // in hold nothing and report all-zero weights, which is the engine saying "no
            // allocation" rather than an allocation of nothing: see `drift_of`.
            let sum: f64 = out.weights[m].iter().sum();
            if v > 0.0 {
                assert!(
                    (sum - 1.0).abs() < 1e-9,
                    "month {m} weights sum to {sum}. {}",
                    where_()
                );
            } else {
                assert!(sum == 0.0, "month {m} is empty but weighted {sum}. {}", where_());
            }
            for w in &out.weights[m] {
                assert!(*w >= 0.0 && *w <= 1.0 + 1e-9, "month {m} weight {w}. {}", where_());
            }

            // --- The value is the units times the price -------------------------------
            // Rebuilt from the transactions, not read off the simulation's own total.
            let units = c.units_from_transactions(&out, m);
            for (k, u) in units.iter().enumerate() {
                assert!(*u >= -1e-9, "asset {k} holds {u} units in month {m}. {}", where_());
            }
            let rebuilt: f64 = units
                .iter()
                .enumerate()
                .map(|(k, u)| u * c.mark[k][m])
                .sum();
            assert!(
                (rebuilt - v).abs() <= REL * v.max(1.0),
                "month {m}: the transactions make it {rebuilt}, the run says {v}. {}",
                where_()
            );
            // And the weights describe that same holding.
            if v > 0.0 {
                for (k, u) in units.iter().enumerate() {
                    let implied = u * c.mark[k][m] / v;
                    assert!(
                        (implied - out.weights[m][k]).abs() < 1e-9,
                        "month {m} asset {k}: weight {} vs {implied}. {}",
                        out.weights[m][k],
                        where_()
                    );
                }
            }
        }

        // --- No unit appears or vanishes --------------------------------------------
        // Bought = sold + still held, per asset, over the whole run. This is the FIFO
        // bookkeeping in `sell`: a lot removed while units were left behind, or left behind
        // while its units were removed, breaks exactly here.
        let last = c.months - 1;
        for (k, name) in c.names.iter().enumerate() {
            let bought: f64 = out
                .transactions
                .iter()
                .filter(|t| t.event == "Buy" && t.asset == *name)
                .map(|t| t.amount / c.buy[k][t.month])
                .sum();
            let sold: f64 = out
                .transactions
                .iter()
                .filter(|t| t.event == "Sell" && t.asset == *name)
                .map(|t| -t.amount / c.buy[k][t.month])
                .sum();
            let held = if out.value[last] > 0.0 {
                out.weights[last][k] * out.value[last] / c.mark[k][last]
            } else {
                0.0
            };
            assert!(
                (bought - sold - held).abs() <= REL * bought.max(1.0),
                "asset {k}: bought {bought}, sold {sold}, holds {held}. {}",
                where_()
            );
            assert!(sold <= bought * (1.0 + REL), "asset {k} sold more than it bought. {}", where_());
        }

        // --- Tax ----------------------------------------------------------------------
        assert!(out.taxes_paid >= 0.0 && out.taxes_paid.is_finite(), "{}", where_());
        assert!(out.exit_tax >= 0.0 && out.exit_tax.is_finite(), "{}", where_());
        // A strategy that never traded realised nothing, so it owes nothing. Buy and hold is
        // the obvious case; a threshold band nothing ever breached is the one worth catching.
        if out.trades == 0 {
            assert_eq!(out.taxes_paid, 0.0, "no trades, but it paid tax. {}", where_());
            assert!(out.rebalances.is_empty(), "no trades, but it rebalanced. {}", where_());
            assert_eq!(out.sold.iter().sum::<f64>(), 0.0, "no trades, but it sold. {}", where_());
        }
        // Tax comes out of the proceeds, so it cannot exceed them: the sale that paid more
        // than it raised would leave the run reinvesting a negative sum.
        let proceeds: f64 = out.sold.iter().sum();
        assert!(
            out.taxes_paid <= proceeds * (1.0 + REL) + 1e-6,
            "tax of {} on proceeds of {proceeds}. {}",
            out.taxes_paid,
            where_()
        );
        // A series that only ever fell realises nothing but losses, which pay nothing.
        if c.shapes.iter().all(|s| *s == Shape::OnlyFalls) {
            assert_eq!(out.taxes_paid, 0.0, "a falling run paid tax. {}", where_());
            assert_eq!(out.exit_tax, 0.0, "a falling run owes exit tax. {}", where_());
        }
        // A series that never moved has no gain to tax, and nothing to rebalance either: new
        // money goes in at target and the prices never move it off.
        //
        // That last part is where floating point actually bit. An overweight is the difference
        // of two nearly-equal numbers the size of the whole portfolio, so a portfolio exactly
        // on target reports not zero but an ulp of its own value -- and against `> 0.0` that
        // was a sale. A 10-crore-a-month plan over flat prices reported two calendar
        // rebalances and sold four ten-millionths of a rupee. See `DUST` in `sim.rs`.
        if c.shapes.iter().all(|s| *s == Shape::Flat) {
            assert_eq!(out.taxes_paid, 0.0, "a flat run paid tax. {}", where_());
            assert_eq!(out.exit_tax, 0.0, "a flat run owes exit tax. {}", where_());
            assert_eq!(out.trades, 0, "a flat run traded. {}", where_());
            assert!(out.rebalances.is_empty(), "a flat run rebalanced. {}", where_());
            assert_eq!(out.turnover, 0.0, "a flat run turned over. {}", where_());
        }

        // --- The figures the results show ----------------------------------------------
        let result = metrics::describe(
            &c.strategy,
            out,
            &Context {
                contribution: &c.contribution,
                targets: &c.targets,
                invested: &ctx_invested,
                invested_today: &ctx_invested,
                to_today: &to_today,
                months: c.months,
                inflation: 0.06,
                risk_free: 0.065,
            },
        );

        // Drift is a share of the portfolio, so it lives in [0, 1]: 0 is on target and 1
        // would be the whole portfolio in the wrong asset, which only an allocation of
        // nothing could reach.
        for (what, d) in [("avg", result.drift_avg), ("max", result.drift_max)] {
            assert!(
                d.is_finite() && (0.0..=1.0).contains(&d),
                "drift {what} is {d}. {}",
                where_()
            );
        }
        assert!(
            result.drift_avg <= result.drift_max + 1e-9,
            "the average drift {} exceeds the worst month {}. {}",
            result.drift_avg,
            result.drift_max,
            where_()
        );
        // A drawdown is a fall from a peak: never positive, never past total loss.
        for d in &result.drawdown {
            assert!((-1.0..=0.0).contains(d), "drawdown {d}. {}", where_());
        }
        assert!((-1.0..=0.0).contains(&result.mdd), "mdd {}. {}", result.mdd, where_());
        assert!(result.vol >= 0.0 && result.vol.is_finite(), "vol {}. {}", result.vol, where_());
        assert!(result.turnover >= 0.0 && result.turnover.is_finite(), "{}", where_());
        for f in [result.r#final, result.xirr, result.twr, result.sharpe, result.post_tax] {
            assert!(f.is_finite(), "a result is not a number. {}", where_());
        }
        // Selling everything at the end cannot cost more than it is worth.
        assert!(
            result.post_tax >= -1e-6 && result.post_tax <= result.r#final * (1.0 + REL) + 1e-6,
            "post-tax {} against a final value of {}. {}",
            result.post_tax,
            result.r#final,
            where_()
        );

        cases += 1;
        if result.trades > 0 {
            with_trades += 1;
        }
        if result.taxes_paid > 0.0 {
            with_tax += 1;
        }
    }

    // The generator is only useful if it reaches the paths being checked. Without this a
    // change that made every case trivial would leave the test passing and checking nothing.
    assert_eq!(cases, 1500);
    assert!(with_trades > 300, "only {with_trades} cases traded at all");
    assert!(with_tax > 100, "only {with_tax} cases realised a taxable gain");
}

/// An own band given to every asset, wide enough that nothing is ever outside it, must leave
/// the run identical to buy and hold. A separate case because `range_own` needs asset ids.
#[test]
fn a_band_nothing_can_breach_never_trades() {
    let mut rng = Rng(0xB00B_1E50_0000_0007);
    for _ in 0..200 {
        let c = case(&mut rng);
        let mut range_own = std::collections::BTreeMap::new();
        for name in &c.names {
            range_own.insert(name.clone(), Band { lo: 0.0, hi: 100.0 });
        }
        let wide = sim::simulate(
            &c.input(),
            &Strategy::Threshold { band_type: "Absolute".into(), band_all: 5.0, range_own },
        );
        let hold = sim::simulate(&c.input(), &Strategy::Hold);
        assert_eq!(wide.trades, 0, "it traded inside a band it cannot leave. {}", c.label);
        assert_eq!(wide.taxes_paid, 0.0, "{}", c.label);
        for m in 0..c.months {
            assert!(
                (wide.value[m] - hold.value[m]).abs() <= REL * hold.value[m].max(1.0),
                "month {m}: {} vs buy and hold's {}. {}",
                wide.value[m],
                hold.value[m],
                c.label
            );
        }
    }
}

/// The order the assets were listed in must not change what the run pays in tax.
///
/// Nothing in the Act depends on it, so nothing in the engine may either. This is the
/// invariant that pins the section 112A exemption to the taxpayer's year: it is one 1.25 lakh
/// allowance shared across every holding taxed under 112A, and taking it from whichever asset
/// happened to sell first in a year made two runs over identical prices pay different tax
/// depending on how the request was ordered. Selling debt in April, where the allowance is
/// nil, set the year's allowance to zero and then taxed that year's equity gains in full.
#[test]
fn the_order_of_the_assets_changes_nothing() {
    let mut rng = Rng(0x0D8E_ED11_1122_2222);
    let mut checked = 0;
    for _ in 0..600 {
        let c = case(&mut rng);
        let n = c.names.len();
        if n < 2 {
            continue;
        }
        let straight = sim::simulate(&c.input(), &c.strategy);
        // The same run with the assets reversed. Every per-asset vector turns together, and
        // the strategy is the same object, so the only difference is the order.
        let names: Vec<String> = c.names.iter().rev().cloned().collect();
        let targets: Vec<f64> = c.targets.iter().rev().copied().collect();
        let buy: Vec<Vec<f64>> = c.buy.iter().rev().cloned().collect();
        let mark: Vec<Vec<f64>> = c.mark.iter().rev().cloned().collect();
        let treatments: Vec<Treatment> = c.treatments.iter().rev().copied().collect();
        let reversed = sim::simulate(
            &SimInput {
                buy: &buy,
                mark: &mark,
                names: &names,
                ids: &names,
                targets: &targets,
                contribution: &c.contribution,
                months: c.months,
                start_month_of_year: c.start_month_of_year,
                treatments: &treatments,
                salary: &c.salary,
            },
            &c.strategy,
        );
        let scale = straight.taxes_paid.abs().max(1.0);
        assert!(
            (straight.taxes_paid - reversed.taxes_paid).abs() <= REL * scale,
            "tax of {} listed one way and {} the other. {}",
            straight.taxes_paid,
            reversed.taxes_paid,
            c.label
        );
        let exit_scale = straight.exit_tax.abs().max(1.0);
        assert!(
            (straight.exit_tax - reversed.exit_tax).abs() <= REL * exit_scale,
            "exit tax of {} listed one way and {} the other. {}",
            straight.exit_tax,
            reversed.exit_tax,
            c.label
        );
        checked += 1;
    }
    assert!(checked > 300, "only {checked} cases had more than one asset");
}
