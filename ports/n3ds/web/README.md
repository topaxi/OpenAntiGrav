# n3ds-web

The console converter for a browser: [`n3ds-packer`](../packer) compiled to WebAssembly,
and the page that runs it in a worker over the player's own disc image
(`docs/tools/web-converter.md`). Nothing is uploaded. It adds no conversion of its own, so
what it writes is what the `convert` command line writes.

`scripts/build-web-converter.sh` builds one channel (`release` or `nightly`) of the page.
