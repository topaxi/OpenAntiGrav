# oag-fx-render

The GPU half of the visual effects: one pipeline per effect over what
[`oag-fx`](../fx/README.md) computes, the shaders, and mod fragment shaders.

A pipeline is stated as plain data (`pipeline::desc`) and built by `pipeline::lower`,
the crate's only call that creates one.

No gameplay crate may depend on it. Sits above `oag-fx`, `oag-gpu` and
`oag-mesh-render` and below `oag-render`, with no normal dependency on a title
package.
