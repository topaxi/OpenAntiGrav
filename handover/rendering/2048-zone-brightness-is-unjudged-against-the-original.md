---
status: re-first
titles: [2048]
updated: 2026-12-21
summary: "2048 Zone fins and cubes are wired from read laws, but two cube constants are unread and nothing is compared against an original Zone frame"
size: S (40)
difficulty: medium (50)
---

# 2048 Zone brightness is unjudged against the original

2048's Zone fins rise by the read law (`zoneFinDisplaceParams`: amplitude 50, a tent at r - 100), and
the visible cubes take the per-stage gradient and emissive
(`docs/ghidra/functions/vita-2048-eu-v104/zone-paint.md`, `docs/rendering/2048-zone-growing.md`).
In our frames the fins flare into tall white streaks across the buildings on Tower, which looks
brighter than anything a player would expect. No original 2048 Zone frame has been compared.

## Open

- **Two cube program constants are taken as `1.0` and unread**: `c1.y` (the coordinate scale) and
  `c15.y` (the final multiply) in `zonefc07_cube_animation_1` (`zone-paint.md`, the cube program
  paragraph). Read them from the program's constant bank.
- **No original frame:** fins and cubes have only been judged against the law, never against a Zone race
  on the original. A Vita3K grab of one Zone race (Tower, stage 1 and a later stage) at the moment of
  a wave settles whether the fin streaks and the cube emissive are this bright.
- Omega: the fin and cube programs are recompiled and unread there (`2048-zone-growing.md`).

## Next Steps

1. Read `c1.y` and `c15.y` (`scripts/vita-usse.py disasm <data2.psarc>:zonefc07_cube_animation_1 1`
   and the constant bank), wire them, re-pin the moved digests with that cause.
2. Grab an original 2048 Zone frame on Vita3K at a wave and a still moment, and compare ours at the same
   stage and tick. If the fins are brighter than the original's, audit the bloom and the fin material's
   blend before touching the law (a fitted gain is not a fix).
