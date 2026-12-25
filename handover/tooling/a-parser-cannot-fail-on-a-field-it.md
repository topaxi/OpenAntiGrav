---
status: ready-to-wire
titles: [all]
updated: 2026-12-25
summary: "Parser coverage: the rcsmaterial variant table is uncovered; 115 HD surfaces have no solvable stride"
difficulty: medium (30)
---

# Parser coverage: what is not yet claimed

`oag_formats::coverage` claims every range a parser reads and lists the leftovers
([formats README](../../docs/formats/README.md#coverage-which-bytes-a-parser-actually-reads)).

## Open

- `.rcsmaterial`'s variant table (0x40-byte records, [rcsmaterial.md](../../docs/formats/rcsmaterial.md))
  and `.gxp`'s instruction stream are not under coverage.
- 115 `.rcsmodel` surfaces have neither a declared nor a solvable stride, concentrated in the `fe/`
  track previews.
- Coverage checks that ranges are addressed, not that a payload is fully read.

## Next Steps

1. Put the `.rcsmaterial` variant table under coverage in `oag-rcs`.
