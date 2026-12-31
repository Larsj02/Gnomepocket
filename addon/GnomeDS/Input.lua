-- Keys, the buttons on the device and the pen. They only ever go to the app and never back into the game.
-- An invisible text field holds the keyboard while you play, so no key reaches your action bars.
local _, ns = ...

local Input = {}
ns.Input = Input

local screen, box
local held = {} -- keys that are down
local touched -- button of the device under the mouse
local pen = false

---@return number buttons One bit for each button
function Input.Buttons()
    local buttons = 0
    for i, key in ipairs(ns.db.keys) do
        if held[key] or touched == i then
            buttons = buttons + 2 ^ (i - 1)
        end
    end
    return buttons
end

---A click on a button of the device, nil when it ends
function Input.Touch(button)
    touched = button
end

---@return boolean down, number x, number y On the lower screen of the DS, in its pixels
function Input.Pen()
    if not pen then
        return false, 0, 0
    end
    local x, y = GetCursorPosition()
    local scale = screen:GetEffectiveScale()
    x = math.floor((x / scale - screen:GetLeft()) / screen:GetWidth() * ns.WIDTH)
    y = math.floor((screen:GetTop() - y / scale) / screen:GetHeight() * ns.HEIGHT)
    return true, math.max(0, math.min(ns.WIDTH - 1, x)), math.max(0, math.min(ns.HEIGHT - 1, y))
end

function Input.HasKeyboard()
    return box:HasFocus()
end

function Input.Take()
    box:SetFocus()
end

---Everything back to the game
function Input.Release()
    pen, touched = false, nil
    wipe(held)
    box:ClearFocus()
end

---A text field that nobody sees, which gets every key
function Input.Box(parent, down, up, changed)
    local field = CreateFrame("EditBox", nil, parent)
    field:SetSize(1, 1)
    field:SetPoint("BOTTOMLEFT")
    field:SetAlpha(0)
    field:SetAutoFocus(false)
    field:EnableMouse(false)
    field:SetFontObject(GameFontHighlightSmall)
    field:SetScript("OnKeyDown", function(_, key)
        down(key == "NUMPADENTER" and "ENTER" or key)
    end)
    field:SetScript("OnKeyUp", function(_, key)
        up(key == "NUMPADENTER" and "ENTER" or key)
    end)
    field:SetScript("OnChar", function(self)
        self:SetText("")
    end)
    field:SetScript("OnEditFocusLost", changed)
    field:SetScript("OnEditFocusGained", changed)
    return field
end

local opener

---The key that opens and closes the device works everywhere in the game. It can't be changed in combat, so this is called again after it.
function Input.Bind()
    if InCombatLockdown() or not opener and not ns.db.toggle then
        return
    end
    if not opener then
        opener = CreateFrame("Button", "GnomepocketOpener", UIParent)
        opener:RegisterForClicks("AnyDown")
        opener:SetScript("OnClick", function()
            ns.Toggle(true)
        end)
    end
    ClearOverrideBindings(opener)
    if ns.db.toggle then
        SetOverrideBindingClick(opener, false, ns.db.toggle, "GnomepocketOpener")
    end
end

---@param device table A click outside of it gives the keyboard back.
---@param upper table Frame of the upper screen
---@param lower table Frame of the lower screen, for the pen
---@param clicked fun(): boolean Called before a click counts. False: it was meant for something else.
---@param changed fun() The keyboard changed hands.
function Input.Create(device, upper, lower, clicked, changed)
    screen = lower
    box = Input.Box(device, function(key)
        if ns.db.toggle and ns.Chord(key) == ns.db.toggle then
            return ns.Toggle(true) -- the key of the player doesn't reach the game while we have the keyboard
        end
        held[key] = true
    end, function(key)
        held[key] = nil
    end, function()
        wipe(held)
        changed()
    end)
    box:SetScript("OnEscapePressed", Input.Release)

    for _, frame in ipairs({ upper, lower }) do
        frame:EnableMouse(true)
        frame:SetScript("OnMouseDown", function(_, button)
            if clicked() then
                box:SetFocus()
                pen = button == "LeftButton" and frame == lower
            end
        end)
        frame:SetScript("OnMouseUp", function(_, button)
            if button == "LeftButton" then
                pen = false
            end
        end)
    end
    device:RegisterEvent("GLOBAL_MOUSE_DOWN")
    device:SetScript("OnEvent", function()
        if box:HasFocus() and not device:IsMouseOver() then
            Input.Release()
        end
    end)
end
