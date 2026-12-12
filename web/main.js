// The page around the wasm build: pick a disc image, read it here, hand it to
// the game. Nothing is sent anywhere. See docs/tools/web.md.
// Reporting every way the game can fail, and stopping the module after a trap
// (fault.js). First, so its guard is in place before the module loads.
import { setBuild, watchWorker, kindOfFailure, failureText, preflight } from "./fault.js";
// Sound: the AudioContext and its worklet (audio.js).
import "./audio.js";
// Movies: the WebCodecs decoder the module feeds (movie.js).
import "./movie.js";
// FFmpeg's decoders the browser lacks, loaded on first use (avcodec.js).
import "./avcodec.js";

// Where the `.wasm` modules are fetched from: "" is beside this script (a local
// build, `just web`); a hosted build names the R2 bucket's origin there
// (scripts/build-web.sh, OAG_WEB_ASSET_ORIGIN), under the same pkg/<hash>/ path.
// docs/tools/web.md, "Hosting".
const ASSET_ORIGIN = "";
const MODULE_DIR = new URL(new URL("./", import.meta.url).pathname, ASSET_ORIGIN || location.origin).href;

// The same glue again, for the workers `oagSpawnWorker` starts. build-web.sh
// rewrites both names to the content-hashed directory.
const GLUE = new URL("./pkg/oag_web.js", import.meta.url).href;
setBuild(GLUE);

// The module's glue, imported here and not statically so that a fetch that
// fails (offline, a deploy half way) is a message and not a picker that does
// nothing.
let init, mount, pick, inspect, start, addMod, glueExports;
// `?profile=1` or `?debug=1`: the same build with its function names kept
// (oag_web_bg.named.wasm, scripts/build-web.sh), so a profiler's wasm frames and
// a report's stack read as Rust names. Every worker gets this same module
// object (`oagSpawnWorker`), which the threaded build needs.
const query = new URLSearchParams(location.search);
const NAMED = ["profile", "debug"].some((key) => query.has(key) && query.get(key) !== "0");
try {
  const glue = await import(GLUE);
  ({ mount, pick, inspect, start, add_mod: addMod } = glue);
  glueExports = glue;
  // Both modules sit at MODULE_DIR. A host without the named module (a build
  // that stripped it) answers the probe with an error and the stripped one loads.
  const named = new URL("oag_web_bg.named.wasm", MODULE_DIR);
  const stripped = new URL("oag_web_bg.wasm", MODULE_DIR);
  const namedHere = NAMED && (await fetch(named, { method: "HEAD" }).then((r) => r.ok, () => false));
  init = () => glue.default({ module_or_path: namedHere ? named : stripped });
  if (namedHere) console.log("module: oag_web_bg.named.wasm (function names kept)");
  else if (NAMED) console.log("module: oag_web_bg.wasm (this host has no named module)");
  // Only a module built with OAG_WEB_FAULT_TEST=1 has the hook that raises each
  // failure on demand (scripts/build-web.sh).
  window.oagFaultTest = glue.fault_test;
} catch (error) {
  window.oagReport(kindOfFailure(error), failureText(error));
  // Nothing after this can run without the module: wait here, quietly.
  await new Promise(() => {});
}

const picker = document.getElementById("picker");
const status = document.getElementById("status");
const fileInput = document.getElementById("file");
const openHandle = document.getElementById("open-handle");
const resume = document.getElementById("resume");
const canvas = document.getElementById("oag-canvas");

const say = (text) => { status.textContent = text; };

// The File System Access API is Chromium-only: an optional extra that
// remembers the picked file across reloads, never the only way in.
const DB = "oag-web", STORE = "handles", KEY = "image";
const canRemember = "showOpenFilePicker" in window && "indexedDB" in window;

function db() {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

async function remembered(handle) {
  const store = (await db()).transaction(STORE, handle ? "readwrite" : "readonly").objectStore(STORE);
  return new Promise((resolve, reject) => {
    const request = handle ? store.put(handle, KEY) : store.get(KEY);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

// The player quit. winit's web loop cannot be started a second time in one
// page and wasm memory never shrinks, so the page reloads and shows the picker
// again; a Chromium remembered handle then offers "Play <name> again". Settings
// and records are already in localStorage (written as they change, synchronously).
window.oagQuit = () => { setTimeout(() => location.reload(), 0); };
// Browser fullscreen for the WINDOW MODE row (`settings::web`). A request is
// honoured only inside a user gesture, which the menu press is. Escape and F11
// leave fullscreen without the game seeing the key, so the page records it and
// the game polls `oagTakeFullscreenExit` once a frame.
let fullscreenLeft = false;
window.oagFullscreen = (on) => {
  // The exit this very call causes is not the player's: forget any earlier one.
  fullscreenLeft = false;
  if (on && !document.fullscreenElement) {
    canvas.requestFullscreen?.().catch((error) => {
      console.warn("fullscreen refused:", error);
      fullscreenLeft = true;
    });
  } else if (!on && document.fullscreenElement) {
    askedToLeave = true;
    document.exitFullscreen?.().catch(() => {});
  }
};
let askedToLeave = false;
document.addEventListener("fullscreenchange", () => {
  if (document.fullscreenElement) return;
  // The leave this page asked for is not the player's own.
  if (askedToLeave) askedToLeave = false;
  else fullscreenLeft = true;
});
window.oagTakeFullscreenExit = () => {
  const left = fullscreenLeft;
  fullscreenLeft = false;
  return left;
};
// The CANVAS SIZE row: `fit` is the stylesheet's own (the whole page), `WxH`
// is that many CSS pixels, centred. The surface follows the canvas on its own.
window.oagCanvasSize = (size) => {
  const match = /^(\d+)x(\d+)$/.exec(size);
  if (match) {
    canvas.style.cssText = `width:${match[1]}px;height:${match[2]}px;max-width:100vw;max-height:100vh;`
      + "position:fixed;inset:0;margin:auto;";
  } else {
    canvas.style.cssText = "";
  }
};
// The files the module has mounted, by name, which every worker reads for
// itself (worker.js). A PS4 base and its patch are two.
const mounted = new Map();

// Threads (docs/tools/web.md, "Threads"): the module asks for a worker running
// `oag_worker_entry(id)` on its own shared memory. Called from Rust
// (`oag_thread::web::spawn`); throws if the browser refuses.
window.oagSpawnWorker = (module, memory, id) => {
  const worker = new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
  watchWorker(worker);
  worker.postMessage({ glue: GLUE, module, memory, id, files: [...mounted.values()] });
};

// Reads `file` a slice at a time, synchronously, for the game's disc readers
// on this page's thread: a synchronous XMLHttpRequest on a blob URL of
// `file.slice(..)`. The game runs here and its readers cannot wait for a
// promise; a race load reads on a worker instead (worker.js). No Range header
// is involved, and no byte leaves the tab: a blob URL names memory this tab
// already holds.
// Firefox runs a nested event loop inside a synchronous request and delivers
// `pagehide` from it: a reload mid-read then reached winit's handler while a
// winit handler was still on the stack, and its runner panicked ("RefCell
// already borrowed", winit 0.30.13). Registered before the game starts, so
// it runs first, and it keeps the event from winit only while a read is on
// the stack: the page is going away, and settings are already saved. A race
// load reads on a worker and no longer hits this; menus still read here.
let readsInFlight = 0;
window.addEventListener("pagehide", (event) => {
  if (readsInFlight > 0) event.stopImmediatePropagation();
}, true);

function slicedReader(file) {
  return {
    size: file.size,
    read(offset, length) {
      const url = URL.createObjectURL(file.slice(offset, offset + length));
      readsInFlight++;
      try {
        const request = new XMLHttpRequest();
        request.open("GET", url, false);
        // Bytes as one char each (U+0000-00FF or U+F780-F7FF): the only binary
        // response a synchronous request on a page may have.
        request.overrideMimeType("text/plain; charset=x-user-defined");
        request.send();
        if (request.status !== 200) throw new Error(`read at ${offset}: status ${request.status}`);
        const text = request.responseText;
        const bytes = new Uint8Array(text.length);
        for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i) & 0xff;
        return bytes;
      } catch (error) {
        // A read that fails once the game runs leaves it nothing to play from.
        if (booted) window.oagFatal("disc-unreadable", `read of ${length} bytes at ${offset}: ${error}`);
        throw error;
      } finally {
        readsInFlight--;
        URL.revokeObjectURL(url);
      }
    },
  };
}

// Whether `slicedReader` returns the right bytes in this browser: one 64 KiB
// slice from the middle, against the same slice read the asynchronous way.
async function slicesWork(file) {
  try {
    const length = Math.min(file.size, 65536);
    const offset = Math.floor((file.size - length) / 2);
    const got = slicedReader(file).read(offset, length);
    const want = new Uint8Array(await file.slice(offset, offset + length).arrayBuffer());
    return got.length === want.length && got.every((byte, i) => byte === want[i]);
  } catch (error) {
    console.warn("sliced reads unavailable:", error);
    return false;
  }
}

// Disc keys: an encrypted PS3 image needs its key, which the page cannot find
// beside the picked file. The key is read here, checked by the game module
// (`inspect`), and kept in this browser's localStorage by the disc's serial
// (never by file name) so the next visit does not ask. It is never sent
// anywhere and never logged.
const KEY_PREFIX = "oag:diskey:";
const KEY_MAX_BYTES = 256;
const keybox = document.getElementById("keybox");
const keyFileInput = document.getElementById("keyfile");
const keyHex = document.getElementById("keyhex");
const keyGo = document.getElementById("keygo");
const keyRemember = document.getElementById("keyremember");
const savedBox = document.getElementById("saved");
const savedList = document.getElementById("saved-keys");

function savedKeys() {
  const out = [];
  try {
    for (let i = 0; i < localStorage.length; i++) {
      const name = localStorage.key(i);
      if (name?.startsWith(KEY_PREFIX)) out.push(name.slice(KEY_PREFIX.length));
    }
  } catch { /* storage refused: no saved keys */ }
  return out.sort();
}

function renderSaved() {
  savedList.replaceChildren();
  const serials = savedKeys();
  savedBox.hidden = serials.length === 0;
  for (const serial of serials) {
    const item = document.createElement("li");
    const label = document.createElement("span");
    label.textContent = `Disc ${serial}`;
    const forget = document.createElement("button");
    forget.type = "button";
    forget.className = "button";
    forget.textContent = "Forget";
    forget.setAttribute("aria-label", `Forget the saved key for disc ${serial}`);
    forget.addEventListener("click", () => {
      try { localStorage.removeItem(KEY_PREFIX + serial); } catch { /* nothing kept */ }
      renderSaved();
      say(`Forgot the key for ${serial}.`);
    });
    item.append(label, forget);
    savedList.append(item);
  }
}

function saveKey(serial, hex) {
  try { localStorage.setItem(KEY_PREFIX + serial, hex); } catch { /* not kept */ }
  renderSaved();
}

function storedKey(serial) {
  try {
    const hex = serial && localStorage.getItem(KEY_PREFIX + serial);
    return hex ? new TextEncoder().encode(hex) : null;
  } catch {
    return null;
  }
}

const hexBytes = (text) => new TextEncoder().encode(text.trim());

// The image waiting for a key, and a key waiting for an image.
let staged = null;
let heldKey = null;

async function readKeyFile(file) {
  if (file.size > KEY_MAX_BYTES) {
    throw new Error(`${file.name} is too big to be a key file (a key is 16 bytes, or 32 hex digits).`);
  }
  return new Uint8Array(await file.arrayBuffer());
}

// A dropped or picked set of files: a small one is a key, the larger ones are
// the game: a disc image, or a package with its patch or DLC. Both may arrive
// together, in any order.
async function receive(files) {
  if (booted || blocked) return;
  const images = [];
  for (const file of files) {
    if (file.size <= KEY_MAX_BYTES || /\.(dkey|key)$/i.test(file.name)) {
      try {
        heldKey = await readKeyFile(file);
      } catch (error) {
        say(`${error.message}`);
        return;
      }
    } else {
      images.push(file);
    }
  }
  if (images.length) await stage(images, heldKey);
  else if (staged) await stage(staged.images, heldKey, staged);
  else if (heldKey) say("Key received. Now choose the disc image it belongs to.");
}

// Reads `file` into whatever the module's mount takes: slices where the
// browser can do synchronous slice reads, the whole file otherwise.
async function makeImage(file) {
  const params = new URLSearchParams(location.search);
  // `?read=memory` takes the fallback on purpose, to test it.
  if (params.get("read") !== "memory" && await slicesWork(file)) return slicedReader(file);
  // A package (a PS4 base is over 20 GB) does not fit in memory at all.
  if (/\.(pkg|vpk)$/i.test(file.name)) {
    throw new Error(`${file.name} is read a piece at a time, which this browser refused. Try another browser.`);
  }
  // Today's fallback: the whole file in memory, which wasm32 caps.
  console.warn("reading the whole image into memory instead of in slices");
  say(`Reading ${file.name} (${(file.size / 1e6).toFixed(0)} MB)...`);
  return new Uint8Array(await file.arrayBuffer());
}

// Whether this browser can run the game at all, told at once and not after a
// disc has been picked (WebGPU, and the cross-origin isolation the module's
// shared memory needs: docs/tools/web.md, "Troubleshooting").
const blocked = preflight();
if (blocked) {
  window.oagReport(blocked, `navigator.gpu: ${navigator.gpu ? "present" : "absent"}\n`
    + `crossOriginIsolated: ${window.crossOriginIsolated}\n`
    + `SharedArrayBuffer: ${typeof SharedArrayBuffer}`);
}

// A failure of the start-up path, shown as the page's one report. The module
// tags its own refusals (a disc it cannot read); a browser's are told apart by
// name.
function fail(error, started) {
  window.oagReport(kindOfFailure(error), failureText(error), undefined, { reload: started });
}

const KEY_WORDS = {
  malformed: "That is not a disc key. A key is a 16-byte .dkey file, or 32 hex digits (0-9, a-f).",
  wrong: "That key does not open this disc. It has to be the key for this exact disc.",
  missing: "This disc image is encrypted. Add its key (a .dkey file, or its 32 hex digits) to go on.",
};

// Hands the module the files it does not have yet, asks it which one to open
// (`pick`), whether that one needs a key and whether `key` is it, and boots or
// shows what is missing.
async function stage(images, key, already) {
  if (booted || blocked) return;
  try {
    await init();
    for (const file of images) {
      // The module mounts a file once; an in-memory copy is never made twice
      // (docs/tools/web.md).
      if (mounted.get(file.name) === file) continue;
      mount(file.name, await makeImage(file));
      mounted.set(file.name, file);
    }
    const name = already?.name ?? pick(images.map((file) => file.name));
    const file = mounted.get(name);
    window.oagImageName(name);
    staged = { images, name };
    let supplied = key;
    let stored = false;
    let result = inspect(name, supplied ?? undefined);
    // A remembered key, found by the disc's serial and not its file name.
    if (result.state === "missing" && result.serial) {
      const remembered = storedKey(result.serial);
      if (remembered) {
        const again = inspect(name, remembered);
        if (again.state === "ready") {
          result = again;
          supplied = remembered;
          stored = true;
        } else {
          // Stale: it no longer opens the disc it was saved for.
          try { localStorage.removeItem(KEY_PREFIX + result.serial); } catch { /* nothing kept */ }
          renderSaved();
        }
      }
    }
    if (result.state !== "ready") {
      keybox.hidden = false;
      keyHex.value = "";
      say(supplied && result.state !== "missing" ? KEY_WORDS[result.state] : KEY_WORDS.missing);
      if (supplied && result.state !== "missing") heldKey = null;
      (supplied ? keyHex : keyFileInput).focus();
      return;
    }
    keybox.hidden = true;
    heldKey = null;
    if (result.keyHex && !stored && result.serial && keyRemember.checked) {
      saveKey(result.serial, result.keyHex);
    }
    if (!await prepareImage(name)) return;
    await boot(file, supplied);
  } catch (error) {
    say("");
    fail(error);
  }
}

// A compressed `.vpk` needs one pass over its archives before the game starts
// (docs/tools/web.md, "Packages"): a seek index, built on a worker, which this
// browser keeps so the next visit skips the pass. Resolves to false when the
// player cancelled.
const INDEX_DB = "oag-web-index", INDEX_STORE = "indexes";
const cancelPrepare = document.getElementById("cancel-prepare");

async function indexStore(mode, use) {
  const db = await new Promise((resolve, reject) => {
    const request = indexedDB.open(INDEX_DB, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(INDEX_STORE);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
  return new Promise((resolve, reject) => {
    const transaction = db.transaction(INDEX_STORE, mode);
    const request = use(transaction.objectStore(INDEX_STORE));
    transaction.oncomplete = () => resolve(request?.result);
    transaction.onerror = transaction.onabort = () => reject(transaction.error);
  });
}

// Saved indexes only save time, so a browser that keeps none still plays.
async function savedIndexes(keys) {
  try {
    for (const key of keys) {
      const bytes = await indexStore("readonly", (store) => store.get(key));
      if (bytes) glueExports.import_index(key, bytes);
    }
  } catch (error) {
    console.warn("saved indexes unavailable:", error);
  }
}

async function saveIndexes(keys) {
  try {
    for (const key of keys) {
      const bytes = glueExports.export_index(key);
      if (!bytes) continue;
      // Indexes an earlier version of the same file left behind.
      const folder = key.slice(0, key.lastIndexOf("/") + 1);
      const stale = (await indexStore("readonly", (store) => store.getAllKeys()))
        .filter((other) => other.startsWith(folder) && !keys.includes(other));
      await indexStore("readwrite", (store) => {
        for (const other of stale) store.delete(other);
        return store.put(bytes, key);
      });
    }
  } catch (error) {
    console.warn("the index could not be saved; the next visit builds it again:", error);
  }
}

async function prepareImage(name) {
  const keys = glueExports.index_keys(name);
  if (!keys.length) return true;
  await savedIndexes(keys);
  if (!glueExports.prepare(name)) {
    console.log(`prepare: ${keys.length} index(es) already held`);
    return true;
  }
  const began = performance.now();
  let cancelled = false;
  cancelPrepare.onclick = () => { cancelled = true; glueExports.prepare_cancel(); };
  cancelPrepare.hidden = false;
  try {
    for (;;) {
      const percent = glueExports.prepare_poll();
      if (percent === undefined) break;
      say(`Preparing this compressed package once: ${percent}%`);
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  } catch (error) {
    if (!cancelled) throw error;
    say("Cancelled. Choose the files again to restart.");
    staged = null;
    return false;
  } finally {
    cancelPrepare.hidden = true;
  }
  say("");
  console.log(`prepare: built in ${((performance.now() - began) / 1000).toFixed(1)} s`);
  await saveIndexes(keys);
  return true;
}

// The official mods (docs/tools/web.md, "Official mods"): one zip each beside the
// module, named by mods/index.json. The module keeps them for the page's life, so
// they are handed over once. One that will not fetch is left out, and says so.
async function fetchMods() {
  const base = new URL("mods/", GLUE);
  const get = async (name) => {
    const response = await fetch(new URL(name, base));
    if (!response.ok) throw new Error(`${name}: status ${response.status}`);
    return response;
  };
  let names;
  try {
    names = await (await get("index.json")).json();
  } catch (error) {
    console.warn("official mods unavailable:", error);
    return;
  }
  const fetched = await Promise.allSettled(
    names.map(async (name) => new Uint8Array(await (await get(name)).arrayBuffer())),
  );
  fetched.forEach((result, i) => {
    if (result.status === "fulfilled") addMod(names[i], result.value);
    else console.warn(`official mod ${names[i]} unavailable:`, result.reason);
  });
}
let modsAdded = null;

let booted = false;
async function boot(file, key) {
  if (booted) return;
  booted = true;
  try {
    say("Starting...");
    await init();
    await (modsAdded ??= fetchMods());
    picker.hidden = true;
    canvas.focus();
    // `?log=debug` (or `trace`) widens what reaches the console.
    const log = new URLSearchParams(location.search).get("log") ?? undefined;
    await start(file.name, log, key ?? undefined);
  } catch (error) {
    booted = false;
    picker.hidden = false;
    say("");
    // `start` has run the module's GPU set-up: the page starts over to try again.
    fail(error, true);
  }
}

fileInput.addEventListener("change", () => {
  const files = [...(fileInput.files ?? [])];
  fileInput.value = "";
  if (files.length) receive(files);
});

keyFileInput.addEventListener("change", async () => {
  const file = keyFileInput.files?.[0];
  keyFileInput.value = "";
  if (file) await receive([file]);
});

async function useTypedKey() {
  const text = keyHex.value;
  keyHex.value = "";
  if (!text.trim()) {
    say("Type or paste the key's 32 hex digits first.");
    return;
  }
  heldKey = hexBytes(text);
  if (staged) await stage(staged.images, heldKey, staged);
  else say("Key received. Now choose the disc image it belongs to.");
}
keyGo.addEventListener("click", useTypedKey);
keyHex.addEventListener("keydown", (event) => {
  if (event.key === "Enter") useTypedKey();
});

// Dropping files anywhere on the page. `dragenter`/`dragleave` pair up per
// child element, so a counter keeps the highlight steady.
let dragDepth = 0;
const hasFiles = (event) => [...(event.dataTransfer?.types ?? [])].includes("Files");
window.addEventListener("dragenter", (event) => {
  if (!hasFiles(event)) return;
  event.preventDefault();
  dragDepth++;
  document.body.classList.add("dragging");
});
window.addEventListener("dragleave", () => {
  dragDepth = Math.max(0, dragDepth - 1);
  if (dragDepth === 0) document.body.classList.remove("dragging");
});
window.addEventListener("dragover", (event) => {
  // Without this the browser opens the dropped file in the tab.
  if (hasFiles(event)) event.preventDefault();
});
window.addEventListener("drop", (event) => {
  if (!hasFiles(event)) return;
  event.preventDefault();
  dragDepth = 0;
  document.body.classList.remove("dragging");
  receive([...event.dataTransfer.files]);
});

renderSaved();

if (canRemember) {
  openHandle.hidden = false;
  openHandle.addEventListener("click", async () => {
    try {
      const handles = await window.showOpenFilePicker({
        multiple: true,
        types: [{ description: "Disc image or package",
          accept: { "application/octet-stream": [".chd", ".iso", ".vpk", ".pkg"] } }],
      });
      await remembered(handles).catch(() => {});
      receive(await Promise.all(handles.map((handle) => handle.getFile())));
    } catch (error) {
      if (error.name !== "AbortError") say(`${error}`);
    }
  });
  remembered().then((stored) => {
    // What is stored is a list of handles, or a single one.
    const handles = Array.isArray(stored) ? stored : stored ? [stored] : [];
    if (!handles.length) return;
    resume.textContent = `Play ${handles.map((handle) => handle.name).join(" + ")} again`;
    resume.hidden = false;
    resume.addEventListener("click", async () => {
      // A remembered handle needs the player's say-so again after a reload.
      for (const handle of handles) {
        if ((await handle.queryPermission()) !== "granted"
          && (await handle.requestPermission()) !== "granted") {
          say("Permission to read the remembered image was not given.");
          return;
        }
      }
      receive(await Promise.all(handles.map((handle) => handle.getFile())));
    });
  }).catch(() => {});
}

// For a test harness, which hands Files in without the dialog or a real drop.
window.oagBoot = (...files) => receive(files);
