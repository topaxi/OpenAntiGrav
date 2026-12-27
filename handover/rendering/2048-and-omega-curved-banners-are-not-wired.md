---
status: measure
titles: [2048, omega]
updated: 2026-12-26
summary: "2048's curved banners draw their own compiled laws; Metropia's white stripes stay too bright, and Omega's programs are unread"
categories: [rendering]
difficulty: medium (50)
---

# Curved banners: Metropia's brightness and Omega

HD's and 2048's laws are wired ([`docs/formats/rcsmaterial.md`](../../docs/formats/rcsmaterial.md),
"The curved banners").

## Open

- 2048 Metropia: the white stripes are about 146 in the original and 240 in ours at tour place
  lap 33 %. The mix weight is near 1 there, so `a` is close to `cells^2` for white art. The cell
  picture's values and the program variant the original draws with are not compared.
- 2048 Tech De Ra: no tour place shows a banner, so it has no comparison frame.
- Omega ships `NR_greyscale2colour` and `NR_LCD_strips_alpha` and draws them by the generic
  reading; its PS4 programs are unread. 2048's differ per circuit, so none is assumed.

## Next Steps

Read Metropia's cell texture and its non-static-directional fragment permutations (#41's
siblings). Frame a Tech De Ra banner on Vita3K. Read Omega's three circuits' programs.
