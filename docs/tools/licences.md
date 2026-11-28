# The licence list the game shows

EXTRAS > LICENCES (OPTIONS > LICENCES on a title whose main menu has no EXTRAS, as
BENCHMARK is) lists what the running build links or carries: name, licence expression,
copyright lines (or authors, or repository), source address and the licence text in full.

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
metadata`, takes its copyright lines from its own `LICENSE*`, `COPYING*`, `COPYRIGHT*` and
`NOTICE*` files and its licence text from `licences/<SPDX id>.txt`. An id with no text
there fails the script naming the file to add. `licences/LGPL-2.1.txt` is already there.

## What is listed

- **Per build**, the crates `cargo tree -e normal,no-proc-macro` links on that build's
  triple with that build's features: Linux, Windows, macOS (arm64), Android (arm64 and
  x86_64), iOS and the web. Build and dev dependencies, proc macros and tooling crates are
  not shipped. `cargo metadata`'s own resolve is the whole workspace's and names crates the
  game never links. The screen shows the list of the platform it runs on.
- **Our own crates** once, as the project's `MIT OR Apache-2.0`.
- **What cargo does not know about**, the `BUNDLED` table of the script: PromptFont, the
  SADIE II HRTF data, the ported FSR 1, FSR 3.1, SMAA and PVRTC decoders, LibAtrac9 (in the
  vendored `atrac9dec`), SDL_GameControllerDB (embedded by `gilrs`), the Rust standard
  library and, on Android, `libc++_shared.so`. A file in `licences/` that none of these and
  no SPDX id names fails the script.
- Counts when this page was written: Linux 398 third-party crates, Windows 354, macOS 360,
  Android 346, iOS 311, web 187.

What the system supplies and no package carries (glibc, ALSA, PipeWire, Vulkan loaders,
Wayland and X11 libraries, `ffmpeg` as a downloaded or system program) is not listed. The
mods shipped beside the game state their own licences on the MODS page.

## Parsing it

The first parse of the embedded file takes 8 to 14 ms (2026-11-28, Ryzen workstation, dev,
quick and release profiles alike: the multi-line licence texts are most of it). Native builds
parse it on a thread of its own at startup; the browser parses it when the menus first open,
since its page thread must not wait for another.

## One thing the maintainer should settle

`crates/texture/src/pvrtc.rs` ports Vita3K's `pvrt-dec.cpp`. That file's header carries
Imagination Technologies' MIT notice, which the list reproduces
(`licences/PowerVR-MIT.txt`), and says the PVRTC-II path was written by the Vita3K team
inside a project whose `COPYING.txt` is the GNU GPL version 2 (both read at
`github.com/Vita3K/Vita3K`, `master`, 2026-11-28). No separate licence is stated for those
additions. Not resolved here.
