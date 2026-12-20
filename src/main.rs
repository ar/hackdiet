mod chart;
mod log;
mod stats;

use chrono::{Datelike, Local, Months, NaiveDate};
use fs2::FileExt;
use std::{env, error::Error, fs::OpenOptions, io::IsTerminal, path::PathBuf};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const HELP: &str = "hackdiet — daily weight in kilograms, stored in Markdown

Usage:
  hackdiet 83.5 [note words...]   Record today's weight, replacing today's entry
  hackdiet                      Show the latest seven calendar days
  hackdiet this [N]              Current month and N−1 preceding months
  hackdiet last [N]              N complete months before this month
  hackdiet exercise 300 [note...] Append a workout with estimated active kcal
  hackdiet metric define CODE MIN MAX NAME   Define a scale with integer bounds
  hackdiet metric CODE VALUE [note...]       Record or replace a daily rating (e.g. 4 or 13:8)
  hackdiet metric CODE:VALUE [CODE:VALUE...] Record several ratings for one day
  hackdiet event LABEL                       Mark a dated event on the chart
  hackdiet height 171            Save height in centimeters for BMI

Options (before the weight/note, or with a viewing command):
  --file PATH                   Log file (default: HACKDIET_FILE or ./hackdiet.md)
  --date DATE                   Record for YYYY-MM-DD or yesterday
  --png PATH                    Also export the chart as PNG
  --no-graph                    Only print the summary
  --kitty                       Force Kitty graphics on a terminal
  -h, --help                    Show this help

Ghostty and Kitty display the graph inline. Other terminals show a small table.
Redirected output is plain text. Height is optional; weight logging works without it.";

#[derive(Debug)]
enum Action {
    Show(Option<(bool, u32)>),
    Record(f64, Option<String>),
    Height(f64),
    Exercise(log::Workout),
    Define(String, log::Metric),
    Ratings(Vec<RatingInput>),
    Event(String),
}

#[derive(Debug)]
struct RatingInput {
    code: String,
    value: String,
    note: Option<String>,
}

fn parse_ratings(args: &[String]) -> Result<Vec<RatingInput>> {
    let mut seen = std::collections::HashSet::new();
    let mut ratings = Vec::new();
    for arg in args {
        let (code, value) = arg
            .split_once(':')
            .filter(|(code, value)| !code.is_empty() && !value.is_empty())
            .ok_or_else(|| format!("Expected CODE:VALUE, got '{arg}'"))?;
        if !seen.insert(code) {
            return Err(format!("Duplicate metric code: {code}").into());
        }
        ratings.push(RatingInput {
            code: code.into(),
            value: value.into(),
            note: None,
        });
    }
    Ok(ratings)
}

struct Options {
    file: PathBuf,
    date: Option<NaiveDate>,
    png: Option<PathBuf>,
    no_graph: bool,
    kitty: bool,
    action: Action,
}

fn positive(s: &str, label: &str, max: f64) -> Result<f64> {
    let n: f64 = s.parse().map_err(|_| format!("Invalid {label}: {s}"))?;
    if !n.is_finite() || n <= 0.0 || n > max {
        return Err(format!("{label} must be greater than 0 and at most {max}").into());
    }
    Ok(n)
}

fn parse(args: Vec<String>) -> Result<Options> {
    let mut opt = Options {
        file: env::var_os("HACKDIET_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| "hackdiet.md".into()),
        date: None,
        png: None,
        no_graph: false,
        kitty: false,
        action: Action::Show(None),
    };
    let mut words = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--file" | "--date" | "--png" => {
                let flag = &args[i];
                i += 1;
                let value = args.get(i).ok_or_else(|| format!("{flag} needs a value"))?;
                match flag.as_str() {
                    "--file" => opt.file = value.into(),
                    "--png" => opt.png = Some(value.into()),
                    "--date" if value == "yesterday" => {
                        opt.date = Some(Local::now().date_naive().pred_opt().unwrap());
                    }
                    _ => opt.date = Some(NaiveDate::parse_from_str(value, "%Y-%m-%d")?),
                }
            }
            "--no-graph" => opt.no_graph = true,
            "--kitty" => opt.kitty = true,
            "metric" | "event" if words.is_empty() => {
                let rest = &args[i + 1..];
                if rest.iter().any(|s| s.chars().any(char::is_control)) {
                    return Err("Metric and event text must fit on one line".into());
                }
                opt.action = match (args[i].as_str(), rest) {
                    ("event", labels) if !labels.join(" ").trim().is_empty() => {
                        Action::Event(labels.join(" ").trim().into())
                    }
                    ("event", _) => return Err("Expected event LABEL".into()),
                    (_, [verb, code, min, max, name @ ..]) if verb == "define" => {
                        if opt.date.is_some() {
                            return Err("--date applies to observations and events".into());
                        }
                        Action::Define(
                            code.clone(),
                            log::Metric::new(code, &name.join(" "), min.parse()?, max.parse()?)?,
                        )
                    }
                    (_, [first, ..]) if first.contains(':') => Action::Ratings(parse_ratings(rest)?),
                    (_, [code, value, note @ ..]) if code != "define" => Action::Ratings(vec![RatingInput {
                        code: code.clone(),
                        value: value.clone(),
                        note: (!note.is_empty()).then(|| note.join(" ")),
                    }]),
                    _ => {
                        return Err(
                            "Expected metric define CODE MIN MAX NAME, metric CODE VALUE [note], or metric CODE:VALUE ..."
                                .into(),
                        )
                    }
                };
                return Ok(opt);
            }
            "exercise" if words.is_empty() => {
                let kcal = log::calories(
                    args.get(i + 1)
                        .ok_or("exercise requires estimated active kcal")?,
                )?;
                let note = args[i + 2..].join(" ");
                if note.chars().any(char::is_control) {
                    return Err("Descriptions cannot contain control characters".into());
                }
                opt.action = Action::Exercise(log::Workout { kcal, note });
                return Ok(opt);
            }
            s if words.is_empty() && s.parse::<f64>().is_ok() => {
                let weight = positive(s, "Weight in kilograms", 1000.0)?;
                let note = (i + 1 < args.len()).then(|| args[i + 1..].join(" "));
                if note
                    .as_ref()
                    .is_some_and(|s| s.chars().any(char::is_control))
                {
                    return Err("Notes cannot contain newlines or control characters".into());
                }
                opt.action = Action::Record(weight, note);
                return Ok(opt);
            }
            s if s.starts_with('-') => return Err(format!("Unknown option: {s}").into()),
            _ => words.push(args[i].clone()),
        }
        i += 1;
    }
    opt.action =
        match words.first().map(String::as_str) {
            None => Action::Show(None),
            Some("this" | "last") if words.len() <= 2 => {
                let n = words
                    .get(1)
                    .map(|v| v.parse::<u32>())
                    .transpose()?
                    .unwrap_or(1);
                if n == 0 || n > 1200 {
                    return Err("Month count must be between 1 and 1200".into());
                }
                Action::Show(Some((words[0] == "this", n)))
            }
            Some("height") if words.len() == 2 => {
                Action::Height(positive(&words[1], "Height in centimeters", 300.0)?)
            }
            _ => return Err(
                "Expected a weight, this [N], last [N], height CM, or exercise KCAL; see --help"
                    .into(),
            ),
        };
    if opt.date.is_some() {
        return Err("--date requires a weight, workout, rating or event".into());
    }
    if opt.no_graph && opt.png.is_some() {
        return Err("--png and --no-graph cannot be combined".into());
    }
    Ok(opt)
}

fn period(today: NaiveDate, selection: Option<(bool, u32)>) -> (NaiveDate, NaiveDate) {
    let first = today.with_day(1).unwrap();
    match selection {
        None => (today - chrono::Duration::days(6), today),
        Some((true, n)) => (first.checked_sub_months(Months::new(n - 1)).unwrap(), today),
        Some((false, n)) => (
            first.checked_sub_months(Months::new(n)).unwrap(),
            first.pred_opt().unwrap(),
        ),
    }
}

fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args
        .first()
        .is_some_and(|s| matches!(s.as_str(), "--help" | "-h"))
    {
        println!("{HELP}");
        return Ok(());
    }
    let opt = parse(args)?;
    if opt.no_graph && opt.png.is_some() {
        return Err("--png and --no-graph cannot be combined".into());
    }
    let today = Local::now().date_naive();
    let date = opt.date.unwrap_or(today);
    if date > today {
        return Err("Cannot record a future entry".into());
    }
    // Resolve existing symlinks so atomic replacement updates their target.
    let file = resolve_path(&opt.file)?;
    if let Some(png) = &opt.png {
        if resolve_path(png)? == file {
            return Err("PNG output cannot overwrite the weight log".into());
        }
    }
    let mutating = !matches!(opt.action, Action::Show(_));
    let _lock = if mutating {
        let name = file
            .file_name()
            .ok_or("Invalid log path")?
            .to_string_lossy();
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(file.with_file_name(format!(".{name}.lock")))?;
        lock.lock_exclusive()?;
        Some(lock)
    } else {
        None
    };
    let mut log = log::Log::read(&file)?;
    if log
        .entries
        .keys()
        .chain(log.workouts.keys())
        .chain(log.events.keys())
        .chain(log.metrics.values().flat_map(|m| m.ratings.keys()))
        .any(|d| *d > today)
    {
        return Err("The log contains a future entry; correct it before continuing".into());
    }
    // Keep the default view when it already includes the new rating.
    let view_date = if matches!(opt.action, Action::Ratings(_)) && date >= period(today, None).0 {
        today
    } else {
        date
    };
    let selection = match opt.action {
        Action::Record(weight, note) => {
            let replaced = log.entries.contains_key(&date);
            let note = note.unwrap_or_else(|| {
                log.entries
                    .get(&date)
                    .map(|e| e.note.clone())
                    .unwrap_or_default()
            });
            log.entries.insert(date, log::Entry { weight, note });
            log.save(&file)?;
            println!(
                "{} {date}: {weight:.2} kg.",
                if replaced { "Updated" } else { "Recorded" }
            );
            None
        }
        Action::Exercise(workout) => {
            let kcal = workout.kcal;
            log.record_workout(date, workout);
            log.save(&file)?;
            println!("Recorded workout on {date}: {kcal} active kcal.");
            None
        }
        Action::Define(code, metric) => {
            log.define_metric(code.clone(), metric)?;
            log.save(&file)?;
            println!("Defined metric {code}.");
            None
        }
        Action::Ratings(ratings) => {
            let mut messages = Vec::new();
            for RatingInput { code, value, note } in ratings {
                let metric = log.metrics.get_mut(&code).ok_or_else(|| {
                    format!("Unknown metric {code}. Use metric define CODE MIN MAX NAME first.")
                })?;
                let value = metric.parse_rating(&value)?;
                messages.push(format!("Recorded {code} on {date}: {value}."));
                let note = note
                    .or_else(|| metric.ratings.remove(&date).map(|(_, note)| note))
                    .unwrap_or_default();
                metric.ratings.insert(date, (value, note));
            }
            log.save(&file)?;
            for message in messages {
                println!("{message}");
            }
            None
        }
        Action::Event(label) => {
            log.record_event(date, label);
            log.save(&file)?;
            println!("Recorded event on {date}.");
            None
        }
        Action::Height(height) => {
            log.height = Some(height);
            log.save(&file)?;
            println!("Height saved: {height:.2} cm.");
            None
        }
        Action::Show(p) => p,
    };
    drop(_lock);
    let (start, end) = period(view_date, selection);
    let days = stats::days(&log.entries);
    let selected: Vec<_> = days
        .into_iter()
        .filter(|d| d.date >= start && d.date <= end)
        .collect();
    let exercise = stats::exercise_days(&log.workouts, start, end);
    let timeline = chart::Timeline::new(&log, start, end);
    let has_data = !timeline.groups.is_empty()
        || !timeline.events.is_empty()
        || !selected.is_empty()
        || !exercise.is_empty();
    let graphics = !opt.no_graph
        && has_data
        && std::io::stdout().is_terminal()
        && (opt.kitty || chart::supported());
    if !graphics {
        println!("{}", stats::period_label(start, end));
        stats::print_summary(&selected, log.height);
        for metrics in timeline.groups.values() {
            for (_, metric) in metrics {
                let (date, (value, _)) = metric.ratings.range(start..=end).next_back().unwrap();
                let changes = stats::metric_changes(metric, start, end);
                print!("{:<19} {} ({date})", metric.name, value);
                if !changes.is_empty() {
                    print!("  Change {}", changes.join(" / "));
                }
                println!();
            }
        }
        for (date, label) in &timeline.events {
            println!("{date}    {label}");
        }
        if !exercise.is_empty() {
            println!("{:<19} {}", "Exercise", stats::exercise_summary(&exercise));
        }
    }
    if !opt.no_graph && has_data {
        if graphics || opt.png.is_some() {
            let image = tempfile::Builder::new().suffix(".png").tempfile()?;
            let image_height =
                chart::render(image.path(), &selected, &exercise, &timeline, log.height)?;
            if let Some(path) = opt.png {
                let path = resolve_path(&path)?;
                let export = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
                std::fs::copy(image.path(), export.path())?;
                export.persist(&path)?;
                println!("Chart saved: {}", path.display());
            }
            if graphics {
                chart::display(&std::fs::read(image.path())?, image_height)?;
            }
        }
        if !graphics && !selected.is_empty() {
            println!("\nDate          Weight    Trend");
            for day in selected.iter().filter(|d| d.weight.is_some()) {
                println!(
                    "{}    {:6.2}   {:6.2}",
                    day.date,
                    day.weight.unwrap(),
                    day.trend
                );
            }
        }
    }
    Ok(())
}

fn resolve_path(path: &std::path::Path) -> Result<PathBuf> {
    if std::fs::symlink_metadata(path).is_ok() {
        return Ok(path.canonicalize()?);
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    Ok(parent
        .canonicalize()?
        .join(path.file_name().ok_or("Invalid file path")?))
}

fn main() {
    if let Err(e) = run() {
        eprintln!("hackdiet: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_periods_cross_years_and_leap_days() {
        let d = NaiveDate::from_ymd_opt(2024, 3, 2).unwrap();
        assert_eq!(period(d, None).0.to_string(), "2024-02-25");
        let (a, b) = period(d, Some((false, 3)));
        assert_eq!(
            (a.to_string(), b.to_string()),
            ("2023-12-01".into(), "2024-02-29".into())
        );
        assert_eq!(period(d, Some((true, 3))).0.to_string(), "2024-01-01");
    }
    #[test]
    fn cli_notes_are_literal_and_numbers_validated() {
        let p = parse(vec!["83.5".into(), "after".into(), "--run".into()]).unwrap();
        assert!(matches!(p.action, Action::Record(_, Some(s)) if s == "after --run"));
        for args in [
            vec!["NaN"],
            vec!["0"],
            vec!["-1"],
            vec!["last", "0"],
            vec!["last", "many"],
            vec!["height", "inf"],
            vec!["--file"],
        ] {
            assert!(parse(args.into_iter().map(String::from).collect()).is_err());
        }
    }
}
