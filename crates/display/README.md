# oag-display

The vocabulary the picture is configured in: which screen, what shape, how big,
how bright, plus the coordinate grid a source authors its layouts in. The race, the
settings file, the menus, the upscaler and the dynamic-resolution loop all name
these types, which is why they live in a crate of their own.

`scene_store::SceneStore` is what a scene target keeps of a draw's light, with the CPU twin of
the encode and decode curves the shaders share; `oag-mesh`'s decoders and `oag-gpu`'s target
formats both name it.

Vocabulary only. Its one workspace dependency is `oag-disc`.
