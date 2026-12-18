# Contributing to GTA3DE CarSpawner

Спасибо, что хотите помочь проекту! / Thanks for helping improve CarSpawner!

## Requirements

- Windows 10/11 x64
- [Rust 1.99.1](https://rustup.rs/) with the `x86_64-pc-windows-msvc` target (installed by default)
- Visual Studio 2022 Build Tools with **Desktop development with C++** (MSVC linker + Windows SDK;
  `hudhook`/`imgui-sys` also compile small vendored C/C++ sources with `cc`)
- GTA III – The Definitive Edition **1.112.48699928** for in-game testing

## Local development

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --workspace --locked
./scripts/package.ps1 -SkipBuild        # dist/GTA3DE-CarSpawner-v2.0.0-win64.zip
```

For a quick manual test, run `target\release\CarSpawnerInjector.exe` next to
`target\release\CarSpawner.dll` (the injector looks for the DLL beside itself).

## Project layout

| Path | Purpose |
|---|---|
| `crates/car-spawner-core` | Vehicle catalogue, atlas layout, RU/EN strings, key parsing, INI helpers (pure Rust, unit-tested) |
| `crates/car-spawner-dll` | `CarSpawner.dll`: hudhook + custom Dear ImGui overlay, `CTimer::Update` detour, spawning logic |
| `crates/car-spawner-injector` | `CarSpawnerInjector.exe`: NWG GUI, CLI, process discovery, DLL injection |
| `tools/` | Python scripts to fetch GTA Wiki thumbnails and build the atlas |
| `assets/vehicles/` | Thumbnail credits, source metadata; downloaded full-size images are ignored by git |
| `docs/` | Screenshots and publishing instructions |
| `.github/` | CI, tag-triggered release workflow, issue and PR templates |

## Guidelines

- Keep all new user-facing text localised in **both** Russian and English (`car-spawner-core/src/strings.rs`).
- If you change the vehicle list, update `vehicles.rs`, `CATEGORY_RANGES`, `tools/build_assets.py`,
  `tools/fetch_vehicle_images.py` and rebuild the atlas with `python tools/build_assets.py`.
- Do not add a dependency on ASI Loader, CLEO or any external mod loader; the injector must stay self-contained.
- The DLL supports only `LibertyCity.exe` 1.0.112.48699928. Any new address must be guarded by a
  byte-signature check in `game::verify_build`.
- Do not commit `target/`, `dist/`, logs, INI files or full-size third-party screenshots.
- Vehicle pictures belong to Rockstar Games / GTA Wiki and are not MIT-licensed; see
  `THIRD_PARTY_NOTICES.md`.

## Pull requests

1. Fork the repository and create a topic branch.
2. Make your change, run the checks above and test in game if relevant.
3. Update `CHANGELOG.md` (and READMEs when behaviour/config changes).
4. Open a pull request using the template; mention the graphics API (DX11/DX12) you tested with.
