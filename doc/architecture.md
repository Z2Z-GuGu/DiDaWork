# Architecture

[← Documentation index](README.md) · [简体中文 README](../README.zh-CN.md)

DiDaWork is a Tauri 2 application: a Rust process owns all state and system access, a React WebView
renders it. The two talk over a small command surface (WebView → Rust) and five events
(Rust → WebView). Everything else is internal.

## Shape of the app

```text
┌──────────────────────────── React (WebView) ────────────────────────────┐
│  features/dashboard · alarms · settings · ring banner                   │
│  AppDataProvider: loads settings/alarms/status, subscribes to events    │
└───────────────┬──────────────────────────────────────▲──────────────────┘
                │ invoke(command)                      │ emit(event)
┌───────────────▼──────────────────────────────────────┴──────────────────┐
│ commands/        translate arguments, call one capability, emit events  │
├─────────────────────────────────────────────────────────────────────────┤
│ service/         tracker thread · alarm scheduler · ringer · tray       │
├─────────────────────────────────────────────────────────────────────────┤
│ domain/          activity · alarm · stats · settings · time · ringtone  │
│                  pure functions and data types, zero I/O                │
├─────────────────────────────────────────────────────────────────────────┤
│ infra/           Store (JSON + cache) · ringtone Library · id           │
│ platform/        InputMonitor · ShortcutWatcher · audio · notify        │
└─────────────────────────────────────────────────────────────────────────┘
```

Dependencies point downward only. `domain/` does not import `infra/` or `platform/`; `platform/`
does not know about `service/`. That is what makes the rules testable with plain `cargo test`.

## Layers

| Layer | Responsibility | May depend on |
| --- | --- | --- |
| `commands/` | IPC surface. Parse optional arguments, delegate to state or a service, emit events. No business rules. | `service`, `domain`, `state` |
| `service/` | Background threads and orchestration: sampling, scheduling, ringing, tray labels, window helpers. | `domain`, `infra`, `platform`, `state` |
| `domain/` | Activity state machine, alarm model and validation, statistics aggregation, settings, time boundaries, ringtone naming. | `chrono`, `serde` only |
| `infra/` | Persistence (`Store`), ringtone scanning and copying (`Library`), id generation. | `domain` |
| `platform/` | OS capabilities behind two traits plus audio and notifications. | `domain` |
| `state.rs` | Process-wide shared state with fine-grained locks. | all of the above |

Three rules keep this from eroding:

1. **`domain/` never touches the filesystem, the clock or an OS API.** Time is passed in as `now_ms`;
   paths are passed in as arguments. Otherwise the tests would need a real clock and a real disk.
2. **`platform/` exposes only `InputMonitor` and `ShortcutWatcher`.** Adding a platform means
   implementing two traits; nothing above changes.
3. **`commands/` does not re-implement rules.** It calls `domain::alarm::validate` rather than
   checking overlaps itself, so the UI cannot bypass a rule by calling a different command.

## Command surface

All commands are registered in `src-tauri/src/lib.rs`. The TypeScript wrappers live in
`src/lib/api.ts`.

| Module | Commands | Notes |
| --- | --- | --- |
| Settings | `get_settings`, `save_settings` | `save_settings` sanitises, persists, refreshes the tray, then emits `settings-changed` |
| Alarms | `list_alarms`, `save_alarm`, `delete_alarm`, `set_alarm_enabled` | `save_alarm` validates and rejects overlaps with `code: "overlap"` |
| Statistics | `get_live_status`, `get_day_summary`, `get_trend`, `get_timeline`, `get_heatmap` | All four chart commands go through `day_view()` so the mode applies consistently |
| App | `get_app_info`, `list_ringtones`, `preview_ringtone`, `add_ringtone`, `open_ringtone_license`, `dismiss_ring`, `open_url`, `open_data_dir`, `open_main_window`, `quit_app` | `get_app_info` returns version, platform and data directory |

Optional arguments are `Option<String>` on the Rust side and `date?: string` on the TS side, so
`get_day_summary()` defaults to today.

## Events

Names are centralised in `src-tauri/src/events.rs`; the front end subscribes in
`src/app/AppDataProvider.tsx`.

| Event | Payload | Emitted when |
| --- | --- | --- |
| `live-status` | `LiveStatus` | Every tracker sample (once a minute), and once at startup |
| `settings-changed` | `Settings` | After a successful save |
| `alarms-changed` | `Alarm[]` | After a successful create/update/delete/toggle |
| `ring-start` | `RingInfo` | A ring session begins |
| `ring-end` | none | A session is dismissed or auto-stopped |

`LiveStatus` carries `isActive`, `segmentStartMs`, `todayActiveMs`, `lastSampleMs` and `lastInputMs`.
`todayActiveMs` already follows the selected statistics mode, so the sidebar badge and the tray label
do not need to know about modes.

## Shared state and locking

`AppState` is wrapped in `Arc` and managed by Tauri (`SharedState = Arc<AppState>`).

| Field | Lock | Why |
| --- | --- | --- |
| `store` | internal `Mutex<HashMap>` cache | Month files are cached; writes are short |
| `settings` | `RwLock` | Read on every sample, written rarely |
| `alarms` | `RwLock` | Same pattern; the scheduler reads a snapshot |
| `tracker` | `Mutex<ActivityTracker>` | Only the tracker thread and statistics commands touch it |
| `live` | `RwLock<LiveStatus>` | Written once per sample, read by commands and the tray |
| `ring` | `Mutex<Option<RingSession>>` | At most one session at a time by construction |
| `ringtones` | none (immutable root) | The library is a path plus scan-on-demand |

Every lock recovers from poisoning with `unwrap_or_else(|err| err.into_inner())`. A panic in one
command should not take down background sampling for the rest of the session.

`AppState::settings()` and `alarms()` return clones rather than guards. This avoids holding a read
lock across a disk write or an event emit, at the cost of a small allocation — fine at this scale.

## Threads

| Thread | Cadence | Work |
| --- | --- | --- |
| Main / UI | event-driven | Tauri event loop, command handlers |
| Tracker | sleeps 1 s, samples every 60 s | Sample input, roll the day, feed the state machine, persist closed segments, refresh status, update tray |
| Alarm scheduler | every 5 s | Match the current minute against alarms, handle overtime, start rings |
| Dismiss watcher | every 80 ms, **only while ringing** | Poll the configured modifier pair |
| Auto-stop | one-shot, after `ring_max_seconds` | End the ring session |

The 1 s tick exists only to hit the minute boundary without drift; the actual work happens once per
minute. Nothing polls at high frequency outside a ring.

## Process lifecycle

- **macOS**: activation policy is `Accessory`, so there is no Dock icon. The app lives in the menu bar.
- **Window close** is intercepted: `CloseRequested` calls `prevent_close()` and hides the window.
  Quitting goes through the tray menu or `quit_app`.
- **Exit**: on `RunEvent::ExitRequested`, `state.flush()` force-closes the in-progress segment and
  writes it, then any ringtone preview process is stopped.
- **Startup order matters**: the bundled ringtones are seeded into the data directory *before*
  `AppState::new`, because state initialisation migrates alarm ringtone ids against the real library.
  Seeding after construction would leave the first launch with an empty library.

## Storage

There is no database. One user, a few dozen segments per day, and a requirement that users can open,
read and back up their own data make JSON the right size of tool.

```
<app_data_dir>/
  settings.json
  alarms.json
  activity/2026-12.json      { "2026-12-12": [ { "startMs": ..., "endMs": ... } ] }
  ringtones/<name>/...
```

`Store` keeps month files in memory after the first read. Writes go to `<file>.tmp` and are renamed
into place; if the rename is refused (macOS provenance attributes, files created by another signed
binary), it falls back to remove-then-rename and finally a direct write. A corrupt JSON file is
renamed to `*.corrupt.json` instead of being silently overwritten, so the user can recover it.

Segments are clamped to the statistical day and coalesced before every write, so the file never
accumulates overlapping or one-second fragments.

## Front end

```
src/
  app/AppDataProvider.tsx   loads settings + alarms + live status, wires all five events
  app/navigation.ts         sidebar items
  features/dashboard/       summary card, trend, timeline, heatmap
  features/alarms/          list, editor, ringtone picker, add-ringtone dialog
  features/settings/        settings sections
  features/ring/            in-app ringing banner
  components/charts/        Heatmap, TimelineRows, TrendChart
  components/layout/        Shell, PageHeader, Row, Section, WindowControls
  components/ui/            shadcn-style primitives
  lib/api.ts                typed invoke wrappers
  lib/types.ts              shared types mirroring the Rust structs
  lib/format.ts             duration and date helpers, DAY_START_HOUR
  lib/theme.ts              theme + mode resolution, localStorage cache
  dev/mock.ts               browser-only mock API
```

`lib/api.ts` detects a browser environment and swaps in `dev/mock.ts`, so `npm run dev` works without
the Rust side. The mock returns fresh arrays on every `listRingtones()` call on purpose — returning a
shared reference once hid a reset bug in the alarm editor.

Charts receive ready-to-render arrays. The WebView never iterates over a year of raw segments; the
heatmap endpoint returns at most 53 × 7 cells with levels already computed.

## Tradeoffs worth knowing

- **Polling instead of event taps.** A `CGEventTap` (macOS) or low-level hook (Windows) would give
  exact timestamps but requires accessibility permissions and a resident callback. Reading an OS
  counter once a minute is close to free and needs no permission. The cost is one-minute resolution,
  which is fine for hours-long statistics.
- **Minute granularity is a product decision.** Finer sampling would not make the charts more useful
  and would make the state machine's "last input" rule harder to reason about.
- **Aggregation in Rust.** Sending raw segments to the WebView and reducing there would duplicate the
  day boundary and mode logic in two languages. The back end returns final values.
- **No self-drawn alarm window.** Notifications are owned by the OS, appear above full-screen apps,
  and can carry an action button on macOS and Linux. A custom window would have to fight focus.
- **JSON over SQLite.** Queries are "one day" or "a date range"; a BTreeMap per month is enough, and
  users can inspect the file. The tradeoff is rewriting a whole month file per checkpoint — a few
  kilobytes, every five minutes.
