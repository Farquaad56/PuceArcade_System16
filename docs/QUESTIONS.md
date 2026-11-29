# Questions ouvertes (le codeur ajoute ici, il ne tranche pas)
- Q-RASTER : écritures textram/PPI en cours de trame non reproduites (ADR-002). Rouvrir si un golden diffère par bandes.
- Q-DAC : échelle et centrage du DAC 8 bits du 7751 à comparer à un WAV de MAME (carte T507).
- Q-OPENBUS : l'open bus du 315-5195 est simplifié à 0xFF.
- Q-WAIT : wait states 68000 non modélisés (Bus::wait_clocks = 0), comme MAME.
- Q-FLIP : retournement d'écran traité en T800 seulement (Shinobi ne l'utilise qu'en meuble cocktail).
- Q-PPI (résolue) : la spec 01 n' prévoyait que le mode 1 ; Shinobi programme le mode 2 (0xC0) : son muet. Corrigé d'après i8255.cpp.
- Q-M68KSTATE (ouverte, limite connue) : l'état STOP du 68000 n'est pas dans CpuState de puce-m68k ; un savestate pris pendant un STOP reprend après l'instruction.
