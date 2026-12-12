# DiDaWork — Technical Documentation

English · [简体中文 README](../README.zh-CN.md)

These notes describe how DiDaWork works internally: the layering, the sampling model, the statistics
math, the alarm lifecycle, and the platform-specific pieces. They are aimed at someone who wants to
modify the code or verify a behaviour, not at end users. For installation and screenshots see the
[project README](../README.md).

If you only read one page, read [Architecture](architecture.md). The rest go deeper on one subsystem
each.

| Document | Contents |
| --- | --- |
| [Architecture](architecture.md) | Layers, dependency rules, command and event contracts, shared state, threads |
| [Activity tracking](activity-tracking.md) | One-minute sampling, the activity state machine, per-platform detection, persistence |
| [Statistics](statistics.md) | The 06:00 day, the four views, daily average rules, heatmap levels, slacking math |
| [Alarms and notifications](alarms-and-notifications.md) | Validation, scheduler, overtime lifecycle, ringing session, macOS signing |
| [Ringtones](ringtones.md) | Folder-as-ringtone format, seeding, custom imports, playback backends |
| [Development](development.md) | Build, test, package, icons, themes, release checklist |
| [FAQ](faq.md) | Behaviour questions and troubleshooting |

## Conventions used here

- Paths are relative to the repository root, for example `src-tauri/src/domain/activity.rs`.
- "Day" always means the **statistical day**, 06:00 → next 06:00, unless "calendar day" is written
  explicitly.
- Timestamps are Unix milliseconds (`i64`); durations are milliseconds unless a unit is given.
- The code is the source of truth. If a document and the code disagree, the code is right and the
  document should be fixed.

## Repository map

```
src-tauri/src/        Rust back end (Tauri 2)
  commands/           IPC entry points called from the WebView
  service/            Threads and orchestration: tracker, scheduler, ringer, tray, window
  domain/             Pure rules: activity, alarm, stats, settings, time, ringtone
  infra/              JSON store, ringtone library, id generation
  platform/           OS-specific input, shortcut, audio and notification code
src/                  React 19 front end
  app/                Data provider and navigation
  features/           dashboard, alarms, settings, ring banner
  components/         ui primitives, layout, charts
  lib/                API wrapper, types, formatting, theme
doc/                  This documentation and public images
```
