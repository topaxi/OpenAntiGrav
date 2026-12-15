---
status: blocked-maintainer
titles: [2048]
updated: 2026-12-11
summary: "A real Vita .vpk dump of 2048 has not been read; ask the maintainer for one to test against"
---

# A real Vita `.vpk` dump is untested

2026-10-07, lane `direct-read`. What landed: a Vita `.vpk` read in place with its patch and DLC
([vita-package.md](../../docs/formats/vita-package.md)). What did not, and why.

## Open

- **A Vita `.pkg` stays refused**: this project does not decrypt
  ([legal.md](../../docs/overview/legal.md#no-circumvention)).
- **A real NoNpDrm `.vpk` has not been read.** The `.vpk` reader is proven on ZIPs
  built from the extracted folders with the system `zip`. A real dump may carry a
  layout the stand-ins do not (a different top folder, `work.bin`, a vpk of an
  already patched game with the patch merged into the base).
- ~~A deflated multi-gigabyte `data.psarc` is refused.~~ **Landed (`vpk-seek-index`)**:
  read through a seek index ([vita-package.md](../../docs/formats/vita-package.md)).
  Left: later starts of a compressed set are 0.2 s slower than a stored one's (spans
  are inflated one after another; `oag_thread::par_map` over a large read is the
  idea), and no Deck or SD card was measured.
- ~~The PS4 Omega `.pkg` is not read in place.~~ **Landed 2026-10-07 (`ps4-pkg`)**:
  `oag_disc::ps4_pkg`, [ps4-package.md](../../docs/formats/ps4-package.md). Every byte of
  all 25 files equals the `LibOrbisPkg` extract; a race frame is identical. Still open
  from it: per-file PFSC and scattered block lists have no sample on either package;
  a retail PS4 package is untested; `LibOrbisPkg` is LGPL-3.0, not MIT as `legal.md`
  said (corrected, the maintainer approved the keys on the MIT premise).


## Next Steps

1. Ask the maintainer for a real NoNpDrm `.vpk` of 2048 and run
   `crates/2048/tests/vpk_ground_truth.rs` shapes against it (15 minutes).
