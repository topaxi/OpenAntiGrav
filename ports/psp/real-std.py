# Adds `psp` to the platform lists of a copy of the toolchain's `std`, on the arms other
# platforms without an OS layer use.
import pathlib, sys

std = pathlib.Path(sys.argv[1]) / "std"


def edit(path, old, new, count=1):
    file = std / path
    text = file.read_text()
    assert text.count(old) >= 1, (path, old)
    file.write_text(text.replace(old, new, count))


edit("build.rs", '|| target_os == "windows"\n', '|| target_os == "windows"\n        || target_os == "psp"\n')
edit("src/sys/alloc/mod.rs", 'cfg_select! {\n    any(target_family = "unix"',
     'cfg_select! {\n    target_os = "psp" => {\n        mod psp;\n        use psp as imp;\n    }\n    any(target_family = "unix"')
(std / "src/sys/alloc/psp.rs").write_text('''//! The program's own global allocator is the only one used.
use crate::alloc::Layout;
use crate::ptr;

pub unsafe fn alloc(_: Layout) -> *mut u8 {
    ptr::null_mut()
}

pub unsafe fn alloc_zeroed(_: Layout) -> *mut u8 {
    ptr::null_mut()
}

pub unsafe fn dealloc(_: *mut u8, _: Layout) {}

pub unsafe fn realloc(_: *mut u8, _: Layout, _: usize) -> *mut u8 {
    ptr::null_mut()
}
''')
edit("src/sys/io/error/mod.rs", 'any(target_os = "vexos", target_family',
     'any(target_os = "psp", target_os = "vexos", target_family')
# Invariant: background threads (such as `saver::write_thread` and `report::write_thread`) must
# not touch `std::sync` primitives or `thread_local!` while `std` compiles them as `no_threads`
# (the global allocator itself is interrupt-guarded in `alloc_impl.rs`).
for name in ["mutex/no_threads.rs", "condvar/no_threads.rs", "once/no_threads.rs", "rwlock/no_threads.rs"]:
    edit("src/sys/sync/" + name, "#[cfg(target_has_threads)]", '#[cfg(all(target_has_threads, not(target_os = "psp")))]')
edit("src/sys/thread_local/mod.rs", 'target_os = "uefi",\n        target_os = "zkvm",',
     'target_os = "psp",\n        target_os = "uefi",\n        target_os = "zkvm",')
edit("src/sys/random/mod.rs", 'target_os = "xous",\n        target_os = "vexos",\n        target_os = "l4re",\n    ) => {',
     'target_os = "psp",\n        target_os = "xous",\n        target_os = "vexos",\n        target_os = "l4re",\n    ) => {')
edit("src/sys/random/mod.rs", '#[cfg(not(any(\n    target_os = "linux",', '#[cfg(not(any(\n    target_os = "psp",\n    target_os = "linux",')
edit("src/sys/thread_local/no_threads.rs", "#[cfg(target_has_threads)]", '#[cfg(all(target_has_threads, not(target_os = "psp")))]')
text = (std / "src/sys/thread_local/mod.rs").read_text()
start = text.index("pub(crate) mod guard")
(std / "src/sys/thread_local/mod.rs").write_text(text[:start] + text[start:].replace('target_os = "uefi",', 'target_os = "psp",\n            target_os = "uefi",'))
# Reading files, through hooks the program supplies.
(std / "src/sys/fs/psp.rs").write_text(pathlib.Path(__file__).with_name("std-fs.rs").read_text())
edit("src/sys/fs/mod.rs", '    _ => {\n        mod unsupported;\n        use unsupported as imp;',
     '    target_os = "psp" => {\n        mod psp;\n        use psp as imp;\n    }\n    _ => {\n        mod unsupported;\n        use unsupported as imp;')
# A clock, through a hook too.
clock = (std / "src/sys/time/unsupported.rs").read_text()
now = 'panic!("time not implemented on this platform")'
assert clock.count(now) == 2
clock = clock.replace(now, "Instant(since_start())", 1).replace(now, "SystemTime(since_start())", 1)
clock += """
unsafe extern "C" {
    fn oag_time_micros() -> u64;
}

fn since_start() -> Duration {
    // SAFETY: reads a timer.
    Duration::from_micros(unsafe { oag_time_micros() })
}
"""
(std / "src/sys/time/psp.rs").write_text(clock)
edit("src/sys/time/mod.rs", "    _ => {\n        mod unsupported;\n        use unsupported as imp;",
     '    target_os = "psp" => {\n        mod psp;\n        use psp as imp;\n    }\n    _ => {\n        mod unsupported;\n        use unsupported as imp;')
