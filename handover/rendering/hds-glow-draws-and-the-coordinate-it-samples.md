---
status: re-first
titles: [hd]
updated: 2026-12-25
summary: "HD glow: the UV set feeding f[TC3], inline-literal scroll rates of ~25 slots and what time counts are unread"
---

# HD's glow layer: the coordinate it samples is unread

The layer and clock are wired (`fragment::Program::accumulates`; `ADD_SECOND`;
`crates/mesh-render/tests/hd_emissive_glow_ground_truth.rs`):
[rcsmaterial.md](../../docs/formats/rcsmaterial.md), "A surface scrolls off an engine `time`",
[scenery-animation.md](../../docs/rendering/scenery-animation.md). Only a material that authors its
own rate pair scrolls (`Emissive::rate`); a material that declares `time` but keeps the constants as
inline literals draws still.

## Open

- The scroll rate of about 25 slots whose coordinate constants are inline shader literals. It needs
  the patch chain followed to the unpatched constant (`fragment::Instruction::constant` holds it).
  `nr_billboardholographicscanlines` is already wired (`mesh::rcs::holo_billboard`).
- The UV set feeding `f[TC3]` in the lit variant is unestablished; ours hands it `texcoord`, so a
  mismatch shows as a glow tiled wrongly. `scripts/ps3-microcode.py vp-file` on a lit variant answers
  it (compare against the `0x7a3f521c` that `simpletextureandtexturealphauvoffsetscale` transforms);
  it also answers `uvOffset`.
- What the engine's `time` counts (race clock, free-running or paused) is unread.
- 50 accumulating slots get no layer because their second texture is the circuit's baked atlas
  (deliberate). Whether those materials bind their emissive elsewhere is unchecked.
- 236 of 300 parameter hashes have no preimage (`crates/render/examples/hd_param_names.rs`),
  including this layer's tint and two coordinate constants.
- `hd_waketrail` is multiply-only and gets no layer; nothing has looked at what it wants.
- `uvScale`/`uvOffset` are read and unwired and not worth doing (2,510 of 2,582 records author the
  identity; about fifty billboard surfaces carry a real offset).

## Next Steps

1. Disassemble a lit variant's vertex program and settle which attribute reaches `o[TC3]`.
2. Then compare frames against RPCS3 (which needs the clock's meaning).
