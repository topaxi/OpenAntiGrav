---
status: measure
titles: [hd]
updated: 2026-12-25
summary: "Later drive: circuit tour pictures of HD's four Zone-only circuits; whether a craft can be held at a place in a Zone race is untried"
size: S (50)
difficulty: medium (50)
---

# HD's Zone circuits have no lap pictures

## Open

The HD/Fury circuit tours are taken in Time Trial with the craft at rest. Pro Tozo, Mallavol, Corridon 12 and Syncopia
are Zone circuits and offer no Time Trial, so they have none. Deferred to a later drive (2026-12-25).

**That a craft cannot be held there is an assumption, never tested.** In Zone the mode drives the craft and raises its speed;
the tour's hold writes pose and velocity into the running game's memory, which may win over it or not.

## Next Steps

1. One circuit, one place: a cold boot into a Racebox Zone race (`scripts/rpcs3-hd-zone-frame.py` knows the walk), then
   the tour's hold. If the craft drifts, measure how far over the settle time and say what moves it.
2. Both halves in the same zone: the zone number sets the colours, HD's Zone counters are not located in RAM, and the pair
   script takes them off the picture (`scripts/rpcs3-hd-pair.py --zone ZONE,SCORE[,STAGE]`). One early zone for every place.
3. If it holds: start grid and the places at 17, 33, 50, 67 and 83 % of the lap for the four circuits, 24 pairs, on the
   RPCS3 build the other HD tours were taken on.
4. If not: write the cause here and in `docs/tools/compare-page.md` ("Circuit tours"), and close.
