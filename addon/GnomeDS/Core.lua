-- Names, texts, colors and settings
local addon, ns = ...

ns.NAME = "Gnome Pocket" -- the public name, in the app it is in core/src/lib.rs
ns.ID, ns.PROTOCOL = "GDS1", 2 -- the same in the app
ns.WIDTH, ns.HEIGHT, ns.HINGE = 256, 192, 64 -- one screen, and the dots between the two, the same in the app
ns.ART = "Interface\\AddOns\\" .. addon .. "\\Art\\"

-- The case, and the color of what is written on it
ns.COLORS = {
    { 0xE0, 0x14, 0x2A, light = true }, { 0x5B, 0x35, 0xD5, light = true }, { 0x00, 0xA9, 0xB8 }, { 0x8F, 0xCF, 0x2B }, { 0xD5, 0xE2, 0xEA },
}
for _, color in ipairs(ns.COLORS) do
    color[1], color[2], color[3] = color[1] / 255, color[2] / 255, color[3] / 255
end

local EN = {
    GAMES = "Games", MENU = "Menu", START = "Start", SELECT = "Select", SEARCH = "Search",
    SAVE = "Save state", LOAD = "Load state", RESET = "Restart game", KEYS = "Keys", SIZE = "Size", COLOR = "Color", VOLUME = "Volume", QUIT = "Close game",
    SIZE1 = "Small", SIZE2 = "Medium", SIZE3 = "Large",
    FLIGHT = "Flight Mode", FLIGHT_MORE = "Opens when you take a flight path", LANDING = "Pause after landing", MINIMAP = "Button at the minimap",
    TOGGLE = "Open and close", NONE = "None", TAKEN = "Taken: %s", INSTEAD = "Instead of: %s", OWN_SIZE = "Custom", PUT_AWAY = "Put away", TOUR = "Introduction",
    NEXT = "Next", SKIP = "Skip", DONE = "Let's go",
    T1 = "Welcome", T1_MORE = "Pick a color for your device.",
    T2 = "How to play", T2_MORE = "%s are the direction buttons, %s and %s are A and B. On the lower screen the mouse is the pen. Esc gives the keyboard back to WoW.",
    T3 = "Put it away", T3_MORE = "The arrow at the top right does that, and your game waits. Take it out again at the minimap or with a key of your own. Drag the lower right corner to change the size.",
    T4 = "The menu", T4_MORE = "The button at the lower left has save states, volume, keys and all the rest. These two are there as well:",
    ALL = "All games", OTHER = "Right-click for the other consoles",
    BACK = "Back", DEFAULTS = "Defaults", AGAIN = "Try again",
    PAUSED = "Paused", LANDED = "You have landed", GO_ON = "Click to go on",
    CONNECTING = "Connecting to the app ...", STARTING = "Starting ...", SAVED = "State saved.", LOADED = "State loaded.",
    KEYBOARD = "The game has your keyboard. Esc gives it back.", CLICK = "Click the picture to play.",
    PRESS = "Press a key ...",
    EMPTY = "No games yet", EMPTY_MORE = "Put %s files into your folder.",
    OWN = "Your own games", OWN_MORE = "Choose their folder in the app on your PC.", NOT_FOUND = "Nothing found.",
    HELP = "/pocket opens and closes the window. /pocket reset puts it back in the middle. With a console it shows the games of it: %s.",
    B1 = "B", B2 = "Y", B3 = "Select", B4 = "Start", B5 = "Up", B6 = "Down", B7 = "Left", B8 = "Right", B9 = "A", B10 = "X", B11 = "L", B12 = "R",
    -- Reasons
    no_app = "The app isn't answering. Start " .. ns.NAME .. " on your PC and keep the top left corner of the game free.",
    slow = "The app takes too long. Please try again.", damaged = "That was damaged on the way. Please try again.",
    crashed = "The game has crashed. Choose it from the list again.", no_emulator = "The app is incomplete. Please install it again.",
    no_game = "This file is damaged, or it is not a game for this console.", unreadable = "The app can't find or read this file.",
    encrypted = "This copy is encrypted and can't be played. Copy your card again with a tool that decrypts it.",
    no_place_to_save = "The app can't create its folder for saved games.", disk = "Saving didn't work. Is the disk full?",
    no_state = "There is no saved state for this game yet.", other_version = "This state is from another version of the emulator.",
    nothing_runs = "No game is running.",
}
local DE = {
    GAMES = "Spiele", MENU = "Menü", SEARCH = "Suchen",
    SAVE = "Stand sichern", LOAD = "Stand laden", RESET = "Spiel neu starten", KEYS = "Tasten", SIZE = "Größe", COLOR = "Farbe", VOLUME = "Lautstärke", QUIT = "Spiel beenden",
    SIZE1 = "Klein", SIZE2 = "Mittel", SIZE3 = "Groß",
    FLIGHT_MORE = "Öffnet sich, wenn du losfliegst", LANDING = "Pause nach der Landung", MINIMAP = "Knopf an der Minikarte",
    TOGGLE = "Auf und zu", NONE = "Keine", TAKEN = "Belegt: %s", INSTEAD = "Statt: %s", OWN_SIZE = "Eigene", PUT_AWAY = "Wegstecken", TOUR = "Einführung",
    NEXT = "Weiter", SKIP = "Überspringen", DONE = "Los geht's",
    T1 = "Willkommen", T1_MORE = "Such dir eine Farbe für dein Gerät aus.",
    T2 = "So spielst du", T2_MORE = "%s sind das Steuerkreuz, %s und %s sind A und B. Auf dem unteren Bildschirm ist die Maus der Stift. Esc gibt WoW die Tastatur zurück.",
    T3 = "Wegstecken", T3_MORE = "Das macht der Pfeil oben rechts, dein Spiel wartet solange. Raus holst du es an der Minikarte oder mit einer eigenen Taste. An der Ecke unten rechts ziehst du es größer.",
    T4 = "Das Menü", T4_MORE = "Unter dem Knopf links unten findest du Spielstände, Lautstärke, Tasten und alles andere. Auch diese beiden:",
    ALL = "Alle Spiele", OTHER = "Rechtsklick für die anderen Konsolen",
    BACK = "Zurück", DEFAULTS = "Vorgabe", AGAIN = "Nochmal versuchen",
    PAUSED = "Pause", LANDED = "Du bist gelandet", GO_ON = "Klick, um weiterzuspielen",
    CONNECTING = "Verbinde mit der App ...", STARTING = "Startet ...", SAVED = "Stand gesichert.", LOADED = "Stand geladen.",
    KEYBOARD = "Das Spiel hat deine Tastatur. Esc gibt sie zurück.", CLICK = "Klick ins Bild, um zu spielen.",
    PRESS = "Drück eine Taste ...",
    EMPTY = "Noch keine Spiele", EMPTY_MORE = "Lege Dateien mit %s in deinen Ordner.",
    OWN = "Deine eigenen Spiele", OWN_MORE = "Wähle ihren Ordner in der App auf deinem PC.", NOT_FOUND = "Nichts gefunden.",
    HELP = "/pocket öffnet und schließt das Fenster. /pocket reset setzt es zurück in die Mitte. Mit einer Konsole zeigt es deren Spiele: %s.",
    B5 = "Hoch", B6 = "Runter", B7 = "Links", B8 = "Rechts",
    no_app = "Die App antwortet nicht. Starte " .. ns.NAME .. " auf deinem PC und lass die Ecke oben links im Spiel frei.",
    slow = "Die App braucht zu lange. Bitte versuch es nochmal.", damaged = "Das kam beschädigt an. Bitte versuch es nochmal.",
    crashed = "Das Spiel ist abgestürzt. Wähle es in der Liste neu aus.", no_emulator = "Die App ist unvollständig. Bitte installiere sie neu.",
    no_game = "Diese Datei ist beschädigt oder kein Spiel für diese Konsole.", unreadable = "Die App findet diese Datei nicht oder kann sie nicht lesen.",
    encrypted = "Diese Kopie ist verschlüsselt und läuft nicht. Kopiere deine Karte neu mit einem Programm, das sie entschlüsselt.",
    no_place_to_save = "Die App kann ihren Ordner für Spielstände nicht anlegen.", disk = "Das Speichern hat nicht geklappt. Ist die Festplatte voll?",
    no_state = "Für dieses Spiel gibt es noch keinen gesicherten Stand.", other_version = "Dieser Stand ist von einer anderen Version des Emulators.",
    nothing_runs = "Es läuft kein Spiel.",
}
ns.L = setmetatable(GetLocale() == "deDE" and DE or {}, { __index = EN })

---Words for a reason from the app or from GnomeLink
function ns.Reason(reason)
    return ns.L[reason] or ns.L.crashed
end

---A text on the device. Our font only knows Latin letters, for others the game has its own.
---@return table text With `Say(text)`: shows it as it is, without links or colors
function ns.Text(parent, size, head)
    local text = parent:CreateFontString(nil, "OVERLAY")
    local file = ns.ART .. (head and "Head.ttf" or "Text.ttf")
    text:SetFont(file, size, "")
    text:SetTextColor(0.09, 0.094, 0.106)
    text.Say = function(self, words)
        words = words or ""
        self:SetFont(words:find("[\198-\225\227-\244]") and STANDARD_TEXT_FONT or file, size, "")
        self:SetText((words:gsub("|", "||")))
    end
    return text
end

function ns.Color()
    return ns.COLORS[ns.db.color] or ns.COLORS[1]
end

-- Which key presses which button: by the number of the button in the emulator, starting with 1. No Z or Y, they swap places on German keyboards.
ns.KEYS = { "K", "J", "BACKSPACE", "ENTER", "W", "S", "A", "D", "L", "I", "Q", "E" }

---The key together with Alt, Ctrl and Shift, written like the game does it
function ns.Chord(key)
    return (IsAltKeyDown() and "ALT-" or "") .. (IsControlKeyDown() and "CTRL-" or "") .. (IsShiftKeyDown() and "SHIFT-" or "") .. key
end

-- Flight Mode and the pause after landing are off until the player wants them.
function ns.Settings()
    GnomepocketDB = GnomepocketDB or {}
    local db = GnomepocketDB
    db.link = db.link or {}
    db.keys = db.keys or {}
    for i, key in ipairs(ns.KEYS) do
        db.keys[i] = db.keys[i] or key
    end
    db.color = db.color or 1
    db.size = db.size or 2
    db.console = ns.Console(db.console) and db.console or "ds" -- the device that comes without a game
    return db
end
