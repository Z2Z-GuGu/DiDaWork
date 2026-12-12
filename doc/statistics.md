# Statistics

[← Documentation index](README.md) · [简体中文 README](../README.zh-CN.md)

All aggregation happens in Rust. The WebView receives arrays it can draw directly: no raw year of
segments, no date arithmetic in JavaScript, no second implementation of the day boundary.

## The statistical day: 06:00 → 06:00

`src-tauri/src/domain/time.rs` defines `DAY_START_HOUR = 6`. A timestamp at 02:00 belongs to the
previous day, so late-night work is attributed to the day it started rather than to a fresh one.

Four functions all derive from that constant:

| Function | Meaning |
| --- | --- |
| `date_of(ms)` | Which statistical day a timestamp belongs to |
| `today()` | `date_of(now)` |
| `start_of_day_ms(date)` | Local 06:00 on that date |
| `end_of_day_ms(date)` | Local 06:00 on the next date |

The tracker rolls over at `start_of_day_ms(today)`; the store clamps segments to the same interval;
`segments_between` iterates days; the front end has a matching `DAY_START_HOUR` in
`src/lib/format.ts` for axis labels and `todayKey()`.

Using one constant everywhere is the point. When the boundary was midnight, the timeline, the
heatmap and the stored keys each did their own offset math and disagreed at the edges.

`at_minutes(date, minutes)` converts an alarm time into a local timestamp through
`Local.from_local_datetime(...).earliest()`, so a DST transition shifts the wall-clock window
forward instead of producing a duplicate or missing hour.

## Four views, one entry point

Every chart command calls `day_view(state, date)` in `src-tauri/src/commands/stats.rs`. It returns
the segments to display, whether one is in progress, and the raw active duration.

```rust
struct DayView {
    segments: Vec<ActiveSegment>, // what to draw
    live: bool,                   // a segment is still open
    raw_active_ms: i64,           // before the mode is applied
}
```

| Command | Range | Default on the dashboard |
| --- | --- | --- |
| `get_day_summary(date?)` | One day, defaults to today | Summary card |
| `get_trend(days, end?)` | 1–120 days, includes today | 14 days |
| `get_timeline(days, end?)` | 1–31 days, includes today | 7 days |
| `get_heatmap(weeks)` | 1–53 weeks, aligned to Mondays | 53 weeks |

Today is special in one place only: `state.today_segments()` returns persisted segments **plus** the
tracker's open segment, clamped to the day. Every other day comes straight from the store. That is
why the summary card can tick while the rest of the chart stays still.

## Summary

`DaySummary::from_segments` drops empty intervals, sorts, and computes:

- `activeMs` — sum of durations;
- `firstStartMs` / `lastEndMs` — first start, last end;
- `longestMs` — longest single segment;
- `live` — whether an open segment is included;
- `isToday`.

The "sessions" count in the UI is the number of segments after coalescing, so two segments separated
by less than a minute are one session.

## Daily average

`trend(samples, exclude)` receives one `TrendSample` per day:

```rust
struct TrendSample {
    date: NaiveDate,
    value_ms: i64,
    recorded: bool, // does this day count as a valid sample?
}
```

The average filters on two conditions:

1. the day is not `exclude` (today, which is still growing);
2. `recorded` is true.

`recorded` depends on the mode, and the distinction matters:

| Mode | `recorded` | Rationale |
| --- | --- | --- |
| Work | `value_ms > 0` | A day with no activity is a day off; it should not pull the average down |
| Slacking | `raw_active_ms > 0` | A 0-minute slacking day means you worked the whole shift — a real sample, not a day off |

`totalMs` still includes today and zero days, because "14-day total" should mean the actual total.
Only the average excludes them.

## Heatmap

`heatmap(cells, reference_floor_ms)`:

```text
reference = max(max_daily_value, floor)
thresholds = [reference/4, reference/2, reference*3/4, reference]
level = 0 if value == 0
        1 if value <  reference/4   (but > 0)
        2 if value <  reference/2
        3 if value <  reference*3/4
        4 otherwise
```

The floor prevents a quiet fortnight from painting every cell at maximum intensity. It is 4 hours in
work mode and 1.5 hours in slacking mode, where a 90-minute break is already a lot.

The response also includes `leadingBlanks` (Monday = 0) so the front end can pad the first column,
and `thresholds` for the legend. Cells cover whole weeks: the range starts on the Monday `weeks - 1`
weeks ago and ends today.

On the front end, `components/charts/Heatmap.tsx` uses a CSS grid with `repeat(n, minmax(0, 1fr))`
columns and a fixed row height. Fractional columns are what fixed the last column being clipped:
with a pixel-based cell size, 53 columns plus gaps exceeded the measured width by a few pixels and
the overflow was cut off.

## Slacking mode

The mode is stored in `Settings.stats_mode` (`work` / `fish`) and only affects reading. Sampling,
storage and alarms are unchanged, so there is nothing to migrate.

### Shift windows

`domain::stats::work_windows(alarms, date)` collects `[clock_in, clock_out)` for alarms that are
enabled *and* repeat on that weekday, then merges overlaps. Lunch gaps between two groups are simply
not part of any window. No alarms on that day means no shift, which means no slacking data — the
chart is empty rather than wrong.

### Slacking = shift − activity

```text
for each shift window [from, to):
    emit gaps_in(active, from, to)
coalesce(result)
```

`gaps_in` walks the sorted active segments and emits the holes before, between and after them. A
break therefore starts exactly at the last detected input, with no overlap and no double counting.

Worked example, shifts 09:00–12:00 and 14:00–18:00, activity 09:00–10:00 and 10:30–11:00:

| Window | Activity | Slacking |
| --- | --- | --- |
| 09:00–12:00 | 09:00–10:00, 10:30–11:00 | 10:00–10:30, 11:00–12:00 |
| 14:00–18:00 | none | 14:00–18:00 |

Total: 30 + 60 + 240 = 330 minutes (5 h 30 min). The 12:00–14:00 lunch break contributes nothing,
because it is outside every shift window.

### Today, and the freeze window

`fish_now(alarms, date, active, active_now, now_ms)` handles the open segment. If the tracker still
considers you active, the time axis is cut at the end of that segment, not at `now`. Those last few
minutes are inside the idle threshold and still count as work; counting them as slacking would make
the number jump every time you paused to think.

`FishView.live` is true when the last slacking segment reaches the cutoff — that is what the
"currently slacking" badge reflects. After clock-out, idle time is not slacking, because it is
outside the shift windows.

### Days with no data

If a day has zero raw active time, `day_view` returns an empty view in slacking mode instead of a
full shift of slacking. Otherwise every day before the app was installed — and every day the machine
was off — would appear as eight hours of slacking, and the yearly heatmap would be uniformly dark.

## Mode plumbing

- `Settings.stats_mode` is saved with the rest of the settings; the settings page shows the switch at
  the top under "Statistics".
- `get_live_status` recomputes `today_active_ms` with the current mode, so the sidebar badge and tray
  title follow immediately.
- The front end sets `<html data-mode="work|fish">`. CSS in `src/index.css` overrides the accent and
  surface variables for `[data-mode="fish"][data-theme="light"]` (ayu-light: `#FCFCFC` background,
  `#4196DF` blue) and `[data-mode="fish"][data-theme="dark"]` (acrylic-dark: `#202020` content,
  `#2C2C2C` sidebar, `#60CDFF` blue). Components do not carry two sets of styles.
- `lib/theme.ts` caches the mode in `localStorage` and `main.tsx` applies it before the first paint,
  so a slacking-mode user does not see a green flash on startup.

## Tests

`domain/stats.rs` covers:

- average ignoring unrecorded days and including genuine zero days in slacking mode;
- average excluding today;
- work windows from enabled, weekday-matching alarms only;
- slacking equals shifts minus activity, lunch excluded;
- today's window stopping at `now`;
- the freeze window not being counted as slacking early;
- no alarms producing no slacking data.
