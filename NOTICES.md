# Fox Launcher R

This is a Windows desktop application with an independent Rust and Slint frontend. It does not include a browser app or a game. The application source is provided under GPL version 3, see LICENSE.

## Compatibility code

The Rust files in bridge/ adapt the local Fox launcher compatibility code originally derived from skuza-oss/vodka and its contributors (GPL v3), including settings definitions, runtime launch planning, diagnostics, mod discovery, save handling and driver/library checks. See https://github.com/skuza-oss/vodka for provenance. The local ports changed on December 18, 2026 to replace framework IPC with Rust events, remove the online update path, use local frame warp import, adapt shader handling and expose settings to the native UI. Historical names in the protocol and installed files are required for compatibility. The game runtime remains a separate application with its own license.

Fox Launcher R 1.1.0 adds save discovery, profile dialog handling, VISE control hints and automatic Direct3D setup. The launcher source remains under GPL version 3.

## Fox Runtime

The separate Fox Runtime executable in the Windows ZIP uses source from [skuza-oss/vodka at 6a4f304a](https://github.com/skuza-oss/vodka/tree/6a4f304a73eb96a7ba3504a956ec93f4d6527614), licensed under GPL version 3 or later. The Fox build changes the binary name, icon, version resources, user-facing messages, frame caption and Windows build options. It retains the Opus decoder consistency checks. Its replacement shaders are built from the same source tree. Original credits, the runtime license and third-party notices are included in the Runtime directory.

[Corresponding Fox Runtime source and build scripts for v1.1.0](https://github.com/midnitefox/fox-launcher-r/releases/download/v1.1.0/Fox-Runtime-v1.1.0-source.zip) · [Fox Launcher R source for v1.1.0](https://github.com/midnitefox/fox-launcher-r/tree/v1.1.0)

## Windows package components

- [VISE 0.6.0](https://github.com/letilav0/VISE/releases/tag/v0.6.0), by letilav0. The package selects the Windows runner, compatibility library, profiles and menu from the official archive. The bundle manifest lists only the selected plugin. See Runtime/licenses for VISE, ViceHook, Luau and [Dear ImGui](https://github.com/ocornut/imgui/tree/v1.91.6) notices.
- [SDL 3.4.20](https://github.com/libsdl-org/SDL/releases/tag/release-3.4.20) is included with its zlib license in Runtime/sdl3-license.txt.
- [Microsoft Direct3D 12 Agility SDK 1.620.2](https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.620.2) is obtained from Microsoft during setup. Its terms accompany the downloaded DLL. No game files, personal saves, game artwork, graphics drivers or optional vendor graphics packages are included.

## Interface and dependencies

Slint 1.19.1 is used under its GPLv3 option. Archivo is distributed under the SIL Open Font License in art/OFL.txt. The fox logo was adapted from the author's existing desktop artwork.

Cargo.lock records the launcher dependency versions. THIRD-PARTY.txt lists their license texts. The launcher license is in LICENSE.
