---
status: measure
titles: [all]
updated: 2026-12-16
summary: "affected and sliced runs now skip what passed; next: check the red-gate projection, per-worktree records, the CPU tail"
size: M (40)
difficulty: medium (40)
---

# What is left of the gate wait

`docs/architecture/gate-wall-time.md`, "Affected runs skip what already passed",
has the split of two days of gate time and what the pass record now saves.

## Open

- **The red-gate projection is unmeasured.** Red `gate-affected` holds should be
  45 % of 2026-12-15/16's 7,501 s or less (`gate-wall-time.md`, "A red gate is
  found before it queues"). Rows now name the failed recipe in column 9.
- **The prebuild competes with a holder in another terminal.** `chrt -i` does not
  cross cgroups (`gate-wall-time.md`, "`nice` does not cross terminals"). An
  idle-weight scope would fix it but may leave more of the build under the lock;
  measure both holds before changing it.
- **A free lock prebuilds nothing**, so a red clippy still costs a full hold then.
- **A record does not travel between worktrees.** `env!("CARGO_MANIFEST_DIR")`
  is baked into the test binaries (`strings` of `oag-disc::it` shows the
  worktree path), so no two worktrees build the same bytes. A first run in a
  fresh worktree pays in full.
- **The split of `data/reference` is per package, not per binary.** A change in
  `hd-boot-chain`, named by one `oag-game` test and `hd/src/tests.rs`, reruns every
  `oag-game` binary (`gate-wall-time.md`, "A comparison picture reruns only its
  readers"). Follow the `it_*.rs` `mod` lines if that directory starts moving.
- **The CPU tail.** Summed test seconds of a lead run (four slices of
  2026-12-16): 13,832. The slowest are the Omega and 2048 shader censuses of
  `oag-mesh` (105, 89, 61, 58 s), `omega_normal_map` (88 s), the 2048 movie
  decodes (83, 64 s) and the four `atrac3p` sweeps (221 s together). A lane that
  does not touch those crates now skips them.
- **Tick waits in drive scripts** save no run time when turned into `until`
  (`gate-wall-time.md`, "A drive's `until` is paced"); convert them for a flake,
  not for wall time.

## Next Steps

1. After a week of new rows, sum the reds by state and recipe:
   `awk -F'\t' '$3=="gate-affected" && $7!=0 {h[$6" "$9]+=$5} END{for(k in h)print h[k], k}' ~/.cache/oag/gate-times.tsv`
2. Count after a week how many affected runs skipped something:
   `rg -c 'SKIPPED [0-9]+ of' */target/test-data-logs/ target/test-data-affected.log`
   across the worktrees.
3. Profile the shader census (`perf record` on
   `cargo nextest run -p oag-mesh --run-ignored only -E 'test(omega_hd_circuit)'`).
