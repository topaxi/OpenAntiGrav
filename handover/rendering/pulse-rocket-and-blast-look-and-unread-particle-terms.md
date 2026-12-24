---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Rocket flare haze, fireball look and craft-hit blast unmatched; extent law unread on PS2, HD and Pure"
---

# Pulse weapon blasts: what still differs

Sprites, streaks, atlas frames and the screen flash are wired. Evidence:
[particle-system.md](../../docs/ghidra/functions/psp-pulse-usa/particle-system.md),
[rocket-visuals.md](../../docs/ghidra/functions/psp-pulse-usa/rocket-visuals.md) (ranked gaps and
capture recipes), [screen-flash-callers.md](../../docs/ghidra/functions/psp-pulse-usa/screen-flash-callers.md),
[pob.md](../../docs/formats/pob.md).

## Open

- **Rocket:** in-flight flare haze and the fireball and smoke look differ (both re-first). The
  craft-hit blast `WO_ROCKET_EXPLO` is not captured at a matched state (needs an aimed hit in a
  Single Race). Ours detonated one tick late on 2026-10-30, not re-run.
- **Flash details:** the draw gate `g_display+0x5dec` is unread; the Quake's `A` edge as `left` is
  chosen; `flash::MODE_START` (kind 9) is unwired.
- **Streaks are built in world space**; the original pushes both ends to one view depth (chosen).
- **Unimplemented:** billboard roll, extents for shapes 2, 3, 6 and 8, the `+0x9ac` flag bits.
- **The extent law is Pulse PSP only** (plus HD's `WO_QUAKE`); PS2, the rest of HD and Pure keep
  `Effect::without_extents`, so the PS2 Quake blows out white. To lift it, read in each executable
  what `ParticleSystem_SpawnBurst` (`0x088f56c4`), `ParticleSystem_EmitLine` (`0x088fcfec`),
  `ParticleSystem_EmitSphere` (`0x088fd340`) and `Quake_Update` (`0x0891d268`, through
  `ParticleSystem_SetScaleParams` `0x088f44d8` into `ParticleSystem_DeriveScaledParams`
  `0x088f4910`) do on PSP. Find them from the `Data\Psys\%s.POB` and `WO_QUAKE` strings.
- `Quake_Update`'s basis second row reads an unread field of the struct handed to
  `AiTrack_LocatePosition`; world up is chosen.

## Next Steps

1. Aim one Rocket at a craft in a PPSSPP Single Race and capture the blast beside ours.
