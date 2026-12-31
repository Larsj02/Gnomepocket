-- What the player sees of each console: its name, its device and its buttons. How it is emulated is in emulator/src/consoles.rs.
local _, ns = ...

-- Numbers of the buttons as in Core.lua. `face`: number, and what is written on it
local TWO = { { 1, "B" }, { 9, "A" } }

---form: the device in Device.lua. fill: the picture fills the screen, as on a television, although its dots are not square then. files: their endings, if not the id
ns.CONSOLES = {
    { id = "ds", name = "Nintendo DS", form = "fold", files = ".nds", words = { "nds" } },
    { id = "gb", name = "Game Boy", form = "upright", face = TWO },
    { id = "gbc", name = "Game Boy Color", form = "upright", face = TWO },
    { id = "gba", name = "Game Boy Advance", form = "wide", face = TWO, shoulders = true },
    { id = "gg", name = "Game Gear", form = "wide", face = { { 1, "1" }, { 9, "2" } }, no_select = true },
    { id = "sms", name = "Master System", form = "wide", face = { { 1, "1" }, { 9, "2" } }, start = "Pause", no_select = true },
    { id = "nes", name = "NES", form = "wide", face = TWO },
    { id = "md", name = "Mega Drive", form = "wide", face = { { 2, "A" }, { 1, "B" }, { 9, "C" }, { 11, "X" }, { 10, "Y" }, { 12, "Z" } }, select = "Mode", files = ".md, .gen", words = { "gen", "genesis" } },
    { id = "pce", name = "PC Engine", form = "wide", face = { { 1, "II" }, { 9, "I" } }, start = "Run", fill = true, words = { "tg16" } },
}

local known = {}
for _, console in ipairs(ns.CONSOLES) do
    known[console.id] = console
    for _, word in ipairs(console.words or {}) do
        known[word] = console
    end
end

---@param word string? Its id, or another word that players use
---@return table? console
function ns.Console(word)
    return known[word]
end

---What is written on a button of this console, nil if it has none
function ns.ButtonName(console, number)
    if not console.face or number >= 5 and number <= 8 then
        return ns.L["B" .. number]
    elseif number == 4 then
        return console.start or ns.L.B4
    elseif number == 3 then
        return not console.no_select and (console.select or ns.L.B3) or nil
    end
    for _, button in ipairs(console.face) do
        if button[1] == number then
            return button[2]
        end
    end
    return console.shoulders and number >= 11 and ns.L["B" .. number] or nil
end
