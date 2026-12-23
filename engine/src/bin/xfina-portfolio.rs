//! The Portfolio Engine from a terminal.
//!
//! Same engine as the page: this reads files with `files::read_series` and runs
//! them through `portfolio::run`, which is what the WASM module does. There is
//! no second implementation here and there must never be one. If a figure
//! differs between this and the browser, that is a bug in one of them, not a
//! difference of approach, and `run --json` exists partly so the two can be
//! compared byte for byte.
//!
//! What it is for: finding out how the engine reads a download, and what a plan
//! would have produced, without opening a browser and clicking through four
//! steps to get there.
//!
//! Built only with `--features cli`, so `wasm-pack` never drags it into the
//! module the page loads.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use xfina::models::PriceSeries;
use xfina_labs_engine::files::{self, ReadOptions};
use xfina_labs_engine::portfolio::{
    self,
    model::RunRequest,
    scenarios::{self, ScenarioRequest},
    SeriesSource,
};

const USAGE: &str = "\
xfina-portfolio -- the Portfolio Engine, without a browser

  verify <dir>                     read every file in a directory and say what each one is
  run <request.json> [--data DIR]  run a backtest and print the result
      --json                       the whole result as JSON, as the page receives it
      --table                      a summary per strategy (the default)
      --fx FILE                    a USD/INR series, for assets quoted in dollars
      --cpi FILE                   a price index, for the Real unit
  sweep <request.json> [--data DIR]  run many mixes over the same history
      --step N                     weights in steps of N% (default 10)
      --out FILE                   write the comparison as CSV (default: stdout)
      --fx FILE, --cpi FILE        as for `run`

A sweep file holding `base` and `scenarios` is run as written. One holding a
plain request has every mix in --step increments generated from its assets:
two assets in tens is 11 runs, three is 66, four is 286.

A request names its files by id. The ids are paths relative to --data (default:
the request file's own directory), so a request is portable if its paths are.

`fx` and `cpi` are carried in a request as (date, value) pairs, because the page
fetches them from Xfina Data rather than reading them as files. There is nothing
to fetch from a terminal, so --fx and --cpi read them from files instead. Without
--fx no asset quoted in dollars can run at all.";

/// The files a run reads, held by the id the request names them by.
#[derive(Default)]
struct FileSource {
    series: HashMap<String, PriceSeries>,
}

impl SeriesSource for FileSource {
    fn get(&self, id: &str) -> Option<&PriceSeries> {
        self.series.get(id)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("verify") => verify(&args[1..]),
        Some("run") => run(&args[1..]),
        Some("sweep") => sweep(&args[1..]),
        Some("-h") | Some("--help") | None => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some(other) => Err(format!("Unknown command '{other}'.\n\n{USAGE}")),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// Every file under a directory, in a stable order so two runs of this can be
/// compared. Hidden files and directories are skipped: a `.DS_Store` is not a
/// failed download, and saying so for every folder would bury what is.
fn files_under(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let entries = std::fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("{}: {e}", d.display()))?;
            let path = entry.path();
            let hidden = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('.'));
            if hidden {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

fn read_one(path: &Path) -> Result<(PriceSeries, files::FileReport), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let modified = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64);
    let options = ReadOptions {
        filename: path.file_name().and_then(|n| n.to_str()).map(String::from),
        modified_timestamp: modified,
        as_format: None,
    };
    // The path, not just the kind: a run naming fifty files that stops on one of
    // them is no use at all unless it says which one.
    files::read_series(&bytes, &options)
        .map_err(|e| format!("{}: {}: {}", path.display(), e.kind, e.message))
}

/// Reads every file in a directory and reports what each turned out to be. This
/// is the Series screen's own judgement, which until now could only be had by
/// importing the files into a browser one at a time.
fn verify(args: &[String]) -> Result<(), String> {
    let dir = args.first().ok_or("verify needs a directory.")?;
    let paths = files_under(Path::new(dir))?;

    let (mut ok, mut warn, mut err, mut unread) = (0, 0, 0, 0);
    for path in &paths {
        let shown = path.strip_prefix(dir).unwrap_or(path).display().to_string();
        match read_one(path) {
            Ok((_, r)) => {
                match r.status.as_str() {
                    "ok" => ok += 1,
                    "warn" => warn += 1,
                    _ => err += 1,
                }
                println!(
                    "{:<5} {:<58} {:<22} {} to {} ({} rows)",
                    r.status,
                    shown.chars().take(58).collect::<String>(),
                    r.name.or(r.code).unwrap_or_else(|| r.publisher.clone()),
                    r.from.as_deref().unwrap_or("?"),
                    r.to.as_deref().unwrap_or("?"),
                    r.rows,
                );
                for (level, sentence) in r.checks.iter().filter(|(l, _)| l != "ok") {
                    println!("        {level}: {sentence}");
                }
            }
            Err(message) => {
                unread += 1;
                println!("{:<5} {:<58} {message}", "-", shown);
            }
        }
    }
    println!("\n{} files: {ok} ok, {warn} with notes, {err} unusable, {unread} not price history", paths.len());
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    let path = positional(args).ok_or("run needs a request file.")?;
    let path = Path::new(path);
    let as_json = args.iter().any(|a| a == "--json");

    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut request: RunRequest =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    apply_reference(args, &mut request.fx, &mut request.cpi)?;

    let source = source_for(&request, args, path)?;
    let out = portfolio::run(&request, &source)?;

    if as_json {
        println!(
            "{}",
            serde_json::to_string(&out).map_err(|e| e.to_string())?
        );
        return Ok(());
    }

    println!(
        "{} to {}, {} months, inflation {:.2}% a year ({})",
        out.start,
        out.end,
        out.months,
        out.inflation * 100.0,
        out.inflation_from,
    );
    println!(
        "\n{:<34} {:>14} {:>14} {:>8} {:>8} {:>8} {:>8} {:>7}",
        "strategy", "final", "post tax", "XIRR", "CAGR", "drift", "worst", "trades",
    );
    for r in &out.results {
        println!(
            "{:<34} {:>14} {:>14} {:>7.2}% {:>7.2}% {:>7.2}% {:>7.2}% {:>7}",
            r.name.chars().take(34).collect::<String>(),
            rupees(r.r#final),
            rupees(r.post_tax),
            r.xirr * 100.0,
            r.twr * 100.0,
            r.drift_avg * 100.0,
            r.drift_max * 100.0,
            r.trades,
        );
    }
    Ok(())
}

/// Every file a request names, read once however many assets or scenarios share
/// it. A sweep of three hundred runs reads each file exactly as a single run
/// does, which is also what makes the two comparable.
fn source_for(request: &RunRequest, args: &[String], path: &Path) -> Result<FileSource, String> {
    let data = match args.iter().position(|a| a == "--data") {
        Some(i) => PathBuf::from(args.get(i + 1).ok_or("--data needs a directory.")?),
        // A request with no --data reads its files beside itself, which makes a
        // request and its data one thing that can be moved together.
        None => path.parent().unwrap_or(Path::new(".")).to_path_buf(),
    };
    // Only the assets name files. `fx` and `cpi` are carried in the request as
    // (date, value) pairs, exactly as the page sends them, so a dollar-quoted
    // asset needs its USD/INR pairs written into the request itself.
    let mut wanted: Vec<&String> = request.assets.iter().flat_map(|a| &a.files).collect();
    wanted.sort();
    wanted.dedup();

    let mut source = FileSource::default();
    for id in wanted {
        let (series, _) = read_one(&data.join(id))?;
        source.series.insert(id.clone(), series);
    }
    Ok(source)
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1))
}

/// Flags that are followed by a value, so that the value is not mistaken for
/// the request file.
const TAKES_VALUE: [&str; 5] = ["--data", "--fx", "--cpi", "--step", "--out"];

/// The first argument that is neither a flag nor a flag's value.
///
/// `--data DIR` ahead of the request file used to make the directory the
/// request: the old reading took the first argument not starting with `--`,
/// and a flag's value does not start with `--` either.
fn positional(args: &[String]) -> Option<&String> {
    let mut skip = false;
    for a in args {
        if std::mem::take(&mut skip) {
            continue;
        }
        if a.starts_with("--") {
            skip = TAKES_VALUE.contains(&a.as_str());
            continue;
        }
        return Some(a);
    }
    None
}

/// A reference series read from a file as the (date, value) pairs a request
/// carries: USD/INR to turn dollars into rupees, or a price index for the Real
/// unit. Stitched the same way an asset's files are, so a reference split over
/// several files works like any other series.
fn reference_pairs(path: &str) -> Result<Vec<(String, f64)>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let points = files::parse_points(&text);
    if points.is_empty() {
        return Err(format!(
            "{path}: no dated values in it. A reference series is a CSV with a `date` or `month` column."
        ));
    }
    Ok(points)
}

/// Fills a request's `fx` and `cpi` from `--fx` and `--cpi`, replacing whatever
/// the file carried. A request exported from the page already has them.
fn apply_reference(
    args: &[String],
    fx: &mut Vec<(String, f64)>,
    cpi: &mut Vec<(String, f64)>,
) -> Result<(), String> {
    if let Some(path) = flag(args, "--fx") {
        *fx = reference_pairs(path)?;
    }
    if let Some(path) = flag(args, "--cpi") {
        *cpi = reference_pairs(path)?;
    }
    Ok(())
}

/// Many mixes over one history.
///
/// The file is either a scenario request, written out by hand, or a plain run
/// request whose assets a grid is generated over. The second is the one worth
/// having: it turns "how do these behave together" into every mix at a given
/// coarseness, which is not a question anybody answers by hand.
fn sweep(args: &[String]) -> Result<(), String> {
    let path = positional(args).ok_or("sweep needs a request file.")?;
    let path = Path::new(path);
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let raw: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;

    let mut request: ScenarioRequest = if raw.get("base").is_some() {
        serde_json::from_value(raw).map_err(|e| format!("{}: {e}", path.display()))?
    } else {
        let base: RunRequest =
            serde_json::from_value(raw).map_err(|e| format!("{}: {e}", path.display()))?;
        let step: u32 = match flag(args, "--step") {
            Some(v) => v.parse().map_err(|_| format!("--step {v} is not a number."))?,
            None => 10,
        };
        let names: Vec<String> = base.assets.iter().map(|a| a.name.clone()).collect();
        let keys: Vec<String> = base
            .assets
            .iter()
            .map(|a| a.id.clone().unwrap_or_else(|| a.name.clone()))
            .collect();
        let scenarios = scenarios::allocation_grid(names.len(), step)?
            .into_iter()
            .map(|mix| scenarios::Scenario {
                name: scenarios::grid_name(&names, &mix),
                allocation: Some(keys.iter().cloned().zip(mix).collect()),
                strategies: None,
                plan: None,
            })
            .collect();
        ScenarioRequest { base, scenarios }
    };

    apply_reference(args, &mut request.base.fx, &mut request.base.cpi)?;

    let source = source_for(&request.base, args, path)?;
    eprintln!(
        "{} scenarios x {} strategies ...",
        request.scenarios.len().max(1),
        request.base.strategies.len(),
    );
    let out = scenarios::compute_scenarios(&request, &source)?;

    let mut csv = String::new();
    csv.push_str("scenario,strategy,");
    for name in &out.assets {
        csv.push_str(&format!("{},", csv_field(name)));
    }
    csv.push_str("final,postTax,invested,xirr,twr,vol,mdd,sharpe,driftAvg,driftMax,taxesPaid,turnover,trades\n");
    for r in &out.comparison {
        csv.push_str(&format!("{},{},", csv_field(&r.scenario), csv_field(&r.strategy)));
        for w in &r.allocation {
            csv.push_str(&format!("{w},"));
        }
        csv.push_str(&format!(
            "{:.2},{:.2},{:.2},{:.6},{:.6},{:.6},{:.6},{:.4},{:.6},{:.6},{:.2},{:.6},{}\n",
            r.r#final, r.post_tax, r.invested, r.xirr, r.twr, r.vol, r.mdd, r.sharpe,
            r.drift_avg, r.drift_max, r.taxes_paid, r.turnover, r.trades,
        ));
    }

    match flag(args, "--out") {
        Some(out_path) => {
            std::fs::write(out_path, &csv).map_err(|e| format!("{out_path}: {e}"))?;
            eprintln!("{} rows written to {out_path}", out.comparison.len());
        }
        None => print!("{csv}"),
    }
    Ok(())
}

/// A field that may hold a comma, since an asset mix's name is full of them.
fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Indian digit grouping, because every figure this prints is in rupees and
/// `1,23,45,678` is the only form that reads at a glance here.
fn rupees(v: f64) -> String {
    let n = v.round().abs() as u64;
    let s = n.to_string();
    let grouped = if s.len() <= 3 {
        s
    } else {
        let (head, tail) = s.split_at(s.len() - 3);
        let mut parts: Vec<String> = Vec::new();
        let head: Vec<char> = head.chars().collect();
        let mut i = head.len();
        while i > 2 {
            parts.push(head[i - 2..i].iter().collect());
            i -= 2;
        }
        if i > 0 {
            parts.push(head[..i].iter().collect());
        }
        parts.reverse();
        format!("{},{tail}", parts.join(","))
    };
    if v < 0.0 {
        format!("-{grouped}")
    } else {
        grouped
    }
}

#[cfg(test)]
mod tests {
    use super::rupees;

    /// Indian grouping is not thousands: the first break is three digits, every
    /// break after it is two. A crore is where a western grouping would have
    /// gone wrong twice over.
    #[test]
    fn rupees_group_the_indian_way() {
        assert_eq!(rupees(0.0), "0");
        assert_eq!(rupees(999.0), "999");
        assert_eq!(rupees(1_000.0), "1,000");
        assert_eq!(rupees(1_00_000.0), "1,00,000");
        assert_eq!(rupees(12_34_56_789.0), "12,34,56,789");
        assert_eq!(rupees(-1_00_000.0), "-1,00,000");
    }
}
