#!/usr/bin/env python3
"""Traduit en Rust decrypt_one et la liste des instructions bloquées de ref/mame-sega/fd1094.cpp.

La traduction est volontairement stricte : toute ligne non reconnue arrête le script.
Appelé par gen_romsets.py (écriture et --check).
"""
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent.parent

def expr(text):
    text = re.sub(r"BIT\((\w+),\s*(\d+)\)", r"bit(\1, \2)", text)
    return text.replace("1^bit", "1 ^ bit")

def condition(c):
    """Condition C -> booléen Rust."""
    c = c.strip()
    if c == "true":
        return None
    if re.fullmatch(r"!\w+", c):
        return f"{c[1:]} == 0"
    if re.fullmatch(r"\w+", c):
        return f"{c} != 0"
    if re.fullmatch(r"~val & 0x[0-9a-f]+", c):
        return f"!val & {c.split('& ')[1]} != 0"
    if re.fullmatch(r"(val|state|address) & 0x[0-9a-f]+", c):
        return f"{c} != 0"
    if re.fullmatch(r"\(val & 0x\w+\) == 0x\w+", c):
        return c
    raise SystemExit(f"condition non reconnue : {c!r}")

def split_if(line):
    """'if (a) if (b) stmt;' -> ([a, b], 'stmt;')."""
    conds = []
    while line.startswith("if"):
        start = line.index("(")
        depth = 0
        for i in range(start, len(line)):
            depth += {"(": 1, ")": -1}.get(line[i], 0)
            if depth == 0:
                break
        conds.append(line[start + 1:i])
        line = line[i + 1:].strip()
    return conds, line

def statement(s):
    s = s.strip().rstrip(";").strip()
    m = re.fullmatch(r"uint8_t (\w+)\s*=\s*(.+)", s)
    if m:
        return f"let {m[1]}: u8 = {expr(m[2])};"
    m = re.fullmatch(r"val = bitswap<16>\(val,(.+)\)", s)
    if m:
        bits = [int(b) for b in m[1].split(",")]
        assert sorted(bits) == list(range(16)), bits
        return f"val = swap16(val, [{', '.join(map(str, bits))}]);"
    if re.fullmatch(r"(val|gkey\d) \^= 0x[0-9a-fA-F]+", s):
        return s + ";"
    raise SystemExit(f"instruction non reconnue : {s!r}")

def translate(body):
    out = []
    for raw in body.split("\n"):
        line = re.sub(r"//.*", "", raw).strip()
        if not line:
            continue
        if line in ("{", "}"):
            if line == "}":
                out.append("}")
            continue
        if line.startswith("if"):
            conds, rest = split_if(line)
            rust = " && ".join(filter(None, (condition(c) for c in conds))) or "true"
            if not rest:                       # bloc : l'accolade suit à la ligne
                out.append(f"if {rust} {{")
            else:
                out.append(f"if {rust} {{ {statement(rest)} }}")
            continue
        out.append(statement(line))
    return out

def cut(src, start, end):
    a = src.index(start)
    return src[a:src.index(end, a)]

def generate_fd1094_core():
    src = (ROOT / "ref/mame-sega/fd1094.cpp").read_text(encoding="utf-8").replace("\r\n", "\n")
    fn = cut(src, "uint16_t fd1094_device::decrypt_one(", "// mask out opcodes doing PC-relative")
    globals_part = cut(fn, "if (state & 0x0001)", "// for address xx0000")
    bits_part = cut(fn, "uint8_t global_xor0", "if (val & 0x8000)")
    shuffle = fn[fn.index("if (val & 0x8000)"):]
    # le choix de la clé et le cas des vecteurs sont écrits à la main : on vérifie qu'ils n'ont pas changé
    fixed = re.sub(r"\s+|//.*", "", cut(fn, "uint8_t mainkey;", "uint8_t global_xor0"))
    expected = ("uint8_tmainkey;if((address&0x0ffc)==0&&address>=4)mainkey=main_key[(address&0x1fff)|0x1000];"
                "elsemainkey=main_key[address&0x1fff];uint8_tkey_F;if(address&0x1000)key_F=BIT(mainkey,7);"
                "elsekey_F=BIT(mainkey,6);if(vector_fetch){if(address<=3)gkey3=0x00;if(address<=2)gkey2=0x00;"
                "if(address<=1)gkey1=0x00;if(address<=1)key_F=0;}")
    got = re.sub(r"\s+", "", re.sub(r"//.*", "", cut(fn, "uint8_t mainkey;", "uint8_t global_xor0")))
    assert got == expected, got

    masked = cut(src, "fd1094_device::s_masked_opcodes[] =", "};")
    opcodes = [int(v, 16) for v in re.findall(r"0x[0-9a-f]{4}", masked)]

    out = ["// FICHIER GÉNÉRÉ par tools/gen_fd1094.py - ne pas éditer.",
           "// Source : ref/mame-sega/fd1094.cpp (BSD-3-Clause, N. Salmoria, A. Naive, C. MacDonald).", "",
           "fn bit(v: u8, n: u8) -> u8 {", "    (v >> n) & 1", "}", "",
           "/// `bitswap<16>` de MAME : bits sources du bit 15 au bit 0 du résultat.",
           "fn swap16(v: u16, from: [u8; 16]) -> u16 {",
           "    from.iter().fold(0, |r, &n| (r << 1) | ((v >> n) & 1))", "}", "",
           "/// Instructions que la puce refuse (adressage relatif au PC) : remplacées par 0xFFFF.",
           f"pub const MASKED_OPCODES: [u16; {len(opcodes)}] = ["]
    out += ["    " + " ".join(f"0x{v:04X}," for v in opcodes[i:i + 12]) for i in range(0, len(opcodes), 12)]
    out += ["];", "",
            "/// Résultat avant masquage et indice de la table de masquage (`key_F`).",
            "/// `address` est l'adresse en mots ; `key` fait au moins 0x2000 octets.",
            "#[allow(clippy::all, unused_parens)]",
            "pub fn decrypt_word(address: u32, mut val: u16, key: &[u8], state: u8, vector_fetch: bool) -> (u16, u8) {",
            "let mut gkey1 = key[1];", "let mut gkey2 = key[2];", "let mut gkey3 = key[3];"]
    out += translate(globals_part)
    out += ["let a = address as usize;",
            "let mainkey = if (a & 0x0FFC) == 0 && a >= 4 { key[(a & 0x1FFF) | 0x1000] } else { key[a & 0x1FFF] };",
            "let mut key_f = bit(mainkey, if a & 0x1000 != 0 { 7 } else { 6 });",
            "if vector_fetch {", "if a <= 3 { gkey3 = 0x00; }", "if a <= 2 { gkey2 = 0x00; }",
            "if a <= 1 { gkey1 = 0x00; }", "if a <= 1 { key_f = 0; }", "}"]
    out += translate(bits_part)
    out += translate(shuffle.rstrip().rstrip("{}"))
    out += ["(val, key_f)", "}", ""]
    return "\n".join(out)

if __name__ == "__main__":
    print(generate_fd1094_core())
