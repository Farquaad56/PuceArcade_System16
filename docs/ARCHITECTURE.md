# Architecture
## Workspace (les Cargo.toml sont déjà écrits : ne pas les modifier, sauf carte T600)
| crate | rôle | dépend de |
|---|---|---|
| s16-common (GELÉ, écrit) | horloges, framebuffer 320x224, entrées, CRC | — |
| s16-cart | romsets (types et table écrits), sources zip/dossier, régions, s16.toml, DIP | common |
| s16-gfx | palette, tuiles, texte, plans 16A/16B, sprites 16A/16B, mélange | common |
| s16-ym2151 | YM2151 : copie du crate validé cps-ym2151 de PuceArcade CPS1 | common |
| s16-mcs48 | cœur MCS-48 (uPD7751) et i8243 | — |
| s16-upd7759 | uPD7759 en mode esclave | — |
| s16-bus | i8255, 315-5195, bus 68000 16A/16B, cartes son Z80 | common, cart, gfx, puces, puce-z80 |
| s16-core | Machine, ordonnanceur, interruptions, audio, savestates, débogage | tout, puce-m68k |
| s16-testkit | comparaison aux captures MAME | common |
| s16-gui | frontal JAMMA (puce-jamma, puce-jamma-gui) | core |
## Interfaces gelées entre crates (signatures à respecter exactement)
```rust
// s16-gfx
pub struct VideoMem { pub tileram: Vec<u16> /*0x8000*/, pub textram: Vec<u16> /*0x800*/, pub spriteram: Vec<u16> /*0x400*/, pub paletteram: Vec<u16> /*0x800*/ }
pub struct VideoCtl { pub display: bool, pub flip: bool, pub rowscroll: bool, pub colscroll: bool, pub tile_bank: [u8; 2] }
pub struct Latch16B { pub page: [u16; 4], pub yscroll: [u16; 4], pub xscroll: [u16; 4] }
pub struct GfxRom<'a> { pub tiles: &'a [u8], pub sprites: &'a [u16], pub sprite_banks: [u8; 16] }
pub fn render_frame(board: Board, mem: &VideoMem, ctl: &VideoCtl, latch: &Latch16B, rom: &GfxRom, fb: &mut Framebuffer);
// s16-bus
pub trait MainBus { fn read16(&mut self, addr: u32) -> u16; fn write16(&mut self, addr: u32, uds: bool, lds: bool, data: u16) -> BusEffect; }
pub enum BusEffect { None, PpiWrite { reg: u8, data: u8 } /*16A*/, SoundCmd(u8) /*16B*/, CpuReset(bool), IrqRequest(u8) }
pub trait SoundIo { fn mem_read(&mut self, a: u16) -> u8; fn mem_write(&mut self, a: u16, v: u8); fn io_read(&mut self, p: u16) -> u8; fn io_write(&mut self, p: u16, v: u8); fn nmi_line(&mut self) -> bool; fn int_line(&mut self) -> bool; }
```
`SoundBoard<I: SoundIo>` (carte T205) est le serveur de broches Z80 repris de cps-bus/src/sound.rs, générique sur `SoundIo`.
## Ordonnanceur (DÉCISION)
Le 68000 est maître : `puce_m68k::cpu::Cpu::step_clock` avance d'une horloge ; `Bus::on_tick` fait `now += clock.m68k` puis :
(1) rattrapage de la carte son T-state par T-state (`while sound.time + clock.z80 <= now`), qui fait avancer YM2151 et puce de samples à leurs instants ;
(2) événements vidéo (latch 16B ligne 261 ; ligne 224 : rendu puis IRQ4) ; (3) fin de trame si `now >= frame_start + clock.frame()`,
`frame_start` toujours multiple de `clock.frame()` (piège CPS1 : sinon la trame dérive). Les écritures du 68000 vers le son sont donc faites à l'heure.
## Règles
Déterminisme, `#![forbid(unsafe_code)]`, pas d'`unwrap` hors tests, fichiers ≤ 400 lignes (hors générés et portés).
Structures d'état : `#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]` ; tableaux > 32 éléments : `Vec`.
Dépendances autorisées : celles déjà dans les Cargo.toml.
