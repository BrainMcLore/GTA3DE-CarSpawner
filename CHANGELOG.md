# Changelog

All notable changes to GTA3DE CarSpawner are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [2.0.0] — 2026-12-18

Complete Rust rewrite of the DLL, injector and build/release tooling.

### Added

- **Modern two-panel in-game menu** (custom-drawn Dear ImGui overlay):
  - category tabs with vehicle counts, smooth scrolling thumbnail list, large preview card,
    keyboard-focused layout and toast notifications;
  - **vehicle thumbnails** for all 56 GTA III vehicles, embedded in the DLL as a 2048×1008
    atlas (256×144 per vehicle, including stylised placeholders for the two vehicles that
    GTA Wiki does not illustrate);
  - **mouse support** with a virtual cursor driven by raw input (works even though the game
    captures and re-centres the hardware cursor every frame);
  - “Random vehicle” slot with a collage preview and a big Spawn button;
  - open/scroll animations and a GTA III-style dark/yellow theme.
- **Russian and English localisation** for both the in-game menu and the injector GUI,
  selectable in the injector or via `Language=auto|ru|en` in `CarSpawner.ini`.
- **Rust injector GUI** (`native-windows-gui`) with language and renderer selectors, automatic
  game detection (registry, Steam libraries, common folders), file picker, live log and status,
  and a single log/INI pair (`CarSpawner.ini`, `CarSpawnerInjector.log`).
- **Command-line interface** for the injector: `--launch`, `--inject`, `--game`, `--dll`,
  `--args`, `--lang`, `--timeout`, `--silent`, `--help`.
- **DirectX 12 and DirectX 11 support**: the injector picks the right renderer hook from the
  launch arguments or from the running game's loaded modules; it can be overridden in the GUI
  or with `Renderer=auto|dx12|dx11`.
- **Game build verification** at startup (exact byte signatures for `LibertyCity.exe`
  1.0.112.48699928); unsupported builds are rejected with a clear message.
- **Open-source repository tooling**: workspace crates, shared core crate, unit tests,
  GitHub Actions CI + tag-triggered Release workflow, issue/PR templates, packaging script,
  asset fetch/atlas build scripts, bilingual documentation and screenshots.

### Changed

- Everything is now written in Rust (`car-spawner-core`, `car-spawner-dll`,
  `car-spawner-injector`); no C++ source files are part of this repository.
- The DLL no longer depends on an ASI loader or CLEO. The injector launches
  `LibertyCity.exe` directly or injects into an already running instance.
- `CarSpawner.ini` is shared by the DLL and the injector (`[Settings]`, `[Keys]`, `[Last]`,
  `[Injector]`, `[Runtime]`).
- Escape is intentionally not handled by the menu (the game itself reacts to it and opens the
  pause menu); **Backspace** or the menu hotkey closes the overlay.

### Fixed

- Tab/row/keycap layout now measures text with the correct ImGui max-width parameter.
- Holding a navigation key no longer toggles the menu or spams spawns (auto-repeat filtering).
- Alternative keys can no longer collide with the menu hotkey.

## [1.0.0] — 2026-12-18 (legacy C++ prototype)

- Initial proof-of-concept C++ DLL and injector for GTA III DE 1.112.48699928.
- Keyboard menu with categories, random vehicle, 56 vehicles and F8 quick-spawn.
- DirectX 11/12 overlay with MinHook + Dear ImGui; verified on the retail 1.112 executable.
- Superseded by 2.0.0 (Rust rewrite); kept only in the history of the original prototype.
