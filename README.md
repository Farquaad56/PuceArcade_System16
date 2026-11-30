# PuceArcade System16
Émulateur Sega System 16A / 16B et System 18 en Rust. Priorité : **Shinobi**. Référence : MAME 0.287.
CPU : [puce-m68k](https://github.com/Farquaad56/CPU-Motorola_68K_Crates_Rust), [puce-z80](https://github.com/Farquaad56/CPU-Zilog-Z80_Crates_Rust) ;
frontal : [PuceArcade_JammaGui_Crates](https://github.com/Farquaad56/PuceArcade_JammaGui_Crates). Aucune ROM n'est fournie.
## Jeux
La fenêtre « Jeux » liste les 184 jeux System 16 de MAME, étiquetés System 16A, 16B ou 16C, avec un filtre par système.
**152 jeux jouables**, dont 149 sur System 16 (liste : `supported_games()` dans `crates/s16-cart/src/game.rs`) : ceux sans protection CPU ou
protégés par un FD1089A/B, un FD1094, un microcontrôleur i8751 ou un Z80 son chiffré MC-8123, à commandes standard (plus Passing Shot 4 joueurs, SDI / Defense, Dunk Shot et Quartet), dont Shinobi, Golden Axe, Altered Beast, Alien Syndrome,
Fantasy Zone, Tetris et Wonder Boy III (le suffixe `d` désigne une version déjà déchiffrée). Les autres sont affichés
« non pris en charge » : protection 315-5177, autres commandes spéciales, cartes bootleg ou System 16C.

### System 18

Seul **Shadow Dancer** est pris en charge : `shdancer` (monde), `shdancer1` (États-Unis) et `shdancerj`
(Japon). Image 320 x 224 à 57,23 Hz, son à 55 556 Hz (2 x YM3438 et RF5C68), vidéo System 16B mêlée au
VDP 315-5313.

Limites : les autres jeux System 18 sont affichés « non pris en charge » ; le PSG du VDP n'est pas émulé
(il est muet sur cette carte, comme dans MAME) ; la comparaison des images avec MAME est décrite dans
`docs/STATE.md`.

### Commandes spéciales

| Jeu | Commandes |
|---|---|
| SDI / Defense | directions : satellite ; boutons 3, 4, 5, 6 : viseur haut, bas, gauche, droite ; bouton 1 : tir |
| Dunk Shot | directions : trackball du joueur ; boutons 1 et 2. Sur `dunkshota`, on rejoint avec le bouton 2 |
| Passing Shot 4 joueurs, Center Court | 4 manettes, boutons 1 à 4 |
| Quartet (`quartet`, `quarteta`) | 4 manettes à 2 boutons ; chaque joueur entre avec sa propre pièce (1 à 4) |

Tough Turf (`tturf`), Wonder Boy III (`wb3`) et Dump Matsumoto utilisent, comme dans MAME, une simulation
de leur i8751.

Les joueurs 3 et 4 n'ont pas de touches par défaut : les attribuer dans l'écran des commandes, ou
brancher des manettes. La souris ne pilote pas encore les trackballs.

## Démarrer
1. Copier les ROMs : `powershell scripts/copy_roms.ps1` (voir docs/ROMS.md) puis `python tools/check_roms.py`.
2. `Copy-Item s16.example.toml s16.toml`
3. `powershell scripts/gate.ps1`
4. Kanban : `powershell scripts/kanban_import.ps1` (board `system16`).
`ref/mame-*` : extraits de MAME 0.287 (tag mame0287 ; licences d'origine, en-têtes conservés). `ref/cps1/` : modules repris de PuceArcade CPS1. Tout `ref/` est en lecture seule.
Outils : `python scripts/check_cards.py` (cohérence des cartes). Index des cartes : `tasks/INDEX.md`.
