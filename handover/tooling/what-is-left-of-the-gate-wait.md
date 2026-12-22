---
status: measure
titles: [all]
updated: 2026-12-22
summary: "member disc runs are 64 % of the held lock; suite -7.4 % instructions; next: stop those runs, builds under a free lock, the CPU tail"
size: M (40)
difficulty: medium (40)
---

# What is left of the gate wait

`docs/architecture/gate-wall-time.md`, "Affected runs skip what already passed",
has the split of two days of gate time and what the pass record now saves.

## Open

- **Members still run `test-data-affected`**: 161 runs and 97,345 s held in
  2026-12-16 to 22, 64 % of all held time, 30,703 s of it on 2026-12-21
  (`gate-wall-time.md`, "Where the lock goes"). The member rules leave the disc
  suite to the lead. Either briefs stop asking for it or `gate-run.sh` refuses it
  outside the lead's worktree: a decision for the lead.
- **The prebuild competes with a holder in another terminal.** `chrt -i` does not
  cross cgroups (`gate-wall-time.md`, "`nice` does not cross terminals"). An
  idle-weight scope would fix it but may leave more of the build under the lock;
  measure both holds before changing it.
- **A free lock prebuilds nothing**, so a red clippy still costs a full hold then,
  and a disc run about 110 s of build under the lock (63 of 159 runs, about
  6,900 s in the same week).
- **A record does not travel between worktrees.** `env!("CARGO_MANIFEST_DIR")`
  is baked into the test binaries (`strings` of `oag-disc::it` shows the
  worktree path), so no two worktrees build the same bytes. A first run in a
  fresh worktree pays in full.
- **The CPU tail** by instructions, after the 2026-12-22 pass (89,033 G):
  `photo_mode` 3,338 G, `omega_wem` 2,848, `drive` 2,791, `omega_gnf` 2,649,
  `pause_menu` 1,909, `ai_roll` 1,728, `movie` 1,685. `tests::pad_glow` loads each
  native circuit twice (about 400 G). No single one is worth 5 %.
- **Tick waits in drive scripts** save no run time when turned into `until`
  (`gate-wall-time.md`, "A drive's `until` is paced"); convert them for a flake,
  not for wall time.

## Next Steps

1. Sum the held time by recipe and outcome again after a change to who runs the
   disc suite; for the reds by state and recipe:
   `awk -F'\t' '$3=="gate-affected" && $7!=0 {h[$6" "$9]+=$5} END{for(k in h)print h[k], k}' ~/.cache/oag/gate-times.tsv`
2. Count after a week how many affected runs skipped something:
   `rg -c 'SKIPPED [0-9]+ of' */target/test-data-logs/ target/test-data-affected.log`
   across the worktrees.
3. Count instructions per test with a nextest target runner that wraps each test in
   `perf stat -x, -e instructions:u` and appends `NEXTEST_BINARY_ID`,
   `NEXTEST_TEST_NAME` and the count to a file, set through
   `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER`.
