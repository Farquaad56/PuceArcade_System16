//! Entrées au format matériel (actives à l'état BAS).
//! spec: docs/spec/01-memory-map-16a.md §Entrées

/// SERVICE : b0 pièce 1, b1 pièce 2, b2 test, b3 service, b4 start 1, b5 start 2.
/// P1 / P2 : b0 bouton 3, b1 bouton 1, b2 bouton 2, b4 bas, b5 haut, b6 droite, b7 gauche.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputState {
    pub service: u8,
    pub p1: u8,
    pub p2: u8,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            service: 0xFF,
            p1: 0xFF,
            p2: 0xFF,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dips {
    pub dsw1: u8,
    pub dsw2: u8,
}
