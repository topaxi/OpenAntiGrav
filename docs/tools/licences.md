# The licence list the game shows

EXTRAS > LICENCES on Pulse and Pure (OPTIONS > LICENCES on a title that shows no EXTRAS,
as BENCHMARK is) lists what the running build links or carries: name, licence expression,
copyright lines (or authors, or repository), source address and the licence text in full.

The reader scrolls by the pad, the wheel, a held mouse button and a finger, and closes by
the back button, the secondary mouse button, or a click or tap on BACK
(`crates/game/tests/drive_ground_truth/licences.rs`).

## Where it comes from

`assets/ui/licences.toml` is written by `scripts/gen-licences.py` and embedded in the
binary. Schema: [`licences.tosd`](../../schemas/v1/licences.tosd). The screen and the
reader are `crates/ui-screens/src/licences.rs`.

```sh
just gen-licences     # after a dependency, a vendored crate or a bundled asset changes
just check-licences   # in `just check` and `gate-affected`: fails when the file drifts
scripts/gen-licences.py --counts
```

A new crate needs no hand edit: the script reads it from `cargo tree` and `cargo
metadata` and reproduces its own files.

## Which text is shown

A BSD, ISC or MIT licence asks for its own words and holders, so a standard text is not
enough.

- Every `LICENSE*`, `COPYING*`, `COPYRIGHT*`, `NOTICE*`, `THIRD_PARTY*`, `PATENTS*` file and
  `LICENSES/` directory a crate ships is shown as it is, those beside vendored code included
  (`ring`, `zstd-sys`, `ctt-astcenc`). Directories that are not compiled (`tests`,
  `examples`, `benches`, `assets`) are skipped.
- Identical files are stored once. A file that is the Apache 2.0 terms and nothing else
  becomes the one standard text, its holder kept in the crate's copyright lines.
- `licences/<SPDX id>.txt` stands in for a licence the crate ships no file of. An id with no
  text there fails the script naming the file to add. `licences/LGPL-2.1.txt` is already
  there. A file in `licences/` that no listed licence and no `BUNDLED` entry names fails too.
- **Protocol notices.** The `<copyright>` blocks of protocol XML a crate generates code from
  are collected into one text per crate.
- **Copyleft the manifest does not name.** A protocol block naming LGPL, GPL or MPL is added
  to the crate's expression: `wayland-protocols-plasma` and `wayland-protocols-misc` say MIT
  and are listed as `MIT AND LGPL-2.1-or-later`.
- **Either-or files.** `NOT_TAKEN` drops the side not taken: `zstd/COPYING` (GPL-2.0), zstd
  being used under BSD.
- MPL, LGPL, EPL and CDDL crates give their crates.io version page as the source address.

A sweep of every linked crate's source files for GPL-family headers (2026-11-28) found
only those two protocol crates, `zstd-sys` (BSD or GPL-2.0 headers) and `zrip-encode`,
whose manifest says MIT and whose `src/ldm.rs` says its gear table is from C zstd
("BSD/GPLv2 licensed"). The sweep is not part of `check-licences`.

## What is listed

- **Per build**, the crates `cargo tree -e normal,no-proc-macro` links on that build's
  triple with that build's features: Linux, Windows, macOS (arm64), Android (arm64 and
  x86_64), iOS and the web. Build and dev dependencies, proc macros and tooling crates are
  not shipped. `cargo metadata`'s own resolve is the whole workspace's and names crates the
  game never links. The screen shows the list of the platform it runs on.
- **Our own crates** once, as the project's `MIT OR Apache-2.0`.
- **What cargo does not know about**, the `BUNDLED` table of the script: PromptFont, the
  SADIE II HRTF data, the ported FSR 1, FSR 3.1 and SMAA, LibAtrac9 (in the
  vendored `atrac9dec`), SDL_GameControllerDB (embedded by `gilrs`), the Rust standard
  library, on Android `libc++_shared.so`, and FFmpeg's `libavcodec` and `libavutil`
  (the targets that depend on `oag-avcodec`: Linux, Android, iOS; the notice names the
  source, hash and relinking, and carries the notices of the compiled files with their
  own terms, read from the release's headers on 2026-11-28 and checked again for the video decoders on 2026-11-29 (no new file with its own terms, x86-64 and arm64); refresh them with a new
  pin). A file in `licences/` that none of these and no SPDX id names fails the script.
- Counts when this page was written: Linux 398 third-party crates, Windows 354, macOS 360,
  Android 346, iOS 311, web 187.

What the system supplies and no package carries (glibc, ALSA, Vulkan loaders,
the Wayland client, `libX11`) is not listed. PipeWire's client library and the smaller X11
and keyboard libraries are, because the AppImage carries copies. The mods shipped beside the game state their own licences on the MODS page.

## On the consoles

Both ports show EXTRAS > LICENCES with a list of their own, since a console program links
none of the desktop's platform crates: `assets/ui/licences-psp.toml` and
`licences-3ds.toml`. Rows and reader are the desktop's screens. `just gen-licences`
writes all three files.

A console program does not carry the TOML. `crates/ui-screens/build.rs` turns each port's
file into records (`src/licences/records.rs`: every string is its length and bytes, every
list its count and items), deflated with zlib, and `oag_ui_screens::licences` inflates
them when the page is looked at and drops them after, so no TOML reader is linked for the
list (`a_ports_baked_records_read_as_its_file_does` holds the two readings equal). The
PSP's records are 31 KB against 151 KB of TOML, the 3DS's 54 KB against 292 KB.

Both ports finish a menu with `n3ds_drive::menu::complete`, which adds the list's rows
after the rows that are dropped for picking a circuit or a team: a filter over the menu
that runs later drops every list row, and the page and EXTRAS with them.

### The link check

`scripts/check-link-licences.py psp|3ds program.elf program.map`, run by
`ports/psp/build-race.sh` and `ports/n3ds/build.sh`, fails when a program links something
its list does not name. Rust is one object after link-time optimisation, so the Rust half
comes from the crate names in the symbols; the C half from the archives and objects the
link map names. A crate whose code was all inlined leaves no symbol: the list comes from
`cargo tree`, and the check only finds what arrived unlisted. It found two that `cargo
tree` does not name because `std` brings them: `compiler_builtins` and `rustc-demangle`.

### The programs' own pictures

The 3DS programs' `.smdh` icon is drawn by `ports/n3ds/app/build.rs` from
`assets/icons/16x16.svg`, not taken from libctru's `default_icon.png`, whose licence
nothing states for the picture itself.

The PSP's program draws no words in the `psp` crate's debug font (`msxfont.bin`, "Raw MSX
font"): the crate says MIT for itself and nothing states where the font came from.
`ports/psp/race/src/screen.rs` prints for the panic hook, the loader's lines and the
allocator's last message, and the figures take their glyphs from `oag_ui::font`. Lower case
shows as capitals there, and a quote mark, backtick or brace shows blank; `panic.txt` has
the whole text. One `psp::dprintln!` anywhere in the program brings the font back, so
`llvm-nm` on the program must name no `psp::debug`. The repository's other PSP programs
(`hello`, `circuit`, `physics`) are developers' and still use it.

### A file for a release

`scripts/gen-licences.py --files [DIR]` writes `DIR/psp/LICENCES.txt` and
`DIR/3ds/LICENCES.txt` (`target/licences` by default) from the committed lists, for a
release archive to carry beside the program. `scripts/package-n3ds.sh` puts the 3DS one in
its zip; nothing publishes the PSP one yet.

- The crates come from `cargo tree` in the port's workspace, for its triple. A port whose
  dependencies are not fetched is reported as `skipped:` by `just check-licences`, and a
  list that is stale with them there fails. The port's `Cargo.lock` is left as it was.
- Neither list names `zip` or zstd: the consoles read no zip (`docs/architecture/console-targets.md`).
- What `cargo` does not know about is `CONSOLE_BUNDLED` in the script: PSP, LLVM's
  `libunwind` (prebuilt in the `psp` crate); 3DS, `libctru`, `citro3d`, `newlib`, the
  devkitARM start-up code and GCC's runtime; both, `compiler_builtins` and
  `rustc-demangle`. The 3DS set was read from the program's link map. PromptFont and the Rust standard library are on both, and the launcher's Unbounded
  lettering where a port's sources use the launcher.

Licence texts fetched from upstream (checked 2026-12-26, with the toolchain versions the
ports were built with):

| File in `licences/` | Source |
| --- | --- |
| `libctru-NOTICE.txt` | the licence section of `devkitPro/libctru` `README.md`, branch `master` (libctru 2.7.0) |
| `citro3d-NOTICE.txt` | `devkitPro/citro3d` `LICENSE`, branch `master` (citro3d 1.7.1) |
| `newlib-COPYING.txt` | `devkitPro/newlib` `COPYING.NEWLIB`, branch `devkitPro` (newlib 4.6.0.20260123) |
| `GCC-exception-3.1.txt`, `GPL-3.0-or-later.txt` | `gcc-mirror/gcc` `COPYING.RUNTIME` and `COPYING3`, branch `releases/gcc-16.1.0` |

`compiler-builtins-LICENSE.txt` and `rustc-demangle-MIT.txt` are the files in the pinned
nightly's `rust-src` (`library/compiler-builtins/LICENSE.txt`,
`library/vendor/rustc-demangle-0.1.28/LICENSE-MIT`; 2026-12-30).

The devkitARM start-up code's MPL-2.0 is stated in the header of `devkitPro/devkitarm-crtls`'
`3dsx_crt0.s` (1.2.6).

## Cost

The data file is 759 KB, 104 KB under `gzip -9`, and is embedded in every build (not
measured on a wasm build). Its first parse took 4 to 14 ms across runs on 2026-11-28 (Ryzen
workstation, dev and release alike). Native builds parse it on a thread of its own at
startup; the browser parses it when the menus first open, since its page thread must not
wait for another. Opening the longest component (`wayland-protocols-plasma`) lays out its
lines in 11 ms. `just check-licences` takes 5 s, most of it `cargo tree`.

On a PSP the program is held in memory whole. Baking the list made it 157 KB smaller and
left as much more free in a race on `07_Track` (PPSSPP with the large memory, 2026-12-30;
state hash at tick 1800 unchanged); the 3DS program's `.text` is 303 KB smaller
(`arm-none-eabi-size`).

## For the maintainer

- **PVRTC-II.** `crates/texture/src/pvrtc.rs` is written from the Khronos Data Format
  Specification 1.4, chapter 24 ("PVRTC Compressed Texture Image Formats", sections 24.2
  and 24.4), by an author who had not read any other PVRTC decoder. It carries no
  third-party code, so the list has no entry for it.
- **FFmpeg, statically linked** (ADR-0101): relinking is offered through the public
  source and `OAG_FFMPEG_SOURCE_DIR`. iOS links it statically too while the app is not on the
  App Store; a dynamic framework is required before any submission (ADR-0101, decision 3).
- **LGPL in a static binary.** The Linux build compiles bindings generated from KDE's
  `LGPL-2.1-or-later` protocol files (winit's window blur). The list shows the notices, the
  licence and the source addresses; OpenAntiGrav's own source is public, which is how a
  recipient relinks. Whether that is enough is not a question this page answers.
- **zrip's gear table on the web.** `zrip-encode` ships no BSD notice for the table it says
  is from C zstd. Native builds show Meta's notice through `zstd-sys`; the web build links
  no `zstd-sys`, so it does not.
- **The AppImage runtime** that `appimagetool` puts in front of the Linux AppImage is not in
  the list: it is not linked into `oag-game`.

None of this is legal advice.
