// FFmpeg's libavcodec for the module (oag-avcodec's web.rs): the shim
// (crates/avcodec/shim/oag_av.c) and FFmpeg built as a WebAssembly module of
// their own, oag_av.wasm (scripts/build-web-avcodec.sh). Each global below is
// the shim function of the same name, called synchronously; bytes are copied
// into the decoder module's memory and its output copied back. The module is
// fetched and instantiated in this realm (the page, or one Web Worker) on the
// first open, never before, and kept. See docs/tools/web.md, "Codecs", and
// ADR-0107.

// scripts/build-web.sh rewrites the path to the content-hashed one and, for a
// hosted build, ASSET_ORIGIN to the bucket the modules are served from
// (docs/tools/web.md, "Hosting"); "" is this script's own origin.
const ASSET_ORIGIN = "";
const MODULE_URL = new URL(
  new URL("./pkg/oag_av.wasm", import.meta.url).pathname,
  ASSET_ORIGIN || self.location.origin,
).href;

let instance = null;
let refused = null;
const decoders = new Map();
let nextId = 1;

// The 13 WASI imports a reactor built against wasi-libc names. A decode calls
// only clock_time_get; the rest are libc's start-up and its stdio, which the
// shim leaves silent (AV_LOG_QUIET).
function wasiImports(memory) {
  const view = () => new DataView(memory().buffer);
  const ENOSYS = 52;
  return new Proxy({}, {
    get: (_, name) => (...args) => {
      switch (name) {
        case "clock_time_get":
          view().setBigUint64(args[2], BigInt(Math.round(performance.now() * 1e6)), true);
          return 0;
        case "environ_sizes_get":
        case "args_sizes_get":
          view().setUint32(args[0], 0, true);
          view().setUint32(args[1], 0, true);
          return 0;
        case "environ_get":
        case "args_get":
          return 0;
        case "fd_write": {
          // Swallowed: the bytes are counted as written so libc does not retry.
          let n = 0;
          for (let i = 0; i < args[2]; i++) n += view().getUint32(args[1] + i * 8 + 4, true);
          view().setUint32(args[3], n, true);
          return 0;
        }
        case "proc_exit":
          throw new Error(`oag_av.wasm exited with ${args[0]}`);
        default:
          return ENOSYS;
      }
    },
  });
}

// Synchronous, because every caller is: the page's thread may not wait on a
// promise. A worker reads the bytes as they are; the page's thread reads them
// as x-user-defined text, the one binary response it may have synchronously.
function fetchModule() {
  const request = new XMLHttpRequest();
  const page = typeof WorkerGlobalScope === "undefined";
  request.open("GET", MODULE_URL, false);
  if (page) request.overrideMimeType("text/plain; charset=x-user-defined");
  else request.responseType = "arraybuffer";
  request.send();
  if (request.status !== 200) throw new Error(`fetching ${MODULE_URL}: HTTP ${request.status}`);
  if (!page) return new Uint8Array(request.response);
  const text = request.responseText;
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i) & 0xff;
  return bytes;
}

// The realm's instance, or why there is none (said once, and kept: a module
// that would not load is not retried for every track).
function load() {
  if (instance || refused) return instance;
  const started = performance.now();
  try {
    const bytes = fetchModule();
    let exports = null;
    const module = new WebAssembly.Module(bytes);
    const made = new WebAssembly.Instance(module, {
      wasi_snapshot_preview1: wasiImports(() => exports.memory),
    });
    exports = made.exports;
    exports._initialize?.();
    instance = exports;
    console.debug(`avcodec: oag_av.wasm (${bytes.length} bytes) loaded in ${(performance.now() - started).toFixed(1)} ms`);
  } catch (why) {
    refused = `oag_av.wasm would not load: ${why}`;
    console.warn(`avcodec: ${refused}`);
  }
  return instance;
}

function copyIn(av, bytes) {
  const at = av.malloc(Math.max(bytes.length, 1));
  new Uint8Array(av.memory.buffer, at, bytes.length).set(bytes);
  return at;
}

function cString(av, text) {
  return copyIn(av, new TextEncoder().encode(`${text}\0`));
}

// A handle (1 and up), a negative AVERROR, or why the module is missing.
function open(make, channels = 0) {
  const av = load();
  if (!av) return refused;
  const err = av.malloc(4);
  const decoder = make(av, err);
  const code = new Int32Array(av.memory.buffer, err, 1)[0];
  av.free(err);
  if (!decoder) return code < 0 ? code : -22;
  const id = nextId++;
  decoders.set(id, { decoder, channels, input: 0, inputCap: 0, output: 0, outputCap: 0 });
  return id;
}

// The decoder's own input buffer, grown as packets need.
function stage(av, d, bytes) {
  if (bytes.length > d.inputCap) {
    if (d.input) av.free(d.input);
    d.inputCap = Math.max(bytes.length, 4096);
    d.input = av.malloc(d.inputCap);
  }
  new Uint8Array(av.memory.buffer, d.input, bytes.length).set(bytes);
  return d.input;
}

function output(av, d, bytes) {
  if (bytes > d.outputCap) {
    if (d.output) av.free(d.output);
    d.outputCap = bytes;
    d.output = av.malloc(bytes);
  }
  return d.output;
}

globalThis.oag_av_strerror = (code) => {
  const av = load();
  if (!av) return `error ${code}`;
  const buf = av.malloc(128);
  av.oag_av_strerror(code, buf, 128);
  const bytes = new Uint8Array(av.memory.buffer, buf, 128);
  const text = new TextDecoder().decode(bytes.subarray(0, Math.max(0, bytes.indexOf(0))));
  av.free(buf);
  return text;
};

globalThis.oag_av_open = (name, channels, sampleRate, blockAlign, extradata) =>
  open((av, err) => {
    const n = cString(av, name);
    const x = copyIn(av, extradata);
    const d = av.oag_av_open(n, channels, sampleRate, blockAlign, x, extradata.length, err);
    av.free(n);
    av.free(x);
    return d;
  }, channels);

globalThis.oag_av_open_video = (name, width, height, codecTag, extradata, threads) =>
  open((av, err) => {
    const n = cString(av, name);
    const x = copyIn(av, extradata);
    // Built without threads: one decoding thread whatever is asked.
    const d = av.oag_av_open_video(n, width, height, codecTag >>> 0, x, extradata.length, 1, err);
    av.free(n);
    av.free(x);
    return d;
  });

globalThis.oag_av_send = (id, bytes) => {
  const d = decoders.get(id);
  return instance.oag_av_send(d.decoder, bytes.length ? stage(instance, d, bytes) : 0, bytes.length);
};

globalThis.oag_av_send_video = (id, bytes, key) => {
  const d = decoders.get(id);
  return instance.oag_av_send_video(
    d.decoder, bytes.length ? stage(instance, d, bytes) : 0, bytes.length, key ? 1 : 0);
};

// A frame's interleaved samples (with its samples per channel as
// `perChannel`), or the shim's int: 0 for none yet, below 0 for an error.
globalThis.oag_av_receive_audio = (id, cap) => {
  const d = decoders.get(id);
  const out = output(instance, d, cap * 4);
  const n = instance.oag_av_receive_audio(d.decoder, out, cap);
  if (n <= 0) return n;
  // `n` per channel, at the channel count the decoder was opened with, which
  // the shim checks every frame against.
  const samples = new Float32Array(instance.memory.buffer, out, n * d.channels).slice();
  samples.perChannel = n;
  return samples;
};

// A picture's tightly packed 4:2:0 planes and size, or the shim's int.
globalThis.oag_av_receive_video = (id, cap) => {
  const d = decoders.get(id);
  const av = instance;
  const out = output(av, d, cap);
  const sizes = av.malloc(8);
  const n = av.oag_av_receive_video(d.decoder, out, cap, sizes, sizes + 4);
  const [width, height] = new Int32Array(av.memory.buffer, sizes, 2);
  av.free(sizes);
  if (n <= 0) return n;
  return { width, height, planes: new Uint8Array(av.memory.buffer, out, n).slice() };
};

globalThis.oag_av_flush = (id) => {
  instance.oag_av_flush(decoders.get(id).decoder);
};

globalThis.oag_av_close = (id) => {
  const d = decoders.get(id);
  if (!d) return;
  decoders.delete(id);
  instance.oag_av_close(d.decoder);
  if (d.input) instance.free(d.input);
  if (d.output) instance.free(d.output);
};
