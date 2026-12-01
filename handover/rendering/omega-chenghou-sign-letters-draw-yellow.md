---
status: re-first
titles: [omega]
updated: 2026-12-01
summary: "Omega Chenghou's big sign letters draw yellow in ours, red-orange in the original; the program is unread"
size: S (30)
difficulty: medium (30)
---

# Omega's Chenghou sign letters draw yellow where the original is red-orange

2026-12-01, lane `omega-glass-reflect`, seen while comparing the glass; not touched.

## Open

- On the `omega/chenghou-project` compare pair (grid before GO, `wipeout_pc` original), the large "Chenghou" letters on the green
  board at the top left draw yellow in ours and red-orange in the original. Compared by eye, no box metric. Ours is the same with
  and without the lane's glass change.
- **Not checked:** which material draws the letters, and whether the difference is a colour law or an animation phase (one still
  frame each).
- A candidate, not verified: Omega's `track.final.rcsmodel` names `cf_chenghou_sign` (978 triangles in one submesh) and
  `cf_chenghou_sign_2uv`. HD ships `cf_chenghou_sign` too, with a rate that is a shader literal and not read
  ([hd-animated-textures-still-families.md](hd-animated-textures-still-families.md)).

- **The cyan hoardings' logo layer** on the same pair draws in ours and not in the original (seen on a 2026-12-01 re-render).
  HD's cause was the `fx350` card's `Constant1` opacity curve, now wired (`docs/formats/rcsmaterial.md`); Omega's board is
  `cf_fx350_noalpha` with no `Constant1`, so how Omega fades the logo is unread (about 1 h, static).

## Next Steps

1. Skip `cf_chenghou_sign` (`OAG_SKIP_MATERIAL`) and confirm it is the letters.
2. Read its PS4 program (`cargo run -p oag-rcs --example gcn_dump`) for the colour and any `time` term.
3. Check HD's pair for the same board, and 2048's Chenghou, as the cross-title rule asks.
