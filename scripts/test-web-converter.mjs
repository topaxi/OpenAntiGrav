#!/usr/bin/env node
// Drives the website's converter page in headless Chromium (docs/tools/web-converter.md,
// "Test"). The page is the website's build, served by `wrangler pages dev` so that its
// middleware fetches the converter from a second local port, as it does from the asset bucket.
//
//   node scripts/test-web-converter.mjs --website CHECKOUT --payload target/convert-3ds \
//     --image DISC --work DIR [--expect CLI_OUTDIR] [--circuits a,b|all] [--teams a|all]
//     [--classes a|all] [--shots DIR] [--only folder]
//     [--second DISC2 --second-circuits a --second-teams a]
//
// CHECKOUT is built already (`npm run build`). Converts through the folder target (a folder of
// the browser's own file system stands in for the card) and through the ZIP, compares both with
// the command line's folder when --expect is given, cancels a run, tries to leave the page mid
// run, and feeds the page a file that is no disc, a missing and an unknown converter. The bar
// must only rise and reach 100 % with the result. The whole disc is what the page converts; the
// test keeps a small set through `window.oagOnly`. --shots writes screenshots at both widths.
// --second converts another game's disc into the same card and checks the first stays
// untouched, in the folder and the ZIP way. --only folder or --only zip runs that conversion alone (the whole disc with
// --circuits all --teams all --classes all).
// Each conversion leaves its steps with their times in DIR/timeline-NAME.json and prints the
// browser's peak memory.

import { spawn, execFileSync } from "node:child_process";
import { createServer } from "node:http";
import { readFileSync, readdirSync, statSync, mkdirSync, rmSync, writeFileSync, createReadStream } from "node:fs";
import { join, resolve, extname } from "node:path";
import { createHash } from "node:crypto";

const args = new Map();
for (let i = 2; i < process.argv.length; i += 2) args.set(process.argv[i].slice(2), process.argv[i + 1]);
const need = (name) => {
  if (!args.has(name)) throw new Error(`--${name} is needed`);
  return args.get(name);
};
const website = resolve(need("website"));
const payload = resolve(need("payload"));
const image = resolve(need("image"));
const work = resolve(need("work"));
const shots = args.has("shots") ? resolve(args.get("shots")) : null;
const list = (name, fallback) => args.get(name) ?? fallback;
const choice = {
  circuits: list("circuits", "16_Track"),
  teams: list("teams", "Assegai"),
  classes: list("classes", "VENOM"),
};
const WIDTHS = { desktop: [1100, 900], phone: [390, 844] };

const types = { ".js": "text/javascript", ".wasm": "application/wasm", ".json": "application/json" };
// What the payload server answers instead of the file, per path: `null` is a missing file.
const faults = new Map();
const server = createServer((request, response) => {
  const path = decodeURIComponent(new URL(request.url, "http://x").pathname).replace(/^\/convert-3ds\//, "");
  if (faults.has(path)) {
    const body = faults.get(path);
    response.writeHead(body === null ? 404 : 200, { "content-type": "application/json" }).end(body ?? "");
    return;
  }
  const file = join(payload, path);
  try {
    statSync(file);
  } catch {
    response.writeHead(404).end();
    return;
  }
  response.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" });
  createReadStream(file).pipe(response);
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));

const PORT = 8788;
const wrangler = spawn(process.env.WRANGLER ?? "wrangler", [
  "pages", "dev", "dist", "--port", String(PORT), "--ip", "127.0.0.1",
  "--binding", `CONVERT_ORIGIN=http://127.0.0.1:${server.address().port}`,
], { cwd: website, detached: true, stdio: ["ignore", "pipe", "pipe"], env: { ...process.env, WRANGLER_SEND_METRICS: "false", CI: "true" } });
let wranglerSaid = "";
wrangler.stdout.on("data", (chunk) => (wranglerSaid += chunk));
wrangler.stderr.on("data", (chunk) => (wranglerSaid += chunk));
const endWrangler = () => { try { process.kill(-wrangler.pid); } catch {} };
process.on("exit", endWrangler);
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => process.exit(1));
const origin = `http://127.0.0.1:${PORT}/`;
for (let n = 0; ; n++) {
  if (wrangler.exitCode !== null || n > 300) throw new Error(`wrangler did not start: ${wranglerSaid}`);
  try {
    if ((await fetch(`${origin}convert/3ds/`)).ok) break;
  } catch {}
  await new Promise((done) => setTimeout(done, 200));
}

for (const dir of ["profile", "downloads", "card", "zip"]) rmSync(join(work, dir), { recursive: true, force: true });
mkdirSync(join(work, "downloads"), { recursive: true });
if (shots) mkdirSync(shots, { recursive: true });

const env = { ...process.env };
delete env.DISPLAY;
delete env.WAYLAND_DISPLAY;
const chromium = spawn(process.env.CHROMIUM ?? "chromium", [
  "--headless=new", "--disable-gpu", "--mute-audio", "--no-first-run",
  `--user-data-dir=${join(work, "profile")}`, "--remote-debugging-port=0", "about:blank",
], { env, stdio: ["ignore", "ignore", "pipe"] });
process.on("exit", () => chromium.kill());
const endpoint = await new Promise((done, fail) => {
  let seen = "";
  chromium.stderr.on("data", (chunk) => {
    seen += chunk;
    const found = seen.match(/DevTools listening on (ws:\S+)/);
    if (found) done(found[1]);
  });
  chromium.on("exit", () => fail(new Error(`chromium ended: ${seen}`)));
});

const socket = new WebSocket(endpoint);
await new Promise((done) => (socket.onopen = done));
let sent = 0;
const waiting = new Map();
const errors = [];
const dialogs = [];
socket.onmessage = ({ data }) => {
  const message = JSON.parse(data);
  if (message.method === "Page.javascriptDialogOpening") {
    dialogs.push(message.params.message);
    send("Page.handleJavaScriptDialog", { accept: false }, message.sessionId).catch(() => {});
  }
  if (message.method === "Runtime.exceptionThrown") errors.push(message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text);
  const at = waiting.get(message.id);
  if (!at) return;
  waiting.delete(message.id);
  if (message.error) at.fail(new Error(`${at.method}: ${message.error.message}`));
  else at.done(message.result);
};
const send = (method, params = {}, sessionId) => new Promise((done, fail) => {
  const id = ++sent;
  waiting.set(id, { done, fail, method });
  socket.send(JSON.stringify({ id, method, params, sessionId }));
});

const { targetId } = await send("Target.createTarget", { url: "about:blank" });
const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
const page = (method, params) => send(method, params, sessionId);
await page("Page.enable");
await page("Runtime.enable");
await page("DOM.enable");
await send("Browser.setDownloadBehavior", { behavior: "allow", downloadPath: join(work, "downloads") });

const run = async (expression) => {
  const { result, exceptionDetails } = await page("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
  return result.value;
};
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const until = async (what, expression, seconds = 120) => {
  const end = Date.now() + seconds * 1000;
  while (Date.now() < end) {
    if (await run(expression)) return;
    await sleep(200);
  }
  throw new Error(`timed out waiting for ${what}: ${await run("document.body.innerText")}`);
};
const check = (held, what) => {
  if (!held) throw new Error(`FAILED: ${what}`);
  console.log(`ok: ${what}`);
};

async function shot(name) {
  if (!shots) return;
  for (const [width, [x, y]] of Object.entries(WIDTHS)) {
    await page("Emulation.setDeviceMetricsOverride", { width: x, height: y, deviceScaleFactor: 1, mobile: width === "phone" });
    await sleep(200);
    const { data } = await page("Page.captureScreenshot", { captureBeyondViewport: true });
    writeFileSync(join(shots, `${name}-${width}.png`), Buffer.from(data, "base64"));
  }
  await page("Emulation.clearDeviceMetricsOverride");
}

// The folder target's picker answers with a folder of the browser's own file system, and
// every value the bar takes is kept.
const HOOKS = `
  window.showDirectoryPicker = async () =>
    (await navigator.storage.getDirectory()).getDirectoryHandle("card", { create: true });
  window.bar = [];
  window.timeline = [];
  window.quiet = { longest: 0, during: "", since: 0, text: "" };
  addEventListener("DOMContentLoaded", () => {
    new MutationObserver(() => {
      const now = performance.now();
      const q = window.quiet;
      if (q.since && now - q.since > q.longest) Object.assign(q, { longest: now - q.since, during: q.text });
      Object.assign(q, { since: now, text: document.getElementById("now").textContent });
      const stage = document.querySelector("#stages li.now")?.textContent;
      window.timeline.push([Math.round(now), stage, q.text]);
    }).observe(document.getElementById("now"), { childList: true });
    const at = document.getElementById("bar");
    new MutationObserver(() => window.bar.push(Number(at.getAttribute("aria-valuenow"))))
      .observe(at, { attributes: true, attributeFilter: ["aria-valuenow"] });
  });`;
await page("Page.addScriptToEvaluateOnNewDocument", { source: HOOKS });

async function pick(file) {
  const { root } = await page("DOM.getDocument");
  const { nodeId } = await page("DOM.querySelector", { nodeId: root.nodeId, selector: "#disc" });
  await page("DOM.setFileInputFiles", { files: [file], nodeId });
}

// A file can be picked once the page has found a converter it can run.
const READY = `document.querySelector("#disc")?.disabled === false`;

async function open() {
  await page("Page.navigate", { url: `${origin}convert/3ds/` });
  await until("the converter", READY);
}

async function offer(disc = image, picked = choice) {
  await pick(disc);
  await until("the disc", `!document.querySelector("#save").hidden`);
  await run(`window.oagOnly = ${JSON.stringify(picked)}`);
}

// A real click, which a browser wants before it asks "leave this page?".
async function click(selector) {
  const [x, y] = await run(`(() => {
    const at = document.querySelector(${JSON.stringify(selector)});
    at.scrollIntoView({ block: "center", behavior: "instant" });
    const box = at.getBoundingClientRect();
    return [box.x + box.width / 2, box.y + box.height / 2];
  })()`);
  for (const type of ["mousePressed", "mouseReleased"]) {
    await page("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
  }
}

const target = (value) => run(`document.querySelector('input[name="target"][value="${value}"]').click()`);

// The folder in the browser's file system, as `path -> sha256`.
const CARD = `(async () => {
  const out = {};
  const walk = async (dir, prefix) => {
    for await (const [name, handle] of dir.entries()) {
      if (handle.kind === "directory") { out[prefix + name + "/"] = ""; await walk(handle, prefix + name + "/"); continue; }
      const bytes = await (await handle.getFile()).arrayBuffer();
      const sum = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
      out[prefix + name] = [...sum].map((b) => b.toString(16).padStart(2, "0")).join("");
    }
  };
  try {
    await walk(await (await navigator.storage.getDirectory()).getDirectoryHandle("card"), "");
  } catch (error) {
    if (error.name !== "NotFoundError") throw error;
  }
  return out;
})()`;
const clearCard = () => run(`navigator.storage.getDirectory().then((d) => d.removeEntry("card", { recursive: true })).catch(() => {})`);

function folderOnDisk(dir, prefix = "", out = {}) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const name = prefix + entry.name;
    if (entry.isDirectory()) {
      out[`${name}/`] = "";
      folderOnDisk(join(dir, entry.name), `${name}/`, out);
    } else {
      out[name] = createHash("sha256").update(readFileSync(join(dir, entry.name))).digest("hex");
    }
  }
  return out;
}

// The command line leaves no music cache behind, and audio differs between a wasm decoder and
// a native one (docs/tools/web-converter.md, "What matches the command line").
const sound = (name) => /(^|\/)(music|voice)\/.*\.adp$/.test(name);

function compare(made, expected, what) {
  const names = new Set([...Object.keys(made), ...Object.keys(expected)]);
  const missing = [...names].filter((n) => !(n in made));
  const extra = [...names].filter((n) => !(n in expected));
  const changed = [...names].filter((n) => n in made && n in expected && made[n] !== expected[n]);
  const other = changed.filter((n) => !sound(n));
  console.log(`${what}: ${names.size} entries, ${changed.length - other.length} audio files differ`);
  check(!missing.length && !extra.length && !other.length,
    `${what} matches the command line (missing ${missing.slice(0, 5)}, extra ${extra.slice(0, 5)}, changed ${other.slice(0, 5)})`);
}

// The proportional set size of the browser and everything it started, in KiB.
function browserMemory() {
  const parents = new Map();
  for (const pid of readdirSync("/proc").filter((n) => /^\d+$/.test(n))) {
    try {
      parents.set(Number(pid), Number(readFileSync(`/proc/${pid}/stat`, "utf8").split(") ").at(-1).split(" ")[1]));
    } catch {}
  }
  const ours = (pid) => pid === chromium.pid || (parents.has(pid) && pid > 1 && ours(parents.get(pid)));
  let sum = 0;
  for (const pid of parents.keys()) {
    if (!ours(pid)) continue;
    try {
      sum += Number(readFileSync(`/proc/${pid}/smaps_rollup`, "utf8").match(/^Pss:\s+(\d+)/m)[1]);
    } catch {}
  }
  return sum;
}

async function convertAndWait(name) {
  const started = Date.now();
  let peak = 0;
  const sampler = setInterval(() => (peak = Math.max(peak, browserMemory())), 1000);
  await run(`window.bar = []; window.timeline = []; window.quiet = { longest: 0, during: "", since: 0, text: "" }; document.querySelector("#start").click()`);
  await until("the result", `!document.querySelector("#result").hidden`, 10800);
  clearInterval(sampler);
  writeFileSync(join(work, `timeline-${name}.json`), JSON.stringify(await run("window.timeline")));
  console.log(`${name}: peak browser memory ${(peak / 1024).toFixed(0)} MiB (all processes, proportional set size)`);
  const bar = await run("window.bar");
  const quiet = await run("window.quiet");
  console.log(`${name}: longest single step ${(quiet.longest / 1000).toFixed(1)} s ("${quiet.during}")`);
  check(bar.every((v, i) => !i || v >= bar[i - 1]), `${name}: the bar only rose (${bar.length} values)`);
  check(bar.at(-1) === 100 && bar.slice(0, -1).every((v) => v < 100), `${name}: 100 % came last, with the result`);
  console.log(`${name}: ${((Date.now() - started) / 1000).toFixed(0)} s: ${await run(`document.querySelector("#result-text").textContent`)}`);
}

try {
  await open();
  await shot("start");
  check(await run(`document.body.innerText.includes("Nothing is uploaded")`), "the page says nothing is uploaded");
  await run(`document.querySelector("[data-nightly-choice]").click()`);
  await until("the nightly note", `!document.querySelector("[data-nightly-about]").hidden`);
  await shot("start-nightly");
  await run(`document.querySelector("[data-nightly-choice]").click()`);

  const only = args.get("only");
  if (!only) {
    // Cancel a run part way, and look at what it leaves.
    await clearCard();
    await offer();
    await target("folder");
    await shot("choose");
    await click("#start");
    await until("a quarter done", `Number(document.querySelector("#bar").getAttribute("aria-valuenow")) >= 15`, 1800);
    await shot("middle");
    dialogs.length = 0;
    await click('.nav a[href="/start/"]');
    await sleep(1000);
    check(dialogs.length === 1 && (await run(`!document.querySelector("#run").hidden`)),
      "leaving mid run asks first, and staying keeps it running");
    await run(`document.querySelector("#cancel").click()`);
    await sleep(1000);
    const left = await run(CARD);
    check(!Object.keys(left).some((n) => /\/version$/.test(n)), "a cancelled folder has no version file");
    check(await run(`document.querySelector("#result-title").textContent === "Cancelled"`), "the page says Cancelled");
    await shot("cancelled");
  }

  const second = args.get("second") && resolve(args.get("second"));
  const secondChoice = {
    circuits: list("second-circuits", "Vineta K"),
    teams: list("second-teams", "Assegai"),
    classes: choice.classes,
  };
  if (only !== "zip") {
    await clearCard();
    await open();
    await offer();
    await target("folder");
    await convertAndWait("folder");
    await shot("finished");
    const card = await run(CARD);
    const made = Object.fromEntries(Object.entries(card)
      .filter(([n]) => n.startsWith("oag-n3ds/") && n.split("/").length > 2 && n !== "oag-n3ds/pulse/" && n !== "oag-n3ds/pure/")
      .map(([n, v]) => [n.split("/").slice(2).join("/"), v]));
    check(Object.keys(made).includes("version"), "the finished folder has its version file");
    if (args.has("expect")) compare(made, folderOnDisk(resolve(args.get("expect"))), "folder");

    if (second) {
      await open();
      await offer(second, secondChoice);
      await target("folder");
      await convertAndWait("second");
      const both = await run(CARD);
      const kept = Object.entries(card).filter(([n]) => n.startsWith("oag-n3ds/pulse/"));
      check(kept.length > 100 && kept.every(([n, sum]) => both[n] === sum), "a second game leaves the first one's files as they were");
      check("oag-n3ds/pure/version" in both, "the second game is beside it");
    }
  }
  if (only === "folder") {
    check(!errors.length, `no uncaught errors (${errors.join("; ")})`);
    chromium.kill();
    endWrangler();
    process.exit(0);
  }
  await open();
  await offer();
  await target("zip");
  await convertAndWait("zip");
  let zip = null;
  for (let n = 0; n < 100 && !zip; n++) {
    zip = readdirSync(join(work, "downloads")).find((name) => name.endsWith(".zip"));
    await sleep(200);
  }
  check(zip, "the ZIP was downloaded");
  execFileSync("unzip", ["-q", join(work, "downloads", zip), "-d", join(work, "zip")]);
  if (second) {
    rmSync(join(work, "downloads"), { recursive: true, force: true });
    mkdirSync(join(work, "downloads"));
    const first = folderOnDisk(join(work, "zip"));
    await open();
    await offer(second, secondChoice);
    await target("zip");
    await convertAndWait("second-zip");
    let other = null;
    for (let n = 0; n < 100 && !other; n++) {
      other = readdirSync(join(work, "downloads")).find((name) => name.endsWith(".zip"));
      await sleep(200);
    }
    execFileSync("unzip", ["-q", "-o", join(work, "downloads", other), "-d", join(work, "zip")]);
    const both = folderOnDisk(join(work, "zip"));
    check(Object.entries(first).every(([n, sum]) => both[n] === sum), "unpacking a second game's ZIP over the first leaves it as it was");
    check("oag-n3ds/pure/version" in both, "the second ZIP holds the second game");
  }
  const game = readdirSync(join(work, "zip", "oag-n3ds"))[0];
  if (args.has("expect")) compare(folderOnDisk(join(work, "zip", "oag-n3ds", game)), folderOnDisk(resolve(args.get("expect"))), "zip");

  if (only === "zip") {
    check(!errors.length, `no uncaught errors (${errors.join("; ")})`);
    chromium.kill();
    endWrangler();
    process.exit(0);
  }

  await clearCard();
  await open();
  await offer();
  await target("folder");
  await run(`FileSystemFileHandle.prototype.createWritable = () => Promise.reject(new DOMException("full", "QuotaExceededError"))`);
  await run(`document.querySelector("#start").click()`);
  await until("the failure", `!document.querySelector("#result").hidden`, 1800);
  check(await run(`document.querySelector("#result-text").textContent.includes("not enough free space")`), "a full card is said in words");
  check(!Object.keys(await run(CARD)).some((n) => /\/version$/.test(n)), "a failed folder has no version file");
  await shot("failed");

  await open();
  const junk = join(work, "junk.iso");
  writeFileSync(junk, Buffer.alloc(1 << 20, 7));
  await pick(junk);
  await until("the refusal", `document.querySelector("#pick-status").classList.contains("failed")`);
  check(await run(`document.querySelector("#pick-status").textContent.includes("This is not Wipeout Pulse")`), "a file that is no disc is refused in words");
  await shot("wrong-image");

  const channelNote = async () => {
    await page("Page.navigate", { url: `${origin}convert/3ds/` });
    await until("the channel note", `document.querySelector("#channel-note")?.classList.contains("failed")`);
    return run(`document.querySelector("#channel-note").textContent`);
  };
  const info = JSON.parse(readFileSync(join(payload, "release", "info.json")));
  faults.set("release/info.json", JSON.stringify({ ...info, protocol: 2 }));
  check((await channelNote()).includes("out of date"), "an unknown protocol is refused in words");
  check(await run(`document.querySelector("#disc").disabled`), "no file can be picked then");
  faults.set("release/info.json", null);
  faults.set("nightly/info.json", null);
  check((await channelNote()).includes("not available right now"), "a missing converter is said in words");
  faults.set("nightly/info.json", JSON.stringify({ ...info, channel: "nightly" }));
  await open();
  check(await run(`document.querySelector("#channel").hidden`), "the only converter there is used without asking");
  await shot("no-release");
  faults.clear();
  check(!errors.length, `no uncaught errors (${errors.join("; ")})`);
} finally {
  chromium.kill();
  endWrangler();
  server.close();
  socket.close();
}
