---
status: re-first
titles: [hd]
updated: 2026-12-27
summary: "Some HD materials with a low authored exponent still miss their lobe mask, or keep 32 because of it"
categories: [rendering]
difficulty: easy (35)
---

# HD specular lobe masks still missing

## Open

Exponents are read from the program (`docs/formats/rcsmaterial.md`, "The exponent is whatever
patches the `MUL`"). What a low exponent still lacks, confidence 85:

1. `mr_diffuse_emissive_alpha_glow_specular` stays at 32 (`light_inputs::UNMASKED`): its lobe is
   times `D.a` times `0xeca14ca6`, and its slot's glow entry has no room for that colour.
2. Thirteen `cf_diff_spec` and `base_diffusespecular` slots on Modesto Heights (9) and Amphiseum (4) hold an additive-picture
   entry, so `SpecularTexture` cannot bind and they are drawn unmasked.
3. `ab_diff_spec_facing`, put back at 32, scored 0.35 grey better on Modesto Heights 33 %
   (before the `cf_diff_spec` mask). No factor has been read from its program.
4. Three tour places are worse by 0.012 or less: Moa Therma grid and reverse 83 %, Talon's
   Junction 17 %. Not explained.

## Next Steps

1. Read `ab_diff_spec_facing`'s fragment program for a lobe factor.
2. Give the `AddPicture` entry a specular map, or show the slots are never in view.
