-- What our windows need besides GnomeLink's fake game. Unknown methods do nothing, unknown fields stay nil.
local M = getmetatable(UIParent).__index
setmetatable(M, { __index = function(_, name) return type(name) == "string" and name:find("^%u") and function() end or nil end })
local create, all = CreateFrame, {}
function CreateFrame(kind, name, parent, template)
  local f = create(kind, name, parent)
  f.kind, f.template = kind, template
  all[#all + 1] = f
  if name then _G[name] = f end
  return f
end
local function set(f, on)
  on = on and true or false
  if f.shown == on then return end
  f.shown = on
  local script = f.scripts and f.scripts[on and "OnShow" or "OnHide"]
  if script then script(f) end
end
function M.Show(s) set(s, true) end
function M.Hide(s) set(s, false) end
function M.SetShown(s, on) set(s, on) end
function M.IsShown(s) return s.shown end
function M.GetText(s) return s.text or "" end
function M.GetWidth(s) return s.w or 300 end
function M.GetHeight(s) return s.h or 300 end
function M.GetLeft() return 100 end
function M.GetTop() return 900 end
function M.GetEffectiveScale() return 1 end
function M.GetFrameLevel() return 1 end
function M.HookScript(s, n, f) s.scripts[n] = f end
function M.SetTitle(s, t) s.title = t end
function M.SetEnabled(s, on) s.off = not on end
local focus
function M.HasFocus(s) return focus == s end
function M.ClearFocus(s) if focus == s then focus = nil if s.scripts.OnEditFocusLost then s.scripts.OnEditFocusLost(s) end end end
function M.SetFocus(s)
  if focus == s then return end
  if focus then focus:ClearFocus() end
  focus = s
  if s.scripts.OnEditFocusGained then s.scripts.OnEditFocusGained(s) end
end
mouse = { 0, 0 }
function GetCursorPosition() return mouse[1], mouse[2] end
function M.UnregisterEvent(s, event) if s.events then s.events[event] = nil end end
function GetLocale() return "enUS" end
function GetBindingText(key) return key end
function wipe(t) for k in pairs(t) do t[k] = nil end return t end
DEFAULT_CHAT_FRAME = UIParent
local timers = {}
C_Timer = { After = function(s, f) timers[#timers + 1] = { clock + s, f } end }
local old = step
function step(seconds)
  old(seconds)
  for i = #timers, 1, -1 do if timers[i][1] <= clock then table.remove(timers, i)[2]() end end
end
STANDARD_TEXT_FONT = "Fonts\\FRIZQT__.TTF"
local font, texture = M.SetFont, M.SetTexture
function M.SetFont(s, file) return file:find("Art") and true or font(s, file) end
function M.SetTexture(s, file) s.file = file if not (file and file:find("Art")) then texture(s, file) end end
function M.SetScale(s, scale) s.scale = scale end
function M.SetAlpha(s, alpha) s.alpha = alpha end
function M.SetAllPoints(s, other) other = other or s.parent s.w, s.h = other.w, other.h end
function M.GetCenter() return 100, 100 end
function GetCurrentKeyBoardFocus() return focus end
Minimap, GameTooltip = CreateFrame("Frame"), CreateFrame("Frame")
function M.IsMouseOver(s) return mouse[1] >= 100 end
local held = {}
function hold(name, on) held[name] = on end
function IsShiftKeyDown() return held.SHIFT end
function IsControlKeyDown() return held.CTRL end
function IsAltKeyDown() return held.ALT end
fighting = false
function InCombatLockdown() return fighting end
local bound = {}
function ClearOverrideBindings() assert(not fighting) bound = {} end
function SetOverrideBindingClick(_, _, key, name) assert(not fighting) bound[key] = name end
function press(key) if bound[key] then _G[bound[key]].scripts.OnClick(_G[bound[key]]) end return bound[key] ~= nil end -- anywhere in the game
function GetBindingAction(key) return key == "SHIFT-B" and "OPENALLBAGS" or "" end
BINDING_NAME_OPENALLBAGS = "Open all bags"
taxi = false
function UnitOnTaxi() return taxi end

-- For the test
function see(text) -- is this text on the screen?
  for _, f in ipairs(everything()) do if type(f.text) == 'string' and f.text:find(text, 1, true) and f:IsVisible() then return true end end
  return false
end
local texts = {}
local function button(text, part) -- the button that this text stands on
  for _, t in ipairs(texts) do
    local b = t.parent
    if type(t.text) == "string" and (t.text == text or part and t.text:find(text, 1, true)) and t:IsVisible() and b.scripts.OnClick then return b end
  end
end
function click(text)
  local b = button(text) or error("no button " .. text)
  b.scripts.OnClick(b)
end
local function rows()
  local out = {}
  for _, f in ipairs(all) do if f.slider and f:IsVisible() then out[#out + 1] = f end end
  return out
end
function choose(title)
  for _, row in ipairs(rows()) do if row.text.text:find(title, 1, true) then return row.scripts.OnClick(row) end end
  error("no game " .. title)
end
function titles()
  local out = {}
  for _, f in ipairs(rows()) do out[#out + 1] = f.text.text end
  return table.concat(out, ";")
end
function icon(title) -- file of its icon
  for _, f in ipairs(rows()) do if f.text.text:find(title, 1, true) then return f.icon.shown and f.icon.file or "" end end
end
function slide(percent)
  for _, f in ipairs(rows()) do if f.slider.shown then f.slider.scripts.OnValueChanged(f.slider, percent, true) return end end
  error("no slider")
end
function wheel(delta)
  for _, f in ipairs(all) do if f.scripts.OnMouseWheel and f:IsVisible() then f.scripts.OnMouseWheel(f, delta) return end end
end
function key(name, down) assert(focus, "no keyboard") focus.scripts[down and "OnKeyDown" or "OnKeyUp"](focus, name) end
function keyboard() return focus ~= nil end
function touch(down, x, y) -- pixels of the lower screen
  local found
  for _, f in ipairs(all) do
    if f.w == 256 and f.h == 192 and f.scripts.OnMouseDown and f:IsVisible() then found = f end
  end
  mouse = { 100 + x + 0.5, 900 - y - 0.5 }
  found.scripts[down and "OnMouseDown" or "OnMouseUp"](found, "LeftButton")
end
local string = M.CreateFontString
function M.CreateFontString(s) local t = string(s) texts[#texts + 1] = t return t end
function everything() local out = {} for _, f in ipairs(all) do out[#out + 1] = f end for _, t in ipairs(texts) do out[#out + 1] = t end return out end
function corner() -- the area that changes the size
  for _, f in ipairs(all) do if f.w == 25 and f.h == 19.5 then return f end end
end
function M.GetParent(s) return s.parent end
function M.SetParent(s, parent) s.parent = parent end
function M.SetTexCoord(s, ...) s.corners = { ... } end
MenuUtil = { CreateContextMenu = function(_, fill)
  menu = {}
  local root = { CreateTitle = function() end, CreateButton = function(_, name, act) menu[#menu + 1] = { name = name, act = act } end }
  fill(nil, root)
end }
function pick(name) for _, entry in ipairs(menu) do if entry.name == name then return entry.act() end end error("not in the menu: " .. name) end
function shown_corners() -- of the picture in front
  local best
  for _, f in ipairs(all) do for _, t in ipairs(f.pieces or {}) do
    if t.picture and (t.layer or 0) > 1 and t:IsVisible() and (not best or t.layer > best.layer) then best = t end
  end end
  return best and best.corners or {}
end
local piece = M.CreateTexture
function M.CreateTexture(s) local t = piece(s) s.pieces = s.pieces or {} s.pieces[#s.pieces + 1] = t return t end
