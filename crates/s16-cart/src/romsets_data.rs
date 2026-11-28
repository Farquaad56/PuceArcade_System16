// FICHIER GÉNÉRÉ par tools/gen_romsets.py — ne pas éditer.
// Source : ref/mame-sega/segas16a.cpp et segas16b.cpp (MAME 0.287, BSD-3-Clause).
use crate::romset::{Load, Region, RomBoard, RomSet};
use s16_common::Board;

pub static SETS: &[RomSet] = &[
    RomSet {
        name: "shinobi",
        parent: None,
        title: "Shinobi (set 6, System 16A) (unprotected)",
        board: Board::System16A,
        rom_board: RomBoard::None,
        has_upd7751: true,
        regions: &[
            Region {
                name: "maincpu",
                size: 0x40000,
                loads: &[
                    Load::Byte16 {
                        file: "epr-12010.43",
                        offset: 0x0,
                        len: 0x10000,
                        crc: 0x7DF7F4A2,
                    },
                    Load::Byte16 {
                        file: "epr-12008.26",
                        offset: 0x1,
                        len: 0x10000,
                        crc: 0xF5AE64CD,
                    },
                    Load::Byte16 {
                        file: "epr-12011.42",
                        offset: 0x20000,
                        len: 0x10000,
                        crc: 0x9D46E707,
                    },
                    Load::Byte16 {
                        file: "epr-12009.25",
                        offset: 0x20001,
                        len: 0x10000,
                        crc: 0x7961D07E,
                    },
                ],
            },
            Region {
                name: "tiles",
                size: 0x30000,
                loads: &[
                    Load::Bytes {
                        file: "epr-11264.95",
                        offset: 0x0,
                        len: 0x10000,
                        crc: 0x46627E7D,
                    },
                    Load::Bytes {
                        file: "epr-11265.94",
                        offset: 0x10000,
                        len: 0x10000,
                        crc: 0x87D0F321,
                    },
                    Load::Bytes {
                        file: "epr-11266.93",
                        offset: 0x20000,
                        len: 0x10000,
                        crc: 0xEFB4AF87,
                    },
                ],
            },
            Region {
                name: "sprites",
                size: 0x80000,
                loads: &[
                    Load::Byte16 {
                        file: "epr-11290.10",
                        offset: 0x1,
                        len: 0x8000,
                        crc: 0x611F413A,
                    },
                    Load::Continue {
                        offset: 0x40001,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11294.11",
                        offset: 0x0,
                        len: 0x8000,
                        crc: 0x5EB00FC1,
                    },
                    Load::Continue {
                        offset: 0x40000,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11291.17",
                        offset: 0x10001,
                        len: 0x8000,
                        crc: 0x3C0797C0,
                    },
                    Load::Continue {
                        offset: 0x50001,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11295.18",
                        offset: 0x10000,
                        len: 0x8000,
                        crc: 0x25307EF8,
                    },
                    Load::Continue {
                        offset: 0x50000,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11292.23",
                        offset: 0x20001,
                        len: 0x8000,
                        crc: 0xC29AC34E,
                    },
                    Load::Continue {
                        offset: 0x60001,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11296.24",
                        offset: 0x20000,
                        len: 0x8000,
                        crc: 0x04A437F8,
                    },
                    Load::Continue {
                        offset: 0x60000,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11293.29",
                        offset: 0x30001,
                        len: 0x8000,
                        crc: 0x41F41063,
                    },
                    Load::Continue {
                        offset: 0x70001,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11297.30",
                        offset: 0x30000,
                        len: 0x8000,
                        crc: 0xB6E1FD72,
                    },
                    Load::Continue {
                        offset: 0x70000,
                        len: 0x8000,
                    },
                ],
            },
            Region {
                name: "soundcpu",
                size: 0x20000,
                loads: &[Load::Bytes {
                    file: "epr-11267.12",
                    offset: 0x0,
                    len: 0x8000,
                    crc: 0xDD50B745,
                }],
            },
            Region {
                name: "upd7751",
                size: 0x1000,
                loads: &[Load::Bytes {
                    file: "7751.bin",
                    offset: 0x0,
                    len: 0x400,
                    crc: 0x6A9534FC,
                }],
            },
            Region {
                name: "upd7751data",
                size: 0x8000,
                loads: &[Load::Bytes {
                    file: "epr-11268.1",
                    offset: 0x0,
                    len: 0x8000,
                    crc: 0x6D7966DA,
                }],
            },
        ],
    },
    RomSet {
        name: "shinobi1d",
        parent: Some("shinobi"),
        title: "Shinobi (set 1, System 16A) (bootleg of FD1094 317-0050 set)",
        board: Board::System16A,
        rom_board: RomBoard::None,
        has_upd7751: true,
        regions: &[
            Region {
                name: "maincpu",
                size: 0x40000,
                loads: &[
                    Load::Byte16 {
                        file: "bootleg_epr-11262.42",
                        offset: 0x0,
                        len: 0x10000,
                        crc: 0x9A54A498,
                    },
                    Load::Byte16 {
                        file: "bootleg_epr-11260.27",
                        offset: 0x1,
                        len: 0x10000,
                        crc: 0x8F571C5F,
                    },
                    Load::Byte16 {
                        file: "epr-11263.43",
                        offset: 0x20000,
                        len: 0x10000,
                        crc: 0xA2A620BD,
                    },
                    Load::Byte16 {
                        file: "epr-11261.25",
                        offset: 0x20001,
                        len: 0x10000,
                        crc: 0xA3CEDA52,
                    },
                ],
            },
            Region {
                name: "tiles",
                size: 0x30000,
                loads: &[
                    Load::Bytes {
                        file: "epr-11264.95",
                        offset: 0x0,
                        len: 0x10000,
                        crc: 0x46627E7D,
                    },
                    Load::Bytes {
                        file: "epr-11265.94",
                        offset: 0x10000,
                        len: 0x10000,
                        crc: 0x87D0F321,
                    },
                    Load::Bytes {
                        file: "epr-11266.93",
                        offset: 0x20000,
                        len: 0x10000,
                        crc: 0xEFB4AF87,
                    },
                ],
            },
            Region {
                name: "sprites",
                size: 0x80000,
                loads: &[
                    Load::Byte16 {
                        file: "epr-11290.10",
                        offset: 0x1,
                        len: 0x8000,
                        crc: 0x611F413A,
                    },
                    Load::Continue {
                        offset: 0x40001,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11294.11",
                        offset: 0x0,
                        len: 0x8000,
                        crc: 0x5EB00FC1,
                    },
                    Load::Continue {
                        offset: 0x40000,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11291.17",
                        offset: 0x10001,
                        len: 0x8000,
                        crc: 0x3C0797C0,
                    },
                    Load::Continue {
                        offset: 0x50001,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11295.18",
                        offset: 0x10000,
                        len: 0x8000,
                        crc: 0x25307EF8,
                    },
                    Load::Continue {
                        offset: 0x50000,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11292.23",
                        offset: 0x20001,
                        len: 0x8000,
                        crc: 0xC29AC34E,
                    },
                    Load::Continue {
                        offset: 0x60001,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11296.24",
                        offset: 0x20000,
                        len: 0x8000,
                        crc: 0x04A437F8,
                    },
                    Load::Continue {
                        offset: 0x60000,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11293.29",
                        offset: 0x30001,
                        len: 0x8000,
                        crc: 0x41F41063,
                    },
                    Load::Continue {
                        offset: 0x70001,
                        len: 0x8000,
                    },
                    Load::Byte16 {
                        file: "epr-11297.30",
                        offset: 0x30000,
                        len: 0x8000,
                        crc: 0xB6E1FD72,
                    },
                    Load::Continue {
                        offset: 0x70000,
                        len: 0x8000,
                    },
                ],
            },
            Region {
                name: "soundcpu",
                size: 0x20000,
                loads: &[Load::Bytes {
                    file: "epr-11267.12",
                    offset: 0x0,
                    len: 0x8000,
                    crc: 0xDD50B745,
                }],
            },
            Region {
                name: "upd7751",
                size: 0x1000,
                loads: &[Load::Bytes {
                    file: "7751.bin",
                    offset: 0x0,
                    len: 0x400,
                    crc: 0x6A9534FC,
                }],
            },
            Region {
                name: "upd7751data",
                size: 0x8000,
                loads: &[Load::Bytes {
                    file: "epr-11268.1",
                    offset: 0x0,
                    len: 0x8000,
                    crc: 0x6D7966DA,
                }],
            },
        ],
    },
    RomSet {
        name: "shinobi5",
        parent: Some("shinobi"),
        title: "Shinobi (set 5, System 16B) (unprotected)",
        board: Board::System16B,
        rom_board: RomBoard::B5358,
        has_upd7751: false,
        regions: &[
            Region {
                name: "maincpu",
                size: 0x40000,
                loads: &[
                    Load::Byte16 {
                        file: "epr-11299.a4",
                        offset: 0x0,
                        len: 0x10000,
                        crc: 0xB930399D,
                    },
                    Load::Byte16 {
                        file: "epr-11298.a1",
                        offset: 0x1,
                        len: 0x10000,
                        crc: 0x343F4C46,
                    },
                    Load::Byte16 {
                        file: "epr-11283.a5",
                        offset: 0x20000,
                        len: 0x10000,
                        crc: 0x9D46E707,
                    },
                    Load::Byte16 {
                        file: "epr-11281.a2",
                        offset: 0x20001,
                        len: 0x10000,
                        crc: 0x7961D07E,
                    },
                ],
            },
            Region {
                name: "tiles",
                size: 0x30000,
                loads: &[
                    Load::Bytes {
                        file: "opr-11284.b9",
                        offset: 0x0,
                        len: 0x10000,
                        crc: 0x5F62E163,
                    },
                    Load::Bytes {
                        file: "opr-11285.b10",
                        offset: 0x10000,
                        len: 0x10000,
                        crc: 0x75F8FBC9,
                    },
                    Load::Bytes {
                        file: "opr-11286.b11",
                        offset: 0x20000,
                        len: 0x10000,
                        crc: 0x06508BB9,
                    },
                ],
            },
            Region {
                name: "sprites",
                size: 0x80000,
                loads: &[
                    Load::Byte16 {
                        file: "opr-11290.b1",
                        offset: 0x1,
                        len: 0x10000,
                        crc: 0x611F413A,
                    },
                    Load::Byte16 {
                        file: "opr-11294.b5",
                        offset: 0x0,
                        len: 0x10000,
                        crc: 0x5EB00FC1,
                    },
                    Load::Byte16 {
                        file: "opr-11291.b2",
                        offset: 0x20001,
                        len: 0x10000,
                        crc: 0x3C0797C0,
                    },
                    Load::Byte16 {
                        file: "opr-11295.b6",
                        offset: 0x20000,
                        len: 0x10000,
                        crc: 0x25307EF8,
                    },
                    Load::Byte16 {
                        file: "opr-11292.b3",
                        offset: 0x40001,
                        len: 0x10000,
                        crc: 0xC29AC34E,
                    },
                    Load::Byte16 {
                        file: "opr-11296.b7",
                        offset: 0x40000,
                        len: 0x10000,
                        crc: 0x04A437F8,
                    },
                    Load::Byte16 {
                        file: "opr-11293.b4",
                        offset: 0x60001,
                        len: 0x10000,
                        crc: 0x41F41063,
                    },
                    Load::Byte16 {
                        file: "opr-11297.b8",
                        offset: 0x60000,
                        len: 0x10000,
                        crc: 0xB6E1FD72,
                    },
                ],
            },
            Region {
                name: "soundcpu",
                size: 0x50000,
                loads: &[
                    Load::Bytes {
                        file: "epr-11287.a7",
                        offset: 0x0,
                        len: 0x8000,
                        crc: 0xE8CCCD42,
                    },
                    Load::Bytes {
                        file: "epr-11288.a8",
                        offset: 0x10000,
                        len: 0x8000,
                        crc: 0xC8DF8460,
                    },
                    Load::Bytes {
                        file: "epr-11289.a9",
                        offset: 0x20000,
                        len: 0x8000,
                        crc: 0xE5A4CF30,
                    },
                ],
            },
        ],
    },
    RomSet {
        name: "shinobi2d",
        parent: Some("shinobi"),
        title: "Shinobi (set 2, System 16B) (bootleg of FD1094 317-0049 set)",
        board: Board::System16B,
        rom_board: RomBoard::B5358,
        has_upd7751: false,
        regions: &[
            Region {
                name: "maincpu",
                size: 0x40000,
                loads: &[
                    Load::Byte16 {
                        file: "bootleg_epr-11282.a4",
                        offset: 0x0,
                        len: 0x10000,
                        crc: 0xB930399D,
                    },
                    Load::Byte16 {
                        file: "bootleg_epr-11280.a1",
                        offset: 0x1,
                        len: 0x10000,
                        crc: 0x343F4C46,
                    },
                    Load::Byte16 {
                        file: "epr-11283.a5",
                        offset: 0x20000,
                        len: 0x10000,
                        crc: 0x9D46E707,
                    },
                    Load::Byte16 {
                        file: "epr-11281.a2",
                        offset: 0x20001,
                        len: 0x10000,
                        crc: 0x7961D07E,
                    },
                ],
            },
            Region {
                name: "tiles",
                size: 0x30000,
                loads: &[
                    Load::Bytes {
                        file: "epr-11284.b9",
                        offset: 0x0,
                        len: 0x10000,
                        crc: 0x5F62E163,
                    },
                    Load::Bytes {
                        file: "epr-11285.b10",
                        offset: 0x10000,
                        len: 0x10000,
                        crc: 0x75F8FBC9,
                    },
                    Load::Bytes {
                        file: "epr-11286.b11",
                        offset: 0x20000,
                        len: 0x10000,
                        crc: 0x06508BB9,
                    },
                ],
            },
            Region {
                name: "sprites",
                size: 0x80000,
                loads: &[
                    Load::Byte16 {
                        file: "epr-11290.b1",
                        offset: 0x1,
                        len: 0x10000,
                        crc: 0x611F413A,
                    },
                    Load::Byte16 {
                        file: "epr-11294.b5",
                        offset: 0x0,
                        len: 0x10000,
                        crc: 0x5EB00FC1,
                    },
                    Load::Byte16 {
                        file: "epr-11291.b2",
                        offset: 0x20001,
                        len: 0x10000,
                        crc: 0x3C0797C0,
                    },
                    Load::Byte16 {
                        file: "epr-11295.b6",
                        offset: 0x20000,
                        len: 0x10000,
                        crc: 0x25307EF8,
                    },
                    Load::Byte16 {
                        file: "epr-11292.b3",
                        offset: 0x40001,
                        len: 0x10000,
                        crc: 0xC29AC34E,
                    },
                    Load::Byte16 {
                        file: "epr-11296.b7",
                        offset: 0x40000,
                        len: 0x10000,
                        crc: 0x04A437F8,
                    },
                    Load::Byte16 {
                        file: "epr-11293.b4",
                        offset: 0x60001,
                        len: 0x10000,
                        crc: 0x41F41063,
                    },
                    Load::Byte16 {
                        file: "epr-11297.b8",
                        offset: 0x60000,
                        len: 0x10000,
                        crc: 0xB6E1FD72,
                    },
                ],
            },
            Region {
                name: "soundcpu",
                size: 0x50000,
                loads: &[
                    Load::Bytes {
                        file: "epr-11287.a7",
                        offset: 0x0,
                        len: 0x8000,
                        crc: 0xE8CCCD42,
                    },
                    Load::Bytes {
                        file: "epr-11288.a8",
                        offset: 0x10000,
                        len: 0x8000,
                        crc: 0xC8DF8460,
                    },
                    Load::Bytes {
                        file: "epr-11289.a9",
                        offset: 0x20000,
                        len: 0x8000,
                        crc: 0xE5A4CF30,
                    },
                ],
            },
        ],
    },
    RomSet {
        name: "shinobi6",
        parent: Some("shinobi"),
        title: "Shinobi (set 6, System 16B) (unprotected)",
        board: Board::System16B,
        rom_board: RomBoard::B5521,
        has_upd7751: false,
        regions: &[
            Region {
                name: "maincpu",
                size: 0x40000,
                loads: &[
                    Load::Byte16 {
                        file: "epr-11360.a7",
                        offset: 0x0,
                        len: 0x20000,
                        crc: 0xB1F67AB9,
                    },
                    Load::Byte16 {
                        file: "epr-11359.a5",
                        offset: 0x1,
                        len: 0x20000,
                        crc: 0x0F0306E1,
                    },
                ],
            },
            Region {
                name: "tiles",
                size: 0x60000,
                loads: &[
                    Load::Bytes {
                        file: "mpr-11363.a14",
                        offset: 0x0,
                        len: 0x20000,
                        crc: 0x40914168,
                    },
                    Load::Bytes {
                        file: "mpr-11364.a15",
                        offset: 0x20000,
                        len: 0x20000,
                        crc: 0xE63649A4,
                    },
                    Load::Bytes {
                        file: "mpr-11365.a16",
                        offset: 0x40000,
                        len: 0x20000,
                        crc: 0x1EF55D20,
                    },
                ],
            },
            Region {
                name: "sprites",
                size: 0x80000,
                loads: &[
                    Load::Byte16 {
                        file: "mpr-11366.b1",
                        offset: 0x1,
                        len: 0x20000,
                        crc: 0x319EDE73,
                    },
                    Load::Byte16 {
                        file: "mpr-11368.b5",
                        offset: 0x0,
                        len: 0x20000,
                        crc: 0x0377D7CE,
                    },
                    Load::Byte16 {
                        file: "mpr-11367.b2",
                        offset: 0x40001,
                        len: 0x20000,
                        crc: 0x1D06C5C7,
                    },
                    Load::Byte16 {
                        file: "mpr-11369.b6",
                        offset: 0x40000,
                        len: 0x20000,
                        crc: 0xD751D2A2,
                    },
                ],
            },
            Region {
                name: "soundcpu",
                size: 0x50000,
                loads: &[
                    Load::Bytes {
                        file: "epr-11361.a10",
                        offset: 0x0,
                        len: 0x8000,
                        crc: 0x1F47EBCB,
                    },
                    Load::Bytes {
                        file: "mpr-11362.a11",
                        offset: 0x10000,
                        len: 0x20000,
                        crc: 0x256AF749,
                    },
                ],
            },
            Region {
                name: "plds",
                size: 0x100,
                loads: &[Load::Bytes {
                    file: "315-5298.b9",
                    offset: 0x0,
                    len: 0xEB,
                    crc: 0x39B47212,
                }],
            },
        ],
    },
];
