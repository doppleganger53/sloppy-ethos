"use strict";

// One process per case. The parent enforces a hard deadline even if WASM blocks.
const fs = require("node:fs");
const path = require("node:path");
const { setTimeout: sleep } = require("node:timers/promises");
const { writeHostTree, findScriptErrors } = require("../harness/websim_runner.js");
const scenarios = require("./scenarios.cjs");

const [runtime, project, radio, version] = process.argv.slice(2);
const result = { checks: [], captures: [] };
const lines = [];
const signals = Object.create(null);
let firmware, frame, painting, boxes = [], text = [];
let updates = 0, previousCapture = 0;
let identity;
let ready = false;

function log(message) {
  const line = String(message).replace(/\x1b\[[0-9;]*m/g, "").trimEnd();
  lines.push(line);
  process.stdout.write(line + "\n");
  if (line.includes("Home::doPreflightChecks()")) ready = true;
  const boot = line.match(/^\d+ (\S+) Ethos (\S+) @ (\S+) started!/);
  if (boot) identity = boot[1] + " " + boot[2];
  const [prefix, key, ...values] = line.split("\t");
  if (prefix !== "LAB") return;
  if (key === "begin") {
    painting = [];
    boxes = [];
  }
  else if (key === "text" && painting) painting.push(values.join(" "));
  else if (key === "box") boxes.push(values.map(Number));
  else if (key === "window") result.window = values.map(Number);
  else if (key === "painted") text = painting;
  else (signals[key] ??= []).push(values.join(" "));
}

function updateCanvas(width, height, pointer) {
  if (!firmware || !pointer || width !== 800 || height !== 480) return;
  // Copy while the framebuffer belongs to this update.
  frame = Buffer.from(new Uint8Array(firmware.HEAPU16.buffer, pointer, width * height * 2));
  updates++;
}

async function waitFor(read, timeout) {
  const deadline = Date.now() + timeout;
  while (!read() && Date.now() < deadline) await sleep(25);
  return read();
}

async function check(name, expected, read) {
  const passed = await waitFor(() => read() === expected, 2200);
  const actual = read() ?? "(not observed)";
  result.checks.push({ name, expected, actual, passed });
  if (!passed) throw new Error(name + ": expected " + expected + ", got " + actual);
}

async function tap(x, y, hold = 110) {
  firmware._onMouseDown(x, y);
  await sleep(hold);
  firmware._onMouseUp(x, y);
  await sleep(160);
}

async function drag(x, y, endX, endY) {
  firmware._onMouseDown(x, y);
  await sleep(90);
  for (let i = 1; i <= 10; i++) {
    firmware._onMouseMove(Math.round(x + (endX - x) * i / 10), Math.round(y + (endY - y) * i / 10));
    await sleep(30);
  }
  await sleep(100);
  firmware._onMouseUp(endX, endY);
  await sleep(420);
}

async function capture(name) {
  // The CPU completes Lua paint before the display callback presents it.
  await sleep(180);
  if (!frame) throw new Error("Missing 800x480 RGB565 canvas");
  if (name !== "failure" && updates === previousCapture) throw new Error("No new canvas for " + name);
  fs.writeFileSync(name + ".raw", frame);
  result.captures.push({ name, boxes });
  previousCapture = updates;
}

async function run() {
  if (!Object.hasOwn(scenarios, project)) throw new Error("No behavior scenario for " + project);
  // Normal initialization sets up the filesystem before writing defaults.
  // noInitialRun leaves getCurrentModel empty on these runtimes.
  firmware = await require(runtime)({
    print: log, printErr: log, updateCanvas,
    updateCanvasTop() {}, updateCanvasGlasses() {}, setModelJson() {},
    onDebugEvent() {}, onRecordEvent() {},
  });
  const root = firmware.ccall("getCurrentModel", "string").replace(/\/$/, "");
  if (root !== "/persist/" + radio) throw new Error("Unexpected simulator model mount: " + root);
  const memory = firmware.FS;
  memory.mkdirTree(root + "/models");
  firmware._writeDefaultSettingsAndModel();
  writeHostTree(memory, "persist", "", root);
  const folder = "/scripts/" + project;
  const script = root + folder;
  memory.rename(script + "/main.lua", script + "/subject.lua");
  memory.writeFile(script + "/lab.lua", fs.readFileSync(path.join(__dirname, "probe.lua")));
  const sport = typeof firmware._injectSPortFrame === "function";
  memory.writeFile(script + "/main.lua",
    'return dofile("' + folder + '/lab.lua")("' + project + '", ' + sport + ')');

  firmware._setAnalogPosition(2, -1024);
  firmware._start();
  if (!await waitFor(() => ready, 8000)) throw new Error("No ETHOS home preflight signal");
  await check("Running firmware", radio + " " + version, () => identity);
  await sleep(350);
  result.started = true;
  const widget = project === "SensorList" || project === "BoundryMap";
  await check("Registration", widget ? "widget" : "tool", () => signals.registered?.[0]);

  // Same X20 System / second page / first tool path as the SportIdRepair suite.
  await tap(706, 391);
  await tap(520, 444);
  await drag(696, 230, 100, 230);
  previousCapture = updates;
  await tap(306, 168);
  await check("Opened", project, () => signals.created?.[0]);
  await scenarios[project]({
    firmware, signals, sport, tap, drag, capture, check,
    readFile: file => memory.readFile(root + file, { encoding: "utf8" }),
    displayed: () => text,
    drawn: (label, expected, prefix = expected) => check(label, expected, () =>
      text.find(value => value.startsWith(prefix)) ?? text.slice(0, 10).join(" | ")),
  });
  const problems = findScriptErrors(lines).concat(lines.filter(line =>
    /(?:\(\) error:|Max instructions|\.lua:\d+:|register(?:Widget|SystemTool) failed|\bBMERR\b)/i.test(line)));
  if (problems.length) throw new Error(problems[0]);
}

run().catch(async error => {
  result.error = error.message || String(error);
  console.error(result.error);
  if (frame) await capture("failure");
}).finally(() => {
  fs.writeFileSync("result.json", JSON.stringify(result));
  // No model persistence or shutdown required. _stop can stall on older versions.
  process.exit(result.error ? 1 : 0);
});
