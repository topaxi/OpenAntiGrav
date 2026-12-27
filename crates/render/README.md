# oag-render

The wgpu renderer's scene: shadows and the track-ribbon builder. The viewer and the game share
it, so there is one mesh pipeline. The camera maths is `oag_mesh::camera`, which links no GPU.

Owns no window or event loop; each caller hands it a device, a queue and a target
format. Composes `oag-fx`, `oag-mesh` and `oag-gpu`. No gameplay crate may depend
on it.
