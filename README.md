<p align="center">
  <img src="doc/images/banner.png" alt="DiDaWork — a quiet work timer that lives in your menu bar" width="100%">
</p>

<p align="center">
  <img alt="Platform" src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-5c7a45">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white">
  <img alt="Rust 1.85+" src="https://img.shields.io/badge/Rust-1.85%2B-000000?logo=rust">
  <img alt="License" src="https://img.shields.io/badge/license-Apache--2.0-4c7d2f">
</p>

<p align="center">
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a>
</p>

**DiDaWork** is a small desktop timer that sits in your menu bar. It samples keyboard and mouse
activity once a minute, turns those samples into a picture of your working day, and rings paired
clock-in / clock-out alarms so you actually stop when you planned to.

No account, no cloud, no screenshots — every record stays in local JSON files in your app-data
folder.

> **A tool for you, not for your boss.**
> DiDaWork records one bit per minute: *was there any keyboard or mouse input?* Nothing else —
> no window titles, no app names, no URLs, no keystrokes, no screenshots, no upload. It is built
> for self-observation: noticing how long you actually worked, and remembering to call it a day.
> Using it to monitor, rank, or pressure other people is not what it was made for. If you manage a
> team, please don't turn it into a scoreboard.

## Two ways to read the same day

Both modes read the exact same recorded activity. Switching does not migrate or rewrite anything;
it only changes the question being asked.

<table>
<tr>
<td width="50%"><img width="100%" src="doc/images/work-mode.png" alt="Work mode: today's total, two-week trend, seven-day timeline and yearly heatmap"></td>
<td width="50%"><img width="100%" src="doc/images/slacking-mode.png" alt="Slacking mode: the same charts in blue, counting time inside the shift with no activity"></td>
</tr>
<tr>
<td align="center"><sub><b>Work</b> — time you were actually at the keyboard.</sub></td>
<td align="center"><sub><b>Slacking</b> — time inside your shift when you were not.</sub></td>
</tr>
</table>

Slacking time is computed as *shift windows minus recorded activity*, where shift windows come from
the alarms that are enabled and repeat that day. Lunch gaps are not counted, a break starts exactly
at your last detected input, and today's window stops at the current minute. If the tracker still
considers you working (you are inside the idle threshold), that time is not counted early. Days with
no activity at all are treated as "no data" rather than a full shift of slacking.

The palette follows the mode too: moss green for work, ayu-light / acrylic-dark blue for slacking.

## What you get

- **Today at a glance** — total active time, first start, last end, longest stretch, and how many
  sessions you had.
- **Two-week trend** with a dashed daily average. Today is excluded (it is still growing), and so
  are days with no data.
- **Seven-day timeline** drawn from 06:00 to 06:00, with your configured shifts shaded behind the
  activity bars.
- **Yearly heatmap** that resizes with the window; click any cell or row to open that day.
- **Paired alarms** — several groups, weekday repeats, per-alarm ringtones, overlap validation.
- **Ringing you can stop from anywhere** — a system notification (with a dismiss button on macOS
  and Linux), the tray menu, the in-app banner, or by pressing both Shift keys.
- **Skip rules** — no clock-in chime if you are already working, no clock-out chime if you already
  left.
- **An overtime nudge that knows when to shut up** — it stops at the next shift's start, and ends
  for the day as soon as you go idle.
- **A ringtone library** — a folder is a ringtone; add your own from the alarm editor.
- **Your data stays here** — plain JSON, no network calls.

## Install

### Download

Grab the latest build from [Releases](https://github.com/Z2Z-GuGu/DiDaWork/releases).
macOS ships as a `.app` / `.dmg`; the Windows and Linux bundles are built from the same Tauri
configuration on their respective platforms.

> macOS is the primary, daily-driven target. Windows and Linux builds exist and the platform
> layers are implemented, but they have had less real-world exercise — bug reports are welcome.

### Build from source

Requirements: Node.js 20+, Rust 1.85+, and the [Tauri 2 prerequisites](https://tauri.app/start/prerequisites/)
for your OS (on Linux that means WebKitGTK, `libx11`, `libxss`, and an app-indicator package).

```bash
npm install
npm run tauri dev      # run with hot reload
npm run tauri build    # produce a bundle in src-tauri/target/release/bundle
```

Tests and type checks:

```bash
cargo test --manifest-path src-tauri/Cargo.toml
npm run typecheck
```

### First run

1. The app appears in the menu bar / system tray. Closing the window hides it; quit from the tray.
2. Open **Alarms**, add a clock-in / clock-out pair, pick a ringtone, choose the weekdays.
3. Leave it running. The first sample lands within a minute; the first meaningful chart needs a day.

On macOS the first launch asks for notification permission. If you deny it, alarms still ring but
no banner appears. Notifications require the signed `.app` bundle — `tauri dev` runs a bare binary
and falls back to a legacy channel, so test notifications with the packaged app.

## Platform support

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Activity detection | `CGEventSource` counters | `GetLastInputInfo` | XScreenSaver idle time (X11) |
| Mouse / keyboard split | Yes | No (aggregate signal) | No (aggregate signal) |
| Dismiss shortcut | Both Shift / Control / Alt | Same | Same |
| Notification action button | Yes | No — use the tray menu or shortcut | Yes, when the daemon supports actions |
| Tray icon | Template image (follows menu bar) | White-backed icon | White-backed icon |

Without X11 (for example on Wayland) detection degrades to "not collected" instead of crashing; the
alarms still work.

## How it works, briefly

A minute is the smallest unit. Every sample only answers "was there input since the last sample?",
and a small state machine rebuilds continuous segments from that. A gap shorter than your max idle
time does not break a segment; when a segment does close, it ends at the **last detected input**, not
at the moment of judgement — so the idle threshold never inflates your hours.

A day runs **06:00 → 06:00**, so work after midnight counts toward the day it started. Storage, day
summaries, the trend, the timeline and the heatmap all share that one boundary.

Alarms never open a window of their own: they play a looping ringtone and post a system
notification. See [the architecture notes](doc/architecture.md) for the full picture.

## Your data

Everything lives under the platform's application-data directory for `com.bugu.didawork`:

| OS | Path |
| --- | --- |
| macOS | `~/Library/Application Support/com.bugu.didawork/` |
| Windows | `%APPDATA%\com.bugu.didawork\` |
| Linux | `~/.local/share/com.bugu.didawork/` |

```
settings.json            preferences
alarms.json              alarm groups
activity/2026-12.json    active segments, archived by month
ringtones/<name>/        one folder per ringtone (audio + optional license.txt)
```

Writes use a temp file plus rename, and an in-progress segment is checkpointed every five minutes,
so an abrupt kill loses at most five minutes. The Settings page shows the exact path and can open it
in your file manager.

## Documentation

The full index is [doc/README.md](doc/README.md). The short version:

| Document | What is inside |
| --- | --- |
| [Architecture](doc/architecture.md) | Layers, dependency rules, commands, events, shared state |
| [Activity tracking](doc/activity-tracking.md) | Sampling model, state machine, per-platform detection, storage |
| [Statistics](doc/statistics.md) | The 06:00 day, four views, daily average, heatmap levels, slacking math |
| [Alarms & notifications](doc/alarms-and-notifications.md) | Validation, scheduler, overtime lifecycle, ringing, signing |
| [Ringtones](doc/ringtones.md) | Folder format, seeding, custom imports, playback backends |
| [Development](doc/development.md) | Build, test, package, icons, themes, release checklist |
| [FAQ](doc/faq.md) | Common questions and troubleshooting |

A Chinese overview is available in [README.zh-CN.md](README.zh-CN.md).

## Tech stack

Tauri 2 + Rust on the back end, React 19 + TypeScript + Tailwind CSS v4 on the front end, with
shadcn-style primitives. The Rust side is split into `commands` / `service` / `domain` / `infra` /
`platform`, and the domain layer has no I/O, which is why the interesting rules are unit-tested.

## Contributing

Issues and pull requests are welcome. Two ground rules keep the codebase honest:

- Business rules belong in `domain/` and should come with a unit test.
- No new network calls. The app is local-only by design.

## License

[Apache-2.0](LICENSE). The three bundled ringtones are CC0; their license notes ship next to the
audio files in `src-tauri/resources/ringtones/`.
