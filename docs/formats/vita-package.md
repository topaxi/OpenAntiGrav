# Vita packages: `.vpk` read in place, `.pkg` refused by name

**Status: `.vpk` read in place and proven; `.pkg` + zRIF blocked on a
console-derived key, with the evidence below.** Written 2026-10-07 by the
`direct-read` lane. Applies to Wipeout 2048 (PCSF00007 EU, PCSA00015 USA).

| Input | What it is | Read in place? |
| --- | --- | --- |
| Extracted folder (`data/extracted/vita/<ID>/base`, `patch-v104`, `dlc1`, `dlc2`) | Plain files | Yes, since before this lane |
| NoNpDrm folder | The same: an installed game's folder, `sce_sys/package/work.bin` beside it | Yes - it **is** the extracted-folder shape; `work.bin` is for the console's `eboot.bin`, which this engine never runs |
| `.vpk` | A ZIP of that folder | **Yes, new**: `oag_disc::vpk` |
| `.pkg` (+ zRIF / `.rif` / `work.bin`) | PSN package | **No**: the PFS layer's file key is derived by the console's F00D, see below |

## `.vpk`

A ZIP of an installed game's folder. A NoNpDrm dump is made by copying the
folder off a console, where the file system driver has already removed the PFS
layer, so the files in one are plain; only `eboot.bin` is still an NpDrm SELF.
**Measured here on a stand-in, not a real NoNpDrm dump**: none was on disk, so
`scripts/make-test-vpk.sh` zips the extracted 2048 folders with the system `zip`
(an independent writer): the base and DLC 1 stored, the patch and DLC 2
deflated.

### A zip from a file manager

A `.vpk` is recognised by its content, not its ending: a plain `.zip` holding
`sce_sys/param.sfo` is read the same (`oag_disc::vpk::is_package`; the chooser's scan
and `oag_source::title::is_vpk` use it, so `game.vpk.zip` and `game.zip` are listed,
while a Pulse or Pure DLC zip in the same folder is not). Where the central directory
becomes entries (`unwrapped`), a file manager's extras (`__MACOSX/`, `.DS_Store`,
`Thumbs.db`) are dropped, and when everything left sits under one folder
(what "Compress" makes of the game's own folder: `PCSF00007/sce_sys/param.sfo`) that
single folder is stripped. Exactly one: a second wrapper, or a zip with a second top
folder, is not stripped and reads as no game. Tests: `crates/disc/src/vpk/tests.rs`,
`crates/source/src/source/tests.rs`. A zip holding a disc image (`game.iso` inside) is
not a package: the scan ignores it and ADD A GAME refuses it as not a game.
Omega ships no such package: **checked, differs** (its `.pkg` pair is never a zip).

The reader (`crates/disc/src/vpk.rs`):

- **Central directory**, ZIP64 included (a 64-bit entry count, size or offset
  is read from the `0x0001` extra field in its documented order).
- **Stored** entries are read at random offsets (a 1.6 GB `data.psarc` needs
  that). **Deflated** entries up to 1 GiB are inflated whole and kept in a
  process-wide 512 MiB LRU. A larger one is read from a copy written to disk once
  (below). Encrypted entries and any other ZIP method are refused by name.
- **A set**: a patch and DLC ship as `.vpk` files of their own with the same
  `TITLE_ID` in `sce_sys/param.sfo`. `VpkSet::open` unions every `.vpk` beside
  the one named with that `TITLE_ID`, each file's paths prefixed by its stem
  (`base/PSP2/data.psarc`, `patch/PSP2/data1.psarc`), so the title's own
  suffix-matched archive names resolve as in an extracted folder and
  `data2` before `data1` before `data` still holds.
- The chooser lists one row per application: `PARAM.SFO`'s `CATEGORY` is `gd`
  for the base, `gp` for the patch and `ac` for DLC (measured on the four test
  files), and only `gd` is a row.
- `DiscImage` presents a package through the same `entries`/`read_entry_range`
  calls a disc answers (an `Entry`'s `lba` is the file index), so `oag-assets`
  mounts `<vpk>:<path>` specs with no other change.

### Compressed sets are indexed once

Common packers deflate every file, which puts the base game's 1.6 GB
`data.psarc` past what can be inflated into memory. A deflate stream has no
random access of its own, so a set holding a deflated entry past 1 GiB has a
**seek index** (zlib's `zran` method) built once by `vpk::index_set` for every
deflated entry past 64 MiB; a read then inflates only the stretch it falls in.
No unpacked copy is made. A set whose deflated entries all fit (the default test
set: base stored, patch and DLC 2 deflated) owes no pass and is read as before,
each entry inflated whole into memory.

**The inflater.** `libz-rs-sys` 0.6.9, the pure-Rust zlib already in the build
(`flate2`'s `zlib-rs` backend) behind its C-shaped functions: `inflatePrime`,
`inflateSetDictionary`, `Z_BLOCK` and `data_type`. Neither `flate2` nor the
stable `zlib_rs::Inflate` API offers resuming mid-byte
([zlib-rs PR 650](https://github.com/trifectatechfoundation/zlib-rs/pull/650),
open on 2026-12-11, adds `data_type` there; nothing found adds `prime`). The
calls are the one `unsafe` module of `oag-disc` (`vpk/zran.rs`). No C is
compiled and no symbol is exported.

**The index** (`vpk/index.rs`): a checkpoint at the first deflate block boundary
past every 1 MiB of output, holding the output offset, the compressed byte and
bit, the 32 KiB window before it (deflated where that is smaller) and the CRC32
of the output up to the next checkpoint. The pass checks the whole entry's size
and CRC32 against the central directory. A read inflates whole stretches, checks
each against its CRC32, and keeps 32 MiB of them (process-wide, least recently
used dropped). A stretch that does not match deletes the index, which is built
again at the next start, so a wrong window, a damaged index and a byte flipped
in the `.vpk` under an unchanged modification time are all refused, not read.

It is kept at `<cache>/vpk/<path hash>/<key>.idx`, the key being the `.vpk`'s size
and modification time and the entry's offset, sizes and CRC. The `.bin` and
`.ok` files an earlier build unpacked there are deleted when any `.vpk` is next
checked. Nothing indexes on a read: the chooser starts it on a worker with
progress and cancel, and a windowless run (`--race`, `--screenshot`,
`--dry-run`, and `--drive` with the file named) does it before opening. An entry
up to 1 GiB with no index (a tool reading a set the game never opened) is
inflated whole into memory.

**The span and cache sizes** come from what a race load of the stored set reads
(`strace`, 600 ticks, 103 MB in 1,684 reads, 94 % from the base): with 1 MiB
spans and a 32 MiB cache a replay of those reads inflates 210 MB; 512 KiB spans
would inflate 159 MB and double the index past 64 MB for the base alone; 2 MiB
spans 396 MB.

**IO during a race** (deflated set, `strace -f -tt`, 600 ticks headless): once
the race is set up the main thread reads nothing from a `.vpk` or an index; one
worker reads the central directories again (32 reads within 5 ms) and nothing is
read after that. So a race frame pays nothing for the index; no frame-time
number was taken. The front end's reads go where they went before, and one that
misses the span cache now also inflates a MiB there.

| Measured, `PCSF00007` base, patch, DLC 1 and 2 deflated (`scripts/make-test-vpk.sh --deflate 6`), release build, NVMe, Ryzen desktop, load average 6-10, race load to the frame at tick 600, five runs | Unpacked copy (before) | Seek index |
| --- | --- | --- |
| Disk | 2,349,142,236 bytes | 72,799,977 bytes (base alone 51,168,215) |
| First start | 6.65-7.50 s | 5.13-5.22 s (3.2-3.3 s of it indexing) |
| Later starts | 1.71-1.73 s | 1.91-1.94 s |
| Peak resident memory | 651-660 MiB | 709-728 MiB |

The stored set takes 1.65-1.69 s and 592-601 MiB. The race frame's pixels are
the stored set's. Not measured on a Steam Deck or SD card.

**Deflating a `.vpk` is not worth it.** The archives inside are compressed
already: the four test files are 2.417 GB stored and 2.393 GB deflated, 24 MB
less, and the index for them takes 73 MB.

**In a browser** the same index is held in the module's memory and saved in
IndexedDB ([the web build](../tools/web.md#packages)).

### Refusals

`vpk::check` reads the central directories, `param.sfo` and the first four bytes
of every `.psarc` before anything is mounted, and the chooser says each kind in
two lines (what, and what to do) without ever ending the run: damaged, password
protected, unsupported method, **PFS-encrypted** (an archive that does not start
`PSAR` while `sce_pfs/` is present), an unknown Vita `TITLE_ID`, a known one with
no game files, and a failed or disk-full indexing pass. A `.vpk` is offered to the Vita
title only; it no longer falls through to Pulse's and reports missing PSP `.wad`
names. A region nobody measured plays if its layout resolves. Known serials, from
`Title` data: `PCSF-00007` (EU), `PCSA-00015` (USA), demos `PCSF-00110`,
`PCSA-00043`, `PCSC-90003`. No Japanese retail ID is recorded anywhere here.

**The PFS case is real**, seen on a `PCSA00015` (USA) dump (2026-12-11):
`sce_sys/param.sfo` is plain, `PSP2/data.psarc` is stored in the ZIP and starts
`4b 1b e9 dd`, with `sce_pfs/files.db` and `sce_sys/package/work.bin` beside it.
Before this, a run with only that file exited before any window.

Omega: *checked, differs*: a PS4 package's PFS sectors are inflated one at a
time (`ps4_pkg`), so nothing there needs unpacking. The chooser's "one row that
cannot be booted shows the chooser" rule is title-agnostic and covers a refused
`.pkg` too. The browser build uses the same check and indexes a compressed set
before it starts (above).

### Proof

| Check | Result |
| --- | --- |
| Hand-built ZIPs (stored, deflate, siblings by `TITLE_ID`, each refusal kind) and the index (every checkpoint resumes, mid-byte ones included; a wrong window, a damaged or stale index, a flipped byte, full disk, cancel, the old copies swept) | unit tests in `crates/disc/src/vpk/tests.rs` and `vpk/tests/indexing.rs` |
| Chooser: refusal words in four languages, a refused row never picked, a lone one shows the chooser, the `PCSA00015` encrypted shape | `crates/game/src/launcher/package/tests.rs` |
| A deflated set is indexed once, races, draws the stored set's frame, and writes under 80 MB of cache | `crates/game/tests/vpk_deflated_ground_truth.rs` |
| `a_vpk_opens_as_2048_...` | the set mounts `data2, data1, data, dlc1, dlc2`, in the folder's order, with the same entry count as the folder |
| `every_archive_of_the_set_reads_byte_identical_...` | 525,861 bytes read from every mounted archive, identical to the folder source |
| Chooser row | `Wipeout 2048`, `Vita`, `PCSF-00007` |
| `oag-game <vpk> --race --ticks 1 --screenshot` vs the folder | PNGs byte-identical |
| Race load, release build, load average 27-30 (a busy machine, so read the ratios): all four `.vpk` stored | 1.75 / 1.71 / 3.13 s against the folder's 1.68 / 2.74 / 3.01 s |
| The same with the patch and DLC 2 deflated | 3.58 / 3.62 / 3.82 s against the folder's 2.67 / 3.02 / 3.00 s: about 0.7 s, the one inflate of two patch archives. A per-set cache measured 6.4-7.5 s because each reader of the same `.vpk` inflated them again |

Ground truth: `crates/2048/tests/vpk_ground_truth.rs`,
`crates/disc/tests/ground_truth.rs` (categories, named refusals),
`crates/game/tests/launcher_ground_truth.rs`.

## System art

`sce_sys/pic0.png` is the 960x544 picture the console shows when the game
starts, wordmark included, on 2048 a palette PNG; `sce_sys/icon0.png` is the
128x128 icon. The [title chooser](../ui/launcher.md) draws `pic0.png`, from an
extracted folder's `base/sce_sys/` or from a `.vpk`'s own `sce_sys/`.
Confidence 95 for the folders (`PCSF00007` and `PCSA00015` decoded and looked
at, 2026-11-27); the `.vpk` read is checked on the stand-in package above, not on
a NoNpDrm dump. The `PCSF00110` demo's package ships `sce_sys/pic0.png` too; its
extract folder has it only when it is linked beside the archive
([installing](../overview/installing.md)).

Omega: *checked, differs*: its pictures are entries of the PS4 package's header,
outside the file tree; `just omega-art` writes them to the same `sce_sys/pic0.png`
name beside the unpacked folder, which the card then reads like this one
([PS4 packages](ps4-package.md#system-art)).

## `.pkg`: the outer layer reads, the PFS layer does not

**The outer layer** (public, [pkg2zip](https://github.com/mmozeiko/pkg2zip),
public domain) was read with a throwaway script on `2048-vita-eu.pkg`: header
magic `0x7f504b47`, `content_type 0x15` (Vita app), key type 2, 493 items, the
item table and names AES-128-CTR under a key made by ECB-encrypting the header
IV with one of three fixed package keys, the counter being the IV plus the
16-byte block index. That decrypts `sce_sys/param.sfo` (identical to the
extracted copy) and exposes `sce_pfs/files.db` (`SCENGPFS`, version 3, image spec
1, 0x400-byte pages, B-tree order 10, `files_salt` 0) and `sce_pfs/unicv.db`
(`SCEIRODB`, 2,008,064 bytes). **No package key is shipped in this
repository**: nothing here needs one.

**The PFS layer is what hides the game files** (`PSP2/data.psarc`,
`sce_module/*`, `eboot.bin`, and `sce_sys/livearea/contents/template.xml`, the
smallest, 264 bytes, which differs from its extracted copy after the outer layer
is removed). The known offline derivations were tried against that file's first
block, where plaintext is known, so the unknown cipher mask falls out directly
(`P0 = D(C0) xor mask`):

| Derivation (from `psvpfstools`, which ships no licence file, so read only as a cross-check and not copied) | Result |
| --- | --- |
| key = klicensee, mask = HMAC-SHA1(`hmac_key0`, `icv_salt`) for `icv_salt` 0..199,999, one and two salts | no match |
| key and mask from `SHA1(klicensee)` and `SHA1(salt, n)` (`generate_enckeys`), salt 0..299,999 | no match |
| key = klicensee, mask = HMAC-SHA1(`hmac_key0`, any 4/8/16/20 byte window of the first 8 KiB of `files.db` or `unicv.db`) (the `dbseed` form) | no match |

And that tool's own gamedata path sets `CRYPTO_ENGINE_CRYPTO_USE_KEYGEN`, where
the file key is `AESCBCDecryptWithKeygen(klicensee, key_id)`: a call into the
console's F00D secure processor, which `psvpfsparser` serves from an HTTP
service (`F00DUrlKeyEncryptor` sends the key and takes the derived key back) or
a cache file. The project's own `data/README.md` already says the extraction used
that tool. **Conclusion, confidence 75**: reading a Vita `.pkg` offline would need
a hardware-derived key, which is not a public package constant and is outside
the 2026-10-07 decision (`docs/overview/legal.md`). It is not higher
because the negative result is one file under three families of derivation,
not a proof over every branch of the tool.

So a `.pkg` is **refused by name**: `DiscImage::open` on a `\x7fPKG` file says it
is a Vita `.pkg`, why, and to use a NoNpDrm `.vpk` or folder instead (checked on
both real 2048 packages). A zRIF still has a use - the NpDrm SELF of `eboot.bin`
- but the engine never reads that.

## Omega and 2048

- **Omega's `.pkg` is a different container** (`\x7fCNT`, a PS4 fake package, see
  `docs/reverse-engineering/source-images.md`); it is refused by name too and its
  in-place reader is open: *checked, differs* (nothing above applies to it), and
  *checked, applies, not wired* for the idea that its keys are public (fake
  package, no console secret, which is why `LibOrbisPkg` extracts it on a PC).
- Omega's folders and 2048's are read by the same `.rcsmodel` readers; this page
  adds nothing to either beyond the 2048 `.vpk` entry point.
