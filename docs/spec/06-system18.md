# Spec 06 - System 18 (Shadow Dancer)

Sources : `ref/mame-sega/segas18.cpp`, `segas18_v.cpp`, `315_5296.cpp`, `ref/mame-video/315_5313.cpp`,
`ref/mame-sound/rf5c68.cpp`, `ref/mame-ymfm/`. Périmètre : `shdancer`, `shdancer1`, `shdancerj`
(carte ROM de Shadow Dancer). Les autres jeux System 18 sont hors périmètre. Aucun chiffrement, aucun MCU.

## Puces et horloges

| puce | horloge | rôle |
|---|---|---|
| 68000 | 10 MHz | programme |
| Z80 | 8 MHz | son |
| 2 x YM3438 | 8 MHz | FM, 1 échantillon / 144 horloges (55 555,6 Hz) |
| RF5C68 | 10 MHz | PCM 8 voies, 1 échantillon / 384 horloges (26 041,7 Hz) |
| 315-5313 | - | VDP de la Mega Drive (mode 5 seulement) ; son PSG NON émulé (volume 0 dans MAME) |
| 315-5296 | - | entrées / sorties |
| 315-5195 | - | mapper mémoire (déjà fait : `s16-bus/src/mapper5195.rs`) |
| vidéo System 16B | - | tuiles, texte, sprites 16B (déjà faits dans `s16-gfx`) |

Image : 320 x 224, 262 lignes, **57,23 Hz**.
`CLOCK_18` : tick_hz = 29_988_520_000_000 ; m68k = 2_998_852 ; z80 = 3_748_565 ; ym = 3_748_565 ;
mcu_cycle = 0 ; upd = 0 ; line = 2_000_000_000 (trame = 524_000_000_000 ticks).
RF5C68 : même diviseur que m68k (10 MHz). `u64` déborde après 7 jours de temps émulé : accepté.
Sortie audio : `Board::audio_hz()` = 62_500 (16A/16B), 55_556 (18).

## Mapper : régions (`mapper.compute(indice, décalage, longueur, miroir)`)

| indice | (décalage, longueur, miroir) | contenu |
|---|---|---|
| 0 | (0, 0x80000, 0xF80000) | ROM programme, depuis l'octet 0 |
| 1 | (0, 0x10, 0xFFFFF0) | VDP |
| 2 | - | rien |
| 3 | (0, 0x4000, 0xFFC000) | RAM de travail |
| 4 | (0, 0x800, 0xFFF800) | RAM des sprites |
| 5 | (0, 0x10000, 0xFE0000) puis (0x10000, 0x1000, 0xFEF000) | RAM des tuiles puis RAM du texte |
| 6 | (0, 0x1000, 0xFFF000) | palette |
| 7 | (0, 0x4000, 0xFFC000) | E/S |

Même règle que `map16b.rs` : la région de plus petit indice qui correspond ET sert l'accès gagne ;
sinon registres du mapper (octet bas).

## E/S (région 7) ; `m` = (décalage_en_octets / 2) & 0x1FFF, sélecteur `m & 0x1800`

- `0x0000` et `0x0800` : 315-5296, registre `m & 0x3F`. Lecture : `0xFF00 | octet`. Écriture : octet bas
  (`lds`) seulement.
- `0x1000` : lecture `0xFF00 | (SERVICE si m & 1 == 0, sinon COINAGE)` ; écriture (`lds`) : registre de
  mélange du VDP (`vdp_mixing`).
- `0x1800` : lecture `0xFFFF`, écriture ignorée.

Ports du 315-5296 : A = P1, B = P2, C = P3 (0xFF), D (sortie) = bit 5 écran retourné, bits 0-1 compteurs
de pièces (ignorés), bit 6 gris (ignoré, `screen_update` de MAME ne s'en sert pas) ; E = SERVICE ;
F = COINAGE (`Dips::dsw1`) ; G = DSW (`Dips::dsw2`, défaut 0xFD) ; H (sortie) = banques de tuiles.
CNT1 (registre 0x0E bit 1) = affichage ; CNT2 (bit 2) = VDP actif. Au reset tout vaut 0.

Banques de tuiles (port H = `v`) : pour i de 0 à 3, `bank[i] = (v & 0x0F) * 4 + i` et
`bank[4 + i] = (v >> 4) * 4 + i`.

## Entrées

SERVICE : identique à `InputState::service`. Directions identiques (b4 bas, b5 haut, b6 droite, b7 gauche).
Boutons DIFFÉRENTS : System 18 b0 = bouton 1, b1 = bouton 2, b2 = bouton 3 ; `InputState` b0 = bouton 3,
b1 = bouton 1, b2 = bouton 2. Conversion dans le bus 18 :
`(p & 0xF8) | ((p >> 1) & 1) | (((p >> 2) & 1) << 1) | ((p & 1) << 2)`.

## Tuiles et texte (mots 16B, mais 8 banques de 0x400)

- plan : `c = d & 0x1FFF` ; code = `bank[c >> 10] * 0x400 + (c & 0x3FF)` ; couleur `(d >> 6) & 0x7F` ;
  catégorie `d >> 15`.
- texte : code = `bank[0] * 0x400 + (d & 0x1FF)` ; couleur `(d >> 9) & 7` ; catégorie `d >> 15`.
- registres de défilement, verrouillage ligne 261 : comme en 16B.
- sprites : ceux de la 16B, banques identité (`SPRITE_BANKS_ID`).

## Mélange avec le VDP (`segas18_v.cpp` `screen_update`)

`couche = (vdp_mixing >> 1) & 3` ; `pri_vdp = si vdp_mixing & 1 { 1 << couche } sinon { 0 }`.
Le VDP (si actif) est posé après : couche 0 = les 2 passes opaques du fond ; 1 = les 2 passes
transparentes du fond ; 2 = le premier plan ; 3 = le texte. Pour chaque pixel VDP non nul `c` :
index = `0x1000 + c`, `pri |= pri_vdp`. Les sprites 16B passent ensuite, avec la même règle qu'en 16B.
PORT-NOTE : un sprite d'ombre au-dessus d'un pixel VDP (index >= 0x1000) laisse le pixel inchangé
(MAME sort de sa palette ; Q-18SHADOW).

Couleur d'un mot CRAM `0000 BBB0 GGG0 RRR0` : composante = `LEVEL[2 * valeur_3_bits]` avec
`LEVEL = [0,29,52,70,87,101,116,130,144,158,172,187,206,228,255]`. Les teintes ombre / surbrillance du
VDP ne sont jamais utilisées par la System 18.

## VDP : interface décidée (crate `s16-vdp315`)

```rust
pub struct Dma68k { pub source: u32, pub length: u16, pub target: DmaTarget }  // length en octets
pub enum DmaTarget { Vram, Cram, Vsram }
impl Dma68k { pub fn words(&self) -> u16; pub fn address(&self, i: u16) -> u32; pub fn stall_ns(&self) -> u64; }
impl Vdp {
    pub fn new() -> Self;                 pub fn reset(&mut self);
    pub fn write_ctrl(&mut self, data: u16) -> Option<Dma68k>;
    pub fn write_data(&mut self, data: u16);   pub fn read_data(&mut self) -> u16;
    pub fn dma_apply(&mut self, dma: &Dma68k, words: &[u16]);
    pub fn start_line(&mut self, line: u16);
    pub fn read_status(&self, hpos: u16) -> u16;  pub fn read_hv(&self, hpos: u16) -> u16;  // hpos 0..480
    pub fn render_line(&mut self, line: u16, out: &mut [u8; 320]);  // 0 = transparent, sinon couleur 1..63
    pub fn colors(&self) -> [u32; 64];    // 0x00RRGGBB
}
```
Champs publics : `regs: Vec<u8>` (32), `vram: Vec<u16>` (0x8000), `cram: Vec<u16>` (64),
`vsram: Vec<u16>` (64), `sat: Vec<u16>` (0x200, copie de la table des sprites).
Écarts voulus avec MAME : toute lecture que MAME remplit avec `machine().rand()` rend 0xFFFF ; pas de
mode 4 (SMS), pas d'entrelacement, 224 lignes seulement ; DMA instantané.
Le VDP n'interrompt pas le 68000 (callbacks vides dans `segas18.cpp`).

## Son

Z80 : `0000-9FFF` ROM (octets 0 à 0x9FFF de la région soundcpu) ; `A000-BFFF` banque
`0x2000 * n` de la région (n = dernier octet écrit au port 0xA0 ; hors région : 0xFF) ; `C000-DFFF` RF5C68
(décalage = adresse - 0xC000 ; `< 0x1000` : registre `décalage & 0x0F`, 0 à 8, lecture 0xFF ; sinon RAM
d'ondes `banque | (décalage & 0x0FFF)`) ; `E000-FFFF` RAM 8 Ko.
Ports (8 bits) : `80-8F` YM3438 n° 1 (`p & 3`) ; `90-9F` YM3438 n° 2 ; `A0-BF` banque ; `C0-DF` latch du
315-5195 (lecture `pread`, écriture `pwrite`) ; le reste lit 0xFF.
NMI Z80 = demande son du mapper (retombe à la lecture du latch). INT Z80 = IRQ du YM3438 n° 1 seul.
La région soundcpu fait 0x200000 octets, remplie à 0xFF hors des deux ROM.
Mixage mono, un échantillon par échantillon YM :
`(0.40 * (g1 + d1 + g2 + d2) + 1.0 * (rf_g + rf_d)) / 32768`, borné à [-1, 1]. Le RF5C68 garde sa
dernière valeur entre deux de ses échantillons.

## Trame

Début de chaque ligne `y` : `vdp.start_line(y)` ; si `y < 224`, `vdp.render_line(y, ...)` dans un tampon
320 x 224. Ligne 224 : rendu de l'image puis IRQ4 (comme 16A/16B). Ligne 261 : verrouillage du
défilement 16B. DMA 68000 vers VRAM : le 68000 est arrêté `stall_ns` (le reste de la machine avance).
`hpos` = (temps dans la ligne) x 480 / line.
