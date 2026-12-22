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
- **Billboard slots 1 to 7 on 2048 and Omega in a Detonator race** are graded and unshared; whether the originals show
  the equaliser there as HD does is unread (`docs/rendering/start-gantry.md`, "The board's quad under the Zone grade").
- **No live 2048 or Omega frame of any mode board exists**; their quad exemption is inherited from HD's authored flag.
- **HD's blended-list order for a billboard is unread** (the Zone board's outer pieces do not fade).
- HD's own code site (which function fills the name) is unread; the only references to the four names are the hash
  registration loop at `0x003f1300`.
- Ours shows only a faint right-hand shade after GO where the film shows faint triangle blips; not quantified.

## Next Steps

1. Picture check of the Zone board: `--mode zone --no-hud` at about 2.5 and 0.9 s before the release, at it and 14 s
   after, against `data/reference/hd-zone-battle/43` to `46` and `62`.
