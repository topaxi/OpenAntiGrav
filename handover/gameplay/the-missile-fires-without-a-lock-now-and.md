---
status: re-first
titles: [pulse]
updated: 2026-12-25
summary: "Does an AI craft have a lock bit (entity+0x860)? Plus a few small reticle and ending differences"
---

# Lock-on and missile endings: what is left

The unguided shot, the 3 s self-detonation, the 0.8 s lock hold and both reticles (the
LeachBeam's own law included) are built:
[missile.md](../../docs/ghidra/functions/psp-pulse-usa/missile.md),
[lock-sight.md](../../docs/ghidra/functions/psp-pulse-usa/lock-sight.md),
[hud.md](../../docs/ui/hud.md).

## Open

- **Whether an AI craft has its own `entity+0x860` lock bit.** `HudSight_Update` is the only
  writer found and nothing read says it runs for anything but the HUD's craft. If it never does,
  every missile an opponent fires in the original takes the no-lock arm, and our opponents
  (geometric lock, no hold, see `RaceSim::fire_missile`) shoot better. `Ship_FireHeldWeapon`'s
  and `HudSight_Update`'s callers return no xrefs (probably a function-pointer table).
- `MissilePool_DestroyRemote` (`0x08868a10`) calls the blast force on its "died on nothing"
  branch and the local `MissilePool_Update` does not. Unresolved.
- `HudSight_Update`'s gate (`hud->view->0x48 == 2` or a homing missile of mine) read literally
  would never show the reticle while only holding a Missile; ours gates on a lockable held
  weapon with a target.
- The far-target alpha (96/255) is not reproduced, and the reticle projects at 480x272, so it
  drifts off the original's aspect on a wider display.
- The expiry branch plays `_DAT_00278950`, `"SHURIKENEXPL"`, where its neighbours play missile
  cues (60: a copy-paste in the original).

## Next Steps

1. Resolve the callers of `HudSight_Update` and `Ship_FireHeldWeapon` to answer the AI lock.
