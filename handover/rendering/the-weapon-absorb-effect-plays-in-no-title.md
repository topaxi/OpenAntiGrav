---
status: ready-to-wire
titles: [all]
updated: 2026-12-01
summary: "Open: Pure templates held off, Pure ground ring, HD burst low at 0.3/0.75 s (three absorb-only draw groups unread), 2048/Omega unpaired, PS2 bar"
---

# The weapon-absorb effect: what a player still sees differently

The burst plays on every title, with Pulse's and Pure's hull overlay, HD's absorb shell and Pulse's HUD flash. Method,
tables, frames and the ranked differences are in [`weapon-absorb-pairs.md`](../../docs/rendering/weapon-absorb-pairs.md).

## Open

- **Pure.**
  1. Burst: ours radiate where the original's rise mostly vertically, are more magenta, and linger at 0.75 s (+7.7
     against +3.1, the node stagger).
  2. Nose and wingtip bloom, the ground ellipse: `oag_title::Effects::templates` plays `ring1` and `glow` (machinery
     landed, no title lists it; `psp-pure-usa/particle-bars.md`, "The template draw", static 85). Craft box at 0.5 s
     original +18.3, ours +11.3 muted and +15.2 on, but 0.75 s is +17.0 on against +3.1 (muted +7.7), so Pure keeps
     them off. The stagger is not the cause. Open: why one faint glow, and what draws the ground ellipse. PPSSPP 1.20.4
     breakpoints armed after the ship-update loop deliver late; use the passive recipe on the particle-bars page.
  3. HUD flash: `FUN_08925f4c` writes `*(_DAT_0005364c + 0x98) = 0xff`; what it draws is unread.
- **HD** (matched camera and standard Feisar, `weapon-absorb-pairs.md`, "HD on the matched camera and the standard
  Feisar"; the October grid state's player is the standard Feisar, `--team feisar`, and `--variant` does nothing on HD).
  1. Burst: 0.3 s (+9.2 against +12.5 to +14.6) and 0.75 s (+11.0 against +19.3 to +23.4) are low. The original's absorb
     frame holds three absorb-only draw groups ours lacks (7 draws of one 318-triangle mesh with a per-draw fade, 6
     draws sampling a blurred scene copy, 6 small fans), source unread; the glow's lifetime is not compared
     (`weapon-absorb-pairs.md`, "HD: the burst's glow template").
  2. **For a HUD lane:** draw HD's held-pickup prompt (the `DAMAGE` and `Absorb` labels, their connector bars and fade;
     sprites in HD's HUD data, timing needs one grant capture). Ours prints the held pickup's name there instead.
- **Pulse.** The PS2 draw is undumped and its bloom chain has no stamp pass. HD, 2048 and Omega keep the flat white
  energy-bar copy (`AbsorbGlow` is `None`; their draws are undumped). The first 0.3 s of the hull are one to two frames
  late and 20 % dim.
- **2048 and Omega: unpaired.** Neither draws a shell; their archives are not censused for an `AbsorbEffect` model and
  their programs are GXP and PS4 bytecode `ps3-microcode.py` does not read. 2048 has no recovered held-slot or absorb
  address (HD's are `0x000d9398` and `ship+0x5edc`); Omega has none either and its Racebox weapons row is not walked.
- **Not investigated:** AI absorbs, the PS2 port (VIF hull batches have no GE input coordinates to project), the Pulse
  overlay residuals (`LessEqual` for `EQUAL`, the per-mesh gate, the airbrake projection), the LeachBeam overlay
  (`leachbeam_surface.mip`), HD's cockpit shell (`vr_absorbinternal_cockpit`), and the sound gate (Pulse plays `ABSORB`
  only when the hull has collision-fx nodes, the port always).

## Next Steps

1. HD burst: find who draws the three other absorb-only groups. Read (Ghidra, through the lead): the callers around `Ship_PlayAbsorbFeedback` (`0x000d9398`) and the shell code for a mesh drawn seven times with a per-draw fade and a pass that samples the downsampled scene; capture: dump their vertex data with the `DRAW_ARRAYS` hook extension (`weapon-absorb-pairs.md`) to place them on the craft. Then compare the glow's lifetime at 0.75 s.
2. Pure templates: the passive RAM scan on the particle-bars page to read how many template particles the original keeps at 0.5 and 0.75 s, then list `WO_WEAPON_ABSORB` in `Effects::templates` and re-pair.
3. (Both titles' `WO_WEAPON_ABSORB` carry HD's `glow` template, muted in ours: wire it with the first absorb pair of each.) 2048: read `Ship_PlayAbsorbFeedback` and the pickup slot in the 2048 eboot, then the HD recipe with a `/proc` write. Omega, on the
   `wipeout_pc` native port (not shadPS4): (a) read the absorb function and the player's pickup record in the Omega eboot (Ghidra,
   held by the lead; HD's are `0x000d9398` and `ship+0x5edc`, Omega's AI held id is at `+0x44`, `weapon-ai-fire.md`); (b) census
   Omega's archives for an `AbsorbEffect` model per team and its material (does it carry `ShieldColour` and the cull bit?); (c) extend
   `scripts/wipeout-pc-omega-pair.py` to turn Weapons on in Race Box and, at the grid, write the held pickup and press circle through
   `/proc/<pid>/mem` (the port's memory is readable there); (d) a control and three absorbs on one boot, scored on the craft box as
   HD's. Estimate: (a) and (b) an hour each, (c) and (d) half a day. 2048 shares the work through Omega's reading of 2048's readers.
