# Tests et oracles
| Cible | Oracle | Cartes |
|---|---|---|
| 68000 / Z80 | crates de l'utilisateur (déjà validées) + fumée | T001 |
| ROMs | CRC de la table générée, `python tools/check_roms.py` | T100-T102 |
| YM2151 | vecteurs ymfm hérités du CPS1 (tests-data/ym2151) | T203 |
| Vidéo | valeurs exactes des cartes, puis captures MAME 0.287 (tools/mame_golden.ps1), seuil 2 % | T300-T306, T404 |
| MCS-48 / 7751 | tests d'instructions + exécution du vrai 7751.bin | T500-T507 |
| uPD7759 | valeurs exactes des cartes | T707-T709 |
Tests avec ROM : `#[ignore]`, lancés par `cargo test -- --include-ignored`. Chemins dans s16.toml (non versionné).
`metrics/<suite>.json` = {"pass","fail","total"} : le gate refuse une baisse.
