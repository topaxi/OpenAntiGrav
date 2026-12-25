---
status: re-first
titles: [hd]
updated: 2026-12-25
summary: "HD fogColour.w equals Fog Density unscaled is unconfirmed (60); sky rotation sign unverified"
---

# HD's fog coefficient and sky rotation sign are unconfirmed

Sky cube, race fog, lit equation and post chain are drawn from the disc's statements
([renderer.md](../../docs/ghidra/functions/ps3-hdfury-eu/renderer.md),
[envsettings.md](../../docs/formats/envsettings.md)).

## Open

- **Is `fogColour.w` `Fog.Fog Density` unscaled?** Passed through unscaled, confidence 60. Exhausted,
  do not repeat: static callers, the TOC-scoped search, and a live read of the engine-parameter table
  (`Shader_GetEngineParamTable`: slot 7 reads `(0,0,0,0)` while the same mechanism delivers a real
  `viewProj`; renderer.md, "A controlled live read").
- **Whether fog is on in a normal race** (no haze by eye at Talon's and Sol 2, confidence 55,
  envsettings.md).
- **Sky rotation's sign** (chosen): an RPCS3 capture with a landmark would settle it.

## Next Steps

- Read the writer of the fslot-offset direct patch (`scripts/ps3-microcode.py` docstring), not the
  engine-parameter table.
- Or read the patched constant slot in the compiled microcode live (needs the runtime-to-static map,
  `docs/reverse-engineering/rpcs3-debugger.md`, "The address space during a race is 480 MiB in six
  pieces").
