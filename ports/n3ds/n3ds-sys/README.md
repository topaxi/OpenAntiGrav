# n3ds-sys

Why this crate exists: devkitARM links `libsysbase` into every 3DS program by default, and we
found no licence stated for it, so a program containing it could not name its terms. This is an
independent implementation written from the public interface, without the original's source. It
could go once `libsysbase` states a licence we can ship under.

It gives the system calls newlib, `libctru` and `std` leave to the program: the device table and
descriptors, paths and directories, the heap break, and time, locks and exit (which go on to
`libctru`'s own `__syscall_*`). `src/edge.rs` is the C face, built for the console alone; the rest
is plain Rust, tested on a PC over a made-up device (`cargo test -p n3ds-sys`).

The app's build script keeps `libsysbase` out of the link (`app/nosysbase.specs`), so a symbol
nothing gives is a link error, and `check-link.sh` fails a build whose map names it.

## Behaviour the callers rely on

- A save survives because `oag_records::copies` writes two sealed copies and reads each back.
  Neither a flush nor an atomic rename is promised: a file is closed once, on its last
  descriptor, and `rename` goes to the device unchanged (`libctru`'s SD archive replaces an
  existing file by deleting it first).
- A file held by a running call is closed when the call ends. A file of a removed device
  answers `ENODEV`, and the device is not called for it again.
- A program holds at most 256 descriptors, the three standard streams among them.
- `realpath` and `getcwd` answer `device:/folder`; no device here has symbolic links.
