//! The metrics against answers that can be worked out on paper.
//!
//! A fixture says a figure has not changed. It cannot say the figure was ever right: a sign
//! the wrong way round, or a return annualised by 12 where it wanted the twelfth root, is
//! recorded as faithfully as a correct one. So each case here is a series whose metrics
//! follow from arithmetic rather than from a previous run of this code.
//!
//!   A series compounding at a constant rate has that rate as its CAGR, exactly.
//!   A series that never moves has no return, no volatility, no drawdown and no tax.
//!   A single lumpsum has one cash flow, so its XIRR and its CAGR are the same number.
//!
//! **Tolerances.** Where the expected figure is an exact decimal -- zero volatility, zero
//! drift, no tax -- the assertion is exact, because there is no arithmetic between the input
//! and the answer that could round. Where it is the end of a chain of powers and roots, the
//! tolerance is 1e-12 for a quantity of order 1, which is about four digits inside what f64
//! carries and far tighter than any mistake of substance. The one loose case is XIRR at 1e-9:
//! it is the root of a polynomial found by Newton's method, which stops when its step falls
//! under 1e-12, so the answer is as good as that iteration and no better. Each is named at
//! the assertion that uses it.

use xfina_labs_engine::portfolio::metrics::{self, Context};
use xfina_labs_engine::portfolio::model::{Strategy, StrategyResult};
use xfina_labs_engine::portfolio::sim::{self, SimInput};
use xfina_labs_engine::portfolio::tax::{self, Treatment};

/// A price that moves by `monthly` every month, for `months + 1` points: what each month buys
/// at, and what it is marked at.
fn steady(months: usize, monthly: f64, start: f64) -> (Vec<f64>, Vec<f64>) {
    let mut p = Vec::with_capacity(months + 1);
    let mut x = start;
    for _ in 0..=months {
        p.push(x);
        x *= 1.0 + monthly;
    }
    (p[..months].to_vec(), p[1..=months].to_vec())
}

fn equity(n: usize) -> Vec<Treatment> {
    vec![tax::treatment(Some("equity-in")); n]
}

/// The figures for a one-asset run over a given price path, held and never traded.
fn one_asset(
    buy: Vec<f64>,
    mark: Vec<f64>,
    contribution: Vec<f64>,
    inflation: f64,
) -> StrategyResult {
    let names = vec!["Only".to_string()];
    let targets = vec![1.0];
    run(&names, &targets, vec![buy], vec![mark], contribution, inflation)
}

fn run(
    names: &[String],
    targets: &[f64],
    buy: Vec<Vec<f64>>,
    mark: Vec<Vec<f64>>,
    contribution: Vec<f64>,
    inflation: f64,
) -> StrategyResult {
    let months = contribution.len();
    let treatments = equity(names.len());
    // 30 lakh: the salary whose marginal rate is the 31.2% this test used to pass directly.
    let salary = vec![3_000_000.0; months];
    let out = sim::simulate(
        &SimInput {
            buy: &buy,
            mark: &mark,
            names,
            ids: names,
            targets,
            contribution: &contribution,
            months,
            start_month_of_year: 4,
            treatments: &treatments,
            salary: &salary,
        },
        &Strategy::Hold,
    );
    let invested: Vec<f64> = contribution
        .iter()
        .scan(0.0, |a, c| {
            *a += c;
            Some(*a)
        })
        .collect();
    let to_today = vec![1.0; months];
    metrics::describe(
        &Strategy::Hold,
        out,
        &Context {
            contribution: &contribution,
            targets,
            invested: &invested,
            invested_today: &invested,
            to_today: &to_today,
            months,
            inflation,
            risk_free: 0.0,
        },
    )
}

/// Ten years at a constant 10% a year is a CAGR of exactly 10%, and the contribution plan
/// cannot move it.
///
/// This is the whole claim of a time-weighted return: it measures the portfolio and not the
/// rupees, so a lumpsum and a monthly plan over the same prices score the same. It is also
/// the case that catches an annualisation done by multiplying by 12 where it wanted the
/// twelfth root -- that mistake reads 10% as 213% here.
///
/// Tolerance 1e-12 on a quantity of order 1: the answer is a power and a root of an exact
/// decimal, with nothing in between that could round further.
#[test]
fn a_constant_ten_percent_a_year_is_a_cagr_of_ten_percent() {
    let months = 120;
    let monthly = 1.10_f64.powf(1.0 / 12.0) - 1.0;
    let (buy, mark) = steady(months, monthly, 250.0);

    let mut lumpsum = vec![0.0; months];
    lumpsum[0] = 10.0 * 100_000.0;
    let a = one_asset(buy.clone(), mark.clone(), lumpsum, 0.0);
    assert!((a.twr - 0.10).abs() < 1e-12, "lumpsum: {}", a.twr);

    let b = one_asset(buy.clone(), mark.clone(), vec![25_000.0; months], 0.0);
    assert!((b.twr - 0.10).abs() < 1e-12, "monthly: {}", b.twr);

    // Both, together, and still 10%.
    let mut both = vec![25_000.0; months];
    both[0] += 10.0 * 100_000.0;
    let c = one_asset(buy, mark, both, 0.0);
    assert!((c.twr - 0.10).abs() < 1e-12, "both: {}", c.twr);

    // A constant return has no spread about its mean and never falls, so no risk either.
    for r in [&a, &b, &c] {
        assert!(r.vol < 1e-12, "a constant return has a volatility of {}", r.vol);
        assert_eq!(r.mdd, 0.0, "a series that only rises has no drawdown");
        assert!(r.episodes.is_empty(), "nor any drawdown episodes");
    }

    // Deflated by the same 10%, the real return is nothing at all: (1.1 / 1.1) - 1.
    let real = one_asset(steady(months, monthly, 250.0).0, steady(months, monthly, 250.0).1, {
        let mut c = vec![0.0; months];
        c[0] = 1_000_000.0;
        c
    }, 0.10);
    assert!(real.twr_real.abs() < 1e-12, "real twr {}", real.twr_real);
}

/// A series that never moves earns nothing, risks nothing, drifts nowhere and pays no tax.
///
/// Not every assertion here can be exact, and which ones cannot is worth knowing. Money is
/// turned into units by dividing by a price and back into money by multiplying by it, and
/// that round trip is not exact in binary: a contribution of 20,000 into a price of 4,321
/// comes back as 20,000 give or take an ulp. So a flat series produces monthly returns of
/// about 1e-16 rather than 0, and a volatility of 1.2e-16 rather than 0.
///
/// One figure here passes through no such round trip and is asserted exactly: the tax. A lot
/// bought at a price and marked at the same price has a gain of `(p - p) * units`, which is
/// zero in binary as surely as in decimal, so a flat series realises nothing and owes nothing
/// to the rupee.
///
/// Everything else inherits the noise, including two that look as though they could not. The
/// drawdown is a running maximum over the chained index, so an index that dips an ulp below
/// its own peak reports a drawdown of -3.3e-16. The drift is a sum of distances between
/// weights and targets, and the weights are that same round trip divided by its own total.
/// Both are checked to 1e-12: four orders of magnitude above what the round trip can produce,
/// and nine below the smallest figure either would ever be shown at.
#[test]
fn a_flat_series_earns_nothing_and_risks_nothing() {
    let months = 60;
    let (buy, mark) = steady(months, 0.0, 100.0);
    // Two assets, so drift has something to be a drift of.
    let names = vec!["A".to_string(), "B".to_string()];
    let targets = vec![0.7, 0.3];
    let other = steady(months, 0.0, 4321.0);
    let r = run(
        &names,
        &targets,
        vec![buy, other.0],
        vec![mark, other.1],
        vec![20_000.0; months],
        0.0,
    );

    assert!(r.twr.abs() < 1e-12, "a flat series has no return: {}", r.twr);
    assert!(r.xirr.abs() < 1e-12, "nor any return on the money: {}", r.xirr);
    assert!(r.vol < 1e-12, "nor any volatility: {}", r.vol);
    assert!(r.mdd.abs() < 1e-12, "nor any drawdown: {}", r.mdd);
    // The ratios divide by a volatility or a drawdown of nothing, and `ratio` answers 0 rather
    // than an infinity when the denominator is under 1e-12. The noise above is well inside
    // that, so these are exactly zero and not merely small.
    assert_eq!(r.sharpe, 0.0, "and no ratio to report without a denominator");
    assert_eq!(r.sortino, 0.0);
    assert_eq!(r.calmar, 0.0);
    // Exactly zero, and the only figure here that can be: `(p - p) * units` is a true zero.
    assert_eq!(r.taxes_paid, 0.0, "nothing was sold");
    assert_eq!(r.post_tax, r.r#final, "and nothing would be owed on the way out");
    // Buying by target into unmoving prices leaves the weights on target to the rupee.
    assert!(r.drift_avg < 1e-12, "a flat series cannot drift: {}", r.drift_avg);
    assert!(r.drift_max < 1e-12, "{}", r.drift_max);
    // What went in is what is there.
    assert!((r.r#final - 20_000.0 * months as f64).abs() < 1e-6, "{}", r.r#final);
}

/// One cash flow, so the money's return and the portfolio's are the same number.
///
/// A lumpsum and nothing after it leaves XIRR solving `L (1 + i)^n = final`, which is the same
/// equation the chained monthly returns answer. They are computed two entirely different ways
/// -- one by Newton's method on a polynomial, the other by multiplying monthly returns -- so
/// agreeing is worth something. Add a second cash flow and they part company, which is the
/// point of reporting both.
///
/// Tolerance 1e-9: Newton's method stops when its step falls below 1e-12, so XIRR is accurate
/// to about that and no further. The equality itself is exact in arithmetic.
#[test]
fn a_single_lumpsum_has_one_return_not_two() {
    for (months, annual) in [(12usize, 0.08f64), (60, 0.145), (240, 0.11), (36, -0.05)] {
        let monthly = (1.0 + annual).powf(1.0 / 12.0) - 1.0;
        let (buy, mark) = steady(months, monthly, 1000.0);
        let mut contribution = vec![0.0; months];
        contribution[0] = 50.0 * 100_000.0;
        let r = one_asset(buy, mark, contribution, 0.0);
        assert!((r.twr - annual).abs() < 1e-12, "{months}m: twr {}", r.twr);
        assert!(
            (r.xirr - r.twr).abs() < 1e-9,
            "{months}m: one cash flow, but xirr {} and twr {}",
            r.xirr,
            r.twr
        );
    }
}

/// Where the return is constant, the money's return equals the portfolio's however it went in.
///
/// This is the case that corrected a wrong expectation while this test was being written.
/// XIRR is below CAGR for a plan into a *rising* market, and the instinct is that monthly
/// money always lags. It does not: when every month earns the same rate, every rupee earns
/// that rate for however long it is in, so the two figures coincide exactly. The gap between
/// them is made by the *shape* of the returns and not by the contributions, which is the next
/// case.
#[test]
fn a_constant_return_pays_every_rupee_the_same() {
    let months = 120;
    let monthly = 1.12_f64.powf(1.0 / 12.0) - 1.0;
    let (buy, mark) = steady(months, monthly, 100.0);
    let r = one_asset(buy, mark, vec![30_000.0; months], 0.0);
    assert!((r.twr - 0.12).abs() < 1e-12, "{}", r.twr);
    assert!((r.xirr - r.twr).abs() < 1e-9, "xirr {} vs twr {}", r.xirr, r.twr);
}

/// When the rise comes first the rupees earn less than the portfolio; when it comes last they
/// earn more.
///
/// Ten years, half of it rising at 2% a month and half of it flat, in each order. The
/// portfolio's return is identical in the two -- the same months of the same rise, chained,
/// in a different sequence -- while the money's return is not, because a monthly plan holds
/// almost nothing through the first half and almost everything through the second. That the
/// two CAGRs match and the two XIRRs do not is the whole distinction between the figures, and
/// it is the sign of the gap that no fixture can check.
#[test]
fn the_shape_of_the_returns_is_what_parts_xirr_from_cagr() {
    let months = 120;
    let step = 0.02;
    let series = |rise_first: bool| {
        let mut prices = Vec::with_capacity(months + 1);
        let mut p: f64 = 100.0;
        for m in 0..=months {
            prices.push(p);
            let rising = if rise_first { m < months / 2 } else { m >= months / 2 };
            if rising {
                p *= 1.0 + step;
            }
        }
        (prices[..months].to_vec(), prices[1..=months].to_vec())
    };

    let (b, k) = series(true);
    let early = one_asset(b, k, vec![30_000.0; months], 0.0);
    let (b, k) = series(false);
    let late = one_asset(b, k, vec![30_000.0; months], 0.0);

    // Sixty months of 2% over ten years, whichever half they fall in.
    let expected = 1.02_f64.powi(60).powf(12.0 / months as f64) - 1.0;
    assert!((early.twr - expected).abs() < 1e-12, "early: {}", early.twr);
    assert!((late.twr - expected).abs() < 1e-12, "late: {}", late.twr);
    assert!((early.twr - late.twr).abs() < 1e-12, "the portfolio did the same thing either way");

    assert!(early.xirr < early.twr, "rise first: xirr {} vs {}", early.xirr, early.twr);
    assert!(late.xirr > late.twr, "rise last: xirr {} vs {}", late.xirr, late.twr);
    // And the money did better when the rise waited for it.
    assert!(late.xirr > early.xirr, "{} vs {}", late.xirr, early.xirr);
}

/// Volatility, against the standard deviation worked out by hand.
///
/// A series that rises by `a` one month and falls by `b` the next has only two distinct
/// returns, so its sample variance is arithmetic: with `n` months split evenly between them
/// the mean is `(a + b) / 2` and every deviation is `(a - b) / 2` in one direction or the
/// other, which makes the sample variance `n / (n - 1)` times its square. Annualised by the
/// square root of twelve.
///
/// This pins three things a fixture would not: the divisor is `n - 1` and not `n`, the
/// annualisation is a square root and not a factor of twelve, and the first month is counted.
#[test]
fn volatility_is_the_standard_deviation_of_the_monthly_returns() {
    let months = 120;
    let up = 0.05;
    let down = -0.03;
    let mut prices = Vec::with_capacity(months + 1);
    let mut p = 500.0;
    for m in 0..=months {
        prices.push(p);
        p *= 1.0 + if m % 2 == 0 { up } else { down };
    }
    let buy = prices[..months].to_vec();
    let mark = prices[1..=months].to_vec();
    let mut contribution = vec![0.0; months];
    contribution[0] = 1_000_000.0;
    let r = one_asset(buy, mark, contribution, 0.0);

    let n = months as f64;
    let half = (up - down) / 2.0;
    let variance = n / (n - 1.0) * half * half;
    let expected = variance.sqrt() * 12.0_f64.sqrt();
    assert!((r.vol - expected).abs() < 1e-12, "vol {} vs {expected}", r.vol);

    // And the CAGR is the compounded pair, annualised: sixty rises and sixty falls.
    let per_pair = (1.0 + up) * (1.0 + down);
    let expected_twr = per_pair.powf(6.0) - 1.0;
    assert!((r.twr - expected_twr).abs() < 1e-12, "twr {} vs {expected_twr}", r.twr);
}

/// A fall of a known depth is a drawdown of exactly that depth.
///
/// Two months of -10% is -19%, not -20%: a drawdown compounds. The arithmetic is
/// `0.9 * 0.9 - 1`, and the figure is the deepest point rather than the sum of the falls.
#[test]
fn a_drawdown_is_the_compounded_fall_and_not_the_sum_of_it() {
    let months = 36;
    let mut prices = Vec::with_capacity(months + 1);
    let mut p: f64 = 100.0;
    for m in 0..=months {
        prices.push(p);
        p *= if m == 12 || m == 13 { 0.9 } else { 1.02 };
    }
    let mut contribution = vec![0.0; months];
    contribution[0] = 100_000.0;
    let r = one_asset(prices[..months].to_vec(), prices[1..=months].to_vec(), contribution, 0.0);
    assert!((r.mdd - (0.9 * 0.9 - 1.0)).abs() < 1e-12, "mdd {}", r.mdd);
    let worst = r.episodes.first().expect("one episode");
    assert_eq!(worst.trough, 13, "the trough is the second of the two falls");
    assert!((worst.depth - (0.9 * 0.9 - 1.0)).abs() < 1e-12);
    // 0.81 climbing back over 1 at 2% a month: ln(1/0.81) / ln(1.02) is 10.6, so eleven
    // months, and month 13 plus eleven is 24.
    assert_eq!(worst.recovered, Some(24));
}
