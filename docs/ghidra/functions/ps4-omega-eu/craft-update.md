# Omega's craft update: HD's law with sixteen of its own (2026-12-22)

The force law of the Omega Collection's craft, read off the 1.07 patch executable and checked step by step
against the running original. Addresses are the 1.07 `eboot.bin`'s at image base `0x01000000` unless a row
says "base"; the listing is `objdump`'s over the first segment, since no Ghidra was at hand. The live side is
[omega-handling-ground-truth.md](../../../physics/omega-handling-ground-truth.md): one step of this engine's
physics from every frame of the original, with the original's own step length and controls, lands within
`0.0005` units/s of the original's next velocity in free flight, so each law below has two legs and carries
the rubric's runtime ceiling for one binary.

## Names

| 1.07 | Base | Name | Confidence | Evidence |
| --- | --- | --- | ---: | --- |
| `0x0133fff0` | `0x01316960` | `Craft_Update` | 92 | one function with every `Craft_*` helper of HD inlined but the hover: the grid clamp ([hover-target.md](hover-target.md) reads the same block in the base executable), the throttle, brakes, airbrakes, steering, pitch, drag, gravity, magnet lock, grip and pads in HD's order |
| `0x01344e30` | not located | `Craft_HoverFourPoint` | 92 | called once, from `0x01342f5e`; HD's loop term for term |
| `0x01345a00` | not located | `Craft_Construct` | 88 | stores the four probe offsets and the opening ramps; both ship constructors call it (`0x013315c5`, `0x01336395`) |
| `0x013463f0` | not located | `Physics_StepWorld` | 88 | runs each body's controller (`vtable+0x58`, `Craft_Update` for a craft), then integrates it; the damping is on [body-damping.md](../ps3-hdfury-eu/body-damping.md#the-other-titles) |

## The craft and its body

The ship holds the craft at `ship+0x20` and the body at `ship+0x75c8`; the craft holds the body at `+0x2e8`.
Read live, 92:

| Craft | What | Craft | What |
| --- | --- | --- | --- |
| `+0xc8`, `+0xd0` | team block, class block | `+0x620`, `+0x624` | left, right airbrake as the grip reads them |
| `+0xe0` | the control record: steer `+0x0`, thrust `+0x4`, left `+0x8`, right `+0xc`, pitch `+0x14`, each up to `100` | `+0x628` | grounded, a quarter a probe |
| `+0x180`, `+0x1c0`, `+0x200` | hull points, ray ends, offsets (four each) | `+0x62c` | seconds since landing |
| `+0x240`, `+0x250` | normal sum, this step's and the last | `+0x630`, `+0x634` | throttle, brake ramp |
| `+0x260`, `+0x270`, `+0x280` | up, left, forward | `+0x638` | steering ramp |
| `+0x290`, `+0x2a0` | velocity, position | `+0x63c`, `+0x640` | airbrake ramps |
| `+0x2d4` | flags: `1` contact, `2` grid, `0x80`/`0x100` sideshift | `+0x66c`, `+0x670` | hover target, grid clamp |
| `+0x2e0` | the step, s | `+0x67c`, `+0x688` | mean height, four heights |
| `+0x5e4`, `+0x5ec` | magnet lock, seconds airborne | `+0x60c`, `+0x2b0` | speed-pad timer and arrow |

Body: rows left, up, forward at `+0x10`, position `+0x40`, transposed rows `+0x50`, mass and its inverse `+0x90`,
velocity `+0xa0`, the negated body-local rate `+0x1b0`, world and local force `+0x1c0`/`+0x1d0`, world and
local torque `+0x1e0`/`+0x1f0`, body-local momentum `+0x210`.

## `Craft_HoverFourPoint` is HD's

`Craft_Construct` stores the offsets `(+/-2, -1.5, +/-6)` times the global `0.75` (`0x01345bb2`), so
`(+/-1.5, -1.125, +/-4.5)`. The loop (`0x01344f20`-`0x01345225`) reads, per probe:

    h       = dot(hull_i - hit.point, up)
    escape  : h < 1.0 and maglock != 1.0 and class != 7  -> body+0x40 += up * (1 - h)
    contact : hit class 2, 3, 10, 11 or 12
      grounded += 0.25 ; normal_sum += hit.normal
      d     = clamp(-0.1 * dot(v_point, hit.normal), -1, 2)
      reb   = class rebound (1.0 in the grid state), the landing blend below 0.2 s
      load  = (0.1125 * grounded_prev + 0.0375) * (normal_gravity + track_gravity) * 1.3333
      force = (reb * d + 1) * load * (target - h) * mass * (1 - maglock) * hit.normal

`0.1125` and `0.0375` are `0.15` times HD's `0.75` and `0.25`. Then the quarter-scaled normal (the bare one for a
single contact), the alignment `cross(up, normal) * -400` with the left axis projected out, and the downforce
`-track_gravity * mass * grounded * (1 - maglock)` along the normal. The trailing ray (`0x013453ce`) runs in the
Zone modes alone (`0x01342f12` tests `0x8181` on the mode less 6): reach `7` past its last height, HD's `0.5` gain
from `3.0`, and a pitch torque HD has not, read whole below. The ray's torque is read and not wired.

### The trailing ray, its reach and its torque (`0x013453ce`-`0x013457c6`, read 2026-12-25)

`Craft_HoverFourPoint(craft, dt)` (`dt` is `xmm0`, kept in `xmm15`, `0x01344e47`; called at `0x01342f5e`). In the craft block:
`+0x260` up, `+0x270` left, `+0x280` forward, `+0x290` velocity, `+0x2a0` position, `+0x2d4` flags (bit 0 set at `0x0134502e` by a
probe that touched: *grounded*), `+0x6ec` the last ray distance, `+0x6f0` the last heading error. Constants: `7.0` (`0x018602c0`),
`3.0` (`0x018602d0`), `1.0` (`0x01860298`), `0.5` (`0x01849180`), `-20.0` (`0x018491a0`), `1.2` (`0x018491b0`), `0.4` (`0x018491c0`).

    end    = position - up * (craft[0x6ec] + 7.0)          ; 0x6ec starts at 3.0, so the first reach is 10
    march position -> end (0x01264940)
    no hit:  e = 1 - dot(forward, normalize(velocity))      ; velocity left as is under 1e-11
             craft[0x6f0] = e ;  craft[0x6ec] = 3.0 ;  done
    hit:     d = dot(position - hit.point, hit.normal) ;  craft[0x6ec] = d
             if d <= 3.0: done                                ; nothing moves, no torque, 0x6f0 kept
             move = hit.normal * (3.0 - d) * 0.5             ; body+0x40 += move (the snap)
             if dt <= 0: done
             T0 = cross(move / dt, forward)                  ; 0x01345510-0x01345564: -(forward x b), b = move / dt
             e  = 1 - dot(forward, normalize(velocity))
             T  = T0 * (1 + (-20) * (e - craft[0x6f0])) * (0.4 if grounded else 1.2)
             craft[0x6f0] = e ;  torque accumulator (body+0x1e0) += T

So the ray's reach is the last distance plus seven, not a fixed ten (a craft standing `4` above the floor
looks `11` down next frame), the torque exists only on a frame the snap moved the body, and its lever is the
snap's own velocity-equivalent (`move / dt`) crossed with the heading, damped by the change of the heading
error between frames. The grounded flag is the craft's own `+0x2d4` bit 0, so the airborne gain is three times
the grounded. Confidence 85: every term is an instruction, and the three constants were read from the program's data; the
body+0x1e0 write is the accumulator `Craft_Update` converts to the rate (`0x013437c7`'s in-air roll levelling uses the same
store). **Not flown**: no Zone race was run on the original, so the size of the torque on a real frame is unmeasured. Wiring needs two
floats of per-craft state (`+0x6ec`, `+0x6f0`) and `oag_physics::hover::snap`'s fixed reach replaced by `last + 7`.

**What is missing is HD's epilogue**: no `30 * right.y` bank-to-yaw anywhere in the function. Confidence 92: with
it on, one step of a banked craft turns; with it off the yaw residual is `0.003` rad/s^2.

## What is Omega's own

1. **No bank-to-yaw** (above).
2. **In-air roll levelling is live.** `0x013437c7`-`0x0134380f`: with no contact and `up.y > 0`,
   `torque += forward * 5 * left.y` in world axes, stored to `body+0x1e0`. Pulse computes the term and drops it.
3. **The in-air bias needs an upright craft.** `0x013423cc`-`0x013423e5`: the team block's `+0xa4`
   (`weight_distribution`) is added while airborne and `up.y > 0.9`. The input's own gate, `dot(up, -located
   down) > 0.9`, is HD's (`0x01342396`).
4. **The airbrakes never push.** `0x01341d82`-`0x01341dc0`: the summed slide and side force loses its component
   along the velocity where that is positive. HD's slide term pushes a steered craft forward.
5. **The brakes are level.** `0x01341983` clears lane `y` of the brake force before it is added.
6. **The rolling resistance fades.** `0x01343955`: above 2 units/s it is `-2 v/|v|`, below it is `-v`.
7. **The integrator takes one step.** `0x013464d8` moves the body by its opening velocity and nothing loops.
   Pulse integrates a step in three. Live, over 959 frames, the share of `dv * dt` already in the move is
   `0.0000` and not `1/3`.
8. **It turns the body first.** `0x01346505`-`0x01346742` turns the rows by the opening rate, and only then is the
   local force read through them (`0x0134679d`) and the world torque through their transpose.
9. **The momentum rides the body.** `body+0x210` is a momentum in the body's own axes, added to in place and
   turned by nothing. The rate `body+0x1b0` is `R^T diag(I)^-1 R L` (`0x013468fb`-`0x01346a66`): the inverse tensor
   is diagonal in the **world's** axes, as Pulse's is, and not turned with the hull as HD's is recorded to be. Live,
   exact to six decimals on 1,430 rows, where the hull-axis tensor misses by `0.006` rad/s at the median. The
   integrator then clamps each axis to 500 rad/s and rebuilds the momentum from the rate.
10. **The vertical damping waits for the air.** `0x013439fc` skips it unless `craft+0x628 == 0`; PSP Pulse scales
   it by `1 - grounded`. (PS2 Pulse returns early the same way.)

11. **The clip that opens a step takes speed off.** The craft's `vtable+0x60` (`0x01344410`), run for every body before any
   force, builds the hull points, marches seven rays, and then moves a body about to cross a surface back along its velocity and
   slows it: [box-mesh-contacts.md](box-mesh-contacts.md#the-clip-that-opens-a-step). The hover probes are cast before it,
   which is why their heights read as those of the position the last step left.
12. **A floor is resolved as a wall is.** `Body_ResolveContact` (`0x013496b0`, the base's `0x0131fe60`) tests no
   surface: the separating gate, the body-local rate and the steer-away torque run on every contact. The pair table
   gives a craft against a floor class (`2, 3, 7, 10, 11, 12`) a restitution of `1.0` and no friction (`0x01347e18`), against a
   wall class (`4, 5, 6`) `<Collision shipWallCofR>` and `0.035`, or `0.025` in the Zone modes (`0x01347d87`).
13. **The point rate runs left, up, forward.** `v_p = v + cross(r, body+0x1b0)` crosses the world lever with the
   stored rate as three numbers, and those are along the body's own rows. Taken along right, up and back, this
   engine's own axes, two of the three change sign. Live, the impulse the body stores (`+0x240`) is `-1.8 vn / D` to four
   decimals on 103 wall contacts with the rows' order, and misses by `0.33` at the median with the world-axis rate.
   The contact point is a corner of the `0.75`-scaled box on every one. HD's and 2048's run along the same rows
   ([wall-response.md](../ps3-hdfury-eu/wall-response.md), "The rate lies along HD's rows"), and so does the one law here.

14. **A hull point touches the nearest triangle alone, at its depth along the probe**, left points first, and under the 2048
   rules a touch is shared: [box-mesh-contacts.md](box-mesh-contacts.md).
15. **The stun waits for the slowdown** (`0x01343677`): [weapon-hits.md](weapon-hits.md#slowdown-and-stun-follow-each-other).
16. **A craft on the grid is damped harder.** While `craft+0x61c == 0` the rebound is `1.0` (`0x01344e30`'s head) and the roll
   damping `-5` (the pair at `0x0186e8f0`). With both, one step on the grid misses by `0.0097` units/s at the median where the racing
   values miss by `0.048`; what is left is the random part of the grid clamp.

Which of these HD and 2048 have is under [The other titles](#the-other-titles). The steering ramp stops at the stick's value on every arm (`0x013421ab`-`0x013422c5`), as HD's does.

What is HD's unchanged: the throttle (`0.2` in the air, `0.5 * speed + accelcap`, doubled), the airbrake ramps and
grip, quadratic drag (`-0.005`, `-0.002`) on the forward speed, gravity with the class scale on the flight term
(`0.85, 1.0, 1.1, 1.2` at `0x019a77f0`), the weathervane (`-0.1`, `-0.3`), angular damping (`-5`, `-2`, the grid's
`-5`), and the vertical damping in the air (`-0.25`).

## The other titles

Looked for in HD's and 2048's own code on 2026-12-26, off `llvm-objdump` (HD `ps3-hdfury-eu/EBOOT.elf`, 2048 v1.04 `eboot.elf`).
**checked, differs from what is wired**: 2048 has all of them and HD half, and `oag_hd` and `oag_2048` carry Pulse's or their
older reads for each. Static, so capped at 84, except where a live leg is named.

| Omega's law | Wipeout HD | 2048 |
| --- | --- | --- |
| one contact a hull point, at its depth along the probe (14) | **no, 90**. `Collision_TestMeshObb` (`0x00037438`) walks the triangles outside and the ten points inside (`0x000378f0`, `0x00037c74`) and records every crossing; `Collision_AddContact` takes the distance to the plane (`0x00033b84`) and drops a point that projects off the triangle (`0x00033c10`). Live: ours, which does the same, lists HD's contacts on all but 19 of 3,627 poses | **yes, 84**. The box against mesh arm (`0x81187fa6`) walks the points outside (`0x8118819c`), keeps the smallest `t` (`0x81188134`), and stores the length of point less hit (`0x81188238`, `0x8118832e`) |
| a touch is shared under the 2048 rules, the nose turned | no such code after the loop | **yes, 80**. `0x811883ae` on, unless the mode is one of HD's (`0x81000930`); the turn at `0x8118825e`, with `0.2`, `0.25` and `0.3`. The factors were not read |
| the opening clip that slows (11) | **no, 84**. `Craft_IntegrateHull` (`0x000ef450`, `vtable+0x3c`, the pass before the forces) casts six rays and returns; nothing in it, in `0x00108040` or in `0x001086d0` writes the body | **yes, 84**. `0x811d0638`, the tail of the craft's `vtable+0x30` (`0x811d0c4c`): the segment with its 20 units and cut to the box (`0x811d09fe`), `(2f)^2` (`0x811d09e4`), the count to `60` (`0x8151fe50`), the slowed velocity stored at `0x811d09d6` |
| the stun waits for the slowdown (15) | **yes, 84**. `Craft_Update` calls the grip (`0x000eff78`) only with the slowdown `craft+0x334` at or under zero (`0x000f1fdc`), and the grip is where the stun `craft+0x2d8` counts down (`0x000eff9c`) | **yes, 84**. The slowdown `craft+0x5a0` (`0x811d019c`), the grip `0x811cd58a`, the stun `craft+0x544` (`0x811cd5ba`) |
| the momentum rides the body (9) | **yes, 92**. The resolver adds to `body+0x1c0` in body axes and reads the rate back through the world tensor; live to the last digit on 27 contacts ([craft-pair-contact.md](../ps3-hdfury-eu/craft-pair-contact.md)). How the integrator carries it was not decoded | **yes, 92**. `body+0x200`, live on 83 contacts ([craft-pair-contact.md](../vita-2048-eu-v104/craft-pair-contact.md)); the integrator likewise |
| the vertical damping waits for the air (10) | **yes, 84**. `0x000f21d0`-`0x000f2200`: skipped unless `craft+0x304 == 0`; `-0.25` at `0x000f226c` | **yes, 84**. `0x811cd1de`: returns unless `craft+0x570 == 0`; `-0.25` |
| the airbrake never pushes (4) | **no, 84**. `Craft_UpdateAirbrakes` (`0x000ee730`) hands the slide and side force to `0x000f5860` as summed (`0x000ee958`-`0x000ee988`); the slide term is positive along forward | **yes, 84**. `Craft_UpdateAirbrakes` (`0x811cece0`): `F -= v^ * max(0, F.v^)` at `0x811cf090`-`0x811cf0d0` |
| in-air roll levelling, gain `5` (2) | **yes, 84**. `0x000f1fec`-`0x000f204c`, with no contact and `up.y > 0` | **yes, 84**. `0x811cd53a`, the same gates |
| the rolling resistance fades under 2 units/s (6) | **yes, 84**. `0x000f0fc0`: `-2 v^` above `2.0`, else `-v` | **yes, 84**. `0x811cd25a`, the same |

The others of the list (1, 3, 5, 7, 8, 12, 13, 16) were not looked for in this pass.
