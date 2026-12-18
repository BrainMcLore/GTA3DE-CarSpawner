param(
    [string]$Version = "",
    [switch]$SkipBuild,
    [switch]$NoZip
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $Version) {
    $m = Select-String -Path (Join-Path $root "Cargo.toml") -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $m) { throw "Could not read workspace version from Cargo.toml" }
    $Version = $m.Matches[0].Groups[1].Value
}

if (-not $SkipBuild) {
    Write-Host "==> cargo build --release --workspace --locked"
    # Windows PowerShell 5 treats cargo's stderr progress output as a terminating error when
    # ErrorActionPreference is Stop, so relax it for the native call and check $LASTEXITCODE instead.
    $previousErrorAction = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    & cargo build --release --workspace --locked 2>&1 | ForEach-Object { Write-Host $_ }
    $cargoExit = $LASTEXITCODE
    $ErrorActionPreference = $previousErrorAction
    if ($cargoExit -ne 0) { throw "cargo build failed with exit code $cargoExit" }
}

$bin = Join-Path $root "target\release"
foreach ($file in @("CarSpawner.dll", "CarSpawnerInjector.exe")) {
    if (-not (Test-Path (Join-Path $bin $file))) { throw "Missing build output: $file" }
}

$dist = Join-Path $root "dist"
$name = "GTA3DE-CarSpawner-v$Version-win64"
$pkg = Join-Path $dist $name
New-Item -ItemType Directory -Force -Path $dist | Out-Null
if (Test-Path $pkg) { Remove-Item $pkg -Recurse -Force }
New-Item -ItemType Directory -Force -Path $pkg | Out-Null

Copy-Item (Join-Path $bin "CarSpawner.dll") $pkg
Copy-Item (Join-Path $bin "CarSpawnerInjector.exe") $pkg
foreach ($doc in @("README.md", "README_RU.md", "LICENSE", "THIRD_PARTY_NOTICES.md", "CHANGELOG.md")) {
    $source = Join-Path $root $doc
    if (Test-Path $source) { Copy-Item $source $pkg }
}
# Credits for the embedded vehicle thumbnails.
$vehicleCredits = Join-Path $root "assets\vehicles\CREDITS.md"
if (Test-Path $vehicleCredits) {
    New-Item -ItemType Directory -Force -Path (Join-Path $pkg "licenses") | Out-Null
    Copy-Item $vehicleCredits (Join-Path $pkg "licenses\VEHICLE_THUMBNAIL_CREDITS.md")
}

# Top-level convenience copies used for local testing.
Copy-Item (Join-Path $pkg "CarSpawner.dll") $dist -Force
Copy-Item (Join-Path $pkg "CarSpawnerInjector.exe") $dist -Force

if (-not $NoZip) {
    $zip = Join-Path $dist "$name.zip"
    if (Test-Path $zip) { Remove-Item $zip -Force }
    Compress-Archive -Path $pkg -DestinationPath $zip -CompressionLevel Optimal

    $hashLines = @()
    foreach ($f in @("CarSpawner.dll", "CarSpawnerInjector.exe")) {
        $h = (Get-FileHash (Join-Path $pkg $f) -Algorithm SHA256).Hash.ToLower()
        $hashLines += "$h  $f"
    }
    $zipHash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
    $hashLines += "$zipHash  $name.zip"
    $hashText = ($hashLines -join "`n") + "`n"
    [System.IO.File]::WriteAllText((Join-Path $dist "SHA256SUMS.txt"), $hashText, (New-Object System.Text.UTF8Encoding($false)))
    Write-Host "==> Created $zip"
    Get-Content (Join-Path $dist "SHA256SUMS.txt")
} else {
    Write-Host "==> Unpacked release folder: $pkg"
}

Write-Host "==> Package contents:"
Get-ChildItem $pkg | Select-Object Name, Length | Format-Table -AutoSize
