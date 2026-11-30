//! Débogage vidéo et son (T605) : registres, liste des sprites, palette, planche de tuiles.
//! spec: docs/spec/02-video.md

use puce_jamma::debug::DebugImage;
use s16_common::Board;
use s16_core::machine::{Hw, Machine};
use s16_gfx::palette::colors;
use s16_gfx::tilemap16a::{page_select_16a, xscroll_effective_16a, yscroll_effective_16a};
use s16_gfx::tiles::tile_pixel;

/// Dans l'ordre des bits de `VideoCtl::layer_mask`.
pub const LAYER_NAMES: [&str; 4] = ["Fond", "Premier plan", "Texte", "Sprites"];

/// Planche de tuiles : 32 x 32 tuiles de 8 x 8 pixels.
const SHEET_TILES: u32 = 32;

type Group = (String, Vec<(String, String)>);

fn group(name: &str, lines: Vec<(String, String)>) -> Group {
    (name.into(), lines)
}

fn line(name: impl Into<String>, value: impl Into<String>) -> (String, String) {
    (name.into(), value.into())
}

fn video(m: &Machine) -> Vec<(String, String)> {
    let c = m.hw.ctl();
    let on = |b: bool| if b { "oui" } else { "non" };
    vec![
        line("affichage", on(c.display)),
        line("écran retourné", on(c.flip)),
        line("défilement par ligne", on(c.rowscroll)),
        line("défilement par colonne", on(c.colscroll)),
        line(
            "banques de tuiles",
            format!("{} {}", c.tile_bank[0], c.tile_bank[1]),
        ),
    ]
}

/// 16A : pages et défilements effectifs des deux plans (globaux, hors ligne/colonne) ;
/// 16B : registres verrouillés des quatre jeux (2 et 3 : alternatifs).
fn planes(m: &Machine) -> Vec<(String, String)> {
    let text = &m.hw.video().textram;
    let names = ["premier plan", "fond", "premier plan alt.", "fond alt."];
    let values = |pages: u16, x: u16, y: u16| format!("pages {pages:04X}  x {x:03X}  y {y:03X}");
    if m.board() == Board::System16B || m.board() == Board::System18 {
        let l = m.hw.latch();
        return (0..4)
            .map(|i| line(names[i], values(l.page[i], l.xscroll[i], l.yscroll[i])))
            .collect();
    }
    (0..2)
        .map(|which| {
            let (x, y) = (
                xscroll_effective_16a(text, which),
                yscroll_effective_16a(text, which),
            );
            let pages = page_select_16a(text, which, m.hw.ctl().flip);
            line(names[which], values(pages, x, y))
        })
        .collect()
}

/// Sprites jusqu'au marqueur de fin : lignes, x, mots 2 à 4 (pas, adresse, attributs).
/// Fin de liste : bas > 0xF0 en 16A, bit 15 du mot 2 en 16B.
fn sprites(m: &Machine) -> Vec<(String, String)> {
    let b = m.board() == Board::System16B || m.board() == Board::System18;
    m.hw.video()
        .spriteram
        .as_chunks::<8>()
        .0
        .iter()
        .take_while(|s| {
            if b {
                s[2] & 0x8000 == 0
            } else {
                (s[0] >> 8) <= 0xF0
            }
        })
        .enumerate()
        .map(|(i, s)| {
            let (top, bottom, x) = (s[0] & 0xFF, s[0] >> 8, s[1] & 0x1FF);
            line(
                format!("{i:03}"),
                format!(
                    "y {top:02X}-{bottom:02X} x {x:03X} pas {:04X} adr {:04X} attr {:04X}",
                    s[2], s[3], s[4]
                ),
            )
        })
        .collect()
}

fn sound(m: &Machine) -> Vec<(String, String)> {
    let yes = |b: bool| if b { "oui" } else { "non" };
    match &m.hw {
        Hw::A(h) => {
            let s = &h.sound.io;
            vec![
                line("carte son", "Z80 + YM2151 + uPD7751 (62 500 Hz mono)"),
                line("latch", format!("{:02X}", s.latch)),
                line("NMI demandée", yes(s.nmi)),
                line("sortie CT du YM2151", format!("{}", s.ym.ct())),
            ]
        }
        Hw::B(h) => {
            let s = &h.sound.io;
            vec![
                line("carte son", "Z80 + YM2151 + uPD7759 (62 500 Hz mono)"),
                line("latch", format!("{:02X}", s.latch)),
                line("INT demandée", yes(s.irq)),
                line("banque du Z80", format!("{:05X}", s.bank)),
                line("uPD7759 au repos", yes(s.upd.busy_r() != 0)),
            ]
        }
        Hw::S(h) => {
            let s = &h.sound.io;
            vec![
                line("carte son", "Z80 + 2 YM3438 + RF5C68 (55 556 Hz mono)"),
                line("latch", format!("{:02X}", s.latch)),
                line("NMI demandée", yes(s.irq)),
                line("banque du Z80", format!("{:02X}", s.bank)),
            ]
        }
    }
}

pub fn registers(m: &Machine) -> Vec<Group> {
    vec![
        group("Vidéo", video(m)),
        group("Plans", planes(m)),
        group("Sprites", sprites(m)),
        group("Son", sound(m)),
    ]
}

/// Les 2048 couleurs normales, 64 par ligne.
fn palette(m: &Machine) -> DebugImage {
    DebugImage {
        name: "Palette".into(),
        width: 64,
        height: 32,
        pixels: m
            .hw
            .video()
            .paletteram
            .iter()
            .map(|&w| colors(w).0)
            .collect(),
    }
}

/// 1024 tuiles à partir de `first`, pens bruts (0 à 7) en niveaux de gris.
fn tile_sheet(tiles: &[u8], name: &str, first: u32) -> DebugImage {
    let side = SHEET_TILES * 8;
    let mut pixels = vec![0u32; (side * side) as usize];
    // chaque tiers de la ROM est un plan : moins de 8 octets par plan, aucune tuile
    if tiles.len() >= 24 {
        for n in 0..SHEET_TILES * SHEET_TILES {
            let (cx, cy) = ((n % SHEET_TILES) * 8, (n / SHEET_TILES) * 8);
            for y in 0..8 {
                for x in 0..8 {
                    let pen = u32::from(tile_pixel(tiles, first + n, x, y));
                    pixels[((cy + y) * side + cx + x) as usize] = pen * 0x24_2424;
                }
            }
        }
    }
    DebugImage {
        name: name.into(),
        width: side,
        height: side,
        pixels,
    }
}

pub fn images(m: &Machine) -> Vec<DebugImage> {
    vec![
        palette(m),
        tile_sheet(&m.tiles, "Tuiles 0000-03FF", 0),
        tile_sheet(&m.tiles, "Tuiles 0400-07FF", 0x400),
        tile_sheet(&m.tiles, "Tuiles 1000-13FF", 0x1000),
    ]
}

#[cfg(test)]
mod tests {
    use crate::board::tests::synthetic_board;
    use puce_jamma::debug::BoardDebug;

    #[test]
    fn register_groups_and_sprite_list() {
        let mut b = synthetic_board();
        b.machine.hw.video_mut().spriteram[..5].copy_from_slice(&[0x2010, 0x00BD, 1, 2, 3]);
        b.machine.hw.video_mut().spriteram[8] = 0xF100;
        let r = b.registers();
        let names: Vec<&str> = r.iter().map(|g| g.0.as_str()).collect();
        assert_eq!(names, ["Vidéo", "Plans", "Sprites", "Son"]);
        assert_eq!(r[1].1.len(), 2);
        assert_eq!(r[2].1.len(), 1);
        assert_eq!(r[2].1[0].1, "y 10-20 x 0BD pas 0001 adr 0002 attr 0003");
    }

    #[test]
    fn palette_and_tile_images() {
        let mut b = synthetic_board();
        b.machine.hw.video_mut().paletteram[0x41] = 0x7FFF;
        let i = b.images();
        assert_eq!((i[0].width, i[0].height, i[0].pixels.len()), (64, 32, 2048));
        assert_eq!(i[0].pixels[0x41], 0x00FF_FFFF);
        assert!(i[1..]
            .iter()
            .all(|t| (t.width, t.height) == (256, 256) && t.pixels.len() == 65_536));
        // ROM de tuiles du jeu synthétique : tous les bits à 1, donc pen 7
        assert_eq!(i[1].pixels[0], 7 * 0x24_2424);
    }

    #[test]
    fn layer_mask_survives_reset_and_savestate() {
        use puce_jamma::board::JammaBoard;
        let mut b = synthetic_board();
        assert_eq!(b.layer_names().len(), 4);
        let state = b.save_state();
        b.set_layer_mask(0xFFFF_FFF7);
        b.load_state(&state).unwrap();
        b.reset();
        assert_eq!(b.machine.hw.ctl().layer_mask, 0xF7);
    }
}
