#!/usr/bin/env python3
"""Génère crates/s16-cart/src/romsets_data.rs depuis ref/mame-sega (MAME 0.287).
Usage : python tools/gen_romsets.py [--check]"""
import re, sys, pathlib

from gen_fd1094 import generate_fd1094_core
ROOT = pathlib.Path(__file__).resolve().parent.parent
# Sets chargeables : machines SANS chiffrement CPU ni MCU, entrées standard.
# Seuls ceux vérifiés avec les ROMs sont déclarés jouables (supported_games(), game.rs).
SETS = {
    "segas16a.cpp": """shinobi shinobi1d shinobls shinoblb quartet2a afightera alexkidd fantzone
        fantzone1 fantzonepr wb31d wb35d tetrisd tetris3d
        afighter alexkidd1 aliensyn2 aliensynjo wb35 afighterc afighterd aliensyn5 fantzonee
        timescan1
        shinobi1 tetris tetris3 wb31 passsht16a sdi sdia dumpmtmt
        bodyslam quartet quarteta quartet2""".split(),
    "segas16b.cpp": """shinobi5 shinobi2d shinobi6 aliensyn aurail bayroute1 riotcity timescan
        fantzoneta fpointd fpoint1d tetris2d tetris1d dduxd dduxjd altbeast5d altbeastj3d aurail1d
        aurailjd mvpjd cottond cottonud cottonjad cottonjd bayrouted bayroutejd sonicbomd ryukyud
        bulletd eswatj1d goldnaxe3d goldnaxejd passshtd wb34d wb33d wb32d wrestwar2d
        afighterh aliensyn3 aliensynj aurailj aurail1 afighterf afighterg timescan3
        wrestwar1d eswatd eswatud eswatjd goldnaxe1d goldnaxeud mvpd toryumon ultracin
        altbeast5 altbeastj3 altbeastj1 bayroute bayroutej bullet cotton cottonu cottonj cottonja ddux dduxj
        eswat eswatu eswatj eswatj1 fpoint fpoint1 goldnaxeu goldnaxej goldnaxe3 goldnaxe1 mvp mvpj passsht
        ryukyu ryukyua shinobi2 sonicbom tetris2 tetris1 wb34 wb33 wb32 wrestwar2 wrestwar1
        altbeast altbeastj altbeast6
        ddux1 goldnaxe goldnaxe2 tturfu wrestwar tturf wb3
        shinobi3 shinobi4 altbeast2 altbeast4 aliensyn7 cencourt
        passshta passshtj passshtad passshtjd defense sdib sdibl dunkshot dunkshota dunkshoto""".split(),
    "segas18.cpp": """shdancer shdancer1 shdancerj""".split(),
}
# init MAME -> (carte ROM, décodage de tuiles « alternatif »)
INITS_16B = {
    "init_generic_5358_small": ("B5358Small", False),
    "init_generic_5358": ("B5358", False),
    "init_generic_5521": ("B5521", False),
    "init_generic_5704": ("B5704", False),
    "init_generic_5797": ("B5797", False),
    "init_timescan_5358_small": ("B5358Small", True),
    "init_passshtj_5358": ("B5358", False),
    "init_sdi_5358_small": ("B5358Small", False),
    "init_defense_5358_small": ("B5358Small", False),
    "init_dunkshot_5358_small": ("B5358Small", True),
    "init_tturf_5704": ("B5704", False),
    "init_aliensyn7_5358_small": ("B5358Small", False),
    "init_altbeas4_5521": ("B5521", False),
    "init_cencourt_5358": ("B5358", False),
    "init_shinobi3_5358": ("B5358", False),
    "init_shinobi4_5521": ("B5521", False),
    "init_wb3_5704": ("B5704", False),
}
# init MAME System 18 -> (carte ROM, décodage de tuiles « alternatif »)
INITS_18 = {
    "init_generic_shad": ("S18Shadow", False),
}
# init MAME -> i8751 que MAME simule au lieu de l'exécuter
SIMULATIONS = {
    "init_tturf_5704": "ToughTurf", "init_wb3_5704": "WonderBoy3",
    "init_dumpmtmt": "DumpMatsumoto",
}
REGION_ALIAS = {"gfx1": "tiles", "maincpu:key": "key", "soundcpu:key": "key"}
# Régions inutilisées (PAL, échantillons de prototype ; MCU sauf pour un i8751 émulé).
IGNORED_REGIONS = {"plds", "mcu", "samples"}
NUM = lambda s: int(s.strip(), 0)

# sous-chaîne du nom de machine MAME -> protection (68000, ou Z80 son pour mc8123)
PROTECTIONS = (("fd1089a", "Fd1089(Fd1089Kind::A)"), ("fd1089b", "Fd1089(Fd1089Kind::B)"),
               ("fd1094", "Fd1094"), ("i8751", "I8751"),
               ("mc8123", "Mc8123"))

# init MAME -> panneau de commandes (les autres : Standard)
# ports MAME -> panneau, quand l'init est commune
PORT_CONTROLS = {"quartet": "Quartet"}
CONTROLS = {
    "init_passsht16a": "PassingShot16A", "init_passshtj_5358": "PassingShotJ",
    "init_cencourt_5358": "PassingShotJ",
    "init_sdi": "Sdi", "init_sdi_5358_small": "Sdi", "init_defense_5358_small": "Sdi",
    "init_dunkshot_5358_small": "DunkShot",
}

def generate_fd1089_tables():
    """Tables constantes de fd1089.cpp (recopiées par programme)."""
    src = (ROOT / "ref/mame-sega/fd1089.cpp").read_text(encoding="utf-8")
    def block(name):
        return re.search(name + r"\[[^\]]*\]\s*=\s*\{(.*?)\n\};", src, re.S)[1]
    base = re.findall(r"0x[0-9a-fA-F]{2}", block("s_basetable_fd1089"))
    assert len(base) == 256
    out = ["// FICHIER GÉNÉRÉ par tools/gen_romsets.py - ne pas éditer.",
           "// Source : ref/mame-sega/fd1089.cpp (BSD-3-Clause, N. Salmoria, A. Naive, C. MacDonald).", "",
           "#[rustfmt::skip]", "pub const BASE_TABLE: [u8; 256] = ["]
    out += ["    " + " ".join(f"0x{int(v, 16):02X}," for v in base[i:i + 16]) for i in range(0, 256, 16)]
    out += ["];"]
    for rust, name in (("ADDR_PARAMS", "s_addr_params"), ("DATA_PARAMS_A", "s_data_params_a")):
        rows = re.findall(r"\{\s*(0x\w+)\s*,\s*([\d,\s]+?)\s*\}", block(name))
        assert len(rows) == 16
        out += ["", "/// (valeur du XOR, bits sources du bit 7 au bit 0)", "#[rustfmt::skip]",
                f"pub const {rust}: [(u8, [u8; 8]); 16] = ["]
        for xor, bits in rows:
            out.append(f"    (0x{int(xor, 16):02X}, [{', '.join(b.strip() for b in bits.split(','))}]),")
        out += ["];"]
    return "\n".join(out) + "\n"

def strip_comments(text):
    return "\n".join(l.split("//")[0] for l in re.sub(r"/\*.*?\*/", "", text, flags=re.S).split("\n"))

def parse_roms(name, body, with_mcu=False):
    """Régions d'un bloc ROM_START ; toute ligne inconnue arrête la génération."""
    regs, last, skip = [], None, False
    for raw in strip_comments(body).split("\n"):
        line = raw.strip()
        if not line:
            continue
        r = re.match(r'ROM_REGION(?:16_BE)?\(\s*(\w+)\s*,\s*"([\w:]+)"', line)
        if r:
            skip = r[2] in IGNORED_REGIONS and not (with_mcu and r[2] == "mcu")
            if not skip:
                regs.append({"name": REGION_ALIAS.get(r[2], r[2]), "size": NUM(r[1]), "loads": []})
            continue
        if skip:
            continue
        r = re.match(r'(ROM_LOAD16_BYTE|ROM_LOAD)\(\s*"([^"]+)"\s*,\s*(\w+)\s*,\s*(\w+)\s*,\s*(?:BAD_DUMP\s+)?CRC\((\w+)\)', line)
        if r:
            kind = "Byte16" if r[1] == "ROM_LOAD16_BYTE" else "Bytes"
            last = (kind, r[2], NUM(r[3]), NUM(r[4]), int(r[5], 16))
            regs[-1]["loads"].append(last)
            continue
        r = re.match(r"ROM_CONTINUE\(\s*(\w+)\s*,\s*(\w+)\s*\)", line)
        if r:
            regs[-1]["loads"].append(("Continue", NUM(r[1]), NUM(r[2])))
            continue
        r = re.match(r"ROM_RELOAD\(\s*(\w+)\s*,\s*(\w+)\s*\)", line)
        if r and last:
            # même fichier rechargé depuis son début
            regs[-1]["loads"].append((last[0], last[1], NUM(r[1]), NUM(r[2]), last[4]))
            continue
        sys.exit(f"ligne non gérée dans {name} : {line}")
    return regs

def parse(src):
    bodies = {m[1]: m[2] for m in re.finditer(r"^ROM_START\(\s*(\w+)\s*\)(.*?)^ROM_END", src, re.S | re.M)}
    games = {}
    pattern = (r"^GAME\(\s*\d+\s*,\s*(\w+)\s*,\s*(\w+)\s*,\s*(\w+)\s*,\s*(\w+)\s*,\s*\w+\s*,"
               r'\s*(\w+)\s*,\s*(ROT\d+)\s*,\s*"[^"]*"\s*,\s*"([^"]*)"')
    for m in re.finditer(pattern, src, re.M):
        name, parent, machine, ports, init, rot, title = m.groups()
        games[name] = {"parent": None if parent == "0" else parent, "machine": machine,
                       "ports": ports, "init": init, "rot": rot, "title": title}
    return bodies, games

def read_ref(file):
    return (ROOT / "ref/mame-sega" / file).read_text(encoding="utf-8")

def generate():
    out = ["// FICHIER GÉNÉRÉ par tools/gen_romsets.py — ne pas éditer.",
           "// Source : ref/mame-sega/segas16a.cpp, segas16b.cpp et segas18.cpp (MAME 0.287, BSD-3-Clause).",
           "use crate::romset::{",
           "    Controls, Fd1089Kind, Load, McuSim, Protection, Region, RomBoard, RomSet,",
           "};",
           "use s16_common::Board;", "",
           "pub static SETS: &[RomSet] = &["]
    for file, names in SETS.items():
        bodies, games = parse(read_ref(file))
        is_a = file == "segas16a.cpp"
        is_18 = file == "segas18.cpp"
        for name in names:
            game = games[name]
            sim = SIMULATIONS.get(game["init"])
            regions = parse_roms(name, bodies[name], "i8751" in game["machine"] and not sim)
            if is_a:
                board = "System16A"
                rom_board, alt = ("None", False)
            elif is_18:
                board = "System18"
                rom_board, alt = INITS_18[game["init"]]
            else:
                board = "System16B"
                rom_board, alt = INITS_16B[game["init"]]
            mcu = any(r["name"] == "upd7751" for r in regions) and "no7751" not in game["machine"]
            protection = next((rust for mame, rust in PROTECTIONS if mame in game["machine"]), "None")
            if sim:
                protection = f"I8751Sim(McuSim::{sim})"
            par = f'Some("{game["parent"]}"){"" if game["parent"] else ""}' if game["parent"] else "None"
            vertical = game["rot"] == "ROT270"
            out += ["    RomSet {", f'        name: "{name}",', f"        parent: {par},", f'        title: "{game["title"]}",',
                    f"        board: Board::{board},", f"        rom_board: RomBoard::{rom_board},",
                    f"        has_upd7751: {str(mcu).lower()},", f"        alt_tiles: {str(alt).lower()},",
                    f"        vertical: {str(vertical).lower()},", f"        protection: Protection::{protection},",
                    f"        controls: Controls::{PORT_CONTROLS.get(game['ports']) or CONTROLS.get(game['init'], 'Standard')},", "        regions: &["]
            for reg in regions:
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

CATALOG_FILES = (("segas16a.cpp", "S16A"), ("segas16b.cpp", "S16B"), ("segas18.cpp", "S18"))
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

# --- DIP switches : blocs INPUT_PORTS des deux pilotes -------------------------------
def coinage_macros():
    """Macros SEGA_COINAGE_* de segaipt.h : nom -> texte de remplacement."""
    text = strip_comments(read_ref("segaipt.h")).replace("\\\n", " ")
    return {m[1]: m[2] for m in re.finditer(r"#define\s+(SEGA_COINAGE\w+)(?:\(DIPBANK\))?[ \t]+(.*)", text)}

def expand(text, macros):
    for key in sorted(macros, key=len, reverse=True):
        text = re.sub(key + r"(?:\(\s*\w+\s*\))?(?!\w)", lambda _: expand(macros[key], macros), text)
    return text

def label(token):
    token = token.strip()
    d = re.match(r"DEF_STR\(\s*(\w+)\s*\)", token)
    if not d:
        return token.strip('"')
    coin = re.match(r"(\d)C_(\d)C$", d[1])
    if coin:
        c, k = coin[1], coin[2]
        return f"{c} Coin{'s' if c != '1' else ''}/{k} Credit{'s' if k != '1' else ''}"
    return d[1].replace("_", " ")

ARG = r'(DEF_STR\(\s*\w+\s*\)|"(?:[^"\\]|\\.)*"|[^,()]+)'
TOKEN = re.compile(
    r"(?P<inc>PORT_INCLUDE)\(\s*(?P<incn>\w+)\s*\)"
    r'|(?P<port>PORT_START|PORT_MODIFY)\(\s*"(?P<portn>[^"]+)"\s*\)'
    r"|(?P<name>PORT_DIPNAME)\(\s*(?P<mask>\w+)\s*,\s*(?P<def>\w+)\s*,\s*" + ARG.replace("(", "(?P<title>", 1) + r"\s*\)"
    r"|(?P<set>PORT_DIPSETTING)\(\s*(?P<val>\w+)\s*,\s*" + ARG.replace("(", "(?P<text>", 1) + r"\s*\)"
    r"|(?P<unused>PORT_DIPUNUSED_DIPLOC|PORT_DIPUNKNOWN_DIPLOC|PORT_DIPUNUSED|PORT_DIPUNKNOWN)\(\s*(?P<umask>\w+)")

def parse_ports(src, macros):
    blocks = {m[1]: expand(strip_comments(m[2]), macros)
              for m in re.finditer(r"INPUT_PORTS_START\(\s*(\w+)\s*\)(.*?)INPUT_PORTS_END", src, re.S)}
    def build(name):
        ports, port, current = {}, None, None
        for t in TOKEN.finditer(blocks[name]):
            if t["inc"]:
                ports = build(t["incn"])
            elif t["port"]:
                port, current = t["portn"], None
                if t["port"] == "PORT_START" or port not in ports:
                    ports[port] = []
            elif t["name"] or t["unused"]:
                mask = int(t["mask"] or t["umask"], 0)
                ports[port] = [w for w in ports[port] if not w["mask"] & mask]
                current = None
                if t["name"]:
                    current = {"mask": mask, "default": int(t["def"], 0), "name": label(t["title"]), "options": []}
                    ports[port].append(current)
            elif t["set"] and current is not None:
                current["options"].append((int(t["val"], 0), label(t["text"])))
        return ports
    return build

def dip_default(switches):
    value = 0xFF
    for w in switches:
        value = (value & ~w["mask"]) | w["default"]
    return value & 0xFF

def generate_dips():
    out = ["// FICHIER GÉNÉRÉ par tools/gen_romsets.py — ne pas éditer.",
           "// Source : blocs INPUT_PORTS de ref/mame-sega (MAME 0.287, BSD-3-Clause).",
           "use crate::dips::{DipSwitch, GameDips};", "", "pub static GAME_DIPS: &[GameDips] = &["]
    macros = coinage_macros()
    for file, names in SETS.items():
        src = read_ref(file)
        _, games = parse(src)
        build = parse_ports(src, macros)
        is_18 = file == "segas18.cpp"
        for name in names:
            ports = build(games[name]["ports"])
            if is_18:
                # System 18 : banque 1 = COINAGE, banque 2 = DSW (pas DSW1/DSW2)
                banks = [sorted(ports.get(p, []), key=lambda w: w["mask"]) for p in ("COINAGE", "DSW")]
            else:
                banks = [sorted(ports.get(p, []), key=lambda w: w["mask"]) for p in ("DSW1", "DSW2")]
            if not banks[0]:
                sys.exit(f"{name} : DSW1 vide")
            out += ["    GameDips {", f'        name: "{name}",',
                    f"        default1: 0x{dip_default(banks[0]):02X},", f"        default2: 0x{dip_default(banks[1]):02X},"]
            for field, bank in zip(("dsw1", "dsw2"), banks):
                out.append(f"        {field}: &[")
                for w in bank:
                    options = ", ".join(f'(0x{v:02X}, "{t}")' for v, t in w["options"])
                    out.append(f'            DipSwitch {{ name: "{w["name"]}", mask: 0x{w["mask"]:02X}, options: &[{options}] }},')
                out.append("        ],")
            out.append("    },")
    out += ["];", ""]
    return "\n".join(out)

def check(target, text):
    # rustfmt peut reformater : comparaison sans espaces ni virgules finales
    norm = lambda s: re.sub(r",(?=[\}\]\)])", "", re.sub(r"\s+", "", s))
    return target.exists() and norm(target.read_text(encoding="utf-8")) == norm(text)

if __name__ == "__main__":
    folder = ROOT / "crates/s16-cart/src"
    outputs = (("romsets_data.rs", generate()), ("catalog_data.rs", generate_catalog()),
               ("dips_data.rs", generate_dips()),
               ("../../s16-bus/src/fd1089_tables.rs", generate_fd1089_tables()),
               ("../../s16-bus/src/fd1094_core.rs", generate_fd1094_core()))
    for file, text in outputs:
        if "--check" in sys.argv:
            if not check(folder / file, text):
                sys.exit(f"{file} périmé")
        else:
            (folder / file).write_text(text, encoding="utf-8", newline="\n")
            print("écrit", folder / file)
