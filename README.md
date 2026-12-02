# Wisp

Lightweight desktop widgets for Windows. A modern replacement for Rainmeter that also runs
Rainmeter skins, redraws only what changes, and pauses when nobody can see it.

- **wisp.exe** draws the widgets (Rust, Direct2D). About 0.4% of one CPU core with ten widgets on
  screen, close to zero when they're covered, 15–25 MB of memory.
- **Wisp Hub** (`WispHub.exe`) is the control centre: turn Wisp and Rainmeter skins on and off,
  pick skin variants, import `.rmskin` packages, see live CPU and memory use, and change settings.
  It only runs while open.
- **WispSetup.exe** installs both for the current user (no admin needed).

## Install

Run `WispSetup.exe`. It installs into `%LOCALAPPDATA%\Programs\Wisp`, adds Wisp and Wisp Hub to the
Start menu, can start Wisp when you sign in, and adds Wisp to Settings > Apps with an uninstaller.
Your skins and settings live in `%USERPROFILE%\Wisp` and are kept when you update or uninstall
(the uninstaller asks).

Silent install: `WispSetup.exe /S`. Silent uninstall: `"Uninstall Wisp.exe" /uninstall /S`.

## Use

- Left-click the tray icon to open Wisp Hub; right-click it (or any widget) for the quick menu.
- Drag a widget to move it; Wisp remembers where.
- Write your own widgets: [SKIN-FORMAT.md](SKIN-FORMAT.md).
- Rainmeter skins and what's supported: [RAINMETER.md](RAINMETER.md).

## Build

Needs Rust (stable, MSVC). The Hub and installer are built with the C# compiler that ships with
Windows, so no .NET SDK is needed.

```powershell
powershell -ExecutionPolicy Bypass -File build.ps1
```

Output goes to `dist\`: `wisp.exe`, `WispHub.exe`, `WispSetup.exe`, `Wisp.ico` and the guides.
To sign the exes (so Smart App Control trusts them), see the top of `build.ps1`.

Tests: `cargo test --release` (formula engine, Rainmeter actions, INI variables, time and number
formatting).

## Layout

| Path | What |
|---|---|
| `src/main.rs` | App state, tray, menus, pausing, hot reload, messages from Wisp Hub |
| `src/render.rs` | Direct2D renderer with dirty-rectangle repainting |
| `src/stats.rs` | System data: CPU, memory, disks, network, battery, recycle bin |
| `src/skin.rs` | Wisp's TOML skin format |
| `src/rm/` | Rainmeter compatibility: INI parser, formulas, measures, meters, actions |
| `hub/` | Wisp Hub (WPF) |
| `installer/` | WispSetup |
