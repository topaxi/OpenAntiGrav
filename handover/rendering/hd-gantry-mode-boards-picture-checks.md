---
status: measure
titles: [hd, 2048, omega]
updated: 2026-12-22
summary: "Zone, Zone Battle and Detonator boards draw; the Zone picture check and the blended-list order are open"
categories: [rendering, gameplay]
difficulty: easy (20)
---

# HD's mode start boards

Zone (2026-10-12), Detonator (2026-11-13) and Zone Battle (2026-12-21) each show their own board
(`docs/rendering/start-gantry.md`, "Wipeout HD: the Zone board" and "Wipeout HD: the Zone Battle board").
Omega and 2048 draw the Zone Battle board too.

## Open

- **The Zone board has not been compared with the capture by picture.** Onset and after-GO behaviour agree on paper
  (178 ticks against our 180; side triangles every 87 ticks against our 86-tick loop).
- **The Zone Battle loop period after GO is unmeasured**, and our after-crossing window is not rendered against the
  original (the capture held the craft on the grid).
- **The shared billboard equaliser draws no bars on 2048 and Omega** (`zone_equaliser_bars: false`); 2048's Zone
  original (`2048-vita/zone-dlc-vineta-k-z5`) shows bars on the board. Each title's writer of the shared target is
  unread (`docs/ghidra/functions/vita-2048-eu-v104/zone-hd-content-sky.md`).
- **2048's Zone frames are darker than the original at the top corners.** On HD-lineage circuits the cause is the
  race composite's vignette standing in for `wo_composite_zone_hdfury_fp`
  (`docs/rendering/2048-zone-composite.md`); native `zone-altima` is dark there too, cause unread. The Vita dome's horizon-to-zenith band is also unread
  (ours takes HD's 0.75).
- **Omega's Zone sky reads grey in ours and peach in the native port's frame** (`omega/zone-vineta-k-z5`).
- **Zone Battle's billboards** are not on the shared target in ours on any title, though mode 13 is in the family
  that binds it.
- **No live 2048 or Omega frame of any mode board exists**; their quad exemption is inherited from HD's authored flag.
- **HD's blended-list order for a billboard is unread** (the Zone board's outer pieces do not fade).
- HD's own code site (which function fills the name) is unread; the only references to the four names are the hash
  registration loop at `0x003f1300`.
- Ours shows only a faint right-hand shade after GO where the film shows faint triangle blips; not quantified.

## Next Steps

1. Picture check of the Zone board: `--mode zone --no-hud` at about 2.5 and 0.9 s before the release, at it and 14 s
   after, against `data/reference/hd-zone-battle/43` to `46` and `62`.
