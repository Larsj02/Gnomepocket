-- What the two screens show when they don't show the game: a title above, a list or a message below. With one screen there is no title.
local _, ns = ...
local L = ns.L

local Panels = {}
ns.Panels = Panels

local PAPER, INK, GRAY, LINE = { 1, 1, 1 }, { 0.09, 0.094, 0.106 }, { 0.416, 0.424, 0.439 }, { 0.89, 0.89, 0.878 }
local LIGHT, OFF = { 0.941, 0.941, 0.933 }, { 0.74, 0.74, 0.73 }
local EDGE = 11 -- free space at the sides
local SEARCH_FROM, SEARCH = 9, 26 -- so many games need a search, and its height
local SHEET = 8 -- icons in a row and rows on a sheet, as in the app
local MOST_ROWS = 5

local upper, lower, list, message, title, veil
local folder
local one, high = false, ns.HEIGHT -- only one screen, and the height of the lower one
local games = {}
local open -- "games", "menu", "keys", "tour", "message" or nil

local function Paint(texture, color, alpha)
    texture:SetColorTexture(color[1], color[2], color[3], alpha or 1)
    return texture
end

local function Tint(text, color)
    text:SetTextColor(color[1], color[2], color[3])
end

local function Panel(parent, level, color, alpha)
    local panel = CreateFrame("Frame", nil, parent)
    panel:SetAllPoints(parent)
    panel:SetFrameLevel(parent:GetFrameLevel() + level)
    panel:EnableMouse(true)
    panel:Hide()
    panel.ground = Paint(panel:CreateTexture(nil, "BACKGROUND"), color, alpha)
    panel.ground:SetAllPoints(panel)
    return panel
end

---Is something lying over the picture that takes the clicks?
function Panels.IsOpen()
    return open ~= nil
end

function Panels.Which()
    return open
end

local function Open(what)
    open = what
    list:SetShown(what == "games" or what == "menu" or what == "keys" or what == "tour")
    message:SetShown(what == "message")
    if what ~= "keys" then -- they leave it as it was
        title:SetShown(not one and (what == "games" or what == "message" or what == "tour"))
    end
    if what then
        veil:Hide()
        veil.below:Hide()
    end
end

function Panels.Hide()
    Open(nil)
end

-- ------------------------------------------------------- Upper screen

local function Icon(texture, number, console)
    local file = number and games.icons and games.icons[math.floor((number - 1) / (SHEET * SHEET)) + 1]
    if not file then -- not every game has one
        local form = console and console.form
        texture:SetTexture(ns.ART .. (form == "upright" and "Upright" or form == "wide" and "Wide" or "Mark"), nil, nil, "TRILINEAR")
        texture:SetTexCoord(0, 1, 0, 1)
    else
        local place = (number - 1) % (SHEET * SHEET)
        local x, y = place % SHEET, math.floor(place / SHEET)
        texture:SetTexture(folder .. file, nil, nil, "NEAREST")
        texture:SetTexCoord(x / SHEET, (x + 1) / SHEET, y / SHEET, (y + 1) / SHEET)
    end
end

---@param plain boolean? Without an icon, with room for a longer text
local function Title(name, more, icon, plain, console)
    Icon(title.icon, icon, console)
    title.icon:SetShown(not plain)
    local top = plain and -26 or -108
    title.name:SetPoint("TOPLEFT", EDGE, top)
    title.name:SetPoint("TOPRIGHT", -EDGE, top)
    title.more:SetMaxLines(plain and 7 or 2)
    title.name:Say(name)
    title.more:Say(more)
end

local function CreateTitle()
    title = Panel(upper, 5, PAPER)
    title.icon = title:CreateTexture(nil, "ARTWORK")
    title.icon:SetSize(64, 64)
    title.icon:SetPoint("TOP", 0, -34)
    title.name = ns.Text(title, 21, true)
    title.name:SetMaxLines(2)
    title.more = ns.Text(title, 13.5)
    title.more:SetPoint("TOPLEFT", title.name, "BOTTOMLEFT", 0, -6)
    title.more:SetPoint("TOPRIGHT", title.name, "BOTTOMRIGHT", 0, -6)
    title.more:SetSpacing(2)
    Tint(title.more, GRAY)
end

---A dark cover over the stopped game
---@param text string?
---@param both boolean? Also over the lower screen
function Panels.Veil(text, both)
    veil:SetShown(text ~= nil)
    veil.below:SetShown(text ~= nil and both and not one or false)
    if text then
        veil.text:SetText(text)
    end
end

---The device has changed.
---@param single boolean Only one screen, the lower one
function Panels.Use(single, height)
    one, high = single, height
    veil:SetParent(one and lower or upper)
    veil:SetAllPoints(one and lower or upper)
    veil:SetFrameLevel(lower:GetFrameLevel() + 4)
    title:SetShown(title:IsShown() and not one)
    if open and open ~= "message" then
        Panels.Update()
    end
end

local function CreateVeil(resume)
    veil = Panel(upper, 4, INK, 0.72)
    veil.text = ns.Text(veil, 21, true)
    veil.text:SetPoint("BOTTOM", veil, "CENTER", 0, 2)
    veil.text:SetWidth(ns.WIDTH - 2 * EDGE)
    veil.hint = ns.Text(veil, 13.5)
    veil.hint:SetPoint("TOP", veil, "CENTER", 0, -6)
    veil.hint:SetText(L.GO_ON)
    Tint(veil.text, PAPER)
    Tint(veil.hint, PAPER)
    veil.below = Panel(lower, 4, INK, 0.72)
    veil:SetScript("OnMouseDown", resume)
    veil.below:SetScript("OnMouseDown", resume)
end

-- --------------------------------------------------------------- List

local function Item(place)
    return list.items[list.first + place]
end

-- Everything that a row can show at its right side
local function DrawValue(row, item, ink)
    row.value:Say(item.value and item.value() or nil)
    Tint(row.value, ink == PAPER and PAPER or GRAY)
    row.switch:SetShown(item.on ~= nil)
    if item.on then
        local on, color = item.on(), ns.Color()
        Paint(row.switch.ground, on and color or OFF)
        row.switch.knob:ClearAllPoints()
        row.switch.knob:SetPoint(on and "RIGHT" or "LEFT", on and -2 or 2, 0)
        Paint(row.switch.knob, on and not color.light and INK or PAPER)
    end
    row.slider:SetShown(item.slide ~= nil)
    if item.slide then
        row.slider:SetValue(item.percent())
    end
    for i, swatch in ipairs(row.colors) do
        swatch:SetShown(item.colors ~= nil)
        swatch.ring:SetShown(ns.db.color == i)
    end
end

local function Draw()
    local count = #list.items
    list.first = math.max(0, math.min(list.first, count - list.rows))
    local top = list.search:IsShown() and SEARCH or 0
    local height = (high - top) / list.rows
    for place, row in ipairs(list.row) do
        local item = place <= list.rows and Item(place) or nil
        row:SetShown(item ~= nil)
        if item then
            local chosen = list.chosen == list.first + place
            local dark = chosen and open == "games"
            local more = item.more
            if type(more) == "function" then
                more = more()
            end
            local ink = dark and PAPER or INK
            row:ClearAllPoints()
            row:SetPoint("TOPLEFT", 0, -top - (place - 1) * height)
            row:SetSize(ns.WIDTH, height)
            row.ground:SetShown(chosen)
            Paint(row.ground, dark and INK or LIGHT)
            row.line:SetShown(place < list.rows and not dark)
            local left = EDGE
            if open == "games" then
                Icon(row.icon, item.icon, item.console)
                row.icon:SetShown(item.id ~= nil)
                left = EDGE + 32 + 9
            else
                row.icon:Hide()
            end
            row.text:ClearAllPoints()
            row.text:SetPoint("LEFT", left, more and 7 or 0)
            row.text:SetWidth(item.wide and ns.WIDTH - left - EDGE or 0)
            row.text:Say(item.text)
            Tint(row.text, ink)
            row.more:Say(more)
            row.more:SetPoint("LEFT", left, -8)
            row.more:SetWidth(ns.WIDTH - left - (item.on and 44 or EDGE))
            Tint(row.more, dark and { 0.72, 0.73, 0.75 } or GRAY)
            DrawValue(row, item, ink)
        end
    end
    list.empty:SetShown(count == 0)
    list.bar:SetShown(count > list.rows)
    if count > list.rows then
        local room = high - top - 8
        list.bar:SetHeight(math.max(12, room * list.rows / count))
        list.bar:SetPoint("TOPRIGHT", -2.5, -top - 4 - (room - list.bar:GetHeight()) * list.first / (count - list.rows))
    end
    local item = list.items[list.chosen]
    if open == "games" then
        Title(item and item.text or ns.NAME, item and (item.more or item.maker), item and item.icon, nil, item and item.console)
    end
end

local function Choose(number)
    list.chosen = math.max(1, math.min(#list.items, number))
    if list.chosen <= list.first then
        list.first = list.chosen - 1
    elseif list.chosen > list.first + list.rows then
        list.first = list.chosen - list.rows
    end
    Draw()
end

local function Fill(what, items, rows, chosen)
    local same = open == what
    list.items, list.rows = items, rows
    if not same then
        list.first, list.chosen = 0, chosen
    end
    list.search:SetShown(what == "games" and #games >= SEARCH_FROM)
    Open(what)
    Draw()
end

---The buttons of the device move through the list.
---@param back fun() For B
function Panels.Press(button, back)
    if open == "message" then
        if button == 9 and message.button:IsShown() then
            message.button:GetScript("OnClick")(message.button)
        end
    elseif button == 5 or button == 6 then
        Choose((list.chosen or 0) + (button == 5 and -1 or 1))
    elseif button == 9 or button == 4 then
        local item = list.items[list.chosen]
        if item and item.click then
            item.click()
        end
    elseif button == 1 then
        back()
    end
end

local function CreateRow(place)
    local row = CreateFrame("Button", nil, list)
    row.ground = row:CreateTexture(nil, "BACKGROUND")
    row.ground:SetAllPoints(row)
    row.line = Paint(row:CreateTexture(nil, "BORDER"), LINE)
    row.line:SetPoint("BOTTOMLEFT")
    row.line:SetPoint("BOTTOMRIGHT")
    row.line:SetHeight(0.7)
    row.icon = row:CreateTexture(nil, "ARTWORK")
    row.icon:SetSize(32, 32)
    row.icon:SetPoint("LEFT", EDGE, 0)
    for _, name in ipairs({ "text", "more" }) do
        row[name] = ns.Text(row, name == "text" and 13.8 or 10.5)
        row[name]:SetJustifyH("LEFT")
        row[name]:SetWordWrap(false)
    end
    row.value = ns.Text(row, 13.8)
    row.value:SetPoint("RIGHT", -EDGE, 0)

    row.switch = CreateFrame("Frame", nil, row)
    row.switch:SetSize(27, 14)
    row.switch:SetPoint("RIGHT", -EDGE, 0)
    row.switch.ground = row.switch:CreateTexture(nil, "ARTWORK")
    row.switch.ground:SetAllPoints(row.switch)
    row.switch.knob = row.switch:CreateTexture(nil, "OVERLAY")
    row.switch.knob:SetSize(10, 10)

    row.slider = CreateFrame("Slider", nil, row)
    row.slider:SetSize(110, 24)
    row.slider:SetPoint("RIGHT", -EDGE, 0)
    row.slider:SetOrientation("HORIZONTAL")
    local track = Paint(row.slider:CreateTexture(nil, "BACKGROUND"), OFF)
    track:SetPoint("LEFT")
    track:SetPoint("RIGHT")
    track:SetHeight(2.5)
    local thumb = Paint(row.slider:CreateTexture(nil, "ARTWORK"), INK)
    thumb:SetSize(6, 14)
    row.slider:SetThumbTexture(thumb)
    row.slider:SetMinMaxValues(0, 100)
    row.slider:SetValueStep(5)
    row.slider:SetObeyStepOnDrag(true)
    row.slider:SetScript("OnValueChanged", function(_, value, byUser)
        local item = Item(place)
        if byUser and item and item.slide then
            item.slide(math.floor(value + 0.5))
        end
    end)

    row.colors = {}
    for i, color in ipairs(ns.COLORS) do
        local swatch = CreateFrame("Button", nil, row)
        swatch:SetSize(21, 21)
        swatch:SetPoint("RIGHT", -EDGE - (#ns.COLORS - i) * 26.5, 0)
        swatch.ring = Paint(swatch:CreateTexture(nil, "BACKGROUND"), INK)
        swatch.ring:SetPoint("TOPLEFT", -3, 3)
        swatch.ring:SetPoint("BOTTOMRIGHT", 3, -3)
        local gap = Paint(swatch:CreateTexture(nil, "BORDER"), PAPER)
        gap:SetPoint("TOPLEFT", -1.5, 1.5)
        gap:SetPoint("BOTTOMRIGHT", 1.5, -1.5)
        local ground = Paint(swatch:CreateTexture(nil, "ARTWORK"), color)
        ground:SetAllPoints(swatch)
        swatch:SetScript("OnClick", function()
            Item(place).colors(i)
            Draw()
        end)
        row.colors[i] = swatch
    end

    row:SetScript("OnEnter", function()
        list.chosen = list.first + place
        Draw()
    end)
    row:SetScript("OnClick", function()
        local item = Item(place)
        if item and item.click then
            item.click()
        end
    end)
    return row
end

local function CreateList()
    list = Panel(lower, 5, PAPER)
    list.items, list.rows, list.first, list.row = {}, 4, 0, {}
    for place = 1, MOST_ROWS do
        list.row[place] = CreateRow(place)
    end
    list.bar = Paint(list:CreateTexture(nil, "OVERLAY"), OFF)
    list.bar:SetWidth(2.5)
    list.empty = ns.Text(list, 13.8)
    list.empty:SetPoint("CENTER")
    list.empty:SetText(L.NOT_FOUND)
    Tint(list.empty, GRAY)
    list:EnableMouseWheel(true)
    list:SetScript("OnMouseWheel", function(_, delta)
        list.first = list.first - delta
        if open == "games" then
            list.chosen = math.max(1 + list.first, math.min(list.first + list.rows, list.chosen or 1))
        end
        Draw()
    end)

    local search = CreateFrame("EditBox", nil, list)
    list.search = search
    search:SetPoint("TOPLEFT", EDGE, 0)
    search:SetPoint("TOPRIGHT", -EDGE, 0)
    search:SetHeight(SEARCH)
    search:SetAutoFocus(false)
    search:SetFont(ns.ART .. "Text.ttf", 13.8, "")
    search:SetTextColor(INK[1], INK[2], INK[3])
    search:SetMaxLetters(40)
    local hint = ns.Text(search, 13.8)
    hint:SetPoint("LEFT")
    hint:SetText(L.SEARCH)
    Tint(hint, GRAY)
    local line = Paint(search:CreateTexture(nil, "BORDER"), INK)
    line:SetPoint("BOTTOMLEFT", -EDGE, 0)
    line:SetPoint("BOTTOMRIGHT", EDGE, 0)
    line:SetHeight(1)
    search:SetScript("OnEscapePressed", search.ClearFocus)
    search:SetScript("OnEnterPressed", search.ClearFocus)
    search:SetScript("OnTextChanged", function()
        hint:SetShown(search:GetText() == "")
        if open == "games" then
            list.first, list.chosen = 0, 1
            Panels.Games()
        end
    end)
end

-- -------------------------------------------------------------- Games

---@param answer table? New list from the app
---@param console table? The only console in it
---@param all fun()? If it only has the games of one console: shows all of them
function Panels.Games(answer, all, console)
    if answer then
        games = answer.games
        games.icons, games.places = answer.icons, answer.places
        games.all, games.console = all, console
    end
    local words, items = list.search:GetText():lower(), {}
    if games.all then
        items[1] = { text = L.ALL, click = games.all }
    end
    for _, game in ipairs(games) do
        local console = ns.Console(game.console) or ns.CONSOLES[1]
        if #games < SEARCH_FROM or ((game.title .. " " .. (game.more or "") .. " " .. (game.maker or "") .. " " .. console.name):lower():find(words, 1, true)) then
            items[#items + 1] = { id = game.id, text = game.title, more = game.more or console.face and console.name or nil, maker = game.maker, console = console, icon = game.icon, wide = true, click = function()
                list.search:ClearFocus()
                Panels.start(game)
            end }
        end
    end
    if games.all and #games == 0 then
        items[2] = { text = L.EMPTY, more = L.EMPTY_MORE:format(games.console.files or "." .. games.console.id), wide = true }
    end
    if games.places == 0 and not games.all then
        items[#items + 1] = { text = L.OWN, more = L.OWN_MORE, wide = true }
    end
    Fill("games", items, 4, games.all and items[2] and 2 or 1)
end

---@param items table Rows: { text, more = string or fun(), value = fun(), on = fun(), percent = fun(), slide = fun(percent), colors = fun(number), click = fun() }
---@param alone boolean There is no game to be seen above.
function Panels.Menu(items, alone)
    Fill("menu", items, 5)
    Title(ns.NAME)
    title:SetShown(alone and not one)
end

---A page of the introduction
function Panels.Page(name, more, items)
    open = nil
    Fill("tour", items, 4)
    Title(name, more, nil, true)
end

---Something in the menu has changed.
function Panels.Update()
    if open and open ~= "message" then
        Draw()
    end
end

-- --------------------------------------------------------------- Keys

local OPENER = 0 -- not a button of the console, but the key that opens and closes the device
local waiting -- number of the button that gets the next key
local taken -- number of the button that has the wanted key already

local function Wait(number)
    waiting, taken = number, nil
    list.box:SetFocus()
    Draw()
end

---The row for the key that opens and closes the device
function Panels.Opener()
    return { text = L.TOGGLE, value = function()
        if waiting == OPENER then
            return taken and L.TAKEN:format(ns.ButtonName(ns.Device.console, taken) or L["B" .. taken]) or L.PRESS
        end
        return ns.db.toggle and GetBindingText(ns.db.toggle) or L.NONE
    end, more = function() -- the key may have done something else until now
        local action = ns.db.toggle and GetBindingAction(ns.db.toggle) or ""
        return action ~= "" and L.INSTEAD:format(_G["BINDING_NAME_" .. action] or action) or nil
    end, click = function()
        Wait(OPENER)
    end }
end

function Panels.Keys(back)
    local items = { { text = L.BACK, click = back }, Panels.Opener() }
    for _, i in ipairs({ 5, 6, 7, 8, 9, 1, 10, 2, 11, 12, 4, 3 }) do
        local name = ns.ButtonName(ns.Device.console, i)
        if name then
            items[#items + 1] = { text = name, value = function()
                return waiting == i and L.PRESS or GetBindingText(ns.db.keys[i])
            end, click = function()
                Wait(i)
            end }
        end
    end
    items[#items + 1] = { text = L.DEFAULTS, click = function()
        for i, key in ipairs(ns.KEYS) do
            ns.db.keys[i] = key
        end
        ns.db.toggle = nil
        ns.Input.Bind()
        Draw()
    end }
    Fill("keys", items, 5)
end

local function SetKey(key)
    if waiting == OPENER and key ~= "ESCAPE" then
        if key:find("SHIFT$") or key:find("CTRL$") or key:find("ALT$") or key:find("META$") then
            return -- only together with another key
        end
        key = ns.Chord(key)
        for i, other in ipairs(ns.db.keys) do
            if other == key then
                taken = i
                return Draw()
            end
        end
        ns.db.toggle = key
        ns.Input.Bind()
    elseif waiting and key ~= "ESCAPE" then
        if key == ns.db.toggle then
            ns.db.toggle = nil
            ns.Input.Bind()
        end
        for i, other in ipairs(ns.db.keys) do
            if other == key then
                ns.db.keys[i] = ns.db.keys[waiting] -- the two swap
            end
        end
        ns.db.keys[waiting] = key
    end
    list.box:ClearFocus()
end

-- ------------------------------------------------------------ Message

---@param text string
---@param click function? With a button below the text, called on a click
---@param label string?
function Panels.Message(text, click, label)
    message.text:SetText(text)
    message.button:SetShown(click ~= nil)
    message.button.text:SetText(label or L.AGAIN)
    message.button:SetScript("OnClick", click)
    Title(ns.NAME)
    Open("message")
end

local function CreateMessage()
    message = Panel(lower, 5, PAPER)
    message.text = ns.Text(message, 13.8)
    message.text:SetPoint("LEFT", 18, 14)
    message.text:SetPoint("RIGHT", -18, 14)
    message.text:SetSpacing(3)
    message.button = CreateFrame("Button", nil, message)
    message.button:SetSize(150, 27)
    message.button:SetPoint("BOTTOM", 0, 14)
    Paint(message.button:CreateTexture(nil, "BACKGROUND"), INK):SetAllPoints(message.button)
    message.button.text = ns.Text(message.button, 13.8)
    message.button.text:SetPoint("CENTER")
    Tint(message.button.text, PAPER)
end

---@param above table Frame of the upper screen
---@param below table Frame of the lower screen
---@param options table { folder = with the icons, start = fun(game), resume = fun() }
function Panels.Create(above, below, options)
    upper, lower, folder = above, below, options.folder
    Panels.start = options.start
    CreateTitle()
    CreateVeil(options.resume)
    CreateList()
    CreateMessage()
    list.box = ns.Input.Box(list, SetKey, function() end, function()
        if not list.box:HasFocus() then
            waiting = nil
        end
        if open == "keys" or open == "tour" then
            Draw()
        end
    end)
end
