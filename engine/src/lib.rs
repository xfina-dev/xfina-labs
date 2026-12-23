//! The Portfolio Engine's WebAssembly module.
//!
//! One module, two halves, composed here and nowhere else:
//!
//! - [`read_file`] hands a file's bytes to `xfina`, which works out which
//!   publisher's download it is and reads it into a price series. The series
//!   stays in this module's session store and the caller gets a handle plus
//!   what the file covers -- first and last date, rows with a value, gaps, and
//!   the checks the page shows per file.
//! - [`run`] takes those handles with an allocation, a contribution plan and
//!   the rebalancing strategies to try, and returns a full backtest.
//!
//! Keeping the parsed series on this side is the point of the handle: a
//! twenty-year daily history crosses the WASM boundary once, as bytes, instead
//! of once per run as JSON.
//!
//! Nothing here reaches the network or the disk. The page reads the files the
//! user picked and passes the bytes; everything else is arithmetic.

use std::cell::RefCell;
use std::collections::HashMap;

use serde::Serialize;
use wasm_bindgen::prelude::*;

use xfina::models::{PriceSeries, ValidationStatus};

pub mod checks;
pub mod data;
pub mod files;
pub mod portfolio;

use files::{ReadError, ReadOptions};
use portfolio::model::RunRequest;
use portfolio::SeriesSource;

// -----------------------------------------------------------------------------
// The session store
// -----------------------------------------------------------------------------

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

#[derive(Default)]
struct Store {
    next: u64,
    series: HashMap<String, PriceSeries>,
}

impl SeriesSource for Store {
    fn get(&self, id: &str) -> Option<&PriceSeries> {
        self.series.get(id)
    }
}

// -----------------------------------------------------------------------------
// Reading a file
// -----------------------------------------------------------------------------

/// How a file reads: whether a run can use it, and everything worth saying
/// about it.
///
/// Separated from `readFile` so the judgement itself can be tested without a
/// browser: what makes a file unusable, and what is only a note.
pub fn assess(
    series: &xfina::models::PriceSeries,
    validation: &xfina::models::validation::ValidationReport,
) -> (&'static str, Vec<(String, String)>) {
    let coverage = series.coverage();
    // The column a run reads this file at, which is the publisher's adjusted
    // twin of its headline where it prints one: see data::value_field.
    let headline = data::value_field(series);
    let mut checks: Vec<(String, String)> = Vec::new();

    // A file with no values at all cannot be used; everything else is a note.
    let mut status = if coverage.rows == 0 {
        checks.push((
            "err".into(),
            "No rows carry a value. The download may have fetched an empty range.".into(),
        ));
        "err"
    } else {
        "ok"
    };

    // What the parsers' own cross-checks found.
    //
    // These reconcile a file against what it declares about itself: a summary
    // sheet against the rows, a distribution list against the price history.
    // They are worth showing, and they are not grounds for refusing the file.
    // A backtest reads one thing here -- the value path -- and whether the
    // publisher's own bookkeeping ties out says little about whether that path
    // is sound: iShares' 0-1 Year Treasury file fails its distribution check
    // only because the fund declared 48 distributions of zero through 2021-22,
    // which a check that stores no zero amounts counts as missing, while its
    // 4,998 NAVs over twenty years are exactly as published.
    //
    // So a failed check is a note with its own numbers in it, for the user to
    // judge. What makes a file unusable is decided here instead, on the series
    // a run would read: no values at all, or a scale break in the path itself
    // (checks.rs).
    if !matches!(validation.overall, ValidationStatus::Passed) {
        if status == "ok" {
            status = "warn";
        }
        let failed: Vec<String> = [
            &validation.summary_level.declared,
            &validation.summary_level.derived,
        ]
        .iter()
        .flat_map(|group| group.checks.iter())
        .filter(|c| !c.passed)
        .map(describe_check)
        .collect();
        checks.push((
            "warn".into(),
            if failed.is_empty() {
                "A cross-check against what the file declares did not reconcile. The values themselves are read as published.".into()
            } else {
                format!(
                    "{} The values themselves are read as published; this is the publisher's own bookkeeping, not the price history.",
                    failed.join(" "),
                )
            },
        ));
    }

    // The gaps the series itself reports: longer than its frequency explains.
    if !coverage.gaps.is_empty() {
        if status == "ok" {
            status = "warn";
        }
        let shown: Vec<String> = coverage
            .gaps
            .iter()
            .take(3)
            .map(|g| format!("{} → {} ({} days)", g.after, g.before, g.days))
            .collect();
        checks.push((
            "warn".into(),
            format!(
                "{} gap{} longer than the series' frequency explains: {}{}. Values are carried forward; no return is created on those days.",
                coverage.gaps.len(),
                if coverage.gaps.len() == 1 { "" } else { "s" },
                shown.join(", "),
                if coverage.gaps.len() > 3 { ", …" } else { "" },
            ),
        ));
    }

    // The range the file declares against the rows it actually holds.
    if let (Some(declared), Some(first), Some(last)) =
        (series.declared_range, coverage.first, coverage.last)
    {
        if first < declared.from || last > declared.to {
            if status == "ok" {
                status = "warn";
            }
            checks.push((
                "warn".into(),
                format!(
                    "The file says it covers {} → {} but holds rows from {} to {}.",
                    declared.from, declared.to, first, last
                ),
            ));
        }
    }

    // What the numbers themselves say: an unrecorded split, a move worth a
    // second look, a date the file gives two values for. `xfina` checks a file
    // against what it declares; this checks the series against what a backtest
    // can use. See checks.rs for why a split matters so much here.
    for finding in checks::jumps(series, headline) {
        if finding.level == "err" {
            status = "err";
        } else if status == "ok" {
            status = "warn";
        }
        checks.push((finding.level.into(), finding.message));
    }

    if checks.is_empty() {
        checks.push((
            "ok".into(),
            format!(
                "{} rows with a value, {} to {}. No unrecorded split, no implausible move, one value a day.",
                coverage.rows,
                coverage.first.map(|d| d.to_string()).unwrap_or_default(),
                coverage.last.map(|d| d.to_string()).unwrap_or_default(),
            ),
        ));
    }
    (status, checks)
}

/// One failed cross-check as a sentence, with the numbers it compared.
///
/// The parsers name their checks for machines (`distributions_match_ex_dividends`);
/// this is that name in words, with what the file declared against what the rows
/// came to, so the user can see how far out it is rather than being told only
/// that something did not add up.
fn describe_check(check: &xfina::models::validation::SummaryCheck) -> String {
    let name = check.name.replace('_', " ");
    let mut out = format!("{name}:");
    match (check.declared, check.delta) {
        (Some(declared), Some(delta)) => out.push_str(&format!(
            " the file says {declared}, its rows give {} ({delta} out).",
            check.computed
        )),
        (Some(declared), None) => {
            out.push_str(&format!(" the file says {declared}, its rows give {}.", check.computed))
        }
        (None, _) => out.push_str(&format!(" its rows give {}.", check.computed)),
    }
    if let Some(note) = &check.note {
        out.push_str(&format!(" ({note})"));
    }
    out
}

/// Reads one market data file and keeps the series, returning a handle to it
/// along with what the file turned out to be. Returns `{ error: { kind, message } }`
/// rather than throwing, so the caller branches on `kind`.
///
/// The reading is `files::read_series`, which knows nothing of WASM. All this
/// adds is the session store and the handle that names what went into it.
#[wasm_bindgen(js_name = readFile)]
pub fn read_file(bytes: &[u8], options: JsValue) -> Result<JsValue, JsValue> {
    let options: ReadOptions = from_js(options)?;

    let (series, report) = match files::read_series(bytes, &options) {
        Ok(read) => read,
        Err(ReadError { kind, message }) => {
            return to_js(&serde_json::json!({ "error": { "kind": kind, "message": message } }))
        }
    };

    let id = STORE.with(|store| {
        let mut store = store.borrow_mut();
        store.next += 1;
        let id = format!("s{}", store.next);
        store.series.insert(id.clone(), series);
        id
    });

    to_js(&serde_json::json!(files::FileReport { id, ..report }))
}

/// One row per contribution year, exactly as the Plan Investments step draws it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanRow {
    year: usize,
    /// `YYYY-MM` of the year's first contribution month.
    from: String,
    salary_year: f64,
    /// The month's share of it, before tax.
    salary: f64,
    /// The month's share of the year's income tax.
    tax: f64,
    rate: f64,
    monthly: f64,
    /// What is left to spend each month.
    spent: f64,
}

fn months_between(from: &str, to: &str) -> Result<usize, String> {
    let part = |m: &str, what: &str| -> Result<(i32, i32), String> {
        let year: i32 = m.get(0..4).and_then(|y| y.parse().ok())
            .ok_or_else(|| format!("{what} '{m}' is not a YYYY-MM month."))?;
        let month: i32 = m.get(5..7).and_then(|x| x.parse().ok())
            .ok_or_else(|| format!("{what} '{m}' is not a YYYY-MM month."))?;
        Ok((year, month))
    };
    let (y0, m0) = part(from, "Contribution start")?;
    let (y1, m1) = part(to, "Contribution end")?;
    Ok((((y1 - y0) * 12 + m1 - m0 + 1).max(1)) as usize)
}

/// The contribution plan, worked out the way a run works it out.
///
/// The page drew this with its own copy of the salary curves and the tax slabs, which meant
/// two implementations of one set of rules and a fixture to stop them drifting. There is one
/// now, and this is how the page reaches it.
#[wasm_bindgen(js_name = planRows)]
pub fn plan_rows(plan: JsValue) -> Result<JsValue, JsValue> {
    let p: portfolio::model::PlanRequest = from_js(plan)?;
    let months = months_between(&p.start_month, &p.end_month).map_err(|e| JsValue::from_str(&e))?;
    let built = portfolio::plan::Plan::build(&p, months);
    let (y0, m0) = (
        p.start_month[0..4].parse::<i32>().unwrap_or(0),
        p.start_month[5..7].parse::<i32>().unwrap_or(1),
    );

    let rows: Vec<PlanRow> = built
        .years
        .iter()
        .enumerate()
        .map(|(y, row)| {
            let first = m0 - 1 + 12 * y as i32;
            PlanRow {
                year: y,
                from: format!("{}-{:02}", y0 + first / 12, first % 12 + 1),
                salary_year: row.salary_year,
                salary: row.salary_year / 12.0,
                tax: row.tax_year / 12.0,
                rate: row.rate,
                monthly: row.monthly,
                spent: (row.salary_year - row.tax_year) / 12.0 - row.monthly,
            }
        })
        .collect();
    to_js(&serde_json::json!(rows))
}

/// The salary the plan ends at, and the growth that gets it there: one of the two is entered
/// and the other follows, which is why it is worked out rather than read.
#[wasm_bindgen(js_name = salarySpan)]
pub fn salary_span(plan: JsValue) -> Result<JsValue, JsValue> {
    let p: portfolio::model::PlanRequest = from_js(plan)?;
    let months = months_between(&p.start_month, &p.end_month).map_err(|e| JsValue::from_str(&e))?;
    let built = portfolio::plan::Plan::build(&p, months);
    to_js(&serde_json::json!({ "end": built.salary_end, "growth": built.salary_growth }))
}

/// What a year's salary pays in income tax, under the current year's rules.
#[wasm_bindgen(js_name = incomeTax)]
pub fn income_tax(salary_year: f64) -> f64 {
    portfolio::tax::income_tax(salary_year)
}

/// Which tax class a holding is in. `listing` may be empty where it is not known.
#[wasm_bindgen(js_name = taxClass)]
pub fn tax_class(cls: &str, region: &str, vehicle: &str, listing: &str) -> String {
    let listing = if listing.is_empty() { None } else { Some(listing) };
    portfolio::tax::class_of(cls, region, vehicle, listing).to_string()
}

/// Every tax class and what it means, for the assumptions panel.
#[wasm_bindgen(js_name = taxClassLabels)]
pub fn tax_class_labels() -> Result<JsValue, JsValue> {
    let map: std::collections::BTreeMap<&str, &str> =
        portfolio::tax::class_labels().into_iter().collect();
    to_js(&serde_json::json!(map))
}

/// Forgets one imported file.
/// The stitched series a set of files makes, as `date,value` CSV.
///
/// One series, not one file: the pieces are put together exactly as a run puts
/// them together -- the publisher's adjusted twin taken over its headline where
/// it prints one, a polled day reduced to its last reading, a later file
/// winning a date an earlier one also carries (see `data::Daily::stitch`). So
/// what a chart of this shows is what a backtest would read, rather than a
/// separate reading of the same files.
#[wasm_bindgen(js_name = seriesCsv)]
pub fn series_csv(ids: Vec<String>) -> Result<String, JsValue> {
    STORE.with(|store| {
        let store = store.borrow();
        let parts: Vec<&xfina::models::PriceSeries> = ids
            .iter()
            .map(|id| {
                store
                    .series
                    .get(id)
                    .ok_or_else(|| JsValue::from_str(&format!("No file {id} is loaded.")))
            })
            .collect::<Result<_, _>>()?;
        let daily = data::Daily::stitch(&parts);
        let mut out = String::from("date,value\n");
        for (date, value) in &daily.0 {
            out.push_str(&format!("{},{}\n", data::iso(*date), value));
        }
        Ok(out)
    })
}

#[wasm_bindgen(js_name = dropFile)]
pub fn drop_file(id: &str) {
    STORE.with(|store| {
        store.borrow_mut().series.remove(id);
    });
}

/// Forgets every imported file, for a page that is starting over.
#[wasm_bindgen(js_name = clearFiles)]
pub fn clear_files() {
    STORE.with(|store| {
        let mut store = store.borrow_mut();
        store.series.clear();
    });
}

/// One imported file as CSV, in Tiingo's column layout -- `xfina`'s own
/// rendering, so every Xfina surface writes the same file.
#[wasm_bindgen(js_name = fileCsv)]
pub fn file_csv(id: &str) -> Result<String, JsValue> {
    STORE.with(|store| {
        store
            .borrow()
            .series
            .get(id)
            .map(|s| s.to_csv())
            .ok_or_else(|| JsValue::from_str(&format!("No file {id} is loaded.")))
    })
}

// -----------------------------------------------------------------------------
// Running a backtest
// -----------------------------------------------------------------------------

/// Runs the backtest over the imported files.
///
/// Returns `{ error: { kind: "invalid_request", message } }` for a request the
/// data cannot answer -- an asset whose series starts after the run, a dollar
/// asset with no USD/INR series -- because those are things for the page to
/// say, not throw.
#[wasm_bindgen]
pub fn run(request: JsValue) -> Result<JsValue, JsValue> {
    let request: RunRequest = from_js(request)?;
    STORE.with(|store| {
        let store = store.borrow();
        match portfolio::run(&request, &*store) {
            Ok(result) => to_js(&serde_json::json!(result)),
            Err(message) => to_js(&serde_json::json!({
                "error": { "kind": "invalid_request", "message": message }
            })),
        }
    })
}

/// Every market data format this build can read, so the page builds its list
/// from the module rather than from a copy that drifts.
#[wasm_bindgen]
pub fn formats() -> Result<JsValue, JsValue> {
    to_js(&serde_json::json!(xfina::formats()))
}

/// How this module reads and checks a file.
///
/// A caller keeps what a parse said so it can draw a table without loading a
/// megabyte of WebAssembly, and that cache has to be invalidated when a file
/// would be read or checked differently. The crate's own version does not
/// change on a rebuild, so this does the job instead.
///
/// **Bump it whenever a file would come back different**: a new or changed
/// parser, a different column chosen as the value, a new check, a changed
/// threshold. Never for a change that only affects running a backtest.
pub const PARSER_REVISION: u32 = 4;

/// The versions actually running: this module, and the two libraries it
/// composes.
#[wasm_bindgen]
pub fn version() -> Result<JsValue, JsValue> {
    to_js(&serde_json::json!({
        "engine": env!("CARGO_PKG_VERSION"),
        "parserRevision": PARSER_REVISION,
        "xfina": xfina::version(),
        // Until xfina-dev/xfingine#15 lands, the portfolio simulation is this
        // crate's own stand-in behind the same boundary; the page says so.
        "xfingine": option_env!("XFINGINE_VERSION").unwrap_or("0.1.1"),
        "engineApi": "shim",
    }))
}

// -----------------------------------------------------------------------------
// Plumbing
// -----------------------------------------------------------------------------

fn from_js<T: serde::de::DeserializeOwned>(value: JsValue) -> Result<T, JsValue> {
    if value.is_undefined() || value.is_null() {
        return serde_json::from_str("{}")
            .map_err(|e| JsValue::from_str(&format!("Invalid request: {e}")));
    }
    serde_wasm_bindgen::from_value(value)
        .map_err(|e| JsValue::from_str(&format!("Invalid request: {e}")))
}

fn to_js(value: &serde_json::Value) -> Result<JsValue, JsValue> {
    // json_compatible, not the default: serde-wasm-bindgen otherwise turns
    // every map into a JS `Map`, which reads as an empty object to anything
    // expecting plain JSON.
    let serializer = serde_wasm_bindgen::Serializer::json_compatible();
    value
        .serialize(&serializer)
        .map_err(|e| JsValue::from_str(&format!("Serialization error: {e}")))
}

/// Reads a reference series -- USD/INR, a price index -- as Xfina Data
/// publishes it. The page used to parse these itself; the CLI needs the same
/// reading, and two readings of one file format is one too many.
#[wasm_bindgen(js_name = parsePoints)]
pub fn parse_points(text: &str) -> Result<JsValue, JsValue> {
    to_js(&serde_json::json!(files::parse_points(text)))
}
