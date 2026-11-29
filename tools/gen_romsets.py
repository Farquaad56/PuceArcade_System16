#!/usr/bin/env python3
"""Génère crates/s16-cart/src/romsets_data.rs depuis ref/mame-sega (MAME 0.287).
Usage : python tools/gen_romsets.py [--check]"""
import re, sys, pathlib
ROOT = pathlib.Path(__file__).resolve().parent.parent
# Sets pris en charge (machines SANS chiffrement ni MCU). nom -> (fichier source, carte ROM, 7751)
SETS = {
    "shinobi":   ("segas16a.cpp", "None", True),
    "shinobi1d": ("segas16a.cpp", "None", True),
    "shinobi5":  ("segas16b.cpp", "B5358", False),
    "shinobi2d": ("segas16b.cpp", "B5358", False),
    "shinobi6":  ("segas16b.cpp", "B5521", False),
}
REGION_ALIAS = {"gfx1": "tiles"}
NUM = lambda s: int(s.strip(), 0)

def parse(src):
    sets = {}
    for m in re.finditer(r"^ROM_START\(\s*(\w+)\s*\)(.*?)^ROM_END", src, re.S | re.M):
        regs = []
        for raw in m[2].split("\n"):
            line = raw.split("//")[0].strip()
            if not line:
                continue
            r = re.match(r'ROM_REGION(?:16_BE)?\(\s*(\w+)\s*,\s*"(\w+)"', line)
            if r:
                regs.append({"name": REGION_ALIAS.get(r[2], r[2]), "size": NUM(r[1]), "loads": []})
                continue
            r = re.match(r'(ROM_LOAD16_BYTE|ROM_LOAD)\(\s*"([^"]+)"\s*,\s*(\w+)\s*,\s*(\w+)\s*,\s*CRC\((\w+)\)', line)
            if r:
                kind = "Byte16" if r[1] == "ROM_LOAD16_BYTE" else "Bytes"
                regs[-1]["loads"].append((kind, r[2], NUM(r[3]), NUM(r[4]), int(r[5], 16)))
                continue
            r = re.match(r"ROM_CONTINUE\(\s*(\w+)\s*,\s*(\w+)\s*\)", line)
            if r:
                regs[-1]["loads"].append(("Continue", NUM(r[1]), NUM(r[2])))
                continue
            regs.append({"unknown": line}) if False else None
            if m[1] in SETS:
                sys.exit(f"ligne non gérée dans {m[1]} : {line}")
        sets[m[1]] = regs
    games = {}
    for m in re.finditer(r'^GAME\(\s*\d+,\s*(\w+),\s*(\w+),(?:[^,"]+,){5}\s*"[^"]*",\s*"([^"]*)"', src, re.M):
        games[m[1]] = (None if m[2] == "0" else m[2], m[3])
    return sets, games

def generate():
    cache = {}
    out = ["// FICHIER GÉNÉRÉ par tools/gen_romsets.py — ne pas éditer.",
           "// Source : ref/mame-sega/segas16a.cpp et segas16b.cpp (MAME 0.287, BSD-3-Clause).",
           "use crate::romset::{Load, Region, RomBoard, RomSet};", "use s16_common::Board;", "",
           "pub static SETS: &[RomSet] = &["]
    for name, (file, rb, mcu) in SETS.items():
        if file not in cache:
            cache[file] = parse((ROOT / "ref/mame-sega" / file).read_text(encoding="utf-8"))
        sets, games = cache[file]
        parent, title = games[name]
        board = "System16A" if file == "segas16a.cpp" else "System16B"
        par = f'Some("{parent}")' if parent else "None"
        out += ["    RomSet {", f'        name: "{name}",', f"        parent: {par},", f'        title: "{title}",',
                f"        board: Board::{board},", f"        rom_board: RomBoard::{rb},", f"        has_upd7751: {str(mcu).lower()},",
                "        regions: &["]
        for reg in sets[name]:
            out += ["            Region {", f'                name: "{reg["name"]}",', f'                size: 0x{reg["size"]:X},', "                loads: &["]
            for ld in reg["loads"]:
                if ld[0] == "Continue":
                    out.append(f"                    Load::Continue {{ offset: 0x{ld[1]:X}, len: 0x{ld[2]:X} }},")
                else:
                    out.append(f'                    Load::{ld[0]} {{ file: "{ld[1]}", offset: 0x{ld[2]:X}, len: 0x{ld[3]:X}, crc: 0x{ld[4]:08X} }},')
            out += ["                ],", "            },"]
        out += ["        ],", "    },"]
    out += ["];", ""]
    return "\n".join(out)

CATALOG_FILES = (("segas16a.cpp", "S16A"), ("segas16b.cpp", "S16B"))
STR = r'"((?:[^"\\]|\\.)*)"'
GAME_LINE = re.compile(r"^GAME\(\s*[\d?]+\s*,\s*(\w+)\s*,\s*(\w+)\s*,\s*(\w+)\s*,[^\"]*" + STR + r"\s*,\s*" + STR, re.M)

def generate_catalog():
    """Toutes les lignes GAME des deux pilotes (jeux jouables ou non)."""
    out = ["// FICHIER GÉNÉRÉ par tools/gen_romsets.py — ne pas éditer.",
           "// Source : ref/mame-sega/segas16a.cpp et segas16b.cpp (MAME 0.287, BSD-3-Clause).",
           "use crate::catalog::{CatalogGame, CatalogSystem};", "",
           "pub static GAMES: &[CatalogGame] = &["]
    for file, system in CATALOG_FILES:
        src = (ROOT / "ref/mame-sega" / file).read_text(encoding="utf-8")
        found = GAME_LINE.findall(src)
        expected = len(re.findall(r"^GAME\(", src, re.M))
        if len(found) != expected:
            sys.exit(f"{file} : {len(found)} lignes GAME lues sur {expected}")
        for name, parent, machine, maker, title in found:
            sys16 = "S16C" if machine.startswith("system16c") else system
            par = "None" if parent == "0" else f'Some("{parent}")'
            out.append(f'    CatalogGame {{ name: "{name}", parent: {par}, title: "{title}", maker: "{maker}", system: CatalogSystem::{sys16} }},')
    out += ["];", ""]
    return "\n".join(out)

def check(target, text):
    # rustfmt peut reformater : comparaison sans espaces ni virgules finales
    norm = lambda s: re.sub(r",(?=[\}\]\)])", "", re.sub(r"\s+", "", s))
    return target.exists() and norm(target.read_text(encoding="utf-8")) == norm(text)

if __name__ == "__main__":
    target = ROOT / "crates/s16-cart/src/romsets_data.rs"
    catalog_target = ROOT / "crates/s16-cart/src/catalog_data.rs"
    text = generate()
    catalog_text = generate_catalog()
    if "--check" in sys.argv:
        if not check(target, text):
            sys.exit("romsets_data.rs périmé")
        sys.exit(0 if check(catalog_target, catalog_text) else "catalog_data.rs périmé")
    for path, content in ((target, text), (catalog_target, catalog_text)):
        path.write_text(content, encoding="utf-8", newline="\n")
        print("écrit", path)
