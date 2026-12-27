---
status: ready-to-wire
titles: [hd]
updated: 2026-12-27
summary: "HD spot lights light the road and throw the craft's shadow as the original does; the hull takes none"
categories: [rendering]
---

# HD spot lights: what is left

The lights are drawn (`docs/rendering/hd-spot-lights.md`).

## Open

- The hull is lit by no spot light here; the original's Chenghou hull looks whiter on the wings.
  Whether HD's hull programs have `Spot` variants is not read.
- Why the original gives the mag strip no spot program is not read; only `mageffect08` is excluded,
  and no other material was checked that way. At Moa Therma Reverse lap-50 5,816 vertices of other
  materials still name the lamp and none was drawn with a spot program in the frame read.
- Metropia lap-83: the glass panel wall on the right is black in ours and shows a brown
  reflection in the original.

## Next Steps

Give the hull the spot table and the two lamps its shadow is cast into.
