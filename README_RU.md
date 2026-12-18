# GTA3DE CarSpawner

[English](README.md) | **Русский**

Автономный **карспавнер в виде DLL + инжектор** для **GTA III – The Definitive Edition** (`LibertyCity.exe`
**1.112.48699928**), полностью переписанный на **Rust**. Без ASI Loader, CLEO и прочих загрузчиков: только
один DLL и один инжектор.

![Меню Car Spawner на русском](docs/screenshots/menu_ru.png)

## Возможности

- **Все 56 машин GTA III** в пяти категориях: Легковые, Полиция и службы, Фургоны и грузовики, Самолёт Dodo, Лодки.
- **Меню с картинками**: у каждой машины в списке есть миниатюра, а выбранная машина показана крупно в карточке справа.
- **Русский и English** интерфейс меню и инжектора (переключается в инжекторе).
- **Клавиатура и мышь**, плавная прокрутка, «Случайная машина» и **F8** для быстрого повтора последней машины.
- **DirectX 12 и DirectX 11**, в том числе вместе с ReShade (`dxgi.dll`) в папке игры.
- **Без ASI / CLEO / сторонних лаунчеров**: инжектор сам запускает `LibertyCity.exe` или подключается к уже запущенной игре.
- **Проверка сборки игры**: DLL сверяет байты `LibertyCity.exe` 1.112 и безопасно отключается на других версиях.
- **Открытый исходный код** (MIT): Rust-workspace, общий core-crate, тесты, CI, релизы по тегам и скрипты сборки ассетов.

| English UI | Инжектор |
|---|---|
| ![Меню на английском](docs/screenshots/menu_en.png) | ![CarSpawnerInjector](docs/screenshots/injector_ru.png) |

## Скачивание и запуск

1. Скачайте `GTA3DE-CarSpawner-v2.0.0-win64.zip` на странице **Releases** и распакуйте в любую папку
   (например, `C:\Games\GTA3DE-CarSpawner`). Копировать файлы в папку игры **не нужно**.
2. `CarSpawnerInjector.exe` и `CarSpawner.dll` должны лежать в одной папке.
3. Запустите `CarSpawnerInjector.exe`.
   - Инжектор сам находит `LibertyCity.exe` (реестр, библиотеки Steam, популярные папки). Если не нашёл —
     нажмите **«Обзор...»** и выберите `...\Gameface\Binaries\Win64\LibertyCity.exe`.
   - Выберите **язык меню** и **графический API** (по умолчанию DX12; DX11 — если играете с `-dx11`).
   - Нажмите **«Запустить игру и внедрить»** (игра запустится и DLL внедрится) или запустите игру самостоятельно
     с `-dx12` / `-dx11` и нажмите **«Внедрить в запущенную игру»**.
4. Загрузите сохранение, нажмите **F7** и выберите машину клавишей **Enter** или жёлтой кнопкой **«ЗАСПАВНИТЬ»**.

> Только одиночная игра. Мод не изменяет файлы игры, ничего не скачивает во время работы и создаёт только
> `CarSpawner.ini` и логи рядом с DLL.

### Управление в игре

| Клавиша | Действие |
|---|---|
| **F7** | Открыть / закрыть меню машин (настраивается: `[Keys] Menu=`) |
| **F8** | Быстро заспавнить последнюю выбранную машину (`[Keys] QuickSpawn=`) |
| **↑ / ↓** или Num 8 / Num 2 | Перемещение по списку (с автоповтором при удержании) |
| **← / →** или Num 4 / Num 6 | Смена категории с любой строки |
| **PgUp / PgDn**, **Home / End** | Быстрый переход по списку |
| **Enter** или Num 5 | Заспавнить выбранную машину / случайную машину |
| **Backspace** или Num 0 | Закрыть меню |
| **Мышь** | Клик по вкладкам и строкам, кнопка **«ЗАСПАВНИТЬ»**, колесо — прокрутка |

**Escape специально не используется**: игра сама реагирует на него и открывает меню паузы. Закрывайте меню
клавишей **Backspace** или **F7**. При потере фокуса (Alt-Tab) меню закрывается автоматически.

Пока меню открыто, ввод с клавиатуры, мыши и raw input не доходит до игры. Указатель — виртуальный курсор,
управляемый сырыми смещениями мыши, потому что GTA III каждый кадр перецентрирует системный курсор.

## Настройка

Все настройки хранятся в `CarSpawner.ini` рядом с `CarSpawner.dll` (файл создаётся при первом запуске):

```ini
[Settings]
Language=auto        ; auto | ru | en   (auto: русская Windows -> ru, иначе en)
Renderer=auto        ; auto | dx12 | dx11   API для запуска игры

[Keys]
Menu=F7              ; F1..F24, Insert, Home, End, Delete, PageUp, PageDown, буквы/цифры, NONE
QuickSpawn=F8

[Last]
VehicleId=101        ; последняя выбранная машина (по умолчанию Infernus)

[Injector]
GamePath=C:\Games\GTA - The Trilogy - DE\GTA III - The Definitive Edition\Gameface\Binaries\Win64\LibertyCity.exe
LaunchArgs=-dx12     ; меняется вместе с селектором «Графика» в GUI

[Runtime]
Renderer=dx12        ; записывается инжектором перед каждым внедрением
```

- **Язык** считывается DLL в момент внедрения. Чтобы применить новый язык, перезапустите игру (или внедрите DLL заново).
- **Графический API**: при запуске инжектор берёт флаг из `LaunchArgs` (или `[Settings] Renderer`), передаёт его
  игре и сообщает DLL через `[Runtime] Renderer` и переменную окружения `CARSPAWNER_RENDERER`. При внедрении в уже
  запущенную игру API определяется по загруженным в процесс `d3d12.dll` / `d3d11.dll`.
- Логи: `CarSpawner.log` (DLL) и `CarSpawnerInjector.log` (инжектор) рядом с соответствующими файлами.

## Командная строка инжектора

```text
CarSpawnerInjector.exe --launch [--silent]
CarSpawnerInjector.exe --inject [--silent]
CarSpawnerInjector.exe --launch --game "C:\...\LibertyCity.exe" --args "-dx11" --lang ru --silent
```

| Параметр | Назначение |
|---|---|
| `--launch` | Запустить игру (если не запущена) и внедрить DLL |
| `--inject` | Внедрить DLL в уже запущенную игру |
| `--game <путь>` | Путь к `LibertyCity.exe` |
| `--dll <путь>` | Путь к `CarSpawner.dll` (по умолчанию — рядом с инжектором) |
| `--args "<аргументы>"` | Аргументы запуска (например `-dx11`); флаг API добавляется, если его нет |
| `--lang ru\|en\|auto` | Принудительно выбрать язык интерфейса |
| `--timeout <сек>` | Сколько ждать окно игры (по умолчанию 90) |
| `--silent` | Без окон сообщений; результат пишется в `CarSpawnerInjector.log` и код возврата |
| `--gui` | Открыть окно инжектора (режим по умолчанию без `--launch`/`--inject`) |
| `--help` | Показать справку |

Коды возврата: `0` — успех (включая «DLL уже внедрена»), `1` — ошибка пути/аргументов, `2` — игра не запущена,
`3` — ошибка запуска игры, `4` — ошибка внедрения.

## Поддерживаемая версия игры

- **GTA III – The Definitive Edition**, `LibertyCity.exe` версии **1.0.112.48699928** (1.112).
- При старте DLL проверяет пять байтовых сигнатур (`CTimer::Update`, обработчик чита `GIVEUSATANK`, его
  immediate с ID модели, `CStreaming::RequestModel`, `CStreaming::LoadAllRequestedModels`). На любой другой
  сборке мод покажет сообщение и отключится, не пытаясь ничего патчить.
- Отрисовка — через [`hudhook`](https://crates.io/crates/hudhook) (Dear ImGui поверх DXGI Present / DX12-хуков),
  спавн выполняется в игровом потоке через детур `CTimer::Update`.
- Проверено с ReShade 6.9 (`dxgi.dll` в папке игры) на DirectX 12 и DirectX 11.

## Сборка из исходников

Нужны Windows 10/11 x64, [Rust 1.99.1](https://rustup.rs/) (версия закреплена в `rust-toolchain.toml`),
Visual Studio 2022 Build Tools с компонентом **Desktop development with C++** и Windows SDK.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
./scripts/package.ps1          # собирает release и создаёт dist/GTA3DE-CarSpawner-v2.0.0-win64.zip
```

Пересборка атласа миниатюр (необязательно; нужны Python 3.10+, Pillow и `curl.exe`):

```powershell
python tools/fetch_vehicle_images.py   # скачивает скриншоты с GTA Wiki в assets/vehicles/source/ (папка в .gitignore)
python tools/build_assets.py           # пересобирает crates/car-spawner-dll/assets/vehicles_atlas.png и CREDITS.md
```

### Структура проекта

| Путь | Назначение |
|---|---|
| `crates/car-spawner-core` | Каталог машин, разметка атласа, строки RU/EN, парсер клавиш, INI-хелперы, unit-тесты |
| `crates/car-spawner-dll` | `CarSpawner.dll`: оверлей, ввод, хук игрового потока, логика спавна, встроенный атлас |
| `crates/car-spawner-injector` | `CarSpawnerInjector.exe`: GUI на NWG, CLI, поиск игры, внедрение DLL |
| `tools/` | Скрипты загрузки изображений и сборки атласа |
| `assets/vehicles/` | Атрибуция миниатюр и метаданные (`source/` скачивается по необходимости) |
| `docs/` | Скриншоты и инструкция по публикации ([DEPLOY.md](DEPLOY.md)) |
| `.github/` | CI (`ci.yml`), релизный workflow (`release.yml`), шаблоны issue и PR |

## Решение проблем

| Проблема | Что делать |
|---|---|
| После внедрения не появляется меню | Убедитесь, что API игры совпадает с выбором инжектора: **DX12** для `-dx12`, **DX11** для `-dx11`. В `CarSpawner.log` должны быть строки `Installing DX1x overlay hooks` и `Overlay first frame`. |
| Сообщение «неподдерживаемая версия» | Ваш `LibertyCity.exe` не 1.112.48699928. Поддерживается только эта версия. |
| Ошибка внедрения (`OpenProcess`, `CreateRemoteThread`) | Запустите инжектор от имени администратора, если игра запущена с правами администратора. Проверьте карантин антивируса. |
| «Не удалось загрузить …» при спавне | Модель не успела загрузиться в потоковом режиме; повторите через пару секунд. |
| Не видно курсора мыши | Пошевелите мышью — виртуальный курсор появляется в центре экрана при получении raw input. Клавиатура работает всегда. |
| Игра вылетела после мода | Приложьте `CarSpawner.log`, `CarSpawnerInjector.log` и `CarSpawner.ini` к issue. |

## Благодарности и лицензия

- Код, скрипты и документация: **MIT** — см. [LICENSE](LICENSE).
- Ориентиры по адресам GTA III 1.112: [VoxelNative/gta-trilogy-de-trainer](https://github.com/VoxelNative/gta-trilogy-de-trainer) (MIT).
- Отрисовка: [`hudhook`](https://github.com/veeenu/hudhook) (MIT) с Dear ImGui (MIT) и MinHook (BSD-2-Clause);
  [`detour`](https://crates.io/crates/detour) (BSD-2-Clause); [`native-windows-gui`](https://crates.io/crates/native-windows-gui) (MIT).
- Миниатюры машин: 54 из 56 — кадрированные скриншоты с GTA Wiki; для `Hearse` и `Escape` нарисованы оригинальные
  заглушки. **Изображения не распространяются под MIT** — см. [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) и
  [assets/vehicles/CREDITS.md](assets/vehicles/CREDITS.md).
- Проект не связан с Rockstar Games и Take-Two Interactive и не одобрен ими. Grand Theft Auto и GTA III —
  товарные знаки соответствующих правообладателей.
