<#
Installs ViceLAN into the mods folder of the game's launcher.

  .\install.ps1                                    -> %LOCALAPPDATA%\victory\mods
  .\install.ps1 -Mods "D:\Games\vodka-win64\mods"  -> any other launcher's mods folder

The folder must already hold ViceHook.dll, the script hook that loads .asi mods.
An existing ViceLAN\settings.ini is kept.  Close the game first: Windows will not
replace a loaded ViceLAN.asi.
#>
param([string]$Mods = (Join-Path $env:LOCALAPPDATA 'victory\mods'))
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

if (-not (Test-Path (Join-Path $Mods 'ViceHook.dll'))) {
    throw "ViceHook.dll is not in $Mods. Install ViceHook first, or pass -Mods with the right folder."
}
New-Item -ItemType Directory -Force (Join-Path $Mods 'ViceLAN') | Out-Null
Copy-Item (Join-Path $here 'mods\ViceLAN.asi') (Join-Path $Mods 'ViceLAN.asi') -Force
$settings = Join-Path $Mods 'ViceLAN\settings.ini'
if (Test-Path $settings) {
    Write-Host "kept your settings: $settings"
} else {
    Copy-Item (Join-Path $here 'mods\ViceLAN\settings.ini') $settings
}

# An earlier build of this mod, under its old name, would run beside this one
# and fight it for the port: it is set aside (renamed, not deleted).
$old = Join-Path $Mods 'Multi.asi'
if (Test-Path $old) {
    Move-Item $old "$old.disabled" -Force
    Write-Host "set aside the old build: $old -> Multi.asi.disabled"
}

Write-Host "installed: $Mods\ViceLAN.asi"
Write-Host 'In game: press F7.'
