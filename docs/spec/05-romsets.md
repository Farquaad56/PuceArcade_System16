# 05 — Romsets et chargement
Table GÉNÉRÉE : `crates/s16-cart/src/romsets_data.rs` (`python tools/gen_romsets.py`). Types : `romset.rs` (gelés).
## Recherche d'un fichier (OBLIGATOIRE : par CRC en repli)
Sources du jeu dans l'ordre : `<jeu>.zip`, dossier `<jeu>/`, `<parent>.zip`, dossier `<parent>/`.
Dans chaque source : d'abord le nom exact (sans casse), puis N'IMPORTE QUELLE entrée (sous-dossiers compris) ayant le même CRC-32 et la même taille.
Pourquoi : le shinobi.zip de l'utilisateur est un set FUSIONNÉ ; les clones sont dans des sous-dossiers (`shinobi2d/bootleg_epr-11282.a4`)
et shinobi5 réclame `epr-11299.a4`, qui est ce fichier-là (même CRC b930399d). Une recherche par nom seul échoue.
## Construction d'une région
Tampon de `size` octets rempli de 0. `Bytes` : copie `len` octets à `offset`. `Byte16` : l'octet k du fichier va en `offset + 2k`.
`Continue` : reprend le même fichier après les octets déjà consommés, même mode, nouvel offset.
Longueur du fichier = somme des `len` du Load et de ses Continue ; sinon erreur BadSize. CRC différent : erreur BadCrc.
`ROM_REGION16_BE` « sprites » : les octets restent dans cet ordre ; le mot i est (r[2i] << 8) | r[2i+1].
