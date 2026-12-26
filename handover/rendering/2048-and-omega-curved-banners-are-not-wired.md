---
status: re-first
titles: [2048, omega]
updated: 2026-12-26
summary: "2048's and Omega's curved banners carry HD's inputs, but their own programs are unread, so they draw by the generic reading"
categories: [rendering]
difficulty: medium (50)
---

# 2048's and Omega's curved banners draw by the generic reading

HD's law is wired ([`docs/formats/rcsmaterial.md`](../../docs/formats/rcsmaterial.md), "The curved
banners"). 2048 ships `nr_greyscale2colour`, Omega that and `NR_LCD_strips_alpha`, with the same
sampler hashes.

## Open

- What 2048 and Omega draw on these slots today against their originals is not looked at.
- Their fragment programs (Vita GXP, PS4) are not read, so HD's law is not assumed for them.
- Their declarations put both named pairs on the `float4`'s second half; the vertex programs
  say which halves are really read.

## Next Steps

Frame a DLC Sol 2 banner on 2048, then read its GXP; same for Omega.
