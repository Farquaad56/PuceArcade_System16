# Importe tasks/board.json dans Hermes Kanban (board "system16", profil rust-dev).
# Chaîne linéaire : chaque carte a pour parent(s) ses dépendances. Idempotent (clé pucearcade-system16-<id>).
param([string]$Root = "H:\__Emulator__\PuceArcade_System16", [string]$Assignee = "rust-dev", [string]$BoardSlug = "system16")
$ErrorActionPreference = "Continue"
& hermes kanban boards create $BoardSlug --name "Sega System 16" 2>&1 | Out-Null
& hermes kanban boards switch $BoardSlug
$cards = Get-Content "$Root\tasks\board.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$ids = @{}
foreach ($t in $cards) {
  if ($t.status -eq "done") { continue }
  $a = @("kanban","create",$t.title,"--body-file","$Root\$($t.file)","--idempotency-key","pucearcade-system16-$($t.id)","--workspace","dir:$Root","--tenant",$BoardSlug,"--assignee",$Assignee,"--json")
  foreach ($d in $t.deps) { if ($ids.ContainsKey($d)) { $a += @("--parent",$ids[$d]) } }
  # carte sans parente importee : creee bloquee, l'utilisateur la debloque pour lancer la chaine
  if (-not ($a -contains "--parent")) { $a += @("--initial-status","blocked") }
  $raw = & hermes @a
  try { $out = $raw | ConvertFrom-Json } catch { Write-Host "ERREUR $($t.id) : $raw"; exit 1 }
  $id = if ($out.task_id) { $out.task_id } else { $out.id }
  if (-not $id) { Write-Host "ERREUR $($t.id) : pas d'id dans $raw"; exit 1 }
  $ids[$t.id] = $id
  Write-Host "$($t.id) -> $id"
}
Write-Host "Terminé : $($ids.Count) cartes."
