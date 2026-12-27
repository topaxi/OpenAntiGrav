---
status: ready-to-wire
titles: [hd]
updated: 2026-12-27
summary: "HD spot lights light the road as the original does; the craft casts no shadow from them and its hull takes none"
categories: [rendering]
---

# HD spot lights: what is left

The lights are drawn (`docs/rendering/hd-spot-lights.md`).

## Open

- The craft throws no shadow from a spot light. It is the largest visible difference left at
  Chenghou Project Reverse lap-50 and Metropia lap-83. The target, its pass and its projection are
  on `docs/rendering/hd-spot-lights.md`, "Not drawn yet".
- The hull is lit by no spot light here; the original's Chenghou hull looks whiter on the wings.
  Whether HD's hull programs have `Spot` variants is not read.
- Why the original gives the mag strip no spot program is not read; only `mageffect08` is excluded,
  and no other material was checked that way. At Moa Therma Reverse lap-50 5,816 vertices of other
  materials still name the lamp and none was drawn with a spot program in the frame read.
- Metropia lap-83: the glass panel wall on the right is black in ours and shows a brown
  reflection in the original.

## Next Steps

Render the 38-draw depth pass from the lit lamp into a 1024x1024 map holding the craft, and bind it
beside `spot_table` as the `shadow` factor.
