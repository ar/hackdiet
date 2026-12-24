# hackdiet

A local Hacker's Diet weight log. Enter a weight, get a summary and a chart in
Ghostty, and return to your shell. Data lives in a small Markdown table.

## Install

```sh
cargo install --path . --locked
```

The installed binary renders charts itself; Python, Typst, Kitty's `kitten`
command, and a browser are not required. Charts use an installed sans-serif font.
macOS supplies one. Linux builds need Fontconfig and FreeType development packages
and an installed font (for example, DejaVu Sans).

## Daily use

```sh
hackdiet 83.5
hackdiet 83.4 after a long walk
hackdiet
```

The first two commands save today's weight in kilograms. Entering a weight again
replaces that day's weight. A supplied note replaces the previous note; omitting
the note preserves it. Use `hackdiet 83.4 ""` to clear a note. Quote shell special
characters in notes as usual. Everything after the weight is the note, so put
options **before** the weight.

Each command shows the seven calendar days ending today, including the new entry.
`hackdiet` alone displays the same view without changing the file. Dates use your
computer's local timezone.

Set your height once, in centimeters, to include BMI:

```sh
hackdiet height 171
```

Example summary (values depend on your history):

```text
Weekly loss         0.14 kg/week
Estimated deficit   154 kcal/day
BMI                 28.7 (mean 28.6)
Latest trend        83.92 kg (2026-09-29)
```

In Ghostty and Kitty, the chart includes the selected dates, weekly change,
estimated daily calorie balance, latest BMI (with height set), and latest trend.
The statistics appear as large, muted numbers above the plot. Weekly gain and
estimated calorie excess use muted red. `--no-graph` and redirected output retain
the aligned text summary, including mean BMI.

Weight change and calorie estimates require at least two weigh-ins in the selected
period. A first entry still produces a chart and, with height set, a BMI.

## Exercise

```sh
hackdiet exercise 300 gym
hackdiet --date 2026-09-28 exercise 620 10k run
```

Enter estimated **active kcal** for the session as a positive whole number.
The free-text description is optional. Each command appends a workout, including
on days with no weigh-in. To correct or remove one session, edit its row in the
exercise table in the same Markdown file.

The exercise summary shows the number of workouts, total logged kcal, and average
logged kcal per calendar day in the selected period. The chart shows daily totals
as bars and the trailing seven-day average as a blue line on the same dates as
the weight plot. Each point includes that day and the six preceding calendar days,
including dates before the view starts. A day with no logged workout contributes
zero logged kcal. The deficit estimate still comes from the weight trend alone.

## Personal ratings and events

Define a metric once with a short code, inclusive whole-number bounds, and a
display name. Each definition and its daily ratings live together in their own
Markdown section in the log.

```sh
hackdiet metric define en 0 5 "Perceived energy"
hackdiet metric define ws 0 5 "Work stress"
hackdiet metric define load 0 10 Workload

hackdiet metric en 4.125 after a long walk
hackdiet metric ws 0
hackdiet metric load 7
hackdiet event Release day
hackdiet --date 2026-09-28 metric ws 5
hackdiet --png month.png this
```

To record several metrics for the same day, give each code and value as one
argument, as in `hackdiet metric en:1 ws:2 load:3.5`. You can use `--date` as
usual. If any entry is invalid or a code appears twice, nothing is saved.
Existing notes are preserved. Use the single-metric form to edit a note.

Ratings accept floating-point decimals within the defined bounds and retain their
precision when saved and plotted. The value column has room for four decimal
places in typical ratings and expands for longer values.

To plot several values together, separate them with colons. For example, define
blood pressure once, then record the two values in the same order each day.

```sh
hackdiet metric define bp 0 25 "Blood pressure"
hackdiet --date yesterday metric bp 12.5:7.5
hackdiet metric bp 13:8
hackdiet metric bp:13:8 en:4
```

By default, the first reading sets the number of values for that metric. Each value must
fit the same bounds. The chart labels the lines by position, so Blood pressure
[1] tracks 12.5 then 13, and Blood pressure [2] tracks 7.5 then 8. The Markdown
table and text summary keep the values together as `13:8`.

To zoom in on a typical range, append an optional display range to the metric
heading in Markdown. For example, to focus on the middle of a workload scale, use

```markdown
## Metric: load — Workload (0–10) [3–7]
```

The log accepts values from 0 to 10. The chart starts at 3–7 and expands
either end as needed to include every reading in the selected period. Use
increasing integer limits within the accepted range, separated by an en dash.
Omit the brackets to display the full accepted range.

To draw a horizontal dotted line, append `target=6` to the heading, after
the optional display range. For multiple values, give one target per value
in the same order as the readings.

```markdown
## Metric: scores — Scores (0–10) [3–7] target=6:4.5
```

Each dotted line matches its series color. The legend shows the target, and
the chart expands to include it. Targets must fit the accepted range and
set the number of values expected in each reading. They do not affect trends
or percentage changes.

Recording a rating again replaces the value for that date. As with weight, omit
the note to keep it or pass `""` to clear it. A zero is a recorded score. The chart joins
successive readings with a straight line across skipped dates. Only recorded
values get markers or entries in the log.

The legend and text summary show the percentage change from the first to the
last reading in the selected period, using the absolute starting value as the
denominator. For the example above, the changes are +4.0% and +6.7%. A zero
starting value gives `N/A`. A single reading shows no change figure.

Events append, so several can share a date. To correct an
event, edit its row in the Events table.

Chart panels follow the order of the tables in the Markdown file. Move a
section, including its table, to move its panel. Metrics with identical display ranges
share a panel at the position of the first metric with a rating in the selected
period. Its legend follows the same table order. Other ranges
get their own panels. All panels share the same date axis.

On the weight chart, events appear as small amber tags above the date axis.
A dot marks the event date even if you skipped that day's weigh-in. Overlapping
tags stack, and very long labels are shortened on the chart only. Exercise and
rating charts mark event dates with amber dashed lines. When the selected period
has no weight plot, events appear in their own panel.
Ratings and events can also be viewed on their own, including before your first
weigh-in. The text summary lists each metric’s latest score in the selected
period and the date it was recorded.

## Longer views

Like `mdl`, `this` and `last` count **calendar months**:

```sh
hackdiet this       # current month, through today
hackdiet this 3     # current month and the preceding two
hackdiet last       # previous complete month
hackdiet last 3     # three complete months before this month
```

The summary and graph cover the selected period. The weekly change is the fitted
rate over that period expressed in kg/week, not a comparison of its endpoints.

## Files and corrections

By default the file is `hackdiet.md` in the current directory. To use the same log
from anywhere, set an absolute path in your shell configuration:

```sh
export HACKDIET_FILE="$HOME/Documents/hackdiet.md"
```

The parent directory must exist. `--file PATH` overrides this setting:

```sh
hackdiet --file personal.md 83.5
hackdiet --date yesterday 83.7 missed yesterday
hackdiet --no-graph 83.5
hackdiet --png month.png this
```

`--date` records or replaces a past entry and shows the week ending on that date.
For metrics within the last seven calendar days, the graph and summary keep the
usual week ending today, just as when you run `hackdiet` again.
Future entries are rejected. The Markdown file looks like this:

```markdown
# Weight log

Height: 171.00 cm

| Date       | Weight (kg) | Note             |
|------------|------------:|------------------|
| 2026-09-28 |       83.70 | missed yesterday |
| 2026-09-29 |       83.50 | after a walk     |
```

Each save aligns the table for plain-text viewing with `cat`, right-aligns weights,
and writes weight and height with two decimal places.

Height is optional. Edit the table directly if you prefer; the calculations always
use the complete history, before selecting a display period. Weight dates must be unique,
weights positive, and the table must keep these three column headings. Notes may
contain escaped pipes (`\|`). Prose outside the table is preserved. Writes replace
the file atomically; a hidden lock file serializes writes by concurrent `hackdiet`
processes. Invalid data is rejected before saving. The default personal log is
git-ignored.

## Charts

Ghostty and Kitty are detected automatically. Each invocation prints a fresh chart
below its summary using the Kitty graphics protocol, then exits. There is no TUI,
background process, or live resize handler; run the command again after resizing.

The red line is the smoothed trend. Green stems connect daily weight diamonds to
the trend. Views longer than 92 days use a subdued line for daily weights.
Thin dashed vertical lines mark Sundays, including days without a weigh-in.
When height is set, the right axis shows the BMI corresponding to the weight
scale on the left; both axes describe the same plotted lines and points.
PNG export uses the same renderer. On other terminals, inside tmux/screen, or when
output is redirected, a plain weight/trend table is shown. `--kitty` forces graphics
on a terminal known to support them; redirected output always stays plain text.
`--no-graph` suppresses both the chart and fallback table.

## Calculations

Based on [The Hacker's Diet](https://www.fourmilab.ch/hackdiet/e4/pencilpaper.html)
and the [original application source](https://github.com/Fourmilab/hackers_diet_online):

- Initialize the trend to the first measured weight.
- On a weigh-in, `trend += (weight - trend) / 10`, keeping full precision.
- Carry the trend unchanged across missing days, including month boundaries.
- Fit a least-squares line to daily trends in the selected period.
- Weekly change is `slope × 7`; estimated daily calorie balance is `slope × 7716`.
- BMI is trend weight divided by height in meters squared. Mean BMI uses the daily
  trends in the selected period; most recent BMI uses its final trend.

The series starts on the first actual observation and ends on the latest one:
unobserved days before or after the history do not dilute the estimated rate.
This intentionally avoids the original monthly application's initial backfill
before the first weigh-in. Missing days inside the history retain the prior trend.
The calorie figure is the Hacker's Diet model's estimate of net deficit or excess,
not a measurement of food intake or calories burned.

## Development

```sh
cargo test --locked
cargo clippy --all-targets -- -D warnings
```
