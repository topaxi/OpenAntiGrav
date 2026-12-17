---
status: ready-to-wire
titles: [hd, 2048, omega]
updated: 2026-12-17
summary: "22 material programs are tested by a float compare that skips program_codes, so every circuit with a program compiles them all; cost unmeasured"
categories: [rendering]
size: S (65)
difficulty: easy (65)
---

# 22 program tests in the mesh shader skip the mask

`program_codes` lets the driver drop a material program no row of a circuit uses. It only works for
tests written as `program_in(...)`. These codes have at least one plain compare instead: 1, 2, 3, 8,
9, 12, 19, 20, 23, 24, 27 to 37, 39 (`docs/architecture/render-interface-census.md`, "Material
programs"). Codes 31 and up also share one bit. This is step 1a of ADR-0123 and needs no decision on
that ADR.

## Open

- What it costs on the Deck and the S24 is not measured. The earlier cut, for the masked programs, was
  8 % of the Deck's frame at 1080p (`docs/rendering/hires-gpu-levers.md`, "A circuit's row kinds fold
  where its table has none"). The 22 bodies are mostly smaller, so expect less (confidence 40).

## Next Steps

1. Write every compare on a row's program in `shade.wesl` and `mesh.wesl` as `program_in`. Ranges stay:
   `> 7.5 && < 9.5` is `program_in(v, 8u, 9u)`, and the pads' 9.1 to 9.3 stay inside it.
2. Widen the mask to 64 codes: `code_bit` and `row_codes` in `specialise.rs`, `code_bits` and
   `program_in` in `bindings.wesl`, the override table in `pipeline_cache.rs`.
3. Tests: a table with only code 41 clears the bits of 40, 42 and 43; and a check that no plain
   compare on a program is left.
4. Pixels: `compare -metric AE` 0 on HD, 2048, Omega, Pulse and Pure, two ticks each, one in Zone.
5. Speed: the `scene` GPU span on HD Talon's Junction (programs 12, 31, 36) and 2048 Altima (8, 9, 18,
   20, 42, 43), old and new in turn, on the Deck at three sizes and on the S24.
