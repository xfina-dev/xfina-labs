//! Many runs over one history.
//!
//! One backtest answers what a particular mix did. It takes a sweep of them to
//! see how an asset class behaves: what holding more of it costs, where it stops
//! paying, which rebalancing rule it rewards. That is what this is for.
//!
//! The shape follows the API specified for `xfingine::portfolio::compute_scenarios`
//! (xfina-dev/xfingine#14), deliberately and down to the field names, because
//! this is a stand-in. When that lands, this module is deleted rather than
//! rewritten, and the callers keep working.
//!
//! **A scenario cannot vary the market data.** Every run in a sweep sees the same
//! prices over the same period, which is the whole reason the comparison means
//! anything: a difference between two rows is a difference between two decisions
//! and nothing else. That is enforced by the type rather than by a check --
//! [`Scenario`] has no field for files, period or currency, so there is nothing
//! to vary.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::model::{RunRequest, Strategy};

/// What a scenario may change: the mix, the rebalancing rules, the plan. A
/// scenario inherits everything it leaves out from the base.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scenario {
    pub name: String,
    /// Partial: assets left out keep their base weight. Keyed by each asset's
    /// `id` where it has one and its `name` otherwise, which is how the rest of
    /// the engine identifies an asset. Naming one the portfolio does not hold is
    /// an error rather than a silent no-op, because a sweep that quietly ignored
    /// a typo would produce a table of identical rows and look like a finding.
    #[serde(default)]
    pub allocation: Option<HashMap<String, f64>>,
    #[serde(default)]
    pub strategies: Option<Vec<Strategy>>,
    #[serde(default)]
    pub plan: Option<PlanOverride>,
}

/// The salary and savings levers a scenario may move. Every field is optional
/// and absent means "as the base has it".
///
/// There is no `taxRate` here, though the specification lists one: income tax
/// stopped being a flat rate somebody typed and became the current year's slabs
/// applied to each year's salary, so there is no longer a rate to override. The
/// lever that remains is the salary itself.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanOverride {
    pub lumpsum: Option<f64>,
    pub salary_start: Option<f64>,
    pub salary_by: Option<String>,
    pub salary_growth: Option<f64>,
    pub salary_end: Option<f64>,
    pub salary_curve: Option<String>,
    pub rate_start: Option<f64>,
    pub rate_end: Option<f64>,
    pub rate_curve: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioRequest {
    pub base: RunRequest,
    /// Empty runs the base alone, under the name `Base`, so a caller never has
    /// to branch on whether it has scenarios.
    #[serde(default)]
    pub scenarios: Vec<Scenario>,
}

/// One run of one strategy under one scenario: a row of the table that ranks
/// the lot.
///
/// This is a summary, not a whole result. A sweep of three hundred scenarios
/// over fourteen years would otherwise carry a quarter of a million monthly
/// values nobody reads, and what a sweep is read for is the comparison.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonRow {
    pub scenario: String,
    pub strategy: String,
    /// The mix this row actually ran, normalised to percentages, in the order
    /// the base lists its assets. Without it a sweep's rows cannot be read back
    /// to the decision that produced them.
    pub allocation: Vec<f64>,
    pub r#final: f64,
    /// The final value with the tax on selling everything already taken off, so
    /// the exit tax is this subtracted from `final` and needs no column of its own.
    pub post_tax: f64,
    pub invested: f64,
    pub xirr: f64,
    pub twr: f64,
    pub vol: f64,
    pub mdd: f64,
    pub sharpe: f64,
    pub drift_avg: f64,
    pub drift_max: f64,
    pub taxes_paid: f64,
    pub turnover: f64,
    pub trades: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioResult {
    /// The assets, in the order every row's `allocation` is in.
    pub assets: Vec<String>,
    pub comparison: Vec<ComparisonRow>,
}

/// The key an allocation names an asset by: its id where it has one, its name
/// otherwise. Three of the catalogue's assets share a name across regions, so
/// the id is the identity wherever there is one.
fn key_of(asset: &super::model::AssetRequest) -> String {
    asset.id.clone().unwrap_or_else(|| asset.name.clone())
}

/// Runs every scenario over one history and returns one row per run.
pub fn compute_scenarios(
    request: &ScenarioRequest,
    source: &dyn super::SeriesSource,
) -> Result<ScenarioResult, String> {
    let assets: Vec<String> = request.base.assets.iter().map(|a| a.name.clone()).collect();
    let base_only = [Scenario {
        name: "Base".into(),
        allocation: None,
        strategies: None,
        plan: None,
    }];
    let scenarios = if request.scenarios.is_empty() {
        &base_only[..]
    } else {
        &request.scenarios[..]
    };

    let mut comparison = Vec::new();
    for scenario in scenarios {
        let mut req = request.base.clone();

        if let Some(allocation) = &scenario.allocation {
            let known: Vec<String> = req.assets.iter().map(key_of).collect();
            for key in allocation.keys() {
                if !known.contains(key) {
                    return Err(format!(
                        "Scenario '{}' sets a weight for '{key}', which this portfolio does not hold. It holds: {}.",
                        scenario.name,
                        known.join(", "),
                    ));
                }
            }
            for asset in &mut req.assets {
                if let Some(weight) = allocation.get(&key_of(asset)) {
                    asset.weight = *weight;
                }
            }
        }

        if let Some(strategies) = &scenario.strategies {
            if strategies.is_empty() {
                return Err(format!("Scenario '{}' lists no strategies.", scenario.name));
            }
            req.strategies = strategies.clone();
        }

        if let Some(p) = &scenario.plan {
            let plan = &mut req.plan;
            macro_rules! set {
                ($($field:ident),*) => {$(
                    if let Some(v) = p.$field.clone() { plan.$field = v; }
                )*};
            }
            set!(
                lumpsum,
                salary_start,
                salary_growth,
                salary_end,
                rate_start,
                rate_end
            );
            // The curve fields are `Option` on the plan itself, so an override
            // of one is a `Some` replacing a `Some`, not a value replacing one.
            if p.salary_by.is_some() {
                plan.salary_by = p.salary_by.clone();
            }
            if p.salary_curve.is_some() {
                plan.salary_curve = p.salary_curve.clone();
            }
            if p.rate_curve.is_some() {
                plan.rate_curve = p.rate_curve.clone();
            }
        }

        // The mix as it actually ran: the engine normalises weights, so a sweep
        // that handed it 20/30/60 must report what that became, not what it said.
        let total: f64 = req.assets.iter().map(|a| a.weight.max(0.0)).sum();
        let allocation: Vec<f64> = req
            .assets
            .iter()
            .map(|a| if total > 0.0 { a.weight.max(0.0) / total * 100.0 } else { 0.0 })
            .collect();

        let out = super::run(&req, source)?;
        for r in out.results {
            comparison.push(ComparisonRow {
                scenario: scenario.name.clone(),
                strategy: r.name,
                allocation: allocation.clone(),
                r#final: r.r#final,
                post_tax: r.post_tax,
                invested: r.invested,
                xirr: r.xirr,
                twr: r.twr,
                vol: r.vol,
                mdd: r.mdd,
                sharpe: r.sharpe,
                drift_avg: r.drift_avg,
                drift_max: r.drift_max,
                taxes_paid: r.taxes_paid,
                turnover: r.turnover,
                trades: r.trades,
            });
        }
    }

    Ok(ScenarioResult {
        assets,
        comparison,
    })
}

/// Every allocation over `n` assets, in whole multiples of `step` percent, that
/// adds up to 100.
///
/// This is what turns "how do these asset classes behave together" into
/// something a machine can answer: not a handful of mixes somebody thought of,
/// but all of them at a given coarseness. Two assets in steps of ten is eleven
/// mixes; three is sixty-six; four is two hundred and eighty-six. The count
/// grows fast enough that the step is the dial that keeps a sweep finishing.
///
/// Zero weights are included on purpose: "none of this asset" is one of the
/// more interesting rows in the table.
pub fn allocation_grid(n: usize, step: u32) -> Result<Vec<Vec<f64>>, String> {
    if n == 0 {
        return Err("An allocation grid needs at least one asset.".into());
    }
    if step == 0 || 100 % step != 0 {
        return Err(format!(
            "A step of {step} does not divide 100: use 1, 2, 4, 5, 10, 20, 25 or 50."
        ));
    }
    let parts = 100 / step;

    // Compositions of `parts` into `n` non-negative pieces, built depth-first so
    // the result is in a stable order a sweep can be re-run against.
    fn build(n: usize, left: u32, step: u32, head: &mut Vec<f64>, out: &mut Vec<Vec<f64>>) {
        if n == 1 {
            head.push((left * step) as f64);
            out.push(head.clone());
            head.pop();
            return;
        }
        for take in 0..=left {
            head.push((take * step) as f64);
            build(n - 1, left - take, step, head, out);
            head.pop();
        }
    }

    let mut out = Vec::new();
    build(n, parts, step, &mut Vec::new(), &mut out);
    Ok(out)
}

/// Names a grid mix the way a reader would say it: `Nifty 50 60 / Gold 40`.
pub fn grid_name(assets: &[String], mix: &[f64]) -> String {
    assets
        .iter()
        .zip(mix)
        .map(|(a, w)| format!("{a} {w:.0}"))
        .collect::<Vec<_>>()
        .join(" / ")
}

#[cfg(test)]
mod grid_tests {
    use super::{allocation_grid, grid_name};

    /// The count is the number of ways to split `100 / step` units among the
    /// assets, which grows fast: this is the arithmetic that decides whether a
    /// sweep finishes, so it is worth pinning rather than discovering.
    #[test]
    fn the_grid_is_every_mix_at_that_coarseness() {
        assert_eq!(allocation_grid(1, 10).unwrap().len(), 1);
        assert_eq!(allocation_grid(2, 10).unwrap().len(), 11);
        assert_eq!(allocation_grid(3, 10).unwrap().len(), 66);
        assert_eq!(allocation_grid(4, 10).unwrap().len(), 286);
        assert_eq!(allocation_grid(2, 25).unwrap().len(), 5);
    }

    /// Every mix must add to 100, or the engine would quietly normalise it and
    /// the row would not be the mix its name claims.
    #[test]
    fn every_mix_adds_to_a_hundred() {
        for n in 1..=4 {
            for mix in allocation_grid(n, 20).unwrap() {
                let total: f64 = mix.iter().sum();
                assert!((total - 100.0).abs() < 1e-9, "{mix:?} adds to {total}");
                assert_eq!(mix.len(), n);
            }
        }
    }

    /// The ends are the interesting rows, so they must be in the table: none of
    /// an asset, and all of it.
    #[test]
    fn the_grid_includes_none_and_all() {
        let g = allocation_grid(2, 10).unwrap();
        assert!(g.contains(&vec![0.0, 100.0]));
        assert!(g.contains(&vec![100.0, 0.0]));
    }

    /// A step that does not divide 100 cannot produce a mix that adds to 100,
    /// so it is refused rather than silently rounded.
    #[test]
    fn a_step_must_divide_a_hundred() {
        assert!(allocation_grid(2, 3).is_err());
        assert!(allocation_grid(2, 0).is_err());
        assert!(allocation_grid(0, 10).is_err());
    }

    #[test]
    fn a_mix_is_named_the_way_it_would_be_said() {
        let assets = vec!["Nifty 50".to_string(), "Gold".to_string()];
        assert_eq!(grid_name(&assets, &[60.0, 40.0]), "Nifty 50 60 / Gold 40");
    }
}
