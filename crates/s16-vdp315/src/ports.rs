use crate::Vdp;

/// DMA request structure (for T903)
#[derive(Debug, Clone)]
pub struct Dma68k {
    pub source: u32,
    pub length: u16,
    pub target: DmaTarget,
}

#[derive(Debug, Clone)]
pub enum DmaTarget {
    Vram,
    Cram,
    Vsram,
}

/// Write to control port
/// Returns None in this card (DMA handling is T903)
pub fn ctrl_port_w(vdp: &mut Vdp, data: u16) -> Option<Dma68k> {
    vdp.fill_pending = false;

    if vdp.command_pending {
        // Second part of 32-bit command
        vdp.command_pending = false;
        vdp.command[1] = data;

        update_code_and_address(vdp);

        // DMA handling would go here (T903)
        return None;
    } else {
        if (data & 0xC000) == 0x8000 {
            // Register setting command: 0x8RRR VVVV
            let regnum = ((data >> 8) & 0x1F) as usize;
            let value = (data & 0xFF) as u8;

            vdp_set_register(vdp, regnum, value);
            vdp.code = 0;
            vdp.address = 0;
        } else {
            // First part of command sequence
            vdp.command_pending = true;
            vdp.command[0] = data;
            update_code_and_address(vdp);
        }
    }

    None
}

/// Write to data port
pub fn data_port_w(vdp: &mut Vdp, data: u16) {
    match vdp.code & 0x0F {
        0x01 => vdp_vram_write(vdp, data),
        0x03 => vdp_cram_write(vdp, data),
        0x05 => vdp_vsram_write(vdp, data),
        _ => {} // Other write modes not implemented in this card
    }
}

/// Read from data port
pub fn data_port_r(vdp: &mut Vdp) -> u16 {
    vdp.command_pending = false;

    match vdp.code & 0x0F {
        0x00 => {
            let result = vdp_vram_read(vdp);
            vdp_address_inc(vdp);
            result
        }
        0x04 => {
            let result = vdp_vsram_read(vdp);
            vdp_address_inc(vdp);
            result
        }
        0x08 => {
            let result = vdp_cram_read(vdp);
            vdp_address_inc(vdp);
            result
        }
        _ => 0xFFFF, // Invalid read mode returns 0xFFFF (not random)
    }
}

/// Set a VDP register
fn vdp_set_register(vdp: &mut Vdp, regnum: usize, value: u8) {
    // In non-mode-5, registers > 10 are ignored
    if (vdp.regs[1] & 4) == 0 && regnum > 10 {
        return;
    }

    vdp.regs[regnum] = value;
}

/// Update code and address from command parts
fn update_code_and_address(vdp: &mut Vdp) {
    let part1 = vdp.command[0];
    let part2 = if vdp.command_pending {
        0
    } else {
        vdp.command[1]
    };

    // Extract code: bits 15-14 of part1, bits 7-4 of part2
    let code_high = (part1 >> 14) & 0x03;
    let code_low = (part2 >> 2) & 0x0F;
    vdp.code = (code_high | code_low) as u8;

    // Extract address: bits 13-0 of part1, bits 1-0 of part2
    let addr_low = part1 & 0x3FFF;
    let addr_high = (part2 & 0x03) << 14;
    vdp.address = addr_low | addr_high;
}

/// Increment VDP address with auto-increment from register 15
fn vdp_address_inc(vdp: &mut Vdp) {
    // VRAM/CRAM/VSRAM writes are word-sized, so increment by 2 bytes (1 word)
    let inc = if (vdp.regs[15] & 0x02) != 0 { 4 } else { 2 };
    vdp.address = vdp.address.wrapping_add(inc as u16);
}

/// VRAM write with byte-swap at odd addresses and SAT copy
fn vdp_vram_write(vdp: &mut Vdp, data: u16) {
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
    let word_addr = (vdp.address >> 1) as usize;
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

/// VRAM read
fn vdp_vram_read(vdp: &mut Vdp) -> u16 {
    let word_addr = ((vdp.address >> 1) & 0x7FFF) as usize;
    if word_addr < vdp.vram.len() {
        vdp.vram[word_addr]
    } else {
        0xFFFF
    }
}

/// CRAM write (stores word as-is, like MAME's m_cram)
fn vdp_cram_write(vdp: &mut Vdp, data: u16) {
    let offset = ((vdp.address >> 1) & 0x3F) as usize;
    if offset < vdp.cram.len() {
        vdp.cram[offset] = data;
    }
    vdp_address_inc(vdp);
}

/// CRAM read
fn vdp_cram_read(vdp: &mut Vdp) -> u16 {
    let offset = ((vdp.address >> 1) & 0x3F) as usize;
    if offset < vdp.cram.len() {
        vdp.cram[offset]
    } else {
        0xFFFF
    }
}

/// VSRAM write
fn vdp_vsram_write(vdp: &mut Vdp, data: u16) {
    let offset = ((vdp.address >> 1) & 0x3F) as usize;
    if offset < vdp.vsram.len() {
        vdp.vsram[offset] = data;
    }
    vdp_address_inc(vdp);
}

/// VSRAM read
fn vdp_vsram_read(vdp: &mut Vdp) -> u16 {
    let offset = ((vdp.address >> 1) & 0x3F) as usize;
    if offset < vdp.vsram.len() {
        vdp.vsram[offset]
    } else {
        0xFFFF
    }
}
