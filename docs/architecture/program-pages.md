# Program pages

Linux, Windows, macOS, Android and iOS all read a program from the drive a piece at a time, when the piece first runs,
and may drop it again when memory is short. Code that runs once in minutes is then read in the middle of a race, by the
thread that needs it. An NVMe drive that has been idle for two seconds may be asleep by then: 34 ms to wake on one
512 GB drive under Linux (60 reads around the two-second step, reported in pull request 54), two frames at 60 Hz.

`oag_thread::load_program_ahead()` asks for the whole program at once, on `oag_thread::background()`, so no frame waits
for it. It is one call on every platform, for wherever a load starts that a time-critical stretch follows. The game
calls it for a launch from the menus, `--race`, RACE AGAIN and the whole-race bench.

## What is loaded, and how

The program, and each library of 24 MiB or less (chosen, not measured), in requests of 2 MiB. Larger libraries are left
alone: on the workstation LLVM (164 MiB, linked by the software driver) and ICU's tables (31 MiB). The parts come from
the loader's own list of modules, so a mapped game file is never one of them.

| System | The list | The request |
| --- | --- | --- |
| Linux, Android | `dl_iterate_phdr` | `madvise(MADV_POPULATE_READ)`; a kernel before 5.14 gets `MADV_WILLNEED` |
| Windows | `K32EnumProcessModules` | `PrefetchVirtualMemory` |
| macOS, iOS | the program's Mach-O segments; the system's libraries lie in a shared cache and are not listed | `madvise(MADV_WILLNEED)` |
| Web | nothing: the module is in memory whole | |

`MADV_WILLNEED` is a hint, so after it the worker also reads one byte of every page of the program itself. It does not do
that for a library, which another thread may unload meanwhile; the requests themselves answer an error for a part that
is gone.

## Measured

A Pulse time trial on the workstation (Linux), release build, 9,000 ticks at 1280x720 offscreen, the program's file dropped
from the page cache before each start (`posix_fadvise`), builds running beside it. A major fault is a page the thread
waited for the drive for. 2026-12-27.

| | Races | Major faults in the race | The load itself |
| --- | --- | --- | --- |
| before | 4 | 11, 15, 3, 3 | |
| with `load_ahead` | 4 | 0, 0, 0, 0 | 135 MiB in 21 to 45 ms |

With everything in memory already the call takes 13 ms on the worker. A running race without it had 36 to 44 of the
program's 86 MiB in memory. The tick times do not differ: the drive was awake and answers in a fraction of a
millisecond, so these runs show that the reads are gone, not a hitch that went with them. The memory is the page
cache's, which the kernel takes back when something needs it.

## Open

- The kernel may still drop the pages in the race when memory runs short, and a page in the swap file is not covered. A
  lock (`mlock`) would hold the program's, within the limit a normal user has.
- NVIDIA's driver libraries are over the size limit or not, depending on the version; not looked at.
- The tests that list the program and load it pass on Linux, on a Galaxy S21 (kernel 5.4, the hint and the read) and,
  for Windows, under Wine. A race was measured on Linux only; the Apple half compiles and has not run.
- A race with a hitch before and none after has not been recorded: the hitch needs a page the kernel has dropped.
