# Activity tracking

[← Documentation index](README.md) · [简体中文 README](../README.zh-CN.md)

The tracker answers one question per minute: *was there any keyboard or mouse input since the last
sample?* Everything else — segments, totals, breaks — is reconstructed from that bit stream.

## The loop

`src-tauri/src/service/tracker.rs` runs a single background thread:

```text
every 1 s:  wake up, check whether 60 s have passed
every 60 s: sample the platform monitor
            roll the day if 06:00 has passed
            feed the state machine
            persist the segment if it just closed
            refresh LiveStatus, emit live-status, update the tray label
every 5 min: if a segment is in progress, checkpoint it to disk
```

The one-second tick is only a clock. It costs a `thread::sleep` and a comparison; the expensive work
happens once a minute. `next_tick = now + 60_000` is computed from the actual wall clock, so a slow
tick does not accumulate drift.

A checkpoint writes the *current* segment without closing it. Because writes coalesce, writing the
same growing interval repeatedly does not produce duplicates; it just limits what an abrupt kill can
lose to five minutes. Idle periods do not touch the disk at all.

## The state machine

`src-tauri/src/domain/activity.rs` holds `ActivityTracker`, which stores at most one segment — the
one in progress. History is the caller's job (the store).

```text
sample:   ●  ●  ●  ●  ○  ○  ○  ○  ○  ●  ●
input:   yes yes yes yes  no  no  no  no  no yes yes
state:  active ─────────┐
         (freeze window) │ only after the idle threshold is exceeded
record: [───────────────]              [───
```

Rules, in order:

1. **Idle → input.** A segment starts at `now - interval`, not at `now`. The input could have
   happened any time in the last minute, and starting at the sample time would systematically
   under-count by up to a minute per session.
2. **Input while active.** The segment's `end_ms` moves to `now`. A silence shorter than the freeze
   window therefore does not break the segment.
3. **No input, still inside the freeze window.** The outcome is still `Active`; the segment is not
   extended, because nothing happened.
4. **No input, threshold exceeded.** The segment closes at its **last recorded end**, which is the
   moment of the last detected input — not `now`. This is the single most important rule in the
   tracker: ending at the judgement moment would add the whole idle threshold to every session, and
   a five-minute threshold would inflate an eight-hour day by dozens of minutes.
5. **Day boundary.** If a segment starts before 06:00 and is still open after it, `roll_over` splits
   it: the part before the boundary is persisted to the previous day, and a new segment starts at
   06:00.

The freeze window is `settings.freeze_minutes`, clamped to 1–60, default 5.

### Worked example

With a 5-minute threshold and input at 10:00, then silence:

| Time | Input | Outcome | Stored segment so far |
| --- | --- | --- | --- |
| 10:00 | yes | `Started` | `[09:59, 10:00)` |
| 10:01–10:04 | no | `Active` | `[09:59, 10:00)` |
| 10:05 | no | `Closed` | `[09:59, 10:00)` persisted |

Note the segment ends at 10:00, although the machine only learns at 10:05 that the user left.

## Per-platform detection

`src-tauri/src/platform/mod.rs` defines the trait; each OS implements it.

| | macOS (`macos.rs`) | Windows (`windows.rs`) | Linux (`linux.rs`) |
| --- | --- | --- | --- |
| API | `CGEventSourceCounterForEventType` | `GetLastInputInfo` + `GetTickCount` | `XScreenSaverQueryInfo` |
| Signal | Cumulative event counters | Milliseconds since last input | Idle milliseconds |
| Mouse / keyboard | Separate counters | One aggregate signal | One aggregate signal |
| Permissions | None (no accessibility prompt) | None | Needs a reachable X11 display |
| Shortcut watcher | `CGEventSourceKeyState` | `GetAsyncKeyState` | `XQueryKeymap` |

### macOS

The combined-session counters are monotonic; the monitor stores the previous mouse and keyboard
totals and compares. Mouse events counted are left/right down, moved, dragged, other-button down and
scroll wheel. Keyboard uses key-down only. `wrapping_sub` guards against a counter reset.

This is deliberately *not* a `CGEventTap`: no accessibility permission, no resident callback, and no
access to key codes or window contents. The app cannot know what you typed or where.

### Windows

`GetLastInputInfo` returns the tick of the last input; `GetTickCount().wrapping_sub(...)` gives idle
time. If the idle time is below the 60 s sample interval, the minute counts as active. Mouse and
keyboard are both set because the API does not distinguish them. The 32-bit tick wraps roughly every
49.7 days; `wrapping_sub` handles it.

### Linux

XScreenSaver's idle time is compared against the sample interval. X11 is loaded at runtime through
`x11-dl`, so there is no link-time dependency. If `XOpenDisplay` fails — typical on Wayland —
`input_monitor()` returns `UnsupportedInputMonitor`, which reports no activity and never panics.
The app remains usable for alarms, but statistics stay empty.

### Why both switches still work on Windows and Linux

`ActivitySample::filtered(detect_mouse, detect_keyboard)` ORs the enabled signals. Since those
platforms set both flags, turning one off still leaves the other, and behaviour is unchanged. The
switches only have a real effect on macOS, where the signals are genuinely separate. This is honest
in the settings copy rather than pretending to offer a distinction the OS cannot make.

## Persistence

Segments are stored per statistical day:

```jsonc
// activity/2026-12.json
{
  "2026-12-12": [
    { "startMs": 1797062400000, "endMs": 1797070800000 }
  ]
}
```

`Store::append_segment` clamps the interval to `[start_of_day_ms, end_of_day_ms)`, appends, coalesces
(gaps ≤ 60 s merged, empty segments dropped), and writes the whole month file atomically. Segments
never cross a day boundary and never overlap in the file.

`coalesce` runs on every write and again when reading a day, so data written by an older version or
hand-edited by a user is normalised before it reaches statistics.

## What is intentionally not collected

- Window titles, application names, URLs, document names.
- Keystrokes, key codes, text, clipboard.
- Screenshots or screen recordings.
- Idle time from other machines, accounts, or a server.

The entire data model is *when* input happened. There is no field that could hold *what* the user did.
See [FAQ](faq.md#is-this-employee-monitoring) for the policy statement.

## Tests

`domain/activity.rs` covers the cases that are easy to get wrong:

- a single input starts a segment one interval earlier;
- a short silence does not break a segment;
- closing happens at the last input, not at the judgement time;
- rolling over at 06:00 produces two segments;
- clamping to a day returns `None` for a segment entirely outside it.

`infra/store.rs` covers coalescing and atomic writes. `domain/time.rs` covers the 06:00 boundary.
