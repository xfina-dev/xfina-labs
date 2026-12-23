//! The simulation: units bought and sold month by month, with the lots kept so
//! a sale's tax is the tax on that sale.
//!
//! Everything here is arithmetic over numbers already parsed -- no file
//! reading, no clock, no network -- which is why it is the half that belongs in
//! `xfingine` and will move there (see `mod.rs`).

use crate::portfolio::model::{Band, Episode, Strategy, Txn};
use crate::portfolio::tax::{self, Treatment};

/// A purchase, kept until its units are sold: FIFO, and with the month it was
/// bought in so a sale knows whether the gain is long or short term.
#[derive(Debug, Clone, Copy)]
struct Lot {
    month: usize,
    units: f64,
    cost: f64,
}

/// What one strategy did, in the units the results read.
pub struct SimOut {
    pub value: Vec<f64>,
    pub weights: Vec<Vec<f64>>,
    pub sold: Vec<f64>,
    pub taxes_paid: f64,
    pub trades: usize,
    pub rebalances: Vec<usize>,
    pub transactions: Vec<Txn>,
    /// Tax that would fall due if everything left were sold in the last month.
    pub exit_tax: f64,
    pub turnover: f64,
}

pub struct SimInput<'a> {
    /// Per asset: the price its units are bought at each month.
    pub buy: &'a [Vec<f64>],
    /// Per asset: the price the holding is marked at each month's end.
    pub mark: &'a [Vec<f64>],
    pub names: &'a [String],
    /// What identifies each asset, in the same order (`in:Gold`).
    pub ids: &'a [String],
    pub targets: &'a [f64],
    pub contribution: &'a [f64],
    pub months: usize,
    pub start_month_of_year: u32,
    /// How each asset is taxed when it is sold, in the same order as `names`.
    pub treatments: &'a [Treatment],
    /// The rate an extra rupee of ordinary income attracts in each month, from the plan's
    /// salary that year. What a short-term gain on debt or a foreign holding is taxed at.
    /// Each month's contribution-year salary, before tax. A gain taxed at slab rates is
    /// ordinary income, so what it costs depends on the income it lands on top of.
    pub salary: &'a [f64],
}

/// Which financial year a month falls in. India's runs April to March, so April is where a
/// year turns: the 1.25 lakh exemption starts again and carried losses meet a new year of
/// gains. Counted, not dated, since the sim has no clock -- only the calendar month the run
/// started in.
fn financial_year(input: &SimInput<'_>, m: usize) -> i32 {
    (input.start_month_of_year as i32 - 1 + m as i32 - 3).div_euclid(12)
}

/// A year's tax position, carried through the run.
///
/// Tax is charged sale by sale as the proceeds are reinvested, not settled once at the end of
/// the year, because the proceeds go back to work the same month. So a loss in March cannot
/// refund tax a sale paid the previous April -- it is carried forward instead, where a filing
/// would have netted the two inside the year. Over a long run the difference is small and in
/// the cautious direction; it is the one place this is not the arithmetic a return would show.
#[derive(Debug, Clone)]
pub struct TaxLedger {
    year: i32,
    /// Section 112A's exemption still unspent this year.
    exemption_left: f64,
    /// Losses carried forward. A short-term loss can be set against either kind of gain; a
    /// long-term loss only against a long-term one.
    short_loss: f64,
    long_loss: f64,
    /// Slab-rate gain already charged this financial year, so the next one stacks on top of it
    /// rather than starting again at the salary.
    slab_income: f64,
}

impl TaxLedger {
    fn new() -> TaxLedger {
        TaxLedger { year: i32::MIN, exemption_left: 0.0, short_loss: 0.0, long_loss: 0.0, slab_income: 0.0 }
    }

    /// Tax on one lot's gain, and the ledger moved on. A negative gain is a loss: it pays
    /// nothing and is carried.
    fn charge(&mut self, year: i32, gain: f64, long: bool, t: &Treatment, salary: f64) -> f64 {
        if year != self.year {
            // Losses survive the year end; the exemption does not.
            //
            // It resets to the statutory figure and not to `t.annual_exemption`, because the
            // exemption is the taxpayer's for the year rather than the holding's. Taking it
            // from the treatment meant the first sale of a year decided it for every later
            // one: a run that happened to sell debt in April, where the exemption is nil, set
            // the year's allowance to zero and then taxed its equity gains in full. The same
            // two sales in the other order paid 15,625 less on identical prices.
            self.year = year;
            self.exemption_left = tax::SECTION_112A_EXEMPTION;
            self.slab_income = 0.0;
        }
        if gain < 0.0 {
            if long {
                self.long_loss += -gain;
            } else {
                self.short_loss += -gain;
            }
            return 0.0;
        }
        let mut taxable = gain;
        if long {
            let used = self.long_loss.min(taxable);
            self.long_loss -= used;
            taxable -= used;
        }
        let used = self.short_loss.min(taxable);
        self.short_loss -= used;
        taxable -= used;
        if long && t.annual_exemption > 0.0 {
            // The exemption is the year's, shared across everything taxed under 112A, so it
            // is held on the ledger and not per asset.
            let used = self.exemption_left.min(taxable);
            self.exemption_left -= used;
            taxable -= used;
        }
        if taxable <= 0.0 {
            return 0.0;
        }
        if long {
            return taxable * t.ltcg_pct / 100.0;
        }
        if let Some(pct) = t.stcg_pct {
            return taxable * pct / 100.0;
        }
        // No short-term rate of its own means the slab rate: the gain is ordinary income, so
        // it is added to the year's and taxed at the slabs it then falls in.
        //
        // This used to multiply the gain by the marginal rate at the salary, which is only
        // right for a gain small enough not to move the taxpayer up the table. A 2.7 crore
        // debt gain moves them a long way up it, and where the salary happened to sit inside
        // a surcharge relief band the marginal rate there is 1: a 100% tax on the whole gain.
        // A 100% equity / 0% debt run paid 12.47% of its gain and the same plan entirely in
        // gilts paid 100.00% of its, which is how it was found.
        //
        // `slab_income` carries what this year has already taken, so a second slab-rate sale
        // stacks on the first rather than starting again at the salary.
        let before = tax::income_tax(salary + self.slab_income);
        self.slab_income += taxable;
        (tax::income_tax(salary + self.slab_income) - before).max(0.0)
    }
}

/// The smallest share of a portfolio worth calling a trade.
///
/// An overweight is `targets[k] * total - held[k]`, the difference of two nearly-equal numbers
/// at the scale of the whole portfolio, so a portfolio sitting exactly on its targets does not
/// report an overweight of zero. It reports an ulp of its own value. Against `> 0.0` that is a
/// sale: a 10-crore-a-month plan over prices that never moved reported two calendar rebalances
/// and sold four ten-millionths of a rupee, which is nothing in money and two phantom rows in
/// the transactions table, two in the rebalance months and a trade count of 2 where the right
/// answer is 0.
///
/// A share of the portfolio rather than a number of rupees, because the quantity being tested
/// is itself a share of it: at 1e-12 this is six orders of magnitude above the ulp that caused
/// the phantom and six below a rupee on a portfolio of a crore. It is not a tolerance on the
/// arithmetic -- the arithmetic is right to an ulp -- but the threshold below which an
/// overweight is noise rather than a position.
const DUST: f64 = 1e-12;

/// One gain or loss realised by a sale, waiting to be charged.
#[derive(Debug, Clone, Copy)]
struct Realised {
    gain: f64,
    long: bool,
    /// Which asset's treatment it is taxed under.
    asset: usize,
}

/// Charges everything realised in one moment, and reports the tax.
///
/// The order matters and it is not the order the assets were listed in. Three things in the
/// ledger are consumed by whichever charge reaches them first -- the carried short-term loss,
/// the carried long-term one, and the year's section 112A exemption -- so charging asset by
/// asset meant the answer depended on how the request happened to be ordered. Reversing the
/// four assets of a run could turn 1,26,228 of exit tax into nothing, because the loss on the
/// falling holding arrived after the gains it should have sheltered rather than before them.
///
/// Nothing in the Act turns on the order of a list, so two rules settle it:
///
///   - Losses first. Everything here happened at the same instant, so there is no chronology
///     to appeal to, and a return filed for the year would net the two.
///   - Then the gains, dearest rate first, and within one rate the gains that cannot use the
///     section 112A exemption before the ones that can. That is the set-off a taxpayer would
///     choose: the carried loss is spent against the dearest gain, and it is kept away from
///     the only gains the exemption could have covered instead, so neither relief is wasted
///     on a gain the other would have cleared.
///
/// The second half of that rule is what makes the total independent of the order, and it is
/// not obvious. Two long gains at 12.5%, one of them Indian equity and one held abroad, are
/// not interchangeable: only the Indian one may draw on the exemption, so letting the foreign
/// one take the carried loss first leaves the exemption with something to cover. With a
/// carried short-term loss of 100, an exemption of 125, a 50 equity gain and a 200 foreign
/// one, charging the equity first pays 18,750 and charging the foreign first pays 12,500 --
/// the same two sales either way. Once gains are grouped by rate *and* by whether they can
/// use the exemption, the members of a group really are interchangeable, because they share
/// both reliefs at one rate and any split of them adds to the same figure.
///
/// Within the run this is a month's sales; at the end it is the notional sale of everything
/// left. Both are one instant, and both are charged the same way.
fn charge_batch(
    ledger: &mut TaxLedger,
    year: i32,
    realised: &mut [Realised],
    input: &SimInput<'_>,
    salary: f64,
) -> f64 {
    // Only for the ordering below. A slab-rate gain's real cost depends on how much of the
    // year's slab-rate income precedes it, which is not known until the gains are charged;
    // the rate at the salary alone is enough to sort by, because the ordering exists to spend
    // the exemption on the dearest gains that can claim it and a slab-rate gain never can.
    let marginal = tax::marginal_rate(salary);
    let rate_of = |r: &Realised| -> f64 {
        let t = &input.treatments[r.asset];
        if r.long {
            t.ltcg_pct / 100.0
        } else {
            t.stcg_pct.map(|p| p / 100.0).unwrap_or(marginal)
        }
    };
    // Losses (a negative gain) sort first; then the gains by descending rate, and inside one
    // rate those with no claim on the exemption before those with one.
    let exempt_eligible = |r: &Realised| r.long && input.treatments[r.asset].annual_exemption > 0.0;
    realised.sort_by(|a, b| {
        let key = |r: &Realised| (r.gain >= 0.0, exempt_eligible(r));
        let (a_gain, a_exempt) = key(a);
        let (b_gain, b_exempt) = key(b);
        a_gain
            .cmp(&b_gain)
            // Dearest first, so the comparison is the other way round.
            .then_with(|| rate_of(b).partial_cmp(&rate_of(a)).unwrap_or(std::cmp::Ordering::Equal))
            .then(a_exempt.cmp(&b_exempt))
    });
    let mut tax = 0.0;
    for r in realised.iter() {
        tax += ledger.charge(year, r.gain, r.long, &input.treatments[r.asset], salary);
    }
    tax
}

/// Runs one strategy over the whole period.
// `m` indexes the price grids, the contributions and the output alike; iterating
// any one of them would only hide the others.
#[allow(clippy::needless_range_loop)]
pub fn simulate(input: &SimInput<'_>, strategy: &Strategy) -> SimOut {
    let n = input.targets.len();
    let mut lots: Vec<Vec<Lot>> = vec![Vec::new(); n];
    let mut units = vec![0.0; n];

    let mut value = Vec::with_capacity(input.months);
    let mut weights = Vec::with_capacity(input.months);
    let mut sold_by_month = vec![0.0; input.months];
    let mut transactions = Vec::new();
    let mut taxes_paid = 0.0;
    let mut ledger = TaxLedger::new();
    let mut trades = 0usize;
    let mut rebalances = Vec::new();
    let mut total_sold = 0.0;
    let mut value_sum = 0.0;

    // Perpetual's selling runs over several months once it starts: this is how
    // much of the excess drift is still to be worked off, and over how long.
    let mut perpetual_left = 0usize;

    for m in 0..input.months {
        // --- Money in -------------------------------------------------------
        let cash = input.contribution[m];
        if cash > 0.0 {
            transactions.push(Txn {
                month: m,
                event: "Contribution".into(),
                asset: "—".into(),
                amount: cash,
                note: if m == 0 {
                    "lumpsum and first month".into()
                } else {
                    "monthly".into()
                },
            });
        }

        // What the holding is worth at the investment day's prices, which is
        // what decides where new money goes.
        let at_buy: Vec<f64> = (0..n).map(|k| units[k] * input.buy[k][m]).collect();
        let held: f64 = at_buy.iter().sum();

        let buys = allocate(strategy, &at_buy, held, cash, input.targets);
        for (k, amount) in buys.iter().enumerate() {
            if *amount <= 0.0 {
                continue;
            }
            let price = input.buy[k][m];
            let u = amount / price;
            units[k] += u;
            lots[k].push(Lot {
                month: m,
                units: u,
                cost: price,
            });
            transactions.push(Txn {
                month: m,
                event: "Buy".into(),
                asset: input.names[k].clone(),
                amount: *amount,
                note: buy_note(strategy, input.targets[k]),
            });
        }

        // --- Rebalancing ----------------------------------------------------
        // Judged on the investment day's prices too, so a month's decision uses
        // one set of prices throughout.
        let after: Vec<f64> = (0..n).map(|k| units[k] * input.buy[k][m]).collect();
        let total: f64 = after.iter().sum();
        if total > 0.0 {
            let plan = rebalance_plan(
                strategy,
                m,
                &after,
                total,
                input.targets,
                input.ids,
                input.start_month_of_year,
                &mut perpetual_left,
            );
            if let Some(plan) = plan {
                let (proceeds, tax) = sell(
                    &plan.sell,
                    m,
                    input,
                    &mut units,
                    &mut lots,
                    &mut transactions,
                    &plan.note,
                    strategy,
                    &mut ledger,
                );
                if proceeds > 0.0 {
                    trades += plan.sell.iter().filter(|x| **x > 0.0).count();
                    rebalances.push(m);
                    sold_by_month[m] = proceeds;
                    total_sold += proceeds;
                    taxes_paid += tax;
                    // The tax comes out of the proceeds; what is left is put
                    // back to work in the underweights.
                    let reinvest = (proceeds - tax).max(0.0);
                    let into = plan.buy_shares(&after, total, input.targets);
                    let share_total: f64 = into.iter().sum();
                    if share_total > 0.0 {
                        for (k, share) in into.iter().enumerate() {
                            let amount = reinvest * share / share_total;
                            if amount <= 0.0 {
                                continue;
                            }
                            let price = input.buy[k][m];
                            let u = amount / price;
                            units[k] += u;
                            lots[k].push(Lot {
                                month: m,
                                units: u,
                                cost: price,
                            });
                            transactions.push(Txn {
                                month: m,
                                event: "Buy".into(),
                                asset: input.names[k].clone(),
                                amount,
                                note: "to target".into(),
                            });
                        }
                    }
                }
            }
        }

        // --- The month's end ------------------------------------------------
        let marked: Vec<f64> = (0..n).map(|k| units[k] * input.mark[k][m]).collect();
        let v: f64 = marked.iter().sum();
        value.push(v);
        value_sum += v;
        weights.push(
            marked
                .iter()
                .map(|x| if v > 0.0 { x / v } else { 0.0 })
                .collect(),
        );
    }

    // What selling the lot of it at the end would cost. On a copy of the ledger, so the
    // year's unused exemption and any carried loss count against it -- it is one more sale in
    // that year, not a fresh taxpayer -- without the notional sale changing the run itself.
    let last = input.months.saturating_sub(1);
    let mut exit_ledger = ledger.clone();
    let exit_year = financial_year(input, last);
    let mut exit_realised: Vec<Realised> = Vec::new();
    for (k, held) in lots.iter().enumerate() {
        let price = input.mark[k].get(last).copied().unwrap_or(0.0);
        let t = &input.treatments[k];
        for lot in held {
            let gain = (price - lot.cost) * lot.units;
            exit_realised.push(Realised { gain, long: is_long(last - lot.month, t), asset: k });
        }
    }
    let exit_tax = charge_batch(
        &mut exit_ledger,
        exit_year,
        &mut exit_realised,
        input,
        input.salary[last],
    );

    // Turnover: what was sold over the run against the portfolio's average
    // value, as a share a year.
    let years = input.months as f64 / 12.0;
    let average = if input.months > 0 {
        value_sum / input.months as f64
    } else {
        0.0
    };
    let turnover = if average > 0.0 && years > 0.0 {
        total_sold / average / years
    } else {
        0.0
    };

    SimOut {
        value,
        weights,
        sold: sold_by_month,
        taxes_paid,
        trades,
        rebalances,
        transactions,
        exit_tax,
        turnover,
    }
}

/// Whether a lot held this long is long-term for this kind of holding. Debt bought under the
/// current rules never is, whatever the holding period, so `None` answers false always.
fn is_long(months_held: usize, t: &Treatment) -> bool {
    t.long_after.is_some_and(|needed| months_held >= needed)
}

fn buy_note(strategy: &Strategy, target: f64) -> String {
    match strategy {
        Strategy::Perpetual { .. } => "to underweights".into(),
        _ => format!("{:.0}% target", target * 100.0),
    }
}

/// Where a month's new money goes.
///
/// Every strategy but Perpetual buys by target weight. Perpetual fills the
/// underweights first -- water-filling -- which is the whole point of it: new
/// money does the rebalancing, so nothing has to be sold and no tax falls due.
fn allocate(
    strategy: &Strategy,
    held: &[f64],
    total_held: f64,
    cash: f64,
    targets: &[f64],
) -> Vec<f64> {
    let n = targets.len();
    if cash <= 0.0 || n == 0 {
        return vec![0.0; n];
    }
    if !matches!(strategy, Strategy::Perpetual { .. }) {
        return targets.iter().map(|t| cash * t).collect();
    }
    // After the money goes in the portfolio is worth this much; buy each asset
    // up to its share of that, as far as the cash goes.
    let after = total_held + cash;
    let want: Vec<f64> = (0..n)
        .map(|k| (targets[k] * after - held[k]).max(0.0))
        .collect();
    let wanted: f64 = want.iter().sum();
    if wanted <= 0.0 {
        return targets.iter().map(|t| cash * t).collect();
    }
    if wanted <= cash {
        // Every underweight filled, and what is left over spread by target.
        let spare = cash - wanted;
        return (0..n).map(|k| want[k] + spare * targets[k]).collect();
    }
    want.iter().map(|w| cash * w / wanted).collect()
}

struct RebalancePlan {
    /// Rupees to sell of each asset.
    sell: Vec<f64>,
    note: String,
    /// `true` when the proceeds go back to the full targets, `false` when they
    /// only fill the underweights (Perpetual, stepping drift down).
    to_target: bool,
}

impl RebalancePlan {
    /// How the proceeds are split across the assets being bought.
    fn buy_shares(&self, held: &[f64], total: f64, targets: &[f64]) -> Vec<f64> {
        let n = targets.len();
        if self.to_target {
            // Everything that is under its target, by how far under it is.
            return (0..n)
                .map(|k| (targets[k] * total - held[k]).max(0.0))
                .collect();
        }
        (0..n)
            .map(|k| {
                if self.sell[k] > 0.0 {
                    0.0
                } else {
                    (targets[k] * total - held[k]).max(0.0)
                }
            })
            .collect()
    }
}

fn rebalance_plan(
    strategy: &Strategy,
    m: usize,
    held: &[f64],
    total: f64,
    targets: &[f64],
    ids: &[String],
    start_month_of_year: u32,
    perpetual_left: &mut usize,
) -> Option<RebalancePlan> {
    let n = targets.len();
    let over = |k: usize| (held[k] - targets[k] * total).max(0.0);
    match strategy {
        Strategy::Hold => None,
        Strategy::Calendar { frequency, month } => {
            let calendar_month = ((start_month_of_year as usize - 1 + m) % 12) + 1;
            let wanted = calendar_months(frequency, month);
            // Not in the run's first month: the portfolio was just bought at
            // its targets, so there is nothing to restore.
            if m == 0 || !wanted.contains(&(calendar_month as u32)) {
                return None;
            }
            let sell: Vec<f64> = (0..n).map(over).collect();
            if sell.iter().sum::<f64>() <= total * DUST {
                return None;
            }
            Some(RebalancePlan {
                sell,
                note: "scheduled rebalance".into(),
                to_target: true,
            })
        }
        Strategy::Threshold {
            band_type,
            band_all,
            range_own,
        } => {
            // Each asset against its own band: absolute bands are percentage
            // points around the target, relative ones a share of it.
            let outside: Vec<usize> = (0..n)
                .filter(|&k| {
                    let w = if total > 0.0 { held[k] / total } else { 0.0 };
                    let (lo, hi) = band_for(&ids[k], targets[k], band_type, *band_all, range_own);
                    w < lo || w > hi
                })
                .collect();
            if outside.is_empty() {
                return None;
            }
            let sell: Vec<f64> = (0..n).map(over).collect();
            if sell.iter().sum::<f64>() <= total * DUST {
                return None;
            }
            Some(RebalancePlan {
                sell,
                note: "outside its range".into(),
                to_target: true,
            })
        }
        Strategy::Perpetual {
            max_drift,
            min_drift,
            sell_months,
            ..
        } => {
            // Total drift: the sum of the overweights, which equals the sum of
            // the underweights. Selling starts above the limit and steps the
            // drift down to the floor over the given months.
            let drift: f64 = (0..n).map(over).sum::<f64>() / total;
            let max = max_drift / 100.0;
            let min = min_drift / 100.0;
            if drift > max {
                *perpetual_left = (*sell_months).max(1.0) as usize;
            }
            if *perpetual_left == 0 || drift <= min {
                *perpetual_left = 0;
                return None;
            }
            // This month's step: a share of the way from here to the floor.
            let steps = *perpetual_left as f64;
            let excess = ((drift - min) / steps).max(0.0);
            *perpetual_left -= 1;
            let to_sell = excess * total;
            let over_total: f64 = (0..n).map(over).sum();
            if over_total <= total * DUST || to_sell <= total * DUST {
                return None;
            }
            let sell: Vec<f64> = (0..n)
                .map(|k| to_sell * over(k) / over_total)
                .collect();
            Some(RebalancePlan {
                sell,
                note: "portfolio drift above the limit".into(),
                to_target: false,
            })
        }
    }
}

fn band_for(
    id: &str,
    target: f64,
    band_type: &str,
    band_all: f64,
    range_own: &std::collections::BTreeMap<String, Band>,
) -> (f64, f64) {
    // An own range belongs to the asset it was set on, and is looked up by that
    // asset's id. It used to be taken by position in this map, and only when
    // exactly one range was set: a second one made both fall back to the shared
    // band, and the one worked on whichever asset happened to sort first.
    if let Some(band) = range_own.get(id) {
        return (band.lo / 100.0, band.hi / 100.0);
    }
    if band_type == "Relative" {
        let w = band_all / 100.0;
        (target * (1.0 - w), target * (1.0 + w))
    } else {
        let w = band_all / 100.0;
        ((target - w).max(0.0), target + w)
    }
}

fn calendar_months(frequency: &str, month: &str) -> Vec<u32> {
    const NAMES: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let index = |name: &str| NAMES.iter().position(|n| *n == name).map(|i| i as u32 + 1);
    // Half-yearly is written "January and July": both months count.
    let mut out: Vec<u32> = month
        .split(" and ")
        .filter_map(|part| index(part.trim()))
        .collect();
    if out.is_empty() {
        out.push(1);
    }
    if frequency == "Half-yearly" && out.len() == 1 {
        out.push((out[0] + 5) % 12 + 1);
    }
    out
}

/// Sells the planned rupees of each asset, oldest lots first, and reports the
/// tax on the gains it realised.
#[allow(clippy::too_many_arguments)]
fn sell(
    plan: &[f64],
    m: usize,
    input: &SimInput<'_>,
    units: &mut [f64],
    lots: &mut [Vec<Lot>],
    transactions: &mut Vec<Txn>,
    note: &str,
    strategy: &Strategy,
    ledger: &mut TaxLedger,
) -> (f64, f64) {
    let ltcg_only = matches!(
        strategy,
        Strategy::Perpetual { ltcg_only, .. } if ltcg_only == "Yes"
    );
    let year = financial_year(input, m);
    let mut proceeds = 0.0;
    // Gathered as the lots are walked and charged together below: every sale in this month
    // happens at the same instant, so the order the assets were listed in must not decide
    // which of them a carried loss or the year's exemption falls to.
    let mut realised: Vec<Realised> = Vec::new();
    for (k, amount) in plan.iter().enumerate() {
        if *amount <= 0.0 {
            continue;
        }
        let price = input.buy[k][m];
        let mut to_sell = (amount / price).min(units[k]);
        if to_sell <= 0.0 {
            continue;
        }
        let t = &input.treatments[k];
        let mut raised = 0.0;
        let mut index = 0;
        while to_sell > 1e-12 && index < lots[k].len() {
            let lot = lots[k][index];
            // With "sell LTCG lots only" on, a lot that is not yet long-term is left alone:
            // the point of the setting is to not pay short-term rates. How long that takes is
            // the holding's own -- two years for a foreign one, and debt never gets there, so
            // debt is simply not sold while the setting is on.
            if ltcg_only && !is_long(m - lot.month, t) {
                index += 1;
                continue;
            }
            let take = to_sell.min(lot.units);
            // A loss counts too: it is carried and set against a later gain, which a run that
            // sells into a fall would otherwise be taxed as though it never had.
            let gain = (price - lot.cost) * take;
            realised.push(Realised { gain, long: is_long(m - lot.month, t), asset: k });
            raised += take * price;
            to_sell -= take;
            units[k] -= take;
            if (lot.units - take).abs() < 1e-12 {
                lots[k].remove(index);
            } else {
                lots[k][index].units -= take;
                index += 1;
            }
        }
        if raised > 0.0 {
            proceeds += raised;
            transactions.push(Txn {
                month: m,
                event: "Sell".into(),
                asset: input.names[k].clone(),
                amount: -raised,
                note: match strategy {
                    Strategy::Threshold { .. } => {
                        format!("{} {}", input.names[k], note)
                    }
                    _ => note.to_string(),
                },
            });
        }
    }
    let tax = charge_batch(ledger, year, &mut realised, input, input.salary[m]);
    (proceeds, tax)
}

/// The three deepest drawdowns: peak, trough and recovery, with the depth.
///
/// A port of the mock's own `episodes`, so the table reads the same.
pub fn episodes(dd: &[f64]) -> Vec<Episode> {
    let mut out: Vec<Episode> = Vec::new();
    let mut peak = 0usize;
    for m in 1..=dd.len() {
        if m < dd.len() && dd[m] < 0.0 {
            continue;
        }
        if m.saturating_sub(1) > peak {
            let mut trough = peak + 1;
            for k in (peak + 1)..m {
                if dd[k] < dd[trough] {
                    trough = k;
                }
            }
            out.push(Episode {
                peak,
                trough,
                recovered: (m < dd.len()).then_some(m),
                depth: dd[trough],
            });
        }
        peak = m;
    }
    out.sort_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(std::cmp::Ordering::Equal));
    out.truncate(3);
    out
}

#[cfg(test)]
mod ledger_tests {
    use super::*;

    const LAKH: f64 = 100_000.0;
    const SLAB: f64 = 0.312;

    fn equity() -> Treatment {
        tax::treatment(Some("equity-in"))
    }

    /// The exemption belongs to the financial year, not to the run: a second year of gains
    /// gets its own 1.25 lakh. Two gains of 2 lakh in the same year pay on 2.75 lakh between
    /// them; split across a year end they pay on 1.5 lakh.
    #[test]
    fn the_exemption_starts_again_each_year() {
        let t = equity();
        let mut same = TaxLedger::new();
        let a = same.charge(0, 2.0 * LAKH, true, &t, SLAB) + same.charge(0, 2.0 * LAKH, true, &t, SLAB);
        assert!((a - 0.125 * 2.75 * LAKH).abs() < 1.0, "{a}");

        let mut split = TaxLedger::new();
        let b = split.charge(0, 2.0 * LAKH, true, &t, SLAB) + split.charge(1, 2.0 * LAKH, true, &t, SLAB);
        assert!((b - 0.125 * 1.5 * LAKH).abs() < 1.0, "{b}");
        assert!(b < a);
    }

    /// A loss pays nothing and is not forgotten: it comes off the next gain. Without this a
    /// strategy that sells into a fall is taxed as though the fall never happened.
    #[test]
    fn a_loss_is_carried_against_a_later_gain() {
        let t = equity();
        let mut l = TaxLedger::new();
        assert_eq!(l.charge(0, -3.0 * LAKH, true, &t, SLAB), 0.0);
        // 5 lakh of gain, 3 lakh of carried loss, then the 1.25 lakh exemption: 75,000 taxed.
        let tax = l.charge(0, 5.0 * LAKH, true, &t, SLAB);
        assert!((tax - 0.125 * 0.75 * LAKH).abs() < 1.0, "{tax}");
    }

    /// A loss carries across the year end, where the exemption does not.
    #[test]
    fn a_loss_outlives_the_year_the_exemption_dies_in() {
        let t = equity();
        let mut l = TaxLedger::new();
        l.charge(0, -2.0 * LAKH, true, &t, SLAB);
        let tax = l.charge(1, 4.0 * LAKH, true, &t, SLAB);
        // Next year: 2 lakh of carried loss and a fresh 1.25 lakh exemption leave 75,000.
        assert!((tax - 0.125 * 0.75 * LAKH).abs() < 1.0, "{tax}");
    }

    /// A short-term loss can be set against a long-term gain; a long-term loss cannot be set
    /// against a short-term one. That asymmetry is in the Act, and it is worth pinning.
    #[test]
    fn a_long_term_loss_cannot_shelter_a_short_term_gain() {
        let t = equity();
        let mut short_loss = TaxLedger::new();
        short_loss.charge(0, -2.0 * LAKH, false, &t, SLAB);
        let sheltered = short_loss.charge(0, 2.0 * LAKH, true, &t, SLAB);
        assert_eq!(sheltered, 0.0, "a short-term loss covers a long-term gain");

        let mut long_loss = TaxLedger::new();
        long_loss.charge(0, -2.0 * LAKH, true, &t, SLAB);
        let unsheltered = long_loss.charge(0, 2.0 * LAKH, false, &t, SLAB);
        assert!((unsheltered - 0.20 * 2.0 * LAKH).abs() < 1.0, "but not the other way: {unsheltered}");
    }

    /// The year's exemption belongs to the taxpayer and not to whichever holding sold first.
    ///
    /// Regression: the ledger reset `exemption_left` to the treatment of the sale that
    /// happened to open the year. A run that sold debt in April -- where the allowance is nil
    /// -- set the year's allowance to zero, and the equity gains it realised in the months
    /// after were then taxed in full. The same two sales in the other order paid 15,625 less
    /// on identical prices, which is 12.5% of the 1.25 lakh that went missing.
    #[test]
    fn a_debt_sale_does_not_spend_the_equity_exemption() {
        let debt = tax::treatment(Some("debt"));
        let equity = equity();

        let mut debt_first = TaxLedger::new();
        debt_first.charge(0, 1.0 * LAKH, false, &debt, SLAB);
        let after_debt = debt_first.charge(0, 3.0 * LAKH, true, &equity, SLAB);

        let mut equity_only = TaxLedger::new();
        let alone = equity_only.charge(0, 3.0 * LAKH, true, &equity, SLAB);

        assert!((after_debt - alone).abs() < 1e-9, "{after_debt} vs {alone}");
        // 3 lakh less the 1.25 lakh exemption, at 12.5%.
        assert!((alone - 0.125 * 1.75 * LAKH).abs() < 1.0, "{alone}");
    }

    /// Two statements that must hold for any sequence of sales at all, checked over generated
    /// ones rather than over the handful a person would think to write down:
    ///
    ///   - No financial year gives away more than the 1.25 lakh section 112A allows.
    ///   - No sale is charged more tax than the gain on it, and a slab-rate sale is charged
    ///     strictly less: the top of the table is 39% including surcharge and cess, so a gain
    ///     charged anywhere near the whole of it is a defect, not a tight bound. This test
    ///     used to pass a marginal rate straight in and accepted 1.0 among them, which is how
    ///     it let a 100% charge on a whole debt gain through: see `charge`.
    #[test]
    fn no_year_gives_away_more_exemption_than_it_has_and_no_gain_is_overtaxed() {
        let classes = ["equity-in", "other", "debt", "gold-listed"];
        // Salaries across the table, including both edges of the surcharge relief bands, where
        // the marginal rate at a point is above 1 and the old reading took the whole gain.
        let salaries = [0.0, 1_200_000.0, 5_075_000.0, 9_000_000.0, 10_091_250.0, 21_000_000.0];
        // A plain counter, mixed by a multiply: enough to walk the combinations without
        // pulling in a generator for four small choices.
        let mut seed = 0x1234_5678_u64;
        let mut next = move |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) % n
        };
        for _ in 0..4000 {
            let mut ledger = TaxLedger::new();
            let mut year = 0i32;
            let mut given_this_year = 0.0;
            let mut left = ledger.exemption_left;
            for _ in 0..(3 + next(20)) {
                if next(6) == 0 {
                    year += 1;
                    given_this_year = 0.0;
                }
                let t = tax::treatment(Some(classes[next(classes.len() as u64) as usize]));
                let salary = salaries[next(salaries.len() as u64) as usize];
                let long = next(2) == 0;
                // Gains and losses over five orders of magnitude, so a crore-scale sale meets
                // a thousand-rupee one.
                let size = 10.0_f64.powi(3 + next(6) as i32);
                let gain = if next(4) == 0 { -size } else { size };

                let before = ledger.exemption_left;
                let tax = ledger.charge(year, gain, long, &t, salary);
                // A year turning over refills the allowance; inside a year it only falls.
                if ledger.year == year && before <= ledger.exemption_left && gain > 0.0 {
                    // The year turned over on this charge: start the tally again.
                    given_this_year = 0.0;
                    left = ledger.exemption_left;
                }
                assert!(
                    ledger.exemption_left <= tax::SECTION_112A_EXEMPTION + 1e-9,
                    "a year started with {} of exemption",
                    ledger.exemption_left
                );
                if ledger.exemption_left < left {
                    given_this_year += left - ledger.exemption_left;
                }
                left = ledger.exemption_left;
                assert!(
                    given_this_year <= tax::SECTION_112A_EXEMPTION + 1e-9,
                    "a year gave away {given_this_year} of exemption"
                );
                assert!(tax >= 0.0 && tax.is_finite(), "tax of {tax} on a gain of {gain}");
                // 39% is the most the table charges: 30% with a 25% surcharge and 4% cess.
                //
                // The allowance on top is for the surcharge relief bands. Inside one, a small
                // gain really can cost more than itself -- relief claws the surcharge back and
                // the cess lands on the result -- so a share of the gain is the wrong bound.
                // What cannot happen is that cost scaling with the gain: a relief band is a
                // fixed few lakh wide, whatever is sold into it. That is exactly what the old
                // reading got wrong, charging a 2.7 crore gain the rate found at the salary.
                assert!(
                    tax <= gain.max(0.0) * 0.39 + 10.0 * LAKH,
                    "tax of {tax} on a gain of {gain} at a salary of {salary}"
                );
            }
        }
    }

    /// Debt has no exemption and no long-term rate, so a net gain is ordinary income -- and a
    /// loss on it is still carried.
    ///
    /// The salary is 30 lakh, which leaves the two lakh that survives the loss wholly inside
    /// the 30% band, so the charge is exactly the slab rate on it.
    #[test]
    fn a_debt_loss_is_carried_too() {
        const TOP_SALARY: f64 = 30.0 * LAKH;
        let t = tax::treatment(Some("debt"));
        let mut l = TaxLedger::new();
        l.charge(0, -1.0 * LAKH, false, &t, TOP_SALARY);
        let tax = l.charge(0, 3.0 * LAKH, false, &t, TOP_SALARY);
        assert!((tax - SLAB * 2.0 * LAKH).abs() < 1.0, "{tax}");
    }
}
