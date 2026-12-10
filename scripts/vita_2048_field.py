"""The whole field of a Wipeout 2048 (Vita, EU v1.04) race out of Vita3K's guest memory, and the HUD's own numbers.

Used by `scripts/vita-2048-pair.py --field`, which reads it inside one `SIGSTOP` beside the frame. Every offset is
documented on `docs/ghidra/functions/vita-2048-eu-v104/race-field.md`:

    0x8189d8d8 + i * 0x990  the racer table (`ai-controls.md`): `+0x0` the craft, `+0x96c` the place (1-based)
    0x8189d8c8              a pointer to the player's racer record
    craft+0x5f84            the body: rows at +0x08, +0x18, +0x28 (left, up, forward, w 0), position +0x38, velocity +0x90
    craft+0x58e8 -> +0x1b0  the craft's `PI_TeamModel` record and its `modellocation` string (`team-grid.md`)
    craft+0x5578            0 on the player, 1 on the AI craft (`vita3k-capture.md`, "The teleport that works")
    craft+0x6e50 / +0x6e54  the line crossings counted and the one that completes the next lap (`Pilot_UpdateLapProgress`)
    craft+0x6654 / +0x6658  the pilot's race clock and its value at the last line crossing, seconds
    craft+0x5634            the shield's health
    *0x8189bf3c + 0x10e3c   the race manager's race time, seconds

Raw reads are game memory: nothing here is written to a tracked file.
"""

import struct

GUEST = 0x400000000
RACERS = 0x8189D8D8
RACER_STRIDE = 0x990
RACER_PLACE = 0x96C
PLAYER_RACER = 0x8189D8C8
RACE_MANAGER_PP = 0x8189BF3C
RACE_TIME = 0x10E3C
CRAFT_BODY = 0x5F84
CRAFT_MODEL_RECORD = 0x58E8
MODEL_LOCATION = 0x1B0
CRAFT_AI_FLAG = 0x5578
CRAFT_CROSSINGS = 0x6E50
CRAFT_NEXT_LAP_AT = 0x6E54
CRAFT_CLOCK = 0x6654
CRAFT_CLOCK_AT_LINE = 0x6658
CRAFT_HEALTH = 0x5634
BODY_ROWS = 0x08
BODY_POS = 0x38
BODY_VEL = 0x90
#: What the frame's TOTAL prints behind the race clock read in the same stop (race-field.md, "The frame and its HUD lag the stop").
HUD_LAG_S = 0.105
#: How far behind the stop the frame on screen draws the craft: two 30 fps frames (race-field.md, "The frame and its HUD lag the stop").
PICTURE_LAG_S = 2 / 30
#: How far a drawn copy's lag may sit from `PICTURE_LAG_S` and still be taken for the frame's.
COPY_TOLERANCE_S = 0.02


class Mem:
    """Guest memory through `/proc/<pid>/mem` of a Vita3K this process launched (little-endian guest)."""

    def __init__(self, mem):
        self.mem = mem

    def rd(self, addr, n):
        self.mem.seek(GUEST + addr)
        return self.mem.read(n)

    def u32(self, addr):
        return struct.unpack("<I", self.rd(addr, 4))[0]

    def f32(self, addr):
        return struct.unpack("<f", self.rd(addr, 4))[0]

    def text(self, addr, n=128):
        return self.rd(addr, n).split(b"\0")[0].decode("latin1") if addr else ""


def team_id(location):
    """Ours' `race::Options::team` id for a `modellocation`: `Data\\art\\published\\Ships\\Feisar2048\\3\\Ship_LOD.vex`
    is `Feisar2048\\3` (`oag_2048::race::TEAM_VARIANTS`' join); an HD craft under `hdships` is its directory name.
    `None` for a path of neither shape."""
    parts = [p for p in location.replace("/", "\\").split("\\") if p]
    low = [p.lower() for p in parts]
    if "ships" in low:
        at = low.index("ships")
        if at + 2 < len(parts) and parts[at + 2].isdigit():
            return "%s\\%s" % (parts[at + 1], parts[at + 2])
    if "hdships" in low:
        at = low.index("hdships")
        if at + 1 < len(parts):
            return parts[at + 1]
    return None


def field_rows(m):
    """Every racer with a craft, in racer-table order: the player flag (the racer the player pointer names), the AI flag
    word, the place, the team, the body's rows (left, up, forward), position and velocity, and the lap and clock words."""
    player = m.u32(PLAYER_RACER)
    out = []
    for i in range(8):
        racer = RACERS + i * RACER_STRIDE
        craft = m.u32(racer)
        if not craft:
            continue
        body = m.u32(craft + CRAFT_BODY)
        raw = m.rd(body + BODY_ROWS, 0x40)
        rows = [list(struct.unpack_from("<3f", raw, 16 * k)) for k in range(3)]
        location = m.text(m.u32(m.u32(craft + CRAFT_MODEL_RECORD) + MODEL_LOCATION))
        out.append({
            "slot": i, "racer": racer, "craft": craft, "player": racer == player,
            "ai_flag": m.u32(craft + CRAFT_AI_FLAG), "place": m.u32(racer + RACER_PLACE),
            "location": location, "team": team_id(location),
            "rows": rows, "pos": list(struct.unpack_from("<3f", raw, 0x30)),
            "vel": list(struct.unpack("<3f", m.rd(body + BODY_VEL, 12))),
            "crossings": m.u32(craft + CRAFT_CROSSINGS), "next_lap_at": m.u32(craft + CRAFT_NEXT_LAP_AT),
            "clock": m.f32(craft + CRAFT_CLOCK), "clock_at_line": m.f32(craft + CRAFT_CLOCK_AT_LINE),
            "health": m.f32(craft + CRAFT_HEALTH),
        })
    return out


def race_time(m):
    """The race manager's race time in seconds, or `None` before the manager exists."""
    manager = m.u32(RACE_MANAGER_PP)
    return m.f32(manager + RACE_TIME) if manager else None


def hud_numbers(player):
    """What the player's HUD should print, off its row: place, lap (1-based: the first crossing at the start only arms
    the count, so `crossings - 1` laps are done), the lap clock and the race clock in seconds."""
    lap = max(1, player["crossings"])
    return {"place": player["place"], "lap": lap, "lap_s": player["clock"] - player["clock_at_line"],
            "race_s": player["clock"]}


def frame_pose(row):
    """`(position, rows, how)` of a craft as the frame on screen draws it: the drawn-hull copy nearest `PICTURE_LAG_S` behind its body
    (the renderer's copy of that frame; the most-copied of a tie), else the body moved back along its velocity by `PICTURE_LAG_S`. A craft
    at rest (the held player) is its body."""
    speed = sum(v * v for v in row["vel"]) ** 0.5
    if speed < 0.5:
        return list(row["pos"]), [list(r) for r in row["rows"]], "body (at rest)"
    near = [c for c in row.get("copies", ()) if abs(c["back_s"] - PICTURE_LAG_S) <= COPY_TOLERANCE_S]
    if near:
        best = min(near, key=lambda c: (abs(c["back_s"] - PICTURE_LAG_S), -c["count"]))
        return list(best["pos"]), [list(r) for r in best["rows"]], "drawn copy %.3f s back" % best["back_s"]
    pos = [p - v * PICTURE_LAG_S for p, v in zip(row["pos"], row["vel"])]
    return pos, [list(r) for r in row["rows"]], "body moved back %.3f s along its velocity" % PICTURE_LAG_S


class FakeMem(Mem):
    """A sparse guest image for `selftest`: `poke` writes little-endian words, every other byte reads zero."""

    def __init__(self):
        super().__init__(None)
        self.bytes = {}

    def poke(self, addr, fmt, *values):
        for k, b in enumerate(struct.pack("<" + fmt, *values)):
            self.bytes[addr + k] = b

    def rd(self, addr, n):
        return bytes(self.bytes.get(addr + k, 0) for k in range(n))


def selftest():
    assert team_id("Data\\art\\published\\Ships\\Feisar2048\\3\\Ship_LOD.vex") == "Feisar2048\\3"
    assert team_id("Data\\art\\published\\Ships\\AG_Systems2048\\1") == "AG_Systems2048\\1"
    assert team_id("Data\\art\\published\\hdships\\Piranha") == "Piranha"
    assert team_id("Data\\art\\published\\Ships\\Feisar2048") is None
    assert team_id("") is None

    m = FakeMem()
    m.poke(PLAYER_RACER, "I", RACERS + RACER_STRIDE)
    m.poke(RACE_MANAGER_PP, "I", 0x90000000)
    m.poke(0x90000000 + RACE_TIME, "f", 4.5)
    for slot, craft, location, place in ((0, 0x91000000, "Data\\art\\published\\Ships\\AG_Systems2048\\2", 1),
                                         (1, 0x92000000, "Data\\art\\published\\Ships\\Feisar2048\\3", 2)):
        racer = RACERS + slot * RACER_STRIDE
        body, record, text = craft + 0x10000, craft + 0x20000, craft + 0x30000
        m.poke(racer, "I", craft)
        m.poke(racer + RACER_PLACE, "I", place)
        m.poke(craft + CRAFT_BODY, "I", body)
        m.poke(body + BODY_ROWS, "16f", 0, 0, -1, 0, 0, 1, 0, 0, 1, 0, 0, 0, 10 + slot, 20, 30, 1)
        m.poke(body + BODY_VEL, "3f", 0, 0, -30 * (1 - slot))
        m.poke(craft + CRAFT_MODEL_RECORD, "I", record)
        m.poke(record + MODEL_LOCATION, "I", text)
        for k, ch in enumerate(location.encode()):
            m.bytes[text + k] = ch
        m.poke(craft + CRAFT_AI_FLAG, "I", 1 - slot)
        m.poke(craft + CRAFT_CROSSINGS, "I", 2)
        m.poke(craft + CRAFT_CLOCK, "f", 4.5)
        m.poke(craft + CRAFT_CLOCK_AT_LINE, "f", 3.0)
    rows = field_rows(m)
    assert [r["slot"] for r in rows] == [0, 1], rows
    assert [r["player"] for r in rows] == [False, True]
    assert [r["team"] for r in rows] == ["AG_Systems2048\\2", "Feisar2048\\3"]
    # the body's row 0 is ours' left as it stands, rows 1 and 2 up and forward
    assert rows[1]["rows"] == [[0, 0, -1], [0, 1, 0], [1, 0, 0]], rows[1]["rows"]
    assert rows[1]["pos"] == [11, 20, 30] and rows[0]["vel"] == [0, 0, -30]
    assert race_time(m) == 4.5
    assert hud_numbers(rows[1]) == {"place": 2, "lap": 2, "lap_s": 1.5, "race_s": 4.5}

    held = frame_pose(rows[1])
    assert held[0] == [11, 20, 30] and held[2].startswith("body (at rest)")
    moving = dict(rows[0], copies=[
        {"pos": [10, 20, 28], "rows": [[1, 0, 0]] * 3, "count": 9, "back_s": 0.033},
        {"pos": [10, 21, 28], "rows": [[0, 1, 0]] * 3, "count": 1, "back_s": 0.066},
        {"pos": [10, 22, 28], "rows": [[0, 0, 1]] * 3, "count": 3, "back_s": 0.068}])
    pos, basis, how = frame_pose(moving)
    assert pos == [10, 21, 28] and basis[0] == [0, 1, 0], (pos, how)
    pos, _, how = frame_pose(dict(rows[0], copies=[]))
    assert abs(pos[2] - (30 + 30 * PICTURE_LAG_S)) < 1e-9 and "moved back" in how, (pos, how)
    print("ok")


if __name__ == "__main__":
    import sys
    if sys.argv[1:] == ["selftest"]:
        selftest()
    else:
        sys.exit("usage: vita_2048_field.py selftest")
