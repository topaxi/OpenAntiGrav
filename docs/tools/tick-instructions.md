# Instructions a race tick costs

What a simulation change costs, on a machine that is busy with other work: the CPU
instructions one race tick takes, one build against another.

```sh
CARGO_INCREMENTAL=0 cargo build --release -p oag-game --target-dir target/clean   # in both trees
scripts/tick-instructions.py /path/to/base/oag-game /path/to/new/oag-game pulse hd
```

```
pulse: million instructions a tick: base 1.234 1.235, new 1.238 1.239; change +0.32 %
```

(The figures above show the form of a line, not a result.)

## How it counts

Each title flies its race of the [render benchmark](render-bench.md) headless under
`perf stat -e instructions:u`, 900 ticks and 2,400 ticks long. The difference over the 1,500
ticks between is a tick's cost, so loading the race drops out. Every count is taken twice and
the change is that of the lower ones. Four races run at the same time (`--jobs`); a title takes
about a minute. A tick includes the CPU half of drawing it, since the
benchmark draws every frame.

## What it is good for

- **A simulation change**: repeats of one build differ by about 0.1 %, so a change of 0.3 %
  shows, on a machine at load 40 too. A frame time needs an idle machine to
  show 1 %. It takes no gate lock.
- **Not the GPU, and not waiting**: a shader, an upload or a lock another thread holds does not
  show. Those are the [render benchmark](render-bench.md)'s.
- **Not a frame time**: an instruction that misses the cache costs more than one that does not.
  A change that moves data about is timed too.

Both builds have to be clean and not incremental. An incremental build splits the crates
differently from one build to the next, and the two then differ by more than the change does.

`perf` has to be installed and allowed to count a user's own programs
(`kernel.perf_event_paranoid` at 2 or lower).
