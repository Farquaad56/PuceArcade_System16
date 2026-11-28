//! Trait du bus principal 68000 et effets secondaires des écritures.
//! Voir docs/ARCHITECTURE.md §Interfaces gelées entre crates.

/// Effet secondaire d'une écriture sur le bus (retourné par write16).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BusEffect {
    /// Aucun effet.
    None,
    /// Écriture PPI 8255 (System 16A uniquement).
    PpiWrite { reg: u8, data: u8 },
    /// Commande carte son Z80 (System 16B uniquement).
    SoundCmd(u8),
    /// Reset CPU (true = reset, false = release).
    CpuReset(bool),
    /// Demande d'IRQ.
    IrqRequest(u8),
}

/// Bus principal du 68000 : lectures/écritures de mots avec décodage d'adresses.
pub trait MainBus {
    fn read16(&mut self, addr: u32) -> u16;
    fn write16(&mut self, addr: u32, uds: bool, lds: bool, data: u16) -> BusEffect;
}
