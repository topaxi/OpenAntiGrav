---
status: re-first
titles: [pure]
updated: 2026-12-15
summary: "Pure DLC is no longer decrypted (2026-12-15); the trailer-key work is stopped, TEST.bin and the download check stay open"
---

# Pure's DLC packs: encrypted, skipped, decrypted ones mount

2026-12-15. Wipeout Pure's seven PSN packs ship encrypted and the engine no
longer decrypts them (project decision: we do not break or decrypt any copy
protection or DRM; [ADR-0116](../../docs/architecture/adr/0116-no-decryption-of-pure-dlc.md)).
`oag_formats::pure_dlc`, the key table and the `keys` parameters are gone. A pack
the player supplies already decrypted mounts for Pure only (`pi.wad` routes it);
an encrypted zip is skipped with one warning and listed as data
(`oag_source::dlc::Scan::encrypted`). Evidence and routing:
[`docs/formats/dlc-pack.md#pures-packs-are-encrypted`](../../docs/formats/dlc-pack.md#pures-packs-are-encrypted).
A later lane adds a notice screen from that data.

## Open

- **The 256-byte trailer's own key**: closed by the 2026-12-15 decision. The
  structure recovered (`DlcPack_Load`, `DlcTrailer_Validate`,
  `DlcTrailer_ExtractKey`, an RSA-shaped step) is on
  [dlc-download-check.md](../../docs/ghidra/functions/psp-pure-eu/dlc-download-check.md);
  no work is planned to recover the trailer's plaintext.
- **`TEST.bin`**'s actual role: **narrowed, 2026-09-15, not fully closed.**
  `BOOT.BIN`'s own `WowDownload_VerifyPackFiles`
  (`psp-pure-eu` `0x08955494`, `psp-pure-usa` `0x08955b44`) checks that
  `TEST.BIN` exists alongside `PI.WAD`/`ICON0.PNG`/`PARAM.SFO`/`PIC1.PNG`
  before treating a PSN pack download as complete - a plain file-existence
  probe, never a content read. See
  [dlc-download-check.md](../../docs/ghidra/functions/psp-pure-eu/dlc-download-check.md)
  for the full trace. This is real, evidenced use of the file, but it
  **weakens rather than confirms** the savedata-signature hypothesis below:
  the code that manages this exact five-file bundle only ever asks whether
  `TEST.bin` exists, never opens it. Whichever code (if any) reads its 16
  bytes is a different, still-unlocated call site - possibly none at all in
  `BOOT.BIN`, since neither it nor Pure's PRXs import any NpDrm or KIRK
  primitive (`docs/formats/dlc-pack.md`), so real PSN content validation may
  be entirely system-side.

  **The previous "gap" this bullet described was a relocation bug, not an
  import-stub convention problem - closed 2026-09-15.** The 2026-09-04 pass
  recorded here found zero callers of `sceUtilitySavedataInitStart`'s stub
  and zero callers of a known-must-be-called control
  (`sceCtrlReadBufferPositive`), on both `pure-eu` and `pure-usa`, and read
  that as `get_xrefs_to` failing to see through this binary's import-stub
  calling convention. It was actually the pre-2026-09-07 Allegrex relocation
  bug documented in `docs/ghidra/workflow.md` ("Why a PSP import silently
  loses every relocation") - already known to have broken `psp-pulse-eu`/
  `psp-pulse-usa` the same way, but not until now checked against Pure's own
  two databases. Both are confirmed fixed: `get_xrefs_to` on
  `sceUtilitySavedataInitStart`'s stub now returns a real caller on the first
  try, on both regions, with no workaround needed. **The stub addresses this
  bullet used to cite (e.g. `0x08a76dfc`) were never Pure's** -
  `data/ghidra/psp-imports.tsv` is `psp-pulse-usa`-addressed only
  (`scripts/apply-ghidra-names.py`'s `BINARY_PROGRAMS` mapping); Pure's own
  stub is at `0x08a42798` (`pure-eu`), found by running
  `scripts/resolve-psp-imports.py` directly against
  `data/extracted/psp/pure-eu/PSP_GAME/SYSDIR/BOOT.BIN`. The
  `SceUtilitySavedataParam.key[16]` idea from the old text is neither
  confirmed nor ruled out - on `pure-eu`, the caller chain from that stub
  goes to an unrelated feature (see the trailer bullet above), so it was
  never reached; `pure-usa`'s own chain exists (its stub has a caller too)
  but was not traced.
- **Region-selectable DLC**, raised independently while this thread's evidence
  was being gathered: Pure's packs (and potentially others, per
  [ADR-0021](../../docs/architecture/adr/0021-region-independent-dlc.md)'s
  region-independent mounting) may carry region-specific assets - e.g. the
  256-byte trailer being *per-region* rather than per-pack hints the payload
  itself could differ by region too, not just the key. Only EU packs are in
  `data/dlc/` right now, so this project cannot check that claim this
  session - would need JP/US copies of the same pack to compare payloads.
  If confirmed, mounting needs a way to prefer one region's copy over another
  when both are present, rather than pure first-mounted-wins.
- **`data/dlc/` is one flat folder for every title in the lineage.** Working,
  but a maintainer's own download folder mixes Pulse's and Pure's zips by
  eye only; a per-title subdirectory convention (`data/dlc/pulse/`,
  `data/dlc/pure/`) was raised as worth considering. `dlc_search_path` and
  its `MAX_DEPTH = 2` walk already support that layout with no code change -
  this is a `data/README.md` convention decision, not an implementation task.

## Next Steps

- **The `sceUtilitySavedataInitStart` lead is a dead end for this thread on
  `pure-eu`**, chased 2026-09-15: its caller there belongs to a ghost-replay/
  profile savedata dialog, not the DLC download path. `pure-usa`'s equivalent
  chain exists (its stub has a caller too) but was not chased - lower
  priority now that a better lead exists (next bullet). See
  [dlc-download-check.md](../../docs/ghidra/functions/psp-pure-eu/dlc-download-check.md)
  for the trace, and note its addresses supersede this thread's - the
  `0x08a76dfc`-style stub addresses recorded above are `psp-pulse-usa`'s, not
  Pure's own.
- **The game's own XTEA cipher, the pack loader, and the trailer's RSA-shaped
  protection are all now found in code**, confirmed on both `pure-eu` (this
  project's preferred RE target for Pure) and `pure-usa`, all in
  dlc-download-check.md: `Xtea_EncryptBlock`/`Xtea_CryptBuffer` (the payload
  cipher, matching the cipher this project removed on 2026-12-15 structurally),
  `DlcPack_Load` (splits `[payload][trailer]`, was `FUN_088a3118`/
  `FUN_088a3ba8`), `DlcTrailer_Validate` (magic string / `SDRM` tail / digest
  checks, was `FUN_088a9818`/`FUN_088aa008`), `DlcTrailer_ExtractKey` (reads
  the per-pack XTEA key from trailer offset `0xb4`, was `FUN_088a6b0c`/
  `FUN_088a7588`), and `Bignum_ModExp`/`Bignum_Compare` (the RSA-shaped
  recovery math, exponent `65537` confirmed identical on both regions,
  modulus candidate `0x08aa64fc`/`0x08aacaf4` - genuinely different bytes
  between regions, a second confirmation of `keys.txt`'s "region-specific"
  wording). Together these are a structural answer to both this bullet and
  the previous one, matching `keys.txt`'s own comment almost word for word.
  `pure-usa`'s `DlcTrailer_Validate` has one confirmed real divergence from
  `pure-eu`'s: its `SDRM`-tail version byte accepts only `0x04`, not `0x04`
  **or** `0x05`.
  **What's left is exact operand width and memory layout, not more
  decompiling of new functions** - a 128-byte swap (`FUN_088abf78`) and a
  256-byte modexp operand count (`Bignum_ModExp`/`Bignum_Compare`) disagree,
  and two exhaustive offline arithmetic sweeps across the plausible
  combinations (`tmp/rsa_trailer_test.py`, `tmp/rsa2048_trailer_test.py` -
  gitignored, not committed) both came back negative without a known-good
  positive control to validate the harness against. **The concrete next
  step is a live memory dump** - break in PPSSPP at `DlcPack_Load`'s entry
  and at the `Bignum_ModExp` call, dump the trailer copy and whatever
  `local_128` resolves to in `FUN_088a7704` - not another round of static
  reading.
- If JP/US copies of any pack turn up, diff their decrypted payload against
  the EU one to settle the region-selectable-DLC question one way or the
  other before building any UI for it.
