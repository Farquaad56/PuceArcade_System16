//! Panneau de commandes -> ports d'entrée, pour les jeux à commandes spéciales.
//! Ports : blocs INPUT_PORTS `passsht16a`, `passshtj`, `sdi` et `dunkshot` de MAME.

pub use s16_bus::special_io::ExtraInputs;
pub use s16_cart::romset::Controls;
use s16_common::{Board, InputState};

/// Pas d'un trackball par trame quand la direction est tenue (MAME PORT_KEYDELTA(5)).
const BALL_STEP: i32 = 5;

/// Un joueur, logique active haute.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pad {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub buttons: [bool; 6],
    pub start: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Panel {
    pub players: [Pad; 4],
    pub coins: [bool; 4],
    pub test: bool,
    pub service: bool,
    /// Déplacements de souris ou de trackball depuis la trame précédente : X1, Y1, X2, Y2.
    pub motion: [i32; 4],
}

/// Convertisseur avec la position courante des trackballs.
#[derive(Clone, Debug)]
pub struct ControlMapper {
    controls: Controls,
    board: Board,
    balls: [u8; 8],
}

/// Octet actif bas : le bit `i` tombe si `pressed[i]`.
fn low(pressed: [bool; 8]) -> u8 {
    let mut value = 0xFF;
    for (bit, on) in pressed.iter().enumerate() {
        if *on {
            value &= !(1 << bit);
        }
    }
    value
}

/// SERVICE : pièces, test, service, start 1 et 2, puis les deux bits propres au jeu.
fn service_byte(p: &Panel, bit6: bool, bit7: bool) -> u8 {
    low([
        p.coins[0],
        p.coins[1],
        p.test,
        p.service,
        p.players[0].start,
        p.players[1].start,
        bit6,
        bit7,
    ])
}

/// Passing Shot : bas, haut, droite, gauche, boutons 1 à 4.
fn tennis_byte(p: &Pad) -> u8 {
    let b = p.buttons;
    low([p.down, p.up, p.right, p.left, b[0], b[1], b[2], b[3]])
}

impl ControlMapper {
    pub fn new(controls: Controls, board: Board) -> Self {
        Self {
            controls,
            board,
            balls: [0; 8],
        }
    }

    pub fn reset(&mut self) {
        self.balls = [0; 8];
    }

    /// Sens inversé (PORT_REVERSE) de chaque axe X1, Y1 ... X4, Y4.
    fn reversed(&self) -> [bool; 8] {
        const F: bool = false;
        const T: bool = true;
        match (self.controls, self.board) {
            (Controls::Sdi, Board::System16A) => [F, T, F, T, F, F, F, F],
            // T917 : System 18 utilise le comportement 16B pour les commandes.
            (Controls::Sdi, Board::System16B | Board::System18) => [T, F, F, F, F, F, F, F],
            (Controls::DunkShot, _) => [T, F, F, T, T, F, F, T],
            _ => [F; 8],
        }
    }

    fn roll(&mut self, axis: usize, delta: i32) {
        let delta = if self.reversed()[axis] { -delta } else { delta };
        // compteur sur 8 bits qui reboucle
        self.balls[axis] = self.balls[axis].wrapping_add(delta.rem_euclid(256) as u8);
    }

    /// `None` pour un jeu à commandes standard : voir s16-gui `to_s16_inputs`.
    pub fn map(&mut self, panel: &Panel) -> Option<(InputState, ExtraInputs)> {
        match self.controls {
            Controls::Standard => None,
            Controls::PassingShot16A | Controls::PassingShotJ => Some(Self::tennis(panel)),
            Controls::Sdi => Some(self.sdi(panel)),
            Controls::DunkShot => Some(self.dunk_shot(panel)),
            Controls::Quartet => Some(Self::quartet(panel)),
        }
    }

    fn tennis(p: &Panel) -> (InputState, ExtraInputs) {
        let [a, b, c, d] = &p.players;
        let std = InputState {
            service: service_byte(p, c.start, d.start),
            p1: tennis_byte(a),
            p2: tennis_byte(b),
        };
        let extra = ExtraInputs {
            p3: tennis_byte(c),
            p4: tennis_byte(d),
            ..ExtraInputs::default()
        };
        (std, extra)
    }

    /// Quartet : joueurs 1 à 4 sur SERVICE, P1, UNUSED et P2.
    fn quartet(p: &Panel) -> (InputState, ExtraInputs) {
        let [a, b, c, d] = [0, 1, 2, 3].map(|n| {
            let pad = &p.players[n];
            low([
                pad.down,
                pad.up,
                pad.right,
                pad.left,
                pad.buttons[1],
                pad.buttons[0],
                p.coins[n],
                n == 0 && p.service,
            ])
        });
        let std = InputState {
            service: a,
            p1: b,
            p2: d,
        };
        let extra = ExtraInputs {
            unused: c,
            ..ExtraInputs::default()
        };
        (std, extra)
    }

    /// SDI : directions = manche (satellite) ; boutons 3 à 6 = trackball (viseur)
    /// haut, bas, gauche, droite ; bouton 1 = tir.
    fn sdi(&mut self, p: &Panel) -> (InputState, ExtraInputs) {
        for (player, pad) in p.players.iter().take(2).enumerate() {
            let [_, _, up, down, left, right] = pad.buttons;
            let dx = (i32::from(right) - i32::from(left)) * BALL_STEP;
            let dy = (i32::from(down) - i32::from(up)) * BALL_STEP;
            self.roll(player * 2, dx + p.motion[player * 2]);
            self.roll(player * 2 + 1, dy + p.motion[player * 2 + 1]);
        }
        let [a, b, ..] = &p.players;
        let std = InputState {
            service: service_byte(p, a.buttons[0], b.buttons[0]),
            p1: 0xFF,
            p2: 0xFF,
        };
        let extra = ExtraInputs {
            unused: low([a.down, a.up, a.right, a.left, b.down, b.up, b.right, b.left]),
            analog: self.balls,
            ..ExtraInputs::default()
        };
        (std, extra)
    }

    /// Dunk Shot : directions = trackball de chaque joueur ; boutons 1 et 2.
    fn dunk_shot(&mut self, p: &Panel) -> (InputState, ExtraInputs) {
        for (player, pad) in p.players.iter().enumerate() {
            let mut dx = (i32::from(pad.right) - i32::from(pad.left)) * BALL_STEP;
            let mut dy = (i32::from(pad.down) - i32::from(pad.up)) * BALL_STEP;
            if player < 2 {
                dx += p.motion[player * 2];
                dy += p.motion[player * 2 + 1];
            }
            self.roll(player * 2, dx);
            self.roll(player * 2 + 1, dy);
        }
        let [a, b, c, d] = &p.players;
        let std = InputState {
            service: service_byte(p, c.start, d.start),
            p1: low([
                a.buttons[1],
                a.buttons[0],
                b.buttons[1],
                b.buttons[0],
                c.buttons[1],
                c.buttons[0],
                d.buttons[1],
                d.buttons[0],
            ]),
            p2: 0xFF,
        };
        let extra = ExtraInputs {
            analog: self.balls,
            ..ExtraInputs::default()
        };
        (std, extra)
    }
}

#[cfg(test)]
#[path = "controls_tests.rs"]
mod tests;
