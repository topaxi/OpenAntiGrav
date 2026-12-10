# The AI kill floor on 2048

HD's law, read on 2048 v1.04 (`/2048/eboot-vita-2048-eu-v104.elf`) 2026-12-10
(`ai-shield-floor`) in Ghidra headless, from the references to the two attribute strings and to
their stores. The law, its HD evidence and the live threshold are on
[ps3-hdfury-eu/ai-kill-floor.md](../ps3-hdfury-eu/ai-kill-floor.md).

## Names

| Address | Kind | Name | Confidence | Evidence |
| --- | --- | --- | --- | --- |
| `0x818a6288` | data | `g_AiShipKillEnergy` | 80 | `Handling_ReadGlobalSettings` (`0x811ace10`) stores `AIShipKillEnergy` (`0x814903cc`) here at `+ class * 4` (`0x811ad276`); `RaceManager_Construct` (`0x8117053c`) reads it by `g_GameState+0xd8` (`0x81170f28`) |
| `0x818a629c` | data | `g_AiShipKillEnergyStep` | 80 | the same loop stores `AIShipKillEnergyStep` (`0x814903e0`) here (`0x811ad29a`); its only readers are the two floor sites below |
| `0x8153fc68` | data | `g_AiKillFloor` | 78 | `g_GameState` (`0x8153fc40`) `+0x28`: written by `RaceManager_Construct` (`0x81170f38`), compared and lowered by both floor sites |

## The two sites

`Pilot_TakeDamage` (`0x811c4a06`):

```text
811c594e  vldr.32 s0,[r0,#0x28]      ; g_AiKillFloor
811c5952  vcmpe.f32 s0,s16           ; against the percentage
811c595a  bls.w   -> skip            ; floor <= pct: nothing
811c5962  vmov.f32 s2,-1.0
811c596a  ldr.w   r1,[r0,#0xd8]      ; the speed class
811c597a  vldr.32 s1,[r1]            ; g_AiShipKillEnergyStep[class]
811c5982  vmov.f32 s18,s2            ; shield = -1 (kept when already lower)
811c598a  vsub.f32 s0,s0,s1
811c5994  vstr.32 s0,[r0,#0x28]      ; floor -= step
```

`0x812cce02`-`0x812cce4e` (in `FUN_812ccb82`) is the same block behind a role test
(`[r6 + 0x58dc] == 2`). The gate before the first site (`0x810006fc(0x8153fc40, 0)`) is not
read. The disc's `/data/xml/handlingstats.xml` authors
`<AIShipKillBalancing AIShipKillEnergy="40.0" AIShipKillEnergyStep="10.0"/>` on all six rungs,
`SUPERPHANTOM` included.
