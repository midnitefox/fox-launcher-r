# Changelog

## [1.1.0](https://github.com/midnitefox/fox-launcher-r/releases/tag/v1.1.0)

- The portable Windows package includes Fox Runtime, the matching replacement shaders and SDL3. Setup retrieves Direct3D 12 Agility directly from Microsoft and verifies the files.
- VISE Menu is enabled by default for supported offline story mode. Find keyboard and controller shortcuts under **Mods → VISE & plugins**.
- First setup looks for previous saves and offers a review before importing. A manual folder picker accepts old installations, save folders and individual slot directories.
- Profile name dialogs focus the field, preserve text on validation errors and use the visible text for both Enter and the submit button. Imported profiles open in Saves so you can switch immediately.
- The launcher and runtime build scripts use static Visual C++ runtime linkage. Developer builds can opt into parallel compilation.

Extract to a fresh directory. See [updating](docs/GUIDE.md#updating) to migrate an older installation safely.

## [1.0.0](https://github.com/midnitefox/fox-launcher-r/releases/tag/v1.0.0)

First public release for Windows x64.

- Guided setup pairs the game folder with its executable and checks required files.
- Play includes quick graphics controls, a save profile selector and shader preparation.
- Saves discovers local profiles and story slots, reads mission names and dates, and supports importing, backups and full-profile recovery.
- Settings groups display, rendering, upscaling and input options. Picture presets can be exported and imported as JSON.
- Mods supports local package review, disabled installation, search, loader controls and session undo.
- PC Setup, Runtimes and Console provide hardware checks, component verification and launch diagnostics.

See the [guide](docs/GUIDE.md) for requirements and limitations.
