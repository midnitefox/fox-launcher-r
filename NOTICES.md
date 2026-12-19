# Fox Launcher R

This is a Windows desktop application with an independent Rust and Slint frontend. It does not include a browser app or a game. The application source is provided under GPL version 3, see LICENSE.

## Compatibility code

The Rust files in bridge/ adapt the local Fox launcher compatibility code originally derived from skuza-oss/vodka and its contributors (GPL v3), including settings definitions, runtime launch planning, diagnostics, mod discovery, save handling and driver/library checks. See https://github.com/skuza-oss/vodka for provenance. The local ports changed on December 18, 2026 to replace framework IPC with Rust events, remove the online update path, use local frame warp import, adapt shader handling and expose settings to the native UI. Historical names in the protocol and installed files are required for compatibility. The game runtime remains a separate application with its own license.

The public edition prepared on December 19, 2026 removes machine-local integrations, source-directory shader lookup and private verification fixtures. The save viewer and profile manager use the same local save layout.

## Interface and dependencies

Slint 1.19.1 is used under its GPLv3 option. Archivo is distributed under the SIL Open Font License in art/OFL.txt. The fox logo was adapted from the author's existing desktop artwork. The release includes no game artwork, runtime binaries, shaders or mods.

Cargo.lock records dependency versions. THIRD-PARTY.txt lists the Windows build dependencies and their license texts. The application license is in LICENSE. The corresponding source for the first Windows release is available at https://github.com/midnitefox/fox-launcher-r/tree/v1.0.0.
