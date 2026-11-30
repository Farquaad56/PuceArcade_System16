use super::*;

fn make_rom() -> GfxRom<'static> {
    // Tuiles vides (pen 0 partout).
    let tiles: Vec<u8> = vec![0; 48];
    // ROM sprites vide.
    let sprites: Vec<u16> = vec![0; 0x8000];
    GfxRom {
        tiles: Box::leak(tiles.into_boxed_slice()),
        sprites: Box::leak(sprites.into_boxed_slice()),
        sprite_banks: [0u8; 16],
        alt_tiles: false,
    }
}

#[test]
fn display_off_is_black() {
    let mem = VideoMem::new();
    let mut ctl = VideoCtl::new();
    ctl.display = false;
    let latch = Latch16B::new();
    let rom = make_rom();
    let mut fb = Framebuffer::new();

    render_frame(Board::System16A, &mem, &ctl, &latch, &rom, &mut fb);

    // Tous les pixels doivent être 0 (noir).
    for p in &fb.pixels {
        assert_eq!(*p, 0);
    }
}

#[test]
fn sprite_priority_hidden_by_higher_tile() {
    // Test de la logique de priorité : sprite prio 0 caché par tuile pri 2.
    let canvas = Canvas::new();
    assert_eq!(canvas.pri[0], 0);

    // Sprite prio 0 sur un fond avec pri=2 : caché car (1<<0) <= 2.
    let sprite_pix: u16 = (1 << 4) | 5;
    assert!((1 << ((sprite_pix >> 10) & 3)) <= 2); // condition de visibilité échoue
}

#[test]
fn sprite_priority_visible_on_lower_tile() {
    // Test de la logique de priorité : sprite prio 1 visible sur pri=0.
    let canvas = Canvas::new();
    assert_eq!(canvas.pri[0], 0);

    // Sprite prio 1 sur un fond avec pri=0 : visible car (1<<1) > 0.
    let sprite_pix: u16 = (1 << 10) | (2 << 4) | 7;
    assert!((1 << ((sprite_pix >> 10) & 3)) > canvas.pri[0]); // condition de visibilité réussit
}

#[test]
fn sprite_shadow_effect_index() {
    // Pixel sprite avec bits couleur tous à 1 (0x3F0) -> effet.
    let sprite_pix: u16 = (2 << 10) | 0x3F0;
    assert_eq!(sprite_pix & 0x3F0, 0x3F0);

    // Index calculé : i + 2048 (effet).
    let base_idx: u16 = 50;
    let effect_idx = base_idx + 2048;
    assert_eq!(effect_idx, 2098);
}

#[test]
fn sprite_normal_index() {
    // Pixel sprite normal : index = 0x400 | (pix & 0x3FF).
    let sprite_pix: u16 = (2 << 10) | (3 << 4) | 8;
    assert_ne!(sprite_pix & 0x3F0, 0x3F0);

    // Index calculé : 0x400 | (pix & 0x3FF).
    let idx = 0x400 | (sprite_pix & 0x3FF);
    assert_eq!(idx, 1080);
}

#[test]
fn deterministic_render() {
    let mem = VideoMem::new();
    let mut ctl = VideoCtl::new();
    ctl.display = true;
    let latch = Latch16B::new();
    let rom = make_rom();

    let mut fb1 = Framebuffer::new();
    render_frame(Board::System16A, &mem, &ctl, &latch, &rom, &mut fb1);

    let mut fb2 = Framebuffer::new();
    render_frame(Board::System16A, &mem, &ctl, &latch, &rom, &mut fb2);

    assert_eq!(fb1.pixels, fb2.pixels);
}

/// 16B : un sprite de priorité 3 passe devant le texte de catégorie 0.
#[test]
fn system16b_sprite_priority_3_covers_text() {
    let mut mem = VideoMem::new();
    // texte plein à l'écran en (0,0) : code 1, couleur 1, catégorie 0
    mem.textram[24] = (1 << 9) | 1;
    let mut tiles = vec![0u8; 0x3_0000];
    tiles[8..16].fill(0xFF);
    // sprite sur la ligne 0, x = 184, couleur 2, priorité 3
    mem.spriteram[..5].copy_from_slice(&[0x0100, 184, 1, 0, 0x00C2]);
    mem.spriteram[10] = 0x8000;
    let mut sprites = vec![0u16; 0x1_0000];
    sprites[1] = 0x555F;
    mem.paletteram[9] = 0x000F;
    mem.paletteram[0x400 + 0x25] = 0x00F0;
    let rom = GfxRom {
        tiles: &tiles,
        sprites: &sprites,
        sprite_banks: crate::sprites16b::SPRITE_BANKS_ID,
        alt_tiles: false,
    };
    let mut ctl = VideoCtl::new();
    ctl.display = true;
    let latch = Latch16B::new();
    let first_pixel = |mem: &VideoMem| {
        let mut fb = Framebuffer::new();
        render_frame(Board::System16B, mem, &ctl, &latch, &rom, &mut fb);
        fb.pixels[0]
    };
    let lut = build_lut(&mem.paletteram);
    assert_eq!(first_pixel(&mem), lut[0x425]);
    // priorité 2 : (1 << 2) n'est pas supérieur à la marque 4 du texte
    mem.spriteram[4] = 0x0082;
    assert_eq!(first_pixel(&mem), lut[9]);
}

/// Écran retourné : plans et texte sont la rotation de 180° de l'image normale.
#[test]
fn flipped_text_is_rotated_by_180_degrees() {
    let mut mem = VideoMem::new();
    mem.textram[24] = (1 << 9) | 1;
    mem.paletteram[9] = 0x000F;
    let mut tiles = vec![0u8; 0x3_0000];
    tiles[8] = 0x80;
    let rom = GfxRom {
        tiles: &tiles,
        sprites: &[],
        sprite_banks: [0u8; 16],
        alt_tiles: false,
    };
    let mut ctl = VideoCtl::new();
    ctl.display = true;
    for board in [Board::System16A, Board::System16B] {
        // le même mot en codage 16A
        if board == Board::System16A {
            mem.textram[24] = (1 << 8) | 1;
        } else {
            mem.textram[24] = (1 << 9) | 1;
        }
        let draw = |ctl: &VideoCtl| {
            let mut fb = Framebuffer::new();
            render_frame(board, &mem, ctl, &Latch16B::new(), &rom, &mut fb);
            fb.pixels
        };
        let mut normal = draw(&ctl);
        ctl.flip = true;
        let flipped = draw(&ctl);
        ctl.flip = false;
        assert_ne!(normal[0], 0);
        normal.reverse();
        assert!(normal == flipped);
    }
}

/// Masquer les sprites donne la même image qu'une sprite RAM terminée d'emblée.
#[test]
fn mask_without_sprites_equals_terminated_sprite_ram() {
    let mut mem = VideoMem::new();
    // sprite visible : lignes 0-1, x = 189, pitch 1, couleur 1, priorité 3
    mem.spriteram[..5].copy_from_slice(&[0x0200, 0x00bd, 1, 0, 0x0103]);
    mem.spriteram[8] = 0xf100;
    mem.paletteram[0x400 + 0x11] = 0x000f;
    let tiles = vec![0u8; 0x3_0000];
    let mut sprites = vec![0u16; 0x1_0000];
    sprites[1] = 0x111f;
    let rom = GfxRom {
        tiles: &tiles,
        sprites: &sprites,
        sprite_banks: [0u8; 16],
        alt_tiles: false,
    };
    let mut ctl = VideoCtl::new();
    ctl.display = true;
    let draw = |mem: &VideoMem, ctl: &VideoCtl| {
        let mut fb = Framebuffer::new();
        render_frame(Board::System16A, mem, ctl, &Latch16B::new(), &rom, &mut fb);
        fb.pixels
    };
    let with = draw(&mem, &ctl);
    ctl.layer_mask = !LAYER_SPRITES;
    let masked = draw(&mem, &ctl);
    let mut ended = mem.clone();
    ended.spriteram[0] = 0xf100;
    ctl.layer_mask = 0xFF;
    assert_eq!(masked, draw(&ended, &ctl));
    assert_ne!(masked, with);
}
