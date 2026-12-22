---
status: re-first
titles: [2048, omega]
updated: 2026-12-22
summary: "Two 2048 prototypes author auto_airbrakes, unread; our AI cannot get Piranha's round, AG Systems' sometimes sticks"
size: M (40)
difficulty: medium (40)
categories: [gameplay]
---

# 2048's auto airbrakes and auto thrust

## Open

- `<Airbrakes auto_airbrakes="10"/>` (AG Systems and Piranha prototypes) and `<Misc auto_thrust="true"/>`
  (Piranha) are not read. What they do in the original is unread
  ([prototype-abilities.md](../../docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md),
  "`auto_airbrakes` and `auto_thrust`").
- **A person who picks either prototype flies it without the ability too**, so this is a player's
  thread first and an AI one second.
- Piranha's is unfinished in 51 of 52 AI runs (Turning 0.10 against 0.76) and is not drawn as an
  opponent (`prototypes_not_drawn` in `crates/2048/src/race.rs`). AG Systems' is drawn: it finishes 48 of 52 and sticks in four. `auto_airbrakes` as AG's cause is untested.
- The Feisar and Auricom prototypes finish but usually place last (average 6.4 and 6.7 of 7 at VENOM,
  2026-12-22); not tuned.
- On `sol` the Feisar, Qirex and Auricom craft `1` do not finish either (about 160 respawns): the
  driver's problem there, not the prototypes'.

- Omega ships the same prototypes; its `ERA_2048_ROSTER` declares no `prototype_craft`, so no Racebox
  race there draws one.

## Next Steps

1. Read what `auto_airbrakes` and `auto_thrust` do in the 2048 executable, and check Omega's.
2. Implement it for a person's craft and the AI alike, then rerun `ai_2048_prototype_board`
   and take Piranha out of `prototypes_not_drawn` if it finishes.
