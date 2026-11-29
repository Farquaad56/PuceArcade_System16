//! Contrôle du déchiffrement FD1089 : compare un jeu protégé à sa version déjà déchiffrée.
//! Usage : cargo run --release -p s16-core --example fd1089_check -- <config.toml> <protégé> <clair>
//! Les adresses comparées supposent la ROM placée à 0 (vrai pour les 256 premiers Ko).

use std::path::Path;

use s16_bus::fd1089::Fd1089;
use s16_cart::romset::Protection;
use s16_core::{load_game, Config};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "usage : fd1089_check <config.toml> <protege> <clair>";
    let cfg = Config::load(Path::new(&args.next().ok_or(usage)?))?;
    let (enc_name, dec_name) = (args.next().ok_or(usage)?, args.next().ok_or(usage)?);
    let enc = load_game(&cfg, &enc_name)?;
    let dec = load_game(&cfg, &dec_name)?;
    let Protection::Fd1089(kind) = enc.set.protection else {
        return Err("jeu non protégé par FD1089".into());
    };
    let chip = Fd1089::new(kind, enc.key.clone()).ok_or("clé de taille incorrecte")?;
    // mots différents entre les deux ROM : seuls eux prouvent quelque chose
    let (mut total, mut as_op, mut as_data, mut neither, mut raw) = (0, 0, 0, 0, 0);
    let words = enc
        .maincpu
        .as_chunks::<2>()
        .0
        .iter()
        .zip(dec.maincpu.as_chunks::<2>().0);
    for (i, (e, d)) in words.enumerate().take(0x2_0000) {
        let (e, d) = (
            u16::from_be_bytes([e[0], e[1]]),
            u16::from_be_bytes([d[0], d[1]]),
        );
        if e == d {
            raw += 1;
            continue;
        }
        total += 1;
        let addr = (i * 2) as u32;
        if chip.decrypt(addr, e, true) == d {
            as_op += 1;
        } else if chip.decrypt(addr, e, false) == d {
            as_data += 1;
        } else {
            neither += 1;
        }
    }
    println!("{enc_name}/{dec_name} : identiques={raw} differents={total} instruction={as_op} donnee={as_data} aucun={neither}");
    Ok(())
}
