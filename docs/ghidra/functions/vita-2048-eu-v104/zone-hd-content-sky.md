# The sky and the billboard slots of a Zone-family race on an HD-lineage circuit

`Environment_Load` (`0x8102f6d0`, [zone-environment-fallback.md](zone-environment-fallback.md)) records two
bytes that the sky draw and the billboard binding both read. Static reading (2026-12-22); the Omega section at
the end is the same law in Omega's executable.

## The two bytes

- `DAT_816a4d80`: 1 when the mode is Zone-family (`GameMode_IsZoneFamily`, `0x810018d4`: modes 6, 13, 14 and 21
  of `*(DAT_8153fc40 + 0xe4)`, plus the event checks in that function), written at `0x8102f742`; 0 otherwise
  (`0x8102fdd4`). Confidence 82.
- `DAT_816a4d84`: cleared at `0x8102f776`, set to 1 at `0x8102fe1a` when the circuit's own
  `art\source\environments` or `art\published\environments` tree is found. It stays 0 when the loader falls back
  to HD's content (`Environment_LoadHDFuryContent`, `0x8102493c`). Confidence 82.

So `zone family and no own environment tree` is HD's ported circuits.

## The sky

The per-frame render function (`FUN_8101bc7a`), when `LightingSchema + 0x4f7` asks for a sky, draws
`FUN_81019016` while `DAT_816a4d80 == 0`, and otherwise calls `Sky_DrawZoneSky` (`0x8101b24e`). That function
draws `Sky_DrawGradientDome` (`0x8102405c`) when `DAT_816a4d84 == 0`, and the circuit's own path (`FUN_8104539a`)
when it is 1. The lens flare is drawn after either. Confidence 80.

`Sky_DrawGradientDome` draws 18 segments of 20 degrees with two packed colours lerped by the stage blend weight
`DAT_8151c048`, from the words `Zone_BlendStageWipe` (`0x81028a20`) writes at `0x815d3200` to `0x815d3238`
(the stage's `Sky horizon colour` and `Sky zenith colour`). Its program is `ZoneSky_vp` / `ZoneSky_fp`, registered
in `FUN_81029238`. No `zoneSky` texture name is in the image, so no sky file is swapped. Confidence 80.

**Frame.** `2048-vita/zone-dlc-vineta-k-z5`'s original draws a flat neutral grey, cloudless sky on a circuit whose
own sky is clouded. It corroborates the dome; it does not test the colours.

## Billboard slots

`Billboard_BindSlotTargets` (`0x81015006`, the track load's caller `FUN_8121bce2`, called right after
`Environment_Load`) walks the materials named `billboard<N>`. Slot 8 takes the start gantry's surface. For the
others: while `DAT_816a4d80 == 0 || DAT_816a4d84 != 0` each takes its own per-slot target
(`0x815c46e4 + (N - 1) * 0x970`); otherwise all take the one target `Zone_SharedBillboardTarget` (`0x81026f46`)
returns, `0x815d2f98`. Confidence 82.

The same conditions gate sky and billboards, so a circuit with its own environment tree keeps its own sky and
adverts in every mode.

**Not read:** what the Vita draws into the shared target. The Zone frame above shows bars on the billboard;
ours binds the grid without them (`zone_equaliser_bars` is off on 2048, read on HD only).

## Omega (patch 1.07)

Same law in `eboot.bin`. Addresses are the 1.07 patch's and are not rows in the Omega `names.tsv`.

- Loader `FUN_0162a390`: modes 6, 13, 14 and 21 (`ADD EBX,-6; CMP EBX,0x10; MOV EAX,0x8181; BT EAX,EBX`,
  `0x0162a4a9`), flag `DAT_02009384` (set `0x0162a572`); own-environment flag `DAT_02009385` (set `0x0162a8d2`).
- Dome `FUN_01610410` (18 segments, colours at `0x0221ab60` to `0x0221ab90`, weight `DAT_019a80d8`), body skipped
  when `DAT_02009385 == 1`; its callers `FUN_015f2d30` (`0x015fe64f`) and `FUN_01606410` (`0x016072a8`) require
  `DAT_02009384 == 1`. No `zoneSky` texture name is in the image.
- Billboards `FUN_013bc180` (`0x013bd6f0`): slot 8 its own; `DAT_02009384 == 1 && DAT_02009385 == 0` binds the
  shared target `0x01ed6460`.

Confidence 80, static. **Frame:** `omega/zone-vineta-k-z5`'s original is the `wipeout_pc` native port, not a
console; it shows a smooth cloudless sky, bright peach rather than the grey HD's stage table authors. The hue
difference is unexplained and ours was not tuned to it.

## In this engine

`oag_title::ZoneFallback::stage_sky` and `detonator_shares_billboards`, set on 2048 and Omega: a race whose grade
came from the title-wide fallback draws the dome in place of the circuit's sky in Zone, Zone Battle and Detonator,
and in Zone and Detonator binds the shared target to slots 1 to 7. Both executables bind it in Zone Battle (mode 13)
too; ours does not yet, on any title. Its quads stay off the Zone grade, which is **inherited from
HD's authored flag**. Tests: `zone_fallback_ground_truth`.
