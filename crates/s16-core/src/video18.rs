//! Rythme vidéo de la System 18 (T918) : lignes du VDP, verrouillage, rendu au VBLANK.
//! spec: docs/spec/06-system18.md §Trame

use s16_common::clock::{CLOCK_18, LATCH_LINE_16B, LINES_PER_FRAME};
use s16_common::video::{Framebuffer, HEIGHT, WIDTH};
use s16_common::Tick;
use s16_gfx::render::GfxRom;
use s16_gfx::render18::{render_frame_18, Layer18};
use s16_gfx::sprites16b::SPRITE_BANKS_ID;
use s16_gfx::tilemap16b::latch_16b;

use crate::board18::Hw18;

/// Positions horizontales d'une ligne, pour les lectures d'état du VDP.
const HPOS_PER_LINE: u64 = 480;

impl Hw18 {
    /// Commence les lignes atteintes à l'instant `now` : le VDP dessine chaque ligne visible
    /// avec les registres présents à son début.
    pub fn line_events(&mut self, now: Tick) {
        while self.next_line * CLOCK_18.line <= now {
            let line = (self.next_line % LINES_PER_FRAME) as u16;
            self.bus.vdp.start_line(line);
            let row = usize::from(line);
            if row < HEIGHT {
                let out = &mut self.vdp_lines[row * WIDTH..(row + 1) * WIDTH];
                if let Ok(out) = <&mut [u8; WIDTH]>::try_from(out) {
                    self.bus.vdp.render_line(line, out);
                }
            }
            self.next_line += 1;
        }
    }

    /// Position horizontale vue par le prochain accès du 68000.
    pub fn set_hpos(&mut self, now: Tick) {
        self.bus.vdp_hpos = (now % CLOCK_18.line * HPOS_PER_LINE / CLOCK_18.line) as u16;
    }

    /// Ligne 261 : verrouille les registres de défilement, une fois par trame.
    pub fn latch_event(&mut self, now: Tick, frame_start: Tick) {
        if !self.latch_done && now >= frame_start + CLOCK_18.line * LATCH_LINE_16B {
            self.latch = latch_16b(&self.bus.video.textram);
            self.latch_done = true;
        }
    }

    /// Image de la trame : vidéo 16B et couche du VDP.
    pub fn render(&self, tiles: &[u8], sprites: &[u16], fb: &mut Framebuffer) {
        let rom = GfxRom {
            tiles,
            sprites,
            sprite_banks: SPRITE_BANKS_ID,
            alt_tiles: false,
        };
        let extra = Layer18 {
            tile_bank: self.bus.tile_bank,
            vdp_lines: &self.vdp_lines,
            vdp_colors: self.bus.vdp.colors(),
            vdp_enable: self.bus.vdp_enabled(),
            vdp_mixing: self.bus.vdp_mixing,
        };
        render_frame_18(
            &self.bus.video,
            &self.bus.ctl,
            &self.latch,
            &rom,
            &extra,
            fb,
        );
    }
}
