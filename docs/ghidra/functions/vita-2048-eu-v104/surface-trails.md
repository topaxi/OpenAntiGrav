# What a craft tows over dust, tarmac and water (2048, Omega)

Binary `eboot-vita-2048-eu-v104.elf`. Read 2026-12-25.

## The three effects

`NativeShip_Init` (`0x812c847a`, [zone-craft.md](zone-craft.md)) builds three effects for every
ship, opponents included, when neither `GameMode_IsHdLineage` nor the Zone family holds, and holds
the emission of each at once (`0x812aa622`):

| Effect | Tag | Instance | Surface byte |
| --- | --- | --- | ---: |
| `WO_DUST_TRAIL_TARMAC` | `SURT` | `ship+0x75e4` | 11 |
| `WO_DUST_TRAIL` | `SURG` | `ship+0x75e8` | 10 |
| `WO_WATER_TAIL` | `SURW` | `ship+0x75ec` | 12 |

All three ride one matrix, `ship+0x75f0`.

## `Ship_UpdateSurfaceTrails` (`0x812ca96e`, confidence 92)

`Craft_Update` calls it once a frame (`0x812cba86`, its only caller). It returns at once in an
HD-lineage or Zone-family mode. Otherwise one trail is on when all of this holds:

- `ship+0x5638` is 1 or 2 (the ship's state; which two states is not read, 60);
- the ground contact's surface byte (`*(ship+0x5640) + 0x440`) is 10, 11 or 12, which picks the
  trail as in the table;
- the body's velocity squared (`*(ship+0x5f84) + 0x90`) is over `400.0`: 20 units a second;
- the craft is under 750 units from the camera (squared, `562500.0`) and either under 35
  (`1225.0`) or in front of it (the dot of the offset with the camera's `+0x20` row is negative).

The matrix is then the craft's own, with the second row replaced by the contact's normal
(`+0x430`), the translation by the contact's point (`+0x420`), and made orthonormal. The two
trails that are not on have their emission held, and the particles they left finish. The chosen
one's emission starts (`0x812aa600`).

**Evidence.** The decompile above, and Omega's executable, which holds the same function inline
with the same figures ("Omega", below). `562500.0` occurs once in the Vita executable, here. The
bytes 10, 11 and 12 are what `track_col.col` files carry on 2048's own circuits and on no other
([2048-collision.md](../../../formats/2048-collision.md#three-bytes-no-vex-class-produces)).

## Where there is water

Byte 12 is on 102 triangles, all in `altima\track_col.col`, in two level patches at
`y = -16.5..-15.6`:

| Patch | Triangles | x | z |
| --- | ---: | --- | --- |
| where the road first runs into the lake | 68 | -20.5 to 220.9 | 1344.1 to 1466.2 |
| the second ford | 34 | -375.4 to -267.7 | 1359.2 to 1450.6 |

So the spray is Altima's alone, over those two stretches of road.

## The water tail

`WO_WATER_TAIL.pob` has two looping emitters, `WO_WATER_TAIL` (`WO2048_Splash01`) and
`Thinner_Mist` (`WO2048_Splash02`). Each throws one particle a tick straight along the frame's
second row, the ground's normal, at about `0.18` units a tick with gravity `-0.005`, for 54 and 74
ticks, growing to 8 and 7 units. The craft's heading does not enter.

No sound goes with it: `0x812ca96e` posts none, and no cue string of the executable names water
or a splash. (`UnderwaterSound` is a plugin class name; its use is unread.)

## What this engine does

`oag_raceplay::water_tail` plays the disc's file from the same switch on 2048 and Omega: for every
craft, on the ground its hover ray meets, where that ground is byte 12. Two things differ:

- the rest behind the camera past 35 units is left out, as no frame shows it;
- a craft that comes back over water starts a fresh instance instead of resuming one.

**Not wired: the two dust trails.** Their switch is the same function and their bytes are read, so
what is left is the picture: they would draw on every one of 2048's own circuits, 16,951
triangles of road, and no pair of them against the original has been taken.

## Open

**No frame of the original's spray: it is seen in ours only.** The trigger is read in two executables and the
file is the disc's, so what a frame would add is the look: how white and how dense it is. Vita3K was
given four boots in 2048's own mode on 2026-12-25 and none reached a race: three stalled before the menu, one
tapped a map with no node there. The recipe:

1. `scripts/vita-2048-pair.py --walk --game-mode single --event "2048 - Event 2" --rename-track mall altima`
   (Queens Mall's event, racing Altima), exposure held at 1.15. Read the race's node off `walk-map.png`: on a save
   past Event 3 the map opens elsewhere and a checkered flag is at `136,424`; its circuit is not `mall`, so rename
   every circuit name. **Not the HD Campaign's cells**, which the other
   Altima frames came from: they run in an HD mode, where the original builds none of the three effects, so a
   dry frame there says nothing.
2. Put the craft at `161,-6,1445` facing `-0.97,0,-0.1`, give the body (`*(ship+0x5f84)`, velocity at
   `+0x90`) about 100 units a second that way, let go and grab for 2 s: it crosses the first ford, the 68
   triangles above.
3. Read bit 0 of `+0x150` of the instance at `ship+0x75ec`: set over the water, clear on the road. The same
   run at 15 units a second leaves it clear.

## Omega

**Ported.** `FUN_0176d240` and the code after it build the same three effects (`0x017be01f`,
`0x017be1df`, `0x017be39f`; instances at `ship+0x8df0`, `+0x8df8`, `+0x8e00`). The ship update
holds the switch inline from `0x017b3d39`: the same bytes (`body+0x4e0`), `400.0` (`0x01864218`),
`562500.0` (`0x0186421c`) and `1225.0` (`0x01864220`), and the arms at `0x017b5735`. Its Altima
collision has the same triangles.

## HD

**Checked, not there.** HD/Fury's executable names no `WATER`, `DUST`, `SPLASH` or `SPRAY` effect,
and 2048 itself skips all three in its HD-lineage modes.
