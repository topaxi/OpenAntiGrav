---
status: re-first
titles: [hd]
updated: 2026-12-27
summary: "HD spot lights: the sun on the hull in Chenghou's tunnel and Metropia's black glass wall are left"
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
- Metropia lap-83: the glass panel wall on the right is black in ours and shows a brown
  reflection in the original.

## Next Steps

Dump our sun-occlusion layer 0 at the Chenghou pose (`OAG_DUMP_SUN_OCCLUSION` in
`crates/raceplay/src/scene/frame/shadow.rs`) and compare it with the map the original's frame
binds as `directionalLight0LightmapTex`.
