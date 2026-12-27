# When a craft is put back (2026-12-26)

How long 2048 lets a craft stay in the air, far from its road or upside down before it goes back to
the track. The laws of all the titles side by side, the live tables and what this engine does are on
[leaving the track](../../../gameplay/leaving-the-track.md#2048-waits-eight-seconds-2026-12-26).

## Names

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x812cb4da` | `Craft_Update` (its row is on [prototype-abilities.md](prototype-abilities.md)) | 65 there, 90 for what is read here | the per-step update of 2048's own craft, vtable `0x8151680c` on all eight craft of a running Empire Climb; its block `0x812cb6b0`-`0x812cb79e` holds the clocks, timed live; the same function in Omega is `NativeShip_Update` |
| `0x811c0c60` | `Ship_Update` | 90 | the same for the craft of the HD and Fury events, vtable `0x81511d00` on a running Vineta K in the HD Campaign; HD's own is `Ship_UpdateEntity` (`0x000eadb8`) |

## 2048's own craft

In the racing state, for a person's craft and an opponent's, with no test of mode, class or circuit:

```text
far = distance to the located track point > 200 ? far + dt : 0
if air > 2.0 and (air > 8.0 or far > 2.0 or dot(craft up, track up) < 0): reset
```

`air` is craft `+0x534`, `far` ship `+0x5f40`, the track's down ship `+0x6e90`, the state ship
`+0x5638` (3 is the reset). Confidence 95: read, and each term timed on the running game.

## The craft of the HD and Fury events

Four seconds in the air, and 300 units for 0.7 s with no wait for the air (`0x811c10e8`-`0x811c1192`).
Nothing asks which way up the craft is. Confidence 95: read, and timed on the running game.

## Which of the two a race has

`g_RaceMode` (`0x8153fd24`): below `0x17` the managers of `RaceManager_ConstructByMode` (`0x8115f3de`)
build the HD craft with `0x811b8806`; from `0x17` `GameMode_SpawnShip` (`0x812b07d6`) builds the native one
through the mode object's `+0x8c`. Confidence 92.
