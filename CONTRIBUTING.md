# Contributing to Fox Launcher R

## Report a problem

[Open a bug report](https://github.com/midnitefox/fox-launcher-r/issues/new/choose) with the Fox version, Windows version, runtime version if known, and the shortest steps that reproduce the problem. Describe the expected result and what happened. For graphics issues, include the GPU model and driver version.

Issues are public. Remove usernames, folder paths, device identifiers and personal information. Share only the relevant lines from **Console**. Keep complete logs, crash dumps, saves, game files, mods and keys off the issue tracker.

## Build and test

Use Windows x64 with PowerShell 7, the Rust MSVC toolchain, Visual Studio C++ Build Tools and a Windows SDK containing `rc.exe`. The first release was built with Rust 1.98.1. Cargo uses the versions in `Cargo.lock`.

From the root of a clean checkout, close the game and run these commands in sequence.

```powershell
.\Build.ps1
.\Build.ps1 -Tests
```

The script compiles the Windows icon and application manifest before running Cargo. It reuses unchanged Windows resources and runs tests serially. The default uses one build job. To compile dependencies in parallel on a machine with spare capacity, run `.\Build.ps1 -Jobs 4`. The same option works with `-Tests`. Find the resulting executable at `target\x86_64-pc-windows-msvc\release\fox-launcher-r.exe`. Keep it in a separate writable folder for manual checks. The application locates its files relative to its executable.

The UI test renders screenshots under `target\previews` from a temporary profile with sample data. No game, private installation, artwork or mods are required for the test suite. Use disposable folders for manual import and restore checks.

## Send a change

- Keep each pull request focused. Describe visible changes and the checks you ran.
- Add regression coverage for changes to discovery, settings, mod imports or save handling.
- Use synthetic data in tests and screenshots. Never commit runtime packages, game content, personal configurations, binaries or secrets.
- Keep license notices intact and update dependency credits when changing the locked dependencies.

## Source map

| Location | Purpose |
| --- | --- |
| `ui/fox.slint` | Native window, pages, controls and review dialogs |
| `src/main.rs` and `src/model.rs` | Application state, events and settings |
| `src/setup.rs` and `src/frame.rs` | Setup checks, window behavior and cover scaling |
| `src/profiles.rs` and `src/save_ui.rs` | Profile inventory, backups and user actions |
| `bridge/slots.rs` and `bridge/save_import.rs` | Story records, staged copying and recovery |
| `src/import_ui.rs` and `bridge/mod_install.rs` | Mod review, installation and undo |
| `bridge/` | Runtime compatibility, graphics settings, hardware checks and diagnostics |
