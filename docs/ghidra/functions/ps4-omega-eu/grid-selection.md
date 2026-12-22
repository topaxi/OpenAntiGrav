# `Grid Selection`'s lock (Wipeout Omega Collection, PS4)

`eboot-ps4-omega-eu-v107.bin`, 2026-12-22. Static reading only (decompile
through the Ghidra bridge), checked against HD's measured law in
[race-campaign.md](../ps3-hdfury-eu/race-campaign.md), "`Grid Selection`'s own
gate". Omega's `cellmode_definition.xml` authors the same two redirects and
`Flyer Pad Lock` on all three of its `FlyerSelection` screens.

| Address | Name | Confidence | Evidence |
| --- | --- | --- | --- |
| `0x01568ee0` | `FlyerSelection_Update` | 80 | slot 3 (`0x0198baf8`, HD's update slot) of the vtable at `0x0198bae0`, whose slot 11 (`0x0198bb38`) is `OnEnter` (`0x0156a320`, which names `flyer redirect` and `Flyer Pad Lock`); looks up `flyerlist`, writes `unlockbox` and `Required Previous`, plays `play_flier` |
| `0x0156aa40` | `FlyerSelection_ApplyLockState` | 82 | called from the update; the predicate below |

The update also has HD's bypass: `*DAT_020ea398 + 0x5e3` or `DAT_0201276c`
non-zero sets `DAT_01e97ae2`, which opens every tile (their meaning not read).

Indices `0`, `8` and `16` (`this+0x1e0`) are open. Otherwise the tile is open iff
the previous grid's `+300` (`RequiredPoints`) `<=` its earned points
(`0x014a7200`), unsigned. A locked tile clears bit `2` of the flags word `+0x60`
of the widget at `+0x200` and shows the padlock at `+0x1c0`, as HD does with its
redirect and padlock. Indices `17` and `18` (the 2049 and 2050 cards) take
another test, on the event named `2049 - Event 1` / `2050 - Event 1`; this
engine opens those seasons on its own map and does not use it.

Not read: what a locked tile's Confirm sounds like on Omega. shadPS4 gives no
memory readout to repeat HD's capture with.
