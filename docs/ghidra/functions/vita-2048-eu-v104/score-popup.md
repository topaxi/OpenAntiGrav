# The floating `+N` score popup on 2048 and Omega (2026-12-13, `eliminator-score-popups`)

**Binary:** 2048's `eboot.elf` v1.04 (`/2048/eboot-vita-2048-eu-v104.elf`), Omega's 1.07 patch
`eboot.bin` (`/omega/eboot-ps4-omega-eu-v107.bin`). Static reading, nothing ran. HD's law:
[eliminator-score.md](../ps3-hdfury-eu/eliminator-score.md), "The popup", and
[detonator-hud.md](../ps3-hdfury-eu/detonator-hud.md), "The floating score".

## Names

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x8115e0dc` | `Hud_RaiseScoreFeedback` | 85 | Takes the first free of sixteen `0xc`-byte slots from `hud+0x3c4`, formats `+%3.2f` (`0x8147bf48`) or `+%3.0f` (`0x8147bf50`), dims busy ones at alpha 180 by `0.7`: HD's raise but for the format test and the sizes. |
| `0x81151b88` | `Hud_UpdateScoreFeedback` | 80 | Fades `alpha * (1 - dt) * 0.995`, rises `5 * (1 - alpha/255)`, sets the visible bit, gated on `0x8100193c` (modes `8`, `0x14`, plus two other tests) or HUD mode `0xe`. |

## The number's format differs from HD's

HD writes `+%3.2f` for an amount under `1.0` and `+%3.0f` from it (`eliminator-score.md`, "The
popup"). 2048 truncates the amount to an unsigned integer (`0x8115e1a8`, `vcvt.u32.f32`),
subtracts it back and takes `+%3.2f` where anything is left (`bgt`): any fraction keeps two
decimals, so a 35 point hit's `3.5` reads `+3.50` where HD reads `+  4`. Omega's
`FUN_01286510` does the same (`param_1 - (long)param_1 <= 0` picks `+%3.0f`). Confidence 85.

## 2048's Eliminator calls

`Pilot_TakeDamage` (`0x811c4a06`) raises it at `0x811c4e1c` (`damage * 0.1`, `s0 = s16`) and at
`0x811c52f0` (`s0 = 20.0`), each behind the attacker's role `+0x58dc == 0` (a person), with
`r1 = *(victim+0x5f84) + 0x38`, a pointer to the victim's position, and `s1 = 1.0`, `s2 = 0.6` as
the two sizes. The sizes are picked by `GameMode_IsHdLineage` (`0x81000930`, mode `< 0x17`): an
Eliminator (mode `8`) is one, so the popup is `0.6` under `1000` points and `1.0` from it, with
no lerp. (A native 2048 mode, `>= 0x17`, lerps `0.6` to `1.0` over `0.3` to `10` points; no
Eliminator award reaches that branch, mode `8` being tested first.) Confidence 85.

## Omega

`FUN_01309ad0` (its damage function, [eliminator.md](../ps4-omega-eu/eliminator.md)) calls
`FUN_01286510` (`+%3.0f` at `0x01873de2`) at `0x0130a11d` and `0x0130a989`, the latter with
`XMM0 = 20.0`, both with `XMM1 = 1.0` and `XMM2 = 0.6` (`0x0185fcfc`, `0x0185fd00`) and the
victim's position (`+0x40` of its body). Same format test as 2048 and the same `< 0x17` size
branch. Omega stores the size in the slot (`+0x770`) rather than on the widget; the update that
applies it is unread, so the size reaching the screen is 75, the format and the calls 85:
**ported**. No Omega function is renamed.

## Not wired

Both executables also raise it from further callers (2048's `0x8114c50a` to `0x8114c6b8` and
`0x812c5982`, Omega's `FUN_01356b20` among them), the Detonator's score adds by their shape, unread.
Detonator on 2048 and Omega floats nothing in ours ([detonator-hud.md](../ps3-hdfury-eu/detonator-hud.md)).
