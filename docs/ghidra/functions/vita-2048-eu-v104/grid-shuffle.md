# The grid shuffle: how an event deals its authored seven

Functions in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image
base `0x81000000`. The player-facing law and what ours does are on
[2048-grid-field.md](../../../gameplay/2048-grid-field.md), "The shuffle".
Names are in [names.tsv](names.tsv).

| Address | Name | Confidence |
| --- | --- | --- |
| `0x812b4486` | `GameModeBase_CreateGrid` | 85 |
| `0x812b441a` | `GameModeBase_ShuffleGrid` | 85 |
| `0x812b050a` | `GameModeBase_SpawnCraft` | 80 |

## The loop

`GameModeBase_CreateGrid` begins with it, and `GameModeBase_ShuffleGrid` is the
same loop on its own (both instruction for instruction the same):

```text
if byte(mode + 0x1ac) != 0:                  # m_bShuffleGameModeGrid
    n = word(mode + 0x188) - 1
    for i in 0 .. n:                         # skipped when n <= 0
        j = rand() % n                       # 0x813f3a60 (rand), 0x813b1410 (signed remainder)
        if byte(mode + 0x2b4) != 0:          # an authored grid
            swap(word(mode + 0x44 + 4*i), word(mode + 0x44 + 4*j))
```

- A naive swap with the whole range, not Fisher-Yates: `n^n` outcomes over `n!`
  orders, so the orders are not equally likely. Pulse's roster draw has the same
  shape ([grid.md](../psp-pulse-usa/grid.md)).
- `+0x1ac` is `m_bShuffleGameModeGrid` by the registration in
  `GameModeBase_RegisterFields` (offset `0x1ac`, one byte;
  [game-mode-base-fields.md](game-mode-base-fields.md)).
  `GameModeBase_Construct` (`0x812afd9e`) clears it, so an event that authors
  nothing does not shuffle.
- `+0x44` is `m_pGridShipModelData`, seven pointers.
  `GameModeBase_Apply` (`0x812b0d52`) sets `+0x2b4` to 1 and `+0x188` to the
  count of non-null pointers plus one, in its offline branch, when any of the
  seven is non-null. So **`n` is the number of authored craft**.
- `rand` is the libc import `0xC0883865`
  ([engine-flare.md](engine-flare.md)); the draw is made whether or not the swap
  happens.
- Only the model pointers move. The creator-params pointers at `+0x60` (never
  authored in `SP.xml`) and every index-keyed value stay with their slot, and the
  player's craft is created separately from `+0x3c` as racer `n`, so **the
  player's start slot does not move**.

The `WOShipModelData` record that moves carries team, livery and unlock data; no
driver or difficulty field (census of every record in `SP.xml`).
`GameModeBase_SpawnCraft` takes the team name from the record and, when the
record leaves it empty, from the random field's entry for that racer index.

## The spawn and the racer count

`GameModeBase_CreateGrid` after the shuffle reads the race setup's count
`0x8153fc40` (set from `mode+0x188`), spawns that less one from
`m_pGridShipModelData`, and the player last as racer `count - 1`; the racer
index is the grid place (two one-rival events put the player on place 2:
[2048-grid-field.md](../../../gameplay/2048-grid-field.md), "The two one-rival
events", confidence 90). `mode+0x188` is `1` from the base constructor and `8`
on an Arcade event's object before `Apply`.

## Who calls it, and a restart

`GameModeBase_CreateGrid` is reached through `0x812b47ca`, vtable slot `+0x88`
of every game-mode vtable found (`0x81515f88`, `0x8151611c`, `0x8151628c`,
`0x81516340`, `0x815163f0`, `0x815164b8`, `0x81516568`), which takes
`0x812b465e` instead when the options word `+0x1a0` has bit 4 (online). The
per-mode race starts call that slot (`0x812bd270` Arcade, `0x812bdf2e`
CheckPoint, `0x812bf3f0` Elimination, `0x812c4e2e` Zone).

**A restart deals a new order (confidence 75, static plus one partial watch).** A Retry frees the
race's nodes and builds a new scene ([world-clock.md](world-clock.md), measured),
craft are only created by these grid creators, and each creation runs the loop on
the event object, which keeps the order of the previous race. So the new order is
the previous one permuted again. Watched in part (2026-12-17, Vita3K,
`2048 - Event 2`, one boot of three; two hung on the boot card under load): the
Retry reloads the circuit and frees the racers' craft mid-load, but that reload
hung at 56 %, so the new order was not read. To settle it, read the seven words
at `*(0x81965b58) + 0x44` before and after a Retry.

## Evidence

- Live (2026-12-17, same boot): the grid's racers 0 to 6 flew AG Systems
  `2,1,3,3,1,2,2`, the player last with `Feisar2048\3`: the authored multiset in
  a dealt order.
- The decompile and disassembly of the two loops, the registration, the
  constructor and `GameModeBase_Apply`.
- Live, earlier (`2048 - Event 1` and `2048 - Event 2`, Vita3K): the authored
  multiset on the grid in a different slot order on each boot
  ([2048-grid-field.md](../../../gameplay/2048-grid-field.md),
  [engine-flare.md](engine-flare.md), "The line-up moves the centre rival").
  It corroborates that the flagged grid is permuted, not the exact swap.
- Omega carries the same loop
  ([ps4-omega-eu/grid-shuffle.md](../ps4-omega-eu/grid-shuffle.md)).
