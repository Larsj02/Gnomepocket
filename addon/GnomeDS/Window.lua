-- Brings the device to life: games, menu, pauses, flights and the commands
local addon, ns = ...
local L = ns.L
local Input, Panels, Device = ns.Input, ns.Panels, ns.Device

local RATE, CALM_RATE = 72, 8 -- pictures per second while the game runs, and while it stands still
local PLAY, PEN = 1, 2 -- flags for the app
local VOLUME, RESET, COLOR = 1, 2, 3 -- events for the app
local ALIVE = 20 -- seconds between two questions whether everything is well
local NOTE = 4 -- seconds that a message stays
local SIZES = { 0.5, 0.7, 0.93 } -- part of the height of the screen that small, medium and large may take

local window, view, note, upper, lower
local link
local playing -- title of the running game
local game -- the last answer about it: console, and size of its picture
local only -- the console whose games are to be seen, nil for all
local wanted = false -- show the list, even if a game runs
local paused -- text that says why the game waits, or nil
local eager = false -- take the keyboard as soon as the game is there
local flying = false
local wantMenu = false -- show the menu as soon as the app has answered
local sizing -- where the mouse holds the corner, or nil
local alive, volume, volumeSent, volumeAt = 0, 0, 0, 0

local function Running()
    return playing ~= nil and not paused and not Panels.IsOpen()
end

local function Say(text)
    note.text:SetText(text)
    note:SetAlpha(1)
    note:Show()
    note.ends = GetTime() + NOTE
end

local function Update()
    Panels.Veil(playing and not Panels.IsOpen() and paused or nil, true)
    view:SetRate(Running() and RATE or CALM_RATE)
end

local function KeyboardChanged()
    if Input.HasKeyboard() then
        Say(L.KEYBOARD)
    elseif Running() and not wanted and not Panels.IsOpen() then
        Say(L.CLICK)
    end
end

local Place

---Becomes another device, if it isn't yet.
local function Use(console, wide, high)
    if Device.console == console and Device.wide == wide and Device.high == high then
        return
    end
    Device.wide, Device.high = wide, high
    Device.Use(console, wide, high)
    Panels.Use(Device.one, lower:GetHeight())
    note:ClearAllPoints()
    note:SetPoint("BOTTOMLEFT", Device.one and lower or upper)
    note:SetPoint("BOTTOMRIGHT", Device.one and lower or upper)
    if wide then
        view:SetPart(wide, high, true)
    else
        view:SetPart(ns.WIDTH, 2 * ns.HEIGHT + ns.HINGE)
    end
    if window:IsShown() then
        Place()
    end
end

local function UseOfGame()
    local console = ns.Console(game.console) or ns.CONSOLES[1]
    ns.db.console = console.id
    Use(console, game.wide, game.high)
end

---@param why string? nil: go on
local function Pause(why)
    paused = why
    if why then
        Input.Release()
        note:Hide()
    end
    Update()
end

local function ToPicture()
    UseOfGame()
    paused = nil
    Panels.Hide()
    Update()
    Input.Take()
end

local function Back()
    if playing then
        ToPicture()
    end
end

-- What the app says about the running game
local function Take(answer)
    if answer.volume and volume == volumeSent then
        volume, volumeSent = answer.volume, answer.volume
    end
    playing = answer.playing and answer.title or nil
    game = playing and answer or nil
    alive = 0
    if answer.why == "disk" then
        Say(ns.Reason("disk"))
    end
end

local Connect, Menu

local function Failed(reason)
    if reason == "off" then
        return -- the window was closed
    end
    Input.Release()
    Panels.Message(ns.Reason(reason), Connect)
    Update()
end

local function AskForGames(done)
    local console = only
    link:Ask("list", { locale = GetLocale(), console = console and console.id }, function(answer)
        if console ~= only then
            return -- the player has chosen another one meanwhile
        end
        Take(answer)
        done(answer)
        Update()
    end, Failed)
end

local function ShowGames(answer)
    note:Hide() -- it would lie over the list
    Panels.Games(answer, only and function()
        ns.Choose()
    end, only)
end

function Connect()
    if only then
        ns.db.console = only.id
        Use(only)
    end
    Panels.Message(L.CONNECTING)
    Update()
    link:Event(COLOR, ns.db.color)
    AskForGames(function(answer)
        if not playing or wanted then
            ShowGames(answer)
            if wantMenu then
                Menu()
            end
        else
            UseOfGame()
            Panels.Hide()
            if eager and not (GetCurrentKeyBoardFocus and GetCurrentKeyBoardFocus()) then
                Input.Take()
            end
        end
        eager, wantMenu, wanted = false, false, false
    end)
end

local function Finish(menu)
    ns.db.seen = true
    Device.Point(nil)
    if playing then
        return (menu and Menu or ToPicture)()
    end
    wantMenu = menu or false
    Connect()
end

local function Games()
    if Panels.Which() == "tour" then
        return Finish()
    elseif Panels.Which() == "games" then
        return Back()
    end
    Input.Release()
    if only then
        return ns.Choose()
    end
    Panels.Games()
    Update()
    AskForGames(function(answer) -- there may be new ones
        if Panels.Which() == "games" then
            ShowGames(answer)
        end
    end)
end

local function Start(chosen)
    Panels.Message(L.STARTING)
    playing = nil
    Update()
    link:Ask("start", { id = chosen.id }, function(answer)
        playing, game, alive = answer.title, answer, 0
        ToPicture()
    end, function(reason)
        if reason == "no_app" then
            return Failed(reason)
        end
        Panels.Message(ns.Reason(reason), function()
            Panels.Games()
        end, L.BACK)
    end)
end

local function Order(name, good)
    link:Ask(name, {}, function()
        if Panels.Which() == "menu" then
            ToPicture()
        end
        Say(good)
    end, function(reason)
        Say(ns.Reason(reason))
    end)
end

local function Quit()
    Input.Release()
    playing = nil
    link:Ask("stop", {}, Take, function() end)
    Panels.Games()
    Update()
end

-- --------------------------------------------------------------- Place

local function Pixel()
    local _, height = GetPhysicalScreenSize()
    return 768 / height
end

local function Whole(number)
    return math.abs(number - math.floor(number + 0.5)) < 0.001
end

-- How many real pixels a unit has. A dot of the game gets whole or half steps, others look uneven.
local function Dots()
    local width, height = GetPhysicalScreenSize()
    if ns.db.dots then -- the player has pulled the corner
        return math.max(0.5 / Device.UNIT, math.min(ns.db.dots, width / Device.WIDTH, height / Device.HEIGHT))
    end
    return math.max(0.5, math.floor(SIZES[ns.db.size] * height / Device.WEIGHT * Device.UNIT * 2) / 2) / Device.UNIT
end

-- The picture is only sharp if its corner lies on a whole pixel. The place is remembered in pixels, so that it fits every size.
local function Straighten()
    local db, dots = ns.db, Dots()
    local left, top = window:GetLeft(), window:GetTop()
    if not left then
        return
    end
    local _, height = GetPhysicalScreenSize()
    db.x = math.floor((left + Device.LEFT) * dots + 0.5) - Device.LEFT * dots
    db.y = math.floor(height - (top - Device.TOP) * dots + 0.5) - Device.TOP * dots
    window:ClearAllPoints()
    window:SetPoint("TOPLEFT", UIParent, "TOPLEFT", db.x / dots, -db.y / dots)
end

function Place()
    local db = ns.db
    db.size = SIZES[db.size] and db.size or 2
    local dots = Dots()
    window:SetScale(Pixel() * dots)
    view:SetFilter(Device.sharp and Whole(dots * Device.UNIT) and "NEAREST" or "LINEAR")
    window:ClearAllPoints()
    if db.x then
        window:SetPoint("TOPLEFT", UIParent, "TOPLEFT", db.x / dots, -db.y / dots)
    else
        window:SetPoint("CENTER")
    end
    Straighten()
end

local function Resize()
    if ns.db.dots then
        ns.db.dots = nil
    else
        ns.db.size = ns.db.size % #SIZES + 1
    end
    Place()
    Panels.Update()
end

-- Where the mouse is, in pixels from the upper left corner of the screen
local function Mouse()
    local x, y = GetCursorPosition()
    local _, height = GetPhysicalScreenSize()
    return x / Pixel(), height - y / Pixel()
end

-- The player pulls the corner, the opposite one stays where it is.
local function Pull()
    local x, y = Mouse()
    local width, height = Device.WIDTH, Device.HEIGHT
    x, y = x - sizing.x - sizing.left, y - sizing.y - sizing.top
    local dots = (x * width + y * height) / (width * width + height * height)
    local whole = math.floor(dots * Device.UNIT + 0.5) / Device.UNIT
    dots = whole > 0 and math.abs(dots - whole) < 0.05 and whole or math.floor(dots * 100 + 0.5) / 100 -- whole steps are the sharp ones
    if dots ~= ns.db.dots then
        ns.db.dots, ns.db.x, ns.db.y = dots, sizing.left, sizing.top
        ns.db.dots = Dots()
        Place()
    end
end

local function Hold(on)
    sizing = nil
    if on then
        local x, y = Mouse()
        local dots = Dots()
        sizing = { left = ns.db.x, top = ns.db.y, x = x - ns.db.x - Device.WIDTH * dots, y = y - ns.db.y - Device.HEIGHT * dots }
    end
    Panels.Update()
end

-- --------------------------------------------------------------- Menu

local function Switch(name, text, more, off)
    return { text = text, more = more, on = function()
        return (ns.db[name] or false) ~= (off or false)
    end, click = function()
        ns.db[name] = not ns.db[name]
        ns.MinimapButton.Update()
        Panels.Update()
    end }
end

local function Colors()
    return { text = L.COLOR, colors = function(number)
        ns.db.color = number
        Device.Paint()
        ns.MinimapButton.Update()
        link:Event(COLOR, number)
    end }
end

local PAGES = 4

local function Tour(page)
    Use(ns.CONSOLES[1]) -- it needs both screens
    Input.Release()
    note:Hide()
    Device.Point(page == 3 and "close" or page == 4 and "menu" or nil)
    local keys, items = ns.db.keys, {}
    local more = L["T" .. page .. "_MORE"]
    if page == 1 then
        items[1] = Colors()
    elseif page == 2 then
        local function Key(button)
            return GetBindingText(keys[button])
        end
        more = more:format(table.concat({ Key(5), Key(7), Key(6), Key(8) }, " "), Key(9), Key(1))
        items[1] = { text = L.KEYS, click = function()
            Panels.Keys(function()
                Tour(2)
            end)
        end }
    elseif page == 3 then
        items[1] = Panels.Opener()
    else
        items[1], items[2] = Switch("flight", L.FLIGHT, L.FLIGHT_MORE), Switch("landing", L.LANDING)
    end
    items[#items + 1] = { text = page < PAGES and L.NEXT or L.DONE, value = function()
        return page .. " / " .. PAGES
    end, click = function()
        if page < PAGES then
            Tour(page + 1)
        else
            Finish()
        end
    end }
    if page == 1 then
        items[3] = { text = L.SKIP, click = function()
            Finish()
        end }
    end
    Panels.Page(L["T" .. page], more, items)
    Update()
end

local function Items()
    local items = {}
    local function Add(item)
        items[#items + 1] = item
    end
    if playing then
        Add({ text = L.SAVE, click = function()
            Order("save", L.SAVED)
        end })
        Add({ text = L.LOAD, click = function()
            Order("restore", L.LOADED)
        end })
    end
    Add({ text = L.KEYS, click = function()
        Panels.Keys(Menu)
    end })
    Add({ text = L.SIZE, value = function()
        return ns.db.dots and L.OWN_SIZE or L["SIZE" .. ns.db.size]
    end, click = Resize })
    Add(Colors())
    Add({ text = L.VOLUME, percent = function()
        return volume
    end, slide = function(percent)
        volume = percent
    end })
    Add(Switch("flight", L.FLIGHT, L.FLIGHT_MORE))
    Add(Switch("landing", L.LANDING))
    Add(Switch("no_button", L.MINIMAP, nil, true))
    Add({ text = L.TOUR, click = function()
        Tour(1)
    end })
    if playing then
        Add({ text = L.RESET, click = function()
            link:Event(RESET)
            ToPicture()
        end })
        Add({ text = L.QUIT, click = Quit })
    end
    return items
end

function Menu()
    Input.Release()
    note:Hide()
    Panels.Menu(Items(), not playing)
    Update()
end

local function MenuButton()
    if Panels.Which() == "tour" then
        Finish(true)
    elseif Panels.Which() ~= "menu" then
        if Panels.Which() ~= "message" then
            Menu()
        end
    elseif playing then
        ToPicture()
    else
        Panels.Games()
    end
end

-- -------------------------------------------------------------- Window

local function Tick(elapsed)
    local running = Running()
    local down, x, y = Input.Pen()
    local buttons = running and Input.Buttons() or 0
    down = down and running and not Device.one
    link:SetState((running and PLAY or 0) + (down and PEN or 0), buttons, down and x or 0, down and y or 0)
    Device.Light(Input.Buttons())
    Device.Hover()
    if sizing then
        Pull()
    end
    if note:IsShown() then
        note:SetAlpha(math.max(0, math.min(1, (note.ends - GetTime()) * 3)))
        note:SetShown(GetTime() < note.ends)
    end
    volumeAt = volumeAt + elapsed
    if volume ~= volumeSent and volumeAt > 0.1 then
        link:Event(VOLUME, volume)
        volumeSent, volumeAt = volume, 0
    end
    alive = running and alive + elapsed or 0
    if alive > ALIVE then
        alive = -1000 -- until the answer is there
        link:Ask("alive", {}, function(answer)
            Take(answer)
            if not playing then
                Failed(answer.why or "crashed")
            end
            Update()
        end, Failed)
    end
end

local function Create()
    window = CreateFrame("Frame", "GnomepocketWindow", UIParent)
    window:Hide()
    window:SetIgnoreParentScale(true)
    window:SetFrameStrata("HIGH")
    window:SetToplevel(true)
    window:SetClampedToScreen(true)
    window:SetMovable(true)
    window:EnableMouse(true)
    window:RegisterForDrag("LeftButton")
    window:SetScript("OnDragStart", window.StartMoving)
    window:SetScript("OnDragStop", function()
        window:StopMovingOrSizing()
        Straighten()
    end)
    local picture
    upper, lower, picture = Device.Create(window, {
        games = Games, menu = MenuButton,
        close = function()
            ns.Toggle()
        end,
        size = Hold,
        press = function(button)
            if button and Panels.IsOpen() then
                Panels.Press(button, Back)
            else
                Input.Touch(button)
            end
        end,
    })
    view = link:Screen(picture, { width = ns.WIDTH, height = 2 * ns.HEIGHT + ns.HINGE, rate = RATE })

    note = CreateFrame("Frame", nil, window)
    note:SetHeight(21)
    note:SetFrameLevel(window:GetFrameLevel() + 40)
    note:Hide()
    local ground = note:CreateTexture(nil, "BACKGROUND")
    ground:SetAllPoints(note)
    ground:SetColorTexture(0.09, 0.094, 0.106, 0.9)
    note.text = ns.Text(note, 10.5)
    note.text:SetPoint("CENTER", 0, 0.5)
    note.text:SetTextColor(1, 1, 1)

    Panels.Create(upper, lower, { folder = "Interface\\AddOns\\" .. addon .. "_Data\\", start = Start, resume = ToPicture })
    Input.Create(window, upper, lower, function()
        if Panels.IsOpen() then
            Back() -- a click on the picture above the menu
            return false
        end
        return Running()
    end, KeyboardChanged)
    Use(ns.Console(ns.db.console))

    window:SetScript("OnUpdate", function(_, elapsed)
        Tick(elapsed)
    end)
    window:SetScript("OnShow", function()
        Place()
        link:SetShown(true)
        view:Start()
        paused = nil
        if ns.db.seen then
            Connect()
        else
            Tour(1)
        end
    end)
    window:SetScript("OnHide", function()
        Input.Release()
        note:Hide()
        sizing = nil
        Device.Point(nil)
        view:Stop()
        link:SetState(0, 0, 0, 0)
        C_Timer.After(0.5, function() -- the app must see that the game pauses
            if not window:IsShown() then
                link:SetShown(false)
            end
        end)
    end)
end

---Shows the games of one console on its device. A running game waits until another one starts.
---@param console table? nil: all games
function ns.Choose(console)
    only, wanted = console, true
    if not window or not window:IsShown() then
        return ns.Toggle()
    end
    Input.Release()
    if Panels.Which() ~= "tour" then
        Connect()
    end
end

---@param key boolean? By the key of the player: then a running game gets the keyboard at once.
function ns.Toggle(key)
    if not window then
        Create()
    end
    if window:IsShown() then
        only, wanted = nil, false
        ns.Fold.Play(window, true, function() end)
        window:Hide()
    else
        if only then
            Use(only) -- so that the right one opens
        end
        eager = eager or key == true and not InCombatLockdown()
        window:SetAlpha(0) -- it is there and connects while the device still opens
        window:Show()
        ns.Fold.Play(window, false, function()
            window:SetAlpha(1)
        end)
    end
end

-- -------------------------------------------------------------- Events

local function TakeOff()
    if flying or not UnitOnTaxi("player") then
        return
    end
    flying = true
    if not ns.db.flight then
        return
    elseif not window or not window:IsShown() then
        eager = true
        ns.Toggle()
    elseif playing and not Running() and not Panels.Which() then
        ToPicture()
    end
end

local EVENTS = {
    PLAYER_REGEN_DISABLED = function() -- a fight needs the keys and the view, so the device puts itself away
        if window and window:IsShown() then
            ns.Toggle()
        end
    end,
    PLAYER_REGEN_ENABLED = Input.Bind,
    -- Many things take the control away. A flight can be seen a moment later.
    PLAYER_CONTROL_LOST = function()
        C_Timer.After(0.5, TakeOff)
        C_Timer.After(2, TakeOff)
    end,
    PLAYER_CONTROL_GAINED = function()
        if flying and ns.db.landing and window and window:IsShown() and Running() then
            Pause(L.LANDED)
        end
        flying = false
    end,
    PLAYER_ENTERING_WORLD = function()
        flying = UnitOnTaxi("player") -- after a reload in the air
    end,
}

local function Command(text)
    text = text:lower():match("^%s*(.-)%s*$")
    if text == "" then
        ns.Toggle()
    elseif text == "reset" then
        ns.db.x, ns.db.y, ns.db.dots, ns.db.size = nil, nil, nil, 2
        if window then
            Place()
        end
    elseif ns.Console(text) then
        ns.Choose(ns.Console(text))
    else
        local all = {}
        for i, console in ipairs(ns.CONSOLES) do
            all[i] = console.id
        end
        DEFAULT_CHAT_FRAME:AddMessage("|cffffd100" .. ns.NAME .. ":|r " .. L.HELP:format(table.concat(all, ", ")))
    end
end

local loader = CreateFrame("Frame")
loader:RegisterEvent("ADDON_LOADED")
loader:SetScript("OnEvent", function(self, event, name)
    if event ~= "ADDON_LOADED" then
        return EVENTS[event]()
    elseif name ~= addon then
        return
    end
    self:UnregisterEvent("ADDON_LOADED")
    ns.db = ns.Settings()
    link = ns.GnomeLink.New(ns.ID, { data = addon .. "_Data", saved = ns.db.link, protocol = ns.PROTOCOL })
    link:SetShown(false)
    SLASH_GNOMEPOCKET1, SLASH_GNOMEPOCKET2 = "/pocket", "/gnomepocket"
    SlashCmdList.GNOMEPOCKET = Command
    ns.MinimapButton.Update()
    Input.Bind()
    for other in pairs(EVENTS) do
        self:RegisterEvent(other)
    end
end)
