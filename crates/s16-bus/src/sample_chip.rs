//! Interface pour la puce d'échantillonnage System 16A (uPD7751).
//! spec: docs/spec/03-audio-16a.md

use s16_common::clock::Tick;

/// Puce d'échantillonnage System 16A (uPD7751 ou NullSample pour les tests).
pub trait SampleChip16A {
    /// Commande reçue du Z80 via le port 0x80.
    fn command(&mut self, data: u8);

    /// Ligne de contrôle CT du YM2151 (bits 6-7 du registre 0x1B).
    fn ym_ct(&mut self, ct: u8);

    /// Avancer la puce jusqu'à l'instant donné.
    fn advance_to(&mut self, t: Tick);

    /// Sortie DAC 8 bits (0x80 = silence).
    fn dac(&self) -> u8;

    /// Retour à l'état de mise sous tension (les ROMs sont conservées).
    fn reset(&mut self) {}
}

/// Implémentation nulle pour les tests et les jeux sans échantillonnage.
#[derive(Clone, Debug)]
pub struct NullSample {
    pub last_command: u8,
    pub ct: u8,
}

impl Default for NullSample {
    fn default() -> Self {
        Self::new()
    }
}

impl NullSample {
    pub fn new() -> Self {
        Self {
            last_command: 0,
            ct: 0,
        }
    }
}

impl SampleChip16A for NullSample {
    fn command(&mut self, data: u8) {
        self.last_command = data;
    }

    fn ym_ct(&mut self, ct: u8) {
        self.ct = ct;
    }

    fn advance_to(&mut self, _t: Tick) {}

    fn dac(&self) -> u8 {
        0x80 // silence
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_sample_silence() {
        let chip = NullSample::new();
        assert_eq!(chip.dac(), 0x80);
    }

    #[test]
    fn null_sample_command_stored() {
        let mut chip = NullSample::new();
        chip.command(0xAB);
        assert_eq!(chip.last_command, 0xAB);
    }

    #[test]
    fn null_sample_ct_stored() {
        let mut chip = NullSample::new();
        chip.ym_ct(3);
        assert_eq!(chip.ct, 3);
    }
}
