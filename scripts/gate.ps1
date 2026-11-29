$ErrorActionPreference = "Stop"
function Step($cmd) { Invoke-Expression $cmd; if ($LASTEXITCODE -ne 0) { Write-Host "GATE FAIL : $cmd"; exit 1 } }
Step "cargo fmt --all --check"
Step "cargo clippy --workspace --all-targets -- -D warnings"
Step "cargo test --workspace --no-run"
# Limite de temps : un test qui boucle ne doit jamais figer la session du codeur.
$p = Start-Process cargo -ArgumentList "test --workspace" -NoNewWindow -PassThru
$null = $p.Handle
if (-not $p.WaitForExit(300000)) {
  taskkill /T /F /PID $p.Id | Out-Null
  Write-Host "GATE FAIL : cargo test dépasse 5 min (test en boucle ; le trouver avec : cargo test -- --test-threads=1)"; exit 1
}
if ($p.ExitCode -ne 0) { Write-Host "GATE FAIL : cargo test --workspace"; exit 1 }
Step "python tools/gen_romsets.py --check"
if (Test-Path tools/check_metrics.ps1) { Step "powershell -NoProfile -File tools/check_metrics.ps1" }
Write-Host "GATE OK"
