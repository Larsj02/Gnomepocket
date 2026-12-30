-- The line of colored squares, see line.rs
local _, ns = ...
local Link = ns.GnomeLink.Link

local floor, max, min = math.floor, math.max, math.min

local CELL, MOST_CELLS = 2, 640 -- a square is 2 x 2 pixels and holds three bits: red, green, blue
local FRAME = 21 -- bytes that every line needs: header and checksum
local MOST_STATE, MOST_VALUES = 32, 8 -- numbers in the state and in one event
local EVENT_ROOM = 1 + MOST_VALUES * 2
local HOLD = 0.06 -- seconds that a page of a message stands still
local KEEP, KEEP_CROWDED = 1, 0.2 -- seconds that an event stays, and when others wait for its room

---Numbers that the program always knows, such as pressed keys. Call it as often as you like.
---@param ... number Up to 32 whole numbers from 0 to 65535
function Link:SetState(...)
    local n = select("#", ...)
    assert(n <= MOST_STATE, "GnomeLink: too many numbers in the state")
    for i = 1, max(n, #self.state) do
        self.state[i] = i <= n and (select(i, ...) or 0) or nil
    end
end

---Something that must arrive exactly once, such as a click.
---@param ... number Up to 8 whole numbers from 0 to 65535
function Link:Event(...)
    assert(select("#", ...) <= MOST_VALUES, "GnomeLink: too many numbers in an event")
    if self.shown then
        self.events[#self.events + 1] = { n = select("#", ...), ... }
    end
end

-- Hands over a packed message, see Data.lua
function Link:ShowMessage(packed)
    self.message = { packed = packed }
    return self.message
end

-- Splits the message into pages. When less room is left than before, it starts again under a new number.
local function Paginate(link, message, room)
    if message.size and message.size <= room then
        return
    end
    link.sent = link.sent % 65535 + 1
    message.number, message.size = link.sent, room
    message.pages = max(1, math.ceil(#message.packed / room))
    message.page, message.since, message.round = 1, nil, nil
end

local bytes, count = {}, 0

local function Put(value)
    count = count + 1
    bytes[count] = value
end

local function Put2(value)
    value = floor(value or 0) % 65536
    Put(floor(value / 256))
    Put(value % 256)
end

-- Colors the squares that have changed.
local function Paint(link)
    local cells, colors = link.cells, link.colors
    local need = math.ceil(count * 8 / 3)
    local value, bits, at = 0, 0, 0
    for i = 1, max(need, #cells) do
        local color = -1
        if i <= need then
            if bits < 3 then
                at = at + 1
                value, bits = value * 256 + (at <= count and bytes[at] or 0), bits + 8
            end
            bits = bits - 3
            color = floor(value / 2 ^ bits)
            value = value % 2 ^ bits
        end
        local cell = cells[i]
        if not cell then
            cell = link.frame:CreateTexture(nil, "OVERLAY")
            cell:SetSize(CELL, CELL)
            cell:SetPoint("TOPLEFT", link.frame, "TOPLEFT", (i - 1) * CELL, 0)
            cells[i] = cell
        end
        if colors[i] ~= color then
            colors[i] = color
            cell:SetShown(color >= 0)
            if color >= 0 then
                cell:SetColorTexture(floor(color / 4) * 64 / 255, floor(color / 2) % 2 * 64 / 255, color % 2 * 64 / 255)
            end
        end
    end
end

function Link:Draw()
    local width, height = GetPhysicalScreenSize()
    if height ~= self.height then
        self.height = height
        self.frame:SetScale(768 / height) -- one unit is one pixel
    end
    self.cells, self.colors = self.cells or {}, self.colors or {}
    local now, state, events, message = GetTime(), self.state, self.events, self.message
    local room = floor(min(MOST_CELLS, floor(width / CELL)) * 3 / 8) - FRAME - #state * 2

    local content = ""
    if message then
        local reserved = max(EVENT_ROOM, floor(room / 4))
        Paginate(self, message, room - reserved - 4)
        if message.since and now - message.since >= HOLD then
            message.round = message.round or message.page == message.pages
            message.page, message.since = message.page % message.pages + 1, nil
        end
        message.since = message.since or now
        content = message.packed:sub((message.page - 1) * message.size + 1, message.page * message.size)
        room = room - 4 - #content
    end

    -- The oldest events first. The others wait until there is room.
    while events[1] and events[1].since and now - events[1].since > (#events > (self.visible or 0) and KEEP_CROWDED or KEEP) do
        table.remove(events, 1)
    end
    local visible = 0
    for _, event in ipairs(events) do
        room = room - 1 - event.n * 2
        if room < 0 then
            break
        end
        visible = visible + 1
        if not event.since then
            event.since, self.lastEvent = now, (self.lastEvent + 1) % 65536
            event.number = self.lastEvent
        end
    end
    self.visible = visible

    count = 0
    local version = ns.GnomeLink.VERSION
    Put(0xC9) Put(0x4B) Put(version) Put(255 - version)
    for i = 1, 4 do
        Put(self.id:byte(i))
    end
    Put2(self.session)
    Put(self.protocol) Put(#state) Put(visible)
    Put2(visible > 0 and events[visible].number or self.lastEvent)
    Put2(self.picture)
    Put2(message and #content + 4 or 0)
    for i = 1, #state do
        Put2(state[i])
    end
    for i = 1, visible do
        Put(events[i].n)
        for k = 1, events[i].n do
            Put2(events[i][k])
        end
    end
    if message then
        Put2(message.number)
        Put(message.page) Put(message.pages)
        for i = 1, #content do
            Put(content:byte(i))
        end
    end
    local check = 1
    for i = 3, count do
        check = (check * 33 + bytes[i]) % 65521
    end
    Put2(check)
    Paint(self)
end
