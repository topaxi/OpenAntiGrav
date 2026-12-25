---
status: re-first
titles: [2048, omega]
updated: 2026-12-25
summary: "What the 2048 board and wall wiring left open: the plasma arcs' scroll, the Omega twins, the Anulpha tower rings."
size: S (60)
difficulty: medium (50)
---

# 2048's lit boards: what is left

Wired laws: `docs/formats/2048-material-params.md`, "The HD-lineage boards, walls and arcs that stayed dark" and "The
holographic billboard runs HD's program".

## Open

| title | what | read next |
|---|---|---|
| 2048 | `cf_plasma_glow2`, `cf_plasma_glow3` are not wired (pale block where the original has blue arcs); the still, unlit picture alone scored 0.00018 worse over the Anulpha pairs | fragment #14 of each (`dlc1.psarc`, `anulpha_pass`): `glow3`'s secondary block builds `v - (time * k + c)` from literal and uniform registers not yet resolved; `glow2`'s last scale constant. The rim term is view-dependent and needs a shader mode |
| 2048 | Anulpha lap-17, top left: ours draws teal pieces (`diffuse_emissive_alpha`) where the original shows dark drums; the rings turn and rise on an 8.33 s loop, so it may be phase | two captures a second apart at that pose |
| Omega | `fc01_emissive_simple_alpha`, `fc06_lambert_alphaemis_multiply`, `cf_alpha4emissive`, both billboard files, `cf_plasma_glow2`/`3`, Amphiseum's `track_wall` draw `generic` | each file's GCN pixel program (`cargo run -p oag-rcs --example gcn_dump`) |

## Next Steps

1. Resolve `glow3`'s scroll registers, then wire both arcs: unlit add, scroll and rim.
2. Read the Omega programs, the emissive-alpha boards first (541 submeshes).
