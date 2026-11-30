use crate::ports::{Dma68k, DmaTarget};
use crate::Vdp;

/// Calculate DMA length from registers 13 and 14
fn dma_length(vdp: &Vdp) -> u16 {
    let len = ((vdp.regs[0x13] as u16) | ((vdp.regs[0x14] as u16) << 8)) << 1;
    if len == 0 {
        0xFFFF
    } else {
        len
    }
}

/// Calculate DMA source address from registers 15, 16, 17
fn dma_source(vdp: &Vdp) -> u32 {
    ((vdp.regs[0x15] as u32)
        | ((vdp.regs[0x16] as u32) << 8)
        | (((vdp.regs[0x17] as u32) & 0x7F) << 16))
        << 1
}

/// Check if DMA is enabled (reg 1 bit 4)
fn dma_enabled(vdp: &Vdp) -> bool {
    (vdp.regs[1] & 0x10) != 0
}

/// Get DMA type from reg 17 bits 6-7
fn dma_type(vdp: &Vdp) -> u8 {
    (vdp.regs[0x17] >> 6) & 0x3
}

/// Check if code is VRAM write
pub fn code_vram_write(code: u8) -> bool {
    (code & 0x0F) == 0x01
}

/// Check if code is CRAM write
pub fn code_cram_write(code: u8) -> bool {
    (code & 0x0F) == 0x03
}

/// Check if code is VSRAM write
pub fn code_vsram_write(code: u8) -> bool {
    (code & 0x0F) == 0x05
}

/// Check if code is VRAM copy
pub fn code_vram_copy(code: u8) -> bool {
    (code & 0x10) != 0
}

/// Handle DMA bits - called after command sequence completes
/// Returns Some(Dma68k) if a DMA transfer should be performed
pub fn handle_dma_bits(vdp: &mut Vdp, code: u8) -> Option<Dma68k> {
    let dtype = dma_type(vdp);

    // Type 0 or 1: 68k to VRAM/CRAM/VSRAM DMA
    if (dtype == 0 || dtype == 1) && dma_enabled(vdp) {
        let source = dma_source(vdp);
        let length = dma_length(vdp);

        if code_vram_write(code) {
            return Some(Dma68k {
                source,
                length,
                target: DmaTarget::Vram,
            });
        } else if code_cram_write(code) {
            return Some(Dma68k {
                source,
                length,
                target: DmaTarget::Cram,
            });
        } else if code_vsram_write(code) {
            return Some(Dma68k {
                source,
                length,
                target: DmaTarget::Vsram,
            });
        }
    }

    // Type 2: VRAM fill - arm for next write_data
    if dtype == 2
        && dma_enabled(vdp)
        && (code_vram_write(code) || code_cram_write(code) || code_vsram_write(code))
    {
        vdp.fill_pending = true;
        vdp.fill_length = (vdp.regs[0x13] as u16) | ((vdp.regs[0x14] as u16) << 8);
    }

    // Type 3: VRAM copy - immediate
    if dtype == 3 && dma_enabled(vdp) && (code_vram_copy(code) || code_vram_write(code)) {
        let source = ((vdp.regs[0x15] as u16) | ((vdp.regs[0x16] as u16) << 8)) as u32;
        let length = (vdp.regs[0x13] as u16) | ((vdp.regs[0x14] as u16) << 8);
        insta_vram_copy(vdp, source, length);
    }

    None
}

/// Execute VRAM fill on write_data
pub fn execute_fill(vdp: &mut Vdp, data: u16) {
    if !vdp.fill_pending {
        return;
    }

    vdp.address &= 0xFFFF;

    // Fill operation writes the high byte of data to both positions of each word
    let fill_byte = (data >> 8) & 0xFF;
    let fill_word = (fill_byte << 8) | fill_byte;

    // Fill fill_length - 1 words (MAME quirk: loop runs count <= length, but first write is separate)
    for i in 0..(vdp.fill_length as usize - 1) {
        let word_addr = ((vdp.address >> 1) + i as u16) as usize;
        if word_addr < vdp.vram.len() {
            vdp.vram[word_addr] = fill_word;
        }
    }

    // Advance address past filled words
    vdp.address = (vdp.address as u32 + 2 * (vdp.fill_length - 1) as u32) as u16;

    // Clear length registers after fill (like MAME)
    vdp.regs[0x13] = 0;
    vdp.regs[0x14] = 0;

    vdp.fill_pending = false;
}

/// Immediate VRAM copy (word-by-word for System 18)
fn insta_vram_copy(vdp: &mut Vdp, source: u32, length: u16) {
    let word_count = (length >> 1) as usize;
    // Source is a byte offset; convert to word index
    let src_word_idx = (source >> 1) as usize;

    for i in 0..word_count {
        if src_word_idx + i >= vdp.vram.len() {
            break;
        }
        let src_word = vdp.vram[src_word_idx + i];

        // Write to destination
        let dst_word_addr = ((vdp.address >> 1) as usize + i).wrapping_add(0);
        if dst_word_addr < vdp.vram.len() {
            vdp.vram[dst_word_addr] = src_word;
        }
    }

    // Advance address past copied words
    vdp.address = (vdp.address as u32 + length as u32) as u16;
}

/// Apply DMA transfer to VDP memory
pub fn dma_apply(vdp: &mut Vdp, dma: &Dma68k, words: &[u16]) {
    match dma.target {
        DmaTarget::Vram => insta_68k_to_vram_dma(vdp, dma.source, dma.length, words),
        DmaTarget::Cram => insta_68k_to_cram_dma(vdp, dma.source, dma.length, words),
        DmaTarget::Vsram => insta_68k_to_vsram_dma(vdp, dma.source, dma.length, words),
    }
}

/// 68k to VRAM DMA transfer
fn insta_68k_to_vram_dma(vdp: &mut Vdp, source: u32, length: u16, words: &[u16]) {
    let word_count = (length >> 1) as usize;

    for i in 0..word_count {
        if i < words.len() {
            vdp_vram_write_word(vdp, words[i]);
        }
    }

    // Update registers after DMA (like MAME)
    let final_source = source + (length as u32);
    let wrapped_source = if final_source > 0xFFFFFF {
        0xE00000
    } else {
        final_source
    };

    vdp.regs[0x13] = 0;
    vdp.regs[0x14] = 0;
    vdp.regs[0x15] = ((wrapped_source >> 1) & 0xFF) as u8;
    vdp.regs[0x16] = ((wrapped_source >> 9) & 0xFF) as u8;
    let type_bits = (vdp.regs[0x17] & 0xC0) as u32;
    vdp.regs[0x17] = (((wrapped_source >> 17) & 0x7F) | type_bits) as u8;
}

/// 68k to CRAM DMA transfer
fn insta_68k_to_cram_dma(vdp: &mut Vdp, source: u32, length: u16, words: &[u16]) {
    let word_count = (length >> 1) as usize;

    for i in 0..word_count {
        if vdp.address >= 0x80 {
            break; // abandon
        }
        if i < words.len() {
            write_cram_value(vdp, words[i]);
        }
        vdp_address_inc(vdp);
    }

    // Update registers after DMA
    let final_source = source + (length as u32);
    let wrapped_source = if final_source > 0xFFFFFF {
        0xFE0000
    } else {
        final_source
    };

    vdp.regs[0x13] = 0;
    vdp.regs[0x14] = 0;
    vdp.regs[0x15] = ((wrapped_source >> 1) & 0xFF) as u8;
    vdp.regs[0x16] = ((wrapped_source >> 9) & 0xFF) as u8;
    let type_bits = (vdp.regs[0x17] & 0xC0) as u32;
    vdp.regs[0x17] = (((wrapped_source >> 17) & 0x7F) | type_bits) as u8;
}

/// 68k to VSRAM DMA transfer
fn insta_68k_to_vsram_dma(vdp: &mut Vdp, source: u32, length: u16, words: &[u16]) {
    let word_count = (length >> 1) as usize;

    for i in 0..word_count {
        if vdp.address >= 0x80 {
            break; // abandon without touching registers
        }
        if i < words.len() {
            write_vsram_value(vdp, words[i]);
        }
        vdp_address_inc(vdp);
    }

    // Only update registers if we didn't abandon early
    if vdp.address < 0x80 {
        let final_source = source + (length as u32);
        let wrapped_source = if final_source > 0xFFFFFF {
            0xFE0000
        } else {
            final_source
        };

        vdp.regs[0x13] = 0;
        vdp.regs[0x14] = 0;
        vdp.regs[0x15] = ((wrapped_source >> 1) & 0xFF) as u8;
        vdp.regs[0x16] = ((wrapped_source >> 9) & 0xFF) as u8;
        let type_bits = (vdp.regs[0x17] & 0xC0) as u32;
        vdp.regs[0x17] = (((wrapped_source >> 17) & 0x7F) | type_bits) as u8;
    }
}

/// VRAM write word with byte-swap at odd addresses and SAT copy
fn vdp_vram_write_word(vdp: &mut Vdp, data: u16) {
    // Determine sprite table range from registers
    let rs1 = (vdp.regs[12] >> 1) & 1;
    let sprite_base = if rs1 != 0 {
        ((vdp.regs[5] as u16) & 0x7E) << 9
    } else {
        ((vdp.regs[5] as u16) & 0x7F) << 9
    };
    let sprite_size = if rs1 != 0 { 0x400 } else { 0x200 };

    // Byte-swap at odd addresses (like MAME's swapendian_int16)
    let write_data = if vdp.address & 1 != 0 {
        data.rotate_left(8)
    } else {
        data
    };

    // Write to VRAM
    let word_addr = ((vdp.address >> 1) & 0x7FFF) as usize;
    if word_addr < vdp.vram.len() {
        vdp.vram[word_addr] = write_data;
    }

    // Copy to SAT if in sprite table range
    if vdp.address >= sprite_base && vdp.address < (sprite_base + sprite_size) {
        let sat_offset = ((vdp.address - sprite_base) & (sprite_size - 1)) >> 1;
        if (sat_offset as usize) < vdp.sat.len() {
            vdp.sat[sat_offset as usize] = write_data;
        }
    }

    vdp_address_inc(vdp);
}

/// Write CRAM value
fn write_cram_value(vdp: &mut Vdp, data: u16) {
    let offset = ((vdp.address >> 1) & 0x3F) as usize;
    if offset < vdp.cram.len() {
        vdp.cram[offset] = data;
    }
}

/// Write VSRAM value
fn write_vsram_value(vdp: &mut Vdp, data: u16) {
    let offset = ((vdp.address >> 1) & 0x3F) as usize;
    if offset < vdp.vsram.len() {
        vdp.vsram[offset] = data;
    }
}

/// Increment VDP address with auto-increment from register 15
fn vdp_address_inc(vdp: &mut Vdp) {
    let inc = if (vdp.regs[15] & 0x02) != 0 { 4 } else { 2 };
    vdp.address = vdp.address.wrapping_add(inc as u16);
}
