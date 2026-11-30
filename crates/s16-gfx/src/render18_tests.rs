//! Valeurs de la carte T909.
use super::*;
use crate::sprites16b::SPRITE_BANKS_ID;

const BLUE: u32 = 0x12_3456;

fn banks() -> [u8; 8] {
    [4, 5, 6, 7, 8, 9, 10, 11]
}

#[test]
fn tile_words_use_eight_banks() {
    assert_eq!(bg18(0x1FFF, &[0, 1, 2, 3, 4, 5, 6, 7]).code, 0x1FFF);
    assert_eq!(bg18(0x0401, &banks()).code, 0x1401);
    let info = bg18(0x9041, &banks());
    assert_eq!((info.color, info.cat), (0x41, 1));
    let text = text18(0x8E05, &[2, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!((text.code, text.color, text.cat), (0x805, 7, 1));
}

struct Scene18 {
    mem: VideoMem,
    ctl: VideoCtl,
    lines: Vec<u8>,
    mixing: u8,
    enable: bool,
}

impl Scene18 {
    fn new() -> Self {
        let mut ctl = VideoCtl::new();
        ctl.display = true;
        Self {
            mem: VideoMem::new(),
            ctl,
            lines: vec![5; WIDTH * HEIGHT],
            mixing: 0,
            enable: true,
        }
    }

    fn draw(&self) -> Vec<u32> {
        let tiles = vec![0u8; 0x3_0000];
        let mut sprites = vec![0u16; 0x1_0000];
        sprites[1] = 0x555F;
        let rom = GfxRom {
            tiles: &tiles,
            sprites: &sprites,
            sprite_banks: SPRITE_BANKS_ID,
            alt_tiles: false,
        };
        let mut vdp_colors = [0u32; 64];
        vdp_colors[5] = BLUE;
        let extra = Layer18 {
            tile_bank: [0; 8],
            vdp_lines: &self.lines,
            vdp_colors,
            vdp_enable: self.enable,
            vdp_mixing: self.mixing,
        };
        let mut fb = Framebuffer::new();
        render_frame_18(
            &self.mem,
            &self.ctl,
            &Latch16B::new(),
            &rom,
            &extra,
            &mut fb,
        );
        fb.pixels.to_vec()
    }

    /// Sprite sur la ligne 0 à x = 0, priorité 3, couleur donnée.
    fn sprite(&mut self, colour: u16) {
        let word = 0x00C0 | colour;
        self.mem.spriteram[..5].copy_from_slice(&[0x0100, 184, 1, 0, word]);
        self.mem.spriteram[10] = 0x8000;
    }
}

#[test]
fn the_vdp_covers_the_screen_at_every_layer() {
    let mut scene = Scene18::new();
    scene.mem.paletteram[0] = 0x000F;
    for mixing in [0x00, 0x02, 0x04, 0x06] {
        scene.mixing = mixing;
        assert!(scene.draw().iter().all(|&p| p == BLUE), "{mixing}");
    }
    scene.enable = false;
    let colour = build_lut(&scene.mem.paletteram)[0];
    assert!(scene.draw().iter().all(|&p| p == colour));
}

#[test]
fn mixing_decides_whether_the_vdp_hides_sprites() {
    let mut scene = Scene18::new();
    scene.mem.paletteram[0x400 + 0x25] = 0x00F0;
    scene.sprite(2);
    let sprite = build_lut(&scene.mem.paletteram)[0x425];
    scene.mixing = 0x07;
    assert_eq!(scene.draw()[0], BLUE);
    scene.mixing = 0x06;
    assert_eq!(scene.draw()[0], sprite);
}

#[test]
fn a_shadow_sprite_leaves_a_vdp_pixel_unchanged() {
    let mut scene = Scene18::new();
    scene.sprite(0x3F);
    scene.mixing = 0x06;
    assert_eq!(scene.draw()[0], BLUE);
}

#[test]
fn the_vdp_is_not_flipped() {
    let mut scene = Scene18::new();
    scene.lines.fill(0);
    scene.lines[0] = 5;
    scene.ctl.flip = true;
    let pixels = scene.draw();
    assert_eq!(pixels[0], BLUE);
    assert_ne!(pixels[pixels.len() - 1], BLUE);
}
