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

With `ship+0x6981` set the whole spawn pose is copied back instead (next section). Where that pose comes from is
[grid-layout.md](grid-layout.md).

## The whole pose

**On the 2048-era circuits a waiting craft does not bob or lean.** `ship+0x6981` read set on all eight craft through
Altima's countdown and clear on all eight through Talon's Junction's, and the poses say the same on every circuit: on
the ten of `Data\Environments2048` the craft stand in their spawn pose to the last digit outside the frames caught
between the integrator and the hold, on the twelve others they hover. Confidence 90. A ship constructor sets it
(`0x013326e9`) and the race flow clears it (`0x015ce522`) in a state neither countdown passed through. Which of the
circuit, the craft and the game mode picks the constructor cannot be told apart in the Race Box, where the three go
together; ours keys it on the circuit, as it does 2048's other laws on Omega.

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
would store the rate and leave the grid turning.

**A person's stick does nothing there either.** With left held from 3 s on, the player's craft on Talon's Junction kept
its `-0.0026` rad/s until the green light and turned at `-1.39` rad/s 0.6 s after it; on Altima the same, from `0.0000`.
One boot each, confidence 92. So no turn is stored for GO.

**After the green light nothing holds an idle craft.** On Talon's Junction (a 0.5 degree bank) the player's, left
alone for 11.5 s, turned from `0.00` to `-1.76` degrees at a steady `0.0027` rad/s, the rate it already carried
while held, and slid `0.10` units at about `0.01` units/s. On Modesto Heights' slope it slides `0.10` units/s
([the measurement](../../../physics/omega-handling-ground-truth.md)). So the creep is the original's own from GO on,
and only the wait is held.

## In this engine

`oag_physics::grid_hold::GridSlot`, switched by `UpdateLaws::grid_holds` and applied after the craft pairs are resolved.
The slot is the pose a craft has when the first tick begins; `CircuitLineage::grid_holds_whole_pose` brings all of it
back. `omega_grid_ground_truth` flies the countdown on both
circuits and Sol and fails on the third tick without it. No craft gets steering in the grid state on a title that holds
(`RaceSim::steady_on_the_grid`), whoever flies it.

**The other titles**: Wipeout HD's and 2048's ship updates are not read for the same arm, so both keep Pulse's, which
holds nobody and does not turn a waiting craft (its bank-to-yaw is off in the grid state,
[grid-state.md](../../../physics/grid-state.md)). On 2048 the poses say it holds the whole pose: its craft on Queens Mall
and Empire Climb rest at `+0.29` and `-1.06` degrees of pitch, and Omega's spawn poses on the same slots are `+0.291`
and `-1.061`. **Checked, applies, not wired** (confidence 75: its function is not read, and one height, Modesto's, reads
0.06 under the spawn pose). HD's craft do bob: open.
