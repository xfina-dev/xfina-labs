//! Indian tax, as it stands in the current year, applied to every year a run covers.
//!
//! A backtest spends decades of history, and the tax law changed many times across it. This
//! deliberately does **not** reconstruct each year's own rules: it answers "what would this
//! plan have produced under the rules I face today", which is the question somebody choosing
//! an allocation now is actually asking. So every figure below is one year's law, held still.
//!
//! The year is named once, here, and nowhere else:
//!
//!   Financial year 2026-27 (assessment year 2027-28), the new regime, which is the default
//!   regime. Budget 2026 left the slabs, the standard deduction, the rebate, the surcharge and
//!   the cess as Budget 2025 set them, so these are those figures carried forward.
//!
//! Two consequences worth knowing before reading the numbers:
//!
//!   - Capital gains and salary are no longer independent. Short-term gains on debt and on
//!     foreign holdings are taxed at the slab rate, so what a rebalancing sale costs depends
//!     on what the plan says the salary was that year. That is how the law works, and it is
//!     why `rate_for` needs the plan.
//!   - The old regime is not modelled. It needs deductions -- 80C, HRA, the rest -- that the
//!     plan does not ask for, and inventing them would be a worse answer than not offering it.

/// Money, in rupees. Everything here is nominal: the deflator is applied later, by `metrics`.
type Rupees = f64;

const LAKH: Rupees = 100_000.0;
const CRORE: Rupees = 10_000_000.0;

// --- Income tax on salary ---------------------------------------------------------------

/// Deducted from salary before the slabs are applied (new regime, salaried).
const STANDARD_DEDUCTION: Rupees = 75_000.0;

/// `(upper bound of the band, the rate on income inside it)`, the last band open-ended.
const SLABS: [(Rupees, f64); 7] = [
    (4.0 * LAKH, 0.00),
    (8.0 * LAKH, 0.05),
    (12.0 * LAKH, 0.10),
    (16.0 * LAKH, 0.15),
    (20.0 * LAKH, 0.20),
    (24.0 * LAKH, 0.25),
    (f64::INFINITY, 0.30),
];

/// Section 87A: taxable income at or under this pays nothing, by a rebate of at most
/// `REBATE_CAP`. Just above it, marginal relief holds the tax down to the income over the
/// threshold -- without that, a rupee more than 12 lakh would cost tens of thousands.
const REBATE_LIMIT: Rupees = 12.0 * LAKH;
const REBATE_CAP: Rupees = 60_000.0;

/// Health and education cess, on tax plus surcharge.
const CESS: f64 = 0.04;

/// `(income above which it applies, the rate)`, highest first. The new regime's surcharge
/// stops at 25%; the 37% band of the old regime does not exist here.
const SURCHARGE: [(Rupees, f64); 3] = [
    (2.0 * CRORE, 0.25),
    (1.0 * CRORE, 0.15),
    (50.0 * LAKH, 0.10),
];

/// Tax on the slabs alone, before rebate, surcharge and cess.
fn slab_tax(taxable: Rupees) -> Rupees {
    let mut tax = 0.0;
    let mut floor = 0.0;
    for (ceiling, rate) in SLABS {
        if taxable <= floor {
            break;
        }
        tax += (taxable.min(ceiling) - floor) * rate;
        floor = ceiling;
    }
    tax
}

fn surcharge_on(tax: Rupees, taxable: Rupees) -> Rupees {
    for (over, rate) in SURCHARGE {
        if taxable > over {
            return tax * rate;
        }
    }
    0.0
}

/// Tax and surcharge on a taxable income, before cess: the slabs, the section 87A rebate, the
/// surcharge, and the marginal relief that stops each of those thresholds being a cliff.
///
/// There are two reliefs here and they are different reliefs. At the rebate limit the Act
/// holds the tax down to the income above 12 lakh, so a rupee more than the limit costs a
/// rupee and not the whole 60,000 rebate. At each surcharge threshold it does the same thing
/// one step up: tax plus surcharge may not exceed what was payable at the threshold itself
/// plus every rupee earned above it.
///
/// The surcharge relief is not a rounding matter. Without it, a hundred rupees over the
/// fifty-lakh line costs 1,12,354 in tax, because a 10% surcharge lands on the whole of a
/// 10.8 lakh bill at once; over the two-crore line the step is 5,80,359. Those cliffs are not
/// in the Act, and a backtest that climbed through one would show a salary rise making the
/// investor poorer.
fn tax_before_cess(taxable: Rupees) -> Rupees {
    let base = slab_tax(taxable);
    // The rebate, then the relief that stops the cliff just past the limit.
    let after_rebate = if taxable <= REBATE_LIMIT {
        (base - REBATE_CAP).max(0.0)
    } else {
        base.min(taxable - REBATE_LIMIT)
    };
    let charged = after_rebate + surcharge_on(after_rebate, taxable);
    // The highest threshold this income is over, which is the only one that can bite: the
    // list is highest first, so the first match is it.
    match SURCHARGE.iter().find(|(over, _)| taxable > *over) {
        Some((over, _)) => {
            // What was payable at the threshold exactly. The rebate cannot reach this far --
            // every threshold is well above 12 lakh -- so the slabs and the surcharge band
            // below this one are the whole of it. At 50 lakh that is no surcharge at all; at
            // one crore it is the 10% band, because the 15% one needs *more* than a crore.
            let at_threshold = slab_tax(*over) + surcharge_on(slab_tax(*over), *over);
            charged.min(at_threshold + (taxable - over))
        }
        None => charged,
    }
}

/// What a salary pays in income tax for one year.
pub fn income_tax(salary_year: Rupees) -> Rupees {
    let taxable = (salary_year - STANDARD_DEDUCTION).max(0.0);
    tax_before_cess(taxable) * (1.0 + CESS)
}

/// The rate one more rupee of ordinary income would be taxed at, cess included.
///
/// This is what "taxed at your slab rate" means for a short-term gain on debt or on a foreign
/// holding. It is read off the slab the salary already reaches, so a year where the plan says
/// the salary was 9 lakh taxes such a gain at 10% and not at 30%.
///
/// Measured, not looked up: the slab is one thing, but inside a relief band an extra rupee is
/// taxed in full and inside the rebate band it is free, and only a difference shows that.
///
/// The step is a hundred rupees because the thing being measured is a step function, not
/// because `f64` cannot manage a rupee: measured against this very function, a one-rupee step
/// is good to 5e-10 at a one-crore salary and only loses its last useful digit past a hundred
/// crore. What a hundred buys is distance from the band edges, where a one-rupee difference
/// would read whichever side of an edge it happened to land on.
///
/// The answer is clamped to [0, 1]. Inside a relief band the true figure is 1.04 -- a rupee of
/// tax and the cess on it -- and this is used as the rate on a short-term gain, which is not a
/// thing to charge more than its whole self for.
pub fn marginal_rate(salary_year: Rupees) -> f64 {
    const STEP: Rupees = 100.0;
    ((income_tax(salary_year + STEP) - income_tax(salary_year)) / STEP).clamp(0.0, 1.0)
}

// --- Capital gains ----------------------------------------------------------------------

/// Long-term gain exempt each financial year under section 112A, across every holding taxed
/// under it. It belongs to the taxpayer's year, not to any one holding, which is why the
/// ledger in `sim.rs` resets to this figure and not to whichever asset happened to sell first.
pub const SECTION_112A_EXEMPTION: Rupees = 1.25 * LAKH;

/// How one kind of holding is taxed when it is sold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Treatment {
    /// Months a lot must be held to be long-term. `None` means it never is: the specified
    /// mutual funds -- debt bought on or after 1 April 2023 -- have no long-term rate at all.
    pub long_after: Option<usize>,
    /// The long-term rate, a percentage of the gain. No indexation: Budget 2024 removed it
    /// and set one rate across assets.
    pub ltcg_pct: f64,
    /// The short-term rate. `None` means the slab rate, which depends on the year's salary.
    pub stcg_pct: Option<f64>,
    /// Long-term gain exempt each financial year, across everything taxed under section 112A.
    pub annual_exemption: Rupees,
    /// For the Assumptions panel.
    pub label: &'static str,
}

/// Equity-oriented and listed on an Indian exchange: an index, an index ETF, or an index fund
/// holding Indian equity. Long after a year, 12.5% over the first 1.25 lakh of gains in the
/// year, 20% short. Section 112A and 111A.
const EQUITY_IN: Treatment = Treatment {
    long_after: Some(12),
    ltcg_pct: 12.5,
    stcg_pct: Some(20.0),
    annual_exemption: SECTION_112A_EXEMPTION,
    label: "Indian equity: long after 12 months at 12.5% over ₹1.25 lakh a year, else 20%",
};

/// Everything that is neither Indian equity nor debt: anything held abroad, whatever it holds
/// -- gold included -- and an Indian gold fund of funds. Not equity-oriented and not listed here, so two years,
/// and a short-term gain is ordinary income.
///
/// This is what keeps a US treasury ETF out of the debt bucket and an Indian feeder fund
/// investing in the Nasdaq out of the equity one: neither is an equity-oriented Indian fund.
const OTHER: Treatment = Treatment {
    long_after: Some(24),
    ltcg_pct: 12.5,
    stcg_pct: None,
    annual_exemption: 0.0,
    label: "Everything else: long after 24 months at 12.5%, else at your slab rate",
};

/// Debt: Indian debt whatever the wrapper -- gilt fund, liquid fund, G-Sec ETF or the index
/// itself -- and Irish gold, which is an ETC and therefore a debt security rather than a fund,
/// however much metal sits behind it. Never long-term, so every gain is ordinary income. The
/// harshest line in the table and the one most often forgotten. Debt held abroad is `OTHER`:
/// being abroad is read before what it holds.
const DEBT: Treatment = Treatment {
    long_after: None,
    ltcg_pct: 0.0,
    stcg_pct: None,
    annual_exemption: 0.0,
    label: "Debt, Irish gold ETCs included: never long-term, every gain at your slab rate",
};

/// An Indian gold ETF, and the MCX spot price index that stands in for one. Listed here, so
/// twelve months -- but not equity, so neither the exemption nor equity's 20%: a short-term
/// gain is ordinary income.
///
/// Gold held abroad is not this. It is `OTHER`, at twenty-four months, because being abroad is
/// read before being listed: a US gold trust is a foreign security first and gold second. And
/// the Irish notes are `DEBT`. Three answers for one metal, and the wrapper decides which.
const GOLD_LISTED: Treatment = Treatment {
    long_after: Some(12),
    ltcg_pct: 12.5,
    stcg_pct: None,
    annual_exemption: 0.0,
    label: "Indian gold ETF: long after 12 months at 12.5%, else at your slab rate",
};

/// The treatment for a tax class, as `src/portfolio-engine/tax.js` names it: `equity-in`,
/// `other`, `debt` or `gold-listed`. Four classes for three rates -- gold is listed like
/// equity but taxed like everything else, so its period and its rate come from different rows.
///
/// An unknown class, which is what a run saved before this existed sends, is treated as
/// Indian equity: it is the commonest holding and the mildest rate, so an old run's figures
/// move as little as they can.
/// Which class a holding is in, from what the catalogue knows about it: its class
/// (`equity`, `debt`, `gold`), its region, the vehicle (`index`, `etf`, `mf`) and where the
/// instrument is listed.
///
/// Read in this order, and the order is the whole of it:
///
///   An Irish gold ETP first, because it is the one place a listing overrides everything
///   else. It is an ETC: a debt security, not a fund, however much metal stands behind it.
///   So `DEBT`, and it never turns long-term at all.
///   Then region. Anything held abroad is `OTHER`, whatever it holds -- a US treasury ETF, a
///   US gold trust, an Indian feeder fund investing in the Nasdaq. None of them is an
///   equity-oriented Indian fund, and being abroad is what the law reads first.
///   Then, at home, a listed gold ETF: twelve months, because it is listed, but not equity,
///   so neither the exemption nor equity's 20%. The MCX spot index stands in for one and
///   follows it. An Indian gold fund of funds is not listed, so it stays `OTHER`.
///   Then Indian debt, and what is left is Indian equity.
///
/// So gold is three answers for one metal, and where it is held decides which: twelve months
/// here, twenty-four abroad, and never for the Irish notes.
///
/// This lived in the page's own copy, which meant the rules and the table they feed could
/// disagree. They are one thing now and the page calls this.
pub fn class_of(cls: &str, region: &str, vehicle: &str, listing: Option<&str>) -> &'static str {
    if cls == "gold" && listing == Some("irish") {
        return "debt";
    }
    if !region.is_empty() && region != "india" {
        return "other";
    }
    if cls == "gold" {
        // The catalogue's own word is `mf`; the Series screen's badge for the same thing is `MF`.
        return if vehicle.eq_ignore_ascii_case("mf") { "other" } else { "gold-listed" };
    }
    if cls == "debt" {
        return "debt";
    }
    "equity-in"
}

/// Every class and what it means, for the page's assumptions panel.
pub fn class_labels() -> Vec<(&'static str, &'static str)> {
    ["equity-in", "gold-listed", "other", "debt"]
        .into_iter()
        .map(|c| (c, treatment(Some(c)).label))
        .collect()
}

pub fn treatment(class: Option<&str>) -> Treatment {
    match class.unwrap_or("equity-in") {
        "other" => OTHER,
        "debt" => DEBT,
        "gold-listed" => GOLD_LISTED,
        _ => EQUITY_IN,
    }
}

/// Every treatment in play, for the Assumptions panel: the labels, in table order, without
/// repeating one.
pub fn labels(classes: &[Option<String>]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for c in classes {
        let label = treatment(c.as_deref()).label;
        if !out.contains(&label) {
            out.push(label);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every salary in `tests/data/income-tax.json`, against the figure derived by hand for
    /// it there.
    ///
    /// That file is **not** generated from this function. Each row carries the working that
    /// produced it -- the deduction, each slab, the rebate or the relief, the surcharge and
    /// the cess -- so a reader can check a figure with a pencil. It used to be written by
    /// running this code, which proved only that the code agreed with itself; what it proves
    /// now is that the code agrees with the Act.
    ///
    /// The page has its own copy of the same arithmetic, in `src/portfolio-engine/tax.js`,
    /// because the Plan Investments step shows what goes in each month before any run happens.
    /// `tests/tax.test.mjs` reads the same file, so the two implementations are pinned to one
    /// hand-checked table rather than to each other.
    #[test]
    fn income_tax_matches_the_figures_derived_by_hand() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/data/income-tax.json");
        let held: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(path).expect("tests/data/income-tax.json"),
        )
        .expect("valid JSON");
        let rows = held["rows"].as_array().expect("rows");
        assert!(rows.len() >= 25, "the table should still cover every edge: {}", rows.len());
        for row in rows {
            let salary = row["salary"].as_f64().expect("salary");
            let expected = row["tax"].as_f64().expect("tax");
            let working = row["working"].as_str().unwrap_or("");
            let got = income_tax(salary);
            // A hundredth of a rupee. The figures are exact decimals in the hand working and
            // the arithmetic here is a handful of f64 multiplications on them, so anything
            // looser would be hiding something rather than allowing for it.
            assert!(
                (got - expected).abs() < 0.01,
                "a salary of {salary} should pay {expected} and paid {got}\n  {working}"
            );
        }
    }

    /// Rising salary, rising tax, and never more tax than salary.
    ///
    /// Both reliefs exist to keep this true. Swept in hundred-rupee steps through every
    /// threshold: the rebate limit and all three surcharge lines. Before surcharge relief was
    /// modelled this failed at 50,75,100, where a hundred rupees more salary cost 1,12,354.
    #[test]
    fn tax_never_falls_behind_a_rising_salary_and_never_overtakes_it() {
        let mut last = 0.0;
        let mut salary = 0.0;
        while salary <= 2.6 * CRORE {
            let tax = income_tax(salary);
            assert!(tax >= last - 1e-6, "tax fell at a salary of {salary}: {last} then {tax}");
            // A rupee more never costs more than a rupee and the cess on it, which is what
            // the two reliefs guarantee between them. Cess rides on the relieved figure, so
            // the ceiling is 1.04 a rupee and not 1.
            let ceiling = 100.0 * (1.0 + CESS);
            assert!(tax - last <= ceiling + 1e-6, "a 100-rupee rise cost {} at {salary}", tax - last);
            assert!(tax < salary || salary == 0.0, "tax overtook the salary at {salary}");
            last = tax;
            salary += 100.0;
        }
    }

    /// The top marginal rate, which is what the relief bands have to come back down to.
    ///
    /// Above every threshold an extra rupee pays 30%, the surcharge on it, and cess on both.
    #[test]
    fn the_top_rate_is_the_slab_the_surcharge_and_the_cess() {
        for (salary, surcharge) in [(45.0 * LAKH, 0.0), (60.0 * LAKH, 0.10), (1.5 * CRORE, 0.15), (3.0 * CRORE, 0.25)] {
            let expected = 0.30 * (1.0 + surcharge) * (1.0 + CESS);
            let got = marginal_rate(salary);
            assert!((got - expected).abs() < 1e-9, "at {salary}: {got} vs {expected}");
        }
    }

    /// Inside a relief band every extra rupee is taken, and that is the Act, not a bug: the
    /// relief is holding the bill flat at what the threshold charged, so the taxpayer keeps
    /// nothing of the rise until the surcharge has been earned out.
    ///
    /// The rate there is really 1.04 -- a rupee of tax and the cess on it -- and `marginal_rate`
    /// clamps it to 1. That clamp is deliberate: the figure is used as the rate on a
    /// short-term gain, and a rate above 100% is not a thing to charge one. It costs at most
    /// 4% of a gain realised in a year the salary sat inside a relief band, which is the
    /// narrowest case in the table.
    #[test]
    fn a_relief_band_taxes_the_next_rupee_in_full() {
        // Just past the 50 lakh line, and just past the rebate limit.
        assert_eq!(marginal_rate(50.0 * LAKH + 76_000.0), 1.0);
        assert_eq!(marginal_rate(12.80 * LAKH), 1.0);
        // Unclamped it is the cess over again: 104 of tax for 100 of salary.
        let step = income_tax(12.80 * LAKH + 100.0) - income_tax(12.80 * LAKH);
        assert!((step - 104.0).abs() < 1e-6, "{step}");
    }

    /// The published worked example: 12.75 lakh of salary pays nothing, because the standard
    /// deduction brings it to the rebate limit exactly.
    #[test]
    fn twelve_seventy_five_pays_nothing() {
        assert_eq!(income_tax(12.75 * LAKH), 0.0);
        // And a thousand more pays on the thousand, not on the slabs: taxable 12,01,000, so
        // relief holds the tax to the 1,000 over the limit, and cess makes it 1,040.
        assert!((income_tax(12.76 * LAKH) - 1_040.0).abs() < 1e-6, "{}", income_tax(12.76 * LAKH));
    }

    /// And a rupee over the limit does not cost the whole rebate: marginal relief holds the
    /// tax to the income above the threshold, so the cliff Budget 2025 was asked about is
    /// not there.
    #[test]
    fn there_is_no_cliff_at_the_rebate_limit() {
        // Taxable 12,15,000: slab tax 60,000 + 15,000 at 15% = 62,250, which relief holds
        // down to the 15,000 over the limit. 15,000 x 1.04 = 15,600, to the rupee.
        let just_over = income_tax(12.90 * LAKH);
        assert!((just_over - 15_600.0).abs() < 1e-6, "{just_over}");
        // Without relief it would have been 62,250 x 1.04 = 64,740 -- the cliff, four times
        // over, for 15,000 of extra salary.
        assert!((slab_tax(12.15 * LAKH) - 62_250.0).abs() < 1e-6);
    }

    #[test]
    fn the_slabs_add_up() {
        // 20 lakh taxable: 4L free, 4L at 5%, 4L at 10%, 4L at 15%, 4L at 20% = 2,00,000.
        assert_eq!(slab_tax(20.0 * LAKH), 200_000.0);
    }

    #[test]
    fn a_salary_of_thirty_lakh_pays_what_the_slabs_say() {
        // Taxable 29.25L: 2,00,000 to 20L, 4L at 25% = 1,00,000, 5.25L at 30% = 1,57,500.
        let expected = (200_000.0 + 100_000.0 + 157_500.0) * (1.0 + CESS);
        assert!((income_tax(30.0 * LAKH) - expected).abs() < 1.0);
    }

    #[test]
    fn the_surcharge_starts_at_fifty_lakh() {
        // Taxable 49,25,000, which is under the line: 3,00,000 to 24L, then 25,25,000 at 30%
        // = 7,57,500, total 10,57,500. x 1.04 = 10,99,800.
        let under = income_tax(50.0 * LAKH);
        assert!((under - 1_099_800.0).abs() < 1e-6, "{under}");
        // Taxable 51,25,000, which is over it and inside the relief band: the slab tax is
        // 11,17,500 and a 10% surcharge would make 12,29,250, but relief caps it at what 50L
        // paid plus the 1,25,000 above the line, so 12,05,000. x 1.04 = 12,53,200.
        let over = income_tax(52.0 * LAKH);
        assert!((over - 1_253_200.0).abs() < 1e-6, "{over}");
        // The two lakh of extra salary between them is taxed in two pieces: the 75,000 that
        // takes taxable income up to 50 lakh pays the top slab, and the 1,25,000 above the
        // line is taken in full by relief. 75,000 x 0.30 + 1,25,000 = 1,47,500, and cess on
        // all of it makes 1,53,400.
        let step = 75_000.0 * 0.30 + 1.25 * LAKH;
        assert!((over - under - step * (1.0 + CESS)).abs() < 1e-6, "{}", over - under);
    }

    #[test]
    fn the_marginal_rate_follows_the_slab() {
        // Inside the rebate band an extra rupee is free.
        assert_eq!(marginal_rate(10.0 * LAKH), 0.0);
        // 18 lakh of salary sits in the 20% band, and cess rides on top.
        assert!((marginal_rate(18.0 * LAKH) - 0.20 * 1.04).abs() < 1e-9);
        assert!((marginal_rate(30.0 * LAKH) - 0.30 * 1.04).abs() < 1e-9);
    }

    #[test]
    fn debt_is_never_long_term() {
        assert_eq!(treatment(Some("debt")).long_after, None);
        assert_eq!(treatment(Some("debt")).stcg_pct, None);
    }

    #[test]
    fn an_unknown_class_is_indian_equity() {
        assert_eq!(treatment(None), EQUITY_IN);
        assert_eq!(treatment(Some("something else")), EQUITY_IN);
    }

    #[test]
    fn only_indian_equity_has_the_annual_exemption() {
        assert_eq!(treatment(Some("equity-in")).annual_exemption, 1.25 * LAKH);
        for other in ["other", "debt", "gold-listed"] {
            assert_eq!(treatment(Some(other)).annual_exemption, 0.0, "{other}");
        }
    }
}

#[cfg(test)]
mod class_tests {
    use super::{class_of, class_labels, treatment};

    /// Gold is read before region for what is held here, and after it for what is held
    /// abroad: an Indian gold ETF is twelve months, a US or Swiss one is twenty-four.
    #[test]
    fn gold_is_three_answers_for_one_metal() {
        assert_eq!(class_of("gold", "india", "etf", None), "gold-listed");
        assert_eq!(class_of("gold", "india", "index", None), "gold-listed");
        assert_eq!(class_of("gold", "india", "MF", None), "other");
        assert_eq!(class_of("gold", "us", "etf", None), "other");
        assert_eq!(class_of("gold", "global", "etf", Some("switzerland")), "other");
        assert_eq!(class_of("gold", "global", "etf", Some("irish")), "debt");
    }

    /// Being abroad is read before what is held, which is what keeps a US treasury ETF out of
    /// the debt bucket and an Indian feeder fund investing abroad out of the equity one.
    #[test]
    fn held_abroad_beats_what_it_holds() {
        assert_eq!(class_of("debt", "us", "etf", None), "other");
        assert_eq!(class_of("equity", "us", "mf", None), "other");
        assert_eq!(class_of("equity", "global", "index", None), "other");
        assert_eq!(class_of("debt", "india", "mf", None), "debt");
        assert_eq!(class_of("equity", "india", "etf", None), "equity-in");
    }

    /// Every class the rules can return must be one the table knows, and must have something
    /// to say in the panel. A class with no treatment would silently become Indian equity.
    #[test]
    fn every_class_the_rules_return_is_in_the_table() {
        let labels = class_labels();
        for cls in ["equity", "debt", "gold"] {
            for region in ["india", "us", "global"] {
                for vehicle in ["index", "etf", "mf"] {
                    for listing in [None, Some("irish"), Some("us"), Some("india")] {
                        let c = class_of(cls, region, vehicle, listing);
                        assert!(labels.iter().any(|(k, _)| *k == c), "no label for {c}");
                        assert_eq!(treatment(Some(c)).label, labels.iter().find(|(k, _)| *k == c).unwrap().1);
                    }
                }
            }
        }
    }
}
