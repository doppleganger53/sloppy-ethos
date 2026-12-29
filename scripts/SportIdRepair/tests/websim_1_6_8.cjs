'use strict';

const assert = require('node:assert/strict');
const { execFileSync, fork } = require('node:child_process');
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const REPO_ROOT = path.resolve(__dirname, '..', '..', '..');
const SCRIPT_DIR = path.join(REPO_ROOT, 'scripts', 'SportIdRepair');
const MAIN_LUA_PATH = path.join(SCRIPT_DIR, 'main.lua');
const ICON_PNG_PATH = path.join(SCRIPT_DIR, 'sport_id_repair.png');
const FIXTURES_DIR = path.join(__dirname, 'fixtures');

const OPEN_FIRST_TOOL = [['tap', 706, 391], ['tap', 520, 444], ['nextPage'], ['tap', 306, 168]];

function parseArgs(argv) {
  const args = { worker: false, runtime: null };
  for (let i = 2; i < argv.length; i += 1) {
    if (argv[i] === '--worker') {
      args.worker = true;
    } else if (argv[i] === '--runtime' && argv[i + 1]) {
      args.runtime = argv[i + 1];
      i += 1;
    }
  }
  return args;
}

function findRuntimeDir(explicitDir) {
  const candidates = [];
  if (explicitDir) candidates.push(explicitDir);
  if (process.env.ETHOS_1_6_8_RUNTIME_DIR) candidates.push(process.env.ETHOS_1_6_8_RUNTIME_DIR);
  candidates.push(
    path.join(REPO_ROOT, 'tools', 'sim', 'radios', 'X20PROAW-FCC', '1.6.8', 'X20PROAW-FCC-WebSimulator', 'runtime'),
  );
  try {
    const commonDir = execFileSync('git', ['rev-parse', '--git-common-dir'], {
      cwd: REPO_ROOT,
      encoding: 'utf8',
    }).trim();
    const resolvedCommon = path.resolve(REPO_ROOT, commonDir);
    const mainRepoRoot = path.dirname(resolvedCommon);
    candidates.push(
      path.join(
        mainRepoRoot,
        'tools',
        'sim',
        'radios',
        'X20PROAW-FCC',
        '1.6.8',
        'X20PROAW-FCC-WebSimulator',
        'runtime',
      ),
    );
  } catch {
    // Ignore git lookup failures outside git checkouts.
  }

  for (const candidate of candidates) {
    if (!candidate) continue;
    const js = path.join(candidate, 'X20PROAW_FCC.js');
    const wasm = path.join(candidate, 'X20PROAW_FCC.wasm');
    if (fs.existsSync(js) && fs.existsSync(wasm)) {
      return candidate;
    }
  }
  return null;
}

function verifyRuntime(directory) {
  const jsFile = path.resolve(directory, 'X20PROAW_FCC.js');
  const wasmFile = path.resolve(directory, 'X20PROAW_FCC.wasm');
  const sha256 = (file) => createHash('sha256').update(fs.readFileSync(file)).digest('hex');
  assert.equal(sha256(jsFile), 'cbcc6a04ea0fbab56c7d19f8637d7f3fb95b0a99d25e9a2ffe5228ae9060e77d',
    'Expected X20 Pro AW FCC 1.6.8 JavaScript');
  assert.equal(sha256(wasmFile), 'a81ceb4de5c282a60da708986d6dd4c2afcf4871d848e75ac4f3eaa2562826ea',
    'Expected X20 Pro AW FCC 1.6.8 WebAssembly');
  return { jsFile, release: '1.6.8', revision: 'a6b30b5e' };
}

function assertValidSave(saved) {
  assert.ok(saved.length >= 16, 'Truncated model header');
  assert.equal(saved.toString('latin1', 0, 4), 'FRSK');
  assert.deepEqual([...saved.subarray(4, 8)], [1, 0, 1, 37], 'Expected model format 0.1.37');
  assert.equal(saved.readUInt32LE(8), saved.length - 16, 'Incorrect payload length');
  assert.equal(saved.readUInt16LE(12), 0x1381, 'Expected X20 Pro AW board');

  // CRC-16/XMODEM covers the payload, including the runtime counter.
  let crc = 0;
  for (const byte of saved.subarray(16)) {
    crc ^= byte << 8;
    for (let bit = 0; bit < 8; bit++) {
      crc = ((crc << 1) ^ (crc & 0x8000 ? 0x1021 : 0)) & 0xffff;
    }
  }
  assert.equal(saved.readUInt16LE(14), crc, 'Invalid saved model checksum');
}

function changedOffsets(expected, saved) {
  assert.equal(saved.length, expected.length);
  return [...expected.keys()].filter((offset) => expected[offset] !== saved[offset]);
}

async function until(check, message) {
  const deadline = Date.now() + 8000;
  while (Date.now() < deadline) {
    const value = check();
    if (value) return value;
    await delay(25);
  }
  throw new Error(message);
}

async function act(firmware, action) {
  const [kind, x, y] = action;
  if (kind === 'tap') {
    firmware._onMouseDown(x, y);
    await delay(100);
    firmware._onMouseUp(x, y);
  } else if (kind === 'nextPage') {
    firmware._onMouseDown(696, 230);
    await delay(90);
    for (let step = 1; step <= 10; step += 1) {
      firmware._onMouseMove(Math.round(696 + ((100 - 696) * step) / 10), 230);
      await delay(30);
    }
    firmware._onMouseUp(100, 230);
    await delay(280);
  } else {
    throw new Error(`Unknown simulator action: ${kind}`);
  }
  await delay(135);
}

async function executeWorker({ runtime, input, driverLua }) {
  const logs = [];
  const log = (value) => logs.push(String(value).replace(/\x1b\[[0-9;]*m/g, '').replace(/\r$/, ''));
  const factory = require(runtime.jsFile);
  const firmware = await factory({
    print: log,
    printErr: log,
    updateCanvas() {},
    updateCanvasTop() {},
    updateCanvasGlasses() {},
  });

  const root = firmware.ccall('getCurrentModel', 'string').replace(/\/$/, '');
  const modelPath = `${root}/models/model00.bin`;
  firmware.FS.mkdirTree(`${root}/models`);
  firmware._writeDefaultSettingsAndModel();
  if (input) {
    firmware.FS.writeFile(modelPath, Buffer.from(input));
  }

  if (driverLua) {
    // Create FxDriver before SportIdRepair so FxDriver lands in the first System Tools slot (306, 168).
    const driverDir = `${root}/scripts/FxDriver`;
    firmware.FS.mkdirTree(driverDir);
    firmware.FS.writeFile(`${driverDir}/icon.png`, fs.readFileSync(ICON_PNG_PATH));
    firmware.FS.writeFile(`${driverDir}/main.lua`, driverLua);
  }

  const toolDir = `${root}/scripts/SportIdRepair`;
  firmware.FS.mkdirTree(toolDir);
  firmware.FS.writeFile(`${toolDir}/main.lua`, fs.readFileSync(MAIN_LUA_PATH));
  firmware.FS.writeFile(`${toolDir}/sport_id_repair.png`, fs.readFileSync(ICON_PNG_PATH));

  logs.length = 0;
  firmware._setAnalogPosition(2, -1024);
  firmware._start();
  await until(
    () => logs.some((line) => line.includes('Home::doPreflightChecks()')),
    'ETHOS 1.6.8 did not finish opening input model.',
  );
  await delay(335);
  for (const action of OPEN_FIRST_TOOL) {
    await act(firmware, action);
  }
  await delay(400);

  const scriptErrors = logs.filter((line) =>
    /(?:lua.*error|create\(\) error|Max instructions|PANIC|SLERR|main\.lua:\d+:)/i.test(line),
  );
  if (scriptErrors.length > 0) {
    throw new Error(`Simulator Lua error: ${scriptErrors.join(' | ')}`);
  }
  if (driverLua && !logs.includes('DRIVER OK')) {
    throw new Error(`Driver did not complete successfully. Logs: ${logs.slice(-20).join(' | ')}`);
  }

  const beforeStop = logs.length;
  firmware._stop();
  await until(
    () => logs.slice(beforeStop).some((line) => line.includes(`@ ${runtime.revision} stopped!`)),
    'ETHOS 1.6.8 did not finish shutdown.',
  );

  const saved = Buffer.from(firmware.FS.readFile(modelPath));
  assertValidSave(saved);
  return {
    saved,
    fx: logs.filter((line) => line.startsWith('FX\t')).map((line) => line.slice(3).split('\t')),
    logs,
  };
}

function runInWorker(runtime, payload) {
  return new Promise((resolve, reject) => {
    const child = fork(__filename, ['--worker'], {
      stdio: ['ignore', 'ignore', 'ignore', 'ipc'],
      serialization: 'advanced',
      execArgv: [],
      windowsHide: true,
    });
    const timer = setTimeout(() => {
      child.kill();
      reject(new Error('ETHOS 1.6.8 worker timed out after 30s.'));
    }, 30000);
    let settled = false;
    function finish(err, val) {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      child.kill();
      if (err) reject(err);
      else resolve(val);
    }
    child.once('error', finish);
    child.once('exit', (code) => finish(new Error(`Worker exited unexpectedly (${code}).`)));
    child.once('message', (msg) => {
      if (msg.error) finish(new Error(msg.error));
      else finish(null, msg);
    });
    child.send({ runtime, ...payload }, (err) => {
      if (err) finish(err);
    });
  });
}

function makeDriver(bodyLua) {
  return `
local function run()
  _G.__SPORT_ID_REPAIR_TEST__ = true
  local mod = assert(dofile("/scripts/SportIdRepair/main.lua"))
  local T = assert(mod._test)
${bodyLua}
  print("DRIVER OK")
  return {}
end

return {
  init = function()
    system.registerSystemTool({
      name = function() return "FxDriver" end,
      icon = lcd.loadMask("/scripts/FxDriver/icon.png"),
      create = run,
      paint = function() end,
    })
  end,
}
`;
}

async function runSuite(runtime) {
  // Case 1a: Variant enumeration on mixed-telemetry-before.bin and calculated-consumption.bin
  const mixedRes = await runInWorker(runtime, {
    input: fs.readFileSync(path.join(FIXTURES_DIR, 'mixed-telemetry-before.bin')),
    driverLua: makeDriver(`
  local sensors = T.enumerateSensors()
  assert(#sensors == 2, "expected 2 sensors, got " .. tostring(#sensors))
  for _, s in ipairs(sensors) do
    print("FX", "MIXED", s.slot, s.name, s.variant, tostring(s.editable), tostring(s.appIdEditable))
  end
`),
  });
  assert.deepEqual(mixedRes.fx, [
    ['MIXED', '0', 'Bench DIY', 'DIY', 'false', 'false'],
    ['MIXED', '1', 'Bench current', 'S.Port', 'true', 'true'],
  ]);

  const calcRes = await runInWorker(runtime, {
    input: fs.readFileSync(path.join(FIXTURES_DIR, 'calculated-consumption.bin')),
    driverLua: makeDriver(`
  local sensors = T.enumerateSensors()
  assert(#sensors == 1, "expected 1 calculated sensor")
  local s = sensors[1]
  print("FX", "CALC", s.slot, s.name, s.variant, tostring(s.editable))
`),
  });
  assert.deepEqual(calcRes.fx, [['CALC', '0', 'Consumption', 'Calculated', 'false']]);

  // Case 1b: Real SportIdRepair standalone UI open on 96-sensor xact-matrix.bin
  await runInWorker(runtime, {
    input: fs.readFileSync(path.join(FIXTURES_DIR, 'xact-matrix.bin')),
    driverLua: null,
  });

  // Case 2: Byte-for-byte parity on throttle-before.bin -> throttle-after.bin (6803 -> 6802)
  const throttleBefore = fs.readFileSync(path.join(FIXTURES_DIR, 'throttle-before.bin'));
  const throttleAfter = fs.readFileSync(path.join(FIXTURES_DIR, 'throttle-after.bin'));
  const throttleRes = await runInWorker(runtime, {
    input: throttleBefore,
    driverLua: makeDriver(`
  local sensors = T.enumerateSensors()
  assert(#sensors == 4, "expected 4 throttle sensors")
  for _, s in ipairs(sensors) do
    local res = T.applyRepair(sensors, s.slot, s.physId, 0x6802)
    assert(res.ok and res.changed, "expected repair success on slot " .. tostring(s.slot))
  end
`),
  });
  // Only the header CRC and trailing runtime counter differ.
  assert.deepEqual(changedOffsets(throttleAfter, throttleRes.saved), [14, 15, 607]);

  // Case 3: Downstream reference preservation + persistence reload on layout-references.bin
  const layoutBefore = fs.readFileSync(path.join(FIXTURES_DIR, 'layout-references.bin'));
  const layoutRes = await runInWorker(runtime, {
    input: layoutBefore,
    driverLua: makeDriver(`
  local sensors = T.enumerateSensors()
  local res = T.applyRepair(sensors, 1, 5, 0x6803)
  assert(res.ok and res.changed, "expected layout slot 1 repair success")
`),
  });
  // The CRC, slot 1 physical and application IDs, and runtime counter change.
  assert.deepEqual(changedOffsets(layoutBefore, layoutRes.saved), [14, 15, 421, 422, 546]);
  assert.equal(layoutRes.saved[421], 5);
  assert.equal(layoutRes.saved.readUInt16LE(422), 0x6803);

  const layoutReload = await runInWorker(runtime, {
    input: layoutRes.saved,
    driverLua: makeDriver(`
  local sensors = T.enumerateSensors()
  local s1 = sensors[2]
  local timer0 = model.getTimer(0)
  local sc = timer0:startCondition()
  print("FX", "RELOAD", s1.slot, s1.physId, string.format("%04X", s1.appId), sc:category(), sc:member(), sc:physId(), string.format("%04X", sc:appId()))
`),
  });
  assert.deepEqual(layoutReload.fx, [['RELOAD', '1', '5', '6803', '22', '1', '5', '6803']]);

  // Case 4: Conflict check (block without confirm, succeed with confirmConflict = true)
  const conflictBefore = fs.readFileSync(path.join(FIXTURES_DIR, 'id-conflict.bin'));
  const conflictRes = await runInWorker(runtime, {
    input: conflictBefore,
    driverLua: makeDriver(`
  local sensors = T.enumerateSensors()
  local blocked = T.applyRepair(sensors, 1, 3, 0x6802)
  assert(not blocked.ok and blocked.conflict, "expected conflict block")
  local stillOrig = system.getSource({ category = CATEGORY_TELEMETRY_SENSOR, member = 1 }):appId()
  assert(stillOrig == 0x6803, "expected blocked repair not to mutate source")
  local confirmed = T.applyRepair(sensors, 1, 3, 0x6802, { confirmConflict = true })
  assert(confirmed.ok and confirmed.changed and confirmed.conflictConfirmed, "expected confirmed conflict repair to succeed")
  print("FX", "CONFLICT_CONFIRMED", string.format("%04X", system.getSource({ category = CATEGORY_TELEMETRY_SENSOR, member = 1 }):appId()))
`),
  });
  assert.deepEqual(conflictRes.fx, [['CONFLICT_CONFIRMED', '6802']]);

  // Case 5: Physical ID 0x1B valid, 0x1C rejected, non-XACT appId change rejected
  const variantsBefore = fs.readFileSync(path.join(FIXTURES_DIR, 'sensor-variants.bin'));
  const boundsRes = await runInWorker(runtime, {
    input: variantsBefore,
    driverLua: makeDriver(`
  local sensors = T.enumerateSensors()
  local s0 = sensors[1]
  assert(not s0.appIdEditable, "F108 must not allow appId edit")
  local over = T.applyRepair(sensors, 0, 0x1C, s0.appId)
  assert(not over.ok, "0x1C physId must be rejected")
  local badApp = T.applyRepair(sensors, 0, 0x1B, 0xF109)
  assert(not badApp.ok, "non-XACT appId change must be rejected")
  local okPhys = T.applyRepair(sensors, 0, 0x1B, s0.appId)
  assert(okPhys.ok and okPhys.changed, "0x1B physId must succeed")
  print("FX", "BOUNDS_OK", okPhys.physId, string.format("%04X", okPhys.appId))
`),
  });
  assert.deepEqual(boundsRes.fx, [['BOUNDS_OK', '27', 'F108']]);

  return {
    status: 'pass',
    runtime: `${runtime.release} (${runtime.revision})`,
    cases: [
      'variant_enumeration_mixed_calc_96_xact',
      'throttle_before_to_after_byte_parity',
      'layout_references_preservation_and_reload',
      'duplicate_key_conflict_block_and_confirm',
      'physical_bounds_and_non_xact_readonly',
    ],
  };
}

async function main() {
  const args = parseArgs(process.argv);
  if (args.worker) {
    process.once('message', (request) => {
      executeWorker(request).then(
        (result) => process.send(result),
        (err) => process.send({ error: err && err.message ? err.message : String(err) }),
      );
    });
    return;
  }

  const runtimeDir = findRuntimeDir(args.runtime);
  if (!runtimeDir) {
    console.error('ETHOS 1.6.8 X20PROAW-FCC WebSimulator runtime not found.');
    process.exit(2);
  }
  const runtime = verifyRuntime(runtimeDir);
  const summary = await runSuite(runtime);
  console.log(JSON.stringify(summary));
  process.exit(0);
}

main().catch((err) => {
  console.error(err && err.stack ? err.stack : String(err));
  process.exit(1);
});
