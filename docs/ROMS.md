# ROMs à placer dans le répertoire de travail
Aucune ROM n'est versionnée (`roms/` est ignoré par git).

## Un seul fichier
| Source | Destination |
|---|---|
| `X:\Mame_0287\roms\shinobi.zip` | `H:\__Emulator__\PuceArcade_System16\roms\shinobi.zip` |

C'est un set **fusionné** : il contient le parent et les clones (sous-dossiers). Ne pas le décompresser ni le renommer.
Contrôle : `python tools/check_roms.py` (recherche par CRC-32, comme le chargeur). Vérifié le 2026-11-28 : les 5 sets ci-dessous sont complets.

## Sets visés
| Ordre | Set | Matériel | Remarque |
|---|---|---|---|
| 1 | `shinobi` | System 16A | parent, non protégé, uPD7751 (voix) |
| 2 | `shinobi5` | System 16B, carte 171-5358 | non protégé, uPD7759 |
| 3 | `shinobi6` | System 16B, carte 171-5521 | non protégé, uPD7759 |
| contrôle | `shinobi1d` | System 16A | déchiffré |
| contrôle | `shinobi2d` | System 16B, 171-5358 | déchiffré |

Hors périmètre pour l'instant (présents dans le zip) : `shinobi1` (FD1094), `shinobi2` (FD1094), `shinobi3` et `shinobi4` (MC-8123),
bootlegs `shinobls`, `shinoblb`.

## Fichiers du parent `shinobi` (région : fichier, CRC-32)
Liste complète par set, avec le nom de l'entrée du zip utilisée : `python tools/check_roms.py --list`.

| Région | Fichier | Taille | CRC-32 |
|---|---|---|---|
| maincpu | `epr-12010.43` | 0x10000 | 7df7f4a2 |
| maincpu | `epr-12008.26` | 0x10000 | f5ae64cd |
| maincpu | `epr-12011.42` | 0x10000 | 9d46e707 |
| maincpu | `epr-12009.25` | 0x10000 | 7961d07e |
| tiles | `epr-11264.95` | 0x10000 | 46627e7d |
| tiles | `epr-11265.94` | 0x10000 | 87d0f321 |
| tiles | `epr-11266.93` | 0x10000 | efb4af87 |
| sprites | `epr-11290.10` | 0x10000 | 611f413a |
| sprites | `epr-11294.11` | 0x10000 | 5eb00fc1 |
| sprites | `epr-11291.17` | 0x10000 | 3c0797c0 |
| sprites | `epr-11295.18` | 0x10000 | 25307ef8 |
| sprites | `epr-11292.23` | 0x10000 | c29ac34e |
| sprites | `epr-11296.24` | 0x10000 | 04a437f8 |
| sprites | `epr-11293.29` | 0x10000 | 41f41063 |
| sprites | `epr-11297.30` | 0x10000 | b6e1fd72 |
| soundcpu | `epr-11267.12` | 0x8000 | dd50b745 |
| upd7751 | `7751.bin` | 0x400 | 6a9534fc |
| upd7751data | `epr-11268.1` | 0x8000 | 6d7966da |

## Shadow Dancer (System 18) — T901
Set parent : `shdancer`. Clones : `shdancer1` (US), `shdancerj` (Japan).
Carte mère System 18, horloge 29.98852 MHz, audio 55556 Hz.

| Région | Fichiers | Taille totale |
|---|---|---|
| maincpu | `epr-12984.a3`, `epr-12985.b3` | 0x80000 |
| tiles | `epr-12976.1`, `epr-12977.2`, `epr-12978.3` | 0xC0000 |
| sprites | `epr-12979.a4` à `epr-12986.h4` (8 ROMs) | 0x200000 |
| soundcpu | `epr-12987.a4`, `mpr-12715.b4` | 0x200000 |

La région soundcpu utilise `ROMREGION_ERASEFF` (remplissage à 0xFF hors des intervalles chargés).
