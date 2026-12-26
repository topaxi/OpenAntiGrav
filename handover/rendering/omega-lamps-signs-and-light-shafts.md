---
status: parked
titles: [omega]
updated: 2026-12-26
summary: "Omega: lamps, sign glow and lettering still short of the original after the lighting pass"
size: M (30)
difficulty: medium (30)
---

# Omega: lamps, signs and light shafts left after the lighting pass

2026-12-26, lane `omega-light`. The wired laws are in
[`lightmap-prelit.md`](../../docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md). Pairs are
`omega/<name>` on the compare page; boxes are `(x0, y0, x1, y1)` of the 1920x1080 frame.

## Open

- **Modesto Heights light strips** read pure white where the original's are faintly blue-green (`modesto-heights`, the
  strips over the left grandstand, box `(0, 100, 720, 330)`). Vertex colour against bloom and exposure is not
  separated. Look next at the strips' material (skip materials with `OAG_SKIP_MATERIAL`, then `gcn_dump` it).
- **The MODESTO sign's lamps and yellow halo** are weaker than the original's (`modesto-heights`, box `(200, 0, 600, 105)`).
  The lettering is `sign_emissive_glow2uv` (wired, `lightmap-prelit.md`, "The two-pair sign"); no glow is fed to the
  bloom here. Look next at what that pixel program writes to alpha and the glow path (`docs/rendering/hd-glow-mask.md`).
- **The Amphiseum's long white lamp on the right wall** is missing (`the-amphiseum`, box `(1340, 600, 1500, 680)`).
  Material not identified.
- **Modesto Heights' right wall**: the original has a bright gold edge and a lit hexagon band, ours are dull
  (`modesto-heights`, box `(1100, 300, 1920, 520)`). Material not identified.
- **Sebenco Climb's lettering** is dim blue where the original has a lit yellow "e" (`sebenco-climb`, box
  `(0, 0, 760, 260)`). Material not identified.
- **`diffuse_emissive_rt`, `fc06_lambert_emissive_scaler`, `fc06_lambert_emmissive_alpha_rt`** have no vertex-lit pixel
  program and keep their earlier shading; their own programs are unread.
- **The fog-only pictures outside the race circuits** (weapon glows, front-end flyers, Zone video screens) are wired from
  their constant lists and not compared with a picture.
- **The light cone's blend, sRGB decode and colour clamp** are HD's; none is measured on Omega.

## Next Steps

- Name each unidentified material by skipping materials with `OAG_SKIP_MATERIAL` on its pair, then dump it with
  `cargo run -p oag-rcs --example gcn_dump -- <archive> <entry>`.
