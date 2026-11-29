# Questions ouvertes (le codeur ajoute ici, il ne tranche pas)
- Q-RASTER : écritures textram/PPI en cours de trame non reproduites (ADR-002). Rouvrir si un golden diffère par bandes.
- Q-DAC : échelle et centrage du DAC 8 bits du 7751 à comparer à un WAV de MAME (carte T507).
- Q-OPENBUS : l'open bus du 315-5195 est simplifié à 0xFF.
- Q-WAIT : wait states 68000 non modélisés (Bus::wait_clocks = 0), comme MAME.
- Q-FLIP (T800 faite) : vérifié à l'œil sur shinobi et shinobi5 (DSW2 = FD, tour du joueur 2). La comparaison golden avec MAME demandée par la carte n'est PAS faite (pas de captures).
- Q-GOLDEN (ouverte) : tests-data/golden n'existe pas ; aucune image ni aucun son n'a été comparé à MAME.
- Q-PPI (résolue) : la spec 01 n' prévoyait que le mode 1 ; Shinobi programme le mode 2 (0xC0) : son muet. Corrigé d'après i8255.cpp.
- Q-M68KSTATE (ouverte, limite connue) : l'état STOP du 68000 n'est pas dans CpuState de puce-m68k ; un savestate pris pendant un STOP reprend après l'instruction.

## Q-5250 : comparateur 315-5250 (carte 171-5797) — RÉSOLU

Source ajoutée : ref/mame-sega/segaic16_m.cpp et .h. Comparateur porté dans compare5250.rs.
