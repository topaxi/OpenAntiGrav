---
status: parked
titles: [pulse]
updated: 2026-10-07
summary: "Pulse S-curve deferred; HD stick byte window and Omega dead-zone bytes unmeasured"
---

# The stick is not shaped like the original's

Ours is `0.1` deadzone, rescaled, linear (`oag_input::pad`), which is the Omega, HD and 2048
law ([player-input.md](../../docs/ghidra/functions/ps4-omega-eu/player-input.md)). Pulse's is
`0.2` deadzone, gain `125`, then an S-curve on steering only
([input-bindings.md](../../docs/ghidra/functions/psp-pulse-usa/input-bindings.md#novice-r-picks-its-airbrake-off-the-steering)):
half deflection steers `18.75` there and about `41` here.

## Open

- **Deferred (2026-10-12): keep the linear shape.** Pulse's curve could be an `original` value on
  Pulse only; not queued.
- HD live check not done: whether HD zeroes a byte window before `PlayerInput` as Omega's `Pad`
  layer does (`/128` or `/127.5`); the RPCS3 sweep is written in
  [the HD page](../../docs/ghidra/functions/ps3-hdfury-eu/player-input.md).
- Omega's `Pad_Open` dead-zone bytes (`+0x10fc`) read as the controller's reported dead zones
  (60); the DS4 runtime value is unmeasured.
- Pulse's pitch shaping (deadzone and gain, no curve) is read, not measured.

## Next Steps

1. The RPCS3 HD stick sweep, to lift the Omega/HD reading past 84.
2. If Pulse's curve is ever adopted, it belongs in the device layer (`oag_input::pad`), not in
   `oag_gameplay::ship_controls`, so keyboard and touch choose for themselves.
