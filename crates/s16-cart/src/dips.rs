//! DIP switches de chaque jeu chargeable. Les tables (`dips_data.rs`) sont générées depuis
//! les blocs INPUT_PORTS de MAME par tools/gen_romsets.py.

use s16_common::Dips;

/// Description d'un switch DIP individuel.
#[derive(Debug, Clone)]
pub struct DipSwitch {
    pub name: &'static str,
    pub mask: u8,
    /// Valeurs possibles et leurs libellés.
    pub options: &'static [(u8, &'static str)],
}

/// Les deux bancs d'un jeu et leurs valeurs par défaut.
#[derive(Debug, Clone)]
pub struct GameDips {
    pub name: &'static str,
    pub default1: u8,
    pub default2: u8,
    /// DSW1 : monnayeurs.
    pub dsw1: &'static [DipSwitch],
    /// DSW2 : réglages du jeu.
    pub dsw2: &'static [DipSwitch],
}

impl GameDips {
    pub fn defaults(&self) -> Dips {
        Dips {
            dsw1: self.default1,
            dsw2: self.default2,
        }
    }
}

/// Les DIP du jeu `name`.
pub fn game_dips(name: &str) -> Option<&'static GameDips> {
    crate::dips_data::GAME_DIPS.iter().find(|d| d.name == name)
}

/// Retourne le libellé d'un switch pour une valeur donnée.
pub fn dip_label(switches: &[DipSwitch], value: u8) -> String {
    let mut labels = Vec::new();
    for sw in switches {
        let masked = value & sw.mask;
        if let Some((_, label)) = sw.options.iter().find(|(v, _)| *v == masked) {
            labels.push(format!("{}: {}", sw.name, label));
        }
    }
    labels.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shinobi() -> &'static GameDips {
        game_dips("shinobi").unwrap()
    }

    #[test]
    fn every_set_has_consistent_dips() {
        for set in crate::romsets_data::SETS {
            let d = game_dips(set.name).unwrap();
            for (value, bank) in [(d.default1, d.dsw1), (d.default2, d.dsw2)] {
                let mut used = 0;
                for sw in bank {
                    assert_eq!(used & sw.mask, 0, "{} {}", set.name, sw.name);
                    used |= sw.mask;
                    assert!(sw.options.iter().all(|o| o.0 & !sw.mask == 0));
                    let default = value & sw.mask;
                    assert!(
                        sw.options.iter().any(|o| o.0 == default),
                        "{} {}",
                        set.name,
                        sw.name
                    );
                }
            }
        }
    }

    #[test]
    fn coinage_offers_the_sixteen_mame_settings() {
        assert_eq!(shinobi().dsw1.len(), 2);
        for sw in shinobi().dsw1 {
            let mut values: Vec<u8> = sw.options.iter().map(|o| o.0).collect();
            values.sort_unstable();
            values.dedup();
            assert_eq!(values.len(), 16, "{}", sw.name);
        }
    }

    #[test]
    fn shinobi_defaults_match_mame() {
        let d = shinobi();
        assert_eq!((d.default1, d.default2, d.dsw2.len()), (0xFF, 0xFC, 6));
        let label = dip_label(d.dsw2, 0xFC);
        for part in ["Upright", "On", "3", "Normal", "Slow", "Japanese"] {
            assert!(label.contains(part), "{label}");
        }
        assert!(dip_label(d.dsw1, 0xFF).contains("1 Coin/1 Credit"));
    }
}
