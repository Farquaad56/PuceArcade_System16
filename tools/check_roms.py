#!/usr/bin/env python3
"""Vérifie que les ROMs nécessaires sont présentes (recherche par CRC-32, comme le chargeur).
Usage : python tools/check_roms.py [dossier_roms] [--list]"""
import re, sys, zipfile, zlib, pathlib
ROOT = pathlib.Path(__file__).resolve().parent.parent

def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    roms = pathlib.Path(args[0]) if args else ROOT / "roms"
    data = (ROOT / "crates/s16-cart/src/romsets_data.rs").read_text(encoding="utf-8")
    have = {}
    for p in sorted(roms.rglob("*")):
        if p.suffix.lower() == ".zip":
            for i in zipfile.ZipFile(p).infolist():
                have.setdefault(i.CRC, f"{p.name}:{i.filename}")
        elif p.is_file():
            have.setdefault(zlib.crc32(p.read_bytes()), str(p.relative_to(roms)))
    bad = 0
    for block in re.split(r"\n    RomSet \{", data)[1:]:
        name = re.search(r'name: "(\w+)"', block)[1]
        files = re.findall(r'file:\s*"([^"]+)".*?crc:\s*0x([0-9A-Fa-f]+)', block, re.S)
        missing = [(f, c) for f, c in files if int(c, 16) not in have]
        bad += bool(missing)
        print(f"{name:10s} {len(files) - len(missing):2d}/{len(files):2d} {'OK' if not missing else 'INCOMPLET'}")
        for f, c in files:
            if "--list" in sys.argv or int(c, 16) not in have:
                print(f"    {f:18s} CRC {c.lower()} -> {have.get(int(c, 16), 'ABSENT')}")
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
