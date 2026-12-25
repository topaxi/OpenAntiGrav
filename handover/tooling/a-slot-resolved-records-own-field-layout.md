---
status: re-first
titles: [pulse]
updated: 2026-12-25
summary: "A .pob slot-resolved target's record layout is unread: 43% are developer texture paths, the rest float runs"
---

# A slot-resolved `.pob` record's field layout

The container, slot table, emitter tree and the sprite textures are read
([pob.md](../../docs/formats/pob.md)).

## Open

- What a slot resolves to past its strings is unread: the float runs have no field boundaries.

## Next Steps

1. Annotate the floats by hand for a few targets, for example `WO_SHIP_COLL_SPARK_DAMAGE` at
   `+0xce0` (a 12-byte string block, then `0.98, 0.98, 0.98`), with a live read where one helps.
   To arm a breakpoint at a function's entry and read `ra` and `a0`, see pob.md's live capture.
