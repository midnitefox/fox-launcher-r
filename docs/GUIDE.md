# Fox Launcher R guide

[Download the latest release](https://github.com/midnitefox/fox-launcher-r/releases/latest) · [Features](../README.md) · [Changes](../CHANGELOG.md)

## Installation

Use a writable local folder on Windows x64. Extract the entire ZIP before opening Fox. Keep a separate copy of any progress you already have.

Download the Windows x64 ZIP. The separate source archives are for developers. Keep the extracted folders together. This edition includes Fox Runtime, the matching replacement shaders, SDL3 and the VISE loader and menu. Your own game files stay in their original folder.

```text
Fox Launcher R/
  Fox Launcher R.exe
  Runtime/
    fox-runtime.exe
    shader-replace/
    SDL3.dll
    xinput1_4.dll
    vise_core.dll
    ViceHook.dll
    plugins/vise-menu.asi
    profiles/
    D3D12/                 created during setup
```

During **Game setup**, point Fox to the game folder and the executable inside that folder. Selecting one often fills in the other.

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

**Set up later** lets you explore Fox before filling in both paths. Return to **Play → Game setup** whenever you move the installation. **Save & get Direct3D** retrieves [Direct3D 12 Agility 1.620.2 from Microsoft](https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.620.2) if missing or unverified. Fox checks the DLL and license against expected SHA-256 values. Setup places both inside `Runtime\D3D12`. No extra file selection is needed. If the connection fails, choose **Get Direct3D** to retry. **Runtimes** also offers local file import and optional graphics libraries.

This Windows x64 runtime targets x86-64-v3 processors. Graphics support depends on Direct3D 12 features and the driver. Optional features such as DLSS require supported hardware and the corresponding libraries. Use **PC Setup** for hardware checks.

## Profiles and backups

During first setup, an empty installation looks for older Fox folders near the launcher and the game, plus known local save locations. **Saves → Import saves** repeats that check. Select a suggestion or browse to the old installation manually. Fox does not scan the whole PC.

For the previous portable Fox Launcher, find the old `Fox Launcher.exe` shortcut and choose **Open file location**. Choose that original folder or its `data\7952987A\saves` directory. A newly extracted copy of Fox may have an empty data folder. If the old launcher used a custom local path, selecting its original installation lets Fox check the saved location.

Choose a profile name or keep the suggested one. Select **Review** to see the source folder and slots before importing. The original installation stays intact. The new copy appears in **Saves**. Choose **Use profile** when ready.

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

## VISE Menu controls

The Windows ZIP includes the stock VISE 0.6.0 menu enabled for offline story mode on game build `1.0.2.1`. Wait until you have control of your character and the game has focus. The launcher shows the default shortcut or recognized saved settings under **Mods → VISE & plugins**.

| Action | Keyboard | Controller |
| --- | --- | --- |
| Open or close | Insert | Hold RB or R1 and tap D-pad Left |
| Navigate | Arrow keys or Numpad 8 / 2 / 4 / 6 | D-pad |
| Select | Enter or Numpad 5 | A or Cross |
| Back | Backspace or Numpad 0 | B or Circle |

If you have a compact keyboard, use its Insert function or the controller shortcut. To turn off only the menu, switch **VISE Menu** off before playing. **Enable VISE** controls the whole loader. The bundled menu has no imported personal settings. Back up your progress before experimenting. The package does not include the optional Luau, mouse and keyboard, or VFS plugins.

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

VISE Menu is included. Install any additional loaders your mods require separately. The importer accepts up to 64 entries and 64 MiB unpacked. Companion INI and JSON files need matching base names. Use the author’s setup instructions for installers, asset replacements and complex folder layouts. Fox refuses to overwrite conflicting files. Review and back up any existing installation before a manual update.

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
| Missing `MSVCP140.dll` or `VCRUNTIME140.dll` during play | Fox starts with the Visual C++ runtime linked in. Some game functions or additional mods still use the system libraries. Check the [Microsoft Visual C++ x64 package](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170). |
| Launch failed | Check **PC Setup**, then **Console → Open logs**. Remove personal details before sharing short excerpts. |

## Updating

Close the game and Fox. Keep your old folder and back up `data` and `Profiles`. Extract the new ZIP to a fresh folder beside your old launcher. Open the new copy and confirm the two game paths. Import each playthrough you want, then select **Use profile**. If the old folder has a custom name, choose it manually in **Saves → Import saves**.

A fresh install has its own launcher settings. Export any picture presets from the old copy first, then import them if needed. Reinstall compatible mods individually. Avoid merging runtime folders, proxy DLLs or disabled plugin copies. Keep the old installation until you have checked your progress in the game.
