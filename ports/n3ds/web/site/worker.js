// One conversion per worker: the page starts it, hands it the picked file, and stops it by
// terminating it. The module's oag_ imports are the globals below.

import "./avcodec.js";
import init, { choices, convert, data_version } from "./pkg/n3ds_web.js";

let disc = null;
const reader = new FileReaderSync();

// The conversion never yields, so what a slice of the file costs is not handed back before
// it ends. Pieces are read once and kept while they stay in use, newest last.
const PIECE = 1 << 20;
const KEPT = 192;
const pieces = new Map();

function piece(index) {
  let bytes = pieces.get(index);
  if (bytes) pieces.delete(index);
  else {
    bytes = new Uint8Array(reader.readAsArrayBuffer(disc.slice(index * PIECE, (index + 1) * PIECE)));
    if (pieces.size >= KEPT) pieces.delete(pieces.keys().next().value);
  }
  pieces.set(index, bytes);
  return bytes;
}

self.oag_size = () => disc.size;
self.oag_read = (offset, into) => {
  let read = 0;
  while (read < into.length && offset + read < disc.size) {
    const at = offset + read;
    const from = at % PIECE;
    const part = piece(Math.floor(at / PIECE)).subarray(from, from + into.length - read);
    into.set(part, read);
    read += part.length;
  }
  return read;
};
self.oag_write = (path, bytes) => {
  const copy = new Uint8Array(bytes);
  self.postMessage({ type: "write", path, bytes: copy }, [copy.buffer]);
};
self.oag_remove = (path) => self.postMessage({ type: "remove", path });
self.oag_folder = (path) => self.postMessage({ type: "folder", path });
self.oag_step = (stage, done, total, name, fraction) => {
  self.postMessage({ type: "step", stage, done, total, name, fraction });
  return true;
};
self.oag_line = (text) => self.postMessage({ type: "line", text });
self.oag_panic = (text) => self.postMessage({ type: "failed", message: text });

const ready = init();

self.onmessage = async ({ data }) => {
  try {
    await ready;
    disc = data.disc;
    pieces.clear();
    if (data.type === "choices") {
      self.postMessage({ type: "choices", text: choices(), version: data_version() });
    } else {
      convert(data.circuits, data.teams, data.classes);
      self.postMessage({ type: "done" });
    }
  } catch (error) {
    self.postMessage({ type: "failed", message: String(error && error.message ? error.message : error) });
  }
};
