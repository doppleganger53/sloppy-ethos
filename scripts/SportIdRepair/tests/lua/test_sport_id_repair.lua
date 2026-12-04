_G.__SPORT_ID_REPAIR_TEST__ = true
_G.CATEGORY_TELEMETRY_SENSOR = 22
_G.TEXT_LEFT = 1

local realPrint = print
local registeredTool = nil
local loadedIconPath = nil
local dirtyCount = 0
local sensorStore = {}
local formState = nil

local function fail(message)
  io.stderr:write(tostring(message) .. "\n")
  os.exit(1)
end

local function assertTrue(value, label)
  if not value then
    fail(label or "assertTrue failed")
  end
end

local function assertEqual(actual, expected, label)
  if actual ~= expected then
    fail((label or "assertEqual failed") .. ": expected=" .. tostring(expected) .. " actual=" .. tostring(actual))
  end
end

local function makeSensor(opts)
  local state = {
    name = opts.name,
    module = opts.module,
    band = opts.band,
    subId = opts.subId,
    physId = opts.physId,
    appId = opts.appId,
    crsfId = opts.crsfId,
    setCalls = 0,
    throwOnRead = opts.throwOnRead,
    failPhysWrite = opts.failPhysWrite,
    failAppWrite = opts.failAppWrite,
    mismatchPhys = opts.mismatchPhys,
    mismatchApp = opts.mismatchApp,
  }
  local source = {}
  function source:name()
    if state.throwOnRead == "name" then
      error("name read error")
    end
    return state.name
  end
  function source:module()
    if state.throwOnRead == "module" then
      error("module read error")
    end
    return state.module
  end
  function source:band()
    return state.band
  end
  function source:subId()
    if state.throwOnRead == "subId" then
      error("subId read error")
    end
    return state.subId
  end
  function source:physId(newVal)
    if newVal ~= nil then
      if state.failPhysWrite then
        error("phys write error")
      end
      state.setCalls = state.setCalls + 1
      if not state.mismatchPhys then
        state.physId = newVal
      end
      return
    end
    return state.physId
  end
  function source:appId(newVal)
    if newVal ~= nil then
      if state.failAppWrite then
        error("app write error")
      end
      state.setCalls = state.setCalls + 1
      if not state.mismatchApp then
        state.appId = newVal
      end
      return
    end
    return state.appId
  end
  function source:crsfId()
    return state.crsfId
  end
  return source, state
end

local function resetFormMock()
  formState = {
    lines = {},
    staticTexts = {},
    numberFields = {},
    buttons = {},
    dialogs = {},
    clearCount = 0,
  }
end

resetFormMock()

_G.form = {
  clear = function()
    formState.clearCount = formState.clearCount + 1
    formState.lines = {}
    formState.staticTexts = {}
    formState.numberFields = {}
    formState.buttons = {}
  end,
  addLine = function(label)
    local line = { label = label, index = #formState.lines + 1 }
    formState.lines[#formState.lines + 1] = line
    return line
  end,
  getFieldSlots = function(_, widths)
    local slots = {}
    for index = 1, #widths do
      slots[index] = { slotIndex = index, width = widths[index] }
    end
    return slots
  end,
  addStaticText = function(line, _, value)
    local widget = {
      lineLabel = line.label,
      textValue = value,
    }
    function widget:value(nextVal)
      if nextVal ~= nil then
        self.textValue = nextVal
      end
      return self.textValue
    end
    formState.staticTexts[#formState.staticTexts + 1] = widget
    return widget
  end,
  addNumberField = function(line, _, minVal, maxVal, getter, setter)
    local widget = {
      lineLabel = line.label,
      min = minVal,
      max = maxVal,
      get = getter,
      set = setter,
      enabled = true,
      formatter = nil,
    }
    function widget:text(fn)
      self.formatter = fn
    end
    function widget:enable(flag)
      self.enabled = flag
    end
    formState.numberFields[#formState.numberFields + 1] = widget
    return widget
  end,
  addTextButton = function(line, _, label, action)
    local widget = {
      lineLabel = line.label,
      label = label,
      action = action,
      enabled = true,
    }
    function widget:enable(flag)
      self.enabled = flag
    end
    formState.buttons[#formState.buttons + 1] = widget
    return widget
  end,
  openDialog = function(spec)
    formState.dialogs[#formState.dialogs + 1] = spec
    return spec
  end,
}

_G.lcd = {
  loadMask = function(path)
    loadedIconPath = path
    return { iconPath = path }
  end,
}

_G.model = {
  name = function()
    return "Test Model"
  end,
  dirty = function()
    dirtyCount = dirtyCount + 1
  end,
}

_G.system = {
  registerSystemTool = function(spec)
    registeredTool = spec
  end,
  getSource = function(query)
    if query.category == _G.CATEGORY_TELEMETRY_SENSOR then
      return sensorStore[query.member]
    end
    return nil
  end,
}

local module = dofile("scripts/SportIdRepair/main.lua")
local test = module._test
assertTrue(type(test) == "table", "expected _test export table")

-- 1. System tool registration and icon
module.init()
assertTrue(type(registeredTool) == "table", "tool registered")
assertEqual(registeredTool.name(), "S.Port ID Repair", "tool name")
assertEqual(loadedIconPath, "/scripts/SportIdRepair/sport_id_repair.png", "icon path")

-- 2. Variant classification & XACT App ID support
assertEqual(test.classifyVariant({ subId = 0, physId = 3, appId = 0x6803 }), "S.Port", "classify S.Port")
assertEqual(test.classifyVariant({ crsfId = 1 }), "CRSF", "classify CRSF")
assertEqual(test.classifyVariant({ subId = nil, physId = 2, appId = 0x0100 }), "DIY", "classify DIY")
assertEqual(test.classifyVariant({}), "Calculated", "classify Calculated")

local appMin, appMax = test.getSupportedAppIdRange("S.Port", 0x6803, 0)
assertEqual(appMin, 0x6800, "XACT sub 0 min")
assertEqual(appMax, 0x680F, "XACT sub 0 max")
for _, sub in ipairs({ 0, 1, 2, 4, 5, 6 }) do
  local mn, mx = test.getSupportedAppIdRange("S.Port", 0x6800, sub)
  assertEqual(mn, 0x6800, "XACT sub " .. sub .. " editable")
  assertEqual(mx, 0x680F, "XACT sub " .. sub .. " max")
end
local unsupportedMin, _ = test.getSupportedAppIdRange("S.Port", 0x6803, 3)
assertEqual(unsupportedMin, nil, "XACT sub 3 unsupported")
local nonXactMin, _ = test.getSupportedAppIdRange("S.Port", 0xF108, 0)
assertEqual(nonXactMin, nil, "non-XACT appId read-only")
local diyMin, _ = test.getSupportedAppIdRange("DIY", 0x6800, 0)
assertEqual(diyMin, nil, "DIY appId read-only")

-- 3. Sensor enumeration with mixed variants, empty slots, and pcall guard
sensorStore = {}
local s0 = makeSensor({ name = "Throttle amps", module = 0, band = 1, subId = 0, physId = 3, appId = 0x6803 })
local s1 = makeSensor({ name = "Bench DIY", module = 0, band = 0, subId = nil, physId = 2, appId = 0x0100 })
local s2 = makeSensor({ name = "---" })
local s3 = makeSensor({ name = "Consumption" })
local s4 = makeSensor({ name = "LinkQ", crsfId = 1 })
local s5 =
  makeSensor({ name = "BrokenSub", module = 0, band = 1, subId = 0, physId = 5, appId = 0xF108, throwOnRead = "subId" })
sensorStore[0] = s0
sensorStore[1] = s1
sensorStore[2] = s2
sensorStore[3] = s3
sensorStore[4] = s4
sensorStore[5] = s5

local list = test.enumerateSensors()
assertEqual(#list, 5, "enumerated non-empty sensors across gap")
assertEqual(list[1].variant, "S.Port", "slot 0 S.Port")
assertTrue(list[1].editable and list[1].appIdEditable, "slot 0 editable + XACT")
assertEqual(list[2].variant, "DIY", "slot 1 DIY")
assertTrue(not list[2].editable, "slot 1 read-only")
assertEqual(list[3].variant, "Calculated", "slot 3 Calculated")
assertTrue(not list[3].editable, "slot 3 read-only")
assertEqual(list[4].variant, "CRSF", "slot 4 CRSF")
assertTrue(not list[4].editable, "slot 4 read-only")
assertEqual(list[5].variant, "DIY", "pcall guard degrades safely when subId throws")

-- 4. Enumeration beyond 96 sensors (matching xact-matrix.bin scale)
sensorStore = {}
for m = 0, 95 do
  sensorStore[m] = makeSensor({
    name = string.format("X%02d", m),
    module = 0,
    band = 1,
    subId = 0,
    physId = 3,
    appId = 0x6800 + (m % 16),
  })
end
sensorStore[96] = makeSensor({ name = "---" })
local largeList = test.enumerateSensors()
assertEqual(#largeList, 96, "enumerates all 96 sensors")
assertEqual(largeList[96].slot, 95, "last slot is 95")

-- 5. Conflict detection & bounds validation
sensorStore = {}
local c0, c0State = makeSensor({ name = "Twin A", module = 0, band = 1, subId = 1, physId = 3, appId = 0x6802 })
local c1, c1State = makeSensor({ name = "Twin B", module = 0, band = 1, subId = 1, physId = 3, appId = 0x6803 })
local c2 = makeSensor({ name = "Other Mod", module = 1, band = 1, subId = 1, physId = 3, appId = 0x6802 })
local c3 = makeSensor({ name = "Other Band", module = 0, band = 0, subId = 1, physId = 3, appId = 0x6802 })
local c4 = makeSensor({ name = "Other Sub", module = 0, band = 1, subId = 2, physId = 3, appId = 0x6802 })
local c5 = makeSensor({ name = "DIY Same", module = 0, band = 1, subId = nil, physId = 3, appId = 0x6802 })
local c6 = makeSensor({ name = "VFAS", module = 0, band = 1, subId = 0, physId = 2, appId = 0x0210 })
sensorStore[0] = c0
sensorStore[1] = c1
sensorStore[2] = c2
sensorStore[3] = c3
sensorStore[4] = c4
sensorStore[5] = c5
sensorStore[6] = c6

local sensors = test.enumerateSensors()
assertEqual(#test.findConflicts(sensors, 1, 3, 0x6802), 1, "same key conflicts with slot 0")
assertEqual(test.findConflicts(sensors, 1, 3, 0x6802)[1].slot, 0, "conflict reports slot 0")
assertEqual(#test.findConflicts(sensors, 0, 3, 0x6802), 0, "self slot does not conflict")
assertEqual(#test.findConflicts(sensors, 1, 4, 0x6802), 0, "different physId does not conflict")

local okMin, _ = test.validateRepair(sensors[1], 0x00, 0x6800)
local okMax, _ = test.validateRepair(sensors[1], 0x1B, 0x680F)
local okNeg, _ = test.validateRepair(sensors[1], -1, 0x6802)
local okOver, _ = test.validateRepair(sensors[1], 0x1C, 0x6802)
local okFloat, _ = test.validateRepair(sensors[1], 3.5, 0x6802)
local okNonXactApp, _ = test.validateRepair(sensors[7], 0x05, 0x0211)
local okNonXactPhys, _ = test.validateRepair(sensors[7], 0x05, 0x0210)
local okDiy, _ = test.validateRepair(sensors[6], 0x05, 0x6802)
assertTrue(okMin and okMax, "0x00 and 0x1B physical bounds valid")
assertTrue(not okNeg and not okOver and not okFloat, "invalid physical IDs rejected")
assertTrue(not okNonXactApp, "non-XACT appId change rejected")
assertTrue(okNonXactPhys, "non-XACT physId change allowed when appId unchanged")
assertTrue(not okDiy, "DIY edit rejected")

-- 6. applyRepair: no-op, conflict block, conflict confirm, rollback
dirtyCount = 0
local noopRes = test.applyRepair(sensors, 1, 3, 0x6803)
assertTrue(noopRes.ok and not noopRes.changed, "unchanged IDs are no-op")
assertEqual(dirtyCount, 0, "no-op does not dirty model")
assertEqual(c1State.setCalls, 0, "no-op does not call setters")

local blockedRes = test.applyRepair(sensors, 1, 3, 0x6802)
assertTrue(not blockedRes.ok and blockedRes.conflict, "conflict blocks apply without confirmation")
assertEqual(c1State.appId, 0x6803, "blocked apply does not mutate appId")
assertEqual(dirtyCount, 0, "blocked apply does not dirty model")

local confirmedRes = test.applyRepair(sensors, 1, 3, 0x6802, { confirmConflict = true })
assertTrue(confirmedRes.ok and confirmedRes.changed and confirmedRes.conflictConfirmed, "confirmed conflict succeeds")
assertEqual(c1State.appId, 0x6802, "confirmed conflict updates appId")
assertEqual(dirtyCount, 1, "confirmed conflict marks model dirty")

-- Rollback on appId write failure after physId write
local rbSrc, rbState = makeSensor({
  name = "RB",
  module = 0,
  band = 1,
  subId = 0,
  physId = 3,
  appId = 0x6803,
  failAppWrite = true,
})
sensorStore = { [0] = rbSrc }
local rbSensors = test.enumerateSensors()
local rbRes = test.applyRepair(rbSensors, 0, 7, 0x6802)
assertTrue(not rbRes.ok, "appId failure returns error")
assertEqual(rbState.physId, 3, "physId rolled back on appId write error")

-- Rollback on read-back mismatch
local mmSrc, mmState = makeSensor({
  name = "MM",
  module = 0,
  band = 1,
  subId = 0,
  physId = 3,
  appId = 0x6803,
  mismatchApp = true,
})
sensorStore = { [0] = mmSrc }
local mmSensors = test.enumerateSensors()
local mmRes = test.applyRepair(mmSensors, 0, 8, 0x6802)
assertTrue(not mmRes.ok, "read-back mismatch returns error")
assertEqual(mmState.physId, 3, "physId rolled back on read-back mismatch")

-- 7. Native form UI workflow: empty list, populated list, edit, conflict dialog Cancel & Apply Anyway
sensorStore = {}
resetFormMock()
local emptyState = test.create()
assertEqual(#emptyState.sensors, 0, "empty model yields 0 sensors")
assertEqual(formState.staticTexts[2].textValue, "No telemetry sensors found in active model.", "empty state copy")

sensorStore = {
  [0] = makeSensor({ name = "Twin A", module = 0, band = 1, subId = 1, physId = 3, appId = 0x6802 }),
  [1] = makeSensor({ name = "Twin B", module = 0, band = 1, subId = 1, physId = 3, appId = 0x6803 }),
  [2] = makeSensor({ name = "Bench DIY", module = 0, band = 0, subId = nil, physId = 2, appId = 0x0100 }),
}
local _, twinBState = sensorStore[1], nil
-- Capture state via getter
local origTwinBApp = sensorStore[1]:appId()
assertEqual(origTwinBApp, 0x6803, "initial Twin B appId")

resetFormMock()
dirtyCount = 0
local uiState = test.create()
assertEqual(#uiState.sensors, 3, "3 sensors in UI list")

local function findButton(label)
  for _, btn in ipairs(formState.buttons) do
    if btn.label == label then
      return btn
    end
  end
  return nil
end

local editButtons = {}
for _, btn in ipairs(formState.buttons) do
  if btn.label == "Edit" or btn.label == "Info" then
    editButtons[#editButtons + 1] = btn
  end
end
assertEqual(#editButtons, 3, "3 row action buttons rendered")
assertEqual(editButtons[3].label, "Info", "DIY row shows Info button")

-- Open Twin B (row 2)
editButtons[2].action()
assertEqual(#formState.numberFields, 2, "XACT S.Port row renders Phys and App NumberFields")
local applyBtn = findButton("Apply")
assertTrue(applyBtn and not applyBtn.enabled, "Apply disabled before edits")

-- Change App ID to 0x6802 (conflicts with Twin A)
formState.numberFields[2].set(0x6802)
assertTrue(applyBtn.enabled, "Apply enabled after draft change")
local statusWidget = formState.staticTexts[#formState.staticTexts]
assertTrue(statusWidget.textValue:find("CONFLICT:", 1, true) ~= nil, "live Status shows conflict")

-- Click Apply -> opens dialog; click Cancel -> no mutation
applyBtn.action()
assertEqual(#formState.dialogs, 1, "conflict opens confirmation dialog")
formState.dialogs[1].buttons[1].action()
assertEqual(sensorStore[1]:appId(), 0x6803, "Cancel keeps original appId")
assertEqual(dirtyCount, 0, "Cancel does not dirty model")

-- Click Apply Anyway -> commits and returns to list view
formState.dialogs[1].buttons[2].action()
assertEqual(sensorStore[1]:appId(), 0x6802, "Apply Anyway updates appId")
assertEqual(dirtyCount, 1, "Apply Anyway marks model dirty")
assertTrue(uiState.lastNotice:find("Updated #1 Twin B", 1, true) ~= nil, "notice banner updated")

-- Reset button restores original values
editButtons = {}
for _, btn in ipairs(formState.buttons) do
  if btn.label == "Edit" then
    editButtons[#editButtons + 1] = btn
  end
end
editButtons[1].action()
formState.numberFields[1].set(9)
assertEqual(uiState.draftPhysId, 9, "draft Phys updated")
findButton("Reset").action()
assertEqual(uiState.draftPhysId, 3, "Reset restores original Phys")

-- Back button returns to list; Info view for DIY has Back button and no NumberFields
findButton("Back").action()
findButton("Info").action()
assertEqual(#formState.numberFields, 0, "DIY Info view has no editable NumberFields")
findButton("Back").action()

realPrint("sport_id_repair lua tests passed")
