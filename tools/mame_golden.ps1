# Génère les captures de référence avec MAME.
# Exemple : powershell tools/mame_golden.ps1 -Game shinobi -Frames 120,600,1500,3000 -Out tests-data/golden/shinobi
param(
  [Parameter(Mandatory=$true)][string]$Game,
  [Parameter(Mandatory=$true)][int[]]$Frames,
  [Parameter(Mandatory=$true)][string]$Out,
  [string]$Mame = "X:\Mame_0287\mame.exe",
  [string]$RomPath = "",   # par défaut : paths.roms_dir de s16.toml
  [switch]$Show            # retire -video none si les captures sortent vides
)
$ErrorActionPreference = "Stop"
if (-not (Test-Path $Mame)) { throw "MAME introuvable : $Mame" }
if ($RomPath -eq "" -and (Test-Path "s16.toml")) {
  $m = Select-String -Path "s16.toml" -Pattern '^\s*roms_dir\s*=\s*"(.*)"' | Select-Object -First 1
  if ($m) { $RomPath = $m.Matches[0].Groups[1].Value }
}
if ($RomPath -eq "") { throw "Indiquer -RomPath ou renseigner paths.roms_dir dans s16.toml" }
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$outAbs = (Resolve-Path $Out).Path
$env:S16_PREFIX = "f"
$lua = (Resolve-Path "tools/mame_snap.lua").Path
$ErrorActionPreference = "Continue"
# Une exécution MAME par capture, avec une configuration vierge (cfg/nvram) : référence non perturbée.
foreach ($frame in $Frames) {
  $fresh = Join-Path ([System.IO.Path]::GetTempPath()) ("mame_fresh_" + $Game + "_" + [guid]::NewGuid().ToString("N"))
  New-Item -ItemType Directory -Force -Path (Join-Path $fresh "nvram"), (Join-Path $fresh "cfg") | Out-Null
  $env:S16_FRAMES = "$frame"
  $mameArgs = @($Game, "-rompath", $RomPath, "-sound", "none", "-nothrottle", "-skip_gameinfo",
            "-nvram_directory", (Join-Path $fresh "nvram"), "-cfg_directory", (Join-Path $fresh "cfg"),
            "-snapshot_directory", $outAbs, "-snapname", "%i", "-autoboot_script", $lua)
  if (-not $Show) { $mameArgs += @("-video", "none") }
  & $Mame @mameArgs 2>&1 | Out-Null
}
$ErrorActionPreference = "Stop"
Get-ChildItem -Path (Join-Path $outAbs $Game) -Filter "*.png" -ErrorAction SilentlyContinue |
  ForEach-Object { Move-Item -Force $_.FullName (Join-Path $outAbs $_.Name) }
Get-ChildItem $outAbs -Filter "f*.png" | Select-Object Name, Length
