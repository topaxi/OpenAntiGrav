# Memory

Where the process's resident memory goes, and what keeps it from coming back.
The `Dev` perf overlay's memory line is the process's resident set size
(`crates/present/src/perf/memory.rs`, `memory_stats`); every number here is that
figure, read from `/proc/<pid>/status` (`VmRSS`), unless it says otherwise.
Engineering, not reverse engineering: nothing here describes the original.

## A second race in one session (glibc retention)

**Report from play.** Steam Deck, HD/Fury: the overlay read about 1.0 GB in the
first race of a session and 1.8 GB in the second (a Race Box race with the
`slipstream` mod first, then a campaign Time Trial with no mod).

**It is not a leak.** Reproduced on the desktop (Wipeout HD Fury, Race Box, the
`--drive` front-end walk, headless, `target/debug/oag-game`, Ryzen 9 7900,
load 3 to 6):

| Race in one process (RSS in the race, at tick 3000) | 1 | 2 | 3 | 4 |
| --- | --- | --- | --- | --- |
| iGPU (RADV RAPHAEL_MENDOCINO), before | 1250 | 1820 | 1823 to 1843 | 1882 to 1910 |
| iGPU, after | 1086 to 1089 | 1108 to 1127 | 1104 to 1106 | 1109 to 1126 |
| RX 7800 XT, before | 1202 to 1353 | 1242 to 1618 | 1637 to 1811 | 1708 to 1778 |
| RX 7800 XT, after | 1085 to 1100 | 1066 to 1111 | 1084 to 1087 | 1099 to 1113 |
| iGPU, Race Box Single Race + `slipstream` first, then Time Trial twice, before | 1432 | 1993 | 2296 | |
| same, after | 1226 | 1226 | 1235 | |

Every number is from `target/debug` (dependencies at opt-level 2); a release
build was not measured. `RssAnon` carries the whole growth and `RssFile` and
`RssShmem` stay at 70 to 80 MB and 0: the growth is anonymous heap, and the
overlay line would not show a GPU-side leak on this driver.

**Per-race or one-time?** Neither cleanly: it is allocator retention that jumps
at race 2 (+570 MB on the iGPU, +560 with `slipstream` first) and tapers off
(+0 to +60, then +300 in the `slipstream` flow). After the fix all races read
within 40 MB of each other, including the flow that loads the WebAssembly host
in race 1 only, so that host leaves nothing behind.

**What survives a race.** Nothing at the Rust level. `mallinfo2` (through a
`LD_PRELOAD` shim answering a signal) over four unfixed races shows the bytes in
use flat and the arena growing:

| | arena | in use (`uordblks`) | free in the arena (`fordblks`) |
| --- | --- | --- | --- |
| after race 1 | 856 MB | 164 MB | 692 MB |
| after race 2 | 1346 MB | 142 MB | 1204 MB |
| after race 3 | 1810 MB | 180 MB | 1630 MB |

A race load decodes and parses a few hundred megabytes of short-lived data on
several threads (`race-load`, `race-build`, `race-music`). glibc returns only the
top of a heap to the kernel by itself, so what is freed in the middle of an
arena stays resident, and the next load's allocations land past it. A
`malloc_trim(0)` after four races returned 1.2 GB (2271 to 1031 MiB). The
parked race is held on the activity stack under the menus
(`ActivityStack::paused_race`, `crates/game/src/app/stage/held.rs`) and dropped on
`LAUNCH RACE` (`race_build::drop_off_thread`), so the Rust side was already
releasing it.

**The fix.** `crate::heap::release_freed` calls `malloc_trim(0)` on glibc Linux
(a no-op elsewhere, one `#[allow(unsafe_code)]` with its SAFETY comment). It runs
where a lot was just freed, never on the frame thread:

- the end of `race_build::build` (the load's decode buffers are free once the
  scene is built), on the `race-build` thread;
- the `race-drop` thread, after it drops a parked or quit race;
- the end of the menus' shader compiles, on their thread ("Shaders compiled in the menus").

A third trim at the race hand-off (a `heap-trim` thread in
`Session::finish_race_loading`, for what the swap of the loading stage frees)
was measured and dropped: with it off, the iGPU read 1090/1096/1108/1098,
1108/1101/1111/1095 and 1081/1110/1102/1119 over three four-race runs, the same
as with it on.

A trim takes 6 to 20 ms (`RUST_LOG=oag_game=debug`, "returned freed heap").
`a_race_let_go_is_dropped_and_the_heap_returned_by_the_drop_thread` pins the
drop thread's call (a canary dead and the release count up by one once the
thread ends) and `race_build_polls_never_wait_on_the_build` (disc-backed) the
build's.

**Measuring it.** An in-race number is easy to take at the wrong moment: the
drive's `ticks N` is unthrottled, a 3000-tick race lasts a quarter of a second,
and a pause (Escape) frees about 450 MB of the race's live state by itself, so
read the resident set while `stage=race` (poll every 20 ms), not from a
sample taken after the next state line. The pause-menu value drifts between runs
for the same reason.

**Is the first race itself bigger than a week ago?** No change beyond noise. A
build of `d61d5a851` (2026-11-11, same walk, iGPU, two runs) reads 1194 and 1021
MiB in race 1 and 1221/1149 and 1667/1534 in races 2 and 3; this branch before
the fix read 1046 to 1255 in race 1. The old commit grows the same way.

**Does the lag track the growth?** Not in what the headless walk can measure.
The unthrottled sim in the walk runs 3000 ticks in 0.23 to 0.26 s in race 1, 2, 3
and 4 both before and after the fix (about 12000 ticks/s, load 3 to 5; a
Single Race with `slipstream` takes 0.7 to 1.0 s for its first 3000 ticks, wasm
module and opponents, and then 0.24 s in the Time Trials that follow). The
frame time and the input latency of a presented frame need a window and were
not measured on the Deck; an input is sampled once per tick into the
`InputSnapshot`, which does not depend on the heap.


**Reproducing it.** One process, several Race Box races, resident set read
while the race is the stage (the walk's `ticks N` is unthrottled, so a 3000-tick
race lasts a quarter of a second and a pause frees about 450 MB of the race's
live state by itself: poll `VmRSS` every 20 ms and keep the last value of
`"stage":"race"`, not a sample taken after the next state line):

```sh
# a profile of its own; MESA_VK_DEVICE_SELECT=1002:164e! is the Raphael iGPU, 1002:747e! the RX 7800 XT
export XDG_CONFIG_HOME=$P/c XDG_DATA_HOME=$P/d XDG_STATE_HOME=$P/s
env -u DISPLAY -u WAYLAND_DISPLAY MESA_VK_DEVICE_SELECT=1002:164e! \
  oag-game data/images/hdfury-ps3-eu-dec.iso --no-audio --no-intro --state-log state.jsonl --drive '
    boot; select racebox; press cross; until page=race
    select launch_race; press cross; until screen=picker within 600; press cross
    until screen=picker within 600; press cross; until stage=race within 3000; ticks 3000; escape; ticks 60
    select quit_race; press cross; until page=main within 600; select racebox; press cross; until page=race within 600
    select launch_race; ...   # the same three lines again for each further race'
```

`slipstream` first: `OAG_MODS=assets/mods/official`, `[mods] enabled =
["oag.slipstream"]` in the profile's `settings.toml`, `set race.mode=single_race`
for race 1 and `set race.mode=time_trial` after. The live-versus-free split is
`mallinfo2` read from inside the process: `LD_PRELOAD` a shared object whose
constructor blocks `SIGUSR1`/`SIGUSR2` and starts a thread in `sigwait`; on
`SIGUSR1` it appends `arena`, `hblkhd`, `uordblks` and `fordblks` of
`mallinfo2()` to a file, on `SIGUSR2` it calls `malloc_trim(0)` first (a handler
doing the same can deadlock inside a `malloc`). Send `SIGUSR1` from the poller.

## The mmap threshold (glibc Linux)

**What it is.** glibc serves an allocation of at least the *mmap threshold* with a mapping of
its own, which goes back to the kernel when it is freed; smaller ones come from the arenas and
stay resident until a trim. The threshold is dynamic: **freeing a mapped chunk raises it to that
chunk's size** (up to 32 MiB) and moves the trim threshold to twice that. One large buffer freed
on a load thread (a decoded archive entry, a texture) therefore sends every later buffer up to
that size to the arenas, where it fragments the heap and stays in the peak. The read-ahead found
it: reading Omega's 31 MiB model container on the `race-prefetch` thread raised Omega's peak
1,525 to 1,825 MiB (`docs/architecture/load-time.md`, "Tenth round").

**The fix.** `crate::heap::pin_mmap_threshold` (called once from `app::main` after logging, before
any load thread) `mallopt`s `M_MMAP_THRESHOLD` to 4 MiB and `M_TRIM_THRESHOLD` to 8 MiB
(`MMAP_THRESHOLD`, `TRIM_THRESHOLD` in `crates/game/src/heap.rs`; one `#[allow(unsafe_code)]`
with its SAFETY comment). Setting an `M_*` option also switches glibc's dynamic adjustment off.
A user's `MALLOC_MMAP_THRESHOLD_` or a `glibc.malloc.mmap_threshold` in `GLIBC_TUNABLES` wins and
nothing is set (the trim threshold likewise for `MALLOC_TRIM_THRESHOLD_` /
`glibc.malloc.trim_threshold`). A no-op on Android (bionic), musl, macOS, Windows and the web.
`debug` line: `glibc mmap threshold pinned at 4194304 bytes` (or `left to the environment`).
`a_big_free_does_not_move_the_threshold_once_it_is_pinned` frees a 16 MiB buffer and checks that
a 5 MiB one is still its own mapping (`mallinfo2().hblkhd`); with the `mallopt` call left out it
fails.

**The trim threshold has to come with it.** Pinning only the mmap threshold freezes glibc's
trim threshold at its 128 KiB default, and every heap then shrinks and regrows through the load:
HD's launch from the menus went from 130,000 to 2,000,000 minor faults (sys time 0.6 to 2.3 s,
confirm to first frame 2.2 to 4.0 s). Raising the trim threshold to 8 MiB brought it back to
2.2 s and 210,000 faults.

**Measured.** Debug build (`target/debug`), headless, `--no-audio --seed 7`, a fresh profile per
run, `perf stat -e instructions:u` and `/usr/bin/time` around `oag-game`, median of 3 interleaved
runs per cell (5 for the dwell table), load average 5 to 70 (other lanes' gates ran on the
machine; instructions, peak RSS and fault counts do not depend on it, the times do and the
dwell table below was taken at load 6 to 20). "race" is `--race --screenshot --ticks 1`; "menu"
is the `--drive` walk of the Tenth round (Track Select, 2 s dwell on Ship Select, press,
`until stage=race`; 2048's own front end has no such walk, so race only). Peak RSS in MiB, `base`
is `main`; the minor faults are the price (kernel work for mappings that used to be reused).

| Title, path | Peak RSS base | pinned 4 MiB | Minor faults base to pinned | Instructions (user) |
| --- | ---: | ---: | ---: | --- |
| Omega, menu | 1,519 | **1,411 (-7.1 %)** | 300k to 499k | 244.5 G, 244.4 G |
| Omega, race | 1,603 | **1,543 (-3.7 %)** | 204k to 374k | 166.7 G, 166.6 G |
| HD Fury, menu | 1,143 | **1,111 (-2.8 %)** | 134k to 214k | 56.8 G, 56.9 G |
| HD Fury, race | 763 | 754 (-1.2 %) | 107k to 155k | 34.3 G, 34.3 G |
| Pulse PS2, menu | 509 | **470 (-7.7 %)** | 79k to 88k | 53.6 G, 53.6 G |
| Pulse PS2, race | 393 | 377 (-4.1 %) | 56k to 64k | 29.3 G, 29.3 G |
| Pulse PSP, menu | 330 | 321 (-2.7 %) | 53k to 65k | 22.0 G, 22.0 G |
| Pulse PSP, race | 272 | 274 (+0.7 %, noise) | 36k to 41k | 13.1 G, 13.1 G |
| Pure, menu | 337 | 327 (-3.0 %) | 47k to 62k | 22.1 G, 22.1 G |
| Pure, race | 287 | 291 (+1.4 %, noise) | 39k to 40k | 12.1 G, 12.1 G |
| 2048, race | 512 | 497 (-2.9 %) | 70k to 108k | 35.5 G, 35.5 G |

The Tenth round measured Omega's menu path at 1,525 on `main` and 1,403 with
`MALLOC_MMAP_THRESHOLD_=4194304` in the environment; the call reaches 1,411. The user-mode
instruction counts do not move in any cell (kernel work is not counted by `:u`; the fault and
sys columns are the cost). Confirm to first frame with a 2 s dwell, base to pinned: Pulse PSP 926
to 954 ms, Pure 960 to 850, PS2 1,302 to 1,249, HD 2,232 to 2,198, Omega 7,470 to 6,958 ms
(load 5 to 70: inside the spread everywhere).

**Choosing 4 MiB.** Omega's menu peak at 1 / 4 / 8 MiB (trim twice that): 1,354 / 1,406 / 1,421;
HD 1,093 / 1,103 / 1,115; PSP 311 / 319 / 338; minor faults on HD's menu path 393k / 213k / 160k
and on Omega's 662k / 487k / 491k, sys time 0.94 / 0.77 / 0.65 s on HD. 1 MiB cuts the peak most
and doubles the faults (every 1 to 4 MiB texture buffer becomes a mapping); 8 MiB keeps almost no
RSS on PSP. 4 MiB keeps most of the cut at about half of 1 MiB's faults.

**With it, the read-ahead takes the model container.** HD's 19 MiB and Omega's 31 MiB container
is read by the prefetch again (`crates/raceplay/src/load/prefetch.rs`). `--drive` menu path, 2 s
dwell, median of 5 interleaved runs at load 6 to 20, `main` / pinned without the container /
pinned with it: Omega peak 1,535 / 1,414 / 1,414 MiB, confirm to first frame 6,688 / 6,786 / 6,572
ms; HD 1,173 / 1,102 / 1,115 MiB, 2,226 / 2,252 / 2,226 ms; Pulse PSP 330 / 319 / 320 MiB,
903 / 917 / 908 ms (PSP's `track.vex` is not external, so the container does not apply). The
container buys 0 to 3 % of the time (inside the spread on HD and PSP), and Omega's peak stays
below `main`'s instead of rising 300 MiB.

**Reproducing.** The method of the Tenth round (`docs/architecture/load-time.md`) under a
scratch profile, `/usr/bin/time -f '%M %S %R'` (peak RSS in KiB, sys seconds, minor faults) and
`perf stat -e instructions:u` around `oag-game`. The unpinned side is a build of `main` (the
`mallopt` call is the only difference); a user-set `MALLOC_MMAP_THRESHOLD_=4194304
MALLOC_TRIM_THRESHOLD_=8388608` gives the pinned side on that build. Not measured: the Steam Deck, Windows, macOS (their allocators are
not glibc's), a release build.

## A finished race held under its replay (ADR-0099 step 5)

**Verdict: HD/Fury fits on the S21 since the held race sheds its scene.** With
the whole finished race held (step 4), the app was killed for low memory while
loading the replay, in three of three runs ("After: the race held" below). With
the fallback built (the held race drops its GPU scene and takes the viewer's back
on EXIT, "After: the scene shed"), three of three HD walks reached the viewer,
popped back to the end menu and left for the menus. Pulse fits everywhere
measured.

**The "before" numbers.** [ADR-0099](adr/0099-a-run-context-and-an-activity-stack-own-navigation.md)
step 4 keeps a finished race resident under its replay viewer. These are the
figures on `main` at `cf7f3217d`, where WATCH REPLAY still drops the finished race
(live heap at (c) matches (b): 977 against 959 MiB on HD; the phone's native heap
1007 against 989). All figures are MiB.

Points, all from one process walking one Time Trial flown by `--autopilot`:

- **pre**: the RACE page, before the first race.
- **a**: in the race, sim ticks 3000 to 3600.
- **b**: the finished race's end menu, the 700 sim ticks the walk holds it.
- **c**: the replay viewer after WATCH REPLAY from that menu, ticks 3000 to 3600.
- **d**: the main menu after leaving the viewer (after the held race: after RETURN TO
  MENUS from **e**). **d trim**: the same after `malloc_trim(0)`.

Three runs per cell, each value the median over the window's samples, then over the
runs. Live heap agrees within 10 MiB between runs; (a) and (b) agree within 30 unless
a range or a note says otherwise; resident figures at pre, (c) and (d) move by up to
70. Titles: Pulse PSP
(`pulse-psp-eu.chd`) and HD/Fury (`hdfury-ps3-eu-dec.iso`, the decrypted image;
the table in the section above used `.iso`).

**Setup differences that matter.** The walk is headless (`--drive`) at 1440x816,
draws only at its screenshots and has no swapchain, so a windowed race holds more.
`--no-soundtrack` leaves out music decoding. Desktop is `target/debug` on glibc
(Ryzen 9 7900, Linux 7.3.6, glibc 2.44; load 0 to 20 across runs, memory did not
move with it). The phone is a Galaxy S21 (SM-G991B, Mali-G78, Android 14,
7.0 GiB) running the `dist` APK (Scudo), battery 28 to 34 C. Both platforms ran a
fresh profile with default settings (the phone's own was moved aside), so the
phone's `graphics.texture_compression` was `original`.

### Desktop

RSS is `VmRSS`. Live heap is `mallinfo2` `uordblks + hblkhd`, one reading per
window. VRAM and GTT are the process's own `/proc/<pid>/fdinfo` figures; **none of
them is in `VmRSS`**.

| Pulse PSP | pre | a | b | c | d | d trim |
| --- | --- | --- | --- | --- | --- | --- |
| RX 7800 XT: RSS | 178 | 278 | 279 | 332 | 338 | 226 |
| RX 7800 XT: live heap | 81 | 179 | 182 | 195 | 97 | 97 |
| RX 7800 XT: VRAM | 78 | 346 | 348 | 383 | 188 | 188 |
| iGPU (Raphael): RSS | 181 | 281 | 282 | 331 | 339 | 227 |
| iGPU: live heap | 81 | 182 | 185 | 198 | 100 | 100 |
| iGPU: VRAM + GTT | 64 + 15 | 201 + 155 | 201 + 156 | 233 + 161 | 33 + 162 | 33 + 162 |

| HD/Fury | pre | a | b | c | d | d trim |
| --- | --- | --- | --- | --- | --- | --- |
| RX 7800 XT: RSS | 350 | 1121 | 1122 | 1166 | 1005 | 359 |
| RX 7800 XT: live heap | 200 | 956 | 959 | 977 | 212 | 212 |
| RX 7800 XT: VRAM | 230 | 972 | 974 | 982 (to 1060) | 319 (269 to 383) | same |
| iGPU: RSS | 356 | 1123 | 1124 | 1170 | 1014 | 363 |
| iGPU: live heap | 200 | 959 | 963 | 980 | 215 | 215 |
| iGPU: VRAM + GTT | 184 + 47 | 258 + 736 | 258 + 739 | 234 + 771 | 154 + 244 | same |

`VmHWM` for HD is 1268 up to (b) and **1850 by (c)** (the replay's load). Today
that load starts with the finished race already dropped (VRAM falls from 974 to
406 within 0.3 s of the loading stage).

**A full field costs a little more than a Time Trial.** Same walk to (a) with
`race.mode=single_race` (eight craft; two runs, RX 7800 XT): HD live heap 1004
against 956 and VRAM 1046 against 972; Pulse 183 against 179 and about 350 against
346. A mid-Tournament leg, the case step 4 serves, is the full field.

### Galaxy S21

`resident + swap` is `VmRSS + VmSwap`, which includes the Mali buffers mapped into
the process. HD runs into zram, so `VmRSS` alone spreads by 700 MiB between runs
while the sum holds within 15 up to (b). `GPU` is `dumpsys gpu --gpumem`.
**`dumpsys meminfo`'s TOTAL PSS and RSS leave the GPU memory out** (its Graphics
row reads 2 MiB here).

| Pulse PSP | pre | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| resident + swap | 321 | 728 | 728 | 778 | 501 |
| native heap alloc | 61 | 180 | 183 | 197 | 89 |
| GPU | 39 | 339 | 339 | 339 | 104 |
| TOTAL PSS | 168 | 264 | 265 | 313 | 271 |
| TOTAL RSS (meminfo) | 272 | 368 | 369 | 417 | 375 |

| HD/Fury | pre | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| resident + swap | 690 | 2998 | 2993 | 3249 | 966 |
| native heap alloc | 188 | 984 | 989 | 1007 | 210 |
| GPU | 209 | 1869 | 1868 | 2124 | 335 |
| TOTAL PSS | 377 | 1035 | 1035 | 1057 | 556 |
| TOTAL RSS (meminfo) | 462 | 910 | 844 (356 to 1093) | 1009 | 529 |

HD fits today: all three walks finished. `VmHWM` reaches 3250 to 3363, and 22, 15
and 0 cached processes of other apps died during the three HD walks (none during
Pulse's), which is consistent with memory pressure; the `lmkd` lines were not
captured. HD's GPU figure is about twice the desktop's because Mali has no BC and
the disc's blocks are uploaded as RGBA8
([texture compression](../rendering/texture-compression.md)).

### After: the race held

`6d4b3b5d6` (step 4 landed: WATCH REPLAY pushes over the finished race), the
same walk up to (c), three runs per cell, medians as above. (c) is now the viewer
over a held race. **e** is the finished race's end menu again, after EXIT popped
the viewer, held for 700 more sim ticks.

Desktop, RX 7800 XT, `target/debug` (load 11 to 31 across runs). The iGPU and the
Steam Deck were not re-run.

| Pulse PSP | pre | a | b | c | e | d | d trim |
| --- | --- | --- | --- | --- | --- | --- | --- |
| RSS | 179 | 275 | 279 | 381 | 320 | 317 | 231 |
| live heap | 81 | 178 | 180 | 288 | 183 | 96 | 96 |
| VRAM | 78 | 344 | 344 | 606 | 346 | 119 | 119 |

| HD/Fury | pre | a | b | c | e | d | d trim |
| --- | --- | --- | --- | --- | --- | --- | --- |
| RSS | 346 | 1114 | 1121 | 1891 | 1108 | 1030 | 349 |
| live heap | 200 | 956 | 959 | 1761 | 965 | 214 | 214 |
| VRAM | 230 | 972 | 974 | 1841 | 985 | 255 (to 323) | same |

Live heap and VRAM agree within 6 MiB between runs outside HD's (d). One Pulse run
read `VmRSS` 90 to 150 lower from (b) on with the same live heap and VRAM; the
sampler does not record `VmSwap`, so why is not known. HD's `VmHWM` is 1257 up to
(b) and **2006 by (c)** (before: 1850).

Galaxy S21, `dist` APK, battery 25 to 34 C, 3.1 to 3.4 GiB available before each
run.

| Pulse PSP | pre | a | b | c | e | d |
| --- | --- | --- | --- | --- | --- | --- |
| resident + swap | 321 | 762 | 764 | 1130 | 823 | 427 |
| native heap alloc | 61 | 181 | 184 | 305 | 190 | 93 |
| GPU | 39 | 339 | 339 | 602 | 340 | 72 |
| TOTAL PSS | 166 | 296 | 297 | 400 | 358 | 230 |
| TOTAL RSS (meminfo) | 263 | 392 | 394 | 497 | 455 | 327 |

| HD/Fury | pre | a | b | at the kill, per run |
| --- | --- | --- | --- | --- |
| resident + swap | 663 | 2988 | 2991 | 4773, 4914, 4822 |
| native heap alloc | 188 | 994 | 998 | 1377 to 1388 |
| GPU | 209 | 1868 | 1868 | 3395 to 3443 |
| TOTAL PSS | 337 | 1033 | 1036 | - |
| TOTAL RSS (meminfo) | 432 | 1084 | 1069 | - |

- **All three HD runs ended during the replay's load.** `dumpsys activity
  exit-info` gives `reason=3 (LOW_MEMORY)` for each, and the viewer never opened
  (no (c), **e** or (d)). Other apps' services and the launcher were killed in the
  same seconds. The kill came at 4.8 to 4.9 GiB of resident plus swap, about 67 %
  of the 7200 MiB, with the load unfinished, so the peak a finished load would
  need is not known.
- **Android then starts the activity again without the launch file**, so without
  `--no-audio`: the relaunched instance opened the audio output (media volume was
  0 on these runs). `adb.py` stops the app as soon as the walk's process is gone.

Measured held-race cost ((c) after minus (c) before) against the estimate below:

| | heap | GPU memory | together | estimated |
| --- | --- | --- | --- | --- |
| Pulse, RX 7800 XT | 93 | 223 | 316 | 250 to 350 |
| Pulse, S21 | 108 | 263 | 371 (resident + swap: 352) | about 330 |
| HD, RX 7800 XT | 784 | 859 | 1643, about 1.6 GiB | 1.3 to 1.5 GiB |
| HD, S21 | not reached | not reached | at least 1782 over (b) when killed | about 2.3 GiB |

- **The pop leaves the held race intact and releases the watch**: VRAM at **e**
  is 346 (Pulse) and 985 (HD), against 344 and 974 at (b).
- **Leaving the end menu for the main menu releases both** (VRAM at (d): 119 and
  255).

### After: the scene shed

The fallback ADR-0099 migration step 5 names, as built: WATCH REPLAY takes the
finished race's `race::Scene` off its `RaceStage` (`RaceStage::scene` is an
`Option`) and drops it on the `race-drop` thread, which trims the heap, before the
recording's race starts loading (`Session::watch_last_race`). EXIT moves the
viewer's scene into the held race (`Session::pop_watch`): the recording is this
race's own, so its scene is of the same circuit and grid, and no load runs. Only
a finished race under its own watch sheds; a race paused under the menus keeps its
scene, because the menus draw it and a watch from REPLAYS is another race. A
watch whose load fails has no scene to give back: the end screens then draw over
no race, with a warning in the log.

Same walk and points as above, three runs per cell, medians, on `1fb7b9cb2`.

Desktop, RX 7800 XT, `target/debug` (load 5 to 29 across runs).

| Pulse PSP | pre | a | b | c | e | d | d trim |
| --- | --- | --- | --- | --- | --- | --- | --- |
| RSS | 177 | 279 | 281 | 361 | 328 | 341 | 230 |
| live heap | 81 | 180 | 183 | 233 | 185 | 98 | 98 |
| VRAM | 78 | 352 | 353 | 387 | 387 | 192 | 192 |

| HD/Fury | pre | a | b | c | e | d | d trim |
| --- | --- | --- | --- | --- | --- | --- | --- |
| RSS | 347 | 1115 | 1119 | 1656 | 1401 | 1310 | 350 |
| live heap | 200 | 958 | 962 | 1484 | 969 | 218 | 218 |
| VRAM | 230 | 979 | 982 | 1127 | 1066 (989 to 1069) | 275 | 275 |

HD's `VmHWM` by (c) is **1753** (step 4: 2006; before step 4: 1850).

Galaxy S21, `dist` APK of the same commit, media volume 0, every run ended by the
walk's own stop (`exit-info`: `reason=10 (USER REQUESTED)`).

| Pulse PSP | pre | a | b | c | e | d |
| --- | --- | --- | --- | --- | --- | --- |
| resident + swap | 314 | 752 | 754 | 803 | 761 | 491 |
| native heap alloc | 61 | 175 | 179 | 237 | 185 | 88 |
| GPU | 39 | 339 | 339 | 339 | 339 | 104 |
| TOTAL PSS | 171 | 298 | 299 | 354 | 306 | 271 |
| TOTAL RSS (meminfo) | 255 | 381 | 382 | 432 | 390 | 352 |

| HD/Fury | pre | a | b | c | e | d |
| --- | --- | --- | --- | --- | --- | --- |
| resident + swap | 689 | 3025 | 3028 | 3907 | 3503 | 965 |
| native heap alloc | 188 | 987 | 991 | 1540 | 996 | 214 |
| GPU | 209 | 1869 | 1869 | 2277 | 2221 | 303 |
| TOTAL PSS | 378 | 1052 | 1055 | 1561 | 1227 | 594 |
| TOTAL RSS (meminfo) | 459 | 1124 | 1127 | 525 (402 to 1109) | 300 | 347 |

HD's `VmHWM` reaches 3721 to 3731; the step-4 kills came at 4773 to 4914 of
resident plus swap.

**A full field on the S21**, the case a mid-Tournament leg is: the same walk with
`set race.mode=single_race` (eight craft) passed as `adb.py --walk`, three runs,
all three through the viewer and back to the end menu.

| HD/Fury, Single Race | pre | a | b | c | e | d |
| --- | --- | --- | --- | --- | --- | --- |
| resident + swap | 657 | 3393 | 3389 | 4014 | 3556 | 930 |
| native heap alloc | 188 | 1032 | 1037 | 1591 | 1042 | 212 |
| GPU | 209 | 2202 | 2202 | 2335 | 2202 | 239 |

`VmHWM` 3604 to 3739. NEXT RACE after a watch is proven on the desktop by
`drive_ground_truth::tournament::a_tournament_leg_watched_again_comes_back_to_its_next_race`,
not walked on the phone.

Held-race cost, (c) minus (c) before step 4:

| | heap | GPU memory | together | step 4 |
| --- | --- | --- | --- | --- |
| Pulse, RX 7800 XT | 38 | 4 | 42 | 316 |
| Pulse, S21 | 40 | 0 | 40 (resident + swap: 25) | 371 |
| HD, RX 7800 XT | 507 | 145 | 652 | 1643 |
| HD, S21 | 533 | 153 | 686 (resident + swap: 658) | killed |

**What the held 1.6 GiB was.** The GPU half was the scene: shedding it takes
VRAM at (c) from +859 to +145 on HD. About 280 MiB of the heap went with it (the
scene's CPU side). The heap that stays is the race itself, which runs on behind
the end screens after the pop (`RaceSim::runs_on_after_the_line`) and so keeps
what it plays and draws with. A `heaptrack` of one HD walk stopped at (b)
(`target/debug`, the live heap at the kill 911 MiB, attributed by the
innermost frame in our crates, so approximate) puts the race's largest parts at:
the sound banks about 230 MiB (`oag_sound::sfx::banks`, decoded PCM), the particle
library about 170 (`oag_fx::psys`, the sprite sheet and its chains), the track's
decoded RCS scene about 150 (`oag_mesh::mesh::rcs::scene`) and the pads 38. The
viewer's race loads its own copy of the banks and the particle library.

**The pop costs no load.** The end menu is on screen in the first state-log sample
after the viewer's last (20 ms apart), on both titles, in every run.

**The end screens look the same.** Each run's (b) and (e) were compared with a
build of `a737d676b` (step 4, the scene held) under the same walk and seed: (b)
is identical on both titles, and Pulse's (e) is identical pixel for pixel in three
of three runs. HD's (e), 100 ticks after the pop, differs by at most 25 of 255 in
the bright parts of the picture: HD's adaptive exposure eases in from the
replay's last frame rather than the race's. A shot 700 ticks later differs by at
most 1. The adapted luminance lives on the GPU (`oag_post::hd_bloom::Chain` can
pin it, not read it), so carrying it across would need a readback when the scene
is shed. Omega's tone map and 2048's composite adapt the same way and were not
measured.

```sh
# the comparison: a build of the step-4 commit as <main-binary>
python3 scripts/memwalk/desktop.py hd <out>/main --gpu 1002:747e --binary <main-binary>
python3 scripts/memwalk/desktop.py hd <out>/ours --gpu 1002:747e
# then compare <out>/{main,ours}/profile/shots/{b,e}.png
```

### After: the watch built from the race

WATCH REPLAY now loads nothing: the watch borrows the finished race's scene and
overlays and starts a race again from the same setup, whose view clones share the
sound banks and particle library (`Arc`s) with the finished race
([replays](../ui/replays.md), "WATCH REPLAY without a load"). The fallback above
still runs for a network race and the web.

Galaxy S21, `dist` APK of `watch-reuse-scene` (on `0432df317`), media volume 0,
the full-field walk (`set race.mode=single_race`, passed as `adb.py --walk`), three
runs, all three through the viewer and back to the end menu with one race load each
(the race's own) and ended by the walk's stop (`reason=10 (USER REQUESTED)`). The
before column is "A full field on the S21" above.

| HD/Fury, Single Race | pre | a | b | c | e | d | c before |
| --- | --- | --- | --- | --- | --- | --- | --- |
| resident + swap | 688 | 3411 | 3410 | 3493 (3452 to 3542) | 3416 | 950 | 4014 |
| native heap alloc | 190 | 1044 | 1049 | 1131 | 1053 | 223 | 1591 |
| GPU | 209 | 2221 | 2221 | 2258 | 2221 | 368 | 2335 |

`VmHWM` 3340 to 3615 (before: 3604 to 3739). The watch costs **83 MiB** of
resident plus swap over the end menu (b), against 625 before: 82 of native heap
(the second race's simulation and view state) and 37 of GPU memory. The peak is
now the race itself, not the watch.

### What holding the race would cost

**The estimate made from the before numbers**: (b) minus the floor (d), the race itself being
what (b) has and (d) does not. It assumes the two race scenes share nothing (the
texture upload cache is per `Scene::new`).

| | heap | GPU memory | together |
| --- | --- | --- | --- |
| Pulse, RX 7800 XT | 85 | 160 (270 against pre) | about 250 to 350 |
| Pulse, iGPU | 84 | 163 (278 against pre) | about 250 to 360 |
| Pulse, S21 | 94 | 235 | about 330 |
| HD, RX 7800 XT | 748 | 655, 591 to 710 (745 against pre) | about 1.3 to 1.5 GiB, half of it VRAM |
| HD, iGPU | 747 | 596 (766 against pre) | about 1.3 to 1.5 GiB, all system RAM |
| HD, S21 | 780 | 1533 | about 2.3 GiB |

- **Heap** is live heap on desktop and native heap alloc on the phone. Do not use
  `VmRSS` (b) minus (d): it reads 113 on HD and -59 on Pulse, because the race
  dropped on leaving the viewer is not returned to the kernel (the Open bullet
  below). `VmRSS` (b) minus **d trim** agrees with live heap on HD (762 against
  748) and not on Pulse (53 against 85, fragmentation).
- **GPU memory** has two floors because (d) retains more than (pre): the low
  figure is against (d), the high one against (pre).
- The phone's `resident + swap` (b) minus (d) is 228 (Pulse) and 2020 (HD), in
  line with the two columns added.

**The risk is the replay's load, not the steady state.** HD's load peaks 580 above
a first race load even with the finished race dropped. With the race held, an
upper estimate is today's peak plus the held race: about 2600 MiB of `VmRSS` on
desktop (1850 + 750), and about 5300 to 5700 MiB on the S21 (`VmHWM` 3250 to 3363
plus 2020 to 2313), on a phone with 7200 MiB in total that had 3000 to 3600
available with the game not running. Pulse is not a concern on any of these. **Steam Deck not
measured**; the iGPU row is the nearest proxy (shared system RAM). 2048, a desktop
release build and the VRAM ceiling were not measured.

### Reproducing it

The samplers are in `scripts/memwalk/`. Each run takes a new, empty directory
`<out>`; `tables.py` takes the runs of one cell and prints medians, ranges and the
(b) minus (d) estimate.

```sh
cargo build -p oag-game --bin oag-game      # target/debug, what the desktop rows are
python3 scripts/memwalk/desktop.py pulse <out>/1 --gpu 1002:747e   # 1002:164e is the iGPU
python3 scripts/memwalk/desktop.py hd <out-hd>/1 --gpu 1002:747e
just deploy android --serial <serial>
python3 scripts/memwalk/adb.py pulse <out-phone>/1 --serial <serial>
python3 scripts/memwalk/tables.py <out>/1 <out>/2 <out>/3
```

- **The walk** is `scripts/memwalk/walk.sh pulse|hd`; both samplers run it. SHA-256
  of its output for the after numbers:
  `pulse` `9382ae9c6d6650796d8dd101bf8fd52bb93802291089fd09b635cec656bded80`,
  `hd` `1896bdad4809fafb949c6ccd71962f106ec9e3bae38f0856d652df6d9c09a06f`.
  The before numbers used the same lines up to (c) and ended
  `escape; until page=replays within 400; ticks 30; press circle; until page=main within 100`
  (`pulse` `c0b69394eb8ac1032f98cf657bafdecc227cc43f24442a4227d064d321be3e05`,
  `hd` `69ddcd222099875b836e63ecd4acea02052c0254ab26a80b47676d72e2e2c030`); that tail
  only fits a build whose viewer exits to REPLAYS. Now EXIT pops back to the end
  menu, the walk holds it for **e**, and `up` (three presses on Pulse, two on HD)
  puts the cursor on RETURN TO MENUS.
  `ticks` runs unthrottled and `until` runs one tick per 16.7 ms, so each point is
  held by an `until` on `sim_tick`. A menu has no tick to wait on, and a long
  `ticks` there starts the attract demo, hence `key; ticks 1000`.
- **The points** (which state line is which) are `points.window`.
- **Desktop** (`desktop.py`) runs the walk with `--seed 7` on a profile under
  `<out>`, with `OAG_MODS` and `OAG_TRACKS` empty, and builds and preloads
  `mallshim.c` for the live heap: one `mallinfo2` reading per point (the shim of
  "A second race in one session", "Reproducing it") and a `malloc_trim` in (d).
- **Phone** (`adb.py`) writes the [launch file](../tools/android.md) for the
  installed app, which must not be running. The walk writes settings, records and a
  replay, so the script renames `files/config` and `files/data/oag/replays` to
  `*.keep` and renames them back. The `dist` build has no `--seed`, so the phone
  flies a different race (finish at sim tick 6833 against 6786 on Pulse). The
  headless walk drew no ANR.
- **Checked through these scripts**, one run each: held-race live heap 748 (HD) and
  83 (Pulse) on the RX 7800 XT, and 93 heap plus 235 GPU for Pulse on the S21,
  with the phone's profile byte-identical afterwards.
- **The full-field figures**: the walk with `race.mode=single_race`, cut after its
  (a) line (the one ending `until sim_tick=3600 within 700`) with `quit` appended,
  passed as `--walk <file>`.

## Kept across races

A race keeps two things for the next one (`oag_game::app::race_cache`), so a second race
starts in a fraction of the first's time ([load time](load-time.md), "Twelfth round"):

- **The race scene's pipelines and shader modules**, for the life of the GPU device
  (`Gpu::race_pipelines`, an `oag_mesh_render::mesh_render::KeptBuildCache`). The scene's build
  cache (`pipeline_cache::Scope`) starts from the kept set and hands it back when the scene
  is built; the least recently asked for go first. The foliage pipelines a race compiles later on a worker
  (the switch to depth sort) build through the same set (`Kept::build_more`), counted as
  that race's. A pipeline holds about **71 KiB** resident
  (RADV on the RX 7800 XT: 1,200 pipelines of `mesh.wesl` added 87 MB to `VmRSS`), so a Pulse
  race's 63 are about 4.5 MiB and an HD race's 86 to 91 about 6.5 MiB. Not kept on the web.
- **Archive entries whose read costs a decode** (an inflated PSARC block, an LZSS WAD entry,
  any entry of a CHD image), across race loads (`oag_assets::kept_reads`): whole entries up
  to 32 MiB, least recently used dropped first, keyed by the archive and the entry name. A
  layer's file (an override, a mod, the fallback) is never kept. An HD race leaves about
  190 MiB, a Pulse race about 9 MiB. **The store is filled off the load's path**: a load
  only names what it decoded (`kept_reads::want`), and as a race is left for the menus
  (`Session::leave_race`: its results, or QUIT from its pause menu) a worker reads those
  entries again into the store (`race_cache::between_races`, `kept_reads::fill`: about 869
  entries, 194 MB in 450 ms on HD Fury's default circuit). A race load that starts while it
  runs stops it, even one whose worker had not been scheduled yet when the load began, and what
  it had not read is named again. Not on "no race on the stage
  stack": a race's loading screen is not a race stage, so that fired during the load itself. Copying each entry as the load read it put a second copy in
  fresh pages on the critical path: about 42,000 more minor faults and +3.4 % on HD's first
  race ([load time](load-time.md), "Twelfth round"). A tournament's next leg loads a new
  circuit straight from the finished leg's end screens, so the fill also starts when those come
  up for a leg with one to follow (`Session::build_endrace`; the race is finished and stopped).
  RACE AGAIN reuses the whole scene and needs none.

**The budget is a function of the memory the machine reports**, never of what kind of machine
it is (`race_cache::budget`). Before each race load (`Session::start_race_loading`) it is a
quarter of the memory available beyond a reserve of half the installed memory (at least
3 GiB), counting what the two stores hold as available, under one ceiling of 512 MiB for both
together. The pipelines come first, each counted at its measured 71 KiB; the archive entries
get the rest (`race_cache::split`). On an adapter that shares system memory the GPU's
allocations are already out of what is available; wgpu reports no adapter memory size, and the
stores hold no GPU memory, so no adapter figure enters. The memory is read from `/proc/meminfo`
(`MemAvailable`, `MemTotal`) on Linux and Android; where it cannot be read the budget is 0. A
budget of 0 names nothing, so no fill starts and the next race, a tournament's next leg included,
reads and decodes everything again; that is what a machine with less than half its memory free
gets (31 GiB on a 62 GiB one). The pipelines are still kept, so what that costs is the entries'
decode alone (about 9 MiB of entries on Pulse, 190 MiB and about 450 ms of worker decode on HD
Fury); its share of a second race's load is not measured apart from the pipelines'. A test that asserts a fill gives the reading
(`OAG_TEST_MEMINFO_MIB=total,available`) rather than take the machine's. On
the web it is 0 because wasm memory, once grown, is never handed back to the system: a cache
there would keep its high-water mark for the session.

Worked examples of the formula (`race_cache::tests`):

| Installed | Available | Budget |
| ---: | ---: | ---: |
| 62 GiB (this desktop) | 43 to 51 GiB | 512 MiB (the ceiling) |
| 14.5 GiB (a 16 GiB Steam Deck's managed memory) | 10 GiB | 512 MiB |
| 14.5 GiB | 8 GiB | 192 MiB |
| 7.6 GiB (an 8 GiB laptop) | 4.5 GiB | 179 MiB |
| 7.6 GiB | 2.9 GiB | 0 |
| 7.2 GiB (a Galaxy S21) | 3.4 GiB | 0 |

At a budget of 0 the pipelines are trimmed to the set the last race used, so they never hold
more than that race already held (about 6.5 MiB on HD; the 71 KiB per pipeline is RADV's, Mali's
is not measured). The budget is applied before a load; the entries change only in the menus
between races and the pipelines only while a scene builds, with one exception: the system's memory warning (winit's
`memory_warning`: Android's `onLowMemory`, iOS's warning) empties the entry store, sets the
budget to 0 until the next load, and trims the pipelines to the last race's set, at whatever
frame it arrives (nothing a running race reads is in either store). The ceiling and the 32 MiB
entry limit are chosen; the reserve of half the installed memory is what keeps a
machine whose free memory is under half its installed memory (a phone running the game) at 0.

**Peak RSS.** Two races in one process (the `--drive` walk of the Twelfth round), three runs
each at load 20 to 50: Pulse PSP 329 to 357 MB before, 345 to 380 after; HD Fury 1,115 to
1,321 MB before, 1,361 to 1,535 after. The HD rise (about 200 MB) is the store's 190 MiB plus
the pipelines, inside the 512 MiB budget.

**The dev overlay** (`graphics.perf_overlay = dev`) shows them under `MEM`:
`CACHE 195.6/512 MB  86 PIPES` (both stores' bytes, the pipelines at 71 KiB each, against the
budget, and the pipelines kept) and
`MEMO 61.0 MB  PREFETCH 0.0 MB` (the read memos and read-ahead stores alive now, both zero
outside a load: `oag_assets::read_memo::held_bytes`, `oag_assets::read_ahead::held_bytes`).
The pipeline count is the one the last build or trim left; the overlay never waits on a
build.

## Shaders compiled in the menus

The menus compile a race's pipelines ahead ([load-time.md](load-time.md), "A race's shaders compile
while the player is in the menus"), and glibc keeps what the driver's compiler frees. Anonymous
memory after 15 s in the menus, cold driver cache, workstation (RADV), one run each:

| Title | Without the pass | With it, no trim | With it, trimmed | Peak RSS, without / with |
| --- | --- | --- | --- | --- |
| Pulse PSP | 114 MB | 502 MB | 120 MB | 185 / 573 MB |
| HD Fury | 490 MB | 886 MB | 366 MB | 564 / 1,058 MB |
| 2048 | 380 MB | 776 MB | 381 MB | 641 / 852 MB |

So the pass ends with `release_freed` (20 to 52 ms on its own thread). Video memory grew by 0 to 7
MiB. The peak stays below that of the race that follows, which falls where the pass had finished
(Pulse 1,132 to 881 MB, HD 1,859 to 1,560 MB) and rises by up to 20 % where it had one second.

## Open

- A race holds about 1.1 GB in play on this build (debug, opt-level 2 for
  dependencies) and the load peaks at 1.3 to 1.4 GB: the first race is not
  smaller for the fix. About 450 MB of the in-race live heap is gone as soon as
  the race is parked behind the pause menu; what it is has not been attributed.
- The mmap threshold pin costs 30 to 90 % more minor faults on the load path
  (user instructions equal, confirm to first frame inside the spread on the
  desktop); a Steam Deck or Android measurement of the time is open.
- Windows and macOS were not measured; their allocators return memory
  differently and `release_freed` does nothing there. They have no available-memory
  reader either, so their budget is 0 ("Kept across races").
- Not yet checked: the Steam Deck itself, the campaign Time Trial path (the
  walk used Race Box) and the second race's lag on a presented frame.
- A race that ends by finishing is dropped in place on the frame thread
  (`Session::open_menus`), not through `drop_off_thread`; the next build's trim
  covers its memory. Measured on the way out of its end menu after a watch: HD
  sits at about 1030 MiB resident in the menus there, against 349 after
  `malloc_trim(0)`.
- **A finished race under its replay shares its banks and particle library with
  the watch** since WATCH REPLAY loads nothing ("After: the watch built from the
  race"): the watch costs 83 MiB over the end menu on the S21 (HD, full field),
  not about 650. The loading fallback (a network race, the web) still loads them
  twice; ASTC (`graphics.texture_compression`, the default on the S21 since
  2026-12-04) is the lever for the GPU half, not measured on this path.
- **The S21's GPU figure stays about 350 MiB above (b) on the end menu after the
  pop of a Time Trial** (2221 against 1869) until the menus (303); after a Single
  Race it is back at (b) (2202), and the desktop's settles 31 above (b) once the
  viewer's race is dropped. Where it is held (the driver's pools, or
  a larger handed-back scene) is not known.
- **A race paused under the menus keeps its scene under a watch from REPLAYS**,
  since the menus draw it. HD paused plus a watch from REPLAYS on the S21 is not
  measured.
- HD's exposure under the end menu eases in from the replay's last frame after the
  pop: visible at 100 ticks (1.7 s, up to 25 of 255 in the bright parts), gone by
  700 ticks (11.7 s); in between not measured ("The end screens look the same").
  Omega and 2048 adapt too and were not measured.
- The held race is not measured on the Steam Deck, the iGPU, 2048, a desktop
  release build or with a full field (a mid-Tournament leg).
