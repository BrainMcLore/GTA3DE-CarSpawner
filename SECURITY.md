# Security policy

## Scope

CarSpawner is a single-player game mod. It launches/injects `CarSpawner.dll` into
`LibertyCity.exe` and hooks DirectX and game functions in that process. It does not open network
ports, download anything at runtime or modify game files on disk. Runtime files are limited to:

- `CarSpawner.ini` — settings (next to the DLL);
- `CarSpawner.log`, `CarSpawnerInjector.log` — plain-text logs.

## Reporting a vulnerability

If you find a security issue (for example, a path that could load an unintended DLL or a way to
make the injector target a different process), please **do not** open a public issue. Report it
privately through GitHub's **Security → Report a vulnerability** form, or contact the maintainer
listed on the repository profile. Please include reproduction steps and the affected version.

## Antivirus false positives

DLL injection and inline hooks are the same techniques used by many game mods, overlays and
cheat tools, so antivirus engines sometimes flag `CarSpawnerInjector.exe` or `CarSpawner.dll`.
The complete source is published here under the MIT licence; you can build the binaries yourself
with `cargo build --release --workspace --locked`. Never run a binary from an untrusted source.

## Supported versions

Only the latest release (currently **2.0.0**) receives fixes. Builds target GTA III – The
Definitive Edition **1.112.48699928** exclusively.
