#!/usr/bin/env python3
"""Per-step pipeline census of one `oag-game` run under the `VK_LAYER_OAG_census` layer.

    census.py steps RUN.stderr [RUN2.stderr ...]
    census.py asks  RUN.stderr [RUN2.stderr ...]        needs census-asks.patch

`steps` reads the layer's `VKC` lines and the load trace's `load stage: NAME on race-build: MS ms`
lines (run with `RUST_LOG=warn,oag=debug`): the events a thread logs between two stage lines belong
to the stage the second line closes. Per race-build stage it prints the stage's wall milliseconds,
the Vulkan pipelines created, the distinct SPIR-V modules (a hash of the words handed to
`vkCreateShaderModule`), and the driver's own time in `vkCreateGraphicsPipelines` as wall and as
that thread's CPU time (the CPU time is the figure to compare across machine loads).

`asks` reads the `CENSUS ask` lines the patch prints for every mesh pipeline request of a race
build and tells which override constants take which values and how many pipelines would exist
if a set of them were uniforms.
"""
import collections
import re
import statistics
import sys

MODEL_CONSTANTS = {
    "slots_present", "emissive_rows", "alpha_test_ref", "program_codes", "rate_codes", "second_read",
    "tangents_present", "nova_vertices", "programs_present", "weapon_glow_rows", "colour_is_light",
    "flame_shading", "flame_rim_power", "flame_rim_scale", "flame_rim_min", "flame_alpha_scale",
    "flame_colour_scale", "flame_speed",
}
DROP_SETS = collections.OrderedDict([
    ("as built", set()),
    ("slots_present uniform", {"slots_present"}),
    ("slots_present, emissive_rows, alpha_test_ref uniform", {"slots_present", "emissive_rows", "alpha_test_ref"}),
    ("every model-derived constant uniform", MODEL_CONSTANTS),
])


def steps(path):
    out = collections.OrderedDict()
    pending = []
    other = collections.defaultdict(lambda: dict(pipes=0, cpu=0, wall=0, mods=set()))
    for line in open(path, errors="replace"):
        if line.startswith("VKC "):
            fields = line.split()
            thread, kind = fields[2], fields[3]
            if kind != "pipe":
                continue
            kv = dict(x.split("=", 1) for x in fields[4:])
            event = (int(kv["cpu"]), int(kv["us"]), kv["mods"].split(","))
            if thread == "race-build":
                pending.append(event)
            else:
                bucket = other[thread]
                bucket["pipes"] += 1
                bucket["cpu"] += event[0]
                bucket["wall"] += event[1]
                bucket["mods"].update(event[2])
            continue
        match = re.match(r"\[DEBUG\] load stage: (.*) on race-build: ([0-9.]+) ms", line)
        if match:
            name = match.group(1)
            slot = out.setdefault(name, dict(stage_ms=0.0, pipes=0, cpu=0, wall=0, mods=set()))
            slot["stage_ms"] += float(match.group(2))
            for cpu, wall, mods in pending:
                slot["pipes"] += 1
                slot["cpu"] += cpu
                slot["wall"] += wall
                slot["mods"].update(mods)
            pending = []
    return out, other


def print_steps(path):
    stages, other = steps(path)
    print(f"{path}")
    print(f"{'stage':48s} {'stage ms':>9s} {'pipelines':>9s} {'SPIR-V':>6s} {'driver cpu ms':>13s} {'driver wall ms':>14s}")
    total = collections.Counter()
    seen = set()
    for name, s in stages.items():
        if not s["pipes"]:
            continue
        print(f"{name:48s} {s['stage_ms']:9.1f} {s['pipes']:9d} {len(s['mods']):6d} {s['cpu'] / 1000:13.1f} {s['wall'] / 1000:14.1f}")
        total["pipes"] += s["pipes"]
        total["cpu"] += s["cpu"]
        total["wall"] += s["wall"]
        total["stage"] += s["stage_ms"]
        seen |= s["mods"]
    print(f"{'race-build total (stages with pipelines)':48s} {total['stage']:9.1f} {total['pipes']:9d} {len(seen):6d} {total['cpu'] / 1000:13.1f} {total['wall'] / 1000:14.1f}")
    every = sum(s["stage_ms"] for name, s in stages.items() if name.startswith("scene"))
    print(f"{'race-build, every scene stage':48s} {every:9.1f}")
    for thread, s in other.items():
        print(f"  other thread {thread}: {s['pipes']} pipelines, {len(s['mods'])} SPIR-V, driver cpu {s['cpu'] / 1000:.1f} ms")


def asks(path):
    """The mesh pipeline requests of each race build in the file: a list, one entry per race."""
    races = []
    window = False
    for line in open(path, errors="replace"):
        if line.startswith("CENSUS phase records and targets"):
            window = True
            races.append([])
        elif line.startswith("CENSUS phase race-build landed"):
            window = False
        if window and line.startswith("CENSUS ask "):
            base = re.search(r"base=(\w+)", line).group(1)
            consts = re.search(r"c=\[(.*)\]\s*$", line).group(1)
            kv = tuple(tuple(x.split("=", 1)) for x in consts.split(",") if "=" in x)
            races[-1].append((base, kv))
    return races


def print_asks(path):
    races = asks(path)
    values = collections.defaultdict(collections.Counter)
    for pipelines in races:
        for _, kv in pipelines:
            for name, value in kv:
                values[name][value] += 1
    print(f"{path}: {len(races)} race build(s), {[len(r) for r in races]} mesh pipeline requests")
    for name in sorted(values):
        print(f"  {name:20s} {{{', '.join(sorted(values[name]))}}}")
    for label, drop in DROP_SETS.items():
        earlier = set()
        line = []
        for pipelines in races:
            keys = {(b, tuple(sorted((k, v) for k, v in kv if k not in drop))) for b, kv in pipelines}
            line.append(f"{len(keys)} ({len(keys - earlier)} not in an earlier race)")
            earlier |= keys
        print(f"  pipelines with {label}: " + ", ".join(line))


if __name__ == "__main__":
    mode, files = sys.argv[1], sys.argv[2:]
    for f in files:
        {"steps": print_steps, "asks": print_asks}[mode](f)
