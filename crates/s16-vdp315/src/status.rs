use crate::Vdp;

/// NTSC 224-line vertical counter table logic:
/// Lines 0..=234 map to themselves, lines 235+ wrap with offset.
fn vc_ntsc_224(line: u16) -> u8 {
    if line <= 234 {
        line as u8
    } else {
        // Lines 235..=261 map to 0xE5 + (line - 235)
        let offset = line - 235;
        (0xE5 + offset) as u8
    }
}

impl Vdp {
    /// Start a new scanline. Handles vblank entry/exit and IRQ6 pending flag.
    pub fn start_line(&mut self, y: u16) {
        self.line = y;

        if y == 0 {
            // Frame start: exit vblank, reset collision, toggle odd frame
            self.vblank = false;
            self.sprite_collision = false;
            self.odd_frame ^= true;
        }

        if y == 224 {
            // Enter vblank at line 224 (System 18 specific)
            self.vblank = true;
            self.irq6_pending = true; // Never cleared on System 18
        }
    }

    /// Read status register. hpos is horizontal position (0..=480).
    pub fn read_status(&self, hpos: u16) -> u16 {
        let mut status: u16 = 0;

        // Always-1 bits: 13, 12, 10, 9 (FIFO empty always true)
        status |= 1 << 13;
        status |= 1 << 12;
        status |= 1 << 10;
        status |= 1 << 9; // FIFO empty

        // Bit 7: IRQ6 pending
        if self.irq6_pending {
            status |= 1 << 7;
        }

        // Bit 5: Sprite collision
        if self.sprite_collision {
            status |= 1 << 5;
        }

        // Bit 4: Odd frame (only relevant in interleave mode; reg[12] bit 0)
        if (self.regs[12] & 1) != 0 && !self.odd_frame {
            status |= 1 << 4;
        }

        // Bit 3: Vblank (forced if display disabled; REG01 bit 6 = display enable)
        let vblank = self.vblank || ((self.regs[1] & 0x40) >> 6) == 0;
        if vblank {
            status |= 1 << 3;
        }

        // Bit 2: Hblank flag (400 < hpos <= 460)
        if hpos > 400 && hpos <= 460 {
            status |= 1 << 2;
        }

        status
    }

    /// Read H/V counters. Returns ((vcount & 0xFF) << 8) | (hpos & 0xFF).
    pub fn read_hv(&self, hpos: u16) -> u16 {
        let mut vpos = self.line as i32;

        // If past end of visible area, increment vertical counter
        if hpos > 460 {
            vpos += 1;
        }

        // Clamp to valid range for table lookup
        if vpos < 0 {
            vpos = 261;
        }

        let vcount = vc_ntsc_224(vpos as u16);

        // Horizontal counter adjustment (same as MAME)
        let mut hcount = hpos as i32;
        if hcount > 0xF7 {
            hcount -= 0x49;
        }

        ((vcount as u16) << 8) | ((hcount & 0xFF) as u16)
    }
}
