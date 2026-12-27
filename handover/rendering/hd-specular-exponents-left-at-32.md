---
status: ready-to-wire
titles: [hd]
updated: 2026-12-27
summary: "Many HD materials author a specular exponent that ours ignores, so their highlight is drawn at 32"
categories: [rendering]
difficulty: medium (45)
---

# HD specular exponents left at the default 32

## Open

`mesh::rcs::skin::light_inputs::specular_exponent` finds a material's exponent two ways, and both
miss some. Confidence 85 that these programs raise `N.H` to the parameter named; no picture was
compared.

1. **`EXPONENT_PARAMETERS` lists too few names.** The program patches the exponent from a
   parameter that is not in the list:

   | Parameter | Families (chunks) |
   |---|---|
   | `0x2924e4ad` | Amphiseum and Modesto Heights `base_diffusespecular` (600, 188) and `cf_diff_spec` (124, 888), Modesto `diffuse_colourtint_seperate_specular` (72), Moa Therma `dc_whiteplastic` (56) |
   | `0x2fae3d80` | Anulpha Pass `mt_diffuse_specular` (81) |
   | `0x7611a2d8` | Tech De Ra `art2_basic` (38), Talon's Junction `outersurround01` (18), Ubermall `mr_stem` (16) |
   | `0x46ce6dda` | Vineta K `and_spec_power` (9), `and_tunnelmat` (9) |
   | `0x05fec07d` | Tech De Ra `orange_glass`, `solar_iridescence_reflect`, Talon's `glasstest` |

   A name is not always an exponent: `0x7611a2d8` is `Constant1` and a scroll rate elsewhere, so
   the match has to come from the program, not from the hash alone.
2. **`Program::reaches_output` (`crates/rcs/src/rcsmaterial/fragment.rs`) mixes up registers.** It
   keys the half register `H2` and the full register `R2` as one, so a write to `H2` ends the life
   of `R2` and the power is not found. They are not the same storage (`R2` overlaps `H4`
   and `H5`, not `H2`). Splitting the key moves the hulls'
   `nitro_body_new` and `nitro_perspex_new` to 260, Moa's `dc_windows_a` to 2 and 30.9, and
   Metropia's `nr_greyscale2colour` to 300.

## Next Steps

1. Fix item 2 with a unit test (write `H2`, then read `R2`), then compare a Nitro hull with the
   original before and after: a hull is what a player sees most.
2. For item 1, take the exponent from the constant the `POW` (`LG2`, `MUL`, `EX2`) reads; start
   with Modesto's `cf_diff_spec` and Amphiseum's `base_diffusespecular`.
3. Expect the HD digests to move on those circuits; run the HD comparison tour before and after.
