//! Reading one market data file into a price series.
//!
//! This is the work `readFile` does, with nothing of WebAssembly in it. It was
//! inside the binding, which meant the only way to find out how this engine
//! reads a publisher's download was to open a browser and import it. Reading a
//! file is not a browser's job, so it lives here and the binding is a shim over
//! it: the page and the command-line tool now read a file the same way, by
//! calling the same function, rather than by two paths that have to be kept in
//! step.
//!
//! What is deliberately *not* here is where the series goes afterwards. The
//! WASM module keeps it in a thread-local store and hands back a handle, so a
//! twenty-year history crosses the boundary once; the CLI holds its own map
//! keyed by path. Those are different answers to the same question and neither
//! belongs to the reading.

use serde::{Deserialize, Serialize};
use xfina::models::{ParseRequest, PriceSeries};

use crate::{assess, data};

/// How to read a file: what it is called, when it was last written, and the
/// format to read it as if the caller already knows.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReadOptions {
    pub filename: Option<String>,
    pub modified_timestamp: Option<i64>,
    /// Read as this `xfina` format instead of detecting one.
    #[serde(rename = "as")]
    pub as_format: Option<String>,
}

/// What one imported file turned out to be, in the terms Select Assets shows.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileReport {
    /// The handle a run refers to this series by. Empty until whoever stored
    /// the series says what they are calling it.
    pub id: String,
    pub filename: Option<String>,
    /// The `xfina` format id, e.g. `md-nse-indices`.
    pub source: String,
    /// The publisher, as `xfina` names it.
    pub publisher: String,
    /// The exchange symbol, ticker, index name or fund name in the file.
    pub code: Option<String>,
    pub name: Option<String>,
    /// `index`, `etf`, `mutual_fund`, `listed_security`, `commodity_spot`.
    pub kind: Option<String>,
    /// ISO 4217, or absent. Several publishers quote more than one market and
    /// print no currency at all (Tiingo, WSJ, Yahoo), and a guess here would be
    /// a guess the caller could not see: the page infers one from the asset the
    /// file matched and says that it did.
    pub currency: Option<String>,
    /// The column that is this series' value, and what it means.
    pub headline: String,
    pub basis: String,
    /// `Total return` where the headline column includes income, `Price only`
    /// where it does not.
    pub ret: String,
    pub frequency: String,
    /// From the rows themselves, never from the filename.
    pub from: Option<String>,
    pub to: Option<String>,
    pub rows: usize,
    /// `ok`, `warn` or `err`, as the file's row in Select Assets colours it.
    pub status: String,
    /// `[level, sentence]`, the page's own shape.
    pub checks: Vec<(String, String)>,
}

/// Why a file could not be read. The `kind` is what callers branch on, and it
/// is `xfina`'s own error kind where the parse failed, so the page's existing
/// handling of these is unchanged.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadError {
    pub kind: String,
    pub message: String,
}

/// Reads one market data file: AMFI NAV history, an NSE index or security
/// archive, MCX spot, an iShares or SPDR sheet, Tiingo, WSJ, MSCI, Nasdaq or
/// Yahoo.
///
/// Returns the series itself along with the report, because the two callers
/// want different things: the WASM module keeps the series and returns only the
/// report, while the CLI prints the report and keeps the series to run on.
pub fn read_series(
    bytes: &[u8],
    options: &ReadOptions,
) -> Result<(PriceSeries, FileReport), ReadError> {
    let format = match options.as_format.as_deref() {
        None => None,
        Some(id) => Some(xfina::detect::Format::from_id(id).ok_or_else(|| ReadError {
            kind: "unknown-format".into(),
            message: format!("Unknown format '{id}'"),
        })?),
    };

    let request = ParseRequest::new(bytes)
        .with_filename(options.filename.as_deref())
        .with_modified_timestamp(options.modified_timestamp)
        .with_format(format);

    let statement = xfina::parse(request).map_err(|e| ReadError {
        kind: e.kind().to_string(),
        message: e.to_string(),
    })?;

    // A file can parse perfectly and still be the wrong kind of document: a
    // bank statement is not price history, and saying so plainly is more use
    // than a parse error would have been.
    let series = statement.data.series().cloned().ok_or_else(|| ReadError {
        kind: "unsupported".into(),
        message: format!(
            "{} is a {} statement, not price history. The Portfolio Engine reads published price, NAV and index history.",
            options.filename.clone().unwrap_or_else(|| "This file".into()),
            statement.institution(),
        ),
    })?;

    let (status, checks) = assess(&series, &statement.validation);
    let headline = data::value_field(&series);
    let coverage = series.coverage();

    let report = FileReport {
        // Filled by whoever stores the series: this function does not store it.
        id: String::new(),
        filename: options.filename.clone(),
        source: statement.format.id().to_string(),
        publisher: statement.institution().to_string(),
        code: series.code.clone(),
        name: series.name.clone(),
        kind: series
            .kind
            .and_then(|k| serde_json::to_value(k).ok())
            .and_then(|v| v.as_str().map(|s| s.to_string())),
        currency: series.currency.clone(),
        headline: headline.as_str().to_string(),
        basis: data::basis_of(headline).to_string(),
        ret: if data::includes_income(headline) {
            "Total return".to_string()
        } else {
            "Price only".to_string()
        },
        frequency: serde_json::to_value(series.frequency)
            .ok()
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_else(|| "irregular".into()),
        from: coverage.first.map(|d| d.to_string()),
        to: coverage.last.map(|d| d.to_string()),
        rows: coverage.rows,
        status: status.to_string(),
        checks,
    };

    Ok((series, report))
}
