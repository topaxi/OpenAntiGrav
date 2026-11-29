// Opens every decoder the game asks the page's oag_av.wasm for, by the name
// oag-avcodec passes (crates/avcodec/src/lib.rs): configure ignores an unknown
// --enable-decoder name without a word, so a dropped one would only show as a
// movie with no picture in a browser. Run by scripts/build-web-avcodec.sh.
//
//   node scripts/check-web-avcodec.mjs oag_av.wasm
import fs from "node:fs";

const audio = ["atrac3plus", "binkaudio_dct", "binkaudio_rdft"];
const video = ["mpeg2video", "ipu", "binkvideo"];

const bytes = fs.readFileSync(process.argv[2]);
let memory;
const wasi = new Proxy({}, {
  get: (_, name) => (...args) => {
    const view = new DataView(memory.buffer);
    if (name === "clock_time_get") { view.setBigUint64(args[2], 0n, true); return 0; }
    if (name === "environ_sizes_get" || name === "args_sizes_get") {
      view.setUint32(args[0], 0, true); view.setUint32(args[1], 0, true); return 0;
    }
    if (name === "proc_exit") throw new Error(`exit ${args[0]}`);
    return name === "environ_get" || name === "args_get" ? 0 : 52;
  },
});
const { exports: av } = new WebAssembly.Instance(new WebAssembly.Module(bytes), {
  wasi_snapshot_preview1: wasi,
});
memory = av.memory;
av._initialize?.();

function cString(text) {
  const encoded = new TextEncoder().encode(`${text}\0`);
  const at = av.malloc(encoded.length);
  new Uint8Array(memory.buffer, at, encoded.length).set(encoded);
  return at;
}

// What lib.rs's own test hands each: Bink wants its tag and flags word.
const extradata = av.malloc(4);
new Uint8Array(memory.buffer, extradata, 4).set([0x42, 0x49, 0x4b, 0x69]);
const err = av.malloc(4);
const tag = 0x694b4942; // "BIKi"
let failed = 0;
for (const name of [...audio, ...video]) {
  const n = cString(name);
  const decoder = audio.includes(name)
    ? av.oag_av_open(n, 2, 44100, 2048, extradata, 4, err)
    : av.oag_av_open_video(n, 64, 64, tag, extradata, 4, 1, err);
  if (decoder) {
    av.oag_av_close(decoder);
  } else {
    console.error(`oag_av.wasm does not open ${name} (${new Int32Array(memory.buffer, err, 1)[0]})`);
    failed += 1;
  }
}
if (failed) process.exit(1);
console.log(`oag_av.wasm opens all ${audio.length + video.length} decoders`);
