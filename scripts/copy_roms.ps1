# Copie les ROMs nécessaires depuis le dossier MAME vers le répertoire de travail.
param([string]$Mame = "X:\Mame_0287\roms", [string]$Dest = "H:\__Emulator__\PuceArcade_System16\roms")
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $Dest | Out-Null
foreach ($zip in @("shinobi.zip")) {   # set fusionné : contient le parent et tous les clones
  Copy-Item -Path (Join-Path $Mame $zip) -Destination $Dest -Force
  Write-Host "copié : $zip"
}
Write-Host "Vérifier : python tools/check_roms.py"
