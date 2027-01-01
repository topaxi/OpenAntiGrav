// The console converter, as a page drives it: a module worker speaking protocol 1
// (docs/tools/web-converter.md, "The page and the worker"). One run per worker: the page
// starts it, sends one message, and stops it by terminating it. The module's oag_ imports are
// the globals below.

import "./avcodec.js";
import init, { choices, convert } from "./pkg/n3ds_web.js";

// The steps in the order the converter runs them, and each one's words.
const STEPS = {
  Read: ["Read your disc", (s) => `Reading ${s.name}`],
  Disc: ["Save the race data", (s) => `Saving file ${s.at} of ${s.total}`],
  Plans: ["Prepare the opponents", (s) => `Opponents on ${s.name} (${s.at} of ${s.total})`],
  Circuits: ["Build the circuits", (s) => `Circuit ${s.at} of ${s.total}: ${s.name}`],
  Ships: ["Build the ships", (s) => `Ship part ${s.at} of ${s.total}: ${s.name}`],
  Models: ["Build the weapons and effects", (s) => `Part ${s.at} of ${s.total}`],
  Menu: ["Write the menu text", (s) => `Menu text ${s.at} of ${s.total}`],
  Music: ["Convert the music", (s) => `Converting ${s.name} (${s.at} of ${s.total})`],
  Voices: ["Convert the voice-overs", (s) => `Converting ${s.name} (${s.at} of ${s.total})`],
};

// What the whole game takes on the card: the command line converter's folders, rounded up.
const GAMES = {
  pulse: { game: "Wipeout Pulse", bytes: 580e6 },
  pure: { game: "Wipeout Pure", bytes: 330e6 },
};
const WRONG_IMAGE = "This file is not a disc image the converter knows. Pick your own Wipeout Pulse or Wipeout Pure PSP disc image (.iso or .chd).";

let disc = null;
const reader = new FileReaderSync();

// The conversion never yields, so what a slice of the file costs is not handed back before
// it ends. Pieces are read once and kept while they stay in use, newest last.
const PIECE = 1 << 20;
const KEPT = 224;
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
  const [, say] = STEPS[stage];
  const text = say({ name, at: Math.min(done + 1, total), total });
  self.postMessage({ type: "progress", step: stage, fraction, text });
  return true;
};
self.oag_line = (text) => self.postMessage({ type: "line", text });
self.oag_panic = (text) => self.postMessage({ type: "failed", message: text });

const ready = init();

// What the disc is, or a refusal the player can read.
function probe() {
  let title;
  try {
    title = choices().split("\n").find((line) => line.startsWith("title\t"))?.split("\t")[1];
  } catch (error) {
    throw new Error(`${WRONG_IMAGE} (${error.message ?? error})`);
  }
  const folder = /pure/i.test(title) ? "pure" : /pulse/i.test(title) ? "pulse" : null;
  if (!folder) throw new Error(WRONG_IMAGE);
  const steps = Object.entries(STEPS).map(([id, [label]]) => ({ id, label }));
  self.postMessage({ type: "disc", folder, ...GAMES[folder], steps });
}

self.onmessage = async ({ data }) => {
  try {
    await ready;
    disc = data.disc;
    pieces.clear();
    if (data.type === "probe") {
      probe();
    } else if (data.type === "convert") {
      // `only` is for the test: the whole disc otherwise.
      const { circuits = "all", teams = "all", classes = "all" } = data.only ?? {};
      convert(circuits, teams, classes);
      self.postMessage({ type: "done" });
    } else {
      throw new Error(`the converter does not know the message "${data.type}"`);
    }
  } catch (error) {
    self.postMessage({ type: "failed", message: String(error && error.message ? error.message : error) });
  }
};
