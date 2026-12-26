# What holds an Omega craft on the grid (2026-12-26)

Read in the 1.07 patch executable (image base `0x01000000`) and confirmed on the native port of it. Addresses are
1.07's unless a row says "base".

## Names

| 1.07 | Base | Name | Confidence | Evidence |
| --- | --- | --- | ---: | --- |
| `0x01328780` | `0x012f6140` | `Ship_HoldGrid` | 95 | arm 0 of the ship update's state switch (table `0x0186f190` on `ship+0x6a10`, call at `0x01305d4f`); every instruction read; the live pose follows it on two circuits. The base twin is the one match of its opening bytes, at shifted offsets |

A second caller (`0x017b2723`) is a ship update that also counts sixtieths of a second; what it serves is not read.

## The law

The grid state (`ship+0x6a10 == 0`) runs the whole craft update and the integrator. After them, once a frame, with
`S` = `ship+0x6e60` (the spawn position) and `SF` = `ship+0x6e50` (the spawn forward):

    d   = S - pos
    pos = pos + d - up (d . up)               the craft moves along its own up axis alone
    F   = normalize(SF - up (SF . up))        the heading is the spawn's
    up  = normalize(up - F (up . F)),  left = the cross product

`up`, and with it pitch and roll, is what the physics made it, and so is the height. **Nothing is done to the velocity
or the angular momentum**, so a craft reads a small speed while it stands still.

With `ship+0x6981` set the whole spawn pose is copied back instead. The ship's constructor sets it (`0x013326e9`) and
`0x015ce522` clears it; it read clear through both countdowns below.

## Live

Player's craft, eighth on the grid, Feisar Venom, Single Race, nothing held; one boot a circuit, read every 4 ms:

| | Tech De Ra | Talon's Junction |
| --- | ---: | ---: |
| countdown followed | 5.3 s | 5.4 s |
| off the slot, across the up axis | under 0.0002 | under 0.0002 |
| heading off the spawn's | under 0.005 degrees | under 0.005 degrees |
| bob along the up axis | 0.03 | 0.06 |

All eight craft hold on both. The `0.004` degrees and `0.0001` units are records caught between the integrator and
the hold: the turn of one frame at the angular rate below.

**The opponents do not steer while they wait.** Their angular rate about their own up axis reads `0.0002` to `0.0026`
rad/s on Talon's Junction, the drift a hands-off craft has, and is the same at 1, 3 and 5 s. A held craft that did steer
would store the rate and leave the grid turning. What a person's stick does there is not measured.

**After the green light nothing holds an idle craft.** On Talon's Junction (a 0.5 degree bank) the player's, left
alone for 11.5 s, turned from `0.00` to `-1.76` degrees at a steady `0.0027` rad/s, the rate it already carried
while held, and slid `0.10` units at about `0.01` units/s. On Modesto Heights' slope it slides `0.10` units/s
([the measurement](../../../physics/omega-handling-ground-truth.md)). So the creep is the original's own from GO on,
and only the wait is held.

## In this engine

`oag_physics::grid_hold::GridSlot`, switched by `UpdateLaws::grid_holds` and applied after the craft pairs are resolved.
The slot is the pose a craft has when the first tick begins. `omega_grid_ground_truth` flies the countdown on both
circuits and fails on the third tick without it. A computer-flown craft gets no steering in the grid state on a title that
holds (`RaceSim::steady_on_the_grid`): this engine's driver would steer against a heading it cannot change, at up to
1.4 rad/s by the green light.

**The other titles**: Wipeout HD's and 2048's ship updates are not read for the same arm, so both keep Pulse's, which
holds nobody and does not turn a waiting craft (its bank-to-yaw is off in the grid state,
[grid-state.md](../../../physics/grid-state.md)). Open.
