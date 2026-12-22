---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-22
summary: "Piranha's 2048 prototype does not finish under our AI: the driver never turns on the airbrakes, and that craft barely turns without"
size: M (50)
difficulty: medium (45)
categories: [gameplay]
---

# Our AI on Piranha's 2048 prototype

## Open

- Piranha's prototype is unfinished in 51 of 52 AI runs and is not drawn as an opponent
  (`prototypes_not_drawn` in `crates/2048/src/race.rs`). Its `Turning` is `0.10`: 45 ticks of full stick turn
  it 2.3 degrees, with a full airbrake 17.9
  ([prototype-abilities.md](../../docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md),
  "What it is worth on Piranha's prototype"). `auto_airbrakes` and `auto_thrust` are wired and are a
  person's only, so they do not help an AI.
- AG Systems' prototype sticks in four of 52 runs (`square`, `tower`, `cathedral`, `altima`), cause unknown.
- The Feisar and Auricom prototypes finish but usually place last (6.4 and 6.7 of 7 at VENOM); not tuned.
- On `sol` the Feisar, Qirex and Auricom craft `1` do not finish either (about 160 respawns): the driver's
  problem there, not the prototypes'.
- **Unread:** the update rate of 2048's race, which sets how far its airbrake hunts around `10`, and
  whether `auto_thrust` really stalls every start there (65, inferred; it does here). The page's "Unread"
  has the live recipe for the first; for the second, read `craft+0x58e0` (the launch grade, `1` is a stall)
  a second after the start with Piranha's prototype.

## Next Steps

1. In `oag-ai`, turn on the airbrakes for a craft whose `Turning` cannot make the corner on the stick, and
   plan its corner speed with them. Every other craft's AI hashes stay unchanged.
2. Accept it when Piranha's finishes in `ai_2048_prototype_board`, then empty `prototypes_not_drawn` and
   correct its comment and `docs/gameplay/ai.md`, "A craft with a pad meter".
