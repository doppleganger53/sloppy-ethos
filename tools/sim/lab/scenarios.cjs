"use strict";

const { setTimeout: sleep } = require("node:timers/promises");

// Check observed values, not merely whether ETHOS accepted an input.
module.exports = {
  async SensorList({ firmware, sport, tap, drawn, capture }) {
    await drawn("Empty model", "No sensors configured.");
    await capture("empty");
    // The probe adds one native sensor on touch-down. A long press requests
    // the widget's own rescan. 26.x accepts S.Port frames in hundredths of V.
    await tap(200, 230, 960);
    await drawn("Discovered sensor", "LabVolt");
    if (sport) firmware._injectSPortFrame(0, 0, 0, 0x10, 0x10, 0x0210, 500);
    await drawn("Initial reading", sport ? "5.00V" : "5.0V");
    await tap(76, 80);
    await drawn("Tap sorts by name", "Name ^", "Name");
    if (sport) {
      // ETHOS smooths the sensor. Hold the new value beyond its averaging window.
      for (let i = 0; i < 32; i++) {
        firmware._injectSPortFrame(0, 0, 0, 0x10, 0x10, 0x0210, 600);
        await sleep(25);
      }
    }
    await drawn("Updated reading", sport ? "6.00V" : "6.0V");
    await capture("live");
  },

  async BoundryMap({ tap, drag, drawn, capture, readFile, check }) {
    await drawn("Empty grid", "0/6 lines");
    await tap(750, 399);
    await drag(180, 175, 565, 330);
    // 1.6 may leave the line in preview after a drag. Save commits the
    // pending endpoint on those builds as well as a released line on 26.x.
    await tap(750, 455);
    await drawn("Saved boundary count", "1/6 lines");
    const sidecar = JSON.parse(readFile("/scripts/BoundryMap/assets/maps/Grid.boundries.json"));
    const line = sidecar.boundaries[0];
    await check("Saved drag displacement (px)", "385,155", () =>
      [line.x2 - line.x1, line.y2 - line.y1].join(","));
    await capture("draw");
  },

  async ethos_events({ firmware, signals, check, tap, drag, drawn, displayed, capture }) {
    await drawn("Idle event log", "Waiting for events...");
    await capture("idle");
    await tap(160, 113);
    await drawn("Toggle by touch", "ThrottleSame: OFF (tap here)", "ThrottleSame");
    await check("Touch down / up", "16640 16641", () => signals.touch?.slice(0, 2).join(" "));
    await check("Initial switch", "SA -100.0", () => signals.switch?.[0]);
    firmware._setSwitchPosition(0, 1);
    await drag(200, 300, 240, 200);
    await check("Displayed drag", "TOUCH_MOVE (16642)", () =>
      displayed().join(" ").match(/TOUCH_MOVE \(\d+\)/)?.[0]);
    await check("Changed switch", "SA 100.0", () => signals.switch?.at(-1));
  },

  async SmartMapper({ signals, check, tap, drawn, capture, readFile }) {
    await drawn("API inventory", "SmartMapper Ethos API Probe");
    const report = readFile("/scripts/SmartMapper/smartmapper-api-probe.txt");
    await check("Source API in saved report", "system.getSource: function", () =>
      report.split(/\r?\n/).find(line => line.startsWith("system.getSource:")));
    await capture("inventory");
    await tap(220, 200);
    await check("Tap refreshes probe", "SmartMapper Ethos API Probe", () => signals.rerun?.[0]);
  },

  async SportIdRepair({ signals, check, capture, tap }) {
    await check("Native S.Port sensor count", "1 sensors (1 S.Port)", () => signals.field?.[0]);
    await capture("list");
    await tap(730, 90);
    await check("Refresh result", "Refreshed (1 sensors)", () => signals.field?.find(v => v.startsWith("Refreshed")));
  },
};
