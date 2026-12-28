# A Pulse circuit's batches cull their back faces, and a trackside board needs it

**Question and falsifier (written before any capture).** Does a Moa Therma board near `[335.3, 3.7, 309.3]`
(a player's report, "flickering ad board", `tick 1800 speed 148.43 spline 5.03 height 4.17`) flicker in ours
from one cause, and does the original draw it steady? Falsified, for ours, if over 40 or more consecutive
frames every draw of the board is present in each frame and the board's pixels stay within a steady control
box's frame-to-frame step; falsified, for the claim, if the original's frames swing the same way.

**Result: true.** Ours drew every batch two-sided. The board is a front copy and a back copy in one plane,
and the original culls each batch by its own bit, so it draws one of them per side. Two-sided, the copies
z-fight and the board stipples differently on every frame. Confidence 85 for the cause (4 original captures
over 2 emulator loads, one frame sequence of ours that matches it exactly, an instruction-level read of the
cull state); 40 for the PS2 carry.

## The draw

Pulse PSP `Data\Environments\03_Track\track.vex` (the layout the report's pose reads in: spline `5.03`
forward, `5.04` reversed), the four arch boards at `(250,62,366)`, `(120,52,405)`, `(-29,49,444)` and
`(-201,49,486)`. The player's flicker is the second arch's ornament pill (`concentration shuuchuu2.tga`,
128x64, 54 triangles, centre `(119.9, 52.2, 405.5)`).

| Scene node | Section group | Triangles | Winding / picture | Draws in ours |
| --- | --- | --- | --- | --- |
| 868 | 57 | 54 | front, picture upright | yes |
| 929 | 63 | 54 | front, positions within 6.1e-5 (one or two ULP) of 868, same UV and colour | yes |
| 928 | 63 | 55 | **back copy**: winding reversed, `u` mirrored, a different texture on the arch's other face | yes |

All three batches carry `pass_mask & 0x20 == 0` (`oag_vex::vex::Batch::is_culled`, `GU_CULL_FACE` on:
[mesh-draw.md](../ghidra/functions/psp-pulse-usa/mesh-draw.md), "The plume is two-sided", confidence 90) and
`depth_bias 0`. The craft's own PVS mask in sections 47 and 48 names both 57 and 63, so **both copies are in
the visible set in the original too**: this is not a visibility toggle, and `oag_mesh::pvs::SwapConflicts`
does not (and should not) treat 57 and 63 as alternatives, because it needs bit-identical vertices.

## Why it flickered

`DrawCall::culled` carried the bit all along, but the circuit's `Drawable` was built with `cull_back = false`
and the per-draw culling twin existed for PS3 models only (`!model.material_state.is_empty()`). Every Pulse
`.vex` batch was therefore drawn two-sided: from the approach side the front copy (868, 929) lies *behind*
the back copy (928) by zero, and from there the two ornaments (upright and mirrored) alternate pixel by pixel
as the vertex transform rounds. The arch-top board shows the other symptom: ours drew the cyan copy mirrored
(its back, seen through), where the original draws the yellow and pink board readable.

## Measurement

Reproduction (ours): `oag-game pulse-psp --race --mode single_race --track 03_Track\track.vex --autopilot
--ticks N --screenshot` for N = 1880 to 1960, one run per tick. The autopilot is only a way to be there:
it passes within 3 units of the reported pose at tick 1917, speed 131. Metric: the share of pixels in the
pill's box (960x544 frame, x 400-560, y 100-190) that differ by more than 24 luma from the reference frame of
the same tick, the reference being the board drawn from node 928 alone.

| Ticks 1908 to 1923 | Share of pixels off the reference, per tick |
| --- | --- |
| Before (two-sided) | 1.9 2.4 9.3 11.3 9.0 8.9 5.2 8.6 13.0 9.3 11.7 12.4 13.4 13.7 12.5 12.9, mean 9.7 |
| After (`per_batch_cull`) | 0.0 on all 16 |

**Discrimination** (the same box, hide by scene node, scratch hook not kept): hide 929: no change; hide 928:
none of the stipple (868 and 929 never visibly fight, the same picture); hide 868: steady 12 % (928
alone, the mirrored ornament); a blanket back-face cull: identical to hiding 868 and 929. **What it is not:** a
PVS toggle (all three nodes are drawn every tick of 1880 to 1953; the set changes once, at tick 1954), an
animation, or a sort order (opaque list, one pipeline). A second, independent run holds the pose
(`--pose 333.8,3.5,306.7,0`, craft at rest, ticks 300 to 307): with two-sided drawing 1 to 9 % of the box changes
between consecutive ticks (6.9 8.6 2.1 1.1 1.5 1.8 6.7), with the cull 0.08 to 0.18 %, so the fight reacts to
sub-pixel camera settling, not to a clock.

**The original** (PPSSPP v1.20.4, software renderer, Moa Therma White time trial state, `psp-drive.py place`
then `psp-trace.py --camera --shot-every 1`): a craft placed at `(333.8, 3.5, 306.7)` facing the track
(trace pose `333.76 3.44 306.9`, camera `344.3 6.91 303.4`) draws one clean ornament where ours drew two,
and the arch-top board reads yellow and pink with its text the right way round. Moving at 104 to 121 u/s
across the reported pose, 12 consecutive frames in each of two placements (a reload between) show the pill
steady, with no speckle. A third run after a reload came up with the camera tumbling and was discarded.

## The fix

`oag_title::Looks::batch_back_face_cull` (Pulse PSP, measured) and `batch_back_face_cull_carried` (Pulse
PS2, inherited from the PSP): where either applies, the loader sets `Model::per_batch_cull` on the circuit's
model, and `mesh_render::build_with` builds the culling twin of the opaque, depth-prepass and cutout
pipelines for it, which the draws select by their own `culled` (the way HD's per-material cull has worked
since `hd-backface-cull`). The circuit's shine pass, a second `Drawable` over copies of its batches, carries the
flag so it culls what the base pass culls. Pads, plume, gantry and weapon models are untouched (the craft: "Hulls" below),
and blended draws already selected a culled or two-sided pipeline by `culled`.

**Before and after, 29 race pairs** (26 Pulse PSP time-trial and Zone, 2 PSP single race, the PS2 pair;
`compare-rerender-ours` on copies, same binary with the rule off and on, rmse against `theirs.png`): a pixel
moved on 26 of 29; rmse better on 13, unchanged on 15, worse on 1 (metropia-white, 0.0355 to 0.0356). Largest: de-konstruct-white 0.0869 to 0.0575 (a distant chevron board
the original draws dark red, ours drew pink and white), moa-therma-black 0.0417 to 0.0372, vertica-black
0.0361 to 0.0343, de-konstruct-black 0.0458 to 0.0451, fort-gale-black 0.1024 to 0.1013. The PS2 pair
moved 2 pixels (`0.1777` both ways): the PS2 circuit's batches author the same bit but the pair's frame
holds no board. No geometry vanished in any pair read (outpost-7-black and talons-black have more "worse"
than "better" pixels in a 100 by 70 region, and the frames show a stray speckle gone and nothing missing).

## Hulls (2026-12-27)

A player turning a craft on Ship Select saw black patches move over its wings. The hulls' batches author
the same bit and every `.vex` hull was drawn two-sided. The title rule
(`Looks::culls_batch_back_faces`) now covers the front end's craft (Ship Select, its stills) and every
race livery's hull and wreck. Debris, shields, plumes, pads and shadows are untouched.

**The cull alone does not clear Qirex.** Its thin wings are two-sided batches front and back whose depths tie
in the 480 steps the original draws Ship Select in (`preview/stepped_hull.rs`). The original never turns
this craft (the right stick is ours), so a turned craft is drawn at float depth, and the authored rest pose
stays the stepped one: the tie is in the original's own picture there, kept for that reason, and the
inner-wing glints it makes are absent while the craft is turned. A turned craft's dark faces are
also lit from the viewer ([selection-screens.md](../ui/selection-screens.md), "The player's turn of the craft
on Pulse").
Turned underside, Assegai, Qirex and Feisar, pixels above 25 % grey in the craft's box: 14,769 to 26,115
before, 1,629 to 4,120 after. At rest the cull moves 44 pixels of a 960x544 Ship Select still.

**Census** (`airbrake_flaps_ground_truth`, printed per team and file; culled of all opaque batches). PSP
race hulls: Assegai 11/11, Feisar 13/13, Triakis 13/13, AG-Systems 6/10, Piranha 6/10, Qirex 6/11, EGX
2/10, Goteki 2/10; Zone hulls 9/11; wrecks no opaque batch. PS2 authors far fewer: Qirex 0/19, EGX 0/19,
Feisar 0/22, Assegai 4/19, AG-Systems 7/16, Goteki 7/21, Triakis 10/19, Piranha 16/19, so the PS2 change is
small. A clear bit stays two-sided.

**Other titles.** HD, 2048 and Omega craft cull per material and are untouched. One view from below each
of HD and 2048 (`--pose 0,500,0,0 --camera-pose 3,493,3,...`): 2048's hull reads as a dark underside;
HD's shows lettering under the wing, not judged against the original. Pure: not wired, as for its circuits
(`Mesh_InitBatch` unread).

## Lineage

- **Pulse PS2**: carried from the PSP (the same `.vex` batch word), unmeasured there; labelled inherited.
  Checked on our side only: 53 % or more of the circuit's batches author the bit, the grid pair moves 2
  pixels, two autopilot frames on `03_Track` (ticks 1300 and 1917) move 1,918 and 11 pixels with no hole in a
  wall or the road, and the PS2 frame at the reported pose shows no stipple to remove (11 pixels). Not
  captured from PCSX2.
- **Pure**: off (`Rule::UNREAD`), checked and not wired. With the rule on, the four Pure race pairs move
  10, 34, 167 and 401 pixels and nothing vanishes, but vineta's rmse worsens 0.0699 to 0.0724 (a yellow `eur`
  sign, 333 pixels worse, 68 better) and nothing of Pure's draw state was read (`Mesh_InitBatch` is unread
  there). Open: a Pure circuit with a back-to-back board, and `Mesh_InitBatch` on Pure. The one
  exception is Vineta K's open sea, culled on its own reading ([water.md](water.md), "Pure: from
  below").
- **HD, 2048, Omega**: not applicable. They cull per material (`STATE_CULL`, `Model::honour_cull`), which is
  already wired; the circuit's boards there are not batch copies.

## Open

- The two coplanar front copies (868, 929) are drawn twice in the original too (the mask names both
  sections); harmless, the same picture to one or two ULP. The original's 16-bit depth would tie them exactly.
- `Batch::depth_bias` is applied now ([`depth-bias.md`](depth-bias.md)); it does not move the two coplanar front copies above, which carry `0`.
