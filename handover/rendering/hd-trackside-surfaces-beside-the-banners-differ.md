---
status: measure
titles: [hd]
updated: 2026-12-26
summary: "Black hanging signs, faint gantry lettering, a white road edge and a pale panda sign differ from the original on HD"
categories: [rendering]
difficulty: medium (40)
---

# HD trackside surfaces that differ from the original, seen in the banner comparisons

None of these uses the two banner programs. Each frame is a place of the HD comparison tour.

## Open

| Place | Ours against the original | Material |
|---|---|---|
| Tech De Ra lap 17 % | red hanging signs overhead are black | slot 50, `tech_de_ra/materials/lambert_spec_mult` (skipping it shows the sky) |
| Tech De Ra Reverse lap 83 % | orange gantry lettering is faint and grey | slot 72, `materials_reversed/adverts/cf_constantcolourglow_ramp_02` (skipping it removes the letters) |
| Ubermall Reverse lap 83 % | left road edge blown to white | slot 331, `05_ubermall/materials_dlc/d_s_n_r` (tint frame only) |
| Chenghou and Anulpha, lap 33 %, Reverse 50 % | the panda sign is pale | not located |

Also on Tech De Ra Reverse lap 83 %: the rock on the left is red in the original and tan in ours;
its material was not identified.

## Next Steps

Read the fragment program of each named material and compare it with what `shade.wesl` does with
its slot.
