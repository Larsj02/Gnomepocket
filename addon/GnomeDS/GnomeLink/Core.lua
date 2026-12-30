-- GnomeLink: an addon and a program on the same PC talk to each other.
-- Game to PC: a line of small colored squares that the PC reads from the screen.
-- PC to game: letter widths of fonts, and pictures. The other side is the Rust crate next to this folder.
local _, ns = ...

local GnomeLink = { VERSION = 1 }
ns.GnomeLink = GnomeLink

local Link = {}
Link.__index = Link
GnomeLink.Link = Link

local FIRST_ROW, MOST = 20, 16 -- rows 0 to 19 belong to older addons

-- All addons with GnomeLink share this list of ids. The place in it decides about the row. Never change its format.
local function Place(id)
    local rows = _G.GnomeLinkRows or {}
    _G.GnomeLinkRows = rows
    for i, known in ipairs(rows) do
        if known == id then
            return i
        end
    end
    assert(#rows < MOST, "GnomeLink: too many addons")
    rows[#rows + 1] = id
    return #rows
end

---Open the link. Call it after ADDON_LOADED, because it needs your saved variables.
---@param id string Four letters that only your addon uses, the same as in your program
---@param options table { data = name of the data folder, saved = table in your SavedVariables, protocol = number? }
---`protocol` is a number from 1 to 255. Raise it when an old program can no longer talk to a new addon.
---@return table link
function GnomeLink.New(id, options)
    assert(type(id) == "string" and #id == 4, "GnomeLink: the id needs four letters")
    assert(type(options.data) == "string", "GnomeLink: data folder missing")
    assert(type(options.saved) == "table", "GnomeLink: saved table missing")
    local link = setmetatable({
        id = id,
        folder = "Interface\\AddOns\\" .. options.data .. "\\",
        saved = options.saved,
        protocol = options.protocol or 1,
        session = math.random(1, 65535),
        clock = 0, -- seconds in which the game really ran
        state = {},
        events = {},
        lastEvent = 0,
        picture = 0,
        queue = {},
        sent = 0,
        shown = true,
    }, Link)
    local frame = CreateFrame("Frame", nil, UIParent)
    frame:SetFrameStrata("TOOLTIP")
    frame:SetIgnoreParentScale(true)
    frame:SetSize(1, 1)
    frame:SetPoint("TOPLEFT", UIParent, "TOPLEFT", 0, -(FIRST_ROW + (Place(id) - 1) * 2))
    frame:SetScript("OnUpdate", function(_, elapsed)
        link.clock = link.clock + math.min(elapsed, 0.5) -- a loading screen does not count
        link:Pump()
        link:Draw()
    end)
    link.frame = frame
    return link
end

---Turn the link on or off. While it is off, the program sees nothing and questions fail with "off".
---@param on boolean
function Link:SetShown(on)
    self.shown = on and true or false
    self.frame:SetShown(self.shown)
    if not on then
        self:DropQuestions("off")
    end
end
