# oag-mesh

The data half of the mesh pipeline: a `.vex` or `RCSMODEL` model decoded into one portable vertex
and index buffer, the billboard and start-gantry geometry read off it (`gantry`), the
cameras' math (`camera`: chase, cockpit, look back, wreck, shake, projection, and `orbit`), and the visibility sets (`pvs`) a renderer culls with and the 3D eye law (`stereo`).

Links no `wgpu` and no `oag-gpu`, so a model is built, tested and compared without a device. The
pipeline that draws it is `oag-mesh-render`, which depends on this crate. Has no dependency on
`oag-render`, `oag-post` or a title package.

On the console targets (`psp`, `horizon`) `src/mesh/own_hull/read_absent.rs`
stands in for the own hull reader, so no glTF reader is linked. No test on a PC
compiles it; `just check-consoles` does.
