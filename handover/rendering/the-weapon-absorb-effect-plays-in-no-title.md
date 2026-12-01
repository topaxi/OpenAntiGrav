---
status: ready-to-wire
titles: [all]
updated: 2026-12-01
summary: "Open: Pure templates held off, Pure ground ring, HD burst low at 0.3/0.75 s (three absorb-only draw groups unread), 2048/Omega unpaired, PS2 bar"
---

# The weapon-absorb effect: built on every title, what a player still sees differently

The user, who plays the originals, reported on 2026-09-17 that the absorb effect did not play in any title. It does
now: the burst on every title (`oag_raceplay::absorb`, `RaceView::play_absorb_feedback`), Pulse's hull overlay
(`oag_fx::hull_overlay`), HD's absorb shell (`oag_fx::absorb_shell`), Pulse's HUD flash. The first matched pairs of a
real absorb on the player's craft were taken on 2026-11-09 (Pulse, Pure, HD); method, tables, frames and the ranked
differences are in [`weapon-absorb-pairs.md`](../../docs/rendering/weapon-absorb-pairs.md). The older frames this
thread cited are gone.

## Open

Re-paired on a second machine on 2026-11-09 (`absorb-fx-wire`); numbers and commands are in
[`weapon-absorb-pairs.md`](../../docs/rendering/weapon-absorb-pairs.md), "Fixes and re-pairs on a second machine".

- **Landed.**
  - Pure draws the hull overlay (`FUN_0886e954`, Pulse's law; craft-box luma at 0.5 s: original +12.9 and +14.5, ours +6.6 before and +14.3 after).
  - HD's shell is halved by the program's `/2` and reads the craft's scene block (shell alone at 1.0 s: original +5.8, ours +13.1 before and +5.8 after).
- **Pure.**
  1. ~~The burst's shape~~ (landed): Pure's class-6 streak is Pulse's pool bar (`oag_title::Effects::pool_bars`,
     `psp-pure-usa/particle-bars.md`); wide soft purple shafts now, not 1 to 2 px white-cored lines. Still different: ours radiate where the
     original's rise mostly vertically, ours are more magenta, and ours lingers at 0.75 s (+7.7 against +3.1, the node stagger).
  2. The nose and wingtip bloom, the ground ellipse: `ring1` and `glow` have Pulse's draw (`FUN_08875138` and three more, static 85,
     `psp-pure-usa/particle-bars.md`, "The template draw"). `oag_title::Effects::templates` plays them (machinery landed, **no title lists it**): craft box at 0.5 s original
     +18.3, ours +11.3 muted and +15.2 on, but 0.75 s is +17.0 on against +3.1 (muted +7.7), so Pure keeps them off. The stagger is not the cause (a node delay
     that gates update and draw, as ours). Open: why one faint glow, and what draws the ground ellipse. PPSSPP 1.20.4 breakpoints armed after the ship-update loop
     deliver late; use the passive recipe on the particle-bars page (screenshot plus a RAM scan for template particles at `Ship_UpdateWeapons` stops).
  3. The HUD flash: `FUN_08925f4c` writes `*(_DAT_0005364c + 0x98) = 0xff`; what it draws is unread.
- **HD.** Re-paired 2026-11-30 (`absorb-hd`) on the matched camera: the October grid state's player is the **standard Feisar**
  (`--team feisar`; `--variant` does nothing on HD), and the original flies the Far rig, which ours replays through `--camera-pose`.
  Numbers: [`weapon-absorb-pairs.md`](../../docs/rendering/weapon-absorb-pairs.md), "HD on the matched camera and the standard Feisar".
  1. ~~The shell's colour~~ (landed 2026-12-01): the tap is decoded on fetch (nibble 7) and the shell honours its material's cull bit;
     at 1.0 s ours +5.7 / blue minus red +9.8 against the original's +5.3 to +7.9 / +11.0 to +12.3 (before +12.5 / +7.8).
     ~~The mesh~~ (settled): ours reads the right one; the original's 6,692-triangle count is its front faces.
     ~~The alpha~~ (settled): `c[464].x` is the fade, as ported.
  2. The burst: ~~+7.7 against +21.4~~ (settled: +18.4 to +23.4 at 0.5 to 0.75 s, two boots). ~~`kColourScale`~~ (read: 1.0 on every
     particle draw, colour law as ours, no gain). ~~The `glow` template~~ (landed 2026-12-01: 0.5 s +10.7 to +22.8 against +18.4 to +22.3).
     Open: 0.3 s (+9.2 against +12.5 to +14.6) and 0.75 s (+11.0 against +19.3 to +23.4). The original's absorb frame holds three
     absorb-only draw groups ours lacks (7 draws of one 318-triangle mesh with a per-draw fade, 6 draws sampling a blurred scene copy,
     6 small fans), source unread; and the glow's lifetime is not compared. `weapon-absorb-pairs.md`, "HD: the burst's glow template".
  3. ~~The `DAMAGE` and `Absorb` labels~~ (settled): they are the held-pickup prompt, not the absorb's (a grant with no press shows them).
     Ours prints the held pickup's name there instead: a held-pickup HUD difference, not an absorb one. **Open, for a HUD lane**:
     draw HD's held-pickup prompt (the two labels, their connector bars and fade; sprites in HD's HUD data, timing needs one grant capture).
- **Pulse.** ~~The energy bar~~ (landed, `weapon-absorb-pairs.md`, "Pulse: the energy bar" and "Pulse: the stamp's bright pass reads the framebuffer"):
  the GE dump settled it, the fill stamps the glow mask (`0xff`, both blink halves) and there is no white layer, and the stamp pass reads the
  HUD target under the rectangle; ours reads 207 and 239 to 244 against 207 and 237 to 242, off-half RGB `(228, 242, 236)` against `(228, 242, 235)`
  (the original frames are gone: the original column is the earlier section's). The PS2 draw is undumped and its bloom chain has no stamp pass. HD, 2048 and Omega keep the flat white copy
  (`AbsorbGlow` is `None` for them; their draws are undumped).
  The first 0.3 s of the hull are one to two frames late and 20 % dim.
- **2048 and Omega: unpaired.** The shell fix is not checkable (neither draws a shell, their archives are not censused for an
  `AbsorbEffect` model, and their programs are GXP and PS4 bytecode that `ps3-microcode.py` does not read). 2048 has no recovered held-slot or absorb address (HD's are `0x000d9398` and
  `ship+0x5edc`); Omega has none either and its Racebox weapons row is not walked.
- **Not investigated:** AI absorbs, the PS2 port (VIF hull batches have no GE input coordinates to project), the Pulse overlay residuals
  (`LessEqual` for `EQUAL`, the per-mesh gate, the airbrake projection), the LeachBeam overlay (`leachbeam_surface.mip`), HD's cockpit shell
  (`vr_absorbinternal_cockpit`), and the sound gate (Pulse plays `ABSORB` only when the hull has collision-fx nodes, the port always).

## Next Steps

0. ~~Rule out the chase camera's distance setting~~ (settled 2026-11-30, false): the original flies Far, ours replays its camera, the
   crafts are the same width (ratio 1.00), and the 1.5x was ours' 1920x1080 frame beside the original's 1278x718 unscaled.

2. ~~HD shell tint, mesh and alpha~~ (landed 2026-12-01).
3. HD burst: ~~re-shoot~~, ~~`kColourScale`, count and size~~, ~~the glow template~~ (landed). Next: find who draws the three other absorb-only groups. Read (Ghidra, through the lead): the callers around `Ship_PlayAbsorbFeedback` (`0x000d9398`) and the shell code for a mesh drawn seven times with a per-draw fade and a pass that samples the downsampled scene; capture: dump their vertex data with the `DRAW_ARRAYS` hook extension (`weapon-absorb-pairs.md`) to place them on the craft. Then compare the glow's lifetime at 0.75 s.
4. Pure templates: the passive RAM scan on the particle-bars page to read how many template particles the original keeps at 0.5 and 0.75 s, then list `WO_WEAPON_ABSORB` in `Effects::templates` and re-pair.
5. (Both titles' `WO_WEAPON_ABSORB` carry HD's `glow` template, muted in ours: wire it with the first absorb pair of each.) 2048: read `Ship_PlayAbsorbFeedback` and the pickup slot in the 2048 eboot, then the HD recipe with a `/proc` write. Omega, on the
   `wipeout_pc` native port (not shadPS4): (a) read the absorb function and the player's pickup record in the Omega eboot (Ghidra,
   held by the lead; HD's are `0x000d9398` and `ship+0x5edc`, Omega's AI held id is at `+0x44`, `weapon-ai-fire.md`); (b) census
   Omega's archives for an `AbsorbEffect` model per team and its material (does it carry `ShieldColour` and the cull bit?); (c) extend
   `scripts/wipeout-pc-omega-pair.py` to turn Weapons on in Race Box and, at the grid, write the held pickup and press circle through
   `/proc/<pid>/mem` (the port's memory is readable there); (d) a control and three absorbs on one boot, scored on the craft box as
   HD's. Estimate: (a) and (b) an hour each, (c) and (d) half a day. 2048 shares the work through Omega's reading of 2048's readers.
