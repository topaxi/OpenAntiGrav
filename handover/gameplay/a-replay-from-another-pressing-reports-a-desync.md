---
status: ready-to-wire
titles: [pure]
updated: 2026-12-28
summary: "A replay recorded on one pressing of a circuit and played on another should say so instead of reporting a desync"
---

# A replay from another pressing of a disc reports a desync

Pure's USA 1.04 and 2.00 discs differ in what the simulation reads of Modesto Heights, Blue Ridge,
Sinucit and Sebenco Climb
([online-lobby.md](../../docs/networking/online-lobby.md), "Two pressings of a disc race together").

## Open

- A replay recorded from inputs on one of those circuits re-runs on other data when played on the
  other disc. Read from the design, not run.
- A follower's recording carries states (ADR-0131) and plays on the machine that made it.
- Ghosts and records are not marked; lap times on Sebenco Climb are not comparable between the two.

## Next Steps

- Run a 1.04 Sebenco Climb replay on 2.00 and write down what the player sees.
- Proposed: put `RaceSim::circuit_hash` in the replay header and say the recording is of another
  copy of the circuit. The sentence is a new player-facing one.
