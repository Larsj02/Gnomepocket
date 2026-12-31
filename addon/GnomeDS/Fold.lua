-- Closing the device and putting it away, and the same backwards. With one screen there is nothing to close. While it moves, this picture stands in for the window.
local _, ns = ...

local Fold = {}
ns.Fold = Fold

Fold.seconds = 0.5
local CLOSED = 0.62 -- from here on it is closed and only moves
local HINGE, LID = 236, 252.4 -- upper edge of the hinge and of the closed lid
local WIDE = 16 -- how much wider the lid looks when it points at you

local frame, base, upper, back
local single = {} -- form of the device -> its whole picture
local at, step -- 0: open, 1: away; and the direction
local scale, left, top, toX, toY, done
local shape -- the device that moves. The window can become another one meanwhile.

local function Texture(file, layer)
    local texture = frame:CreateTexture(nil, layer)
    texture:SetTexture(ns.ART .. file, nil, nil, "TRILINEAR")
    return texture
end

-- A part of the open device between two heights: dark screen, case and everything on it
local function Piece(form, from, to, screen, high)
    local width, side, tall = form.width, form.art[1], form.art[2]
    local piece = {
        form = form, from = from, to = to, screen = screen, high = high,
        dark = frame:CreateTexture(nil, "BACKGROUND"), case = Texture(form.case, "BORDER"), over = Texture(form.over, "ARTWORK"),
    }
    piece.dark:SetColorTexture(0.043, 0.043, 0.051)
    for _, name in ipairs({ "case", "over" }) do
        piece[name]:SetTexCoord(0, width / side, from / tall, to / tall)
    end
    return piece
end

-- Puts a texture between two heights. `spread`: how far its outer edge stands out at the sides
local function Put(texture, x, width, from, to, spreadFrom, spreadTo)
    texture:ClearAllPoints()
    texture:SetPoint("TOPLEFT", x, -from)
    texture:SetSize(width, math.max(0.01, to - from))
    local middle = shape.width / 2
    local near, far = (x - middle) / middle, (x + width - middle) / middle
    texture:SetVertexOffset(1, spreadFrom * near, 0) -- upper left, lower left, upper right, lower right
    texture:SetVertexOffset(2, spreadTo * near, 0)
    texture:SetVertexOffset(3, spreadFrom * far, 0)
    texture:SetVertexOffset(4, spreadTo * far, 0)
end

local function Lay(piece, turn, spread)
    local function Height(y)
        return piece.to - (piece.to - y) * turn
    end
    local function Spread(y)
        return spread * (piece.to - y) / (piece.to - piece.from)
    end
    for _, name in ipairs({ "case", "over" }) do
        Put(piece[name], 0, shape.width, Height(piece.from), piece.to, spread, 0)
    end
    local from, to = piece.screen - 2, piece.screen + piece.high + 2
    Put(piece.dark, piece.form.left - 2, ns.WIDTH + 4, Height(from), Height(to), Spread(from), Spread(to))
end

-- The device flies to its place and gets small.
local function Fly(away, middleX, middleY)
    away = away * away
    local now = scale * (1 - 0.93 * away)
    local x, y = left + middleX * scale, top - middleY * scale
    x, y = x + (toX - x) * away, y + (toY - y) * away
    frame:SetScale(now)
    frame:ClearAllPoints()
    frame:SetPoint("TOPLEFT", UIParent, "BOTTOMLEFT", x / now - middleX, y / now + middleY)
    frame:SetAlpha(math.min(1, (1 - away) * 3))
end

local function Show(piece, on)
    for _, name in ipairs({ "dark", "case", "over" }) do
        piece[name]:SetShown(on)
    end
end

local function Draw()
    local color = ns.Color()
    for form, piece in pairs(single) do
        Show(piece, form == shape)
    end
    Show(base, shape == ns.Device.FOLD)
    if shape ~= ns.Device.FOLD then
        Show(upper, false)
        back:Hide()
        single[shape].case:SetVertexColor(color[1], color[2], color[3])
        return Fly(at, shape.width / 2, shape.height / 2)
    end
    local fold, away = math.min(1, at / CLOSED), math.max(0, (at - CLOSED) / (1 - CLOSED))
    local turn = math.pi * fold * fold * (3 - 2 * fold)
    local spread, shade = WIDE * math.sin(turn), 1 - 0.35 * math.sin(turn)
    local open = turn < math.pi / 2
    base.case:SetVertexColor(color[1], color[2], color[3])
    Show(upper, open)
    back:SetShown(not open)
    if open then
        Lay(upper, math.cos(turn), spread)
        upper.case:SetVertexColor(color[1] * shade, color[2] * shade, color[3] * shade)
    else
        Put(back, 0, shape.width, LID, LID - (shape.height - LID) * math.cos(turn), 0, spread)
        back:SetVertexColor(color[1] * shade, color[2] * shade, color[3] * shade)
    end
    Fly(away, shape.width / 2, (HINGE + shape.height) / 2)
end

local function Create()
    frame = CreateFrame("Frame", nil, UIParent)
    frame:SetIgnoreParentScale(true)
    frame:SetFrameStrata("HIGH")
    frame:Hide()
    local form = ns.Device.FOLD
    base = Piece(form, HINGE, form.height, form.top + ns.HEIGHT + ns.HINGE, ns.HEIGHT)
    Lay(base, 1, 0)
    upper = Piece(form, 0, HINGE + 1, form.top, ns.HEIGHT)
    back = Texture("Lid", "OVERLAY")
    back:SetTexCoord(0, 840 / 1024, 0, 0.583 * 840 / 512)
    frame:SetScript("OnUpdate", function(_, elapsed)
        at = at + step * math.min(elapsed, 0.05) / Fold.seconds
        if at <= 0 or at >= 1 then
            at = nil
            frame:Hide()
            done()
        else
            Draw()
        end
    end)
end

---@param window table Must be shown and in its place, it can be invisible.
---@param away boolean Put away, or take out
---@param finished fun()
function Fold.Play(window, away, finished)
    if not window:GetLeft() then
        return finished()
    end
    shape = ns.Device.FOLD -- the pieces of it are made first
    if not frame then
        Create()
    end
    scale = window:GetEffectiveScale()
    left, top = window:GetLeft() * scale, window:GetTop() * scale
    toX, toY = ns.MinimapButton.Center()
    if not toX then -- it falls off the lower edge
        toX, toY = left + ns.Device.WIDTH / 2 * scale, 0
    end
    shape = ns.Device.form
    frame:SetSize(shape.width, shape.height)
    if shape ~= ns.Device.FOLD and not single[shape] then
        single[shape] = Piece(shape, 0, shape.height, shape.top, shape.high)
        Lay(single[shape], 1, 0)
    end
    step, done = away and 1 or -1, finished
    at = at or (away and 0.001 or 0.999) -- it can turn around on its way
    Draw()
    frame:Show()
end
