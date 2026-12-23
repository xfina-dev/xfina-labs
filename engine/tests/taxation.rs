//! What a holding pays when it is sold, by what kind of holding it is.
//!
//! These drive the real simulation rather than the tax table directly, because the table is
//! only half the answer: the other half is the holding period each lot has actually been held
//! for, which only the simulation knows.
//!
//! The shape is the same every time -- a lumpsum into one asset that doubles, held and never
//! traded -- so the only tax is `exit_tax`, what selling the lot of it at the end would cost.
//! That makes the expected figure something arithmetic can state exactly.

use xfina_labs_engine::portfolio::model::Strategy;
use xfina_labs_engine::portfolio::sim::{self, SimInput};
use xfina_labs_engine::portfolio::tax::{self, Treatment};

const LAKH: f64 = 100_000.0;
/// A salary in the top band: a gain taxed "at your slab rate" pays 30% and 4% cess on it.
const SLAB: f64 = 0.30 * 1.04;
/// A salary that leaves a ten lakh gain wholly inside the 30% band: taxable income is already
/// past 24 lakh, and 30 plus 10 is still short of the 50 lakh where surcharge starts. So the
/// gain costs exactly SLAB, which is what lets these tests assert a figure rather than a range.
const TOP_SALARY: f64 = 30.0 * LAKH;

/// Ten lakh in, one asset, doubling by the last month: a gain of exactly ten lakh.
/// `months` decides how long the single lot has been held, which is `months - 1`.
fn gain_of_ten_lakh(months: usize, class: &str) -> f64 {
    let buy = vec![vec![100.0; months]];
    // Flat until the final month, so the gain is the doubling and nothing else.
    let mut mark = vec![100.0; months];
    mark[months - 1] = 200.0;
    let mark = vec![mark];
    let names = vec!["One".to_string()];
    let targets = vec![1.0];
    let mut contribution = vec![0.0; months];
    contribution[0] = 10.0 * LAKH;
    let treatments: Vec<Treatment> = vec![tax::treatment(Some(class))];
    let salary = vec![TOP_SALARY; months];

    let out = sim::simulate(
        &SimInput {
            buy: &buy,
            mark: &mark,
            names: &names,
            ids: &names,
            targets: &targets,
            contribution: &contribution,
            months,
            // April, so the run and the financial year start together.
            start_month_of_year: 4,
            treatments: &treatments,
            salary: &salary,
        },
        &Strategy::Hold,
    );
    assert_eq!(out.taxes_paid, 0.0, "buy and hold never sells, so nothing is realised");
    out.exit_tax
}

/// Indian equity past a year: 12.5%, and the first 1.25 lakh of the year's gain is exempt.
#[test]
fn indian_equity_long_pays_over_the_exemption() {
    let tax = gain_of_ten_lakh(18, "equity-in");
    assert!((tax - 0.125 * (10.0 * LAKH - 1.25 * LAKH)).abs() < 1.0, "{tax}");
}

/// Inside a year it is short-term, at 20% -- a rate of its own, not the slab.
#[test]
fn indian_equity_short_pays_twenty_percent() {
    let tax = gain_of_ten_lakh(6, "equity-in");
    assert!((tax - 0.20 * 10.0 * LAKH).abs() < 1.0, "{tax}");
}

/// A holding abroad needs two years, not one. At eighteen months it is still short-term,
/// and a short-term gain there is ordinary income: the slab rate, cess included.
#[test]
fn a_other_holding_is_short_term_at_eighteen_months() {
    let tax = gain_of_ten_lakh(18, "other");
    assert!((tax - SLAB * 10.0 * LAKH).abs() < 1.0, "{tax}");
}

/// Past two years it turns long-term, at 12.5% -- and with no exemption, which is what
/// separates it from the Indian equity case above.
#[test]
fn a_other_holding_is_long_term_past_two_years() {
    let tax = gain_of_ten_lakh(30, "other");
    assert!((tax - 0.125 * 10.0 * LAKH).abs() < 1.0, "{tax}");
}

/// Debt bought under the current rules is never long-term, however long it is held. Ten
/// years makes no difference: the whole gain is ordinary income.
#[test]
fn debt_never_becomes_long_term() {
    let ten_years = gain_of_ten_lakh(121, "debt");
    let one_year = gain_of_ten_lakh(13, "debt");
    assert!((ten_years - SLAB * 10.0 * LAKH).abs() < 1.0, "{ten_years}");
    assert!((one_year - SLAB * 10.0 * LAKH).abs() < 1.0, "{one_year}");
}

/// A listed gold ETF turns long-term after twelve months; a gold fund of funds is not listed,
/// so it is Other and takes twenty-four. At eighteen months the same gain on the same metal is
/// taxed two different ways, which is the clearest demonstration that the wrapper decides it.
#[test]
fn the_gold_wrapper_decides_the_holding_period() {
    let etf = gain_of_ten_lakh(18, "gold-listed");
    let fund = gain_of_ten_lakh(18, "other");
    assert!((etf - 0.125 * 10.0 * LAKH).abs() < 1.0, "the ETF is long by now: {etf}");
    assert!((fund - SLAB * 10.0 * LAKH).abs() < 1.0, "the fund is not: {fund}");
    // The wrapper is worth the difference between the two rates on the whole gain: 31.2%
    // against 12.5%, so 1,87,000 on a gain of ten lakh.
    assert!((fund - etf - (SLAB - 0.125) * 10.0 * LAKH).abs() < 2.0, "{}", fund - etf);
}

/// Neither gold nor debt gets the 1.25 lakh exemption: it belongs to section 112A, which is
/// equity. A gold ETF held past a year pays on the whole gain.
#[test]
fn only_equity_gets_the_exemption() {
    let gold = gain_of_ten_lakh(18, "gold-listed");
    let equity = gain_of_ten_lakh(18, "equity-in");
    assert!((gold - equity - 0.125 * 1.25 * LAKH).abs() < 1.0, "{gold} vs {equity}");
}

/// A run saved before holdings carried a class sends none, and is taxed as Indian equity, so
/// its figures move as little as they can.
#[test]
fn a_holding_with_no_class_is_taxed_as_indian_equity() {
    let months = 18;
    let buy = vec![vec![100.0; months]];
    let mut mark = vec![100.0; months];
    mark[months - 1] = 200.0;
    let mark = vec![mark];
    let names = vec!["One".to_string()];
    let targets = vec![1.0];
    let mut contribution = vec![0.0; months];
    contribution[0] = 10.0 * LAKH;
    let salary = vec![TOP_SALARY; months];
    let none: Vec<Treatment> = vec![tax::treatment(None)];
    let out = sim::simulate(
        &SimInput {
            buy: &buy,
            mark: &mark,
            names: &names,
            ids: &names,
            targets: &targets,
            contribution: &contribution,
            months,
            start_month_of_year: 4,
            treatments: &none,
            salary: &salary,
        },
        &Strategy::Hold,
    );
    assert!((out.exit_tax - gain_of_ten_lakh(18, "equity-in")).abs() < 1.0);
}

/// The slab rate is the plan's, not a constant: the same debt gain costs less in a year the
/// salary was small. This is the coupling the current rules introduce -- what a rebalancing
/// sale costs depends on what was earned that year.
#[test]
fn a_slab_rate_gain_follows_the_salary() {
    let months = 18;
    let run = |salary_year: f64| {
        let buy = vec![vec![100.0; months]];
        let mut mark = vec![100.0; months];
        mark[months - 1] = 200.0;
        let mark = vec![mark];
        let names = vec!["One".to_string()];
        let targets = vec![1.0];
        let mut contribution = vec![0.0; months];
        contribution[0] = 10.0 * LAKH;
        let treatments: Vec<Treatment> = vec![tax::treatment(Some("debt"))];
        let salary = vec![salary_year; months];
        sim::simulate(
            &SimInput {
                buy: &buy,
                mark: &mark,
                names: &names,
                ids: &names,
                targets: &targets,
                contribution: &contribution,
                months,
                start_month_of_year: 4,
                treatments: &treatments,
                salary: &salary,
            },
            &Strategy::Hold,
        )
        .exit_tax
    };
    // No salary at all: the gain is the whole income, and ten lakh less the standard deduction
    // sits under the rebate limit, so it pays nothing.
    assert_eq!(run(0.0), 0.0);
    // A salary already in the top band: the gain stays there, so it pays 31.2% exactly.
    assert!((run(TOP_SALARY) - SLAB * 10.0 * LAKH).abs() < 1.0, "{}", run(TOP_SALARY));
    // A salary at the rebate limit: the gain climbs through the bands rather than being charged
    // at any single rate, so it costs strictly between the two above. The old reading could not
    // express this at all, because it multiplied the gain by one rate.
    let climbing = run(12.0 * LAKH);
    assert!(
        climbing > 0.0 && climbing < SLAB * 10.0 * LAKH,
        "a gain climbing the bands cost {climbing}"
    );
    // Bigger gains cost more in total but the first rupees of each cost the same: the charge is
    // what the gain adds to the year's tax, so it is monotone in the gain.
    assert!(run(TOP_SALARY) > run(12.0 * LAKH));
}

/// The gain is ordinary income, so what it costs is what it adds to the year's tax -- not the
/// gain times the marginal rate at the salary.
///
/// Those differ whenever the gain is large enough to move the taxpayer up the table, and they
/// differ catastrophically where the salary sits inside a surcharge relief band: there an extra
/// rupee really does cost about a rupee, because relief is clawing the surcharge back, and the
/// old reading applied that rate to the whole gain. A plan whose salary reached 1,00,91,250 in
/// its last year paid 100.00% of a 2.7 crore debt gain, against 12.47% for the same plan in
/// Indian equity. Nothing may cost more than 45% of itself: 39% is the top of the table, and
/// the slack is for the relief bands themselves.
#[test]
fn a_large_slab_gain_is_not_charged_at_the_rate_at_the_salary() {
    // Just inside the relief band above one crore, where the marginal rate at a point is 104%.
    const IN_A_RELIEF_BAND: f64 = 1_00_91_250.0;

    // A small gain landing inside the band really does cost about all of itself, and that is
    // the tax code rather than a defect: relief claws the surcharge back and cess lands on the
    // result. So the bound cannot be a share of the gain. What it can be is 39% of the gain
    // plus the band's own width, because a relief band is a fixed few lakh wide however much
    // is sold into it -- which is precisely the part the old reading got wrong.
    for gain_lakh in [1.0, 10.0, 100.0, 270.0] {
        let gain = gain_lakh * LAKH;
        let charged = slab_gain_at(gain, IN_A_RELIEF_BAND);
        assert!(
            charged <= gain * 0.39 + 10.0 * LAKH,
            "a gain of {gain_lakh} lakh cost {charged}, {:.1}% of itself",
            100.0 * charged / gain
        );
    }

    // The regression itself: 2.7 crore of debt gain used to cost all 2.7 crore of it. Once the
    // band is behind it the charge settles to the top of the table, so a gain this size must
    // come in under 45% however the salary happens to fall.
    let big = 270.0 * LAKH;
    let charged = slab_gain_at(big, IN_A_RELIEF_BAND);
    assert!(
        charged < big * 0.45,
        "2.7 crore of gain cost {charged}, {:.2}% of itself",
        100.0 * charged / big
    );
    // It is still dearer than the same gain on a modest salary, which is the whole point of
    // charging it as income.
    assert!(
        slab_gain_at(100.0 * LAKH, IN_A_RELIEF_BAND) > slab_gain_at(100.0 * LAKH, 12.0 * LAKH)
    );
}

/// The exit tax on a single debt holding whose gain is `gain`, in a year earning `salary_year`.
fn slab_gain_at(gain: f64, salary_year: f64) -> f64 {
    let months = 18;
    let cost = 10.0 * LAKH;
    let buy = vec![vec![100.0; months]];
    let mut mark = vec![100.0; months];
    // The final month carries the whole gain, so the cost basis is exactly `cost`.
    mark[months - 1] = 100.0 * (cost + gain) / cost;
    let mark = vec![mark];
    let names = vec!["One".to_string()];
    let mut contribution = vec![0.0; months];
    contribution[0] = cost;
    sim::simulate(
        &SimInput {
            buy: &buy,
            mark: &mark,
            names: &names,
            ids: &names,
            targets: &[1.0],
            contribution: &contribution,
            months,
            start_month_of_year: 4,
            treatments: &[tax::treatment(Some("debt"))],
            salary: &vec![salary_year; months],
        },
        &Strategy::Hold,
    )
    .exit_tax
}

/// An Irish gold ETP is an ETC: a debt security, not a fund, however much metal stands behind
/// it. So it never turns long-term, and ten years of holding changes nothing -- the opposite
/// end of the table from the ETF above, on the same asset.
#[test]
fn irish_gold_is_taxed_as_debt() {
    let ten_years = gain_of_ten_lakh(121, "debt");
    assert!((ten_years - SLAB * 10.0 * LAKH).abs() < 1.0, "{ten_years}");
    // Ten years in, the ETF's gain is long-term at 12.5% and the ETP's is still ordinary
    // income: the same metal, 1,87,000 apart on a gain of ten lakh.
    let etf = gain_of_ten_lakh(121, "gold-listed");
    assert!((ten_years - etf - (SLAB - 0.125) * 10.0 * LAKH).abs() < 2.0, "{}", ten_years - etf);
}

/// Every instrument in the catalogue, against the rules. This walked the tree from the page's
/// own test while the page had its own copy of the rules; the rules are the engine's alone
/// now, so the walk is here. It is the check that the rules cover what is actually in the
/// catalogue rather than what they were written against: a dataset added later that falls
/// outside them fails this rather than landing in Indian equity by default.
#[test]
fn every_catalogue_instrument_falls_into_a_known_class() {
    use std::collections::BTreeMap;
    use xfina_labs_engine::portfolio::tax::{class_labels, class_of};

    let text = std::fs::read_to_string("../src/portfolio-engine/tree.json")
        .expect("the generated catalogue");
    let tree: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
    let labels = class_labels();

    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut total = 0;
    for node in tree["nodes"].as_array().expect("nodes") {
        let str_of = |k: &str| node[k].as_str().unwrap_or("").to_string();
        let listing = node["listing"].as_str().map(String::from);
        let class = class_of(
            &str_of("class"),
            &str_of("region"),
            &str_of("vehicle"),
            listing.as_deref(),
        );
        assert!(
            labels.iter().any(|(k, _)| *k == class),
            "{}/{}/{} fell outside the rules",
            str_of("region"),
            str_of("class"),
            str_of("vehicle"),
        );
        let held = node["instruments"].as_array().map_or(0, |i| i.len());
        *counts.entry(class).or_default() += held;
        total += held;
    }

    assert_eq!(total, 121, "the catalogue changed size: check the split still reads right");
    assert_eq!(counts["equity-in"], 40);
    assert_eq!(counts["other"], 55);
    assert_eq!(counts["debt"], 22);
    assert_eq!(counts["gold-listed"], 4);
}
