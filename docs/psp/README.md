# PSP

Findings specific to the PlayStation Portable releases.

| Document | Covers |
| --- | --- |
| [Allegrex and the VFPU](allegrex-vfpu.md) | **Read first.** Stock Ghidra mis-decodes PSP vector code |
| [Frame pacing](frame-pacing.md) | The original's timestep. It is **not** fixed. |
| [A frame of the original](original-frame.md) | What Pulse does per frame and once at load, and what a PSP build can take over |
| [Pulse disc layout](pulse-disc-layout.md) | Contents of the Pulse UMD, with findings |
| [Memory map](../ghidra/memory-maps/psp-pulse-usa.md) | The console's regions, `BOOT.BIN` section by section, where the named globals sit, and the heap arithmetic after boot |

## Key facts

- **`PSP_GAME/SYSDIR/BOOT.BIN` is an unencrypted ELF.** No decryption step is
  needed to start reverse engineering. `EBOOT.BIN` is the encrypted variant of
  the same program and can be ignored.
- UMDs use ISO 9660 with 2048-byte sectors.
- `UMD_DATA.BIN` in the root holds the disc serial as its first field.
- The VFPU is not IEEE-conformant for reciprocal and reciprocal square root,
  which is why bit-exactness with the original is a non-goal. See
  [ADR-0002](../architecture/adr/0002-determinism-model.md).

## Related

- [Pure](../formats/pure-status.md) uses the same disc structure and the same
  archive format, and is often the easier place to understand an ambiguous
  Pulse format. That page has its UMD's layout, and measures exactly how much
  of the Pulse format layer reads it unchanged.
