# FAQ and troubleshooting

[← Documentation index](README.md) · [简体中文 README](../README.zh-CN.md)

## Is this employee monitoring?

No. DiDaWork records one bit per minute — whether there was any keyboard or mouse input — and nothing
else. It does not read window titles, application names, URLs, documents, keystrokes or clipboard,
and it never takes screenshots or uploads anything. There is no server, no account and no admin
console. The data model has no field that could hold *what* you did, only *when* input happened.

It exists so a person can see how long they actually worked and remember to stop. Pointing it at
other people, ranking them, or using it as a condition of employment is outside what the tool can do
and outside what it is for. See the statement at the top of the [README](../README.md).

## Where is my data, and how do I back it up?

| OS | Directory |
| --- | --- |
| macOS | `~/Library/Application Support/com.bugu.didawork/` |
| Windows | `%APPDATA%\com.bugu.didawork\` |
| Linux | `~/.local/share/com.bugu.didawork/` |

Copy `settings.json`, `alarms.json`, `activity/` and `ringtones/` while the app is closed. To start
over, quit the app and delete the directory; it is recreated on the next launch with defaults and the
three bundled ringtones.

Uninstalling the app does **not** remove this directory. That is deliberate — losing months of
statistics to an uninstall would be worse than leaving a few kilobytes behind.

## Why does a day start at 06:00?

Because work after midnight should count toward the day it started. A midnight boundary splits one
late session into two days and makes "how long did I work yesterday" wrong for anyone who works past
00:00. The cost is that 03:00 belongs to the previous date, which surprises some people once.

The boundary is one constant (`DAY_START_HOUR` in `domain/time.rs`, mirrored in `lib/format.ts`) and
storage, charts, summaries and the timeline all use it.

## My total is lower than the time I was at the computer

Three reasons, in order of likelihood:

1. **The last idle stretch is not counted.** A segment ends at the last detected input, not when the
   app decides you left. If you typed at 17:00 and then read a document until 18:00 without touching
   the keyboard, that hour is not work.
2. **The idle threshold is not zero, but it is not added either.** A gap shorter than the threshold
   keeps the segment alive; it does not add the gap as work.
3. **One of the detection switches is off.** Settings → detection: mouse and keyboard. On Windows and
   Linux both signals are the same aggregate value, so this only matters on macOS.

Statistics are intentionally conservative. They answer "when was I interacting", not "when was the
app in the foreground".

## The macOS notification never appears

Check, in this order:

1. **Are you running the packaged app?** `npm run tauri dev` runs a bare binary without a bundle id;
   `UNUserNotificationCenter` cannot be used and the app falls back to a legacy channel that may not
   show banners in the foreground.
2. **Did you allow notifications?** System Settings → Notifications → DiDaWork. The first launch asks
   once; denying it means alarms ring silently.
3. **Is the bundle properly signed?** `codesign -dvv DiDaWork.app` should print
   `Identifier=com.bugu.didawork`. Tauri's default linker-only signature is not enough for
   notifications; `tauri.conf.json` sets an ad-hoc identity to avoid this.
4. **Focus mode.** macOS may suppress banners while a Focus is on; the notification still lands in
   Notification Centre.

The startup log prints `[notify] 通知未获授权，闹钟将只有铃声` when permission is the problem.

## An alarm did not ring

- Is the group enabled, and does it repeat on today's weekday?
- Does the time range cross midnight? `clock_out` must be later than `clock_in`; night shifts need
  two groups.
- Did a skip rule suppress it? "Do not ring clock-in when already working" and "do not ring clock-out
  when already away" are on by default.
- Is another group overlapping? The back end rejects overlaps on save, but a hand-edited
  `alarms.json` can still contain one; the scheduler will fire both.
- On macOS, see the notification section above. On Linux, the notification daemon may not support
  action buttons, but the sound should still play.

## The ringtone is silent

Playback shells out to a system player:

- macOS: `afplay` (always present).
- Windows: PowerShell with WPF `MediaPlayer`.
- Linux: `ffplay`, `mpv`, `gst-play-1.0` or `cvlc` — at least one must be installed.

Also check that the folder still has an `.m4a` or `.mp3`; a folder with only a `.txt` is not a
ringtone. If the configured folder was deleted, the app falls back to the first available ringtone and
logs a warning.

## Does it work on Wayland?

Alarms do; statistics do not. Activity detection needs X11 (`XScreenSaverQueryInfo`), and there is no
Wayland equivalent that works without a portal or compositor-specific protocol. When X11 is
unavailable the monitor degrades to "no activity" instead of crashing.

## Are Windows and Linux tested?

macOS is the primary target and the platform used daily. The Windows and Linux layers are implemented
and build from the same source, but they have had less real-world exercise. Bug reports with the
platform and the relevant log lines are welcome.

## Does it use CPU or the network?

CPU: one sample per minute; a one-second sleep loop to hit the minute; a five-second alarm check.
During a ring, a modifier-key poll every 80 ms, which stops when the ring ends. There is no event tap,
no resident hook and no continuous screen capture.

Network: none. The app makes no HTTP requests and has no telemetry. The only external processes it
starts are the audio player and the system "open" helper for the licence file or a link.

## Can I edit the JSON by hand?

Yes, with the app closed. If a file fails to parse, the app renames it to `*.corrupt.json` and starts
with defaults rather than overwriting it, so a mistake is recoverable.

Keep timestamps in milliseconds and days as `YYYY-MM-DD`. Segments are half-open `[startMs, endMs)`
and are clamped and merged on read, so slightly messy data is tolerated.

## Why can't a shift cross midnight?

The model requires `clock_out > clock_in`, which keeps validation, overtime windows and shift
overlap checks simple and unambiguous. A 22:00–06:00 shift can be represented as two groups
(22:00–23:59 and 00:00–06:00); note that `24:00` is not a valid `ClockTime`, and that splitting the
shift also splits its overtime reminder.

## Does it start at login?

Not built in. Add it to your OS login items if you want it always running. Without the app running
there is no sampling, and a day with no samples is treated as "no data" rather than zero work — so
the charts stay honest, but they also stay empty.
