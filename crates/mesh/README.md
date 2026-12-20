# oag-mesh

The data half of the mesh pipeline: a `.vex` or `RCSMODEL` model decoded into one portable vertex
and index buffer, and the orbit camera's math.

Links no `wgpu` and no `oag-gpu`, so a model is built, tested and compared without a device. The
pipeline that draws it is `oag-mesh-render`, which depends on this crate. Has no dependency on
`oag-render`, `oag-post` or a title package.
