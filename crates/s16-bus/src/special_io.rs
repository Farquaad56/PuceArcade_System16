//! Lectures E/S propres à certains jeux (MAME `*_custom_io_r`, segas16a.cpp / segas16b.cpp).

use std::cell::Cell;

use s16_cart::romset::Controls;
use s16_common::InputState;

/// Entrées qui n'existent pas sur le panneau standard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtraInputs {
    /// Port « UNUSED » (0xC41004), actif bas.
    pub unused: u8,
    /// Manettes des joueurs 3 et 4, actives bas.
    pub p3: u8,
    pub p4: u8,
    /// Compteurs de trackball : X1, Y1, X2, Y2, X3, Y3, X4, Y4.
    pub analog: [u8; 8],
}

impl Default for ExtraInputs {
    fn default() -> Self {
        Self {
            unused: 0xFF,
            p3: 0xFF,
            p4: 0xFF,
            analog: [0; 8],
        }
    }
}

#[derive(Clone, Debug)]
pub struct SpecialIo {
    pub controls: Controls,
    pub inputs: ExtraInputs,
    /// Passing Shot 16A : numéro du prochain joueur lu. Remis à 0 par le jeu avant chaque série.
    next_player: Cell<u8>,
}

impl Default for SpecialIo {
    fn default() -> Self {
        Self::new(Controls::Standard)
    }
}

fn port(value: u8) -> Option<u16> {
    Some(0xFF00 | u16::from(value))
}

impl SpecialIo {
    pub fn new(controls: Controls) -> Self {
        Self {
            controls,
            inputs: ExtraInputs::default(),
            next_player: Cell::new(0),
        }
    }

    fn players(&self, std: &InputState) -> [u8; 4] {
        [std.p1, std.p2, self.inputs.p3, self.inputs.p4]
    }

    /// System 16A. `o` = décalage en MOTS ; `port_b` = port B du PPI (bit 2 : axe Y).
    /// `None` : lecture standard.
    pub(crate) fn read_16a(&self, o: u32, port_b: u8, std: &InputState) -> Option<u16> {
        if o & 0x1800 != 0x0800 {
            return None;
        }
        match (self.controls, o & 3) {
            (Controls::PassingShot16A, 0) => {
                self.next_player.set(0);
                None
            }
            (Controls::PassingShot16A, 1) => {
                let n = self.next_player.get();
                self.next_player.set(n.wrapping_add(1));
                port(self.players(std)[usize::from(n & 3)])
            }
            (Controls::Sdi, 1 | 3) => {
                let player = usize::from(o & 3 == 3);
                let axis = usize::from(port_b & 0x04 != 0);
                port(self.inputs.analog[player * 2 + axis])
            }
            _ => None,
        }
    }

    /// System 16B. `o` = décalage en MOTS dans la région d'E/S. `None` : lecture standard.
    pub(crate) fn read_16b(&self, o: u32, std: &InputState) -> Option<u16> {
        if o & 0x1800 != 0x1800 {
            return None;
        }
        match self.controls {
            Controls::PassingShotJ => port(self.players(std)[(o & 3) as usize]),
            Controls::Sdi => port(self.inputs.analog[((o >> 1) & 3) as usize]),
            Controls::DunkShot => {
                // compteur sur 12 bits : octet bas à l'adresse paire, octet haut ensuite
                let counter = u16::from(self.inputs.analog[((o >> 1) & 7) as usize]) << 4;
                Some(counter >> (8 * (o & 1)))
            }
            Controls::Standard | Controls::PassingShot16A | Controls::Quartet => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn io(controls: Controls) -> SpecialIo {
        let mut io = SpecialIo::new(controls);
        io.inputs.p3 = 0x33;
        io.inputs.p4 = 0x44;
        io.inputs.analog = [0x10, 0x21, 0x32, 0x43, 0x54, 0x65, 0x76, 0x87];
        io
    }

    fn std() -> InputState {
        InputState {
            service: 0xFF,
            p1: 0x11,
            p2: 0x22,
        }
    }

    #[test]
    fn a_standard_game_has_no_special_read() {
        let io = io(Controls::Standard);
        for o in 0..0x2000 {
            assert_eq!(io.read_16a(o, 0, &std()), None);
            assert_eq!(io.read_16b(o, &std()), None);
        }
    }

    #[test]
    fn passing_shot_16a_reads_the_four_players_in_turn() {
        let io = io(Controls::PassingShot16A);
        assert_eq!(io.read_16a(0x800, 0, &std()), None, "SERVICE reste lu");
        let seen: Vec<_> = (0..5).map(|_| io.read_16a(0x801, 0, &std())).collect();
        let want = [0x11, 0x22, 0x33, 0x44, 0x11].map(|v| Some(0xFF00 | v));
        assert_eq!(seen, want);
        io.read_16a(0x800, 0, &std());
        assert_eq!(io.read_16a(0x801, 0, &std()), Some(0xFF11));
    }

    #[test]
    fn passing_shot_16b_has_one_address_per_player() {
        let io = io(Controls::PassingShotJ);
        let seen = [0, 1, 2, 3].map(|i| io.read_16b(0x1800 + i, &std()));
        assert_eq!(seen, [0x11, 0x22, 0x33, 0x44].map(|v| Some(0xFF00 | v)));
        assert_eq!(io.read_16b(0x0801, &std()), None);
    }

    #[test]
    fn sdi_16a_selects_the_axis_with_port_b() {
        let io = io(Controls::Sdi);
        assert_eq!(io.read_16a(0x801, 0x00, &std()), Some(0xFF10));
        assert_eq!(io.read_16a(0x801, 0x04, &std()), Some(0xFF21));
        assert_eq!(io.read_16a(0x803, 0x00, &std()), Some(0xFF32));
        assert_eq!(io.read_16a(0x803, 0x04, &std()), Some(0xFF43));
        assert_eq!(io.read_16a(0x802, 0x04, &std()), None);
    }

    #[test]
    fn sdi_16b_has_one_address_per_axis() {
        let io = io(Controls::Sdi);
        let seen = [0, 2, 4, 6].map(|i| io.read_16b(0x1800 + i, &std()));
        assert_eq!(seen, [0x10, 0x21, 0x32, 0x43].map(|v| Some(0xFF00 | v)));
    }

    #[test]
    fn dunk_shot_splits_each_counter_in_two_bytes() {
        let io = io(Controls::DunkShot);
        // X1 = 0x10 : compteur 0x100
        assert_eq!(io.read_16b(0x1800, &std()), Some(0x0100));
        assert_eq!(io.read_16b(0x1801, &std()), Some(0x0001));
        // Y4 = 0x87 : compteur 0x870
        assert_eq!(io.read_16b(0x180E, &std()), Some(0x0870));
        assert_eq!(io.read_16b(0x180F, &std()), Some(0x0008));
    }
}
