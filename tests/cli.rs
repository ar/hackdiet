use chrono::{Duration, Local};
use std::{
    fs,
    process::{Command, Output},
};

fn run(dir: &std::path::Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hackdiet"))
        .current_dir(dir)
        .env_remove("HACKDIET_FILE")
        .env("TERM_PROGRAM", "ghostty")
        .args(args)
        .output()
        .unwrap()
}

fn ok(dir: &std::path::Path, args: &[&str]) -> String {
    let output = run(dir, args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        !text.contains('\x1b'),
        "redirected output must be plain text"
    );
    text
}

#[test]
fn daily_workflow_updates_in_place_and_recomputes_history() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    ok(dir, &["--no-graph", "height", "171"]);
    let yesterday = (Local::now().date_naive() - Duration::days(1)).to_string();
    ok(
        dir,
        &["--no-graph", "--date", "yesterday", "84", "first | note"],
    );
    let text = ok(dir, &["--no-graph", "83.5", "after a walk"]);
    assert!(text.contains("Weekly loss         0.35 kg/week"));
    assert!(text.contains("Estimated deficit   386 kcal/day"));
    assert!(text.contains("BMI                 "));
    let text = ok(dir, &["--no-graph", "83.0"]);
    assert!(text.contains("Updated"));
    assert!(text.contains("Estimated deficit   772 kcal/day"));
    let log = fs::read_to_string(dir.join("hackdiet.md")).unwrap();
    assert_eq!(log.lines().filter(|l| l.starts_with("| 20")).count(), 2);
    assert!(log.contains(&format!("| {yesterday} |")));
    assert!(log.contains("after a walk"));
    assert!(log.contains("first \\| note"));
    ok(dir, &["--no-graph", "83.0", ""]);
    assert!(!fs::read_to_string(dir.join("hackdiet.md"))
        .unwrap()
        .contains("after a walk"));
    let before = fs::read(dir.join("hackdiet.md")).unwrap();
    assert!(!run(dir, &["NaN"]).status.success());
    assert_eq!(fs::read(dir.join("hackdiet.md")).unwrap(), before);
}

#[test]
fn png_export_and_single_entry_work_without_a_terminal() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let text = ok(dir, &["--png", "chart.png", "83.5"]);
    assert!(text.contains("At least two weigh-ins"));
    let png = fs::read(dir.join("chart.png")).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 1200);
    assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 600);
    ok(dir, &["--no-graph", "height", "171"]);
    ok(dir, &["--png", "bmi.png"]);
    let bmi_png = fs::read(dir.join("bmi.png")).unwrap();
    assert_ne!(png, bmi_png, "saved height should add the BMI axis");
    let before = fs::read(dir.join("hackdiet.md")).unwrap();
    assert!(!run(dir, &["--png", "./hackdiet.md"]).status.success());
    assert_eq!(fs::read(dir.join("hackdiet.md")).unwrap(), before);
}

#[test]
fn refuses_output_alias_before_creating_log_and_leaves_bad_files_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    assert!(!run(dir, &["--png", "./hackdiet.md", "83.5"])
        .status
        .success());
    assert!(!dir.join("hackdiet.md").exists());
    let bad = "# Notes\n\n| Date | Weight (kg) | Note |\n|---|---|---|\n| oops | 80 | |\n";
    fs::write(dir.join("hackdiet.md"), bad).unwrap();
    assert!(!run(dir, &["83.5"]).status.success());
    assert_eq!(fs::read_to_string(dir.join("hackdiet.md")).unwrap(), bad);
}

#[test]
fn read_only_empty_log_does_not_create_files() {
    let dir = tempfile::tempdir().unwrap();
    assert!(ok(dir.path(), &[]).contains("No weight entries"));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn workouts_append_independently_of_weight_and_render_in_both_views() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let text = ok(
        dir,
        &["--png", "exercise.png", "exercise", "300", r"gym | A\B"],
    );
    assert!(text.contains("No weight entries"));
    assert!(text.contains("1 workout · 300 kcal logged · 43 kcal/day"));
    assert!(dir.join("exercise.png").exists());

    let yesterday = (Local::now().date_naive() - Duration::days(1)).to_string();
    ok(dir, &["--date", &yesterday, "84"]);
    let baseline = ok(dir, &["83"]);
    let deficit = baseline
        .lines()
        .find(|s| s.starts_with("Estimated deficit"))
        .unwrap();
    let text = ok(
        dir,
        &["--png", "combined.png", "exercise", "600", "10k", "run"],
    );
    assert!(text.contains(deficit));
    assert!(text.contains("2 workouts · 900 kcal logged · 129 kcal/day"));
    let chart = fs::read(dir.join("combined.png")).unwrap();
    assert_eq!(u32::from_be_bytes(chart[20..24].try_into().unwrap()), 840);
    let log = fs::read_to_string(dir.join("hackdiet.md")).unwrap();
    assert!(log.contains(r"gym \| A\\B"));
    assert!(log.contains("10k run"));
    for kcal in ["0", "-1", "NaN", ""] {
        assert!(!run(dir, &["exercise", kcal]).status.success());
    }
    assert_eq!(log, fs::read_to_string(dir.join("hackdiet.md")).unwrap());
}

#[test]
fn multiple_values_share_a_metric_and_plot_independently() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    ok(
        dir,
        &["metric", "define", "bp", "0", "25", "Blood pressure"],
    );
    ok(
        dir,
        &["--date", "yesterday", "metric", "bp", "12.5:7.5", "morning"],
    );
    ok(dir, &["metric", "bp", "13:8"]);
    let summary = ok(dir, &["--png", "before.png"]);
    assert!(summary.contains("13:8"));
    assert_eq!(summary.matches("Blood pressure").count(), 1);

    assert!(summary.contains("Change +4.0% / +6.7%"));

    // Keep the latest reading unchanged.
    ok(dir, &["--date", "yesterday", "metric", "bp", "12.5:9"]);
    let updated = ok(dir, &["--png", "after.png"]);
    assert!(updated.contains("Change +4.0% / -11.1%"));
    assert_ne!(
        fs::read(dir.join("before.png")).unwrap(),
        fs::read(dir.join("after.png")).unwrap()
    );

    let file = dir.join("hackdiet.md");
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains("12.5:9"));
    assert!(saved.contains("morning"));
    for invalid in [
        "13", "13:8:4", ":8", "13:", "13::8", "13:NaN", "13:26", "-1:8",
    ] {
        assert!(!run(dir, &["metric", "bp", invalid]).status.success());
        assert_eq!(fs::read_to_string(&file).unwrap(), saved);
    }
    let corrupt = saved.replace("13:8", "13");
    fs::write(&file, &corrupt).unwrap();
    assert!(!run(dir, &["metric", "bp", "14:9"]).status.success());
    assert_eq!(fs::read_to_string(&file).unwrap(), corrupt);
}

#[test]
fn metric_changes_use_only_recorded_values_in_the_selected_week() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let today = Local::now().date_naive();
    ok(dir, &["metric", "define", "score", "-10", "10", "Score"]);
    for (days_ago, value) in [(8, "1:1:1"), (4, "0:-4:3")] {
        let date = (today - Duration::days(days_ago)).to_string();
        ok(dir, &["--date", &date, "metric", "score", value]);
    }
    assert!(!ok(dir, &[]).contains("Change"));
    let summary = ok(dir, &["--png", "scores.png", "metric", "score", "2:-2:3"]);
    assert!(summary.contains("Change N/A / +50.0% / 0.0%"));
    let log = fs::read_to_string(dir.join("hackdiet.md")).unwrap();
    assert!(!log.contains(&(today - Duration::days(2)).to_string()));
}

#[test]
fn decimal_metrics_roundtrip_and_plot_without_truncation() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    ok(dir, &["metric", "define", "score", "-10", "10", "Score"]);
    let yesterday = (Local::now().date_naive() - Duration::days(1)).to_string();
    ok(dir, &["--date", &yesterday, "metric", "score", "-1.2345"]);
    ok(dir, &["metric", "score", "2.123456789012345", "keep note"]);
    let text = ok(dir, &["--png", "decimal.png"]);
    assert!(text.contains("2.123456789012345"));
    let decimal_png = fs::read(dir.join("decimal.png")).unwrap();
    ok(dir, &["--png", "integer.png", "metric", "score", "2"]);
    assert_ne!(decimal_png, fs::read(dir.join("integer.png")).unwrap());
    ok(dir, &["metric", "score", "2.123456789012345"]);

    let file = dir.join("hackdiet.md");
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains("-1.2345"));
    assert!(saved.contains("2.123456789012345"));
    assert!(saved.contains("keep note"));
    let table = saved.split("## Metric:").nth(1).unwrap();
    let widths: Vec<_> = table
        .lines()
        .filter(|l| l.starts_with('|'))
        .map(str::len)
        .collect();
    assert!(widths.windows(2).all(|w| w[0] == w[1]));
    for invalid in ["NaN", "inf", "-inf", "10.0001", "-10.0001"] {
        assert!(!run(dir, &["metric", "score", invalid]).status.success());
        assert_eq!(fs::read_to_string(&file).unwrap(), saved);
        let corrupt = saved.replace("2.123456789012345", invalid);
        fs::write(&file, &corrupt).unwrap();
        assert!(!run(dir, &["metric", "score", "1"]).status.success());
        assert_eq!(fs::read_to_string(&file).unwrap(), corrupt);
        fs::write(&file, &saved).unwrap();
    }
}

#[test]
fn weight_chart_shares_a_row_for_spaced_events_and_stacks_collisions() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let first = (Local::now().date_naive() - Duration::days(6)).to_string();
    let chart = || fs::read(dir.join("chart.png")).unwrap();
    let height = |png: &[u8]| u32::from_be_bytes(png[20..24].try_into().unwrap());

    ok(dir, &["height", "171"]);
    ok(dir, &["--png", "chart.png", "83.5"]);
    let plain = chart();
    ok(dir, &["--date", &first, "event", "Vacation"]);
    ok(dir, &["--png", "chart.png"]);
    let vacation = chart();
    assert!(vacation != plain);
    assert_eq!(height(&vacation), 600);

    ok(dir, &["--png", "chart.png", "event", "Home"]);
    assert_eq!(height(&chart()), 600);
    let long = "Café ".repeat(80);
    let text = ok(dir, &["--png", "chart.png", "event", long.trim()]);
    assert!(text.contains(long.trim()));
    assert_eq!(height(&chart()), 640);
}

#[test]
fn personal_scales_and_events_share_a_timeline_without_weigh_ins() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let yesterday = (Local::now().date_naive() - Duration::days(1)).to_string();
    ok(dir, &["metric", "define", "en", "0", "5", "Energy"]);
    ok(dir, &["metric", "define", "ws", "0", "5", "Work stress"]);
    ok(dir, &["metric", "define", "load", "-2", "10", "Workload"]);
    ok(
        dir,
        &["--date", &yesterday, "metric", "en", "2", "late | shift"],
    );
    ok(dir, &["--date", &yesterday, "metric", "en", "0"]);
    ok(dir, &["metric", "ws", "5"]);
    ok(dir, &["metric", "load", "-2"]);
    ok(dir, &["event", "Release | day"]);
    ok(dir, &["event", "First shift"]);
    let text = ok(dir, &["--png", "timeline.png"]);
    for label in [
        "Work stress",
        "Energy",
        "Workload",
        "Release | day",
        "First shift",
        &format!("0 ({yesterday})"),
    ] {
        assert!(text.contains(label));
    }
    let png = fs::read(dir.join("timeline.png")).unwrap();
    assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 676);
    let file = dir.join("hackdiet.md");
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains(r"late \| shift"));
    assert_eq!(saved.matches(&yesterday).count(), 1);
    for args in [
        vec!["metric", "en", "6"],
        vec!["metric", "xx", "3"],
        vec!["metric", "define", "en", "0", "9", "other"],
        vec!["metric", "define", "bad", "5", "1", "bad"],
        vec!["event", ""],
    ] {
        assert!(!run(dir, &args).status.success());
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), saved);
    let corrupt = saved.replace("Energy (0–5)", "Energy (1–5)");
    fs::write(&file, &corrupt).unwrap();
    assert!(!run(dir, &["exercise", "100"]).status.success());
    assert_eq!(fs::read_to_string(file).unwrap(), corrupt);
}

#[test]
fn batch_ratings_share_a_date_and_save_together() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    for code in ["a", "b", "c", "bp"] {
        ok(dir, &["metric", "define", code, "0", "25", code]);
    }
    let date = "2024-03-01";
    ok(dir, &["--date", date, "metric", "a", "5", "at 9:30"]);
    let output = ok(
        dir,
        &["--date", date, "metric", "a:1", "b:2", "c:3.5", "bp:13:8"],
    );
    for (code, value) in [("a", "1"), ("b", "2"), ("c", "3.5"), ("bp", "13:8")] {
        assert!(output.contains(&format!("Recorded {code} on {date}: {value}.")));
    }
    let file = dir.join("hackdiet.md");
    let saved = fs::read_to_string(&file).unwrap();
    assert_eq!(saved.matches(date).count(), 4);
    for text in ["at 9:30", "3.5", "13:8"] {
        assert!(saved.contains(text));
    }
    for invalid in ["b", "b:", ":1", "b:26", "unknown:1", "a:3", "bp:13"] {
        let result = run(dir, &["--date", date, "metric", "a:4", invalid]);
        assert!(!result.status.success(), "{invalid}");
        assert!(result.stdout.is_empty());
        assert_eq!(fs::read_to_string(&file).unwrap(), saved);
    }
}

#[test]
fn yesterday_metric_chart_matches_reopening_the_log() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    ok(dir, &["metric", "define", "en", "0", "5", "Energy"]);
    ok(dir, &["metric", "en", "4"]);
    ok(dir, &["--png", "before.png"]);
    ok(
        dir,
        &[
            "--date",
            "yesterday",
            "--png",
            "recorded.png",
            "metric",
            "en:2",
        ],
    );
    ok(dir, &["--png", "reopened.png"]);
    let recorded = fs::read(dir.join("recorded.png")).unwrap();
    assert!(recorded != fs::read(dir.join("before.png")).unwrap());
    assert!(recorded == fs::read(dir.join("reopened.png")).unwrap());

    let old = (Local::now().date_naive() - Duration::days(7)).to_string();
    let summary = ok(dir, &["--date", &old, "metric", "en", "1"]);
    assert!(summary.contains(&format!("1 ({old})")));
}

#[test]
fn display_range_survives_edits_without_changing_validation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hackdiet.md");
    let heading = "## Metric: score — Score (0–250) [60–180]";
    fs::write(
        &path,
        format!("{heading}\n\n| Date | Value | Note |\n|---|---|---|\n"),
    )
    .unwrap();
    ok(dir.path(), &["metric", "score", "190:55"]);
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains(heading));
    assert!(saved.contains("190:55"));
    assert!(!run(dir.path(), &["metric", "score", "251:55"])
        .status
        .success());
    for invalid in ["180–60", "60–60", "60–251", "–180"] {
        fs::write(&path, saved.replace("60–180", invalid)).unwrap();
        assert!(!run(dir.path(), &["--no-graph"]).status.success());
    }
}

#[test]
fn targets_validate_and_round_trip_without_a_display_range() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hackdiet.md");
    let heading = "## Metric: scores — Scores (0–10) target=6:4.5";
    fs::write(
        &path,
        format!("{heading}\n\n| Date | Value | Note |\n|---|---|---|\n"),
    )
    .unwrap();
    assert!(!run(dir.path(), &["metric", "scores", "5"]).status.success());
    ok(dir.path(), &["metric", "scores", "5:3"]);
    ok(dir.path(), &["--png", "targets.png"]);
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains(heading));
    for invalid in ["6", "6:11", "6:", "bad:4"] {
        fs::write(&path, saved.replace("6:4.5", invalid)).unwrap();
        assert!(!run(dir.path(), &["--no-graph"]).status.success());
    }
}
