---
status: blocked-hardware
titles: [all]
updated: 2026-12-03
summary: "Race cache landed (Linux); Deck/S21 unmeasured, no Windows/macOS memory reader, first race now level"
size: S (60)
difficulty: easy (70)
---

# A second race keeps the first's pipelines and decoded entries; devices and two gaps are open

What landed: `docs/architecture/memory.md` ("Kept across races") and
`docs/architecture/load-time.md` ("Twelfth round"). Pulse second races are 64 to 68 % faster,
HD 41/42 % on the same circuit and 31 % on another; the first race is level with
before the cache (the store fills as a race is left).

## Open

- **Not measured on the Steam Deck or the Galaxy S21.** The formula's worked examples
  (`docs/architecture/memory.md`, "Kept across races") predict the ceiling on a Deck with
  10 GiB free and 0 on an S21 with 3.4 GiB free (pipelines only, trimmed to the last race's
  set; 71 KiB per pipeline is RADV's, Mali's is not measured). Read the `race cache:` debug
  line (budget, available, held), race 2's `race load (menus)` and the peak RSS, before and
  after, with the `--drive` two-race walk of the Twelfth round (`wait 1500` on Ship Select).
  Ask the lead for the device first.
- **Windows and macOS have no available-memory reader** (`race_cache::meminfo` returns `None`),
  so their budget is 0 and only the pipelines are kept (the last race's set). How to add them,
  in `race_cache::meminfo`:
  - Windows: `GlobalMemoryStatusEx` (`ullAvailPhys`, `ullTotalPhys` of `MEMORYSTATUSEX`) from
    `windows-sys` (MIT OR Apache-2.0, already in `Cargo.lock` through wgpu and winit) with the
    `Win32_System_SystemInformation` feature, as a direct `cfg(windows)` dependency of
    `oag-game`. Check with the MinGW cross-check (`cargo check --target x86_64-pc-windows-gnu
    -p oag-game`), then `just gen-licences` and `just check-licences`.
  - macOS (and iOS): `sysctlbyname("hw.memsize")` for the total and `host_statistics64`
    (`HOST_VM_INFO64`: free plus inactive plus purgeable pages times the page size) for what is
    available, through `libc` (MIT OR Apache-2.0, already a Linux dependency of `oag-game`) or
    `mach2` (BSD-2-Clause OR MIT OR Apache-2.0, in `Cargo.lock`). Not checkable on this
    workstation: it needs a Mac or the macOS CI runner.
- **HD on another circuit is -27 to -31 %** (two rounds of four pairs), at the 30 % bar: the
  circuit's model, textures and pads are new. The decoded tier (RCS models, GTF pictures, `shared_pictures` across loads) was
  declined for now; it would also cut a same-circuit race's remaining RCS/GTF decode (61 % of
  its `race-load`) and the texture mip chains (half of its `race-build`).
- **Pure's finished tournament leg** has no EndRace flow: a press on its finished race goes
  straight to the next leg (`Session::frame`, `advance_tournament_leg`), so no fill runs
  between its legs; the leg after reads from the disc. A fill when Pure's race finishes (where
  it waits for that press) would cover it, and so would starting the next leg's circuit read-ahead
  there (`Session::start_next_leg_read_ahead`, which Pulse's end screens start from
  `build_endrace`; `docs/architecture/load-time.md`, "The next leg's circuit"). Reach: the
  `take_endrace_prep` failure branch of `build_endrace` runs once per finished race on Pure.
  Measure with a Pure tournament drive and `OAG_NO_READ_AHEAD=1` against it.
- **The fill's cost on a frame**, if one ever runs under a drawn screen (the menus), is
  unmeasured: about 450 ms of one core on HD. Measure on the Deck with `--frame-log` on the
  menus right after a quit.
- **The picker's `circuit-lengths` worker** re-decodes every circuit on each picker open
  (3.4 G, 10 % of a Pulse two-race process). A memo of its result across opens would remove it.

- **HD on another circuit also pays pipelines**: Vineta K after Anulpha Pass creates 44 mesh pipelines the
  kept set lacks (4.6 s race-build, 3.7 s the driver, three runs at load 3 to 6; `load-time.md`, "Thirteenth
  round"), the circuit's glass pass among them. Pulse's second circuit creates none. The 38 (Pulse) and 48
  (HD) pipelines of `oag-post`, `oag-fx` and `oag-render` are created again every race (2 ms of driver CPU
  with a warm cache) and are not in the kept set.

## Next Steps

1. Deck and S21 runs (above), once the lead hands the devices over.
2. A Windows reader through `windows-sys`, checked with the MinGW cross-check.
3. `circuit-lengths` memo: measure the picker open with `perf stat -e instructions:u` before
   and after.
