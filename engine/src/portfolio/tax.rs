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

/// What a salary pays in income tax for one year.
///
/// Marginal relief is applied at the rebate threshold only. The surcharge thresholds have
/// their own marginal relief in the Act; at the salaries this tool models it moves the answer
/// by a few thousand rupees on a fifty-lakh salary, and modelling it would need the whole
/// surcharge-relief computation, so it is left out and said so here.
pub fn income_tax(salary_year: Rupees) -> Rupees {
    let taxable = (salary_year - STANDARD_DEDUCTION).max(0.0);
    let base = slab_tax(taxable);
    // The rebate, then the relief that stops the cliff just past the limit.
    let after_rebate = if taxable <= REBATE_LIMIT {
        (base - REBATE_CAP).max(0.0)
    } else {
        base.min(taxable - REBATE_LIMIT)
    };
    let with_surcharge = after_rebate + surcharge_on(after_rebate, taxable);
    with_surcharge * (1.0 + CESS)
}

/// The rate one more rupee of ordinary income would be taxed at, cess included.
///
/// This is what "taxed at your slab rate" means for a short-term gain on debt or on a foreign
/// holding. It is read off the slab the salary already reaches, so a year where the plan says
/// the salary was 9 lakh taxes such a gain at 10% and not at 30%.
///
/// Measured, not looked up: the slab is one thing, but inside the rebate band an extra rupee
/// is free and just past it marginal relief taxes it at 100%, and only a difference shows
/// that. A rupee is too small for `f64` against a crore, so a hundred is used and divided out.
pub fn marginal_rate(salary_year: Rupees) -> f64 {
    const STEP: Rupees = 100.0;
    ((income_tax(salary_year + STEP) - income_tax(salary_year)) / STEP).clamp(0.0, 1.0)
}

// --- Capital gains ----------------------------------------------------------------------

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
    annual_exemption: 1.25 * LAKH,
    label: "Indian equity: long after 12 months at 12.5% over ₹1.25 lakh a year, else 20%",
};

/// Anything held abroad, which is what every US and Global row in the catalogue is: a foreign
/// security, whatever it holds. A US treasury ETF is not Indian debt and a US gold trust is
/// not an Indian gold ETF -- being abroad is what decides it, so region is read before class.
/// Long only after two years, and a short-term gain is ordinary income.
///
/// One of the two readings worth questioning. An Indian fund-of-funds investing in the same
/// index is taxed this way too since Budget 2024, so the answer agrees either way; holding
/// through a foreign broker under the LRS does not change it.
const FOREIGN: Treatment = Treatment {
    long_after: Some(24),
    ltcg_pct: 12.5,
    stcg_pct: None,
    annual_exemption: 0.0,
    label: "Held abroad: long after 24 months at 12.5%, else at your slab rate",
};

/// Indian debt, whatever the wrapper -- gilt fund, liquid fund, G-Sec ETF or the index itself.
/// Units bought on or after 1 April 2023 are never long-term, so every gain is ordinary
/// income. The harshest line in the table and the one most often forgotten. Debt held abroad
/// is `FOREIGN`, not this.
const DEBT: Treatment = Treatment {
    long_after: None,
    ltcg_pct: 0.0,
    stcg_pct: None,
    annual_exemption: 0.0,
    label: "Debt: never long-term, every gain at your slab rate",
};

/// A gold ETF, listed, and the spot price index that stands in for one.
///
/// The second reading worth questioning: sources disagree on whether a listed gold ETF turns
/// long-term after 12 months or 24. Twelve is used, on the reading that Budget 2024 set one
/// period for every listed security. If you want the cautious answer, change this to 24 and
/// the whole tool follows -- that is the reason the table is one place.
const GOLD_LISTED: Treatment = Treatment {
    long_after: Some(12),
    ltcg_pct: 12.5,
    stcg_pct: None,
    annual_exemption: 0.0,
    label: "Gold ETF: long after 12 months at 12.5%, else at your slab rate",
};

/// A gold savings fund: a fund of funds, not listed, so two years.
const GOLD_FUND: Treatment = Treatment {
    long_after: Some(24),
    ltcg_pct: 12.5,
    stcg_pct: None,
    annual_exemption: 0.0,
    label: "Gold fund: long after 24 months at 12.5%, else at your slab rate",
};

/// The treatment for a tax class, as `src/portfolio-engine/tax.js` names it: `equity-in`,
/// `foreign`, `debt`, `gold-listed` or `gold-fund`.
///
/// An unknown class, which is what a run saved before this existed sends, is treated as
/// Indian equity: it is the commonest holding and the mildest rate, so an old run's figures
/// move as little as they can.
pub fn treatment(class: Option<&str>) -> Treatment {
    match class.unwrap_or("equity-in") {
        "foreign" => FOREIGN,
        "debt" => DEBT,
        "gold-listed" => GOLD_LISTED,
        "gold-fund" => GOLD_FUND,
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

    /// The page has its own copy of this arithmetic, in `src/portfolio-engine/tax.js`, because
    /// the Plan Investments step shows what goes in each month before any run happens. Two
    /// implementations of one law drift unless something holds them together, so this writes
    /// the answers to a file the page's own tests read:
    ///
    ///     UPDATE_EXPECTED=1 cargo test --manifest-path engine/Cargo.toml income_tax
    ///
    /// Change a slab on either side without changing the other and one of the two fails.
    #[test]
    fn income_tax_matches_the_shared_figures() {
        // Chosen to land on every edge that matters: nothing, the rebate limit either side,
        // each slab, and the surcharge thresholds.
        let salaries: Vec<f64> = vec![
            0.0, 3.0 * LAKH, 7.0 * LAKH, 12.0 * LAKH, 12.75 * LAKH, 12.80 * LAKH, 13.0 * LAKH,
            15.0 * LAKH, 18.0 * LAKH, 22.0 * LAKH, 25.0 * LAKH, 30.0 * LAKH, 45.0 * LAKH,
            55.0 * LAKH, 1.2 * CRORE, 2.5 * CRORE,
        ];
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/data/income-tax.json");
        let rows: Vec<serde_json::Value> = salaries
            .iter()
            .map(|s| {
                serde_json::json!({ "salary": s, "tax": (income_tax(*s) * 100.0).round() / 100.0 })
            })
            .collect();
        let mine = serde_json::json!({
            "note": "FY 2026-27, new regime. Generated by engine/src/portfolio/tax.rs; read by \
                     that test and by tests/tax.test.mjs, so the page and the engine cannot \
                     drift apart on what a salary pays. Regenerate with UPDATE_EXPECTED=1.",
            "rows": rows,
        });
        if std::env::var("UPDATE_EXPECTED").is_ok() {
            std::fs::write(path, format!("{}\n", serde_json::to_string_pretty(&mine).unwrap()))
                .expect("writing the shared figures");
            return;
        }
        let held: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(path).expect("tests/data/income-tax.json"),
        )
        .expect("valid JSON");
        assert_eq!(held["rows"], mine["rows"], "the shared figures and this file disagree");
    }

    /// The published worked example: 12.75 lakh of salary pays nothing, because the standard
    /// deduction brings it to the rebate limit exactly.
    #[test]
    fn twelve_seventy_five_pays_nothing() {
        assert_eq!(income_tax(12.75 * LAKH), 0.0);
        assert!(income_tax(12.76 * LAKH) > 0.0);
    }

    /// And a rupee over the limit does not cost the whole rebate: marginal relief holds the
    /// tax to the income above the threshold, so the cliff Budget 2025 was asked about is
    /// not there.
    #[test]
    fn there_is_no_cliff_at_the_rebate_limit() {
        let just_over = income_tax(12.90 * LAKH);
        // 15,000 over the limit, so at most 15,000 of tax, plus cess.
        assert!(just_over <= 15_000.0 * (1.0 + CESS) + 1.0, "{just_over}");
        // Without relief the slab tax alone would be over 60,000.
        assert!(slab_tax(12.15 * LAKH) > 60_000.0);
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
        let under = income_tax(50.0 * LAKH);
        let over = income_tax(50.0 * LAKH + 2.0 * LAKH);
        // Two lakh more salary, but the surcharge makes the step far bigger than 30% of it.
        assert!(over - under > 0.30 * 2.0 * LAKH * (1.0 + CESS));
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
        for other in ["foreign", "debt", "gold-listed", "gold-fund"] {
            assert_eq!(treatment(Some(other)).annual_exemption, 0.0, "{other}");
        }
    }
}
