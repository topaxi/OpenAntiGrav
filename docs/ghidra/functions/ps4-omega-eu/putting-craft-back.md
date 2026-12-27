# When a craft is put back (2026-12-26)

Omega carries both of 2048's laws, one per class of craft
([2048's page](../vita-2048-eu-v104/putting-craft-back.md),
[leaving the track](../../../gameplay/leaving-the-track.md#2048-waits-eight-seconds-2026-12-26)). Read in the 1.07
executable at image base `0x01000000`; not timed on a running Omega.

## Names

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x017b1850` | `NativeShip_Update` | 84 | 2048's native block term for term: 8.0 s (`0x017b2468`), 200 units for 2.0 s and upside down, both after 2.0 s in the air |
| `0x01304ab0` | `Ship_Update` | 82 | the HD craft: 4.0 s (`0x01305cb6`), 300 units for 0.7 s (`0x01305c48`), as 2048's craft for the HD events |

## Which of the two a race has

The race managers build the HD craft. `0x015c1bd0` builds the 2048 one through the mode object's `+0x120`
(`0x015c3510`, or the overrides `0x015dd070`, `0x015e2170`, `0x015e4e50`, `0x015e81f0`). Confidence 84.
