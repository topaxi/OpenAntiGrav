"""Gives the `psp` crate's `truncf` shim a body that truncates: `psp-truncf.py <crate copy>`.

The crate's runs `cvt.w.s` and hands back the integer word as a float, and it is the
`truncf` the whole program links, the simulation's table readers included.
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

path = pathlib.Path(sys.argv[1]) / "src/sys/gu.rs"
text = path.read_text()
assert text.count(BROKEN) == 1, "the crate's truncf shim is not what this replaces"
path.write_text(text.replace(BROKEN, FIXED))
