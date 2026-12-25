# oag-mesh

The data half of the mesh pipeline: a `.vex` or `RCSMODEL` model decoded into one portable vertex
and index buffer, the billboard and start-gantry geometry read off it (`gantry`), the orbit
camera's math, and the visibility sets (`pvs`) a renderer culls with and the 3D eye law (`stereo`).

Links no `wgpu` and no `oag-gpu`, so a model is built, tested and compared without a device. The
pipeline that draws it is `oag-mesh-render`, which depends on this crate. Has no dependency on
`oag-render`, `oag-post` or a title package.
