---
status: re-first
titles: [pulse, pure, hd]
updated: 2026-11-30
summary: "PS2 pitch arithmetic, HD pitch runtime trace and volume byte, Doppler, and three unnamed child-cue functions"
---

# Audio: race SFX plays on all three titles

2026-08-23. The evidence is in [psp-audio.md](../../docs/formats/psp-audio.md#a-cue-owns-a-run-of-the-command-table); this row is what is not there. **The cue-to-waveform blocker was one division** - `first_command = *(u32 *)(cue + 0x08) / 8` - and the base was settled by running seven candidates against every bank, only one of which makes the cue runs **tile the command table exactly** (83/83 banks, 1,282/1,282 cues). **PS2 and Pure came free**: 44 and 29 banks, accepted unmodified, same paths and cue names. **Two corrections to shipped claims:** (1) "Pure ships no `SBlk`" was a magic scan at offset 0, where the magic sits at `0x18`; that scan finds nothing on a Pulse disc either - **a magic-scan miss is only evidence against a positive control**, which the test now asserts. (2) `+0x0e`'s `0x80` means **NOT** ADPCM: `Sas_QueueSetVoice`'s only use of it is to print "THIS SYSTEM ONLY SUPPORTS ADPCM VOICE DATA", and 0 of 916/985/461/461 spans set it on the four discs. **Six cues are wired**, each with a recovered call site; ~1,280 more are decoded and deliberately unwired. **Three stated approximations, flagged where a reader hits each**: the sample rate is not recovered; which alternate sounds - decoded on HD 2026-08-27, corroborated on PSP 2026-09-04, wired into `Banks::pick` 2026-09-04; `~ENGINE`'s pitch is read as cents. Positional audio landed 2026-08-24; the circuit's own emitters are wired since (`track-sound-emitters.md`).

## Open

- The PS2's own pitch arithmetic is unread (`SCREAM.IRX`); its byte-identical banks play through the PSP
  walk.
- HD's pitch walk has no runtime trace (an RPCS3 breakpoint at `_opd_FUN_0060e3d0` would settle it), and
  HD's volume byte reads `-27..=127` against the PSP's documented `60..=127`, unresolved
  ([sound.md](../../docs/ghidra/functions/ps3-hdfury-eu/sound.md#the-pitch-hds-own-scale-and-base-rate-2026-09-16)).
- The engine cue's Doppler term is not carried.

## Next Steps

- `FUN_0898f6a4` (the branch's "existing instance" lookup), `FUN_089929a4`
  (the parent-child link) and `FUN_08993944` (the kill) are the three the
  child opcodes lean on and are unnamed; the seven opcodes the Pulse banks
  use with no named handler (`0x0a`, `0x16`, `0x17`, `0x18`, `0x1c`, `0x28`,
  `0x2b`) are 65 of `Data.wad`'s 2,881 commands. See
  [sound.md](../../docs/ghidra/functions/psp-pulse-usa/sound.md#not-determined).
