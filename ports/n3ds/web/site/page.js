import { Zip } from "./zip.js";

const $ = (id) => document.getElementById(id);

// The stages in the order the converter runs them, and each one's words.
const STAGES = {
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
const WRONG_IMAGE = "This file is not a disc image the converter knows. Pick your own Wipeout Pulse or Wipeout Pure PSP disc image (.iso or .chd).";
const canPickFolder = "showDirectoryPicker" in window;

let worker = null;
let disc = null;
let game = null;
let lists = null;
let job = null;
const channels = {};

function channel() {
  return document.querySelector('input[name="channel"]:checked').value;
}

async function loadChannels() {
  for (const name of ["release", "nightly"]) {
    const input = document.querySelector(`input[value="${name}"]`);
    try {
      const response = await fetch(`${name}/info.json`, { cache: "no-store" });
      if (!response.ok) throw new Error(response.status);
      channels[name] = await response.json();
      $(`${name}-note`).textContent = `${channels[name].build}, data format ${channels[name].dataVersion}`;
    } catch {
      input.disabled = true;
      $(`${name}-note`).textContent = "not available yet";
    }
  }
  const usable = ["release", "nightly"].find((name) => channels[name]);
  if (usable) document.querySelector(`input[value="${usable}"]`).checked = true;
  showVersion();
}

function showVersion() {
  const info = channels[channel()];
  $("program").hidden = !info?.program;
  $("program").href = info?.program ?? "";
  $("version-note").textContent = info
    ? `This converter writes data format "${info.dataVersion}". If your 3DS says "The game data in ... is ..., this program reads ... Convert your disc again.", pick the converter that writes the format named after "this program reads".`
    : "No converter is available on this page yet.";
}

function newWorker() {
  worker?.terminate();
  worker = new Worker(`${channel()}/worker.js`, { type: "module" });
  worker.onerror = (event) => failed(event.message || "The converter stopped working.");
  return worker;
}

function reset() {
  lists = null;
  for (const id of ["choose", "save", "run", "result"]) $(id).hidden = true;
  $("pick").hidden = false;
  $("channel").disabled = false;
}

function pick(file) {
  if (!file || job) return;
  disc = file;
  reset();
  $("pick-status").textContent = `Reading ${file.name} ...`;
  $("pick-status").classList.remove("failed");
  const reading = newWorker();
  reading.onmessage = ({ data }) => {
    if (data.type === "choices") {
      offer(data.text);
    } else if (data.type === "failed") {
      $("pick-status").textContent = `${WRONG_IMAGE} (${data.message})`;
      $("pick-status").classList.add("failed");
    }
  };
  reading.postMessage({ type: "choices", disc: file });
}

function offer(text) {
  lists = { title: "", circuit: [], zone: [], team: [], class: [] };
  for (const line of text.split("\n")) {
    const [kind, id, label] = line.split("\t");
    if (kind === "title") lists.title = id;
    else if (lists[kind]) lists[kind].push({ id, label: label || id });
  }
  game = /pure/i.test(lists.title) ? "pure" : /pulse/i.test(lists.title) ? "pulse" : null;
  if (!game) {
    $("pick-status").textContent = WRONG_IMAGE;
    $("pick-status").classList.add("failed");
    return;
  }
  $("pick-status").textContent = `Found ${lists.title} on your disc.`;
  // Zone circuits that are also race circuits come with them.
  const race = new Set(lists.circuit.map((item) => item.id));
  const zones = lists.zone.filter((item) => !race.has(item.id));
  const groups = [["circuit", "Circuits", lists.circuit], ["zone", "Zone circuits", zones],
    ["team", "Teams", lists.team], ["class", "Speed classes", lists.class]];
  $("groups").replaceChildren(...groups.filter(([, , items]) => items.length).map(group));
  targets();
  $("choose").hidden = false;
  $("save").hidden = false;
  checkChoices();
}

function group([kind, title, items]) {
  const box = document.createElement("fieldset");
  box.className = "group";
  box.dataset.kind = kind;
  const legend = document.createElement("legend");
  legend.textContent = title;
  const list = document.createElement("div");
  list.className = "items";
  for (const item of items) {
    const label = document.createElement("label");
    const input = document.createElement("input");
    input.type = "checkbox";
    input.value = item.id;
    input.checked = true;
    input.onchange = checkChoices;
    label.append(input, item.label);
    list.append(label);
  }
  box.append(legend);
  for (const [word, checked] of [["All", true], ["None", false]]) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = word;
    button.setAttribute("aria-label", `${word}: ${title}`);
    button.onclick = () => {
      list.querySelectorAll("input").forEach((input) => (input.checked = checked));
      checkChoices();
    };
    box.append(button, " ");
  }
  box.append(list);
  return box;
}

function chosen(kind) {
  return [...document.querySelectorAll(`[data-kind="${kind}"] input:checked`)].map((input) => input.value);
}

function checkChoices() {
  const missing = ["circuit", "team", "class"].find((kind) => !chosen(kind).length);
  $("start").disabled = Boolean(missing);
  $("save-hint").textContent = missing ? "Tick at least one circuit, one team and one speed class." : "";
}

function targets() {
  const options = [];
  if (canPickFolder) options.push(["folder", "Write straight to a folder, for example your SD card"]);
  options.push(["zip", "Download a ZIP, then unpack it onto your SD card"]);
  $("targets").replaceChildren(...options.map(([value, words], index) => {
    const label = document.createElement("label");
    const input = document.createElement("input");
    input.type = "radio";
    input.name = "target";
    input.value = value;
    input.checked = index === 0;
    label.append(input, words);
    return label;
  }));
}

function escapeName(name) {
  return name.split("/").filter(Boolean);
}

// The folder the picked one stands for: `oag-n3ds/<game>/` on the card.
async function folderTarget() {
  const picked = await window.showDirectoryPicker({ mode: "readwrite" });
  const root = picked.name.toLowerCase() === "oag-n3ds"
    ? picked
    : await picked.getDirectoryHandle("oag-n3ds", { create: true });
  const data = await root.getDirectoryHandle(game, { create: true });
  const folder = async (parts) => {
    let at = data;
    for (const part of parts) at = await at.getDirectoryHandle(part, { create: true });
    return at;
  };
  return {
    where: `${picked.name === "oag-n3ds" ? "" : `${picked.name}/oag-n3ds/`}${game}`,
    folder: (path) => folder(escapeName(path)),
    async write(path, bytes) {
      const parts = escapeName(path);
      const name = parts.pop();
      const file = await (await folder(parts)).getFileHandle(name, { create: true });
      const stream = await file.createWritable();
      await stream.write(bytes);
      await stream.close();
    },
    async remove(path) {
      const parts = escapeName(path);
      const name = parts.pop();
      try {
        await (await folder(parts)).removeEntry(name);
      } catch (error) {
        if (error.name !== "NotFoundError") throw error;
      }
    },
    async finish() {},
  };
}

function zipTarget() {
  const zip = new Zip();
  const root = `oag-n3ds/${game}/`;
  zip.add("oag-n3ds/");
  zip.add(root);
  const above = (path) => {
    const parts = escapeName(path);
    for (let n = 1; n < parts.length; n++) zip.add(`${root}${parts.slice(0, n).join("/")}/`);
  };
  return {
    where: null,
    async folder(path) {
      above(`${path}/x`);
    },
    async write(path, bytes) {
      above(path);
      zip.add(root + path, bytes);
    },
    async remove() {},
    async finish() {
      return zip.blob();
    },
  };
}

function words(step) {
  const [, say] = STAGES[step.stage];
  return say({ name: step.name, at: Math.min(step.done + 1, step.total), total: step.total });
}

function duration(seconds) {
  if (seconds < 60) return "less than a minute";
  if (seconds < 100) return "about a minute";
  return `about ${Math.round(seconds / 60)} minutes`;
}

// Time left from this machine's own pace, shown once three readings in a row agree.
function timeLeft(fraction) {
  const elapsed = (performance.now() - job.started) / 1000;
  if (elapsed < 30 || fraction < 0.1 || performance.now() - job.paced < 5000) return;
  job.paced = performance.now();
  job.readings = [...job.readings, (elapsed * (1 - fraction)) / fraction].slice(-3);
  const low = Math.min(...job.readings);
  const high = Math.max(...job.readings);
  const steady = job.readings.length === 3 && high - low <= 0.2 * high;
  $("left").textContent = steady ? `- ${duration(job.readings[2])} left` : "- working out the time left";
}

function show(step) {
  // 100 % waits for the last file to be written.
  const fraction = Math.min(step.fraction, 0.999);
  const percent = Math.floor(fraction * 100);
  $("fill").style.width = `${fraction * 100}%`;
  $("bar").setAttribute("aria-valuenow", percent);
  $("bar").setAttribute("aria-valuetext", `${percent} %, ${words(step)}`);
  $("percent").textContent = `${percent} %`;
  $("now").textContent = words(step);
  document.title = `${percent} % - converting`;
  if (step.stage !== job.stage) {
    job.stage = step.stage;
    const names = Object.keys(STAGES);
    const at = names.indexOf(step.stage);
    [...$("stages").children].forEach((li, n) => (li.className = n < at ? "done" : n === at ? "now" : ""));
    $("live").textContent = STAGES[step.stage][0];
  }
  timeLeft(fraction);
}

async function wake() {
  try {
    job.lock = await navigator.wakeLock?.request("screen");
  } catch {
    // A browser that refuses lets the screen sleep.
  }
}

async function start() {
  const target = document.querySelector('input[name="target"]:checked').value;
  let out;
  try {
    out = target === "folder" ? await folderTarget() : zipTarget();
  } catch (error) {
    if (error.name !== "AbortError") $("save-hint").textContent = `That folder cannot be used: ${error.message}`;
    return;
  }
  const zones = chosen("zone");
  job = { out, started: performance.now(), paced: 0, readings: [], stage: "", queue: Promise.resolve(), over: false };
  $("channel").disabled = true;
  for (const id of ["pick", "choose", "save", "result"]) $(id).hidden = true;
  $("run").hidden = false;
  $("run").classList.add("running");
  $("stages").replaceChildren(...Object.values(STAGES).map(([name]) => Object.assign(document.createElement("li"), { textContent: name })));
  $("fill").style.width = "0%";
  $("percent").textContent = "0 %";
  $("left").textContent = "- working out the time left";
  $("now").textContent = "Starting";
  job.clock = setInterval(() => {
    const s = Math.floor((performance.now() - job.started) / 1000);
    $("elapsed").textContent = `Running for ${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }, 1000);
  wake();

  const current = job;
  const converting = newWorker();
  // Files are written one after another, in the order the converter made them.
  const then = (work) => {
    current.queue = current.queue.then(() => (current.over ? null : work())).catch((error) => failed(describe(error), current));
  };
  converting.onmessage = ({ data }) => {
    if (current !== job) return;
    if (data.type === "step") show(data);
    else if (data.type === "write") then(() => current.out.write(data.path, data.bytes));
    else if (data.type === "folder") then(() => current.out.folder(data.path));
    else if (data.type === "remove") then(() => current.out.remove(data.path));
    else if (data.type === "done") then(() => finished(current));
    else if (data.type === "failed") failed(data.message, current);
  };
  converting.postMessage({
    type: "convert",
    disc,
    circuits: [...chosen("circuit"), ...zones].join(","),
    teams: chosen("team").join(","),
    classes: chosen("class").join(","),
  });
}

function describe(error) {
  if (error.name === "QuotaExceededError") return "There is not enough free space on the card or disk. Free some space, then convert again.";
  if (error.name === "NotAllowedError" || error.name === "NotFoundError" || error.name === "InvalidStateError") {
    return `The folder could not be written. Check that the card is still plugged in, then convert again. (${error.message})`;
  }
  return error.message || String(error);
}

function end(title, text) {
  clearInterval(job.clock);
  job.lock?.release();
  job.over = true;
  worker?.terminate();
  job = null;
  $("run").classList.remove("running");
  $("run").hidden = true;
  $("channel").disabled = false;
  $("result").hidden = false;
  $("result-title").textContent = title;
  $("result-text").textContent = text;
  $("live").textContent = title;
  $("download").hidden = true;
  $("result-title").focus?.();
}

async function finished(current) {
  const blob = await current.out.finish();
  const minutes = Math.max(1, Math.round((performance.now() - current.started) / 60000));
  $("fill").style.width = "100%";
  $("bar").setAttribute("aria-valuenow", 100);
  document.title = "Done - converted";
  const other = " For the other game, convert its disc the same way. Both can be on the card together.";
  end("Done", (blob
    ? `Your ZIP is ready (${Math.round(blob.size / 1e6)} MB, ${minutes} min). Unpack it onto the top folder of your SD card. You then have oag-n3ds/${game}/ there.`
    : `The data is in ${current.out.where} (${minutes} min). Eject the card safely before you take it out.`) + other);
  if (blob) {
    const link = $("download");
    link.href = URL.createObjectURL(blob);
    link.download = `oag-n3ds-${game}.zip`;
    link.hidden = false;
    link.click();
  }
}

function failed(message, current = job) {
  if (!job || current !== job) {
    $("pick-status").textContent = message;
    $("pick-status").classList.add("failed");
    return;
  }
  const step = job.stage ? STAGES[job.stage][0] : "Starting";
  document.title = "Failed - not converted";
  end("The conversion failed",
    `It stopped at "${step}": ${message} The folder is not complete, and the 3DS will not use it. Convert again.`);
  $("result-title").className = "failed";
}

function cancel() {
  document.title = "Cancelled";
  end("Cancelled", "The folder is not complete, and the 3DS will not use it. Convert again when you want it.");
}

$("disc").onchange = (event) => pick(event.target.files[0]);
$("drop").onkeydown = (event) => {
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    $("disc").click();
  }
};
for (const type of ["dragenter", "dragover", "dragleave", "drop"]) {
  addEventListener(type, (event) => {
    event.preventDefault();
    $("drop").classList.toggle("over", type === "dragenter" || type === "dragover");
    if (type === "drop") pick(event.dataTransfer.files[0]);
  });
}
$("channel").onchange = () => {
  showVersion();
  if (disc) pick(disc);
};
$("start").onclick = start;
$("cancel").onclick = cancel;
$("again").onclick = () => {
  document.title = "Convert your disc for the 3DS";
  $("result-title").className = "";
  reset();
  if (disc) pick(disc);
};
addEventListener("beforeunload", (event) => {
  if (job) event.preventDefault();
});
document.addEventListener("visibilitychange", () => {
  if (job && document.visibilityState === "visible") wake();
});
loadChannels();
