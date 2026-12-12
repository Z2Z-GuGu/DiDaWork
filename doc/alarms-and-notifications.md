# Alarms, notifications and ringing

[← Documentation index](README.md) · [简体中文 README](../README.zh-CN.md)

An alarm group is a pair: clock-in and clock-out. It rings through the system notification centre and
a looping audio file — never through a window the app draws itself.

## Model and validation

`domain/alarm.rs`:

```rust
struct Alarm {
    id: String,
    label: String,
    clock_in: ClockTime,   // "09:00"
    clock_out: ClockTime,  // "18:00"
    ringtone_in: String,   // folder name in the ringtone library
    ringtone_out: String,
    weekdays: Vec<bool>,   // Monday → Sunday, exactly 7
    enabled: bool,
}
```

`ClockTime` serialises as `"HH:MM"`, so `alarms.json` stays readable. `validate(alarm, others)`
returns a machine-readable code that the UI turns into a localised message:

| Code | Condition |
| --- | --- |
| `labelRequired` | Label is empty or whitespace |
| `weekdaysInvalid` | `weekdays.len() != 7` |
| `weekdaysRequired` | No day selected |
| `rangeInvalid` | `clock_out <= clock_in` |
| `overlap` | Shares at least one enabled weekday and the ranges intersect |

Overlap uses half-open intervals: `09:00–12:00` and `12:00–13:00` are adjacent, not overlapping.
The `overlap` error carries the ids of the conflicting alarms so the UI can name them.

Ranges may not cross midnight (`clock_out > clock_in` is required). Night shifts that span midnight
are not supported by the model; splitting them into two groups is the workaround.

## Scheduler

`service/alarm_scheduler.rs` checks every five seconds. Five seconds is enough to never miss a
minute, and cheap enough to ignore.

For each alarm, three things are evaluated in order:

1. **Overtime lifecycle** — if the alarm is active today and the clock is past its clock-out, record
   whether the user is currently active.
2. **Clock-in / clock-out** — `due_kind` returns `ClockIn` if the current local hour and minute equal
   `clock_in`, `ClockOut` if they equal `clock_out`, otherwise nothing.
3. **Overtime reminder** — if enabled, the user is active, the overtime is not finished, and the
   interval condition holds.

Deduplication uses a per-day `HashSet` keyed by `id|kind|minuteOfDay`, so a five-second loop can
never ring the same alarm twice in a minute. The whole `DayLog` resets when the calendar date changes.

### Skip rules

| Setting | Effect |
| --- | --- |
| `skip_clock_in_when_active` | Do not ring clock-in if the tracker already sees activity |
| `skip_clock_out_when_idle` | Do not ring clock-out if the tracker sees no activity |

The point is to avoid telling someone "start working" while they are typing, or "go home" when they
left an hour ago. Overtime reminders ignore both switches; they already require activity.

### Overtime: two boundaries

Naively, "remind me after clock-out while I am still working" would keep nagging all evening, and
would still nag about the morning shift during the afternoon. The implementation has two boundaries.

**Space — until the next shift starts.** `overtime_window_end(alarm, all, date)` returns the smallest
`clock_in` among the other alarms that are active that day and start after this alarm's clock-out. If
there is none, the window ends at 24:00. With 09:00–12:00 and 14:00–18:00, the morning group can only
remind in `[12:00, 14:00)`; from 14:00 the afternoon group owns the day.

**Lifecycle — stop when the user stops.** `DayLog` keeps two sets keyed by `id|clock_outMinutes`:

- `overtime_active`: this alarm has seen the user working after clock-out;
- `overtime_ended`: the user then went idle, so this overtime is over for the day.

Once ended, later activity does not revive it. This is why 12:10 (first nudge), 12:15 (stop typing),
and 13:45 (start early) produce exactly one morning reminder rather than a stream until 14:00.
Changing `clock_out` in settings produces a new key, which intentionally starts a fresh lifecycle.

Reminder times are `(now - clock_out) % interval == 0`, with `now` strictly between clock-out and the
window end. With a 10-minute interval the morning group fires at 12:10, 12:20, … 13:50 — eleven times
if the user never stops.

### Sequence

```text
scheduler (5 s)                     ringer                    OS
    │ due_kind / overtime_due          │                       │
    ├────────────── ring(info) ───────►│                       │
    │                                 ├─ play ringtone ──────►│ (afplay / PowerShell / ffplay…)
    │                                 ├─ emit ring-start ────► WebView banner
    │                                 ├─ tray: ringing       │
    │                                 └─ notify ─────────────► notification (with action)
    │                                 │                       │
user dismisses (4 possible paths) ───► dismiss() ── stop sound, clear notification, emit ring-end
```

## Ring session

`service/ringer.rs` owns a `RingSession` stored in `state.ring`:

- `started_ms` — identity of this ring, used to reject stale notification actions;
- `sound` — `SoundHandle` for the child process playing the file;
- `watcher_stop` — an `AtomicBool` that ends the dismiss watcher.

`ring()` first calls `dismiss()` so a new alarm replaces an ongoing one instead of stacking audio. It
resolves the ringtone folder to an audio path, falling back to the first ringtone in the library if
the configured one was deleted. Then it:

1. starts playback with `ring_max_seconds`;
2. emits `ring-start` and marks the tray as ringing;
3. posts the notification;
4. spawns the dismiss watcher (80 ms poll, only while ringing);
5. spawns a one-shot auto-stop after `ring_max_seconds`.

`dismiss()` is idempotent: it takes the session out of the slot, stops the watcher, kills the child
process, clears delivered notifications, emits `ring-end`, and un-greys the tray item. Calling it
twice is harmless.

`dismiss_session(started_ms)` compares the stored session id first. Notification actions can be
clicked long after they were delivered; an old notification must not silence a newer alarm.

## Dismiss paths

| Path | Platform | Mechanism |
| --- | --- | --- |
| Notification button | macOS, Linux | `UNNotificationAction` / freedesktop `action("dismiss", …)` |
| Tray menu | all | "Dismiss alarm" item, disabled when nothing is ringing |
| In-app banner | all | `ring-start` event renders `features/ring/RingBanner.tsx` |
| Both Shift keys | all | `ShortcutWatcher`, configurable to Shift / Control / Alt |

The shortcut watcher is created only for the lifetime of a ring, so there is no permanent keyboard
polling. It reads modifier state through the OS (`CGEventSourceKeyState`, `GetAsyncKeyState`,
`XQueryKeymap`), not by installing a hook.

## Notifications per platform

`platform/notify.rs` hides three implementations behind one `alarm(app, notice, on_action)` call.

| Platform | Backend | Action button | Notes |
| --- | --- | --- | --- |
| macOS (bundled) | `UNUserNotificationCenter` | Yes | Category with a `UNNotificationAction`; `willPresent` returns banner + list so it shows while the app is frontmost; delivered notifications are removed when the ring ends |
| macOS (`tauri dev`) | `mac-notification-sys` | No | A bare binary has no bundle id; the new API throws. This fallback borrows Terminal's identity |
| Linux | `notify-rust` | Yes | Freedesktop actions; if the daemon does not support them, the button is simply absent |
| Windows | `tauri-plugin-notification` | No | WinRT toasts need toast XML and an AUMID to carry buttons, which the plugin does not expose; use the tray or the shortcut |

The notification body is `"<what to do> · <HH:MM>"`, in the configured language. The TTL is
`max(ring_max_seconds, 10)` seconds so the notification does not vanish before the sound stops.

### Why not `NSUserNotification`

The first implementation used `NSUserNotification` through `mac-notification-sys`. It has been
deprecated since macOS 11 and became unreliable: the same build would show a notification sometimes
and stay silent other times, with no error and no permission concept. `UserNotifications` gives three
deterministic behaviours:

1. **Authorisation.** `requestAuthorizationWithOptions:` asks once. Without permission the log says
   `[notify] 通知未获授权，闹钟将只有铃声`, and `addNotificationRequest` fails with
   `UNErrorDomain error 1` instead of disappearing silently.
2. **Foreground delivery.** `willPresent` returns banner + list, overriding the default suppression
   when the app is active.
3. **Withdrawal.** `removeDeliveredNotificationsWithIdentifiers:` removes the notification when the
   ring ends, so the notification centre does not keep a stale alarm.

### macOS requires a signed bundle

`UserNotifications` ties the notification permission to the code-signing identity. Tauri's default
bundle is only linker-signed (adhoc), which the system treats as an unknown identity: notifications
never appear and nothing is logged. `tauri.conf.json` therefore sets
`bundle.macOS.signingIdentity: "-"` so even local builds are properly ad-hoc signed;
`codesign -dvv` should report `Identifier=com.bugu.didawork`. Distributing a real build means
overriding this with `APPLE_SIGNING_IDENTITY`.

Because `npm run tauri dev` runs `target/debug/didawork`, which has no `.app` and no bundle id,
`UNUserNotificationCenter` is unusable there. The app logs
`[notify] 开发模式：没有 bundle id，通知走降级通道（前台可能不弹）` and uses the legacy channel.
**Notification behaviour must be verified with the packaged app.**

## Audio backend

`platform/audio.rs` avoids bundling a decoder by delegating to a short-lived child process:

| Platform | Command |
| --- | --- |
| macOS | `afplay` |
| Windows | PowerShell + WPF `MediaPlayer` |
| Linux | first available of `ffplay`, `mpv`, `gst-play-1.0`, `cvlc` |

The process loops the file until the maximum duration is reached or the handle is stopped. Stopping
kills the process; there is no long-running audio service. A preview uses the same mechanism with a
short duration and is stopped when the picker closes.

## Tests

`domain/alarm.rs` covers time parsing, overlap detection (including adjacent ranges and different
weekdays), range validation, the overtime window ending at the next clock-in, and the eleven
reminders between 12:00 and 14:00.

`service/alarm_scheduler.rs` covers the overtime lifecycle: seen active then idle ends it; an idle
start without prior activity does not; the state clears across days; changing clock-out resets it.
