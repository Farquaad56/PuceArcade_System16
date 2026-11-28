# 02 — Vidéo (segaic16.cpp, sega16sp.cpp, segas16a.cpp l.380-450, segas16b_v.cpp)
## Palette
2048 mots. Format : `sBGR BBBB GGGG RRRR` (bits 12/13/14 = bit 0 de R/G/B).
r = ((w>>12)&1) | ((w<<1)&0x1E) ; g = ((w>>13)&1) | ((w>>3)&0x1E) ; b = ((w>>14)&1) | ((w>>7)&0x1E).
Deux couleurs par entrée : normale, et « effet » (ombre si bit 15 = 0, surbrillance si bit 15 = 1).
Niveaux 0..31 (calculés depuis les résistances de MAME, NE PAS recalculer, recopier) :
```
NORMAL  = [0,8,16,25,33,41,49,58,66,74,82,91,99,107,115,123,132,140,148,156,164,173,181,189,197,206,214,222,230,239,247,255]
SHADOW  = [0,7,13,20,26,32,39,45,52,58,64,71,77,84,90,97,103,110,116,123,129,136,142,149,155,161,168,174,181,187,193,200]
HILIGHT = [55,62,68,74,81,87,94,100,106,113,119,126,132,139,145,152,158,165,171,178,184,191,197,203,210,216,223,229,235,242,248,255]
```
Le tampon intermédiaire est en indices u16 : 0..2047 normal, 2048..4095 effet.
## Tuiles 8x8, 3 plans (gfx_8x8x3_planar)
`tiles` = 3 tiers égaux. `row = code*8 + y`, `s = 7 - x`, pen = bit s du tiers 0 (poids 1) | tiers 1 (poids 2) | tiers 2 (poids 4).
code modulo (taille_tiers / 8). Pen 0 transparent. Indice couleur = couleur*8 + pen.
## Mots de tuile
| | tuile | couleur | priorité |
|---|---|---|---|
| 16A fond | `((d>>1)&0x1000) \| (d&0xFFF)` | `(d>>5)&0x7F` | `(d>>12)&1` |
| 16A texte | `d&0xFF` | `(d>>8)&7` | `(d>>11)&1` |
| 16B fond | `c=d&0x1FFF ; bank[c/0x1000]*0x1000 + c%0x1000` | `(d>>6)&0x7F` | `d>>15` |
| 16B texte | `bank[0]*0x1000 + (d&0x1FF)` | `(d>>9)&7` | `d>>15` |
## Couche texte
Grille 64 x 28 en textram mots 0..0x6FF. Pixel écran (x, y) = pixel de grille (x + 192, y).
## Pages et plan virtuel
Une page = 64 x 32 tuiles = 0x800 mots de tileram ; page p commence au mot p*0x800. 8 pages en 16A, 16 en 16B.
Plan virtuel 1024 x 512 = 2 x 2 pages. Pour le pixel écran (x, y) avec défilements effectifs (ex, ey) :
vx = (x + ex) & 0x3FF ; vy = (y + ey) & 0x1FF ; quadrant q = (vy>=256)*2 + (vx>=512) ; page = (pages >> (4*q)) & 0xF ;
tuile = tileram[page*0x800 + ((vy&255)/8)*64 + (vx&511)/8].
## 16A : registres (indices en MOTS = adresse octet / 2 ; which = 0 premier plan, 1 fond)
xscroll = text[0xFF8/2 + which] & 0x1FF ; yscroll = text[0xF24/2 + which] & 0xFF ; pages = text[0xE9E/2 - which]
puis `pages = ((pages>>4)&0x0707) | ((pages<<4)&0x7070)`.
Effectif : ex = (0xC8 - xs) & 0x3FF ; ey = ys & 0x1FF.
rowscroll actif : par bande de 8 lignes, xs = text[0xF80/2 + (y/8)*2 + which] & 0x1FF.
colscroll actif : par colonne de 16 pixels, ys = text[0xF30/2 + (x/16)*2 + which] & 0xFF.
## 16B : registres verrouillés à la ligne 261 (i = 0..3 : 0 premier plan, 1 fond, 2-3 alternatifs)
page[i] = text[0xE80/2 + i] ; yscroll[i] = text[0xE90/2 + i] ; xscroll[i] = text[0xE98/2 + i] (PAS de permutation des pages).
Effectif : ex = (0xC0 - xs) & 0x3FF ; ey = ys & 0x1FF.
Par bande de 8 lignes (r = y/8) : rowscroll = text[0xF80/2 + 0x20*which + r] ; xs = si xscroll[which]&0x8000 alors rowscroll sinon xscroll[which].
Si rowscroll & 0x8000 : xs, ys, pages viennent de l'indice which+2.
Si yscroll[which] & 0x8000 (colonnes) : colonnes x = -8, 8, 24, ... ; ys = text[0xF16/2 + 0x20*which + (x+8)/16] (l'alternatif ci-dessus reste prioritaire).
## Priorités et mélange (screen_update)
Tampon `pri[x]` à 0. Dans l'ordre :
1. fond catégorie 0 OPAQUE, puis fond catégorie 1 OPAQUE (pen 0 dessiné, pri inchangé) ;
2. fond cat 0 transparent, pri |= 1 ; fond cat 1, pri |= 2 ;
3. premier plan cat 0, pri |= 2 ; cat 1, pri |= 4 ;
4. texte cat 0, pri |= 4 ; cat 1, pri |= 8.
5. Sprites, depuis un tampon sprite (0xFFFF = vide) : prio = (pix>>10)&3 ; visible si `(1<<prio) > pri[x]` ;
   si `(pix & 0x3F0) == 0x3F0` : `dest += 2048` (effet) ; sinon `dest = 0x400 | (pix & 0x3FF)`.
Affichage coupé : image entièrement noire.
## Sprites (spritebase = région sprites lue en mots 16 bits gros-boutistes ; 8 mots par sprite, 128 sprites)
Les commentaires d'en-tête de `draw` (sega16sp.cpp) décrivent les bits. Origine : écran_x = xpos - OX ; écran_y = y - OY.
16A : OX = 189, OY = -1. 16B : OX = 184, OY = 0. Boucle de ligne : `x` part de xpos, s'arrête quand `((xpos - x) & 0x1FF) == 1`
ou après un groupe de 4 pixels dont le DERNIER pixel lu vaut 15. Pixels 0 et 15 transparents.
16A : taille de banque 0x8000 mots, banque identité ; si bit 15 de l'adresse : lecture à l'envers.
16B : banque 0x10000 mots ; carte 5358 : table [0,255,255,255,255,255,255,3,255,255,255,2,255,1,0,255] ; 5521 : identité ; 255 = sprite ignoré.
## Décision (ADR-002)
Rendu de l'image complète à la ligne 224. Les écritures en cours de trame (`update_partial` de MAME) ne sont pas reproduites
tant qu'aucun écart golden ne le prouve (Q-RASTER).
