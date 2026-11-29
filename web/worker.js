// One thread of the game: the module's own code on the page's shared memory,
// running the closure `id` names (`oag_thread::web`). Started by
// `oagSpawnWorker` in main.js. See docs/tools/web.md, "Threads".
// The stack a worker runs on, as large as the page's (`stack_size` in
// scripts/build-web.sh) and not wasm-bindgen's default: an overflow on a worker
// corrupts memory without trapping. See docs/tools/web.md, "The page's stack".
const STACK_BYTES = 8 * 1024 * 1024;

self.onmessage = async ({ data: { glue, module, memory, id, files } }) => {
  // The disc readers for this thread, by file name: FileReaderSync, which a
  // worker may use and which hands back the bytes as they are (web/image.rs
  // reads them). `Object.create(null)`: a file may be called `__proto__`.
  self.oagImageReaders = Object.create(null);
  for (const file of files ?? []) {
    self.oagImageReaders[file.name] = {
      size: file.size,
      read(offset, length) {
        try {
          return new Uint8Array(new FileReaderSync().readAsArrayBuffer(file.slice(offset, offset + length)));
        } catch (error) {
          self.oagFatal("disc-unreadable", `read of ${length} bytes at ${offset}: ${error}`);
          throw error;
        }
      },
    };
  }
  // A panic here has no page to draw on: hand it to the page's `oagFatal`
  // (fault.js), which also ends every other thread.
  self.oagFatal = (kind, detail) => postMessage({ fatal: { kind, detail } });
  let exports, glueModule;
  try {
    // This thread's own libavcodec bridge: music decodes on a worker, and a
    // realm's decoder module serves that realm alone (avcodec.js).
    await import("./avcodec.js");
    glueModule = await import(glue);
    exports = await glueModule.default({
      module_or_path: module, memory, thread_stack_size: STACK_BYTES });
    glueModule.oag_worker_entry(id);
  } catch (error) {
    // A trap or a failed start-up on a worker: an async handler's rejection
    // reaches nobody otherwise.
    self.oagFatal("trap", `${error?.name}: ${error?.message}\n${error?.stack ?? ""}`);
    close();
    return;
  }
  // Hands this thread's stack and TLS block back to the shared memory, which
  // never shrinks: without it every race load would leak them.
  exports.__wbindgen_thread_destroy();
  close();
};
