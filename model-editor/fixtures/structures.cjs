'use strict';

// Firmware-verified structure and variant cases for ETHOS 1.6.8 (800x480 X20 Pro AW FCC).
const tap = (x, y) => ['tap', x, y];
const scroll = ['scroll'];
const modelMenu = [tap(706, 391), tap(226, 442)];
const modelPage2 = [...modelMenu, ['nextPage']];

const lsPicker = [...modelPage2, tap(486, 173), tap(400, 270), tap(760, 151)];
const sfPicker = [...modelPage2, tap(655, 173), tap(400, 270), tap(760, 92)];
const calcPicker = [...modelPage2, tap(150, 173), tap(588, 266), tap(752, 154)];
const mixActPicker = [...modelMenu, tap(652, 169), tap(400, 270), tap(96, 98), tap(408, 408), tap(507, 152)];
const screenPicker = [tap(706, 391), tap(375, 444), tap(191, 90)];

function variant(id, compare, description, actions, readback) {
  return { id, compare, description, fixture: { actions }, readback };
}

const structureCases = [
  // Remaining logic switch keys (5..=9, 14, 15)
  variant('logic-abs-gt', 'logic-switch', 'Select the |a|>x logic switch variant.',
    [...lsPicker, scroll, tap(325, 160)], { 'logicSwitches.0.key': 'abs_gt' }),
  variant('logic-abs-lt', 'logic-switch', 'Select the |a|<x logic switch variant.',
    [...lsPicker, scroll, tap(325, 210)], { 'logicSwitches.0.key': 'abs_lt' }),
  variant('logic-delta', 'logic-switch', 'Select the Delta logic switch variant with trailing check interval.',
    [...lsPicker, scroll, tap(325, 263)], { 'logicSwitches.0.key': 'delta_gt', 'logicSwitches.0.checkInterval': 10 }),
  variant('logic-abs-delta', 'logic-switch', 'Select the |Delta| logic switch variant with trailing check interval.',
    [...lsPicker, scroll, tap(325, 313)], { 'logicSwitches.0.key': 'abs_delta_gt', 'logicSwitches.0.checkInterval': 10 }),
  variant('logic-range', 'logic-switch', 'Select the Range logic switch variant.',
    [...lsPicker, scroll, tap(325, 363)], { 'logicSwitches.0.key': 'range' }),
  variant('logic-sticky', 'logic-switch', 'Select the Sticky logic switch variant.',
    [...lsPicker, scroll, scroll, scroll, tap(325, 313)], { 'logicSwitches.0.key': 'sticky' }),
  variant('logic-edge', 'logic-switch', 'Select the Edge logic switch variant.',
    [...lsPicker, scroll, scroll, scroll, tap(325, 363)], { 'logicSwitches.0.key': 'edge' }),

  // Remaining special function keys (1..=3, 5..=11)
  variant('sf-screenshot', 'special-function', 'Create the Screenshot special function.',
    [...sfPicker, tap(325, 210)], { 'functions.0.key': 'screenshot' }),
  variant('sf-set-failsafe', 'special-function', 'Create the Set failsafe special function.',
    [...sfPicker, tap(325, 263)], { 'functions.0.key': 'set_failsafe', 'functions.0.module': 0 }),
  variant('sf-play-audio', 'special-function', 'Create the Play audio special function.',
    [...sfPicker, tap(325, 313)], { 'functions.0.key': 'play_audio' }),
  variant('sf-play-haptic', 'special-function', 'Create the Play haptic special function.',
    [...sfPicker, tap(325, 363)], { 'functions.0.key': 'play_haptic' }),
  variant('sf-write-logs', 'special-function', 'Create the Write logs special function.',
    [...sfPicker, scroll, tap(325, 210)], { 'functions.0.key': 'write_logs', 'functions.0.writeInterval': 25 }),
  variant('sf-play-text', 'special-function', 'Create the Play text special function.',
    [...sfPicker, scroll, tap(325, 263)], { 'functions.0.key': 'play_text' }),
  variant('sf-go-to-screen', 'special-function', 'Create the Go to screen special function.',
    [...sfPicker, scroll, tap(325, 313)], { 'functions.0.key': 'go_to_screen' }),
  variant('sf-lock-touchscreen', 'special-function', 'Create the Lock touchscreen special function.',
    [...sfPicker, scroll, tap(325, 363)], { 'functions.0.key': 'lock_touchscreen' }),
  variant('sf-load-model', 'special-function', 'Create the Load model special function.',
    [...sfPicker, scroll, scroll, tap(325, 313)], { 'functions.0.key': 'load_model' }),
  variant('sf-play-vario', 'special-function', 'Create the Play vario special function.',
    [...sfPicker, scroll, scroll, tap(325, 363)],
    { 'functions.0.key': 'play_vario', 'functions.0.range.min': -10, 'functions.0.range.max': 10 }),

  // Remaining calculated telemetry sensor formulas (1..=5)
  variant('calc-distance', 'calculated-consumption', 'Create a Distance calculated telemetry sensor.',
    [...calcPicker, tap(381, 210)], { 'telemetry.sensors.0.key.function': 'distance' }),
  variant('calc-trip', 'calculated-consumption', 'Create a Trip calculated telemetry sensor.',
    [...calcPicker, tap(381, 260)], { 'telemetry.sensors.0.key.function': 'trip' }),
  variant('calc-multi-lipo', 'calculated-consumption', 'Create a Multi LiPo calculated telemetry sensor.',
    [...calcPicker, tap(381, 310)],
    { 'telemetry.sensors.0.key.function': 'multi_lipo', 'telemetry.sensors.0.sourcesCount': 2 }),
  variant('calc-percent', 'calculated-consumption', 'Create a Percent calculated telemetry sensor.',
    [...calcPicker, tap(381, 360)],
    { 'telemetry.sensors.0.key.function': 'percent', 'telemetry.sensors.0.invert': false }),
  variant('calc-power', 'calculated-consumption', 'Create a Power calculated telemetry sensor.',
    [...calcPicker, scroll, tap(381, 310)], { 'telemetry.sensors.0.key.function': 'power' }),

  // Remaining free mix action keys (2..=5)
  variant('mix-action-differential', 'free-mix', 'Append a Differential action to a Free mix.',
    [...mixActPicker, tap(322, 264)], { 'mixes.0.actions.1.key': 'differential' }),
  variant('mix-action-offset', 'free-mix', 'Append an Offset action to a Free mix.',
    [...mixActPicker, tap(322, 314)], { 'mixes.0.actions.1.key': 'offset' }),
  variant('mix-action-slow', 'free-mix', 'Append a Slow action to a Free mix.',
    [...mixActPicker, tap(322, 364)], { 'mixes.0.actions.1.key': 'slow' }),
  variant('mix-action-trim', 'free-mix', 'Append a Trim action to a Free mix.',
    [...mixActPicker, scroll, tap(322, 364)],
    { 'mixes.0.actions.1.key': 'trim', 'mixes.0.actions.1.trim.category': 'trim' }),

  // Additional screen layouts
  variant('screen-3x2', 'screen', 'Add a second screen with a 3x2 layout and six empty widget slots.',
    [...screenPicker, tap(330, 280)], { 'screens.1.key': '3x2', 'screens.1.widgets.length': 6 }),
  variant('screen-3x3', 'screen', 'Add a second screen with a 3x3 layout and nine empty widget slots.',
    [...screenPicker, tap(487, 280)], { 'screens.1.key': '3x3', 'screens.1.widgets.length': 9 }),
];

module.exports = { structureCases };
