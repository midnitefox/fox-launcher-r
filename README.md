# Fox Launcher R

A native Windows launcher for managing graphics, save profiles and local mods. Keep separate playthroughs in one place, see which profile will launch, and check what a mod will install before it touches your files.

**[Download for Windows x64](https://github.com/midnitefox/fox-launcher-r/releases/latest)** · [Setup guide](docs/GUIDE.md) · [Release notes](CHANGELOG.md) · [Report a bug](https://github.com/midnitefox/fox-launcher-r/issues/new/choose)

> **Before you download**
>
> Fox requires your own game files and a compatible PC runtime with its matching shaders. The ZIP contains the launcher and documentation. You can browse settings and manage existing saves before completing setup.

![The Saves tab showing the active profile, mission names and save times](docs/saves.png)

*The Saves tab with sample profiles. Browsing a profile leaves the active one selected until you choose **Use profile**.*

## Features

| | What you can do |
| --- | --- |
| **Play** | Set the console profile, resolution, window mode, frame cap, upscaler and frame generation from the launch screen. Prepare shaders before playing. |
| **Saves** | Find new profiles and save slots automatically. Browse missions and timestamps, distinguish autosaves from manual saves, import a playthrough and restore full backups. |
| **Graphics** | Search grouped settings for display, HDR, frame pacing, world detail and image reconstruction. Save picture presets and share them as JSON. |
| **Controls** | Edit keyboard bindings and adjust supported controller settings. |
| **Mods** | Search installed files, review local ZIPs or loose files before installing, and enable individual mods when ready. New imports start disabled. |
| **PC Setup & Runtimes** | Check hardware and required files, inspect the estimated graphics memory budget, and verify or import supported libraries. |
| **Console** | Review recent output and open the local logs folder when a launch needs troubleshooting. |

Available graphics and input options depend on your hardware and runtime. Fox selects the save profile. The game decides which individual slot loads.

## First launch

1. Download the **Windows x64 ZIP** from [Releases](https://github.com/midnitefox/fox-launcher-r/releases/latest). Extract it into a writable folder.
2. Put the compatible runtime in `Runtime` beside `Fox Launcher R.exe`. Keep its matching `shader-replace` folder and supporting files together.
3. Open **Fox Launcher R**. Choose the folder usually named `Game`. Fox looks for `game_scarlett_master.exe` inside it. You can also pick the executable first.
4. Confirm the two paths, then save. Check **PC Setup** and **Runtimes** if Fox reports a missing component.

Already have progress elsewhere? Go to **Saves → Import saves** and choose the other installation’s save folder. Fox creates a separate profile and leaves the source files in place.

[Folder layout and troubleshooting](docs/GUIDE.md#installation) · [Profiles and backups](docs/GUIDE.md#profiles-and-backups) · [Installing mods](docs/GUIDE.md#installing-mods) · [Building from source](CONTRIBUTING.md#build-and-test)

## Project

Fox Launcher R is built with Rust and Slint. The application is distributed under [GPL version 3](LICENSE). See [notices](NOTICES.md) and [third-party licenses](THIRD-PARTY.txt) for credits and dependency details.

Keep saves, personal paths and raw logs out of public issues. See [how to report a problem](CONTRIBUTING.md#report-a-problem).
