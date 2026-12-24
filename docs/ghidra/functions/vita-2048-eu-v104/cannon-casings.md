# The Cannon's casings, smoke and muzzle flash (2048, Omega)

Binary `eboot-vita-2048-eu-v104.elf`. Read 2026-12-24.

## The casings

`CannonBullet_Fire` (`0x811dda50`, confidence 80) runs once per round. It asks
`CannonBullet_SpawnMatrix` (`0x811dcff8`, 75) for a matrix, then, only when
`GameMode_IsHdLineage` (`0x81000930`) is false, spawns one effect there:

- `WO_SPENT_CARTRIDGE` (fourcc `0x434e4143`), or `WO_SUPER_CARTRIDGE` (`0x43534143`) when the
  firer's handling `+0x4c0 > 0` (the gifted magazine, [gift-cannon.md](gift-cannon.md));
- then `Psys_SetInheritedVelocity` (`0x812aa644`) with the craft's velocity
  (`(+0x128)->+0x5f84->+0x90`) times `1/60` times `0.75`: three quarters of the craft's motion,
  per tick. Confidence 80.

In an HD-lineage mode there is no casing. HD's and Pulse's executables hold no `CARTRIDGE`
string at all (searched 2026-12-24).

The matrix, by the craft's internal-view flag (`+0x55e7`):

- clear: the muzzle node (the bullet's `+0x104`, the `cannon_flash` locator), unmodified;
- set: the craft node (`+0x100`) moved `2.0` back along its forward row and `2.5` to the side
  by the round's side byte (`+0xec`), rotation kept.

The effects, both in `base/PSP2/data.psarc` (6800 bytes each), have two emitters: the casing
(one particle, 4x4 atlas, straight along the emitter's up, about `0.14` units a tick, gravity
`-0.003`, life 60 +- 10) and `Smoke` (30 degree cone, about `0.19`, gravity `-0.01`, life
50 +- 10). The smoke beside the craft in the original's frame is the casing effect's own.
Neither authors a sprite template.

## The muzzle flash

`CannonBullet_Update` (`0x811ddde4`, 75), while the round's age is below `0.1` s: roll
`random(0, 2 pi)`; size `random(0.25, 1.0)`, or `random(1.0, 2.0)` for a gifted round; the model's
third axis additionally times `random(0.7, 1.3)`; alpha a random `0x96..=0xff`. `CannonBullet_Draw`
([weapon-lights.md](weapon-lights.md)) draws the quad at half-size `size * 3.0`. Confidence 80.

So the plain Cannon's look ours took from HD ([cannon.md](../ps3-hdfury-eu/cannon.md)) is
2048's own too. Only the gifted range was missing (`CannonLook::gift_flash_size_range`).

One still frame cannot compare flash sizes: both games roll one each frame.

## Omega: applies, partly wired

`0x01353df0` holds the same casing law: both effect names (`0x01877dfb`, `0x01877de8`), only
when the mode word `DAT_0201280c > 0x16`, internal offsets `2.0`/`2.5`, velocity times
`0.012500001`. Confidence 75. **Not wired**: this loader has no per-event HD-or-2048 mode on
Omega, so a trigger row would throw casings on HD campaign races too.

The gifted flash range is in `0x013565c3` (`r * 1.0 + 1.0` against `r * 0.75 + 0.25`, byte
`+0x2bc`), and is **ported** (`oag_omega::weapons::CANNON_LOOK`).

## Ours

`oag_raceplay`'s `cannon_casings` throws the effect on a round's first tick, render side only.
Ground truth: `cannon_casing_ground_truth`. Not read: the wall hit's second effect
(`0x811ddde4`, round state 5, a fourcc `0x43424f57` effect outside HD lineage).
