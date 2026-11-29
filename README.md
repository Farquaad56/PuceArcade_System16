# PuceArcade System16
Émulateur Sega System 16A / 16B en Rust. Priorité : **Shinobi**. Référence : MAME 0.287.
CPU : [puce-m68k](https://github.com/Farquaad56/CPU-Motorola_68K_Crates_Rust), [puce-z80](https://github.com/Farquaad56/CPU-Zilog-Z80_Crates_Rust) ;
frontal : [PuceArcade_JammaGui_Crates](https://github.com/Farquaad56/PuceArcade_JammaGui_Crates). Aucune ROM n'est fournie.
## Jeux
La fenêtre « Jeux » liste les 184 jeux System 16 de MAME, étiquetés System 16A, 16B ou 16C, avec un filtre par système.
**115 jeux jouables** (liste : `supported_games()` dans `crates/s16-cart/src/game.rs`) : ceux sans protection CPU ou
protégés par un FD1089A/B ou un FD1094, à commandes standard, dont Shinobi, Golden Axe, Altered Beast, Alien Syndrome,
Fantasy Zone, Tetris et Wonder Boy III (le suffixe `d` désigne une version déjà déchiffrée). Les autres sont affichés
« non pris en charge » : protections i8751 / MC-8123, commandes spéciales, cartes bootleg ou System 16C.

## Démarrer
1. Copier les ROMs : `powershell scripts/copy_roms.ps1` (voir docs/ROMS.md) puis `python tools/check_roms.py`.
2. `Copy-Item s16.example.toml s16.toml`
3. `powershell scripts/gate.ps1`
4. Kanban : `powershell scripts/kanban_import.ps1` (board `system16`).
`ref/mame-*` : extraits de MAME 0.287 (tag mame0287 ; licences d'origine, en-têtes conservés). `ref/cps1/` : modules repris de PuceArcade CPS1. Tout `ref/` est en lecture seule.
Outils : `python scripts/check_cards.py` (cohérence des cartes). Index des cartes : `tasks/INDEX.md`.
