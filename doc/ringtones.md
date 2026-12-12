# Ringtones

[← Documentation index](README.md) · [简体中文 README](../README.zh-CN.md)

A ringtone is a folder. There is no index file, no database row, and no hidden metadata — which means
users can add, replace or delete ringtones in Finder or Explorer without opening the app.

## Folder format

```
<app_data_dir>/ringtones/
  emotional-piano/                  ← folder name = display name = stored id
    nastelbom-...-clip.m4a          ← first .m4a / .mp3 by filename wins
    nastelbom-...-license.txt       ← first .txt is the license note
  love-story/
  medical/
```

Rules enforced by `domain/ringtone.rs`:

- Audio: extension `.m4a` or `.mp3`, case-insensitive. Nothing else counts; `.wav`, `.aac` and
  `.flac` are ignored, so a stray cover image or notes file cannot become a ringtone.
- License: extension `.txt`, case-insensitive, optional.
- A folder without audio is skipped entirely — it does not appear in the picker.
- Folders starting with `.` are skipped, so the `.seeded` marker and OS metadata never show up.
- The list is sorted by display name, case-insensitively.
- A folder name is the id stored in `alarms.json`, so renaming the folder breaks an existing alarm
  selection; the migration described below then points it at the first available ringtone.

## Bundled ringtones and seeding

Three CC0 tracks ship inside the bundle under `src-tauri/resources/ringtones/`:
`emotional-piano`, `love-story`, `medical`. `tauri.conf.json` lists the directory in
`bundle.resources`.

On startup, `Library::seed()` copies each bundled folder into the data directory **once**, then writes
a `.seeded` marker. The marker is checked, not the folder existence: if the user deletes a track they
dislike, it does not come back on the next launch.

Seeding failure is non-fatal. The log line is one of:

```
[ringtones] 已复制 3 个内置铃声到 <path>
[ringtones] 找不到内置铃声资源，只使用用户自己的铃声
[ringtones] 复制内置铃声失败: <error>
```

The bundle path is resolved by trying `resource_dir()/ringtones`, then
`resource_dir()/resources/ringtones`, then the source tree at `src-tauri/resources/ringtones`
(development). Tauri versions have changed how the `resources` prefix is laid out, so both packaged
shapes are accepted.

Ordering note: seeding must happen before `AppState::new`, because state construction migrates alarm
ringtone ids against the actual library. Doing it the other way around leaves the first launch with an
empty library and an alarm pointing at `glass`.

## Adding a ringtone in the app

The picker's bottom row opens a small dialog with three fields:

| Field | Required | Validation |
| --- | --- | --- |
| Name | Yes | Cleaned into a folder name (see below) |
| Audio | Yes | Must exist and be `.m4a` / `.mp3` |
| License | No | Must exist and be `.txt` |

`Library::create` builds `ringtones/<cleaned name>/`, copies the files, and rolls the directory back
if a copy fails, so no empty shell is left in the list.

Error codes, mapped to localised text in `src/features/alarms/alarmError.ts`:

| Code | Meaning |
| --- | --- |
| `nameInvalid` | Name is empty after cleaning, or starts with a dot |
| `nameTaken` | A folder with that name already exists |
| `audioInvalid` | Missing file, or not `.m4a` / `.mp3` |
| `licenseInvalid` | Missing file, or not `.txt` |
| `io` | Filesystem failure while copying |

### Name cleaning

`folder_name(raw)`:

1. Trim whitespace.
2. Replace `/ \ : * ? " < > |` and control characters with `-`.
3. Trim leading and trailing spaces and dots. Windows rejects trailing dots, and a leading dot would
   create a hidden folder the user cannot see in Finder.
4. Truncate to 48 characters.
5. Reject if the result is empty or still starts with a dot.

So `a/b:c` becomes `a-b-c`, `..hidden` becomes `hidden`, and `"   "` is rejected.

IDs coming back from configuration are also checked before building a path: empty, dot-prefixed, or
containing a slash returns `None`. This is defence in depth against `../` in a hand-edited
`alarms.json`, even though the app only writes clean ids itself.

## Listing and licence display

`Library::list()` scans on every call. The picker opens a Radix popover and calls
`list_ringtones`, so a folder dropped in Finder while the app is running appears the next time the
picker opens — no restart.

Each row shows the folder name left-aligned and, when a `.txt` exists, a document icon on the right.
Clicking the icon calls `open_ringtone_license`, which resolves the path inside the library and hands
it to the OS default application. The picker never renders the text itself.

## Playback

`platform/audio.rs` uses short-lived child processes rather than an audio library:

| Platform | Command | Loop strategy |
| --- | --- | --- |
| macOS | `afplay <file>` | Re-spawn on exit until the deadline |
| Windows | PowerShell + WPF `MediaPlayer` | Re-set the source on media-ended |
| Linux | `ffplay` / `mpv` / `gst-play-1.0` / `cvlc`, first available | Re-spawn on exit until the deadline |

Stopping means killing the process; nothing keeps running after the ring ends. The maximum duration
is `settings.ring_max_seconds` (5–300 s, default 60). Preview uses the same handle with a short
duration and is stopped when the dialog closes or another preview starts.

If the configured ringtone folder was deleted, `ringer::ring` falls back to the first available audio
in the library. If the library is empty, the alarm still posts a notification and logs
`[ringer] 没有可用的铃声文件，只弹通知`.

## Migration of legacy ids

Before 0.1.0, alarms stored system sound ids such as `glass` or `ping`. Those no longer exist. At
startup, `migrate_ringtones` runs `ringtone::normalize` on both ringtone fields:

- if the id exists in the library, leave it alone;
- otherwise use the first ringtone in the list;
- if the library is empty, change nothing — an empty library is a deliberate user action, and
  rewriting configuration would be surprising.

The migrated alarms are written back to `alarms.json` and the log notes
`[state] 已把失效的铃声换成当前铃声库里的第一首`.

## Tests

`domain/ringtone.rs` covers extension matching, name cleaning (forbidden characters, dots, length)
and normalization. `infra/ringtones.rs` covers listing with and without a licence, successful import,
duplicate name, wrong audio type, wrong licence type, seeding with a marker, and path traversal
attempts (`../`, `a/`, `..`).
