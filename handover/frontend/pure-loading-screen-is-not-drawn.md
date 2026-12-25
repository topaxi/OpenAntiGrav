---
status: re-first
titles: [pure]
updated: 2026-12-25
summary: "Pure's loading screen draws only the word LOADING; the disc and packs have its background and lettering"
categories: [rendering]
difficulty: medium (40)
---

# Pure's loading screen is not drawn from the disc's art

This build's Pure loading screen draws the word `LOADING` alone (`docs/formats/ppsspp-texture-pack.md`,
"Pure's menu pictures"). The original draws its own art, so a texture pack has nothing to replace there.

## Open

- What the original puts on screen and where: a PPSSPP frame of the loading screen, pack off and on.
- Which disc entries the background and the `fx300` strip are. The word pictures were matched to
  `.mip` entries of `Data.wad`/`FE.wad` by their pack key (`loading_english`: `Data.wad#640`, `#644`,
  `FE.wad#27`, `#31`; spanish `Data.wad#639`, `FE.wad#29`; french `Data.wad#643`, `FE.wad#28`;
  german `Data.wad#642`, `FE.wad#32`; italian `Data.wad#641`, `FE.wad#30`). `loading_background` and
  `fx300` matched no `.mip` by key. `docs/formats/pure-status.md` lists a 512x256 candidate
  (`5c0ea854`, blue speed-line art).

## Next Steps

1. Frame the original's loading screen in PPSSPP, find its texture addresses, name the entries.
2. Draw it in Pure's loading stage, then let it ask the pack (`extended_replaced`, as the menus do).

The reTokyo pack's pictures for it (PSP size is a quarter or less of these): `main_menu/loading/`
`loading_background.png` 4096x2048, `fx300.png` 1024x256, `loading_english.png` 1024x128,
`loading_french.png`, `_italian`, `_spanish` 2048x128, `loading_german.png` 1024x256.
`intro/profile_loading_background.png` (4096x4096) is the profile screen's.
