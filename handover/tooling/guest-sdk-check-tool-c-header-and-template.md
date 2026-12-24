---
status: ready-to-wire
titles: [all]
updated: 2026-12-25
summary: "Mod tooling left: an oag-ext check/run tool, a generated C header and C++ example, a template, checkpoint gate animation"
categories: [gameplay]
size: M (40)
difficulty: medium (45)
---

# Mod authoring tooling: what is left beside the Rust SDK

The layout (`oag-ext-abi`) and the Rust SDK (`oag-ext`) exist:
[wasm-extensions](../../docs/architecture/wasm-extensions/README.md), "And the SDK" and after. A mod
author in another language still copies the layout by hand, and nobody can run a built `.wasm`
outside the game.

## Open

- **No `oag-ext check` or `oag-ext run`** (`oag-tools`): `check <mod dir>` compiles the module with
  `oag_modhost::Module::compile` and reports exports, ABI revision, state length against the
  manifest, memory pages, size and fuel for a full grid against `FUEL_PER_TICK`; `run` feeds a
  scripted observation and prints the typed commands. `tests::extension_examples` has the fuel
  harness to start from.
- **No generated C header or C++ example.** `just gen-ext-abi` / `check-ext-abi` (the `gen-status`
  pattern) would emit `oag_ext.h` (offsets, codes, per-kind command structs over the same 12-byte
  record) and the doc table at the top of `oag_ext_abi`, which is written by hand. A TypeScript or
  AssemblyScript module waits for a JS-side example. Interpreted runtimes are a separate question.
- **No template** in `mod-examples`.
- **Checkpoint Circuit has no animated gate**, though the example publishes the channel
  (`checkpoint_circuit.py`).
- A track file's channel namespace is only shape-checked (a mod-shipped track need not publish under
  its mod's id); `render/src/shine.rs` samples node motion without the channel clock.
- An outputs-only module perhaps should not mark a race MODDED; a track module in a `.zip` mod has no
  path to match (`Scope::Track(None)`), so it never loads.
- **Blender track props and triggers:** `scripts/blender/roundtrip.py` has a `props` mode, but no
  committed fixture carries a property or a trigger, so `just blender-fixtures` and
  `crates/trackfile/tests/blender.rs` do not cover them. Whether the mode has been run is not
  recorded.
- Whether the manifest keeps `memory_pages` as a budget while the module's memory type carries the
  need (a manifest question).

## Next Steps

1. `oag-ext check` and `run`.
2. The header generator, then the C++ example in `mod-examples`, checked by `oag-ext check`.
3. The template.
