# oag-disc

Reads PSP UMD, PS2 DVD and PS3 BD-ROM disc images, as CHD or raw ISO, and walks
their ISO 9660 filesystems. The container is sniffed by magic, and the sector
source and the filesystem walker are separate so each tests alone.

It knows what a disc is and nothing about what is on one. Archives start in
`oag-formats` and `oag-assets`.

On the console targets (`psp`, `horizon`) `src/chd_source_absent.rs` stands in for
the CHD reader and `src/ps4_pkg_absent.rs` for the PS4 package reader: both formats
are refused by name, and no CHD, codec, AES or big-number crate is linked. No test on
a PC compiles them; `just check-consoles` does.
