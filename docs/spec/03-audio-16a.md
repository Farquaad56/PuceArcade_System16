# 03 — Son System 16A (segas16a.cpp l.606-723, 1271-1300, 2310-2318)
## Z80 (4 MHz)
Mémoire : 0000-7FFF ROM ; E800 lecture = latch son ; F800-FFFF RAM 2 Kio ; ailleurs lecture 0xFF.
Ports (8 bits bas) : `p & 0xC0` == 0x00 -> YM2151, `p & 1` ; 0x80 écriture -> commande 7751 ; 0xC0 lecture -> latch son.
Toute lecture du latch (E800 ou port C0) appelle `ppi.pc6_w(0)`. NMI = `ppi.port_c_out() & 0x80 == 0`.
INT n'est pas utilisée.
## YM2151 -> 7751
Registre 0x1B, bits 6-7 -> `ct = data >> 6`. ct b0 : ligne RESET du 7751 (1 = relâchée, 0 = en reset).
ct b1 : ligne INT du 7751 (1 = inactive, 0 = demandée).
## Commande 7751 (écriture Z80 port 0x80, upd7751_command_w)
rom_addr &= 0x3FFF ; rom_addr |= (d&1) << 14 ; si d&0x02 == 0 : banque 0x00000 ; d&0x04 == 0 : 0x08000 ; d&0x08 : 0x10000 ; d&0x10 : 0x18000
(ajoutées par OU, seulement si la ROM de données contient la banque) ; commande = d >> 5.
## Câblage 7751
BUS (lecture) = upd7751data[rom_addr] (0xFF hors limites). T1 = 0. P1 (écriture) = DAC 8 bits.
P2 lecture : `0x80 | ((commande & 7) << 4) | (i8243.p2_r() & 0x0F)`. P2 écriture : i8243.p2_w(v & 0x0F).
PROG -> i8243.prog_w. Sorties P4..P7 du 8243 : adresse bits 0-3, 4-7, 8-11, 12-13 (masque 0x3FFF).
## Mixage (mono)
YM : (gauche + droite) / 32768 * 0,43. DAC : (v - 128) / 128 * 0,4 (Q-DAC). Écrêter à [-1, 1]. Un échantillon de sortie par échantillon YM ;
le DAC est lu à cet instant (blocage d'ordre zéro). DIP son en démo : actif par défaut.
