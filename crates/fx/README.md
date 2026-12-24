# oag-fx

The visual effects as data: the `.pob` particle player, the exhaust, mist, clouds,
beams, flashes and weapon quads, as state machines, vertices, textures and blends.

It names no GPU API, so a port draws it its own way and it is type-checked for the
console targets (`just check-consoles`). The wgpu half is
[`oag-fx-render`](../fx-render/README.md).

No gameplay crate may depend on it. Sits above `oag-mesh`, with no normal
dependency on a title package. Particle format: [pob](../../docs/formats/pob.md).
