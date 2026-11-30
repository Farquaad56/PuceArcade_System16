# Index des cartes (chaîne linéaire : chaque carte dépend de la précédente ; profil rust-dev)

Jalons : **T404** Shinobi 16A à l'image · **T507** avec les voix · **T603** jouable dans le frontal · **T712** Shinobi 16B.

| Ordre | Id | Phase | Titre | Session estimée |
|---|---|---|---|---|
| 1 | T000 | P0 Fondations | Workspace vérifié, gate, métriques | 12k |
| 2 | T001 | P0 Fondations | Test de fumée puce-m68k et puce-z80 | 14k |
| 3 | T002 | P0 Fondations | s16-testkit : comparaison aux captures MAME 320x224 | 15k |
| 4 | T003 | P0 Fondations | s16-cart : erreurs et configuration s16.toml | 18k |
| 5 | T100 | P1 ROMs | s16-cart : sources zip / dossier / parent avec repli CRC | 20k |
| 6 | T101 | P1 ROMs | s16-cart : construction des régions | 16k |
| 7 | T102 | P1 ROMs | s16-cart : chargement d'un jeu, DIP, liste des jeux | 18k |
| 8 | T200 | P2 Bus et son de base (16A) | s16-bus : PPI 8255 (mode 0 et mode 1 en sortie) | 18k |
| 9 | T201 | P2 Bus et son de base (16A) | s16-bus : carte mémoire 68000 16A (mémoires) | 18k |
| 10 | T202 | P2 Bus et son de base (16A) | s16-bus : E/S 68000 16A et effets vidéo du PPI | 16k |
| 11 | T203 | P2 Bus et son de base (16A) | s16-ym2151 : reprise du crate validé du CPS1 | 18k |
| 12 | T204 | P2 Bus et son de base (16A) | s16-bus : serveur de broches Z80 générique | 24k |
| 13 | T205 | P2 Bus et son de base (16A) | s16-bus : carte son 16A (carte, latch, NMI, YM2151) | 21k |
| 14 | T300 | P3 Vidéo 16A | s16-gfx : palette | 14k |
| 15 | T301 | P3 Vidéo 16A | s16-gfx : décodage des tuiles et des mots de tuile | 15k |
| 16 | T302 | P3 Vidéo 16A | s16-gfx : tampon de couche, priorités et couche texte | 19k |
| 17 | T303 | P3 Vidéo 16A | s16-gfx : plan 16A sans défilement par ligne (pages, plan virtuel) | 18k |
| 18 | T304 | P3 Vidéo 16A | s16-gfx : plan 16A, défilement par ligne et par colonne | 16k |
| 19 | T305 | P3 Vidéo 16A | s16-gfx : sprites 16A | 19k |
| 20 | T306 | P3 Vidéo 16A | s16-gfx : composition 16A et render_frame | 17k |
| 21 | T400 | P4 Intégration 16A (image) | s16-core : Machine 16A (construction, reset) | 23k |
| 22 | T401 | P4 Intégration 16A (image) | s16-core : hôte 68000 et ordonnanceur | 23k |
| 23 | T402 | P4 Intégration 16A (image) | s16-core : VBLANK, rendu et IRQ4 | 15k |
| 24 | T403 | P4 Intégration 16A (image) | s16-core : API publique, audio par trame | 15k |
| 25 | T404 | P4 Intégration 16A (image) | Shinobi (16A) : démarrage et mode attract (golden MAME, image) | 16k |
| 26 | T500 | P5 uPD7751 (samples 16A) | s16-mcs48 : état, mémoire, boucle d'instruction | 19k |
| 27 | T501 | P5 uPD7751 (samples 16A) | s16-mcs48 : arithmétique et logique | 27k |
| 28 | T502 | P5 uPD7751 (samples 16A) | s16-mcs48 : transferts et registres | 26k |
| 29 | T503 | P5 uPD7751 (samples 16A) | s16-mcs48 : sauts, appels, retours | 24k |
| 30 | T504 | P5 uPD7751 (samples 16A) | s16-mcs48 : ports, expandeur, timer, interruptions | 26k |
| 31 | T505 | P5 uPD7751 (samples 16A) | s16-mcs48 : expandeur de ports i8243 | 15k |
| 32 | T506 | P5 uPD7751 (samples 16A) | s16-bus : câblage du uPD7751 (SampleChip16A) | 20k |
| 33 | T507 | P5 uPD7751 (samples 16A) | Shinobi avec samples : intégration audio | 16k |
| 34 | T508 | P5 uPD7751 (samples 16A) | s16-core : savestates | 24k |
| 35 | T600 | P6 Frontal JAMMA | s16-gui : dépendances JAMMA et entrées | 17k |
| 36 | T601 | P6 Frontal JAMMA | s16-gui : adaptateur S16Board | 22k |
| 37 | T602 | P6 Frontal JAMMA | s16-gui : DIP, savestates et driver (catalogue) | 21k |
| 38 | T603 | P6 Frontal JAMMA | s16-gui : point d'entrée et validation manuelle | 12k |
| 39 | T604 | P6 Frontal JAMMA | s16-gui : débogueur CPU (68000, Z80, mémoire) | 23k |
| 40 | T605 | P6 Frontal JAMMA | s16-gui : débogueur vidéo et son | 23k |
| 41 | T606 | P6 Frontal JAMMA | s16-gui : tests d'intégration par le contrat | 14k |
| 42 | T700 | P7 System 16B | s16-bus : 315-5195, registres et redécoupage | 20k |
| 43 | T701 | P7 System 16B | s16-bus : bus 68000 16B (dispatch par régions) | 23k |
| 44 | T702 | P7 System 16B | s16-bus : E/S 16B et effets du mapper | 16k |
| 45 | T703 | P7 System 16B | s16-gfx : plan 16B, latch et défilement global / par ligne | 17k |
| 46 | T704 | P7 System 16B | s16-gfx : plan 16B, défilement par colonne | 14k |
| 47 | T705 | P7 System 16B | s16-gfx : sprites 16B avec zoom | 21k |
| 48 | T706 | P7 System 16B | s16-gfx : composition 16B | 17k |
| 49 | T707 | P7 System 16B | s16-upd7759 : tables et décodage ADPCM | 15k |
| 50 | T708 | P7 System 16B | s16-upd7759 : machine d'états | 23k |
| 51 | T709 | P7 System 16B | s16-upd7759 : interface esclave (MD, RESET, port, DRQ, temps) | 18k |
| 52 | T710 | P7 System 16B | s16-bus : carte son 16B | 21k |
| 53 | T711 | P7 System 16B | s16-core : Machine 16B (variantes de carte) | 26k |
| 54 | T712 | P7 System 16B | Shinobi System 16B (shinobi5, carte 171-5358) : golden | 16k |
| 55 | T713 | P7 System 16B | Shinobi System 16B (shinobi6, carte 171-5521) | 15k |
| 56 | T714 | P7 System 16B | Savestates 16B et catalogue frontal | 20k |
| 57 | T800 | P8 Finition | Écran retourné (meuble cocktail) | 16k |
| 58 | T801 | P8 Finition | Mesure de performances | 14k |
| 59 | T900 | P9 System 18 | System 18 : Board, horloges et fréquence audio | 35k |
| 60 | T901 | P9 System 18 | System 18 : romsets, DIP et catalogue de Shadow Dancer | 40k |
| 61 | T902 | P9 System 18 | s16-vdp315 : registres, ports et mémoires du VDP | 45k |
| 62 | T903 | P9 System 18 | s16-vdp315 : DMA, remplissage et copie | 42k |
| 63 | T904 | P9 System 18 | s16-vdp315 : lignes, registre d'état et compteurs HV | 30k |
| 64 | T905 | P9 System 18 | s16-vdp315 : rendu du plan B et banc d'images de référence | 50k |
| 65 | T906 | P9 System 18 | s16-vdp315 : plan A et fenêtre | 45k |
| 66 | T907 | P9 System 18 | s16-vdp315 : sprites du VDP | 38k |
| 67 | T908 | P9 System 18 | s16-vdp315 : ombre, surbrillance et mode 32 colonnes | 32k |
| 68 | T909 | P9 System 18 | s16-gfx : rendu System 18 (8 banques de tuiles et mélange du VDP) | 48k |
| 69 | T910 | P9 System 18 | s16-bus : circuit d'E/S Sega 315-5296 | 25k |
| 70 | T911 | P9 System 18 | s16-bus : plan mémoire 68000 de la System 18 | 55k |
| 71 | T912 | P9 System 18 | s16-bus : PCM Ricoh RF5C68 | 30k |
| 72 | T913 | P9 System 18 | s16-ym3438 : registres OPN2 | 55k |
| 73 | T914 | P9 System 18 | s16-ym3438 : moteur FM | 55k |
| 74 | T915 | P9 System 18 | s16-ym3438 : puce, minuteries et références MAME | 55k |
| 75 | T916 | P9 System 18 | s16-bus : carte son System 18 | 50k |
| 76 | T917 | P9 System 18 | s16-core : carte System 18 (machine sans vidéo) | 55k |
| 77 | T918 | P9 System 18 | s16-core : trame, VDP, DMA et rendu System 18 | 52k |
| 78 | T919 | P9 System 18 | s16-core : sauvegardes d'état System 18 | 32k |
| 79 | T920 | P9 System 18 | System 18 : jeux pris en charge, frontal et outils | 36k |
| 80 | T921 | P9 System 18 | Validation de Shadow Dancer face à MAME | 45k |

## Hors périmètre (cartes à rédiger plus tard par Claude)
Autres jeux non protégés (16A puis 16B) ; cartes ROM 171-5704 / 5797, multiplieur 315-5248 et compare/timer 315-5250 ;
protections FD1094, FD1089, MC-8123, i8751 ; bootlegs (system16.cpp).
