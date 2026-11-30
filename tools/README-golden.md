# Captures de référence (golden)
`powershell tools/mame_golden.ps1 -Game <jeu> -Frames 120,600,1500,3000 -Out tests-data/golden/<jeu>`
MAME 0.287 (`X:\Mame_0287\mame.exe`), une exécution par trame, configuration vierge, son coupé.
Sortie : `f%06d.png`, 320×224. Les captures ne sont PAS versionnées. Si elles sont vides : ajouter `-Show`.
Le romset fusionné `shinobi.zip` suffit à MAME pour le parent et les clones.

## System 18 (références calculées avec le C++ de MAME, MSVC requis ; ne pas régénérer pour faire passer un test)
`python tools/vdp_golden.py` -> `tests-data/vdp/` ; `python tools/ym3438_golden.py` -> `tests-data/ym3438/`.

## YM2151
Les vecteurs `tests-data/ym2151/` viennent de PuceArcade CPS1 (ymfm, BSD-3). Format : voir `ref/cps1/tools/README-golden.md`.
