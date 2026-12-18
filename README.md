# GTA3DE CarSpawner

**English** | [Русский](README_RU.md)

A standalone **car spawner DLL + injector** for **GTA III – The Definitive Edition** (`LibertyCity.exe` **1.112.48699928**),
written in **Rust**. No ASI Loader, no CLEO, no extra mod files: one DLL and one injector.

![Car Spawner menu in English](docs/screenshots/menu_en.png)

## Features

- **All 56 GTA III vehicles** in five categories: Cars, Emergency & services, Vans & trucks, Dodo plane, Boats.
- **Picture menu**: every vehicle row has a thumbnail, and the selected vehicle gets a large preview card.
- **Русский / English** interface for both the in-game menu and the injector (switchable in the injector).
- **Keyboard and mouse** navigation, smooth scrolling, random vehicle ("Lucky pick") and **F8** to repeat the last vehicle.
- **DirectX 12 and DirectX 11** overlays, including when ReShade or other DXGI overlays are installed.
- **No ASI / CLEO / loader dependencies**. The injector starts `LibertyCity.exe` directly or attaches to a running game.
- **Build verification**: the DLL checks the 1.112 executable byte-for-byte and disables itself safely on other builds.
- **Open source** (MIT): Rust workspace, shared core crate, unit tests, CI, tag-triggered releases and reproducible asset tools.

| Русский интерфейс | Injector (English) |
|---|---|
| ![Меню на русском](docs/screenshots/menu_ru.png) | ![CarSpawnerInjector](docs/screenshots/injector_en.png) |

## Download and use

1. Download `GTA3DE-CarSpawner-v2.0.0-win64.zip` from the **Releases** page and extract it anywhere
   (for example `C:\Games\GTA3DE-CarSpawner`). You do **not** need to copy anything into the game folder.
2. Keep `CarSpawnerInjector.exe` and `CarSpawner.dll` in the same folder.
3. Run `CarSpawnerInjector.exe`.
   - The injector auto-detects `LibertyCity.exe` (registry, Steam libraries, common folders). If needed,
     click **Browse...** and pick `...\Gameface\Binaries\Win64\LibertyCity.exe`.
   - Choose the **menu language** and **renderer** (DX12 by default, DX11 if you play with `-dx11`).
   - Click **Launch game & inject** (starts the game and injects the DLL), or start the game yourself with
     `-dx12` / `-dx11` and click **Inject into running game**.
4. Load a save, press **F7** and pick a vehicle with **Enter** or the yellow **SPAWN** button.

> Single-player only. The mod does not modify game files, does not download anything at runtime and only
> writes `CarSpawner.ini` + log files next to the DLL.

### In-game controls

| Key | Action |
|---|---|
| **F7** | Open / close the vehicle menu (configurable: `[Keys] Menu=`) |
| **F8** | Quickly spawn the last chosen vehicle (configurable: `[Keys] QuickSpawn=`) |
| **↑ / ↓** or Num 8 / Num 2 | Move through rows (hold to repeat) |
| **← / →** or Num 4 / Num 6 | Switch category from any row |
| **PgUp / PgDn**, **Home / End** | Jump through the list |
| **Enter** or Num 5 | Spawn the selected vehicle / roll the random vehicle |
| **Backspace** or Num 0 | Close the menu |
| **Mouse** | Click tabs and rows, click **SPAWN**, wheel to scroll |

**Escape is intentionally not used**: the game itself reacts to it and opens the pause menu. Hold **Backspace**
or press **F7** to close the overlay. Losing focus (Alt-Tab) closes the menu automatically.

While the menu is open, keyboard, mouse and raw input are blocked from reaching the game. The pointer is a
virtual cursor driven by raw mouse movement, because GTA III re-centres the hardware cursor every frame.

## Configuration

Everything lives in `CarSpawner.ini` next to `CarSpawner.dll` (created automatically on first launch):

```ini
[Settings]
Language=auto        ; auto | ru | en   (auto = Russian Windows -> ru, otherwise en)
Renderer=auto        ; auto | dx12 | dx11   preferred API for launching

[Keys]
Menu=F7              ; F1..F24, Insert, Home, End, Delete, PageUp, PageDown, letters/digits, NONE
QuickSpawn=F8

[Last]
VehicleId=101        ; last spawned/chosen vehicle (Infernus by default)

[Injector]
GamePath=C:\Games\GTA - The Trilogy - DE\GTA III - The Definitive Edition\Gameface\Binaries\Win64\LibertyCity.exe
LaunchArgs=-dx12     ; changed together with the Renderer selector in the GUI

[Runtime]
Renderer=dx12        ; written by the injector before each injection
```

- **Language** is read by the DLL at injection time. Change it in the injector (or the INI) and restart/re-inject the game.
- **Renderer**: when launching, the injector uses the renderer flag from `LaunchArgs` (or `[Settings] Renderer`),
  passes it to the game and tells the DLL via `[Runtime] Renderer` and the `CARSPAWNER_RENDERER` environment
  variable. When injecting into an already running game, it detects `d3d12.dll` / `d3d11.dll` in the process.
- Logs: `CarSpawner.log` (DLL) and `CarSpawnerInjector.log` (injector), both next to their binaries.

## Injector command line

```text
CarSpawnerInjector.exe --launch [--silent]
CarSpawnerInjector.exe --inject [--silent]
CarSpawnerInjector.exe --launch --game "C:\...\LibertyCity.exe" --args "-dx11" --lang en --silent
```

| Option | Meaning |
|---|---|
| `--launch` | Launch the game if it is not running, then inject |
| `--inject` | Inject into an already running game |
| `--game <path>` | Path to `LibertyCity.exe` |
| `--dll <path>` | Path to `CarSpawner.dll` (default: next to the injector) |
| `--args "<args>"` | Launch arguments (for example `-dx11`); the renderer flag is added if missing |
| `--lang ru\|en\|auto` | Override the interface language |
| `--timeout <sec>` | How long to wait for the game window (default 90) |
| `--silent` | No message boxes; result goes to `CarSpawnerInjector.log` and the exit code |
| `--gui` | Open the injector window (default when neither `--launch` nor `--inject` is given) |
| `--help` | Show help |

Exit codes: `0` success (including "already injected"), `1` path/argument error, `2` game not running,
`3` game launch error, `4` injection error.

## Supported game

- **GTA III – The Definitive Edition**, `LibertyCity.exe` version **1.0.112.48699928** (1.112).
- The DLL verifies five byte signatures at startup (`CTimer::Update`, the tank-cheat spawn handler, its
  model immediate, `CStreaming::RequestModel`, `CStreaming::LoadAllRequestedModels`). Any other build is
  rejected with a message instead of crashing the game.
- Rendering uses [`hudhook`](https://crates.io/crates/hudhook) (Dear ImGui over DXGI Present / DX12 hooks);
  spawning runs on the game thread through a detour on `CTimer::Update`.
- Works with the ReShade `dxgi.dll` installed in the game folder (tested with ReShade 6.9 on DX12 and DX11).

## Building from source

Requirements: Windows 10/11 x64, [Rust 1.99.1](https://rustup.rs/) (the `rust-toolchain.toml` pins it),
Visual Studio 2022 Build Tools with **Desktop development with C++** and the Windows SDK.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
./scripts/package.ps1          # builds release and creates dist/GTA3DE-CarSpawner-v2.0.0-win64.zip
```

Rebuilding the vehicle atlas (optional, requires Python 3.10+, Pillow and `curl.exe`):

```powershell
python tools/fetch_vehicle_images.py   # downloads GTA Wiki screenshots into assets/vehicles/source/ (ignored by git)
python tools/build_assets.py           # rebuilds crates/car-spawner-dll/assets/vehicles_atlas.png + credits
```

### Project layout

| Path | Description |
|---|---|
| `crates/car-spawner-core` | Vehicle catalogue, atlas layout, RU/EN strings, hotkey parser, INI helpers, unit tests |
| `crates/car-spawner-dll` | `CarSpawner.dll`: overlay, input, game-thread hook, spawning logic, embedded atlas |
| `crates/car-spawner-injector` | `CarSpawnerInjector.exe`: NWG GUI, CLI, discovery, injection |
| `tools/` | Asset fetch and atlas build scripts |
| `assets/vehicles/` | Thumbnail credits and source metadata (`source/` is downloaded on demand) |
| `docs/` | Screenshots and publishing instructions ([DEPLOY.md](DEPLOY.md)) |
| `.github/` | CI (`ci.yml`), release workflow (`release.yml`), issue/PR templates |

## Troubleshooting

| Problem | Solution |
|---|---|
| Menu does not appear after injection | Make sure the game uses the same API as the injector: launch with the **DX12** selector for `-dx12`, or **DX11** for `-dx11`. Check `CarSpawner.log` for `Installing DX1x overlay hooks` and `Overlay first frame`. |
| “Unsupported game build” message | Your `LibertyCity.exe` is not 1.112.48699928. Only this version is supported. |
| Injection error (`OpenProcess`, `CreateRemoteThread`) | Run the injector as administrator if the game runs elevated. Check antivirus quarantines. |
| Vehicle says “Couldn't load …” | The model stream did not finish loading; try again after the area finishes streaming. |
| Mouse cursor does not appear | Move the mouse once — the virtual cursor starts in the centre of the screen when raw input is detected. Keyboard control always works. |
| Game crashes on startup after modding | Send `CarSpawner.log`, `CarSpawnerInjector.log` and `CarSpawner.ini` in a bug report. |

## Credits and licence

- Code, build scripts and documentation: **MIT** — see [LICENSE](LICENSE).
- Reverse-engineering reference for GTA III 1.112: [VoxelNative/gta-trilogy-de-trainer](https://github.com/VoxelNative/gta-trilogy-de-trainer) (MIT).
- Rendering: [`hudhook`](https://github.com/veeenu/hudhook) (MIT) with Dear ImGui (MIT) and MinHook (BSD-2-Clause);
  [`detour`](https://crates.io/crates/detour) (BSD-2-Clause); [`native-windows-gui`](https://crates.io/crates/native-windows-gui) (MIT).
- Vehicle thumbnails: 54 of 56 are crops of GTA Wiki screenshots; `Hearse` and `Escape` use original placeholder
  tiles. **Images are not MIT-licensed** — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and
  [assets/vehicles/CREDITS.md](assets/vehicles/CREDITS.md).
- Not affiliated with or endorsed by Rockstar Games or Take-Two Interactive. Grand Theft Auto and GTA III are
  trademarks of their respective owners.
