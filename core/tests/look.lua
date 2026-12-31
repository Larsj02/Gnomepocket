-- Remembers where everything is, for tools/look.py and to check that nothing hangs out of the screens.
local M = getmetatable(UIParent).__index
local ids, count, things = {}, 0, {}
local function id(thing)
  if not ids[thing] then count = count + 1 ids[thing] = count things[count] = thing end
  return ids[thing]
end
local function wrap(name, record)
  local old = rawget(M, name)
  M[name] = function(s, ...) record(s, ...) if old then return old(s, ...) end end
end
local make = CreateFrame
function CreateFrame(kind, name, parent, template) local f = make(kind, name, parent, template) f.is = "frame" f.up = parent id(f) return f end
for name, is in pairs({ CreateTexture = "texture", CreateFontString = "text" }) do
  local old = M[name]
  M[name] = function(s, known, layer, template, sub) local t = old(s, known, layer) t.is, t.up, t.where, t.sub = is, s, layer or "ARTWORK", sub or 0 id(t) return t end
end
wrap("SetParent", function(s, parent) s.up = parent end)
wrap("SetPoint", function(s, point, a, b, c, d)
  s.points = s.points or {}
  local other, there, x, y = s.up, point, 0, 0
  if type(a) == "number" then x, y = a, b
  elseif a then other = a if type(b) == "number" then x, y = b, c else there, x, y = b or point, c or 0, d or 0 end end
  s.points[point] = { id(other or UIParent), there, x, y }
end)
wrap("ClearAllPoints", function(s) s.points = {} end)
wrap("SetAllPoints", function(s, other) local o = id(other or s.up) s.points = { TOPLEFT = { o, "TOPLEFT", 0, 0 }, BOTTOMRIGHT = { o, "BOTTOMRIGHT", 0, 0 } } end)
wrap("SetSize", function(s, w, h) s.wide, s.high = w, h end)
wrap("SetWidth", function(s, w) s.wide = w end)
wrap("SetHeight", function(s, h) s.high = h end)
wrap("SetColorTexture", function(s, r, g, b, a) s.paint = { r, g, b, a or 1 } s.art = nil end)
wrap("SetTexture", function(s, file) s.art, s.paint = file, nil end)
wrap("SetVertexColor", function(s, r, g, b, a) s.tint = { r, g, b, a or 1 } end)
wrap("SetTextColor", function(s, r, g, b) s.ink = { r, g, b } end)
wrap("SetTexCoord", function(s, ...) s.cut = { ... } end)
wrap("SetFont", function(s, file, size) s.face, s.size = file, size end)
wrap("SetDrawLayer", function(s, layer, sub) s.where, s.sub = layer, sub or 0 end)
wrap("SetFrameLevel", function(s, level) s.level = level end)
wrap("SetJustifyH", function(s, side) s.side = side end)
wrap("SetWordWrap", function(s, on) s.wrap = on end)
function M.GetFrameLevel(s) return s.level or s.up and s.up:GetFrameLevel() + 1 or 1 end
function M.GetHeight(s) return s.high or s.h or 300 end
function dump()
  local out = {}
  for i = 1, count do
    local t = things[i]
    if t.is and t:IsVisible() then
      out[#out + 1] = { id = i, is = t.is, up = t.up and id(t.up), points = t.points, wide = t.wide, high = t.high, level = (t.is == "frame" and t or t.up):GetFrameLevel(),
        where = t.where, sub = t.sub, paint = t.paint, art = t.art, tint = t.tint, ink = t.ink, cut = t.cut, face = t.face, size = t.size, side = t.side, wrap = t.wrap ~= false,
        text = type(t.text) == "string" and t.text or nil, alpha = t.alpha, name = t == GnomepocketWindow and "window" or nil }
    end
  end
  return C_EncodingUtil.SerializeJSON(out)
end
local titles_before = titles
function titles() -- no row may hang out of the screen that it is on
  for _, row in ipairs(things) do
    if row.slider and row.is == "frame" and row:IsVisible() then
      local bottom, screen = row.high - row.points.TOPLEFT[4], row.up.up
      assert(bottom <= screen.high + 0.01, row.text.text .. " ends at " .. bottom .. ", but the screen at " .. screen.high)
    end
  end
  assert(not see('Click the picture'), "a note about the game lies over the list")
  return titles_before()
end
