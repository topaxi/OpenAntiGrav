# ADR-0114: The MSAA levels offered are the adapter's

## Status

Accepted (2026-12-13). Supersedes the "MSAA ships at 4x only" decision of
[ADR-0013](0013-anti-aliasing-architecture.md) and the `off`, `4x` value list of
[ADR-0041](0041-one-row-for-what-resolves-the-frame.md). The rest of both stands.

## Context

ADR-0013 dropped 2x because the device was requested without
`TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES`, so every count but 1 and 4 failed
validation. FSR 3.1 has since made the renderer request that feature on every
adapter that has it, which also makes 2, 8 and 16 valid where the adapter
reports them.

## Decision

The MSAA row lists what this machine can do. A count is offered when the device
gets the feature and every format a race scene multisamples (the window and post
chain colour targets, velocity, depth) reports it. 1 and 4 are always offered.
`oag_mesh::mesh_render::msaa_sample_counts` is the answer.

A stored or command line level the device lacks draws with the next one down,
with a warning, and the settings file keeps what it says: a synced or copied
file is not rewritten by a weaker machine.

## Alternatives considered

**A fixed `off, 2x, 4x, 8x, 16x` row.** A level the adapter lacks would fail
pipeline creation or be silently swapped, and ADR-0013 rejected a row that says
one level and delivers another.

**Probing per title, over the formats that title's chain uses.** It would offer
a level on one title and not the next for the same machine and settings file.

## Consequences

- The web build offers off and 4x, since WebGPU has no such feature.
- 8x and 16x multiply the size of the colour, velocity and depth attachments;
  nothing warns about video memory.
- Which levels appear differs between machines, so a capture command using
  `--msaa 8x` is not portable.
- Frame cost per level is not measured.
