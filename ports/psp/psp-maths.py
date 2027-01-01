"""Repairs the maths symbols of the `psp` crate that give other values than a PC:
`psp-maths.py <crate copy>`.

The crate's `truncf` runs `cvt.w.s` and hands back the integer word as a float, and its `fmaxf`
takes the other zero of `(0.0, -0.0)`. Both are what the whole program links, the simulation
included. Its `sinf` and `cosf` are the VFPU's and stay: no simulation crate calls them
(`scripts/check-transcendentals.py`).
"""

import pathlib
import sys

BROKEN = """        core::arch::asm!("cvt.w.s {0}, {0}", inout(freg) x);
        x
"""

FIXED = """        // From 2^23 a float is already whole, and a NaN stays what it is.
        if x < 8388608.0 && x > -8388608.0 {
            let whole: f32;
            core::arch::asm!("trunc.w.s {0}, {1}", "cvt.s.w {0}, {0}", out(freg) whole, in(freg) x);
            // The integer lost the sign of what truncates to zero.
            x = f32::from_bits(whole.to_bits() | (x.to_bits() & 0x8000_0000));
        }
        x
"""

crate = pathlib.Path(sys.argv[1])

path = crate / "src/sys/gu.rs"
text = path.read_text()
assert text.count(BROKEN) == 1, "the crate's truncf shim is not what this replaces"
path.write_text(text.replace(BROKEN, FIXED))

path = crate / "src/math/mod.rs"
text = path.read_text()
head = "pub unsafe extern \"C\" fn fmaxf(x: f32, y: f32) -> f32 {\n"
assert text.count(head) == 1, "the crate has no fmaxf to replace"
start = text.index(head) + len(head)
end = text.index("\n}\n", start)
path.write_text(text[:start] + "    libm::fmaxf(x, y)" + text[end:])
