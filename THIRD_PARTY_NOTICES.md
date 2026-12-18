# Third-party notices

GTA3DE CarSpawner is an open-source fan project. It is **not affiliated with, endorsed by or
sponsored by Rockstar Games or Take-Two Interactive**. Grand Theft Auto, GTA III, Grand Theft
Auto III – The Definitive Edition and all related names and assets are trademarks of their
respective owners.

## Rust crates

The binaries are built from the crates pinned in `Cargo.lock`. The direct dependencies are:

| Crate | Used by | Licence |
|---|---|---|
| [`hudhook`](https://crates.io/crates/hudhook) 0.9.3 (with vendored Dear ImGui and MinHook) | DLL | MIT |
| [`imgui`](https://crates.io/crates/imgui) / `imgui-sys` 0.12 | DLL | MIT or Apache-2.0 |
| [`detour`](https://crates.io/crates/detour) 0.11 | DLL | BSD-2-Clause |
| [`png`](https://crates.io/crates/png) 0.17 | DLL | MIT or Apache-2.0 |
| [`windows`](https://crates.io/crates/windows) 0.62 | DLL, injector | MIT or Apache-2.0 |
| [`native-windows-gui`](https://crates.io/crates/native-windows-gui) 1.0.13 | Injector | MIT |
| [`embed-resource`](https://crates.io/crates/embed-resource) 3.0 (build script) | DLL, injector | MIT |

`hudhook` bundles [Dear ImGui](https://github.com/ocornut/imgui) (MIT, Omar Cornut) and
[MinHook](https://github.com/TsudaKageyu/minhook) (BSD 2-Clause, Tsuda Kageyu). Their licence
texts are distributed inside the corresponding crates (`hudhook`'s `vendor/minhook/LICENSE.txt`,
`imgui-sys`'s `LICENSE-MIT` / `LICENSE-APACHE`). Full licence texts for all transitive
dependencies are available from crates.io and in `Cargo.lock`.

## Reverse-engineering reference

The GTA III 1.112.48699928 RVAs and structure offsets used by the DLL (`CTimer::Update`,
the tank-cheat handler and its model immediate, `CStreaming::RequestModel`,
`CStreaming::LoadAllRequestedModels`, the vehicle streaming state table and the player-info
layout) were originally documented by **VoxelNative** in the MIT-licensed project
[`gta-trilogy-de-trainer`](https://github.com/VoxelNative/gta-trilogy-de-trainer). Version 2.0
of this project is an independent Rust rewrite with a different architecture, UI, localisation
and injector, but it builds on that reverse-engineering work. Thank you!

## Vehicle thumbnail images

`crates/car-spawner-dll/assets/vehicles_atlas.png` contains 256×144 crops of vehicle screenshots
from [GTA Wiki](https://gta.fandom.com/) (GTA III: The Definitive Edition renders).
The images are used only to help players recognise vehicles in this non-commercial fan mod.
**They are not covered by the MIT licence of this repository**; all rights remain with Rockstar
Games / Take-Two Interactive and the respective GTA Wiki contributors. See
[`assets/vehicles/CREDITS.md`](assets/vehicles/CREDITS.md) for the per-vehicle source list.

`Hearse` (model 115) and `Escape` (model 147) are not illustrated on GTA Wiki and use stylised
placeholder tiles drawn by `tools/build_assets.py` (original artwork, MIT).

## Game compatibility

CarSpawner works only with the single-player executable `LibertyCity.exe` version
`1.0.112.48699928` (GTA III – The Definitive Edition, 1.112). It does not contain or distribute
any Rockstar Games executable, archive or game data.
