---
status: ready-to-wire
titles: [pure, pulse]
updated: 2026-12-26
summary: "Vineta K caustics read too strong on walls and glass: tint added in linear light, one mip level, glass batches skipped"
categories: [rendering]
size: M (40)
difficulty: medium (45)
---

# Pure: the caustic web on Vineta K's tunnel

Measured account: [water.md](../../docs/rendering/water.md), "Against the original's frames".

## Open

- The original **does** draw caustics there; the difference is strength and sharpness.
- The clear web on the dome at the 33 % place comes from adding the dim tint (mesh byte 51) in
  linear light (confidence 75, one build, one boot).
- The original picks a mip level by slope (bias `0x2a`, slope `1/256`, four levels); ours
  samples level 0 only (confidence 70 that this is part of the upper-wall sharpness).
- The original also draws the pass on 20 to 24 blended (glass) batches (ztest GREATER, no depth
  write) that ours skips.
- **Unread:** the rest of the brightness gap (right wall at 33 %, high-byte surfaces at 67 %).

## Next Steps

1. In `crates/mesh/src/mesh/caustic_pass.rs` (`colour`) and `TrackCaustic::build`
   (`crates/raceplay/src/scene/caustic.rs`), make the pass add what the PSP adds in display
   space. Converting the vertex tint alone fixes the dim batches and is not the whole blend law.
2. Upload the 16 frames with their mip chain and apply the slope bias.
3. Pictures that must move: `tours/pure/vineta-k/lap-33` and `lap-67`.

Pulse: the PS2 disc's Vostok Reef shares the pass (not measured there). HD, 2048, Omega: not
applicable, a PSP and PS2 engine pass.
