//! The simulation against arithmetic done by hand.
//!
//! The price grids here are invented and regular on purpose: a run whose
//! returns are known exactly is the only way to tell a real figure from a
//! plausible one.

use std::collections::BTreeMap;

use xfina_labs_engine::data::{Daily, InvestDay, Monthly};
use xfina_labs_engine::portfolio::metrics::{self, Context};
use xfina_labs_engine::portfolio::model::Strategy;
use xfina_labs_engine::portfolio::sim::{self, SimInput};
use xfina_labs_engine::portfolio::tax::{self, Treatment};

/// A daily series growing by a fixed rate each month, priced on the 1st and the
/// 28th of every month so both the investment day and the month's end have a
/// value.
fn grid(months: usize, monthly_return: f64, start: f64) -> Monthly {
    let mut points = BTreeMap::new();
    let mut value = start;
    for m in 0..months {
        let year = 2020 + (m / 12) as i32;
        let month = (m % 12) as u32 + 1;
        points.insert(
            chrono::NaiveDate::from_ymd_opt(year, month, 1).unwrap(),
            value,
        );
        value *= 1.0 + monthly_return;
        points.insert(
            chrono::NaiveDate::from_ymd_opt(year, month, 28).unwrap(),
            value,
        );
    }
    let daily = Daily(points);
    let end = chrono::NaiveDate::from_ymd_opt(2020 + (months / 12) as i32 + 1, 12, 31).unwrap();
    Monthly::sample(&daily, (2020, 1), months, InvestDay::FirstWorking, end).expect("sampled")
}

fn context<'a>(
    contribution: &'a [f64],
    invested: &'a [f64],
    to_today: &'a [f64],
    targets: &'a [f64],
) -> Context<'a> {
    Context {
        contribution,
        targets,
        invested,
        invested_today: invested,
        to_today,
        months: contribution.len(),
        inflation: 0.0,
        risk_free: 0.0,
    }
}

/// Every asset Indian equity, which is what these cases are about: they test the simulation,
/// not the tax table, and that is the treatment a run without a class falls back to anyway.
fn equity_each(n: usize) -> Vec<Treatment> {
    vec![tax::treatment(Some("equity-in")); n]
}

/// A salary in the top band all through, so a gain taxed "at your slab rate" pays 31.2%.
/// Flat on purpose: a case checking drift should not also be checking the slabs.
/// A salary at the top of the table without surcharge: 30 lakh, whose marginal rate is
/// 30% plus 4% cess. These tests passed that rate in directly until a slab-rate gain became
/// ordinary income rather than a multiplication.
fn top_band(months: usize) -> Vec<f64> {
    vec![3_000_000.0; months]
}

#[test]
fn one_asset_one_lumpsum_compounds_exactly() {
    let months = 12;
    let g = grid(months, 0.01, 100.0);
    let names = vec!["Only asset".to_string()];
    let targets = vec![1.0];
    let mut contribution = vec![0.0; months];
    contribution[0] = 1_000_000.0;
    let invested: Vec<f64> = contribution
        .iter()
        .scan(0.0, |a, c| {
            *a += c;
            Some(*a)
        })
        .collect();

    let buy = vec![g.buy.clone()];
    let mark = vec![g.mark.clone()];
    let treatments = equity_each(targets.len());
    let salary = top_band(months);
    let input = SimInput {
        buy: &buy,
        mark: &mark,
        names: &names,
        ids: &names,
        targets: &targets,
        contribution: &contribution,
        months,
        start_month_of_year: 1,
        treatments: &treatments,
        salary: &salary,
    };
    let out = sim::simulate(&input, &Strategy::Hold);
    // Bought on the 1st at 100, marked on the 28th of each month: twelve
    // months of 1% is 1.01^12.
    let expected = 1_000_000.0 * 1.01_f64.powi(12);
    assert!(
        (out.value[months - 1] - expected).abs() < 1.0,
        "final {} vs {expected}",
        out.value[months - 1]
    );
    assert_eq!(out.trades, 0);
    assert_eq!(out.taxes_paid, 0.0);

    let to_today = vec![1.0; months];
    let result = metrics::describe(
        &Strategy::Hold,
        out,
        &context(&contribution, &invested, &to_today, &[1.0]),
    );
    // A single lumpsum left alone: the money's return and the portfolio's are
    // the same, and both are 1.01^12 - 1.
    let annual = 1.01_f64.powi(12) - 1.0;
    assert!((result.twr - annual).abs() < 1e-6, "twr {}", result.twr);
    assert!((result.xirr - annual).abs() < 1e-4, "xirr {}", result.xirr);
    assert_eq!(result.mdd, 0.0);
    assert!(result.vol < 1e-9, "a constant return has no volatility");
}

#[test]
fn buy_and_hold_drifts_and_rebalancing_does_not() {
    let months = 36;
    // One asset doubling the other's growth: the weights must pull apart.
    let fast = grid(months, 0.02, 100.0);
    let slow = grid(months, 0.0, 100.0);
    let names = vec!["Fast".to_string(), "Slow".to_string()];
    let targets = vec![0.5, 0.5];
    let contribution = vec![10_000.0; months];
    let buy = vec![fast.buy.clone(), slow.buy.clone()];
    let mark = vec![fast.mark.clone(), slow.mark.clone()];
    let treatments = equity_each(targets.len());
    let salary = top_band(months);
    let input = SimInput {
        buy: &buy,
        mark: &mark,
        names: &names,
        ids: &names,
        targets: &targets,
        contribution: &contribution,
        months,
        start_month_of_year: 1,
        treatments: &treatments,
        salary: &salary,
    };

    let hold = sim::simulate(&input, &Strategy::Hold);
    let drift = hold.weights[months - 1][0] - 0.5;
    // The weight is arithmetic, not an impression. Nothing is ever sold, so each asset holds
    // the units every month's 5,000 bought at that month's price, and the fast asset's price
    // is 1.02^m against the slow one's flat 100. Recomputed here from the contributions
    // alone, with no reference to what the simulation did.
    let units = |monthly_return: f64| -> f64 {
        (0..months).map(|m| 5_000.0 / (100.0 * (1.0_f64 + monthly_return).powi(m as i32))).sum()
    };
    let worth = |monthly_return: f64| {
        units(monthly_return) * 100.0 * (1.0 + monthly_return).powi(months as i32)
    };
    let (fast_worth, slow_worth) = (worth(0.02), worth(0.0));
    let expected = fast_worth / (fast_worth + slow_worth);
    assert!(
        (hold.weights[months - 1][0] - expected).abs() < 1e-12,
        "the fast asset should be {expected} of the portfolio, not {}",
        hold.weights[months - 1][0]
    );
    // Which is a few points over target, not ten: the monthly contributions go in at target
    // and dilute the drift as fast as the growth makes it.
    assert!(drift > 0.05, "and that is a drift of {drift}");
    assert!(hold.rebalances.is_empty());

    let threshold = sim::simulate(
        &input,
        &Strategy::Threshold {
            band_type: "Absolute".into(),
            band_all: 5.0,
            range_own: Default::default(),
        },
    );
    let held = threshold.weights[months - 1][0] - 0.5;
    assert!(
        held.abs() <= drift,
        "rebalancing should hold the weight closer to target: {held} vs {drift}"
    );
    assert!(!threshold.rebalances.is_empty(), "it should have traded");
    // It sold at a gain, but a small one: the contributions here are 10,000 a month, so the
    // whole realised gain fits inside the 1.25 lakh a year that long-term equity gains go
    // untaxed up to. Paying nothing is the right answer, and the case below is the one that
    // checks tax is charged once the gain outgrows the exemption.
    assert_eq!(
        threshold.taxes_paid, 0.0,
        "a gain inside the year's exemption pays nothing: {}",
        threshold.taxes_paid
    );
    // Every sale is a sale of the overweight asset.
    assert!(threshold
        .transactions
        .iter()
        .filter(|t| t.event == "Sell")
        .all(|t| t.asset == "Fast"));
}

#[test]
fn perpetual_steers_new_money_to_the_underweight() {
    let months = 24;
    let fast = grid(months, 0.03, 100.0);
    let slow = grid(months, 0.0, 100.0);
    let names = vec!["Fast".to_string(), "Slow".to_string()];
    let targets = vec![0.5, 0.5];
    let contribution = vec![50_000.0; months];
    let buy = vec![fast.buy.clone(), slow.buy.clone()];
    let mark = vec![fast.mark.clone(), slow.mark.clone()];
    let treatments = equity_each(targets.len());
    let salary = top_band(months);
    let input = SimInput {
        buy: &buy,
        mark: &mark,
        names: &names,
        ids: &names,
        targets: &targets,
        contribution: &contribution,
        months,
        start_month_of_year: 1,
        treatments: &treatments,
        salary: &salary,
    };
    let out = sim::simulate(
        &input,
        &Strategy::Perpetual {
            max_drift: 10.0,
            min_drift: 5.0,
            sell_months: 6.0,
            ltcg_only: "Yes".into(),
        },
    );
    // After the first month every rupee should go to the laggard.
    let later: Vec<_> = out
        .transactions
        .iter()
        .filter(|t| t.event == "Buy" && t.month == 3)
        .collect();
    let into_slow: f64 = later.iter().filter(|t| t.asset == "Slow").map(|t| t.amount).sum();
    let into_fast: f64 = later.iter().filter(|t| t.asset == "Fast").map(|t| t.amount).sum();
    assert!(
        into_slow > into_fast,
        "new money should fill the underweight: {into_slow} vs {into_fast}"
    );
    // And with LTCG-only on, nothing is sold in the first year.
    assert!(out
        .transactions
        .iter()
        .filter(|t| t.event == "Sell")
        .all(|t| t.month >= 12));
}

#[test]
fn calendar_trades_only_in_its_month() {
    let months = 30;
    let fast = grid(months, 0.02, 100.0);
    let slow = grid(months, 0.0, 100.0);
    let names = vec!["Fast".to_string(), "Slow".to_string()];
    let targets = vec![0.5, 0.5];
    let contribution = vec![10_000.0; months];
    let buy = vec![fast.buy.clone(), slow.buy.clone()];
    let mark = vec![fast.mark.clone(), slow.mark.clone()];
    let treatments = equity_each(targets.len());
    let salary = top_band(months);
    let input = SimInput {
        buy: &buy,
        mark: &mark,
        names: &names,
        ids: &names,
        targets: &targets,
        contribution: &contribution,
        months,
        start_month_of_year: 1,
        treatments: &treatments,
        salary: &salary,
    };
    let out = sim::simulate(
        &input,
        &Strategy::Calendar {
            frequency: "Annual".into(),
            month: "January".into(),
        },
    );
    // The run starts in January 2020, so the rebalances fall in month 12 and 24.
    assert_eq!(out.rebalances, vec![12, 24]);
}

#[test]
fn a_fall_shows_up_as_a_drawdown_that_recovers() {
    // Up for a year, down 19% over two months, then back up for long enough to
    // climb out of it.
    let months = 30;
    let mut points = BTreeMap::new();
    let mut value: f64 = 100.0;
    for m in 0..months {
        let year = 2020 + (m / 12) as i32;
        let month = (m % 12) as u32 + 1;
        points.insert(
            chrono::NaiveDate::from_ymd_opt(year, month, 1).unwrap(),
            value,
        );
        value *= if m == 12 || m == 13 { 0.9 } else { 1.02 };
        points.insert(
            chrono::NaiveDate::from_ymd_opt(year, month, 28).unwrap(),
            value,
        );
    }
    let daily = Daily(points);
    let end = chrono::NaiveDate::from_ymd_opt(2024, 12, 31).unwrap();
    let g = Monthly::sample(&daily, (2020, 1), months, InvestDay::FirstWorking, end).unwrap();
    let names = vec!["Only".to_string()];
    let targets = vec![1.0];
    let mut contribution = vec![0.0; months];
    contribution[0] = 100_000.0;
    let invested: Vec<f64> = contribution
        .iter()
        .scan(0.0, |a, c| {
            *a += c;
            Some(*a)
        })
        .collect();
    let buy = vec![g.buy.clone()];
    let mark = vec![g.mark.clone()];
    let treatments = equity_each(targets.len());
    let salary = top_band(months);
    let input = SimInput {
        buy: &buy,
        mark: &mark,
        names: &names,
        ids: &names,
        targets: &targets,
        contribution: &contribution,
        months,
        start_month_of_year: 1,
        treatments: &treatments,
        salary: &salary,
    };
    let out = sim::simulate(&input, &Strategy::Hold);
    let to_today = vec![1.0; months];
    let result = metrics::describe(
        &Strategy::Hold,
        out,
        &context(&contribution, &invested, &to_today, &[1.0]),
    );
    // Two months of −10% compounded is −19%.
    assert!(
        (result.mdd - (0.9 * 0.9 - 1.0)).abs() < 1e-6,
        "mdd {}",
        result.mdd
    );
    let worst = result.episodes.first().expect("one episode");
    assert_eq!(worst.trough, 13);
    // 0.81 back above 1 at 2% a month takes ten more months, and the run has
    // twelve left, so the episode closes inside it.
    assert_eq!(worst.recovered, Some(24), "it should recover in month 24");
    // Twenty-eight months of +2% and two of -10%, so the monthly returns take two values and
    // the sample standard deviation of them is arithmetic. Annualised by root twelve.
    let n = months as f64;
    let mean = (28.0 * 0.02 + 2.0 * -0.10) / n;
    let variance =
        (28.0 * (0.02_f64 - mean).powi(2) + 2.0 * (-0.10_f64 - mean).powi(2)) / (n - 1.0);
    let expected_vol = variance.sqrt() * 12.0_f64.sqrt();
    assert!((result.vol - expected_vol).abs() < 1e-12, "vol {} vs {expected_vol}", result.vol);
}

/// A plan whose first contribution falls after the run's first year-end -- a
/// savings rate starting at 0% with no lumpsum -- holds nothing until then, and
/// the engine says so plainly: those months are worth nothing and their weights
/// are all zero. The page must not read such a row as an allocation (see
/// `weightRows` in src/portfolio-engine/runResults.js); this pins the engine
/// side of it, so a later change cannot quietly start reporting something else.
#[test]
fn months_before_the_first_contribution_hold_nothing() {
    let months = 24;
    let first = 14; // the first month any money goes in, past the first year-end
    let a = grid(months, 0.01, 100.0);
    let b = grid(months, 0.005, 50.0);
    let names = vec!["A".to_string(), "B".to_string()];
    let targets = vec![0.6, 0.4];
    let mut contribution = vec![0.0; months];
    for c in contribution.iter_mut().skip(first) {
        *c = 10_000.0;
    }
    let out = sim::simulate(
        &SimInput {
            buy: &[a.buy.clone(), b.buy.clone()],
            mark: &[a.mark.clone(), b.mark.clone()],
            names: &names,
            ids: &names,
            targets: &targets,
            contribution: &contribution,
            months,
            start_month_of_year: 1,
            treatments: &equity_each(targets.len()),
            salary: &top_band(months),
        },
        &Strategy::Hold,
    );

    for m in 0..first {
        assert_eq!(out.value[m], 0.0, "month {m} should hold nothing");
        assert!(
            out.weights[m].iter().all(|w| *w == 0.0),
            "month {m} should have no weights at all, got {:?}",
            out.weights[m]
        );
    }
    for m in first..months {
        assert!(out.value[m] > 0.0, "month {m} should hold something");
        let sum: f64 = out.weights[m].iter().sum();
        assert!((sum - 1.0).abs() < 1e-9, "month {m} weights sum to {sum}");
    }
}

/// An own band belongs to the asset it was set on.
///
/// Regression: `band_for` took a band by its position in the map, and only when
/// exactly one was set -- so a second own range made both assets fall back to
/// the shared band, and a single one applied to whichever asset sorted first.
/// With two assets of the same name in a run (Gold is an asset in India, the US
/// and Global alike) the page could not tell them apart either. Bands are now
/// keyed by the asset's id, which is its region and name together.
#[test]
fn an_own_band_moves_only_its_own_asset() {
    use std::collections::BTreeMap;
    use xfina_labs_engine::portfolio::model::Band;

    let months = 18;
    // India gold climbs; US gold sits still. Equal targets, so after a few
    // months the first is well over its target and the second well under.
    let a = grid(months, 0.05, 100.0);
    let b = grid(months, 0.0, 100.0);
    let names = vec!["Gold".to_string(), "Gold".to_string()];
    let ids = vec!["in:Gold".to_string(), "us:Gold".to_string()];
    let targets = vec![0.5, 0.5];
    let mut contribution = vec![0.0; months];
    contribution[0] = 1_000_000.0;

    // Bands wide enough that nothing is ever outside them.
    let wide = |keys: &[&str]| {
        let mut m = BTreeMap::new();
        for k in keys {
            m.insert((*k).to_string(), Band { lo: 0.0, hi: 100.0 });
        }
        m
    };

    let run = |range_own: BTreeMap<String, Band>| {
        let treatments = equity_each(targets.len());
    let salary = top_band(months);
    let input = SimInput {
            buy: &[a.buy.clone(), b.buy.clone()],
            mark: &[a.mark.clone(), b.mark.clone()],
            names: &names,
            ids: &ids,
            targets: &targets,
            contribution: &contribution,
            months,
            start_month_of_year: 1,
            treatments: &treatments,
            salary: &salary,
        };
        sim::simulate(
            &input,
            &Strategy::Threshold {
                band_type: "Absolute".into(),
                band_all: 5.0,
                range_own,
            },
        )
        .trades
    };

    // The shared ±5 band is breached by this drift.
    let shared = run(BTreeMap::new());
    assert!(shared > 0, "the shared band should have been breached");

    // Both assets given a band of their own: nothing is outside, so nothing
    // trades. This is what the old lookup could not do -- with two own ranges
    // set it applied neither, and both assets silently kept the shared band.
    assert_eq!(run(wide(&["in:Gold", "us:Gold"])), 0, "two own bands must both apply");

    // A band on the US asset alone leaves the India asset on the shared band,
    // which its drift still breaches. The old lookup took the single band by
    // position and applied it to the India asset instead, suppressing exactly
    // the trades that should happen.
    assert_eq!(
        run(wide(&["us:Gold"])), shared,
        "a band set on one asset must not be applied to the other"
    );

    // And a band belonging to an asset this run does not hold changes nothing.
    assert_eq!(
        run(wide(&["gl:Gold"])), shared,
        "a band for another asset must not be applied here"
    );
}
