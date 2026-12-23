---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-23
summary: "Detonator on 2048/Omega: EMP light, hull scale, captures, a parity sweep of HD-only fixes"
categories: [gameplay, rendering]
---

# Detonator on 2048 and Omega: what the HD drive left for a later drive

The 2026-11-25/26 Detonator drive focused on HD. These are the lanes it drew up for 2048 and Omega and deferred
(maintainer, 2026-11-26). Each was scoped from a merged lane's report; the evidence is on the doc pages named.
The main thread is `detonator-races-its-stages-without-mines-emp-or-auto-speed.md` in this directory.

## Open

- **EMP light barely shows (opus, about half a day, Ghidra plus discs).** Both titles submit the EMP light
  `(0, 5, 10)`, range 50 (2048 `0x811e8650`, Omega `0x0133c150`). On 2048 ours changes 0 pixels; on Omega it
  changes at most 84, against about 31,000 on HD. HD's cyan wash is an HD-only Zone path, and the originals pick up
  to 6 lights per drawable, so theirs is not hull-only. Which GCN/GXP shader adds it is unread
  (`docs/ghidra/functions/ps3-hdfury-eu/detonator-emp.md`).
- **Omega's sprite sheet is nearly full.** A new effect with a large picture can push others out; the test
  `an_omega_race_places_every_sprite_and_skips_what_its_mode_never_fires` covers single race, Eliminator and Detonator.
- **Hull scale (sonnet, needs a frame).** 2048's camera constructor writes the same 0.7/0.9 pair statically
  (`docs/ghidra/functions/vita-2048-eu-v104/camera.md`). Wire `Detonator::hull_scale` `Some(0.63)` for 2048 and
  Omega once a Vita3K or shadPS4 frame measures the hull matrix; it is measured, not inferred.
- **Captures against the originals (sonnet capture, Vita3K/shadPS4, about a day).**
  - The cannon bolt follows HD's law on both (static, confidence 85).
  - The wall-hit spark fires on the last-wall death with HD's orientation (confidence 80); its spawn offset is HD's, unmeasured here.
  - The visualiser ring: 2048 draws a faint pale lavender two-band ring, HD a ragged violet band, Omega small saturated violet circles.

  None has an original frame yet (`docs/ghidra/functions/ps3-hdfury-eu/detonator-cannon.md`, `detonator-mine-draw.md`).
- **Parity sweep of HD-only fixes (sonnet, no emulator).** The mine's inline tangent (checked, differs) and the
  cannon round's surface normal (shared code) are recorded on their pages. Left:
  - the hull charge shells: 2048 and Omega author `Charge1`/`Charge2` too (`detonator-ammo-gauge.md`, "The plasma
    shells on 2048 and Omega"); their writer is unread, so nothing drives them;
  - the Zone glass alpha from the grid's red: not checked, their glass programs are unread.
- **Mine draw.** The 2048/Omega mine rim draw is not wired and their mine programs are unread. The music envelopes
  that drive the mines (`--detonator-mine-envelopes`) cannot be read from either title's memory yet, so a 2048 or
  Omega mine pair cannot carry them (see `docs/ghidra/functions/ps3-hdfury-eu/detonator-mine-material.md`).

## Next Steps

1. The EMP light read, opus: it is the most visible gap. A player fires the EMP and sees no light.
2. The parity sweep, sonnet: cheap and catches several small gaps at once.
3. One Vita3K/shadPS4 capture lane for the bolt, spark, blasts, ring and hull scale.
