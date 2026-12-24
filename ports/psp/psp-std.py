# Fits the copy of the `psp` crate to a stock `std`: its `std` feature was written for a fork.
import pathlib, sys

lib = pathlib.Path(sys.argv[1]) / "src/lib.rs"
text = lib.read_text()
text = text.replace('#![cfg_attr(feature = "std", feature(psp_std))]\n', "")
# A program started from the card finds its files beside itself, as without `std`.
start = """    ($_:expr, $argc:expr, $argv:expr) => {
        unsafe { $crate::c_main($argc as _, $argv as _) as _ }"""
assert start in text
text = text.replace(start, """    ($_:expr, $argc:expr, $argv:expr) => {
        unsafe {
            if $argc > 0 {
                $crate::chdir_beside($argv as *mut u8);
            }
            $crate::c_main($argc as _, $argv as _) as _
        }""")
text += """
#[doc(hidden)]
pub unsafe fn chdir_beside(arg0: *mut u8) {
    unsafe {
        let mut len = 0;
        while *arg0.add(len) != 0 {
            len += 1;
        }
        while len > 0 && *arg0.add(len - 1) != b'/' {
            len -= 1;
        }
        if len > 0 {
            let kept = *arg0.add(len);
            *arg0.add(len) = 0;
            sys::sceIoChdir(arg0 as *const u8);
            *arg0.add(len) = kept;
        }
    }
}
"""
lib.write_text(text)
# `std` brings its own.
text = lib.read_text()
old = '#[cfg(not(test))]\n#[cfg_attr(not(bootstrap), rustc_std_internal_symbol)]\nextern "C" fn __rust_foreign_exception()'
assert old in text
lib.write_text(text.replace(old, old.replace("not(test)", 'all(not(test), not(feature = "std"))'), 1))
# A race is built on the stack before it is boxed.
text = lib.read_text()
assert "256 * 1024," in text
lib.write_text(text.replace("256 * 1024,", "2 * 1024 * 1024,", 1))
