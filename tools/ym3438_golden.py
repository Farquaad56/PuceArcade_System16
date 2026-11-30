#!/usr/bin/env python3
"""Produit les vecteurs de test du YM3438 (tests-data/ym3438) avec le C++ de ymfm (ref/mame-ymfm).

Usage (Windows, MSVC) : python tools/ym3438_golden.py
Ne PAS régénérer ces vecteurs pour faire passer un test.

Formats :
  <scenario>.w : suite d'écritures de 6 octets : u32 LE (écriture faite AVANT l'échantillon n),
                 u8 port (0 adresse, 1 donnée, 2 adresse haute, 3 donnée haute), u8 valeur.
  <scenario>.o : i16 LE gauche puis droite, un couple par échantillon (valeurs de ym3438::generate).
"""
import pathlib, random, struct, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
REF = ROOT / "ref/mame-ymfm"
OUT = ROOT / "tests-data/ym3438"
WORK = ROOT / "target/ym3438_golden"
VCVARS = r"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"


def between(text, start, end):
    a = text.index(start)
    return text[a:text.index(end, a)]


def build_source():
    head = (REF / "ymfm_opn.h").read_text(encoding="utf-8")
    impl = (REF / "ymfm_opn.cpp").read_text(encoding="utf-8")
    regs_h = "template<bool IsOpnA>\nclass opn_registers_base" + between(
        head, "\nclass opn_registers_base", "using opna_registers").split(
        "class opn_registers_base", 1)[1]
    regs_h += "using opna_registers = opn_registers_base<true>;\n"
    chips_h = between(head, "class ym2612\n", "// ======================> ymf276")
    regs_cpp = between(impl, "template<bool IsOpnA>\nopn_registers_base<IsOpnA>::opn_registers_base()",
                       "//  SSG RESAMPLER")
    regs_cpp = regs_cpp[:regs_cpp.rindex("//****")]
    start = impl.index("ym2612::ym2612(ymfm_interface &intf)")
    chips_cpp = impl[start:impl.index("void ymf276::generate")]
    chips_cpp = chips_cpp[:chips_cpp.rindex("//----")]
    main = r"""
int main(int argc, char **argv) {
    FILE *w = std::fopen(argv[1], "rb");
    FILE *o = std::fopen(argv[2], "wb");
    long total = std::atol(argv[3]);
    ymfm::ymfm_interface intf;
    ymfm::ym3438 chip(intf);
    chip.reset();
    unsigned char rec[6];
    bool more = std::fread(rec, 1, 6, w) == 6;
    for (long n = 0; n < total; n++) {
        while (more && long(rec[0] | (rec[1] << 8) | (rec[2] << 16) | (rec[3] << 24)) <= n) {
            chip.write(rec[4], rec[5]);
            more = std::fread(rec, 1, 6, w) == 6;
        }
        ymfm::ym3438::output_data out;
        chip.generate(&out, 1);
        for (int c = 0; c < 2; c++) {
            int v = out.data[c];
            v = v < -32768 ? -32768 : (v > 32767 ? 32767 : v);
            std::fputc(v & 0xff, o);
            std::fputc((v >> 8) & 0xff, o);
        }
    }
    std::fclose(w);
    std::fclose(o);
    return 0;
}
"""
    return ('#include <cstdlib>\n#include "ymfm.h"\n#include "ymfm_fm.h"\n#include "ymfm_fm.ipp"\n'
            "namespace ymfm {\n" + regs_h + chips_h + regs_cpp + chips_cpp + "}\n" + main)


class Script:
    def __init__(self):
        self.ops = []
        self.at = 0

    def reg(self, reg, value, high=False):
        port = 2 if high else 0
        self.ops.append((self.at, port, reg))
        self.ops.append((self.at, port + 1, value & 0xFF))

    def channel(self, ch, algo, feedback, pan=0xC0, lfo=0):
        high, c = ch >= 3, ch % 3
        self.reg(0xB0 + c, (feedback << 3) | algo, high)
        self.reg(0xB4 + c, pan | lfo, high)

    def operator(self, ch, op, tl, mul=1, dt=0, ar=0x1F, dr=5, sr=2, rr=7, sl=2, am=0, ssg=0):
        high, o = ch >= 3, ch % 3 + 4 * op
        for base, value in ((0x30, (dt << 4) | mul), (0x40, tl), (0x50, ar), (0x60, (am << 7) | dr),
                            (0x70, sr), (0x80, (sl << 4) | rr), (0x90, ssg)):
            self.reg(base + o, value, high)

    def freq(self, ch, block, fnum):
        high, c = ch >= 3, ch % 3
        self.reg(0xA4 + c, (block << 3) | (fnum >> 8), high)
        self.reg(0xA0 + c, fnum & 0xFF, high)

    def key(self, ch, ops=0xF):
        self.reg(0x28, (ops << 4) | (ch % 3) | (4 if ch >= 3 else 0))

    def voice(self, ch, algo, feedback, block, fnum, tl=0x20, **kw):
        self.channel(ch, algo, feedback)
        for op in range(4):
            self.operator(ch, op, tl if op < 3 else 8, mul=1 + op, **kw)
        self.freq(ch, block, fnum)

    def data(self):
        return b"".join(struct.pack("<IBB", *op) for op in self.ops)


def algo7():
    s = Script()
    s.voice(0, 7, 0, 4, 0x269)
    s.key(0)
    return s, 4000


def algo4_keyoff():
    s = Script()
    s.voice(1, 4, 5, 4, 0x28E)
    s.channel(1, 4, 5, pan=0x80)
    s.key(1)
    s.at = 2000
    s.key(1, 0)
    return s, 4000


def six_channels():
    s = Script()
    for ch in range(6):
        s.voice(ch, ch, ch, 3 + ch % 3, 0x200 + 0x55 * ch, tl=0x18 + ch, dt=ch % 8)
        s.channel(ch, ch, ch, pan=(0xC0, 0x80, 0x40)[ch % 3])
        s.key(ch)
    s.at = 3000
    for ch in range(0, 6, 2):
        s.key(ch, 0)
    return s, 6000


def lfo():
    s = Script()
    s.reg(0x22, 0x0F)
    for ch in (0, 4):
        s.voice(ch, 5, 3, 4, 0x2A0, am=1)
        s.channel(ch, 5, 3, lfo=0x37)
        s.key(ch)
    s.at = 4000
    s.reg(0x22, 0x08)
    return s, 8000


def ssg_eg():
    s = Script()
    for ch in range(6):
        s.voice(ch, 7, 0, 4, 0x200 + 0x40 * ch, dr=0x14, sr=0x0C, rr=6, ssg=8 + ch)
        s.key(ch)
    s.at = 4000
    for ch in range(2):
        for op in range(4):
            s.operator(ch, op, 0x10, dr=0x18, sr=0x10, ssg=14 + ch)
        s.key(ch, 0)
    s.at = 4100
    for ch in range(2):
        s.key(ch)
    return s, 9000


def ch3_and_dac():
    s = Script()
    s.voice(2, 4, 2, 4, 0x269)
    s.reg(0x27, 0x40)
    for reg, value in ((0xAC, 0x22), (0xA8, 0x40), (0xAD, 0x23), (0xA9, 0x80),
                       (0xAE, 0x1A), (0xAA, 0xC0)):
        s.reg(reg, value)
    s.freq(2, 4, 0x300)
    s.key(2)
    s.voice(5, 7, 0, 4, 0x250)
    s.key(5)
    s.at = 1500
    s.reg(0x2B, 0x80)
    for i in range(600):
        s.at = 1500 + i * 4
        s.reg(0x2A, (i * 7) & 0xFF)
    s.at = 4200
    s.reg(0x2B, 0x00)
    s.reg(0x27, 0x00)
    return s, 5000


def fuzz(seed):
    rng = random.Random(seed)
    s = Script()
    for ch in range(6):
        s.voice(ch, rng.randrange(8), rng.randrange(8), rng.randrange(2, 6), rng.randrange(0x800))
    regs = [0x22, 0x28, 0x2A, 0x2B] + list(range(0x30, 0xA0)) + [
        0xA0, 0xA1, 0xA2, 0xA4, 0xA5, 0xA6, 0xA8, 0xA9, 0xAA, 0xAC, 0xAD, 0xAE,
        0xB0, 0xB1, 0xB2, 0xB4, 0xB5, 0xB6]
    for n in range(0, 20000, 7):
        s.at = n
        if rng.random() < 0.35:
            s.reg(0x28, rng.randrange(256))
            continue
        reg = rng.choice(regs)
        value = rng.randrange(256)
        high = rng.random() < 0.5 and reg >= 0x30
        s.reg(reg, value, high)
        if rng.random() < 0.03:
            s.reg(0x27, rng.choice((0x00, 0x40, 0x80)))
    return s, 20000


SCENARIOS = {"algo7": algo7, "algo4_keyoff": algo4_keyoff, "six_channels": six_channels, "lfo": lfo,
             "ssg_eg": ssg_eg, "ch3_dac": ch3_and_dac,
             "fuzz1": lambda: fuzz(1), "fuzz2": lambda: fuzz(2)}


def main():
    WORK.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    for name in ("ymfm.h", "ymfm_fm.h", "ymfm_fm.ipp"):
        (WORK / name).write_text((REF / name).read_text(encoding="utf-8"), encoding="utf-8")
    (WORK / "oracle.cpp").write_text(build_source(), encoding="utf-8")
    (WORK / "build.bat").write_text(f'@call "{VCVARS}" >nul\r\n@cl /nologo /EHsc /std:c++17 /O2 /I. oracle.cpp\r\n',
                                    encoding="ascii")
    r = subprocess.run(["cmd", "/c", "build.bat"], cwd=WORK, capture_output=True, text=True, errors="replace")
    if r.returncode:
        sys.exit(r.stdout[-6000:] + r.stderr[-2000:])
    for name, make in SCENARIOS.items():
        script, samples = make()
        writes, output = OUT / f"{name}.w", OUT / f"{name}.o"
        writes.write_bytes(script.data())
        subprocess.run([str(WORK / "oracle.exe"), str(writes), str(output), str(samples)], check=True)
        pcm = struct.unpack(f"<{samples * 2}h", output.read_bytes())
        loud = sum(1 for v in pcm if v)
        print(f"{name:14} {samples:6} échantillons, {loud} non nuls, crête {max(map(abs, pcm))}")


if __name__ == "__main__":
    main()
