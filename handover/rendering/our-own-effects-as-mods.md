---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-01
summary: "Rockets and trail hits are mods; contrails need a ribbon key kind; shield and weather stay settings"
size: S (30)
difficulty: medium (40)
---

# Our own effects as mods

Asked 2026-11-28: can our opt-in visual extras (GRAPHICS ADVANCED rows) live as mods instead of
settings, the way Detonator moved into `official-mods`? Not queued yet ("not now").

## Open

**What each extra is made of today**

| Extra | Setting | Made of | Fits a mod? |
| --- | --- | --- | --- |
| Wingtip contrails | `graphics.wingtip_contrails` | HD's ribbon config and texture, borrowed from HD, 2048 or Omega | partly: a ribbon, not a `.pob`/mod effect; would need our own ribbon and a second key kind |
| Boost zoom ring | `graphics.boost_zoom` | HD's numbers driving our own code (`oag_raceplay::zoom`) | no: code |
| Own shield | `graphics.own_shield` | procedural shell off the hull (`oag_livery::own_shield`) and `own_shield.wesl` via a pipeline override ([own-shield.md](../../docs/rendering/own-shield.md)) | no: geometry is engine code; a mod would be a switch plus a shader |
| Enhanced weather | `graphics.weather = enhanced` (Pulse) | wet road, splashes, spray, lens drift in `oag_raceplay::scenery_fx::weather` and `oag_fx`, one fallback splash sheet | no: mod shaders reach no road surface and no weather state |

Trail hits and rockets are official mods (`oag.trail-hits`, `oag.rocket-fx`) on the `[effects]` `as` field
([mods.md](../../docs/tools/mods.md#effects-that-take-over-a-trigger-effects-with-as)). A mod that needs `fallback/`
entries takes the LAN and replay identity with it (ADR-0100); `oag.rocket-fx`'s puff sprites are ordinary files and
stay out of it.

**No borrowing from another disc** (maintainer, 2026-11-28): where an extra is another title's
effect today (trail hits, contrails), the mod ships our own close match instead. So these mods
need no second disc, run on the one-disc web build, and need no `needs-titles`.

## Next Steps

1. Later users: Detonator's EMP (borrows the Repulsor's look,
   `handover/gameplay/detonator-on-pulse-leftovers.md`), any new effect of ours.
2. Contrails only with our own ribbon and a ribbon key kind; shield, weather and the zoom ring stay
   settings unless the maintainer wants them per-mod or replaceable.
