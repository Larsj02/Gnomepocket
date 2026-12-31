-- Pictures from the program, many per second. The other side is ring.rs
-- The game keeps about 64 MB of pictures that it no longer shows, and reads a file again only after that.
-- So the files form a ring that is larger. The line tells the program which one the game asked for last.
local _, ns = ...
local Link = ns.GnomeLink.Link

local RING = 80 * 1024 * 1024 -- bytes, also in ring.rs
local FEWEST, SMALLEST, LARGEST = 20, 64, 2048 -- files, and sides of a picture
local FLYING = 3 -- pictures on their way at the same time
local LOST = 1 -- seconds until we give up on a picture
local WARM = 0.2 -- seconds at the start in which the program notices that we ask; these pictures are old
local PAUSE = 0.5 -- seconds without a frame, after which we start like that again
local MOST_SKIPS = 8 -- old pictures that we pass in one frame

local Screen = {}
Screen.__index = Screen

local function Side(length)
    local side = SMALLEST
    while side < length do
        side = side * 2
    end
    return side
end

---Show pictures of the program inside a frame of yours. They fill the frame.
---@param frame table
---@param options table { width, height = size of the picture, rate = pictures per second, default 72, filter = default "NEAREST" }
---@return table screen
function Link:Screen(frame, options)
    local width, height = options.width, options.height
    assert(width >= 1 and height >= 1 and width <= LARGEST and height <= LARGEST, "GnomeLink: size of the picture")
    local w, h = Side(width), Side(height)
    local screen = setmetatable({
        link = self,
        files = math.max(FEWEST, math.ceil(RING / (w * h * 4))),
        w = w,
        h = h,
        corners = { 0, 0, 0, height / h, width / w, 0, width / w, height / h }, -- upper left, lower left, upper right, lower right
        rate = options.rate or 72, -- a bit more than 60, so that hardly any picture is missed
        filter = options.filter or "NEAREST",
        slots = {}, -- textures
        flying = {}, -- those that are on their way, oldest first
        stats = { asked = 0, shown = 0, stale = 0, lost = 0, dropped = 0, loading = 0 },
        stale = 0,
    }, Screen)
    screen.frame = CreateFrame("Frame", nil, frame)
    screen.frame:SetAllPoints(frame)
    screen.frame:Hide()
    local cover = screen.frame:CreateTexture(nil, "ARTWORK") -- pictures wait behind it
    cover:SetAllPoints(screen.frame)
    cover:SetColorTexture(0, 0, 0)
    cover:SetDrawLayer("ARTWORK", 1)
    for i = 1, FLYING + 2 do
        screen.slots[i] = screen.frame:CreateTexture(nil, "ARTWORK")
        screen.slots[i]:SetAllPoints(screen.frame)
        screen.slots[i]:Hide()
    end
    screen.frame:SetScript("OnUpdate", function(_, elapsed)
        screen:Update(elapsed)
    end)
    return screen
end

function Screen:Start()
    self.last = nil
    self.frame:Show()
end

---Stop and forget the picture.
function Screen:Stop()
    self.frame:Hide()
    for i = #self.flying, 1, -1 do
        self.flying[i].start = nil
        self.flying[i] = nil
    end
    self.front, self.before = nil, nil
    for _, slot in ipairs(self.slots) do
        slot:SetTexture(nil)
        slot:Hide()
    end
end

---@param rate number Pictures per second
function Screen:SetRate(rate)
    self.rate = rate
end

---@param filter string "NEAREST" for sharp dots, "LINEAR" if the picture is not shown in whole steps
function Screen:SetFilter(filter)
    self.filter = filter
end

---Show only a part of the pictures, from their upper left corner on, for programs with pictures of different sizes.
---@param width number Of what the player sees
---@param height number
---@param turned boolean? The program has swapped x and y, so that a wide picture fits into high files.
function Screen:SetPart(width, height, turned)
    local w, h = self.w, self.h
    if turned then
        self.corners = { 0, 0, height / w, 0, 0, width / h, height / w, width / h }
    else
        self.corners = { 0, 0, 0, height / h, width / w, 0, width / w, height / h }
    end
    if self.frame:IsShown() then -- what is there or on its way still has the old corners
        self:Stop()
        self:Start()
    end
end

---@return table stats Sums since the start: asked, shown, stale, lost, dropped, and loading in seconds
function Screen:Stats()
    return self.stats
end

local function Free(screen)
    for _, slot in ipairs(screen.slots) do
        if slot ~= screen.front and slot ~= screen.before and not slot.start then
            return slot
        end
    end
end

-- Asks for the next file. Returns false if the game still has an old picture of it.
local function Ask(screen, slot, now)
    local saved, files = screen.link.saved, screen.files
    saved.picture = ((tonumber(saved.picture) or 0) + 1) % (files * math.floor(65536 / files))
    screen.link.picture = saved.picture
    slot:SetTexture(nil)
    slot:SetTexture(("%sp%04d.tga"):format(screen.link.folder, saved.picture % files + 1), "CLAMP", "CLAMP", screen.filter)
    slot:SetTexCoord(unpack(screen.corners))
    slot:SetDrawLayer("ARTWORK", 0)
    slot:Show() -- hidden pictures may not load
    screen.stats.asked = screen.stats.asked + 1
    if slot:IsObjectLoaded() and screen.stale < files then
        screen.stale = screen.stale + 1 -- after a whole round we believe that this game is just fast
        screen.stats.stale = screen.stats.stale + 1
        slot:Hide()
        return false
    end
    screen.stale = 0
    slot.start, slot.old = now, now < screen.warm
    screen.flying[#screen.flying + 1] = slot
    return true
end

local function Land(screen, now)
    local flying, stats = screen.flying, screen.stats
    for i = #flying, 1, -1 do
        local slot = flying[i]
        if slot:IsObjectLoaded() then
            for k = 1, i do -- what is older comes too late
                local late = table.remove(flying, 1)
                if k < i or slot.old then
                    late:Hide()
                    stats.dropped = stats.dropped + 1
                end
                if k < i then
                    late.start = nil
                end
            end
            if not slot.old then
                if screen.before then
                    screen.before:Hide()
                end
                screen.before, screen.front = screen.front, slot -- the last one stays behind it for a moment
                if screen.before then
                    screen.before:SetDrawLayer("ARTWORK", 2)
                end
                slot:SetDrawLayer("ARTWORK", 3)
                stats.shown = stats.shown + 1
                stats.loading = stats.loading + now - slot.start
            end
            slot.start = nil
            return
        elseif now - slot.start > LOST then
            table.remove(flying, i).start = nil
            slot:Hide()
            stats.lost = stats.lost + 1
        end
    end
end

function Screen:Update(elapsed)
    local now, every = GetTime(), 1 / self.rate
    if not self.last or now - self.last > PAUSE then
        self.warm, self.since = now + WARM, every
    end
    self.last = now
    Land(self, now)
    self.since = self.since + elapsed
    if self.since < every - 0.002 or #self.flying >= FLYING then
        return
    end
    self.since = math.max(0, math.min(self.since - every, every))
    for _ = 1, MOST_SKIPS do
        local slot = Free(self)
        if not slot or Ask(self, slot, now) then
            return
        end
    end
end
