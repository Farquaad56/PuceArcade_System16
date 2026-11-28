# Compare le corps de chaque carte Hermes au fichier tasks/<id>.md (usage : python scripts/kanban_check.py [From])
import json, subprocess, sys, pathlib
root = pathlib.Path(__file__).resolve().parent.parent
frm = sys.argv[1] if len(sys.argv) > 1 else "T000"
cards = json.loads((root / "tasks/board.json").read_text(encoding="utf-8"))
def hermes(*a):
    return json.loads(subprocess.run(["hermes", "kanban", "--board", "system16", *a, "--json"], capture_output=True).stdout.decode("utf-8"))
tasks = hermes("list")
tasks = tasks if isinstance(tasks, list) else tasks.get("tasks", [])
by_title = {t["title"]: t["id"] for t in tasks}
active = False; ok = bad = 0
norm = lambda s: s.replace("\r\n", "\n").strip()
for c in cards:
    active = active or c["id"] == frm
    if not active: continue
    tid = by_title.get(c["title"])
    if not tid: print(c["id"], "introuvable"); bad += 1; continue
    j = hermes("show", tid)
    same = norm((j.get("task") or j).get("body", "")) == norm((root / c["file"]).read_text(encoding="utf-8"))
    ok += same; bad += not same
    if not same: print(c["id"], c["status"], "DIFFERENT")
print(f"identiques={ok} differents={bad}")
