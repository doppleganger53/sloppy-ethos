-- Runs only in an isolated WebSimulator model. Keep native sensor reads,
-- drawing, configuration parsing and event dispatch in the script under test.
return function(project, sport)
  local directory = "/scripts/" .. project .. "/"
  local subject = assert(dofile(directory .. "subject.lua"))
  local sensor

  local function addSensor()
    if sport then
      sensor = assert(model.createSensor({ type = SENSOR_TYPE_SPORT, appId = 0x0210, physId = 0x10 }))
    else
      -- ETHOS 1.6 has no simulator S.Port injection export.
      sensor = assert(model.createSensor({ type = SENSOR_TYPE_DIY }))
      sensor:unit(UNIT_VOLT)
      sensor:decimals(1)
      sensor:appId(0x0210)
      sensor:physId(0x10)
      sensor:value(5)
    end
    sensor:name("LabVolt")
  end

  local function create(def)
    if project == "SportIdRepair" then
      local source = assert(model.createSensor({ type = SENSOR_TYPE_SPORT, appId = 0x0210, physId = 0x10 }))
      source:name("LabVolt")
      local add = form.addStaticText
      form.addStaticText = function(line, slot, text, ...)
        local result = add(line, slot, text, ...)
        print("LAB", "field", text)
        return result
      end
    end
    local state = def.create()
    if project == "BoundryMap" or project == "SensorList" then
      local read = storage.read
      storage.read = function(key)
        if key == "cfg" then
          return "Grid.png|"
        elseif key == "displayValue" then
          return 1
        end
      end
      def.read(state)
      storage.read = read
    end
    print("LAB", "window", lcd.getWindowSize())
    print("LAB", "created", project)
    return state
  end

  local function event(def, state, category, value, x, y)
    if category == EVT_TOUCH then
      print("LAB", "touch", value)
      if project == "SensorList" and value == 16640 then
        if not sensor then
          addSensor()
        elseif not sport then
          sensor:value(6)
        end
      elseif project == "ethos_events" then
        local switch = system.getSource({ category = CATEGORY_SWITCH, member = 0 })
        print("LAB", "switch", switch:name(), switch:value())
      end
    end
    local before = state.lines
    local handled = def.event(state, category, value, x, y)
    if project == "SmartMapper" and state.lines ~= before then
      print("LAB", "rerun", state.lines[1])
    end
    return handled
  end

  local function observe(def)
    local tool = {
      name = def.name,
      icon = def.icon or lcd.loadMask(directory .. "lab.png"),
      create = function()
        return create(def)
      end,
      wakeup = def.wakeup,
      close = def.close,
    }
    if def.event then
      tool.event = function(...)
        return event(def, ...)
      end
    end
    if def.paint then
      local draw = lcd.drawText
      lcd.drawText = function(x, y, text, ...)
        print("LAB", "text", text)
        -- Keep the probe report intact. Normalize only the two volatile
        -- fields sent to the display for the visual comparison.
        if project == "SmartMapper" then
          text = text:gsub("^Captured: .+$", "Captured: YYYY-MM-DD HH:MM:SS")
          text = text:gsub("(: 0x)%x+%)", "%1xxxxxx)")
        end
        draw(x, y, text, ...)
        if lcd.getTextSize and select("#", ...) == 0 then
          local width, height = lcd.getTextSize(text)
          print("LAB", "box", x, y, width, height)
        end
      end
      tool.paint = function(state)
        print("LAB", "begin")
        def.paint(state)
        print("LAB", "painted")
      end
    end
    return tool
  end

  local function init()
    -- A fresh model has no widget zones configured. Register the real widget
    -- and expose its callbacks in an additional, fixed-size system tool.
    local widget, tool = system.registerWidget, system.registerSystemTool
    system.registerWidget = function(def)
      local result = widget(def)
      assert(result ~= false, "registerWidget failed")
      assert(tool(observe(def)) ~= false, "registerSystemTool failed")
      print("LAB", "registered", "widget")
      return result
    end
    system.registerSystemTool = function(def)
      local result = tool(observe(def))
      assert(result ~= false, "registerSystemTool failed")
      print("LAB", "registered", "tool")
      return result
    end
    subject.init()
    system.registerWidget, system.registerSystemTool = widget, tool
  end

  return { init = init }
end
