---
status: measure
titles: [hd]
updated: 2026-12-26
summary: "A pale panda sign, a tan rock and pinker gantry lettering differ from the original on HD"
categories: [rendering]
difficulty: medium (40)
---

# HD trackside surfaces that differ from the original, seen in the banner comparisons

None of these uses the two banner programs. Each frame is a place of the HD comparison tour.

## Open

| Place | Ours against the original | Material |
|---|---|---|
| Tech De Ra Reverse lap 83 % | gantry lettering reads pinker than the original's orange | `docs/formats/rcsmaterial.md`, "The Tech De Ra gantry holograms" |
| Chenghou and Anulpha, lap 33 %, Reverse 50 % | the panda sign is pale | not located |

Also on Tech De Ra Reverse lap 83 %: the rock on the left is red in the original and tan in ours;
its material was not identified.

## Next Steps

For the panda sign, name its material first (a tint render at the Chenghou 33 % place; note
`#308` on Tech De Ra carries `pandaface_verticaladvert.gtf`,
`uvanim_diffuse_emissive_coltint_bloom`), then read its fragment program. The same for the
rock.

2048 and Omega re-ship the gantry hologram and `d_s_n_r` materials; their programs were not
read and neither is wired (`docs/formats/rcsmaterial.md`).
