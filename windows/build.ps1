<#
Builds Kerosene Multi on Windows and packages it for other people.

  .\windows\build.ps1            -> dist\KeroseneMulti-<version>.zip

Needs: Rust (https://rustup.rs) with the x86_64-pc-windows-msvc toolchain and the
Visual Studio Build Tools ("Desktop development with C++").  Nothing else.
#>
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# A CPU level the game itself needs (AVX2).
$env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
cargo build --release --locked --lib --bin lanrelay
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

$out = if ($env:CARGO_TARGET_DIR) { Join-Path $env:CARGO_TARGET_DIR 'release' } else { Join-Path $root 'target\release' }

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches.Groups[1].Value
$name = "KeroseneMulti-$version"
$stage = Join-Path $root "dist\$name"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force "$stage\mods\Multi" | Out-Null

Copy-Item $out\kerosene_multi.dll "$stage\mods\Multi.asi"
Copy-Item settings.example.ini "$stage\mods\Multi\settings.ini"
Copy-Item $out\lanrelay.exe "$stage\lanrelay.exe"
Copy-Item windows\install.ps1, windows\INSTALL.txt, LICENSE "$stage\"

$zip = Join-Path $root "dist\$name.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path "$stage\*" -DestinationPath $zip
Write-Host "built $zip"
