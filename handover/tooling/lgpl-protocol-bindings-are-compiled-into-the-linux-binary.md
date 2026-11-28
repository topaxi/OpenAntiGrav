---
status: blocked-maintainer
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-11-28
summary: "Maintainer call: the Linux build compiles KDE's LGPL-2.1+ protocol bindings through winit; listed, relinking terms not settled."
categories: [tooling]
size: S (30)
---

# LGPL protocol bindings are compiled into the Linux binary

## Open

`wayland-protocols-plasma` and `wayland-protocols-misc` state MIT and generate Rust from
`LGPL-2.1-or-later` protocol XML; winit's window blur pulls in the first, statically
linked. The LICENCES screen shows both as `MIT AND LGPL-2.1-or-later`
([licences](../../docs/tools/licences.md), "For the maintainer").

## Next Steps

1. Maintainer decides whether the public source of OpenAntiGrav plus the notices is
   enough, or whether to ask upstream (winit, wayland-rs) or drop the feature.
