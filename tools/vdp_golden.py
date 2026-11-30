#!/usr/bin/env python3
"""Produit les images de référence du VDP 315-5313 (tests-data/vdp) avec le C++ de MAME.

Les fonctions de rendu de ref/mame-video/315_5313.cpp sont compilées telles quelles.
Usage (Windows, MSVC) : python tools/vdp_golden.py
Ne PAS régénérer ces images pour faire passer un test.

Formats (mots en gros-boutiste) :
  <nom>.in  : 32 octets de registres, 64 mots VSRAM, 0x8000 mots VRAM,
              0x200 mots de cache de la table des sprites.
  <nom>.out : 224 lignes de 320 octets : couleur 1..63 du pixel VDP visible, 0 = transparent
              (fond, ou couleur dont les 4 bits bas sont nuls).
"""
import pathlib, random, re, struct, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC = ROOT / "ref/mame-video/315_5313.cpp"
OUT = ROOT / "tests-data/vdp"
WORK = ROOT / "target/vdp_golden"
VCVARS = r"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"

SHIM = r"""
#include <cstdint>
#include <cstdio>
#include <cstring>
typedef uint8_t u8; typedef uint16_t u16; typedef uint32_t u32;
static u8 regs[0x40]; static u16 vsram[0x40]; static u16 vram[0x8000]; static u16 sat[0x200];
static u8 sprline[1024]; static u8 hiline[320]; static u32 vline[320];
struct gfx_element {
    u8 pix[2048 * 64];
    int width() const { return 8; }
    int height() const { return 8; }
    int rowbytes() const { return 8; }
    u32 elements() const { return 2048; }
    const u8 *get_data(u32 code) const { return &pix[code * 64]; }
    void decode() {
        for (int t = 0; t < 2048; t++)
            for (int y = 0; y < 8; y++)
                for (int x = 0; x < 8; x++)
                    pix[t * 64 + y * 8 + x] = (vram[t * 16 + y * 2 + x / 4] >> (12 - 4 * (x % 4))) & 15;
    }
};
static gfx_element the_gfx;
struct nametable_t { gfx_element *gfx; const u8 *addr; int xflip, yflip, colour, pri; };
struct device {
    u8 *m_regs = regs; u16 *m_vsram = vsram; u16 *m_vram = vram;
    u16 *m_internal_sprite_attribute_table = sat;
    u8 *m_sprite_renderline = sprline; u8 *m_highpri_renderline = hiline; u32 *m_video_renderline = vline;
    int m_imode = 0, m_sprite_collision = 0, m_lcm_scaling = 0;
    unsigned hres[4] = { 256, 256, 320, 320 };
    gfx_element *gfx(int) { return &the_gfx; }
    u8 get_hres() { return (((m_regs[0x0c] & 0x80) >> 7) | ((m_regs[0x0c] & 0x01) << 1)) & 3; }
    void render_spriteline_to_spritebuffer(int scanline);
    void get_vcolumn_tilebase(int &vcolumn, int &tile_base, u16 base, int vscroll, int scanline, int vsize, int hsize, int hcolumn);
    void get_window_tilebase(int &tile_base, u16 base, int vcolumn, int window_hsize, int hcolumn);
    void get_nametable(gfx_element *tile_gfx, u16 tile_base, nametable_t &tile, int vcolumn);
    void draw_tile(nametable_t tile, int start, int end, int &dpos, bool is_fg);
    void render_videoline_to_videobuffer(int scanline);
};
#define osd_printf_debug(...) ((void)0)
#define logerror(...) ((void)0)
"""

MAIN = r"""
static bool words(FILE *f, u16 *dst, int n) {
    for (int i = 0; i < n; i++) {
        int h = std::fgetc(f), l = std::fgetc(f);
        if (l < 0) return false;
        dst[i] = u16((h << 8) | l);
    }
    return true;
}
int main(int argc, char **argv) {
    FILE *in = std::fopen(argv[1], "rb");
    if (std::fread(regs, 1, 32, in) != 32 || !words(in, vsram, 64) || !words(in, vram, 0x8000) || !words(in, sat, 0x200))
        return 1;
    std::fclose(in);
    the_gfx.decode();
    FILE *out = std::fopen(argv[2], "wb");
    device d;
    for (int line = 0; line < 224; line++) {
        d.render_spriteline_to_spritebuffer(line);
        d.render_videoline_to_videobuffer(line);
        for (int x = 0; x < 320; x++) {
            u32 dat = vline[x];
            u8 c = (dat & 0x20000) ? 0 : u8(dat & 0x3f);
            std::fputc((c & 0x0f) ? c : 0, out);
        }
    }
    std::fclose(out);
    return 0;
}
"""


def build_source():
    text = SRC.read_text(encoding="utf-8")
    defines = "\n".join(l for l in text.splitlines()
                        if re.match(r"#define (MEGADRIV_VDP_VRAM|MEGADRIVE_REG)", l))
    a = text.index("void sega315_5313_device::render_spriteline_to_spritebuffer")
    b = text.index("/* This converts our render buffer to real screen colours */")
    body = text[a:b].replace("sega315_5313_device::", "device::")
    body = body.replace("inline void device::draw_tile", "void device::draw_tile")
    body = body.replace("inline void draw_tile", "void device::draw_tile")
    body = re.sub(r"\.get\(\)", "", body)
    return SHIM + defines + "\n" + body + MAIN


class Scene:
    """VRAM : tuiles 0x0000-0x7FFF ; plan A 0xC000 ; plan B 0xE000 ; fenêtre 0xB000 ;
    sprites 0xF800 ; défilement horizontal 0xFC00."""

    def __init__(self, seed):
        self.rng = random.Random(seed)
        self.regs = [0] * 32
        for reg, value in ((0x00, 0x04), (0x01, 0x44), (0x02, 0x30), (0x03, 0x2C), (0x04, 0x07),
                           (0x05, 0x7C), (0x07, 0x00), (0x0C, 0x81), (0x0D, 0x3F), (0x0F, 0x02),
                           (0x10, 0x01)):
            self.regs[reg] = value
        self.vsram = [0] * 64
        self.vram = [0] * 0x8000
        self.sat = [0] * 0x200
        for tile in range(1, 256):
            for word in range(16):
                nibbles = [self.rng.choice((0, 0, 1, 2, 3, 5, 9, 14, 15)) for _ in range(4)]
                self.vram[tile * 16 + word] = sum(v << (12 - 4 * i) for i, v in enumerate(nibbles))

    def plane(self, address, cells, priority=True):
        for i in range(cells):
            entry = self.rng.randrange(0, 256) | (self.rng.randrange(16) << 11)
            if not priority:
                entry &= 0x7FFF
            self.vram[address // 2 + i] = entry

    def scrolls(self):
        for i in range(0x200):
            self.vram[0xFC00 // 2 + i] = self.rng.randrange(0x400)
        self.vsram = [self.rng.randrange(0x400) for _ in range(64)]

    def sprites(self, count, specials=False):
        for i in range(count):
            y = self.rng.randrange(100, 360)
            size = self.rng.randrange(16)
            link = (i + 1) % count
            colour = self.rng.randrange(4)
            tile = self.rng.randrange(1, 240)
            attr = tile | (colour << 13) | (self.rng.randrange(4) << 11) | (self.rng.randrange(2) << 15)
            if specials and i % 3 == 0:
                attr |= 3 << 13
            x = self.rng.randrange(100, 460)
            words = (y, (size << 8) | link, attr, x)
            for k, word in enumerate(words):
                self.sat[i * 4 + k] = word
                self.vram[0xF800 // 2 + i * 4 + k] = word

    def data(self):
        return bytes(self.regs) + b"".join(struct.pack(f">{len(v)}H", *v)
                                           for v in (self.vsram, self.vram, self.sat))


def scenarios():
    out = {}

    def new(name, seed):
        out[name] = Scene(seed)
        return out[name]

    s = new("b_plain", 1); s.plane(0xE000, 64 * 32, priority=False)
    s = new("b_scroll", 2); s.plane(0xE000, 64 * 32); s.scrolls(); s.regs[0x0B] = 0x07; s.regs[0x07] = 0x11
    s = new("b_cell", 3); s.plane(0xE000, 32 * 64); s.scrolls(); s.regs[0x0B] = 0x02; s.regs[0x10] = 0x10
    s = new("a_scroll", 4); s.plane(0xC000, 64 * 32); s.scrolls(); s.regs[0x0B] = 0x07
    s = new("a_window", 5); s.plane(0xC000, 64 * 32); s.plane(0xB000, 64 * 32); s.scrolls()
    s.regs[0x0B] = 0x03; s.regs[0x11] = 0x06; s.regs[0x12] = 0x04
    s = new("a_window_right", 6); s.plane(0xC000, 64 * 64); s.plane(0xB000, 64 * 32); s.scrolls()
    s.regs[0x10] = 0x11; s.regs[0x11] = 0x8A; s.regs[0x12] = 0x94
    s = new("spr_basic", 7); s.sprites(20)
    s = new("spr_many", 8); s.sprites(80)
    s = new("mix_all", 9); s.plane(0xC000, 64 * 32); s.plane(0xE000, 64 * 32); s.scrolls(); s.sprites(40)
    s.regs[0x0B] = 0x07
    s = new("mix_shadow", 10); s.plane(0xC000, 64 * 32); s.plane(0xE000, 64 * 32); s.scrolls()
    s.sprites(40, specials=True); s.regs[0x0C] = 0x89
    s = new("mode32", 11); s.plane(0xC000, 64 * 32); s.plane(0xE000, 64 * 32); s.scrolls(); s.sprites(30)
    s.regs[0x0C] = 0x00; s.regs[0x10] = 0x01
    return out


def main():
    WORK.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    (WORK / "oracle.cpp").write_text(build_source(), encoding="utf-8")
    (WORK / "build.bat").write_text(f'@call "{VCVARS}" >nul\r\n@cl /nologo /EHsc /std:c++17 /O2 oracle.cpp\r\n',
                                    encoding="ascii")
    r = subprocess.run(["cmd", "/c", "build.bat"], cwd=WORK, capture_output=True, text=True, errors="replace")
    if r.returncode:
        sys.exit(r.stdout[-6000:] + r.stderr[-2000:])
    for name, scene in scenarios().items():
        source, image = OUT / f"{name}.in", OUT / f"{name}.out"
        source.write_bytes(scene.data())
        subprocess.run([str(WORK / "oracle.exe"), str(source), str(image)], check=True)
        pixels = image.read_bytes()
        visible = sum(1 for v in pixels if v)
        print(f"{name:15} {len(pixels)} octets, {visible} pixels visibles, {len(set(pixels))} couleurs")


if __name__ == "__main__":
    main()
