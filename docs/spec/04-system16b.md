# 04 — System 16B (segas16b.cpp, 315_5195.cpp, upd7759.cpp)
## Memory mapper 315-5195
32 registres. Accès 68000 : toute adresse NON servie par une région ; octet BAS (LDS) ; registre = (a >> 1) & 0x1F.
Région i (0..7) : taille = [0xFFFF, 0x1FFFF, 0x7FFFF, 0x1FFFFF][regs[0x10+2i] & 3] (masque) ; base = (regs[0x11+2i] << 16) & !masque.
Pour une entrée (offset, longueur L, miroir m) : début = base + (offset & masque) ; fin = début + min(L-1, masque) ; miroir = m & masque.
a correspond si `(a & !miroir)` est dans [début, fin]. Priorité : l'indice le PLUS PETIT gagne. Reset : registres à 0 (donc la ROM est en 0).
Une région sans gestionnaire de lecture (régions 1-2 des cartes 5521) laisse passer la lecture à la région suivante puis au mapper.
ROM : écriture ignorée (elle n'atteint PAS les registres).
| i | contenu | entrées (offset, longueur, miroir) |
|---|---|---|
| 0 | ROM programme 0 | 5358 : (0, 0x20000, 0xFE0000) à partir de rom+0 ; 5521 : (0, 0x40000, 0xFC0000) rom+0 |
| 1 | ROM 1 | 5358 : (0, 0x20000, 0xFE0000) rom+0x20000 ; 5521 : (0,0x40000,0xFC0000) rom+0x40000 (rien si hors ROM) |
| 2 | ROM 2 / banques | 5358 : (0,0x20000,0xFE0000) rom+0x40000 (rien si hors ROM) ; 5521 : (0,0x10000,0xFF0000) écriture = banque de tuiles |
| 3 | RAM de travail | (0, 0x4000, !0x3FFF) |
| 4 | sprites | (0, 0x800, 0xFFF800) |
| 5 | tileram + textram | (0, 0x10000, 0xFE0000) et (0x10000, 0x1000, 0xFEF000) |
| 6 | palette | (0, 0x1000, 0xFFF000) |
| 7 | E/S | (0, 0x4000, 0xFFC000) |
Banque de tuiles 5521 (rom_5704_bank_w) : si LDS : bank[o & 1] = d & 7, o = décalage en mots dans la région.
Registres actifs en écriture : 2 : si `v & 3 == 3` le 68000 est tenu en reset, sinon relâché (front -> reset du CPU) ;
3 : latch vers le son = v et INT du Z80 demandée ; 4 : si `v & 7 != 7` demande d'IRQ de niveau `!v & 7` (maintenue jusqu'à int_ack) ;
5 : v==1 : écrit le mot (r0<<8|r1) à l'adresse (r[0x0A]<<17 | r[0x0B]<<9 | r[0x0C]<<1) ; v==2 : lit le mot à (r[7]<<17 | r[8]<<9 | r[9]<<1) dans r0:r1.
0x10-0x1F : redécoupage. Lecture : 0-1 les latches ; 2 : 0x00 si `r[2]&3 == 3` sinon 0x0F ; 3 : octet venu du son ; autres : 0xFF.
Octet haut en lecture : 0xFF (open bus simplifié, Q-OPENBUS).
## E/S 16B : o = décalage en mots dans la région 7 & 0x1FFF ; sélection `o & 0x1800`
0x0000 écriture (LDS) : b6 retournement, b5 affichage actif, b0-b1 compteurs.
0x0800 lecture : o&3 : SERVICE, P1, 0xFF, P2. 0x1000 lecture : `o & 1` == 1 -> DSW1, 0 -> DSW2 (inverse du 16A).
## Z80 (5 MHz)
0000-7FFF ROM ; 8000-DFFF banque ; E800 lecture pread ; F800-FFFF RAM.
Ports : `p & 0xC0` : 0x00 YM2151 ; 0x40 écriture contrôle uPD7759 ; 0x80 lecture (busy_r << 7), écriture port_w ; 0xC0 lecture pread.
pread : rend le latch et retire la demande INT. NMI : impulsion à chaque passage à 1 de DRQ du uPD7759.
## Contrôle uPD7759 (upd7759_control_w) — ordre : md_w(bit 7 inversé) PUIS reset_w(bit 6)
Banque = 0x10000 + (bankoffs % (taille_region - 0x10000)).
5358 : bankoffs = pour b dans 2..=5 : si d bit b == 0 : (b-2)*0x10000 (le dernier gagne) ; puis += (d & 3) * 0x4000.
5521 : bankoffs = ((d & 8) >> 3) * 0x20000 + (d & 7) * 0x4000. Au reset : banque = 0x10000.
## Mixage : YM (g+d)/32768 * 0,43 ; uPD7759 : output() * 128 / 32768 * 0,48 ; écrêter à [-1, 1].
