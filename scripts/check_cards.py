#!/usr/bin/env python3
"""Vérifie les cartes : chaîne de dépendances, fichiers de référence existants, plages de lignes, budgets."""
import json, re, sys, pathlib
root = pathlib.Path(__file__).resolve().parent.parent
board = json.loads((root / "tasks/board.json").read_text(encoding="utf-8"))
errors, seen, budgets = [], set(), []
for c in board:
    p = root / c["file"]
    text = p.read_text(encoding="utf-8")
    errors += [f"{c['id']} : dépendance {d} absente avant la carte" for d in c["deps"] if d not in seen]
    seen.add(c["id"])
    read = text.split("## À lire", 1)[1].split("\n## ", 1)[0]
    for line in re.findall(r"^- (.+)$", read, re.M):
        path = line.split(" (")[0].strip()
        if path.startswith(("ref/", "docs/")):
            f = root / path
            if not f.is_file():
                errors.append(f"{c['id']} : fichier absent {path}"); continue
            m = re.search(r"\(lignes (\d+)-(\d+)\)", line)
            if m and int(m[2]) > len(f.read_text(encoding="utf-8", errors="replace").split("\n")):
                errors.append(f"{c['id']} : plage hors fichier {line}")
    m = re.search(r"session ≈ (\d+)k", text)
    budgets.append((int(m[1]), c["id"]))
    if int(m[1]) > 60: errors.append(f"{c['id']} : budget {m[1]}k > 60k")
print(f"{len(board)} cartes, session max {max(budgets)[0]}k ({max(budgets)[1]}), erreurs : {len(errors)}")
print("\n".join(errors))
sys.exit(1 if errors else 0)
