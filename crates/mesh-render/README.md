# oag-mesh-render

The GPU half of the mesh pipeline: draws an `oag-mesh` model offscreen or into a surface, and
captures one frame headless. Owns the mesh shaders and every test that draws.

Depends on `oag-mesh` (the data half, which it lowers to `wgpu` objects) and `oag-gpu`. Owns no
window; the effects (`oag-fx`) and the renderer (`oag-render`) are built above it. Has no
dependency on `oag-render`, `oag-post` or a title package.
