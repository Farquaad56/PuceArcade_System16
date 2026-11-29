#!/usr/bin/env python3
"""Génère tests-data/mcs48/golden.txt à partir du VRAI code MAME (ref/mame-cpu/mcs48.cpp).

Usage : python tools/mcs48_golden.py [--cxx g++] [--trace GRAINE]
Les gestionnaires et la table d'instructions sont extraits tels quels, puis compilés avec un
habillage minimal. Le test crates/s16-mcs48/tests/mame_golden.rs rejoue les mêmes programmes.
"""
import argparse, pathlib, re, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC = (ROOT / "ref/mame-cpu/mcs48.cpp").read_text(encoding="utf-8").replace("\r\n", "\n")

def between(start, end):
    a = SRC.index(start)
    return SRC[a:SRC.index(end, a)]

def function(name):
    m = re.search(r"^[\w:]+[ \t]+mcs48_cpu_device::%s\(.*?^}\n" % name, SRC, re.S | re.M)
    if not m:
        sys.exit("fonction introuvable : " + name)
    return m.group(0)

HELPERS = ["push_pc_psw", "pull_pc_psw", "pull_pc", "execute_add", "execute_addc", "execute_jmp",
           "execute_call", "execute_jcc", "p2_mask", "expander_operation", "check_irqs", "burn_cycles"]

handlers = between("OPHANDLER( illegal )", "    OPCODE TABLES")
handlers = handlers[:handlers.rindex("/****")]
table = re.search(r"const mcs48_cpu_device::mcs48_ophandler mcs48_cpu_device::s_mcs48_opcodes\[256\] =\n\{.*?\n};", SRC, re.S).group(0)
names = re.findall(r"^OPHANDLER\( (\w+) \)", handlers, re.M)
defines = "\n".join(re.findall(r"^#define (?:TIMER_ENABLED|COUNTER_ENABLED|\w+_FLAG|STS_\w+|P2_\w+|\w+_FEATURE|R[0-7])\b.*$", SRC, re.M))

SHIM = r"""
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
typedef uint8_t u8; typedef uint16_t u16; typedef uint32_t u32; typedef uint64_t u64;
%(defines)s
static u64 rng_state, io_hash;
static u32 rnd() { rng_state ^= rng_state << 13; rng_state ^= rng_state >> 7; rng_state ^= rng_state << 17; return u32(rng_state >> 24); }
static void mix(u64 &h, u32 v) { h = (h ^ v) * 0x100000001b3ULL; }
static void io(u32 tag, u32 v) { mix(io_hash, tag); mix(io_hash, v); }
static u8 io_in(u32 tag) { u8 v = u8(rnd()); io(tag, v); return v; }
struct T0Func { bool isnull() const { return true; } void operator()(int) const {} };
static u32 clock() ; 
class mcs48_cpu_device {
public:
	enum expander_op { EXPANDER_OP_READ = 0, EXPANDER_OP_WRITE = 1, EXPANDER_OP_OR = 2, EXPANDER_OP_AND = 3 };
	typedef void (mcs48_cpu_device::*mcs48_ophandler)();
	static const mcs48_ophandler s_mcs48_opcodes[256];
	u16 m_pc = 0, m_prevpc = 0, m_a11 = 0; u8 m_a = 0, m_psw = 0, m_p1 = 0xff, m_p2 = 0xff, m_timer = 0, m_prescaler = 0;
	u8 m_t1_history = 0, m_timecount_enabled = 0, m_sts = 0, m_dbbi = 0, m_dbbo = 0xff, m_feature_mask = I8048_FEATURE;
	bool m_f1 = false, m_irq_state = false, m_irq_polled = false, m_irq_in_progress = false, m_timer_overflow = false;
	bool m_timer_flag = false, m_tirq_enabled = false, m_xirq_enabled = false, m_flags_enabled = false, m_dma_enabled = false;
	int m_icount = 0; u8 ram[64]; u8 rom[1024]; u8 *m_regptr = ram; T0Func m_t0_clk_func;
	u8 program_r(u32 a) { a &= 0xfff; return a < 1024 ? rom[a] : 0; }
	u8 argument_fetch() { u16 a = m_pc; m_pc = ((m_pc + 1) & 0x7ff) | (m_pc & 0x800); return program_r(a); }
	u8 ram_r(u32 a) { return ram[a & 63]; }
	void ram_w(u32 a, u8 v) { ram[a & 63] = v; }
	u8 ext_r(u32 a) { io(10, a); return 0; }
	void ext_w(u32 a, u8 v) { io(11, a); io(11, v); }
	u8 port_r(u32 a) { return io_in(a == 1 ? 1 : 2); }
	void port_w(u32 a, u8 v) { io(a == 1 ? 3 : 4, v); }
	int test_r(u32 a) { return io_in(a == 0 ? 5 : 6) & 1; }
	u8 bus_r() { return io_in(7); }
	void bus_w(u8 v) { io(8, v); }
	void prog_w(int v) { io(9, v); }
	void standard_irq_callback(int, u16) {}
	void logerror(const char *, ...) {}
	void update_regptr() { m_regptr = &ram[(m_psw & B_FLAG) ? 24 : 0]; }
	u32 clock() { return 6000000; }
	%(decls)s
};
"""

MAIN = r"""
int main(int argc, char **argv) {
	int trace = argc > 1 ? atoi(argv[1]) : -1;
	static u8 used[256];
	for (int seed = 0; seed < 2000; seed++) {
		if (trace >= 0 && seed != trace) continue;
		mcs48_cpu_device c;
		rng_state = 0x9e3779b97f4a7c15ULL + u64(seed) * 0x2545f4914f6cdd1dULL; io_hash = 0xcbf29ce484222325ULL;
		for (u8 &b : c.rom) b = u8(rnd());
		// un octet sur quatre : interruptions, retours, banques et timer, trop rares au hasard
		static const u8 biased[12] = { 0x05, 0x86, 0x86, 0x93, 0x93, 0x83, 0xf5, 0x14, 0x25, 0x55, 0x45, 0x16 };
		for (u8 &b : c.rom) { u32 r = rnd(); if ((r & 3) == 0) b = biased[(r >> 2) %% 12]; }
		for (u8 &b : c.ram) b = u8(rnd());
		c.m_a = u8(rnd()); c.m_psw = u8(rnd()) & ~0x08; c.m_timer = u8(rnd()); c.update_regptr();
		u32 start = rnd(); c.m_pc = start & 0x3ff;
		u64 digest = 0xcbf29ce484222325ULL;
		for (int step = 0; step < 400; step++) {
			if ((rnd() & 15) == 0) c.m_irq_state = !c.m_irq_state;
			c.m_icount = 0; c.update_regptr();
			c.check_irqs(); c.m_irq_polled = false; c.m_prevpc = c.m_pc;
			u8 op = c.argument_fetch(); used[op] = 1;
			(c.*c.s_mcs48_opcodes[op])();
			u32 f[] = { c.m_pc, c.m_a, c.m_psw, c.m_f1, c.m_a11, c.m_p1, c.m_p2, c.m_timer, c.m_prescaler,
				u32(c.m_t1_history & 3), c.m_timecount_enabled, c.m_timer_flag, c.m_timer_overflow, c.m_xirq_enabled,
				c.m_tirq_enabled, c.m_irq_in_progress, c.m_irq_polled, u32(-c.m_icount) };
			for (u32 v : f) mix(digest, v);
			for (u8 v : c.ram) mix(digest, v);
			mix(digest, u32(io_hash)); mix(digest, u32(io_hash >> 32));
			if (trace >= 0) { printf("%%d op=%%02x", step, op); for (u32 v : f) printf(" %%x", v); printf("\n"); }
		}
		if (trace < 0) printf("%%016llx\n", (unsigned long long)digest);
	}
	int n = 0; for (u8 u : used) n += u;
	fprintf(stderr, "codes exécutés : %%d / 256\n", n);
}
"""

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cxx", default="g++")
    ap.add_argument("--trace", type=int)
    args = ap.parse_args()
    decls = "".join("void %s();\n\t" % n for n in names + HELPERS if n not in
                    ("execute_add", "execute_addc", "execute_jmp", "execute_call", "execute_jcc", "p2_mask", "expander_operation", "burn_cycles", "push_pc_psw", "pull_pc_psw", "pull_pc", "check_irqs"))
    decls += """void push_pc_psw(); void pull_pc_psw(); void pull_pc(); void execute_add(u8); void execute_addc(u8);
	void execute_jmp(u16); void execute_call(u16); void execute_jcc(bool); u8 p2_mask();
	void expander_operation(expander_op, u8); void check_irqs(); void burn_cycles(int);"""
    shim = SHIM.replace("static u32 clock() ; \n", "") % {"defines": defines, "decls": decls}
    body = "\n".join(function(n) for n in HELPERS)
    prefix = "#define OPHANDLER(_name) void mcs48_cpu_device::_name()\n#define OP(_a) &mcs48_cpu_device::_a\n"
    code = shim + prefix + body + "\n" + handlers + "\n" + table + "\n" + (MAIN % ())
    with tempfile.TemporaryDirectory() as tmp:
        cpp = pathlib.Path(tmp, "g.cpp"); exe = pathlib.Path(tmp, "g.exe")
        cpp.write_text(code, encoding="utf-8")
        subprocess.run([args.cxx, "-O2", "-std=c++17", str(cpp), "-o", str(exe)], check=True)
        cmd = [str(exe)] + ([str(args.trace)] if args.trace is not None else [])
        out = subprocess.run(cmd, check=True, capture_output=True, text=True)
    sys.stderr.write(out.stderr)
    if args.trace is not None:
        sys.stdout.write(out.stdout)
    else:
        (ROOT / "tests-data/mcs48/golden.txt").write_text(out.stdout, encoding="utf-8", newline="\n")

if __name__ == "__main__":
    main()
