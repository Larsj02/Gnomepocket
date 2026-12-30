-- Closing the device and putting it away, and the same backwards. While it moves, this picture stands in for the window.
local _, ns = ...

local Fold = {}
ns.Fold = Fold

Fold.seconds = 0.5
local CLOSED = 0.62 -- from here on it is closed and only moves
local ART, HINGE, LID = 1024 / 840, 236, 252.4 -- upper edge of the hinge and of the closed lid
local WIDE = 16 -- how much wider the lid looks when it points at you

local frame, base, upper, back
local at, step -- 0: open, 1: away; and the direction
local scale, left, top, toX, toY, done

local function Texture(file, layer)
    local texture = frame:CreateTexture(nil, layer)
    texture:SetTexture(ns.ART .. file, nil, nil, "TRILINEAR")
    return texture
end

-- A part of the open device between two heights: dark screen, case and everything on it
local function Piece(from, to, screen)
    local width, side = ns.Device.WIDTH, ART * ns.Device.WIDTH
    local piece = { from = from, to = to, screen = screen, dark = frame:CreateTexture(nil, "BACKGROUND"), case = Texture("Case", "BORDER"), over = Texture("Device", "ARTWORK") }
    piece.dark:SetColorTexture(0.043, 0.043, 0.051)
    for _, name in ipairs({ "case", "over" }) do
        piece[name]:SetTexCoord(0, width / side, from / side, to / side)
    end
    return piece
end

-- Puts a texture between two heights. `spread`: how far its outer edge stands out at the sides
local function Put(texture, x, width, from, to, spreadFrom, spreadTo)
    texture:ClearAllPoints()
    texture:SetPoint("TOPLEFT", x, -from)
    texture:SetSize(width, math.max(0.01, to - from))
    local middle = ns.Device.WIDTH / 2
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
        Put(piece[name], 0, ns.Device.WIDTH, Height(piece.from), piece.to, spread, 0)
    end
    local from, to = piece.screen - 2, piece.screen + ns.HEIGHT + 2
    Put(piece.dark, ns.Device.LEFT - 2, ns.WIDTH + 4, Height(from), Height(to), Spread(from), Spread(to))
end

local function Draw()
    local color = ns.Color()
    local fold, away = math.min(1, at / CLOSED), math.max(0, (at - CLOSED) / (1 - CLOSED))
    local turn = math.pi * fold * fold * (3 - 2 * fold)
    local spread, shade = WIDE * math.sin(turn), 1 - 0.35 * math.sin(turn)
    local open = turn < math.pi / 2
    base.case:SetVertexColor(color[1], color[2], color[3])
    for _, name in ipairs({ "dark", "case", "over" }) do
        upper[name]:SetShown(open)
    end
    back:SetShown(not open)
    if open then
        Lay(upper, math.cos(turn), spread)
        upper.case:SetVertexColor(color[1] * shade, color[2] * shade, color[3] * shade)
    else
        Put(back, 0, ns.Device.WIDTH, LID, LID - (ns.Device.HEIGHT - LID) * math.cos(turn), 0, spread)
        back:SetVertexColor(color[1] * shade, color[2] * shade, color[3] * shade)
    end
    -- The closed device flies to its place and gets small.
    away = away * away
    local now = scale * (1 - 0.93 * away)
    local middleX, middleY = ns.Device.WIDTH / 2, (HINGE + ns.Device.HEIGHT) / 2
    local x, y = left + middleX * scale, top - middleY * scale
    x, y = x + (toX - x) * away, y + (toY - y) * away
    frame:SetScale(now)
    frame:ClearAllPoints()
    frame:SetPoint("TOPLEFT", UIParent, "BOTTOMLEFT", x / now - middleX, y / now + middleY)
    frame:SetAlpha(math.min(1, (1 - away) * 3))
end

local function Create()
    frame = CreateFrame("Frame", nil, UIParent)
    frame:SetIgnoreParentScale(true)
    frame:SetFrameStrata("HIGH")
    frame:SetSize(ns.Device.WIDTH, ns.Device.HEIGHT)
    frame:Hide()
    base = Piece(HINGE, ns.Device.HEIGHT, ns.Device.TOP + ns.HEIGHT + ns.HINGE)
    Lay(base, 1, 0)
    upper = Piece(0, HINGE + 1, ns.Device.TOP)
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
    if not frame then
        Create()
    end
    scale = window:GetEffectiveScale()
    left, top = window:GetLeft() * scale, window:GetTop() * scale
    toX, toY = ns.MinimapButton.Center()
    if not toX then -- it falls off the lower edge
        toX, toY = left + ns.Device.WIDTH / 2 * scale, 0
    end
    step, done = away and 1 or -1, finished
    at = at or (away and 0.001 or 0.999) -- it can turn around on its way
    Draw()
    frame:Show()
end
