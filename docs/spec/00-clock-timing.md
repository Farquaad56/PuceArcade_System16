# 00 — Horloges et trame
## Matériel (MAME 0.287)
| | System 16A (segas16a.cpp system16a) | System 16B (segas16b.cpp system16b) |
|---|---|---|
| 68000 | 10 MHz | 10 MHz |
| Z80 | 4 MHz | 5 MHz |
| YM2151 | 4 MHz | 4 MHz |
| Samples | uPD7751 (MCS-48) 6 MHz, cycle machine = 15 horloges | uPD7759 640 kHz |
| Écran | 60 Hz, 342 x 262 | pixel 6,2937 MHz, 400 x 262 (≈60,05 Hz) |
| Visible | 320 x 224 | 320 x 224 |
## Base de temps (ADR-001)
Constantes dans `s16_common::clock` (CLOCK_16A, CLOCK_16B). Ne jamais les recopier ailleurs.
## Événements d'une trame (t relatif au début de trame)
1. 16B seulement, ligne 261 : verrouillage des registres de tilemap (`Latch16B`). La valeur verrouillée sert à la trame suivante.
2. Ligne 224 (`vblank_offset`) : d'abord rendu complet de l'image, puis IRQ4 (maintenue jusqu'à l'acquittement, `irq4_line_hold`).
IRQ4 = autovecteur : `Bus::ipl` rend 4 tant que la demande est active ; `Bus::int_ack` l'efface et rend None.
## YM2151
Un échantillon toutes les 64 horloges YM (62 500 Hz). Sur les deux cartes, la sortie IRQ du YM2151 n'est reliée à rien
(aucun irq_handler dans les machines system16a et system16b) : le Z80 lit le statut.
