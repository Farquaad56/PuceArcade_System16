# 01 — System 16A : carte mémoire et E/S (segas16a.cpp l.1247-1257, 458-576)
## 68000 (adresse sur 24 bits)
Une plage [début, fin] avec miroir M correspond si `(a & !M)` est dans [début, fin]. Lecture non mappée : 0xFFFF. Écriture non mappée : ignorée.
| Début | Fin | Miroir | Contenu |
|---|---|---|---|
| 000000 | 03FFFF | 380000 | ROM programme (écriture ignorée) |
| 400000 | 407FFF | B88000 | tileram (0x4000 mots) |
| 410000 | 410FFF | B8F000 | textram (0x800 mots) |
| 440000 | 4407FF | 3BF800 | sprite RAM (0x400 mots) |
| 840000 | 840FFF | 3BF000 | palette RAM (0x800 mots) |
| C40000 | C43FFF | 39C000 | E/S |
| C60000 | C6FFFF | 000000 | watchdog : lecture 0xFFFF, sans effet |
| C70000 | C73FFF | 38C000 | RAM de travail sauvegardée (0x2000 mots) |
## E/S : décalage en mots `o = ((a & !0x39C000) - 0xC40000) >> 1`, sélection `o & 0x1800`
- 0x0000 : PPI 8255, registre `o & 3`, octet BAS seulement (LDS). Lecture : octet | 0xFF00.
- 0x0800 : lecture `o & 3` : 0 SERVICE, 1 P1, 2 0xFF, 3 P2.
- 0x1000 : lecture : `o & 1` == 0 -> DSW1, 1 -> DSW2.
- autres : lecture 0xFFFF.
Les valeurs 8 bits sont rendues avec l'octet haut à 0xFF.
## Entrées (actives à 0) : voir `s16_common::InputState`.
## DIP de Shinobi (défaut MAME : DSW1 = 0xFF, DSW2 = 0xFC)
DSW1 : monnayeurs. DSW2 : b0 meuble (0 Upright), b1 son en démo (0 On), b2-3 vies (0x0C=3, 0x08=2, 0x04=5, 0x00=Free Play),
b4-5 difficulté (0x30 normale, 0x20 facile, 0x10 difficile, 0x00 très difficile), b6 balles (1 lentes), b7 langue (1 japonais, 0 anglais).
## PPI 8255 (i8255.cpp)
Seuls cas à gérer : écriture du mot de contrôle (registre 3), ports A/B/C, mode 0, et port A en sortie strobée : mode 1 sortie
OU mode 2 (b6 du contrôle). **Shinobi utilise le mode 2 (contrôle 0xC0)** ; tout ce qui suit sur le « mode 1 » vaut aussi en mode 2.
- Contrôle avec b7=1 : changement de mode -> latches A, B, C remis à 0, OBF=1 (vide), INTE=0 ; sorties réémises.
- Contrôle avec b7=0 : mise à 0/1 d'un bit du port C : bit `(v>>1)&7` := `v&1` (en mode 1, le bit 6 règle INTE A).
- Mode 1 sortie A : écrire le port A émet A et met OBF=0. `pc6_w(0)` (acquittement) : si OBF==0 alors OBF=1.
- Sortie du port C en mode 1 : b7 = OBF, b3 = INTR (= INTE && OBF, OBF=1 signifiant tampon vide), b0-b2 = latch C.
- Mode 1 sortie si `(contrôle & 0x60) == 0x20` et `contrôle & 0x10 == 0`.
## Effets des ports (segas16a.cpp l.458-524)
- Port B : b7 écran retourné, b4 affichage actif (0 = image noire), b0-b1 compteurs de pièces.
- Port C : NMI du Z80 active quand b7 == 0 (le Z80 déclenche sur le front) ; colscroll = `!(C & 0x04)` ; rowscroll = `!(C & 0x02)` ; b0 = coupure du son (0 = muet).
- Port A : latch son.
