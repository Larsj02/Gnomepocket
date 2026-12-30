-- The handheld itself: case, buttons and what is written on it. One unit is one dot of the screens.
-- The places come from art/device.html, the pictures from tools/art.py.
local _, ns = ...
local L = ns.L

local Device = {}
ns.Device = Device

Device.WIDTH, Device.HEIGHT = 419.67, 496.88
Device.LEFT, Device.TOP = 81.83, 22.55 -- corner of the upper screen
local ART = 1024 / 840 * Device.WIDTH -- side of the pictures
local PAD, ARM = { 12.59, 327.55 }, 18.88 -- the cross with its three parts
local ROUND = 21.82
-- Number of the button, left and top
local FACE = { { 10, 367.84, 325.45 }, { 9, 387.36, 344.96 }, { 1, 367.84, 364.48 }, { 2, 348.33, 344.96 } }
local CROSS = { { 5, 1, 0 }, { 6, 1, 2 }, { 7, 0, 1 }, { 8, 2, 1 } }
local PILL = { 15.11, 7.13, 455.04, 470.35, 9.65, 394.92 } -- width, height, upper and lower row, left and right column

local case, arrow, grip, menuLight
local pointed -- "close" or "menu": the introduction talks about it
local labels, lights = {}, {}

---Paints the case in the color of the player.
function Device.Paint()
    local color = ns.Color()
    case:SetVertexColor(color[1], color[2], color[3])
    local ink = color.light and 1 or 0.07
    arrow:SetVertexColor(ink, ink, ink)
    grip:SetVertexColor(ink, ink, ink)
    for _, label in ipairs(labels) do
        label:SetTextColor(ink, ink, ink)
    end
end

---What the introduction talks about blinks.
function Device.Point(what)
    pointed = what
    menuLight:SetShown(what == "menu")
    menuLight:SetAlpha(1)
end

---The arrow and the corner are only there when the mouse is over the device.
function Device.Hover(window)
    local blink = 0.6 + 0.4 * math.sin(GetTime() * 5)
    local near = window:IsMouseOver() and 0.5 or 0
    local wanted = pointed == "close" and blink or near
    arrow:SetAlpha(arrow.area:IsMouseOver() and 1 or wanted)
    grip:SetAlpha(grip.area:IsMouseOver() and 1 or wanted)
    if pointed == "menu" then
        menuLight:SetAlpha(blink)
    end
end

---Lights up the buttons that are pressed.
function Device.Light(buttons)
    for i, light in pairs(lights) do
        light:SetShown(buttons % 2 ^ i >= 2 ^ (i - 1))
    end
end

local function Texture(parent, file, layer)
    local texture = parent:CreateTexture(nil, layer or "ARTWORK")
    texture:SetTexture(ns.ART .. file, nil, nil, "TRILINEAR")
    return texture
end

local function Area(parent, left, top, width, height)
    local area = CreateFrame("Button", nil, parent)
    area:SetPoint("TOPLEFT", left, -top)
    area:SetSize(width, height)
    return area
end

local function Pill(parent, text, right, row, click, press, number)
    local width, height, left = PILL[1], PILL[2], PILL[right and 6 or 5]
    local top = PILL[2 + row]
    local area = Area(parent, right and left - 48 or left - 4, top - 4, width + 52, height + 8)
    local label = ns.Text(area, 9.9)
    label:SetPoint(right and "RIGHT" or "LEFT", right and -width - 8.2 or width + 8.2, 0)
    label:SetText(text)
    labels[#labels + 1] = label
    local light = area:CreateTexture(nil, "ARTWORK")
    light:SetColorTexture(1, 1, 1, 0.5)
    light:SetPoint(right and "RIGHT" or "LEFT", right and -4 or 4, 0)
    light:SetSize(width, height)
    light:Hide()
    if number then
        lights[number] = light
        press(area, number)
    else
        area:SetScript("OnClick", click)
        area:SetScript("OnMouseDown", function()
            light:Show()
        end)
        area:SetScript("OnMouseUp", function()
            light:Hide()
        end)
    end
    return area, light
end

---@param window table
---@param calls table { games, menu, close = clicks, size = fun(on: boolean) for the corner, press = fun(button: number?) for the buttons of the console }
---@return table upper, table lower, table picture Frames of both screens, and one that holds both and the hinge
function Device.Create(window, calls)
    window:SetSize(Device.WIDTH, Device.HEIGHT)
    local picture = CreateFrame("Frame", nil, window)
    picture:SetPoint("TOPLEFT", Device.LEFT, -Device.TOP)
    picture:SetSize(ns.WIDTH, 2 * ns.HEIGHT + ns.HINGE)
    local dark = window:CreateTexture(nil, "BACKGROUND")
    dark:SetPoint("TOPLEFT", picture, -2, 2)
    dark:SetPoint("BOTTOMRIGHT", picture, 2, -2)
    dark:SetColorTexture(0.043, 0.043, 0.051)
    local screens = {}
    for i = 1, 2 do
        screens[i] = CreateFrame("Frame", nil, window)
        screens[i]:SetSize(ns.WIDTH, ns.HEIGHT)
        screens[i]:SetPoint(i == 1 and "TOPLEFT" or "BOTTOMLEFT", picture)
        screens[i]:SetFrameLevel(window:GetFrameLevel() + 10)
    end

    -- Over the picture, so that it hides the hinge and gives the screens their round corners
    local shell = CreateFrame("Frame", nil, window)
    shell:SetAllPoints(window)
    shell:SetFrameLevel(window:GetFrameLevel() + 60)
    case = Texture(shell, "Case", "BACKGROUND")
    local over = Texture(shell, "Device", "BORDER")
    for _, texture in ipairs({ case, over }) do
        texture:SetPoint("TOPLEFT")
        texture:SetSize(ART, ART)
    end

    local function Press(area, number)
        area:SetScript("OnMouseDown", function()
            calls.press(number)
        end)
        area:SetScript("OnMouseUp", function()
            calls.press(nil)
        end)
    end
    for _, arm in ipairs(CROSS) do
        local area = Area(shell, PAD[1] + arm[2] * ARM, PAD[2] + arm[3] * ARM, ARM, ARM)
        lights[arm[1]] = area:CreateTexture(nil, "ARTWORK")
        lights[arm[1]]:SetColorTexture(1, 1, 1, 0.35)
        lights[arm[1]]:SetPoint("TOPLEFT", 1.5, -1.5)
        lights[arm[1]]:SetPoint("BOTTOMRIGHT", -1.5, 1.5)
        Press(area, arm[1])
    end
    for _, place in ipairs(FACE) do
        local area = Area(shell, place[2], place[3], ROUND, ROUND)
        lights[place[1]] = Texture(area, "Round")
        lights[place[1]]:SetAllPoints(area)
        lights[place[1]]:SetVertexColor(1, 1, 1, 0.45)
        Press(area, place[1])
    end
    Pill(shell, L.GAMES, false, 1, calls.games)
    local _
    _, menuLight = Pill(shell, L.MENU, false, 2, calls.menu)
    Pill(shell, L.START, true, 1, nil, Press, 4)
    Pill(shell, L.SELECT, true, 2, nil, Press, 3)

    -- The arrow that puts it away, and the corner that changes the size
    local close = Area(shell, Device.WIDTH - 31, 8.5, 22, 22)
    arrow = Texture(close, "Arrow")
    arrow.area = close
    arrow:SetPoint("CENTER")
    arrow:SetSize(16, 16)
    close:SetScript("OnEnter", function()
        GameTooltip:SetOwner(close, "ANCHOR_RIGHT")
        GameTooltip:SetText(L.PUT_AWAY .. (ns.db.toggle and " (" .. GetBindingText(ns.db.toggle) .. ")" or ""), 1, 1, 1)
        GameTooltip:Show()
    end)
    close:SetScript("OnLeave", function()
        GameTooltip:Hide()
    end)
    close:SetScript("OnClick", calls.close)
    local corner = Area(shell, Device.WIDTH - 21, Device.HEIGHT - 15.5, 25, 19.5)
    grip = Texture(corner, "Grip")
    grip.area = corner
    grip:SetPoint("TOPLEFT", 4, -1)
    grip:SetSize(9, 9)
    corner:SetScript("OnMouseDown", function()
        calls.size(true)
    end)
    corner:SetScript("OnMouseUp", function()
        calls.size(false)
    end)
    Device.Light(0)
    Device.Paint()
    return screens[1], screens[2], picture
end
