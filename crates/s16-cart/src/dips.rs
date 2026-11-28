//! Descriptions des DIP switches de Shinobi (recopiées du bloc MAME).
//! spec: T102 — DSW2 : 6 réglages ; DSW1 : monnayeurs.

/// Description d'un switch DIP individuel.
#[derive(Debug, Clone)]
pub struct DipSwitch {
    pub name: &'static str,
    pub mask: u8,
    /// Valeurs possibles et leurs libellés.
    pub options: &'static [(u8, &'static str)],
}

/// Réglages de DSW2 pour Shinobi (6 switches).
pub fn shinobi_dsw2() -> &'static [DipSwitch] {
    &[
        DipSwitch {
            name: "Cabinet",
            mask: 0x01,
            options: &[(0x00, "Upright"), (0x01, "Cocktail")],
        },
        DipSwitch {
            name: "Demo Sounds",
            mask: 0x02,
            options: &[(0x02, "Off"), (0x00, "On")],
        },
        DipSwitch {
            name: "Lives",
            mask: 0x0C,
            options: &[(0x08, "2"), (0x0C, "3"), (0x04, "5"), (0x00, "Free Play")],
        },
        DipSwitch {
            name: "Difficulty",
            mask: 0x30,
            options: &[
                (0x20, "Easy"),
                (0x30, "Normal"),
                (0x10, "Hard"),
                (0x00, "Hardest"),
            ],
        },
        DipSwitch {
            name: "Enemy's Bullet Speed",
            mask: 0x40,
            options: &[(0x40, "Slow"), (0x00, "Fast")],
        },
        DipSwitch {
            name: "Language",
            mask: 0x80,
            options: &[(0x80, "Japanese"), (0x00, "English")],
        },
    ]
}

/// Réglages de DSW1 pour Shinobi (monnayeurs).
pub fn shinobi_dsw1() -> &'static [DipSwitch] {
    &[
        DipSwitch {
            name: "Coin A",
            mask: 0x0F,
            options: &[(0x0F, "1 Coin/1 Credit")],
        },
        DipSwitch {
            name: "Coin B",
            mask: 0xF0,
            options: &[(0xF0, "1 Coin/1 Credit")],
        },
    ]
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

    #[test]
    fn dsw2_has_six_switches() {
        assert_eq!(shinobi_dsw2().len(), 6);
    }

    #[test]
    fn dsw1_has_two_coin_settings() {
        assert_eq!(shinobi_dsw1().len(), 2);
    }

    #[test]
    fn default_dips_label() {
        // Défaut MAME : DSW2 = 0xFC (Cabinet Upright, Demo Sounds On, Lives 3, Difficulty Normal, Bullet Slow, Language Japanese)
        let label = dip_label(shinobi_dsw2(), 0xFC);
        assert!(label.contains("Upright"));
        assert!(label.contains("On"));
        assert!(label.contains("3"));
        assert!(label.contains("Normal"));
        assert!(label.contains("Slow"));
        assert!(label.contains("Japanese"));
    }

    #[test]
    fn coin_settings_label() {
        let label = dip_label(shinobi_dsw1(), 0xFF);
        assert!(label.contains("Coin A"));
        assert!(label.contains("Coin B"));
        assert!(label.contains("1 Coin/1 Credit"));
    }
}
