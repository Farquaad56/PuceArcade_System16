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

## Liste de contrôle manuelle de l'interface (T603, à faire par l'utilisateur)
Préparer `s16.toml`, puis `cargo run --release -p s16-gui` depuis la racine du projet.
Touches par défaut du frontal (modifiables dans le menu des commandes).
- [ ] Pièce (`5`) : le crédit monte ; Start (`Entrée`) lance la partie.
- [ ] Joueur 1 : les 4 directions (flèches) et les 4 diagonales.
- [ ] Les 3 boutons (`Z`, `X`, `A` = Bouton 1, 2, 3) : tir, saut, magie.
- [ ] Manette, si branchée : croix, 3 boutons, Start, Select = pièce.
- [ ] Son : musique, bruitages et voix (échantillons), sans craquement ni dérive.
- [ ] Plein écran (`F11`) et retour.
- [ ] DIP (menu Machine) : changer la langue ou les vies, puis réinitialiser (`F3`).
- [ ] Savestate : sauver (`F5`), jouer, recharger (`F7`) ; changer d'emplacement (`F8`).
- [ ] Fermer et rouvrir : le dernier jeu et les réglages sont repris.
