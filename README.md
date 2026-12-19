# Fox Launcher R

A native Windows launcher for managing graphics, save profiles and local mods. Keep separate playthroughs in one place, see which profile will launch, and check what a mod will install before it touches your files.

**[Download for Windows x64](https://github.com/midnitefox/fox-launcher-r/releases/latest)** · [Setup guide](docs/GUIDE.md) · [Release notes](CHANGELOG.md) · [Report a bug](https://github.com/midnitefox/fox-launcher-r/issues/new/choose)

> **Windows x64 · Version 1.1.0**
>
> The portable ZIP includes Fox Runtime, matching shaders, SDL3 and VISE Menu. Supply your own game folder and `game_scarlett_master.exe`. First setup needs internet access to get Direct3D 12 Agility from Microsoft.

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

1. Download the **Windows x64 ZIP** from [Releases](https://github.com/midnitefox/fox-launcher-r/releases/latest) and extract the entire ZIP into a new writable folder.
2. Open `Fox Launcher R.exe`. Choose the folder usually named `Game`. Fox looks for `game_scarlett_master.exe` inside it. You can also pick the executable first.
3. Confirm the paths and select **Save & get Direct3D**. Fox downloads and verifies the required Microsoft files if needed.
4. If Fox finds existing saves, review the missions and times. Import a separate copy, then select **Use profile**. You can skip this step and import later under **Saves**.

### VISE Menu

The menu is enabled by default for offline story mode on supported build `1.0.2.1`. Once you can control your character, press **Insert** or hold **RB / R1** and tap **D-pad Left**. Open **Mods → VISE & plugins** to see the controls or disable the menu before launch. No gameplay cheats are preselected by Fox.

### Already using Fox?

Keep your previous installation intact. [Follow the upgrade guide](docs/GUIDE.md#updating) to bring your saves across without overwriting existing mods or controller files.

[Folder layout and troubleshooting](docs/GUIDE.md#installation) · [Profiles and backups](docs/GUIDE.md#profiles-and-backups) · [Installing mods](docs/GUIDE.md#installing-mods) · [Building from source](CONTRIBUTING.md#build-and-test)

## Project

Fox Launcher R is built with Rust and Slint. The application is distributed under [GPL version 3](LICENSE). See [notices](NOTICES.md) and [third-party licenses](THIRD-PARTY.txt) for credits and dependency details.

Keep saves, personal paths and raw logs out of public issues. See [how to report a problem](CONTRIBUTING.md#report-a-problem).
