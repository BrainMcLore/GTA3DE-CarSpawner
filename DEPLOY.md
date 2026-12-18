# Publishing to GitHub

This repository is ready to be pushed to GitHub and released. The release archive is built by
GitHub Actions on every `v*` tag — no binaries are committed to git.

## 1. Create the repository

Create an empty public repository on GitHub (for example `GTA3DE-CarSpawner`). Do **not** add a
README, `.gitignore` or licence on GitHub — they are already included here.

## 2. First push

The local git repository already has an initial commit on `main` and a `v2.0.0` tag (if not, run
the commands below manually from the project root):

```powershell
git init -b main
git add .
git commit -m "feat: GTA3DE CarSpawner 2.0.0 (Rust rewrite, RU/EN, vehicle thumbnails)"
git tag -a v2.0.0 -m "GTA3DE CarSpawner 2.0.0"
```

Connect the repository and push `main` **first** (the tag push triggers the release workflow):

```powershell
git remote add origin https://github.com/<your-username>/GTA3DE-CarSpawner.git
git push -u origin main
git push origin v2.0.0
```

> Pushing the tag starts `.github/workflows/release.yml`: it runs fmt, Clippy, tests, packages
> `GTA3DE-CarSpawner-v2.0.0-win64.zip` + `SHA256SUMS.txt` and creates a GitHub Release with
> generated notes automatically. Regular pushes/PRs run `.github/workflows/ci.yml`.

## 3. Repository settings (recommended)

- **About**: add a short description, the repository topics
  `gta3`, `gta-iii`, `definitive-edition`, `rust`, `mod`, `dll-injection`, `imgui`, `car-spawner`.
- **Releases**: nothing to configure; the workflow publishes them.
- **Pages**: optional — serve `docs/` if you want to host screenshots, not required.
- **Security**: enable private vulnerability reporting (see `SECURITY.md`).

## 4. Manual packaging (optional)

Without GitHub Actions, build the same archive locally:

```powershell
./scripts/package.ps1
```

Outputs:

- `dist/GTA3DE-CarSpawner-v2.0.0-win64.zip` — attach this file to a GitHub Release manually;
- `dist/SHA256SUMS.txt` — checksums for the DLL, injector and zip;
- `dist/CarSpawner.dll`, `dist/CarSpawnerInjector.exe` — ready-to-run local copies;
- `dist/GTA3DE-CarSpawner-v2.0.0-win64/` — unpacked release folder with READMEs, licence and
  third-party notices.

## 5. Checklist before tagging a new version

1. Bump `version` in the root `Cargo.toml` and update `CHANGELOG.md`.
2. Update file versions in `crates/car-spawner-dll/car_spawner.rc` and
   `crates/car-spawner-injector/injector.rc` (and `injector.manifest` if desired).
3. Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
   `cargo test --workspace --locked`, `./scripts/package.ps1`.
4. Test the built pair in game (DX12 and DX11, RU and EN).
5. Commit, tag `vX.Y.Z`, push `main` and the tag.

## Repository secrets

None are required. `release.yml` uses the automatically provided `GITHUB_TOKEN` with
`contents: write` permission.
