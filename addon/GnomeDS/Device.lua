-- The handheld itself: case, buttons and what is written on it. One unit is one dot of the screens.
-- The places come from art/device.html, the pictures from tools/art.py.
local _, ns = ...
local L = ns.L

local Device = {}
ns.Device = Device

local U = 2 -- pixels of a picture for one unit, only of the devices with one screen

-- left, top, high: the screen, which is always 256 wide, of two the upper one. art: sides of the pictures. weight: how high it counts for its size
local FORMS = {
    fold = { width = 419.67, height = 496.88, left = 81.83, top = 22.55, high = 2 * ns.HEIGHT + ns.HINGE, art = { 1024 / 840 * 419.67, 1024 / 840 * 419.67 }, case = "Case", over = "Device", weight = 496.88 },
    upright = {
        width = 324, height = 500, left = 34, top = 30, high = 230.4, art = { 1024 / U, 1024 / U }, case = "UprightCase", over = "UprightDevice", weight = 500,
        pad = { 38, 306, 25 }, two = { { 192, 334 }, { 244, 308 } }, round = 42, pills = { 24, 324 - 24 - 18, 441, 459 },
    },
    wide = {
        width = 468, height = 250, left = 106, top = 26, high = 192, art = { 1024 / U, 512 / U }, case = "WideCase", over = "WideDevice", weight = 420,
        pad = { 23, 66, 20 }, two = { { 381, 101 }, { 421, 79 } }, round = 34, pills = { 16, 468 - 16 - 18, 187, 204 },
        -- Two rows of three
        six = { { 377, 118 }, { 405, 110 }, { 433, 102 }, { 375, 86 }, { 403, 78 }, { 431, 70 } }, small = 25,
        shoulders = { { 33, 15 }, { 389, 15 } },
    },
}
Device.FOLD = FORMS.fold
local PAD, ARM = { 12.59, 327.55 }, 18.88 -- the cross of the DS with its three parts
local ROUND = 21.82
-- Number of the button, left and top
local FACE = { { 10, 367.84, 325.45 }, { 9, 387.36, 344.96 }, { 1, 367.84, 364.48 }, { 2, 348.33, 344.96 } }
local CROSS = { { 5, 1, 0 }, { 6, 1, 2 }, { 7, 0, 1 }, { 8, 2, 1 } }
local PILL = { 15.11, 7.13, 455.04, 470.35, 9.65, 394.92 } -- width, height, upper and lower row, left and right column

local window, calls, picture, dark
local screens = {}
local shells = {} -- console -> frame with its case, its buttons and all of the following
local case, arrow, grip, menuLight
local labels, lights
local pointed -- "close" or "menu": the introduction talks about it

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
function Device.Hover()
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
    local width, height, left, top = PILL[1], PILL[2], PILL[right and 6 or 5], PILL[2 + row]
    local places = Device.form.pills
    if places then
        width, height, left, top = 18, 8.5, places[right and 2 or 1], places[2 + row]
    end
    local area = Area(parent, right and left - 48 or left - 4, top - 4, width + 52, height + 8)
    local label = ns.Text(area, 9.9)
    label:SetPoint(right and "RIGHT" or "LEFT", right and -width - 8.2 or width + 8.2, 0)
    label:SetText(text)
    labels[#labels + 1] = label
    if places then
        local ground = Texture(area, "Pill", "BORDER")
        ground:SetPoint(right and "RIGHT" or "LEFT", right and -4 or 4, 0)
        ground:SetSize(width, height)
    end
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

local function Press(area, number)
    area:SetScript("OnMouseDown", function()
        calls.press(number)
    end)
    area:SetScript("OnMouseUp", function()
        calls.press(nil)
    end)
end

local function Cross(shell, left, top, arm)
    for _, part in ipairs(CROSS) do
        local area = Area(shell, left + part[2] * arm, top + part[3] * arm, arm, arm)
        local light = area:CreateTexture(nil, "ARTWORK")
        light:SetColorTexture(1, 1, 1, 0.35)
        light:SetPoint("TOPLEFT", 1.5, -1.5)
        light:SetPoint("BOTTOMRIGHT", -1.5, 1.5)
        lights[part[1]] = light
        Press(area, part[1])
    end
end

local function Round(shell, number, left, top, side)
    local area = Area(shell, left, top, side, side)
    lights[number] = Texture(area, "Round")
    lights[number]:SetAllPoints(area)
    lights[number]:SetVertexColor(1, 1, 1, 0.45)
    Press(area, number)
    return area
end

-- The buttons of a device with one screen are not in its picture, because each console has others.
local function Face(shell, console)
    local form = Device.form
    local six = #console.face > 2
    local side = six and form.small or form.round
    for i, button in ipairs(console.face) do
        local place = (six and form.six or form.two)[i]
        local area = Round(shell, button[1], place[1], place[2], side)
        Texture(area, "Key", "BORDER"):SetAllPoints(area)
        local label = ns.Text(area, side * 0.42)
        label:SetPoint("CENTER", 0, side * 0.04)
        label:SetText(button[2])
        label:SetTextColor(0.79, 0.8, 0.82)
    end
    for i, place in ipairs(console.shoulders and form.shoulders or {}) do
        local area = Area(shell, place[1], place[2], 46, 13)
        Texture(area, "Pill", "BORDER"):SetAllPoints(area)
        lights[10 + i] = area:CreateTexture(nil, "ARTWORK")
        lights[10 + i]:SetColorTexture(1, 1, 1, 0.45)
        lights[10 + i]:SetAllPoints(area)
        local label = ns.Text(area, 9)
        label:SetPoint("CENTER")
        label:SetText(L["B" .. 10 + i])
        label:SetTextColor(0.79, 0.8, 0.82)
        Press(area, 10 + i)
    end
end

-- The arrow that puts it away, and the corner that changes the size
local function Edges(shell)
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
    local inside = Device.form.pills and 8 or 0 -- their corners are rounder
    local corner = Area(shell, Device.WIDTH - 21 - inside, Device.HEIGHT - 15.5 - inside, 25, 19.5)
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
end

local function Shell(console)
    local form = Device.form
    labels, lights = {}, {}
    -- Over the picture, so that it hides the hinge and gives the screens their round corners
    local shell = CreateFrame("Frame", nil, window)
    shell:SetAllPoints(window)
    shell:SetFrameLevel(window:GetFrameLevel() + 60)
    case = Texture(shell, form.case, "BACKGROUND")
    for _, texture in ipairs({ case, Texture(shell, form.over, "BORDER") }) do
        texture:SetPoint("TOPLEFT")
        texture:SetSize(form.art[1], form.art[2])
    end
    if console.face then
        Cross(shell, form.pad[1], form.pad[2], form.pad[3])
        Face(shell, console)
    else
        Cross(shell, PAD[1], PAD[2], ARM)
        for _, place in ipairs(FACE) do
            Round(shell, place[1], place[2], place[3], ROUND)
        end
    end
    Pill(shell, L.GAMES, false, 1, calls.games)
    local _
    _, menuLight = Pill(shell, L.MENU, false, 2, calls.menu)
    Pill(shell, ns.ButtonName(console, 4), true, 1, nil, Press, 4)
    if ns.ButtonName(console, 3) then
        Pill(shell, ns.ButtonName(console, 3), true, 2, nil, Press, 3)
    end
    Edges(shell)
    shell.parts = { case, arrow, grip, menuLight, labels, lights }
    return shell
end

---Becomes the device of this console.
---@param wide number? Size of its picture, if a game runs
---@param high number?
function Device.Use(console, wide, high)
    local form = FORMS[console.form]
    Device.console, Device.form, Device.one = console, form, console.form ~= "fold"
    Device.WIDTH, Device.HEIGHT, Device.WEIGHT = form.width, form.height, form.weight
    window:SetSize(form.width, form.height)
    -- UNIT: units that a dot of the game has
    local left, top, width, height = 0, 0, ns.WIDTH, form.high
    Device.UNIT, Device.sharp = 1, not console.fill
    if Device.one and wide and high then
        Device.UNIT = math.min(width / wide, height / high)
        if not console.fill then
            left, top = (width - wide * Device.UNIT) / 2, (height - high * Device.UNIT) / 2
            width, height = wide * Device.UNIT, high * Device.UNIT
        end
    end
    Device.LEFT, Device.TOP = form.left + left, form.top + top -- corner of the picture
    picture:ClearAllPoints()
    picture:SetPoint("TOPLEFT", Device.LEFT, -Device.TOP)
    picture:SetSize(width, height)
    dark:ClearAllPoints()
    if Device.one then
        dark:SetColorTexture(0, 0, 0) -- like the edges that some pictures have
    else
        dark:SetColorTexture(0.043, 0.043, 0.051)
    end
    dark:SetPoint("TOPLEFT", form.left - 2, 2 - form.top)
    dark:SetSize(ns.WIDTH + 4, form.high + 4)
    screens[1]:SetShown(not Device.one)
    screens[2]:SetSize(ns.WIDTH, Device.one and form.high or ns.HEIGHT)
    for i, screen in ipairs(screens) do
        screen:ClearAllPoints()
        screen:SetPoint("TOPLEFT", form.left, -form.top - (i == 2 and not Device.one and ns.HEIGHT + ns.HINGE or 0))
    end
    for _, shell in pairs(shells) do
        shell:Hide()
    end
    shells[console.id] = shells[console.id] or Shell(console)
    shells[console.id]:Show()
    case, arrow, grip, menuLight, labels, lights = unpack(shells[console.id].parts)
    Device.Light(0)
    Device.Point(pointed)
    Device.Paint()
end

---@param frame table The window
---@param clicks table { games, menu, close = clicks, size = fun(on: boolean) for the corner, press = fun(button: number?) for the buttons of the console }
---@return table upper, table lower, table picture Frames of both screens, and one for the picture of the game. With one screen it is the lower one.
function Device.Create(frame, clicks)
    window, calls = frame, clicks
    picture = CreateFrame("Frame", nil, window)
    dark = window:CreateTexture(nil, "BACKGROUND")
    for i = 1, 2 do
        screens[i] = CreateFrame("Frame", nil, window)
        screens[i]:SetSize(ns.WIDTH, ns.HEIGHT)
        screens[i]:SetFrameLevel(window:GetFrameLevel() + 10)
    end
    return screens[1], screens[2], picture
end
