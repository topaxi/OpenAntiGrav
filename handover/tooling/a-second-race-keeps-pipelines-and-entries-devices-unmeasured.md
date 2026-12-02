---
status: blocked-hardware
titles: [all]
updated: 2026-12-02
summary: "Race cache landed on desktop Linux; Deck/S21 budgets unmeasured, no Windows/macOS memory reader, HD other circuit -27 %, HD first race +3 %"
size: S (60)
difficulty: easy (70)
---

# A second race keeps the first's pipelines and decoded entries; devices and two gaps are open

What landed: `docs/architecture/memory.md` ("Kept across races") and
`docs/architecture/load-time.md` ("Twelfth round"). Pulse second races are 64 to 68 % faster,
HD 43/44 % on the same circuit and 27 % on another.

## Open

- **Steam Deck and Galaxy S21 not measured.** The budget formula predicts 256 MiB on the
  Deck and 0 on the S21 (pipelines only, trimmed to the last race's set, about 71 KiB each on
  RADV, not measured on Mali). Measure the `race cache:` debug line (budget, available, held)
  and race 2's `race load (menus)` on each, before and after, and the peak RSS: the
  `--drive` two-race walk of the Twelfth round with `wait 1500` on Ship Select. Ask the lead
  for the device first.
- **Windows and macOS have no available-memory reader** (`race_cache::meminfo` returns `None`),
  so they keep no archive entries, only pipelines. `GlobalMemoryStatusEx` (`windows-sys`) and
  `host_statistics64` (`mach2`) are the readers; both crates are in `Cargo.lock` but are no
  direct dependency (`just check-licences` after adding).
- **HD on another circuit is -27 %**, under the 30 % bar: the circuit's model, textures and pads
  are new. The decoded tier (RCS models, GTF pictures, `shared_pictures` across loads) was
  declined for now; it would also cut a same-circuit race's remaining RCS/GTF decode (61 % of
  its `race-load`) and the texture mip chains (half of its `race-build`).
- **HD's first race is about 50 ms slower (+3.4 %, wall, median of 12)**: filling the store
  touches about 190 MB of fresh pages (about 40,000 more minor faults). Instructions do not
  move. Whether the `mmap-threshold` lane's heap settings change it is not measured.
- **The picker's `circuit-lengths` worker** re-decodes every circuit on each picker open
  (3.4 G, 10 % of a Pulse two-race process). A memo of its result across opens would remove it.

## Next Steps

1. Deck and S21 runs (above), once the lead hands the devices over.
2. A Windows reader through `windows-sys`, checked with the MinGW cross-check.
3. `circuit-lengths` memo: measure the picker open with `perf stat -e instructions:u` before
   and after.
