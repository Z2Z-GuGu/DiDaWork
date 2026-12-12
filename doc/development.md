# Development

[← Documentation index](README.md) · [简体中文 README](../README.zh-CN.md)

## Prerequisites

| Tool | Version | Notes |
| --- | --- | --- |
| Node.js | 20+ | Vite 8 and React 19 |
| Rust | 1.85+ | The crate uses edition 2024 |
| Tauri CLI | installed via npm | `npm run tauri …` |
| Platform deps | see [Tauri prerequisites](https://tauri.app/start/prerequisites/) | Linux: WebKitGTK 4.1, `libx11`, `libxss`, app-indicator |

The JS API packages are pinned exactly (`@tauri-apps/api@2.11.1`,
`@tauri-apps/plugin-dialog@2.7.3`) to match the Rust crate versions. Do not float them: a mismatch
makes `tauri build` fail its version check, and current Rust toolchains cannot always update the
crates to match a newer JS package.

## Commands

```bash
npm install                                      # front-end dependencies
npm run tauri dev                                # Vite + Tauri, hot reload
npm run tauri build                              # bundle into src-tauri/target/release/bundle
npm run dev                                      # front end only, with the mock API
npm run typecheck                                # tsc --noEmit
npm run build                                    # type check + vite build
cargo test --manifest-path src-tauri/Cargo.toml  # Rust unit tests
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets
```

`npm run dev` runs in a plain browser using `src/dev/mock.ts`; `lib/api.ts` detects the absence of
`window.__TAURI_INTERNALS__` and swaps the implementation. This is useful for chart and layout work,
but it cannot exercise sampling, notifications or audio.

## Where to change what

| Task | Start here |
| --- | --- |
| Sampling rule, idle threshold behaviour | `domain/activity.rs` + `service/tracker.rs` |
| Day boundary, date helpers | `domain/time.rs` and `src/lib/format.ts` (keep in sync) |
| Statistics maths | `domain/stats.rs`, then `commands/stats.rs` |
| Alarm rules, overlap, overtime window | `domain/alarm.rs` |
| Scheduler, skip rules, overtime lifecycle | `service/alarm_scheduler.rs` |
| Ringing, dismissal | `service/ringer.rs` |
| Notifications | `platform/notify.rs` |
| Ringtone folder rules | `domain/ringtone.rs` + `infra/ringtones.rs` |
| UI copy | `src/i18n/messages.ts` (both languages) |
| Colours and themes | `src/index.css`, `src/lib/theme.ts` |
| Tray label and menu | `service/tray.rs` |

## Adding a setting

A setting touches five places, and missing one produces a value that silently resets:

1. `domain/settings.rs` — field, type, default, `sanitize()` bounds.
2. `commands/settings.rs` — nothing to change if the struct is passed through, but check the tray
   refresh if the value affects the label.
3. `src/lib/types.ts` — the mirrored TypeScript type.
4. `src/features/settings/SettingsPage.tsx` — the control.
5. `src/i18n/messages.ts` — label and description in Chinese and English.

`Settings` is `#[serde(default)]`, so an older `settings.json` missing the new field still loads.

## Adding UI copy

`src/i18n/messages.ts` holds one object per language with identical keys. `useI18n().t("a.b.c")`
returns the string; a missing key falls back to the key path, which makes omissions visible during
development. Add both languages in the same commit.

## Themes and modes

Colours are CSS variables on `:root` in `src/index.css`, with overrides on `[data-theme="dark"]`.
The statistics mode adds a second dimension:

```css
[data-mode="fish"][data-theme="light"] { … }   /* ayu-light */
[data-mode="fish"][data-theme="dark"]  { … }   /* acrylic-dark */
```

`useTheme(theme, mode)` writes both attributes on `<html>`. The resolved theme and mode are cached in
`localStorage` (`didawork.theme`, `didawork.mode`) and applied in `main.tsx` before the first paint,
so startup does not flash the wrong palette when settings have not loaded yet.

To add a palette, add a block under the two mode/theme selectors and a value in the mode switch; do
not hard-code colours in components.

## Icons

| Asset | Source | Generation |
| --- | --- | --- |
| App icon (Dock, bundles) | `doc/icon/DiDaWork-icon.png` | `npx tauri icon doc/icon/DiDaWork-icon.png` |
| macOS tray icon | `doc/icon/DiDaWork-icon-dark.png` | `icons/tray-mac.png`, grayscale + alpha, used with `icon_as_template(true)` |
| Windows / Linux tray icon | same dark source | `icons/tray.png`, white-backed 88 px |

The macOS tray icon is a template image: only the alpha channel matters, and the system draws it
black on a light menu bar and white on a dark one. The conversion used to produce it:

```python
from PIL import Image
im = Image.open("doc/icon/DiDaWork-icon-dark.png").convert("RGBA")
# white background → transparent, dark glyph → opaque, antialiased edges in between
alpha = im.convert("L").point(lambda v: max(0, min(255, (249 - v) * 255 // 249)))
im.putalpha(alpha)
im = im.crop(im.getbbox())
# re-pad to 90% of the canvas, then resize to 88 px
```

Windows and Linux have no template concept, so they keep a white-backed rounded icon; a pure black
glyph would disappear on a dark taskbar. After changing the source, regenerate with
`sips -Z 88`.

## Packaging

```bash
npm run tauri build
```

`tauri.conf.json` sets `bundle.targets: "all"` and bundles `resources/ringtones`. On macOS the output
is `DiDaWork.app` and a `.dmg` under `src-tauri/target/release/bundle/`. The window has no system title
bar: macOS uses `titleBarStyle: Overlay` with hidden title and traffic lights at `(18, 22)`; Windows
and Linux call `set_decorations(false)` and draw their own controls.

### macOS signing

`bundle.macOS.signingIdentity` is `"-"`, an ad-hoc signature. This is required for notifications:
`UserNotifications` records permission against the signing identity, and an unsigned bundle is
treated as untrusted without any error.

```bash
codesign -dvv src-tauri/target/release/bundle/macos/DiDaWork.app
# expect Identifier=com.bugu.didawork
```

For distribution, override with a Developer ID:

```bash
APPLE_SIGNING_IDENTITY="Developer ID Application: …" npm run tauri build
```

Ad-hoc signed apps are not notarised; other machines will need to allow them in System Settings.

### Version numbers

Three files carry a version and they must agree before a release:

- `package.json`
- `src-tauri/tauri.conf.json`
- `src-tauri/Cargo.toml`

`CHANGELOG.md` follows Keep a Changelog: unreleased work goes under `[Unreleased]`, and a release
moves it into a dated section. Git tags are `vX.Y.Z`.

## Release checklist

1. `cargo test` and `npm run typecheck` pass.
2. Versions agree in the three files; `CHANGELOG.md` has a dated section.
3. `npm run tauri build` succeeds.
4. `codesign -dvv` reports the expected identifier.
5. Install the packaged app (not `tauri dev`) and verify:
   - the menu bar icon appears and follows light/dark appearance;
   - a notification actually shows, with the dismiss button on macOS;
   - the ringtone plays, loops and stops at the configured duration;
   - both Shift keys dismiss the ring;
   - closing the window hides it and the tray still updates today's total.
6. Tag the commit and attach the bundles to the release.

## Repository settings

The public-facing bits of the repository are not in the code, so they are listed here:

- **Social preview**: upload `doc/images/social-preview.png` (1280 × 640) under
  Settings → General → Social preview.
- **Description**: "A local-first desktop work timer and clock-in / clock-out alarm for macOS,
  Windows and Linux."
- **Topics**: `tauri`, `rust`, `react`, `typescript`, `time-tracking`, `productivity`, `menu-bar`,
  `desktop-app`, `local-first`.
- **Images**: README assets live in `doc/images/`; `doc/private/` is gitignored and is for local
  drafts and reference screenshots.

## Testing notes

The Rust suite is the safety net for the parts that are hard to eyeball: the state machine, day
boundaries, statistics, alarm validation, overtime lifecycle, ringtone naming and atomic storage.
Tests are written with Chinese function names, matching the surrounding code style.

When adding a rule to `domain/`, add a test that fails without it. UI behaviour (chart layout, tray
labels) is checked by running the app; the repository does not have an end-to-end harness.

## Style

- Rust: `rustfmt`, no `unwrap()` on user-controlled paths, recover poisoned locks with
  `unwrap_or_else(|err| err.into_inner())`.
- TypeScript: strict mode, no `any` in shared types, components stay presentational and receive
  ready-to-render data.
- Comments explain *why* a non-obvious rule exists. The 06:00 boundary, the "end at last input" rule
  and the overtime lifecycle all have a one-paragraph rationale next to the code.
- No network calls, no telemetry, no analytics SDK. This is a product constraint, not a preference.
