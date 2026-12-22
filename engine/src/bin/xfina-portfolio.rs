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
use xfina_labs_engine::portfolio::{self, model::RunRequest, SeriesSource};

const USAGE: &str = "\
xfina-portfolio -- the Portfolio Engine, without a browser

  verify <dir>                     read every file in a directory and say what each one is
  run <request.json> [--data DIR]  run a backtest and print the result
      --json                       the whole result as JSON, as the page receives it
      --table                      a summary per strategy (the default)

A request names its files by id. The ids are paths relative to --data (default:
the request file's own directory), so a request is portable if its paths are.";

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
    let path = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .ok_or("run needs a request file.")?;
    let path = Path::new(path);
    let as_json = args.iter().any(|a| a == "--json");
    let data = match args.iter().position(|a| a == "--data") {
        Some(i) => PathBuf::from(args.get(i + 1).ok_or("--data needs a directory.")?),
        // A request with no --data reads its files beside itself, which makes a
        // request and its data one thing that can be moved together.
        None => path.parent().unwrap_or(Path::new(".")).to_path_buf(),
    };

    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let request: RunRequest =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;

    // Every file the request names, read once however many assets share it.
    let mut source = FileSource::default();
    // Only the assets name files. `fx` and `cpi` are carried in the request as
    // (date, value) pairs, exactly as the page sends them, so a dollar-quoted
    // asset needs its USD/INR pairs written into the request itself.
    let mut wanted: Vec<&String> = request.assets.iter().flat_map(|a| &a.files).collect();
    wanted.sort();
    wanted.dedup();
    for id in wanted {
        let (series, _) = read_one(&data.join(id))?;
        source.series.insert(id.clone(), series);
    }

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
