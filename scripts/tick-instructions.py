#!/usr/bin/env python3
"""CPU instructions a race tick costs, one build against another.

    scripts/tick-instructions.py BASE NEW TITLE [TITLE...]
    scripts/tick-instructions.py selftest

BASE and NEW are `oag-game` release binaries, each built clean with
CARGO_INCREMENTAL=0. Every title of `bench-render.py` flies its own benchmark race twice per
build, once short and once long; the difference over the ticks between is a tick's cost, so
loading drops out. An instruction count does not move with the machine's load, so this needs no
idle machine and no gate lock (docs/tools/tick-instructions.md).
"""

import argparse
import concurrent.futures
import importlib.util
import pathlib
import shlex
import shutil
import sys
import tempfile

import oag_tmp

SHORT = 900
LONG = 2400
RUNS = 2


def bench():
    path = pathlib.Path(__file__).with_name("bench-render.py")
    spec = importlib.util.spec_from_file_location("bench_render", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def wrapper(path, binary, result):
    """A program at `path` that runs `binary` under `perf stat` and leaves the count in `result`."""
    path.write_text(
        "#!/bin/sh\n"
        f"exec perf stat -x, -e instructions:u -o {shlex.quote(str(result))} -- "
        f'{shlex.quote(str(binary))} "$@"\n'
    )
    path.chmod(0o755)
    return path


def counted(text):
    """The instruction count in `perf stat -x,` output; None when it holds none."""
    for line in text.splitlines():
        fields = line.split(",")
        if len(fields) > 2 and "instructions" in fields[2] and fields[0].isdigit():
            return int(fields[0])
    return None


def a_tick(short, long):
    """Instructions a tick from the counts of a short and a long race."""
    return (long - short) / (LONG - SHORT)


def change(base, new):
    """How much more the cheapest run of `new` costs than `base`'s, in percent.

    The lower of the repeats: other work on the machine only ever adds to a count.
    """
    return (min(new) / min(base) - 1) * 100


def count(module, out, name, program, title, ticks):
    result = out / f"{name}.txt"
    _, bad = module.run_one(program, title, out, "release", repeat_name=name, ticks=ticks)
    if bad:
        raise RuntimeError(f"{name}: {bad}")
    found = counted(result.read_text())
    if found is None:
        raise RuntimeError(f"{name}: perf counted no instructions, see {result}")
    return found


def measure(module, out, builds, titles, jobs):
    """`{(title, build, run, ticks): instructions}`.

    Every wrapper is written before the first run starts: a worker that forks while another
    holds a wrapper open for writing hands the file to its child, and starting it then fails
    with "Text file busy".
    """
    runs = {}
    for title in titles:
        for build, binary in builds.items():
            for run in range(RUNS):
                for ticks in (SHORT, LONG):
                    name = f"{title}-{build}-{ticks}-{run}"
                    program = wrapper(out / f"{name}.sh", binary, out / f"{name}.txt")
                    runs[title, build, run, ticks] = (name, program, title, ticks)
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        futures = {key: pool.submit(count, module, out, *job) for key, job in runs.items()}
        try:
            return {key: future.result() for key, future in futures.items()}
        except RuntimeError:
            pool.shutdown(cancel_futures=True)
            raise


def selftest():
    """`measure` over a stand-in for the benchmark: every wrapper is there before the first run."""
    seen = []

    class Bench:
        def run_one(self, program, title, out, profile, repeat_name, ticks):
            seen.append(len(list(out.glob("*.sh"))))
            (out / f"{repeat_name}.txt").write_text(f"{ticks},,instructions:u\n")
            return None, None

    with tempfile.TemporaryDirectory(dir=oag_tmp.temp_root()) as tmp:
        builds = {"base": pathlib.Path("base"), "new": pathlib.Path("new")}
        counts = measure(Bench(), pathlib.Path(tmp), builds, ["a", "b"], 1)
    assert seen == [len(counts)] * len(counts), f"wrappers present at each run: {seen}"
    assert counts["b", "new", 1, LONG] == LONG
    print("tick-instructions selftest: ok")


def main():
    if sys.argv[1:] == ["selftest"]:
        selftest()
        return
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("base", type=pathlib.Path)
    parser.add_argument("new", type=pathlib.Path)
    parser.add_argument("titles", nargs="+", metavar="title")
    parser.add_argument("--jobs", type=int, default=4, help="races at the same time (4)")
    args = parser.parse_args()
    if shutil.which("perf") is None:
        sys.exit("perf is not installed")
    for binary in (args.base, args.new):
        if not binary.is_file():
            sys.exit(f"{binary}: no such program")
    module = bench()
    out = pathlib.Path(tempfile.mkdtemp(prefix="tick-instructions-", dir=oag_tmp.temp_root()))
    builds = {"base": args.base.resolve(), "new": args.new.resolve()}
    try:
        counts = measure(module, out, builds, args.titles, args.jobs)
    except RuntimeError as bad:
        sys.exit(str(bad))
    for title in args.titles:
        costs = {
            build: [
                a_tick(*(counts[title, build, run, ticks] for ticks in (SHORT, LONG)))
                for run in range(RUNS)
            ]
            for build in builds
        }
        shown = ", ".join(
            f"{name} {' '.join(f'{cost / 1e6:.3f}' for cost in runs)}"
            for name, runs in costs.items()
        )
        print(
            f"{title}: million instructions a tick: {shown}; "
            f"change {change(costs['base'], costs['new']):+.2f} %",
            flush=True,
        )


if __name__ == "__main__":
    main()
