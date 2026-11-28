//! Horloges. Chaque carte mère a sa base de temps entière (ADR-001).
//! spec: docs/spec/00-clock-timing.md

/// Instant ou durée en ticks de la carte mère courante.
pub type Tick = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Board {
    System16A,
    System16B,
}

/// Diviseurs d'une carte mère, en ticks. 0 = composant absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockSpec {
    pub tick_hz: u64,
    /// Une horloge du 68000 (10 MHz).
    pub m68k: Tick,
    /// Un T-state du Z80.
    pub z80: Tick,
    /// Une horloge du YM2151 (4 MHz).
    pub ym: Tick,
    /// Un cycle machine du uPD7751 (6 MHz / 15) — System 16A.
    pub mcu_cycle: Tick,
    /// Une horloge du uPD7759 (640 kHz) — System 16B.
    pub upd: Tick,
    /// Une ligne vidéo.
    pub line: Tick,
}

pub const LINES_PER_FRAME: u64 = 262;
/// Première ligne du VBLANK : rendu puis IRQ4.
pub const VBLANK_LINE: u64 = 224;
/// System 16B : verrouillage des registres de défilement.
pub const LATCH_LINE_16B: u64 = 261;
/// Un échantillon YM2151 toutes les 64 horloges : 62 500 Hz sur les deux cartes.
pub const YM_CLOCKS_PER_SAMPLE: u64 = 64;
pub const AUDIO_HZ: u32 = 62_500;

pub const CLOCK_16A: ClockSpec = ClockSpec {
    tick_hz: 7_860_000_000,
    m68k: 786,
    z80: 1_965,
    ym: 1_965,
    mcu_cycle: 19_650,
    upd: 0,
    line: 500_000,
};

pub const CLOCK_16B: ClockSpec = ClockSpec {
    tick_hz: 5_034_960_000_000,
    m68k: 503_496,
    z80: 1_006_992,
    ym: 1_258_740,
    mcu_cycle: 0,
    upd: 7_867_125,
    line: 320_000_000,
};

impl Board {
    pub const fn clock(self) -> ClockSpec {
        match self {
            Board::System16A => CLOCK_16A,
            Board::System16B => CLOCK_16B,
        }
    }
}

impl ClockSpec {
    pub const fn frame(&self) -> Tick {
        self.line * LINES_PER_FRAME
    }
    /// Instant du VBLANK à l'intérieur de la trame.
    pub const fn vblank_offset(&self) -> Tick {
        self.line * VBLANK_LINE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dividers_are_exact() {
        let a = CLOCK_16A;
        assert_eq!(a.m68k * 10_000_000, a.tick_hz);
        assert_eq!(a.z80 * 4_000_000, a.tick_hz);
        assert_eq!(a.ym * 4_000_000, a.tick_hz);
        assert_eq!(a.mcu_cycle * 400_000, a.tick_hz);
        assert_eq!(a.frame() * 60, a.tick_hz);
        let b = CLOCK_16B;
        assert_eq!(b.m68k * 10_000_000, b.tick_hz);
        assert_eq!(b.z80 * 5_000_000, b.tick_hz);
        assert_eq!(b.ym * 4_000_000, b.tick_hz);
        assert_eq!(b.upd * 640_000, b.tick_hz);
        // 400 pixels à 25,1748 MHz / 4
        assert_eq!(b.line * 6_293_700, 400 * b.tick_hz);
    }
}
