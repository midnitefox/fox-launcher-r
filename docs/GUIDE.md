# Fox Launcher R guide

[Download the latest release](https://github.com/midnitefox/fox-launcher-r/releases/latest) · [Features](../README.md) · [Changes](../CHANGELOG.md)

## Installation

Use a writable local folder on Windows x64. Extract the entire ZIP before opening Fox. Keep a separate copy of any progress you already have.

Fox needs a compatible runtime package. Keep its files together with the executable supplied by the runtime. The following layout shows the important locations. Your runtime may include other files or use an existing compatible executable name.

```text
Fox Launcher R/
  Fox Launcher R.exe
  Runtime/
    fox-runtime.exe
    shader-replace/
      … matching shader files …
    D3D12/
      D3D12Core.dll
```

Keep your game files in their original installation. During **Game setup**, point Fox to the game folder and the executable inside that folder. Selecting one often fills in the other.

```text
Game/
  game_scarlett_master.exe
  appdata0.rpf
  data/
    ttdb/
      graphics/
        ttdb_graphics.ttpf
```

These are the files Fox checks during setup. Keep the rest of the installation intact. A successful path check cannot guarantee that the full installation is complete.

**Set up later** lets you explore Fox before filling in both paths. Return to **Play → Game setup** whenever you move the installation. **Runtimes** handles selected supporting libraries. Supply the core runtime and shader package separately.

## Profiles and backups

**Play** shows the active profile and its newest readable mission. **Saves** lists profiles, individual slots and local backups. The green **Active** label identifies the profile Fox will use. Select a row to look inside, then choose **Use profile** only when you want to switch.

| Action | What happens |
| --- | --- |
| **New profile** | Starts with empty story progress and a copy of the active launcher settings and controls. Shared mods remain installed. |
| **Rename** | Changes the display name. The underlying folder stays put. |
| **Import saves** | Creates a separate profile from another installation, data folder, saves folder or backup. If the active profile has story saves, Fox first creates a local backup. |
| **Back up** | Creates and verifies a copy of the viewed profile’s full save folder. |
| **Backups → Restore** | Replaces the viewed profile’s whole save folder, including player data and in-game preferences. Fox keeps the previous folder under **Before restore** when one exists. |
| **Open folder** | Opens the viewed profile’s saves in File Explorer. |

Close the game before switching profiles or changing progress. Review the destination name and incoming slots before restoring. To undo a restore, open **Backups** for the same profile and review the corresponding **Before restore** entry.

Fox checks the main data folder and local folders under `Profiles`. It scans again after a session, on opening Saves and about every five seconds while idle on Play or Saves. Use **Refresh** to check immediately. For saves stored elsewhere, choose **Import saves**. You can select an installation containing `data\7952987A\saves`, the `data` or `7952987A` folder, `saves` itself or a Fox backup.

Times appear in your local time zone. **Modified** identifies a file timestamp when Fox could not read the original save time. An unfamiliar slot can appear without a mission or type. Fox checks the files it copies, but a different game version or account may still prevent loading.

Local backups live on the same drive. Keep a separate copy on another drive for recovery after disk failure.

## Installing mods

1. Close the game. Open **Mods → Install mod**. Choose a ZIP or loose files from one folder.
2. Choose the loader specified by the author if Fox asks. Check the destination and each file in the review.
3. Select **Install disabled**. Review the new entries under **Last install** before enabling them. Enable any required parent loader too.
4. Launch when ready. **Refresh** rescans the configured folders after manual changes.

| Destination | Supported files |
| --- | --- |
| Native mods | Windows x64 mod DLLs and native ASIs in `mods`. An additional configured mods folder can take priority. |
| VISE | Plugin ASIs and Luau scripts. Scripts require the Luau plugin. |
| ScriptHook VI | ASIs in `mods\shvi\plugins` when Fox detects the loader in the standard native folder. |

Install required loaders separately. The importer accepts up to 64 entries and 64 MiB unpacked. Companion INI and JSON files need matching base names. Use the author’s setup instructions for installers, asset replacements and complex folder layouts. Fox refuses to overwrite conflicting files. Review and back up any existing installation before a manual update.

**Undo install** applies to the most recent install in the same session and profile. Disable the imported files first. Fox moves the unchanged files to `Fox Mod Backups` beside the runtime. Changed files require manual review.

Mods can run code on your PC. Use sources you trust. File checks cannot certify safety or game compatibility. A switch shows the file’s enabled state on disk. A missing dependency, disabled parent loader or higher-priority copy can still prevent it from loading.

## Graphics and controls

Use **Settings** to search across categories. Changes save automatically and apply on the next game launch. **Settings → Game & Paths** contains picture presets. Importing a preset adds it to the list. Select **Apply** to use its values. Exported JSON files go into `Picture Presets`.

Estimated VRAM is a planning aid. Frame generation and upscaling depend on the runtime, installed libraries and GPU. Check **Runtimes** for supporting components. Choose a component to see which download or local import options are available.

For a custom cover, place a 16∶9 PNG named `cover.png` beside the launcher and reopen it.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Setup rejects a file | Select `game_scarlett_master.exe` inside the same `Game` folder. Keep the runtime executable separate. |
| Missing runtime or shaders | Confirm the layout above and check **Settings → Game & Paths** for a stale shader override. |
| Missing Direct3D 12 core | Review the Agility SDK entry in **Runtimes**. |
| A save is missing | Confirm the active profile and use **Refresh**. For another installation choose **Import saves**. Incomplete writes may be skipped. |
| A mod is missing | Check the parent loader, destination folder and any additional mods folder, then refresh. |
| Launch failed | Check **PC Setup**, then **Console → Open logs**. Remove personal details before sharing short excerpts. |

## Updating

Close Fox and the game. Back up the launcher folder, including `data` and `Profiles`. Extract the new release into a temporary folder and copy the updated launcher and documentation over your existing installation. Keep the runtime, mods, settings, bindings and profile folders in place.
