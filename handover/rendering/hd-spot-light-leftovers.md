---
status: re-first
titles: [hd]
updated: 2026-12-27
summary: "HD spot lights: the sun on the hull in Chenghou's tunnel, why the mag strip takes no lamp, and Metropia's black glass wall are left"
categories: [rendering]
---

# HD spot lights: what is left

The lights, the craft's shadow from them and their light on the hull are drawn
(`docs/rendering/hd-spot-lights.md`).

## Open

- Chenghou Project Reverse lap-50: the sun lights the right side and the nose of our craft inside
  the tunnel and does not in the original (nose box `900,640-940,660`: 84 in the original, 101 in
  ours). It was there before the lamp's light. The hull's sun mask is the place to look
  (`docs/ghidra/functions/ps3-hdfury-eu/ship-sun-occlusion.md`).
- Why the original gives the mag strip no spot program is not read; only `mageffect08` is excluded,
  and no other material was checked that way. At Moa Therma Reverse lap-50 5,816 vertices of other
  materials still name the lamp and none was drawn with a spot program in the frame read.
- Metropia lap-83: the glass panel wall on the right is black in ours and shows a brown
  reflection in the original.

## Next Steps

Dump our sun-occlusion layer 0 at the Chenghou pose (`OAG_DUMP_SUN_OCCLUSION` in
`crates/raceplay/src/scene/frame/shadow.rs`) and compare it with the map the original's frame
binds as `directionalLight0LightmapTex`.
