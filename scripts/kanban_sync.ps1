# Met à jour le board Hermes après une révision des cartes, SANS dupliquer (reprise du script CPS1) :
# create (même clé d'idempotence) rend l'id existant ou crée les nouvelles cartes ; edit remplace titre et corps à partir de -From ;
# link ajoute les dépendances manquantes.
param([string]$Root = "H:\__Emulator__\PuceArcade_System16", [string]$Assignee = "rust-dev", [string]$BoardSlug = "system16",
      [string]$KeyPrefix = "pucearcade-system16", [string]$From = "T000")
$ErrorActionPreference = "Continue"
# Windows PowerShell 5.1 n'échappe pas les guillemets des arguments passés à un exécutable. PowerShell 7.3+ le fait.
function Esc([string]$s) { if ($PSVersionTable.PSVersion.Major -lt 7) { $s -replace '(\\*)"', '$1$1\"' } else { $s } }
& hermes kanban boards switch $BoardSlug | Out-Null
$cards = Get-Content "$Root\tasks\board.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$ids = @{}; $active = $false
foreach ($t in $cards) {
  if ($t.id -eq $From) { $active = $true }
  $a = @("kanban","create",$t.title,"--body-file","$Root\$($t.file)","--idempotency-key","$KeyPrefix-$($t.id)","--workspace","dir:$Root","--tenant",$BoardSlug,"--assignee",$Assignee,"--json")
  foreach ($d in $t.deps) { if ($ids.ContainsKey($d)) { $a += @("--parent",$ids[$d]) } }
  $raw = & hermes @a
  try { $out = $raw | ConvertFrom-Json } catch { Write-Host "ERREUR $($t.id) : $raw"; exit 1 }
  $id = if ($out.task_id) { $out.task_id } else { $out.id }
  if (-not $id) { Write-Host "ERREUR $($t.id) : pas d'id dans $raw"; exit 1 }
  $ids[$t.id] = $id
  if (-not $active -or $t.status -eq "done") { continue }
  $body = Get-Content "$Root\$($t.file)" -Raw -Encoding UTF8
  & hermes kanban edit $id --title (Esc $t.title) --body (Esc $body) | Out-Null
  foreach ($d in $t.deps) { if ($ids.ContainsKey($d)) { & hermes kanban link $ids[$d] $id 2>&1 | Out-Null } }
  Write-Host "$($t.id) -> $id (mis à jour)"
}
Write-Host "Synchronisation terminée."
