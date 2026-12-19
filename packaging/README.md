# Windows release checklist

Run this check on a new staging folder before launch. Keep binaries and player data out of the source repository.

1. Build and test the launcher as described in [Contributing](../CONTRIBUTING.md). Place the Windows executable in the staging root as `Fox Launcher R.exe`.
2. Build Fox Runtime from the [corresponding source archive](https://github.com/midnitefox/fox-launcher-r/releases/download/v1.1.0/Fox-Runtime-v1.1.0-source.zip). Follow its README to copy the executable and exact shader inventory. Include the runtime license and credits, dependency licenses, D3D12MA, VI-Ultrawide, Opus and libdeflate notices. Keep the source archive available with the matching binary release.
3. Copy SDL3 3.4.20 for Windows x64 and its license. See `bridge/runtimes.rs` for the pinned files. Leave the Microsoft Agility download to setup.
4. Verify [VISE 0.6.0](https://github.com/letilav0/VISE/releases/download/v0.6.0/VISE-Runner-Bundle-0.6.0-windows-x64.zip) against SHA-256 `b4ca6e45c62f8eab523cbfc78bdc386831e7e908ee271f745964c14f002515ae`. Include the Windows loader, core and compatibility DLLs, stock INI, both 1.0.2.1 profiles and only `plugins/vise-menu.asi`. Set the manifest's `bundled_plugins` array to that one entry. Retain the VISE, ViceHook and Luau licenses, plus the Dear ImGui v1.91.6 notice. Do not include an existing menu settings file.
5. Copy `docs/VISE Controls.txt` to the staging root. Include the launcher documentation, sample preview, license, font license and dependency notices.
6. Run `.\packaging\Test-Release.ps1 -Folder <staging-folder>`. Verify staged shader hashes against the fresh runtime build. Confirm no profile data, settings, log files, game files or private paths are included.
7. Test an extracted copy in a separate writable folder. Check first launch, Direct3D verification, existing save discovery, import review and the VISE controls. Never use the staging folder for play.
8. Publish the launcher sources, corresponding runtime source, Windows ZIP and checksums together. Compare a fresh public download with the staged digest.

Update `components.json` and the expected shader count only after reviewing a new component version.
