local TOOL_NAME = "S.Port ID Repair"
local ICON_PATHS = {
  "/scripts/SportIdRepair/sport_id_repair.png",
  "/SCRIPTS/SportIdRepair/sport_id_repair.png",
  "sport_id_repair.png",
}

local PHYS_ID_MIN = 0x00
local PHYS_ID_MAX = 0x1B
local XACT_APP_ID_MIN = 0x6800
local XACT_APP_ID_MAX = 0x680F
local XACT_EDITABLE_SUB_IDS = {
  [0] = true,
  [1] = true,
  [2] = true,
  [4] = true,
  [5] = true,
  [6] = true,
}

local MAX_SCAN_MEMBER = 255
local SCAN_WARMUP = 16
local SCAN_EMPTY_BREAK = 16
local TELEMETRY_CATEGORY_KEYS = {
  "CATEGORY_TELEMETRY_SENSOR",
  "CATEGORY_TELEMETRY",
  "CATEGORY_SENSOR",
  "CATEGORY_SENSORS",
}

local function safePrint(line)
  if type(print) == "function" then
    pcall(print, line)
  end
end

local function safeCall(fn, ...)
  if type(fn) ~= "function" then
    return nil
  end
  local ok, result = pcall(fn, ...)
  if ok then
    return result
  end
  return nil
end

local function readFieldDirect(subject, key)
  local member = subject[key]
  if type(member) == "function" then
    return member(subject)
  end
  return member
end

local function readMember(subject, key)
  if subject == nil then
    return nil
  end
  local ok, value = pcall(readFieldDirect, subject, key)
  if ok then
    return value
  end
  return nil
end

local function readSensorFieldsFast(source)
  local name = readFieldDirect(source, "name")
  if type(name) ~= "string" or name == "" or name == "---" then
    return false
  end
  local subId = readFieldDirect(source, "subId")
  local physId = readFieldDirect(source, "physId")
  local appId = readFieldDirect(source, "appId")
  local module = readFieldDirect(source, "module")
  local band = readFieldDirect(source, "band")
  local crsfId = nil
  if subId == nil and physId == nil and appId == nil then
    crsfId = readFieldDirect(source, "crsfId")
  end
  return true, name, module, band, subId, physId, appId, crsfId
end

local function indexField(subject, key)
  return subject[key]
end

local function writeMember(subject, key, value)
  if subject == nil then
    return false, "sensor source is unavailable"
  end
  local ok, member = pcall(indexField, subject, key)
  if not ok or type(member) ~= "function" then
    return false, string.format("sensor setter '%s' is unavailable", tostring(key))
  end
  local callOk, callErr = pcall(member, subject, value)
  if not callOk then
    return false, tostring(callErr or "setter failed")
  end
  return true, nil
end

local function toInt(value)
  if type(value) == "number" then
    if value ~= value or value == math.huge or value == -math.huge then
      return nil
    end
    if value == math.floor(value) then
      return math.floor(value)
    end
    return nil
  end
  if type(value) == "string" then
    local trimmed = value:gsub("^%s+", ""):gsub("%s+$", "")
    if trimmed == "" then
      return nil
    end
    local num = tonumber(trimmed)
    if num and num == math.floor(num) then
      return math.floor(num)
    end
  end
  return nil
end

local function formatHex(value, width)
  local numeric = toInt(value)
  if numeric == nil then
    return "--"
  end
  if numeric < 0 then
    numeric = 0
  end
  return string.format("%0" .. tostring(width) .. "X", numeric)
end

local function loadIcon()
  if type(lcd) ~= "table" or type(lcd.loadMask) ~= "function" then
    return nil
  end
  for _, path in ipairs(ICON_PATHS) do
    local ok, icon = pcall(lcd.loadMask, path)
    if ok and icon then
      return icon
    end
  end
  return nil
end

local function resolveTelemetryCategory()
  for _, key in ipairs(TELEMETRY_CATEGORY_KEYS) do
    local val = rawget(_G, key)
    if type(val) == "number" then
      return val
    end
  end
  return nil
end

local function classifyVariant(record)
  if type(record) ~= "table" then
    return "Unknown"
  end
  if record.subId ~= nil and record.physId ~= nil and record.appId ~= nil then
    return "S.Port"
  end
  if record.crsfId ~= nil then
    return "CRSF"
  end
  if record.subId == nil and record.physId ~= nil and record.appId ~= nil then
    return "DIY"
  end
  if record.subId == nil and record.physId == nil and record.appId == nil and record.crsfId == nil then
    return "Calculated"
  end
  return "Unknown"
end

local function getSupportedAppIdRange(variant, appId, subId)
  if variant ~= "S.Port" then
    return nil, nil
  end
  local appNum = toInt(appId)
  local subNum = toInt(subId)
  if appNum == nil or subNum == nil then
    return nil, nil
  end
  if appNum >= XACT_APP_ID_MIN and appNum <= XACT_APP_ID_MAX and XACT_EDITABLE_SUB_IDS[subNum] then
    return XACT_APP_ID_MIN, XACT_APP_ID_MAX
  end
  return nil, nil
end

local function fastInt(value)
  if type(value) == "number" then
    return value
  end
  return toInt(value)
end

local function buildSensorRecord(slot, source)
  local ok, active, name, module, band, subId, physId, appId, crsfId = pcall(readSensorFieldsFast, source)
  if ok then
    if not active then
      return nil
    end
  else
    name = readMember(source, "name")
    if type(name) ~= "string" or name == "" or name == "---" then
      return nil
    end
    subId = readMember(source, "subId")
    physId = readMember(source, "physId")
    appId = readMember(source, "appId")
    module = readMember(source, "module")
    band = readMember(source, "band")
    if subId == nil and physId == nil and appId == nil then
      crsfId = readMember(source, "crsfId")
    end
  end

  local subNum = fastInt(subId)
  local physNum = fastInt(physId)
  local appNum = fastInt(appId)
  local record = {
    slot = slot,
    source = source,
    name = name,
    module = fastInt(module),
    band = fastInt(band),
    subId = subNum,
    physId = physNum,
    appId = appNum,
    crsfId = fastInt(crsfId),
  }
  record.variant = classifyVariant(record)
  record.editable = record.variant == "S.Port"
  if
    record.editable
    and appNum ~= nil
    and subNum ~= nil
    and appNum >= XACT_APP_ID_MIN
    and appNum <= XACT_APP_ID_MAX
    and XACT_EDITABLE_SUB_IDS[subNum]
  then
    record.appIdMin = XACT_APP_ID_MIN
    record.appIdMax = XACT_APP_ID_MAX
    record.appIdEditable = true
  else
    record.appIdMin = nil
    record.appIdMax = nil
    record.appIdEditable = false
  end
  return record
end

local function enumerateSensors(maxMember)
  if type(system) ~= "table" or type(system.getSource) ~= "function" then
    return {}
  end
  local category = resolveTelemetryCategory()
  if category == nil then
    return {}
  end

  local limit = toInt(maxMember) or MAX_SCAN_MEMBER
  local sensors = {}
  local emptyRun = 0
  for member = 0, limit do
    local source = safeCall(system.getSource, { category = category, member = member })
    local record = source and buildSensorRecord(member, source) or nil
    if record then
      sensors[#sensors + 1] = record
      emptyRun = 0
    else
      emptyRun = emptyRun + 1
      if member >= SCAN_WARMUP and emptyRun >= SCAN_EMPTY_BREAK then
        break
      end
    end
  end
  return sensors
end

local function findSensorBySlot(sensors, slot)
  if type(sensors) ~= "table" then
    return nil
  end
  for _, sensor in ipairs(sensors) do
    if sensor.slot == slot then
      return sensor
    end
  end
  return nil
end

local function findConflicts(sensors, targetSlot, proposedPhysId, proposedAppId)
  local conflicts = {}
  local target = findSensorBySlot(sensors, targetSlot)
  if not target or target.variant ~= "S.Port" then
    return conflicts
  end

  local phys = toInt(proposedPhysId)
  local app = toInt(proposedAppId)
  if phys == nil or app == nil then
    return conflicts
  end

  for _, other in ipairs(sensors) do
    if
      other.slot ~= targetSlot
      and other.variant == "S.Port"
      and other.module == target.module
      and other.band == target.band
      and other.subId == target.subId
      and other.physId == phys
      and other.appId == app
    then
      conflicts[#conflicts + 1] = other
    end
  end
  return conflicts
end

local function validateRepair(sensor, newPhysId, newAppId)
  if type(sensor) ~= "table" then
    return false, "Sensor slot not found."
  end
  if sensor.variant ~= "S.Port" or not sensor.editable then
    return false, string.format("Slot #%d (%s) is %s and read-only.", sensor.slot, sensor.name, sensor.variant)
  end

  local phys = toInt(newPhysId)
  if phys == nil or phys < PHYS_ID_MIN or phys > PHYS_ID_MAX then
    return false, "Physical ID must be an integer between 00 and 1B."
  end

  local app = toInt(newAppId)
  if app == nil then
    return false, "Application ID must be an integer."
  end

  if app ~= sensor.appId then
    if not sensor.appIdEditable or not sensor.appIdMin or not sensor.appIdMax then
      return false,
        string.format("Application ID %s (Sub-ID %s) is read-only.", formatHex(sensor.appId, 4), tostring(sensor.subId))
    end
    if app < sensor.appIdMin or app > sensor.appIdMax then
      return false,
        string.format("Application ID must be in %04X..%04X for XACT sensors.", sensor.appIdMin, sensor.appIdMax)
    end
  end

  return true, nil
end

local function formatConflictMessage(conflicts)
  if type(conflicts) ~= "table" or #conflicts == 0 then
    return ""
  end
  local parts = {}
  local limit = math.min(#conflicts, 3)
  for index = 1, limit do
    local item = conflicts[index]
    parts[#parts + 1] = string.format("#%d %s", item.slot, item.name)
  end
  if #conflicts > limit then
    parts[#parts + 1] = string.format("+%d more", #conflicts - limit)
  end
  return "Duplicate S.Port key matches " .. table.concat(parts, ", ")
end

local function rollbackIds(source, changePhys, prevPhys, changeApp, prevApp)
  if changePhys then
    writeMember(source, "physId", prevPhys)
  end
  if changeApp then
    writeMember(source, "appId", prevApp)
  end
end

local function applyRepair(sensors, targetSlot, newPhysId, newAppId, options)
  options = options or {}
  local sensor = findSensorBySlot(sensors, targetSlot)
  local valid, errMsg = validateRepair(sensor, newPhysId, newAppId)
  if not valid then
    return { ok = false, message = errMsg }
  end

  local phys = toInt(newPhysId)
  local app = toInt(newAppId)
  local prevPhys = sensor.physId
  local prevApp = sensor.appId
  local changePhys = phys ~= prevPhys
  local changeApp = app ~= prevApp

  if not changePhys and not changeApp then
    return {
      ok = true,
      changed = false,
      message = "No changes to apply.",
    }
  end

  local conflicts = findConflicts(sensors, targetSlot, phys, app)
  if #conflicts > 0 and not options.confirmConflict then
    return {
      ok = false,
      conflict = true,
      conflicts = conflicts,
      message = formatConflictMessage(conflicts),
    }
  end

  if changePhys then
    local okPhys, writeErr = writeMember(sensor.source, "physId", phys)
    if not okPhys then
      return { ok = false, message = "Failed to set Physical ID: " .. tostring(writeErr) }
    end
  end

  if changeApp then
    local okApp, writeErr = writeMember(sensor.source, "appId", app)
    if not okApp then
      rollbackIds(sensor.source, changePhys, prevPhys, false, prevApp)
      return { ok = false, message = "Failed to set Application ID: " .. tostring(writeErr) }
    end
  end

  local readPhys = toInt(readMember(sensor.source, "physId"))
  local readApp = toInt(readMember(sensor.source, "appId"))
  if readPhys ~= phys or readApp ~= app then
    rollbackIds(sensor.source, changePhys, prevPhys, changeApp, prevApp)
    return {
      ok = false,
      message = string.format(
        "Read-back mismatch (expected %s/%s, got %s/%s).",
        formatHex(phys, 2),
        formatHex(app, 4),
        formatHex(readPhys, 2),
        formatHex(readApp, 4)
      ),
    }
  end

  local dirtyOk = false
  if type(model) == "table" and type(model.dirty) == "function" then
    dirtyOk = pcall(model.dirty)
  end

  sensor.physId = phys
  sensor.appId = app

  return {
    ok = true,
    changed = true,
    dirty = dirtyOk,
    conflictConfirmed = #conflicts > 0,
    prevPhysId = prevPhys,
    prevAppId = prevApp,
    physId = phys,
    appId = app,
    message = string.format(
      "Updated #%d %s: %s/%s -> %s/%s",
      sensor.slot,
      sensor.name,
      formatHex(prevPhys, 2),
      formatHex(prevApp, 4),
      formatHex(phys, 2),
      formatHex(app, 4)
    ),
  }
end

local function formatSensorRowSummary(sensor)
  if type(sensor) ~= "table" then
    return ""
  end
  if sensor.variant == "S.Port" then
    return string.format(
      "S.Port M%s B%s S%s  %s/%s",
      tostring(sensor.module or "?"),
      tostring(sensor.band or "?"),
      tostring(sensor.subId or "?"),
      formatHex(sensor.physId, 2),
      formatHex(sensor.appId, 4)
    )
  end
  if sensor.variant == "DIY" then
    return string.format(
      "DIY M%s B%s  %s/%s",
      tostring(sensor.module or "?"),
      tostring(sensor.band or "?"),
      formatHex(sensor.physId, 2),
      formatHex(sensor.appId, 4)
    )
  end
  if sensor.variant == "CRSF" then
    return string.format("CRSF ID %s (read-only)", tostring(sensor.crsfId or "?"))
  end
  if sensor.variant == "Calculated" then
    return "Calculated (read-only)"
  end
  return tostring(sensor.variant) .. " (read-only)"
end

local function formatRouteSummary(sensor)
  if sensor.variant == "S.Port" then
    return string.format(
      "Module %s, Band %s, Sub-ID %s",
      tostring(sensor.module or "?"),
      tostring(sensor.band or "?"),
      tostring(sensor.subId or "?")
    )
  end
  if sensor.variant == "DIY" then
    return string.format("Module %s, Band %s (DIY)", tostring(sensor.module or "?"), tostring(sensor.band or "?"))
  end
  if sensor.variant == "CRSF" then
    return string.format("CRSF ID %s", tostring(sensor.crsfId or "?"))
  end
  return "N/A"
end

local function countEditableSensors(sensors)
  local count = 0
  for _, sensor in ipairs(sensors) do
    if sensor.editable then
      count = count + 1
    end
  end
  return count
end

local function activeModelName()
  if type(model) == "table" and type(model.name) == "function" then
    local name = safeCall(model.name)
    if type(name) == "string" and name ~= "" then
      return name
    end
  end
  return "Active Model"
end

local function setFieldValue(field, value)
  if field and type(field.value) == "function" then
    pcall(field.value, field, value)
  end
end

local function setFieldEnabled(field, enabled)
  if field and type(field.enable) == "function" then
    pcall(field.enable, field, enabled and true or false)
  end
end

local function setFieldTextFormatter(field, formatter)
  if field and type(field.text) == "function" then
    pcall(field.text, field, formatter)
  end
end

local renderListView
local renderDetailView

local function computeStatusText(state, sensor)
  if state.draftPhysId == sensor.physId and state.draftAppId == sensor.appId then
    return "No changes"
  end
  local conflicts = findConflicts(state.sensors, sensor.slot, state.draftPhysId, state.draftAppId)
  if #conflicts > 0 then
    return "CONFLICT: " .. formatConflictMessage(conflicts)
  end
  return string.format(
    "Ready: %s/%s -> %s/%s",
    formatHex(sensor.physId, 2),
    formatHex(sensor.appId, 4),
    formatHex(state.draftPhysId, 2),
    formatHex(state.draftAppId, 4)
  )
end

local function performApplyFromUi(state, sensor, confirmConflict, statusField)
  local res =
    applyRepair(state.sensors, sensor.slot, state.draftPhysId, state.draftAppId, { confirmConflict = confirmConflict })
  if res.ok and res.changed then
    state.sensors = enumerateSensors()
    state.selectedSlot = nil
    state.lastNotice = res.message
    renderListView(state)
    return
  end
  if res.ok then
    setFieldValue(statusField, res.message)
    return
  end
  setFieldValue(statusField, "Error: " .. tostring(res.message))
end

renderDetailView = function(state, slot)
  local sensor = findSensorBySlot(state.sensors, slot)
  if not sensor then
    state.selectedSlot = nil
    renderListView(state)
    return
  end

  state.selectedSlot = slot
  state.draftPhysId = sensor.physId
  state.draftAppId = sensor.appId

  if type(form) ~= "table" or type(form.clear) ~= "function" then
    return
  end
  form.clear()

  local sensorLine = form.addLine("Sensor")
  form.addStaticText(sensorLine, nil, string.format("#%d %s (%s)", sensor.slot, sensor.name, sensor.variant))

  local routeLine = form.addLine("Route")
  form.addStaticText(routeLine, nil, formatRouteSummary(sensor))

  local currentLine = form.addLine("Current IDs")
  if sensor.physId ~= nil or sensor.appId ~= nil then
    form.addStaticText(
      currentLine,
      nil,
      string.format("Phys %s, App %s", formatHex(sensor.physId, 2), formatHex(sensor.appId, 4))
    )
  else
    form.addStaticText(currentLine, nil, "None")
  end

  if not sensor.editable then
    local roLine = form.addLine("Mode")
    form.addStaticText(roLine, nil, string.format("%s sensors are read-only", sensor.variant))

    local backLine = form.addLine("")
    form.addTextButton(backLine, nil, "Back", function()
      state.selectedSlot = nil
      renderListView(state)
    end)
    return
  end

  local statusField = nil
  local applyButton = nil

  local function refreshEditState()
    setFieldValue(statusField, computeStatusText(state, sensor))
    local dirty = state.draftPhysId ~= sensor.physId or state.draftAppId ~= sensor.appId
    setFieldEnabled(applyButton, dirty)
  end

  local physLine = form.addLine("Physical ID (00-1B)")
  local physField = form.addNumberField(physLine, nil, PHYS_ID_MIN, PHYS_ID_MAX, function()
    return state.draftPhysId or PHYS_ID_MIN
  end, function(value)
    local parsed = toInt(value)
    if parsed ~= nil and parsed >= PHYS_ID_MIN and parsed <= PHYS_ID_MAX then
      state.draftPhysId = parsed
      refreshEditState()
    end
  end)
  setFieldTextFormatter(physField, function(value)
    return formatHex(value, 2)
  end)

  local appLine = form.addLine("Application ID")
  if sensor.appIdEditable then
    local appField = form.addNumberField(appLine, nil, sensor.appIdMin, sensor.appIdMax, function()
      return state.draftAppId or sensor.appIdMin
    end, function(value)
      local parsed = toInt(value)
      if parsed ~= nil and parsed >= sensor.appIdMin and parsed <= sensor.appIdMax then
        state.draftAppId = parsed
        refreshEditState()
      end
    end)
    setFieldTextFormatter(appField, function(value)
      return formatHex(value, 4)
    end)
  else
    form.addStaticText(appLine, nil, string.format("%s (read-only)", formatHex(sensor.appId, 4)))
  end

  local statusLine = form.addLine("Status")
  statusField = form.addStaticText(statusLine, nil, computeStatusText(state, sensor))

  local actionLine = form.addLine("")
  local slots = form.getFieldSlots(actionLine, { 0, 0, 0 })
  form.addTextButton(actionLine, slots[1], "Back", function()
    state.selectedSlot = nil
    renderListView(state)
  end)
  form.addTextButton(actionLine, slots[2], "Reset", function()
    renderDetailView(state, sensor.slot)
  end)
  applyButton = form.addTextButton(actionLine, slots[3], "Apply", function()
    local conflicts = findConflicts(state.sensors, sensor.slot, state.draftPhysId, state.draftAppId)
    if #conflicts > 0 and type(form.openDialog) == "function" then
      form.openDialog({
        title = "Duplicate S.Port Key",
        message = formatConflictMessage(conflicts) .. "\n\nApply anyway?",
        width = 400,
        options = rawget(_G, "TEXT_LEFT"),
        buttons = {
          {
            label = "Cancel",
            action = function()
              return true
            end,
          },
          {
            label = "Apply Anyway",
            action = function()
              performApplyFromUi(state, sensor, true, statusField)
              return true
            end,
          },
        },
      })
      return
    end
    performApplyFromUi(state, sensor, false, statusField)
  end)
  setFieldEnabled(applyButton, false)
end

renderListView = function(state)
  if type(form) ~= "table" or type(form.clear) ~= "function" then
    return
  end
  form.clear()

  local headerLine = form.addLine(activeModelName())
  local headerSlots = form.getFieldSlots(headerLine, { 0, 96 })
  form.addStaticText(
    headerLine,
    headerSlots[1],
    string.format("%d sensors (%d S.Port)", #state.sensors, countEditableSensors(state.sensors))
  )
  form.addTextButton(headerLine, headerSlots[2], "Refresh", function()
    state.sensors = enumerateSensors()
    state.lastNotice = string.format("Refreshed (%d sensors)", #state.sensors)
    renderListView(state)
  end)

  if type(state.lastNotice) == "string" and state.lastNotice ~= "" then
    local noticeLine = form.addLine("Notice")
    form.addStaticText(noticeLine, nil, state.lastNotice)
  end

  if #state.sensors == 0 then
    local emptyLine = form.addLine("Sensors")
    form.addStaticText(emptyLine, nil, "No telemetry sensors found in active model.")
    return
  end

  for _, sensor in ipairs(state.sensors) do
    local rowLine = form.addLine(string.format("#%d %s", sensor.slot, sensor.name))
    local slots = form.getFieldSlots(rowLine, { 0, 88 })
    form.addStaticText(rowLine, slots[1], formatSensorRowSummary(sensor))
    form.addTextButton(rowLine, slots[2], sensor.editable and "Edit" or "Info", function()
      renderDetailView(state, sensor.slot)
    end)
  end
end

local function create()
  local state = {
    sensors = enumerateSensors(),
    selectedSlot = nil,
    draftPhysId = nil,
    draftAppId = nil,
    lastNotice = nil,
  }
  renderListView(state)
  return state
end

local function close()
  return nil
end

local function init()
  if type(system) ~= "table" or type(system.registerSystemTool) ~= "function" then
    safePrint("[SportIdRepair] system.registerSystemTool unavailable")
    return
  end

  local ok, err = pcall(system.registerSystemTool, {
    name = function()
      return TOOL_NAME
    end,
    icon = loadIcon(),
    create = create,
    close = close,
  })
  if not ok then
    safePrint("[SportIdRepair] registerSystemTool failed: " .. tostring(err))
  end
end

local module = { init = init }
if rawget(_G, "__SPORT_ID_REPAIR_TEST__") then
  module._test = {
    classifyVariant = classifyVariant,
    getSupportedAppIdRange = getSupportedAppIdRange,
    enumerateSensors = enumerateSensors,
    findConflicts = findConflicts,
    validateRepair = validateRepair,
    applyRepair = applyRepair,
    formatSensorRowSummary = formatSensorRowSummary,
    formatConflictMessage = formatConflictMessage,
    create = create,
    renderListView = renderListView,
    renderDetailView = renderDetailView,
    init = init,
  }
end

return module
