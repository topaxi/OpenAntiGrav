# vk-census

Measures what a race build hands the driver: how many Vulkan pipelines, how many distinct SPIR-V
modules, and the driver's cold compile time per `race-build` stage. The method and the results
are in `docs/architecture/load-time.md` ("Thirteenth round").

- `vk_census.c`, `VkLayer_oag_census.json`: a Vulkan layer (build line in the file's header).
- `run.sh`: one headless `--drive` run of a binary under the layer, cold or warm.
- `census.py steps`: the per-stage table from a run's stderr (needs only the layer and
  `RUST_LOG=warn,oag=debug`), the sum of every `scene` stage, and each other thread's pipelines (the
  race scene's compile workers are `pipeline-compil`; `OAG_PIPELINE_WORKERS=0` builds inline).
- `census-asks.patch` and `census.py asks`: a throwaway patch (applies to `oag-mesh-render`'s
  `pipeline_cache.rs` and `oag-assets`'s `load_trace.rs`, behind `OAG_CENSUS`) that prints every mesh
  pipeline request with its override constants, and the counts of pipelines there would be if a
  set of constants were uniforms. Never merged: it reads an environment variable per request.
