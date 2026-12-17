# The grid shuffle in Omega

Function in `eboot.bin` (WipEout Omega Collection, PS4, v1.07), image base
`0x01000000`. The law and what ours does are on
[2048-grid-field.md](../../../gameplay/2048-grid-field.md), "The shuffle"; the
2048 side on [vita-2048-eu-v104/grid-shuffle.md](../vita-2048-eu-v104/grid-shuffle.md).
Name in [names.tsv](names.tsv).

## `GameModeBase_ShuffleGrid` - `0x015c3660`

**Confidence: 85.** The same naive swap as 2048's: when byte `mode + 0x238` is
set, for `i` in `0 .. n`, `j = rand() % n`, and when byte `mode + 0x390` is set,
`swap(qword(mode + 0x90 + 8*i), qword(mode + 0x90 + 8*j))`.

- `+0x238` is `m_bShuffleGameModeGrid` by its registration (`0x015c4a40`, the
  name string `0x0188b687`, offset `0x238`, one byte).
- `n = word(mode + 0x210) - (1 + byte(0x020e8a48))`. 2048's is
  `racers - 1`; the extra byte is zero with one player as far as this read goes,
  and what sets it was not read (a second local player, by the look of it).

Not watched live: shadPS4 has no memory readout. Omega's `SP.xml` authors the
flag on the same events as 2048's (21 with a craft order to change, 2 with one
craft, 2 with seven identical craft, 32 without it), checked by
`load::campaign::tests::omega_deals_the_same_authored_grids`.

## The racer count and the spawn

| Address | Name | Confidence |
| --- | --- | --- |
| `0x015c7230` | `GameModeBase_Apply` | 85 |
| `0x015c2eb0` | `GameModeBase_CreateGrid` | 85 |

`GameModeBase_Apply`, offline, counts the seven grid pointers (`mode + 0x90`)
and, when any is set, writes that plus one to `mode + 0x210`, then copies it to
the race setup's count `0x02012718`. `GameModeBase_CreateGrid` shuffles
(`0x015c3660`), spawns `count - (1 + byte(0x020e8a48))` rivals from the grid and
then the local players. The same law as 2048's
([2048-grid-field.md](../../../gameplay/2048-grid-field.md), "The two one-rival
events"), read in the decompile; not watched live.
