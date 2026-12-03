# oag-gpu

The small GPU vocabulary the renderer's crates share and none of them may own:
the offscreen target formats, the off-by-default perf probe, GPU timestamp
timing, and the persisted driver pipeline cache (`driver_cache`).

It sits below `oag-mesh` and `oag-post`, which is what keeps those two from
depending on each other. Two workspace dependencies, both leaves and native only:
`oag-io` and `oag-thread`.
