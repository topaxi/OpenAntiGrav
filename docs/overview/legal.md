# Legal policy

## The rule

**No game content is in this repository or in any build, and none ever will
be.**

That means no assets, no textures, no models, no audio, no executables, no
extracted data, no disc images, and no data derived from any of them in a form
that reconstitutes the original.

What this project distributes is *code* that reads formats, and *documentation*
that describes them. Users supply their own legally obtained copies.

## What is read from a program

One picture, Wipeout Pure's save icon, is read at run time from the player's own disc's
`BOOT.BIN`: its bytes only, checked by hash, never code and never committed
([ADR-0136](../architecture/adr/0136-pictures-inside-a-program-are-read-from-the-players-disc.md)).

## No circumvention

**Decision (2026-12-15): We do not break or decrypt any copy protection or
DRM.** The engine reads images and folders the player already has in the clear:
a CHD or ISO of a PSP or PS2 disc, a decrypted PS3 image or an extracted game
folder, a Vita `.vpk` or folder, an installed PSN HD folder. A PS3 disc image
that is still encrypted is recognised and refused by name; no code here holds a
disc key, derives one or runs the cipher. The same holds for Wipeout Pure's PSN
DLC: its `pi.wad` packs ship encrypted, no code or key table here decrypts them,
an encrypted pack is skipped with a warning, and a pack the player decrypted from
their own copy mounts as any plain pack does
([ADR-0116](../architecture/adr/0116-no-decryption-of-pure-dlc.md)).

Reading a PS4 fake package (fPKG) is not that: its container is packaging, it
opens with the public homebrew keys that every fake package opens with
([Fixed public keys](#fixed-public-keys)), and a retail PSN package is refused
([PS4 packages](../formats/ps4-package.md)).

The rule is about distribution. What the project may *show* on its public pages
is a separate, narrower question, answered in
[Published screenshots](#published-screenshots) below.

## How this is enforced

Three layers, because one is not enough:

1. **`data/` is gitignored.** Everything except its README.
2. **Extension patterns are gitignored** globally (`*.chd`, `*.iso`, `*.wad`,
   `*.elf`, `*.bin`, and others, including reproductions this project itself
   writes, such as `--screenshot` output), so a stray copy
   outside `data/` is still caught.
3. **CI fails** if any tracked file matches those patterns. Run the same check
   locally with `just audit-leakage`.

The extension list backing layers 2 and 3 lives in one place,
[`scripts/check-leakage.py`](../../scripts/check-leakage.py), which both checks
tracked files and asserts `.gitignore` covers the same list - so the two
layers cannot drift out of sync with each other the way three independently
hand-maintained copies once did.

## What is fine to commit

- Format documentation, including field offsets, structure layouts and
  algorithm descriptions.
- Parsers and writers for those formats.
- SHA-256 hashes of source images, for reproducibility.
- Disc serials, volume identifiers, timestamps and file listings.
- Reverse-engineering notes: addresses, function signatures, inferred behaviour.
- **Our own translations of UI text, keyed by disc string ids. Verbatim
  copies of disc text are not allowed.** The ids and the terminology (a word the disc
  uses for a weapon or a mode) may be matched, the sentences are ours.
  `assets/ui/strings/disc/` is the one place this applies; see
  [project languages](../ui/project-languages.md).
- Small hand-authored test fixtures that we wrote ourselves, such as a synthetic
  ISO 9660 directory record.

The line is between *describing* the work and *reproducing* it. A field offset
table is a description. A texture is a reproduction.

## Fixed public keys

**Decision (2026-10-07): the project may ship the fixed public
package keys that other open-source projects already ship.** That is a
narrow rule. It covers constants that are the same for every disc or package of
a kind and are printed in published open-source code. It does **not** cover:

- a per-game licence (a zRIF, `work.bin`, a `.rif`, a Vita klicensee);
- a per-disc key (a redump `.dkey`): the engine takes none and does not
  decrypt a PS3 disc;
- a console-derived key (Vita F00D keys, anything a hardware secure processor
  derives).

Those stay the player's, and the engine neither reads nor prints them.

Constants shipped so far are the PS4 fake-package pair in the second table
below. (A PS3 `data1` secret and its IV were shipped for the disc reader until
2026-12-15, when that reader was removed; see "No circumvention".)

Precedents for the package keys this decision lets a reader ship. **The PS4
fake-package pair is shipped (2026-10-07, `ps4-pkg`)**; the Vita keys are not,
because nothing here needs one:

| Constants | Precedent |
| --- | --- |
| Vita PKG keys `pkg_vita_2`, `pkg_vita_3`, `pkg_vita_4`, and the PSP/PS3 package keys | `pkg2zip`, `pkg2zip.c`, public domain (Unlicense text in its `LICENSE`); Vita3K and `psvpfstools` carry the same family |
| PS4 fake-package keys: the entry-key-3 and fake-package RSA-2048 private exponents and moduli (4 x 256 bytes), **shipped** in `crates/disc/src/ps4_pkg/keys.rs` | `LibOrbisPkg`, `LibOrbisPkg/Util/Keys.cs` (`RSAKeyset.FakeKeyset`, `RSAKeyset.PkgDerivedKey3Keyset`), checked against a local clone on 2026-10-07. **Licence: GNU LGPL-3.0** (its README and `LICENSE.txt`), *not* MIT as this table said until now. The values are numeric constants of a scheme any fake package opens with, transcribed by script; no `LibOrbisPkg` code is copied or translated, the reader being written from the layout in [ps4-package.md](../formats/ps4-package.md) |

The PS4 row was re-confirmed on 2026-10-07 **after** the precedent's licence was
found to be LGPL-3.0, not MIT: the criterion is that other public
projects ship these constants, which holds independently of their licence.

A Vita PFS file key is **not** in that second table: it is derived by the
console, see [Vita packages](../formats/vita-package.md).

## What a contribution may not add

**Decision (2026-12-11).** A pull request is refused if it adds any of the
following, whoever wrote it and wherever they live: the project publishes what
is merged, so the law where it is published applies to it.

- **Licence handling**: code that reads, converts or forges a per-game licence
  (a zRIF, `work.bin`, a `.rif`, a `.rap`, a klicensee) to unlock content.
- **Console-derived keys**: any value a console's secure processor derives
  (Vita F00D results, PS3 or PS4 per-console keys), whether as a constant, a
  cache, a download or a file the engine fetches.
- **Per-game or per-disc keys** in the repository, tests or fixtures
  ("Fixed public keys" above).
- **Decryption of copy protection or DRM**: a disc cipher, a licence check
  bypass, or a reader of an encrypted retail package ("No circumvention").
- **Pointers to circumvention tools**: links, download steps or a required
  install of a third-party decryptor, in code, docs, messages or the launcher.
- **Fixed package constants with no published open-source precedent.** A new
  constant joins the tables above only with its precedent checked against a
  local copy, and only once the project has approved it.

Messages and docs tell a player how to dump a game **on their own console**
(for example copying an installed Vita game off the console with VitaShell),
never how to decrypt one elsewhere.

If such content is merged by mistake, a revert is not enough for key material:
the history is rewritten and GitHub is asked to purge the cached commits.

## Test fixtures

Tests must not depend on game content. Where a test needs a structure to parse,
it builds one by hand, as the ISO 9660 tests do. A picture a test needs is
generated, never extracted: the Blender add-on's texture fixture
(`crates/trackfile/tests/fixtures/blender_checker.png`) is a grey checker its
script writes byte by byte, and is listed by path in `scripts/check-leakage.py`.

Tests that genuinely need a real disc image are marked `#[ignore]` and run only
via `just test-data`, with images the developer supplies. CI never runs them.

## Clean room

This is a black-box reimplementation. Behaviour is determined by observing the
original: reading disassembly, tracing execution, comparing outputs. The
resulting Rust is written fresh, not transliterated.

Where a documented algorithm turns out to be a well-known one, we say so and
implement the well-known one.

## Published screenshots

**Decision ([ADR-0074](../architecture/adr/0074-curated-screenshots-may-be-published-no-content-may-be-shipped.md),
accepted 2026-10-20).** Curated, credited
screenshots and comparison frames of the original games, and of this engine
running a player's own copy, may be published on the project's pages as
illustration and commentary. Nothing in the repository or in a build changes:
the rule above still holds.

The limits:

- Never assets, extracted files, bulk or automatic galleries, or anything that
  reconstitutes the original (full-length race video, complete frame sets,
  texture sheets, soundtracks).
- Published images never enter git. `--screenshot` output and `data/` stay
  gitignored and `scripts/check-leakage.py` is unchanged.
- Publishing is a manual step the maintainer runs from the workstation, never
  CI.
- Any image is removed on request (below).

## Screenshots and rights holders

OpenAntiGrav is an independent, non-commercial reimplementation. It is not
affiliated with or endorsed by Sony Interactive Entertainment, Studio Liverpool
or any other rights holder; *Wipeout* and related names are trademarks of their
owners. This project ships no game content. Some pages show screenshots of the
original games and of this engine running a player's own copy, to document and
compare behaviour; they are credited and shown for commentary. If you hold
rights to anything shown here and want it removed, contact us through GitHub's
private vulnerability reporting on this repository (fallback: open a GitHub
issue). Name the page or image. We will take it down without argument,
usually within a few days. The same channel works for any other concern about
this project.

## Reporting a problem

If you believe something in this repository infringes your rights, use the
channel in [Screenshots and rights holders](#screenshots-and-rights-holders)
above. What you name is removed while the claim is assessed. The project has no
interest in hosting anything it should not.
