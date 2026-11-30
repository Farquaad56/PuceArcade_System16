# ADR-004 - System 18 (Shadow Dancer)
## Contexte
L'utilisateur ajoute la System 18, Shadow Dancer en premier. `s16-common` est gelé.
## Décision
- Dégel limité à la carte T900 : variante `Board::System18`, constante `CLOCK_18`, méthode `Board::audio_hz()`. Rien d'autre.
- Nouveaux crates `s16-vdp315` (VDP 315-5313, mode 5) et `s16-ym3438` (port de ymfm, d'après s16-ym2151 qui ne change pas).
- RF5C68 et 315-5296 dans `s16-bus`. Le PSG du VDP n'est pas émulé (volume 0 dans segas18.cpp).
- Références vérifiables produites avec le C++ de MAME : `tools/vdp_golden.py` -> `tests-data/vdp/`, `tools/ym3438_golden.py` -> `tests-data/ym3438/`.
## Conséquences
Spécification : `docs/spec/06-system18.md`. Cartes T900 à T921. Les autres jeux System 18 (autres cartes ROM, FD1094, MCU) restent hors périmètre.
