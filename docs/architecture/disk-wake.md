# The drive's wake

A race reads nothing from the system drive. Where the drive is allowed to sleep, that costs a rare long frame: the
first page the frame thread needs that the kernel no longer holds (code that runs once in minutes, such as a thread
start; a library page; a page of the swap file) is read from a drive that has gone to sleep. On the machine measured here
that is 34 ms, two frames at 60 Hz. `oag_game::disk_awake` keeps the drive from sleeping while a race runs.

## What the drive does

Linux lets an NVMe drive enter its low-power states by itself, after times set in `/sys/module/nvme_core/parameters/`. The
kernel's defaults, read on the machine measured here (Linux 7.2, a 512 GB Phison drive):

| Setting | Value | Meaning |
| --- | --- | --- |
| `default_ps_max_latency_us` | 100000 | the drive may enter any state it can leave within 100 ms |
| `apst_primary_timeout_ms` / `apst_primary_latency_tol_us` | 100 / 15000 | after 100 ms without I/O, a state with up to 15 ms of wake |
| `apst_secondary_timeout_ms` / `apst_secondary_latency_tol_us` | 2000 / 100000 | after 2 s without I/O, a state with up to 100 ms of wake |

## Measured

One 4 KiB `O_DIRECT` read from a fresh offset of a file on `/home` (the same drive as the program, its
libraries and the 1 GiB swap file), timed after the drive had been idle for the time given. Idle is read off
`/sys/block/nvme0n1/stat`, so any process's I/O resets it. 2026-12-26.

First, 76 reads at idles read every 0.25 s (a 512 MiB scratch file); the second read straight after each
first took 0.26 ms (median, 50 of the finer probe below).

| Idle before the read | Reads | First read: least, median, most |
| --- | --- | --- |
| under 0.25 s | 39 | 0.21, 1.22, 4.44 ms |
| 0.25 to 1.0 s | 28 | 1.08, 1.19, 2.62 ms |
| 1.0 to 1.5 s | 5 | 1.13, 1.19, 1.23 ms |
| 1.5 to 2.0 s | 1 | 1.19 ms |
| **2.0 s and over** | 3 | **34.35, 34.47, 34.48 ms** |

Then the step itself: the read is issued when the idle counter, polled every 10 ms, reaches the target, in a
random order, 10 rounds of six targets (the program's own file, 107 MB).

| Idle at the read | Reads | First read: least, median, most | Over 10 ms |
| --- | --- | --- | --- |
| 1.4 s | 8 | 1.13, 1.18, 1.26 ms | 0 |
| 1.6 s | 8 | 1.13, 1.20, 1.23 ms | 0 |
| 1.8 s | 8 | 1.13, 1.20, 1.22 ms | 0 |
| 1.9 s | 9 | 1.13, 1.23, 1.28 ms | 0 |
| **2.0 s** | 8 | **33.84, 34.36, 34.77 ms** | 8 |
| **2.1 s** | 9 | **33.75, 34.35, 39.43 ms** | 9 |

The drive wakes in 1.2 ms from the state it enters after 100 ms (`apst_primary_timeout_ms`) and in 34.4 ms
from the one it enters at 2.0 s. A read a second keeps it in the first; 1.9 s would leave 100 ms of margin,
which one late beat spends, so the period stays at 1 s.

The step sits at the two seconds of `apst_secondary_timeout_ms`, and its height is that of the hitches below.

## Whole races, with the read and without

Altima on Omega, 9,900 ticks, 1920x1080 offscreen, `OAG_RENDER_BENCH_RACE`, one build, the two arms taken in turn
(2026-12-26 and 27). A slow tick is one over 20 ms after the first hundred.

| | Races | With a slow tick | The slow ticks |
| --- | --- | --- | --- |
| read once a second | 20 | 0 | |
| `OAG_NO_DISK_AWAKE=1` | 20 | 3 | 35.2 and 34.9 ms in the tick the first song ends in, 34.8 ms at tick 315 |

Thirteen more races are left out: builds and tests ran beside them. The median tick is 0.7 ms in every counted race. Three
in twenty against none is a small sample (Fisher's exact test, one-sided, p = 0.12); the mechanism rests on the
reads above and on a sampler that found the frame thread waiting in `folio_wait_bit_common`, a page read, in 5 of 5
hitches of an earlier build.

## What the game does

While somebody plays a race (neither paused nor finished, and no attract demo: the rule idle inhibition has), a worker of its
own (`oag_thread::Worker`, started with the race's first frame) reads one 4 KiB block straight off the drive every
`oag_game::disk_awake::PERIOD` (1 s, half of the 2 s above). The block is one of 64 in
the first 256 KiB of the running program's own file, read with `O_DIRECT` so the page cache does not answer
it. Nothing is written. A pause, a menu and the end of a race stop it. The shared background worker
(`oag_thread::background`) would do, but a decode of the next song on it can run past the two seconds.

It stays off, with one `debug` line and never an error, on every platform but Linux and where the program's
file cannot be read directly (a tmpfs, an overlay, a FUSE mount such as an AppImage's). `OAG_NO_DISK_AWAKE=1`
leaves it off, for an A/B.

The read goes to the drive that holds the program. A game file, a library or a swap file on another drive is not
reached: that drive has its own sleep.

## Open

- What the reads cost in power is not measured. The drive stays in the state it enters after 100 ms (wake about 1.2 ms in
  the table) instead of the deeper one. To measure: the battery's `current_now` times `voltage_now` over two minutes each
  with and without `OAG_NO_DISK_AWAKE=1`.
- Other drives and other systems' power settings are not measured.
- Keeping the program's own pages in memory would cover the program only, not a library or the swap file.
- A program run from an AppImage has its file on a FUSE mount, which takes no direct read, so the game stays off there. A
  file in the player's own data folder would cover it.
