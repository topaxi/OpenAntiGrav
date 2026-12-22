---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-22
summary: "Our own AI could race 2048's prototypes, and plan the Feisar prototype's laps around its counted speed pads"
size: M (55)
difficulty: medium (60)
categories: [gameplay]
---

# Our AI flies 2048's prototype ships

An improvement over the original, asked for on 2026-12-22.

## What the original does

- **No campaign event fields a prototype opponent.** Every event that races opponents authors them out of
  `combat`, `agility` and `speed`; `prototype` appears in no grid of the disc's `SP.xml`
  ([2048-grid-field.md](../../docs/gameplay/2048-grid-field.md), "The disc's own data").
- The original has no free single race on 2048, so there is no other grid with 2048-era opponents to copy.
- Not checked: whether its multiplayer lets people bring prototypes against each other. That is people, not AI.

## Decided (2026-12-22)

- Prototypes appear among the opponents **only where our own AI drives**, never with the original AI, and only
  in Racebox: a race whose event authors its grid keeps it.
- **At most one prototype per race.**
- **Racebox gets a toggle**, `AI PROTOTYPES`, on by default, beside `AI DIFFICULTY`. The row shows only where it has an effect (2048's
  craft in the field, our AI chosen).

## Open

- **The field never draws one.** `oag_2048::race::GRID_SPLIT` lists craft `1` to `3` for that reason. A race
  the campaign authors must keep its authored grid.
- **The AI plans on the wrong thrust.** The planner reads the file's engine amount, while the Feisar
  prototype's moves by `(count - 5) * 0.05` around `0.382`
  ([prototype-abilities.md](../../docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md), "The
  engine amount"). At no pads it brakes for speed it does not have; at ten it arrives faster than planned.
- **No driver values pads more for this craft.** Steering for a pad exists (`oag_ai`'s `driver/pads.rs`, ours),
  but a speed pad is worth its boost alone. For this craft it is also worth engine for the rest of the lap: the
  count starts at zero every lap and damage takes one back, so pads early in the lap are worth the most.
- **The other prototypes' abilities** (absorb, regeneration, weapon sets, the gift Cannon) need a look at how
  the AI's weapon choices treat them.

## Next Steps

1. Plan with the craft's current engine amount (`Ship::driven_handling`), and re-plan when the count changes.
   Measure lap times of an AI Feisar prototype on every 2048 circuit before and after.
2. Weigh a speed pad by the engine it adds over the rest of the lap, for a craft with a meter only.
3. Let the drawn field include prototypes in Racebox, under the decision below.
4. Keep the original AI and every authored grid as they are, and check Omega's same craft.
