# Tools for the PSP port

`model/` runs the port's `EBOOT.PBP` on the desktop and says how long a PSP's processor may take
for it. It follows every instruction through the two 16 KB caches and charges what
`model/costs.txt` says. It knows the system calls the race makes, no others, and does not draw. It runs the program's
threads by their priority; the firmware's mixer is a fixed time a grain and empties both caches.
Code of this project, written from what the instructions and the graphics chip's commands do.

It holds no game content and needs yours: a folder as the PSP gets it (`../README.md`), with
`handling.xml` and the files made from your own disc. So nothing here runs in CI but the tests:

```sh
cd model && cargo test --target-dir ../../target/tools
```

## Making `race/places.txt` again

After a change that adds, renames or much enlarges functions a picture runs. The build fails when it
is due.

```sh
./build-race.sh --features test-words         # in ports/psp
tools/places.sh target/mipsel-sony-psp/release/psp-race.EBOOT.PBP <folder>
./build-race.sh --features test-words         # places them
```

`<folder>` holds a Pulse image in `ISO` and a `settings.toml`, no more. The script runs seven races
in the model, ten minutes and seven processors: 07, 03 and 16 in the middle of the field (`pack=5`),
the same three in the lead, and one with three Cannons. A hundred race steps spread over them, each
with the pictures drawn in it, are taken down, the middle of the field twice as often. Then a set of
the instruction cache is searched for each function that ran, for all of these together: the most
used first, then one at a time for as long as that helps. A race step and the picture it stands
beside push each other's code out, so neither is placed alone.

### When the places are stale

`race/places.txt` also keeps, for each function, its share of the lines that ran in the search and
its length then. The build adds up the shares of those that are gone, renamed or longer now, prints
the sum, and fails from 2 % on with the most run of them and the commands above. The program is
built all the same, so the search can take it. A new function is not counted, only what it took
over from.

Counted one against the next, two of 17 commits would have failed: the cage's, which wrote hot code
anew (4.9 %), and a merge of `main` (3.4 %). The others came to 1.5 % or less, a player's build
against the test build's list to 0.3 %.

Too little to fail does not mean free: the sum grows until the next search, so search again before
a build is timed against another. `python3 -I test_order.py` tests the counting.

Compare whole races, not the taken steps: `race/places.txt` is one list for every race.

What the search of all seven gave in the model at 333 MHz: pictures a second over the race, then
work a picture in ms without the first five seconds.

| | before | after | after, with a statement more in the race display |
|---|---|---|---|
| 07, 03, 16, `pack=5` | 49.4, 54.1, 52.3; 21.1, 18.1, 19.4 | 55.2, 57.8, 57.1; 17.6, 15.5, 15.9 | 54.7, 57.5, 56.7; 17.9, 15.8, 16.2 |
| 07, 03, 16, in the lead | 57.7, 56.8, 57.8; 15.6, 15.5, 15.1 | 59.3, 58.5, 59.2; 14.5, 14.2, 13.9 | 59.1, 58.2, 59.1; 14.7, 14.4, 14.1 |
| 05, `pack=5`, not searched on | 50.9; 21.3 | 55.9; 17.3 | |

## Comparing two builds

```sh
target/tools/release/psp-model <EBOOT.PBP> <folder> <out> from=61 leave=2400
```

With a test build (`../README.md`, "Test words"), `<folder>/quick.txt` makes the race drive itself: `1 iso` is a race step a picture, race 2 only.

With `front race=07_Track` in `quick.txt` and a Pulse image in `<folder>/ISO` it runs that race
from the image, with sound, as a PSP does unattended; `leave=2030` ends it after a lap, in about a
minute, and the result file's hash at tick 1800 must be the console's.

- `<out>.steps`: the race steps the program times itself, split as its table splits them, and the
  functions and callers in `rest`. The table's `rest` has the particles in it, this one lists them apart.
  `stubs` there is mostly the firmware's mixer, which interrupts a step and is absent without sound.
- `<out>.functions` and `<out>.calls`: where the time goes, by function and by caller; the second
  also counts system calls and, by size and place, the copies of `memcpy`.
- `<out>.misses`: the cache misses by instruction, for `addr2line` on a build with
  `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`, and what kind of data was missed.
- `<out>.result-iso.txt`: what the race itself measured, by the model's clock.
- `<out>.lists`: a line for each picture, with sums over the display list, the triangles and the
  graphics chip's state. Equal lines are equal pictures; addresses do not count.

At the console's own clock the two builds draw different ticks, and the lists cannot be compared.
`clock=3330` is a processor so fast that every tick gets its picture: then line for line the lists
are the same pictures, and the functions' sums are what one step and one picture cost.

A function added or removed moves all others in the cache, which alone changes a picture's time by
tenths of a millisecond. Compare a small change with `placement=1`, `2` and `3` as well, which move
them at random.

## What is a guess

- The cycles for a cache miss, 125 for instructions and 50 for data, are fitted to one race on a
  PSP-3000 (07, eight craft, 333 MHz, lap 1). With them the five parts of a race step come within
  6 % of the console's times and the picture's parts within 15 %, but for the race display, which
  the model has 32 % too high. One cost for both leaves physics and AI 20 % too low.
- The other costs were set by hand so that the times come near those of one test on a console.
- The graphics chip's own time is not modelled, nor how it and the processor slow each other's
  memory down; the costs of a miss stand in for that.

So a time is an estimate and good for ranking two builds. Only a console says what a build runs at.
Try another guess by its name in `costs.txt`: `instruction_miss=105 data_miss=105`, and `clock=222`
for Battery.
