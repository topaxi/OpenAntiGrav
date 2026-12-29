"""What the race sends on a track's channels by itself (docs/formats/track-file.md, "By lap and by
the clock"): `[[channels.send]]` and the checks a track author can act on. No `bpy`."""

import math

from .model import Send

ON = (
    ("leader_lap", "the leader's lap", "When the first craft has completed that many laps"),
    ("craft_lap", "each craft's lap", "Every time a craft has completed that many laps"),
    ("go", "seconds after GO", "That many seconds after the lights go out"),
)
# As `oag_trackfile::sends`.
MAX_SENDS = 16
MAX_VALUES = 16
MOST_LAPS = 999
MOST_SECONDS = 3600


class SendError(Exception):
    """A row no race could follow."""


def check(sends, channels):
    if len(sends) > MAX_SENDS:
        raise SendError(f"{len(sends)} channels.send rows, and {MAX_SENDS} is the most")
    for n, s in enumerate(sends, 1):
        what = f"channels.send row {n} ({s.channel})"
        if s.channel not in channels:
            raise SendError(f"{what}: the channel is not in the track's channels (publishes)")
        if s.on not in [name for name, _, _ in ON]:
            raise SendError(f"{what}: on is {s.on!r}")
        laps = s.on != "go"
        for key, value, least in (("after", s.after, 1 if laps else 0), ("every", s.every, 1)):
            if value is None:
                continue
            most, unit = (MOST_LAPS, "laps, a whole number") if laps else (MOST_SECONDS, "seconds")
            if not least <= value <= most or (laps and value != int(value)):
                raise SendError(f"{what}: {key} is {value:g}: write {least} to {most} {unit}")
        if len(s.values) > MAX_VALUES:
            raise SendError(f"{what}: {len(s.values)} values, and {MAX_VALUES} is the most")
        if not all(math.isfinite(v) for v in s.values):
            raise SendError(f"{what}: a value is not a finite number")


def manifest_lines(sends, quote):
    lines = []
    for s in sends:
        lines += ["", "[[channels.send]]", f"channel = {quote(s.channel)}", f"on = {quote(s.on)}"]
        lines.append(f"after = {float(s.after)!r}")
        if s.every is not None:
            lines.append(f"every = {float(s.every)!r}")
        if s.values:
            lines.append("values = [" + ", ".join(repr(float(v)) for v in s.values) + "]")
    return lines


def from_manifest(table):
    return [
        Send(
            row["channel"],
            row["on"],
            float(row["after"]),
            None if row.get("every") is None else float(row["every"]),
            [float(v) for v in row.get("values", [])],
        )
        for row in (table or {}).get("send", [])
    ]
