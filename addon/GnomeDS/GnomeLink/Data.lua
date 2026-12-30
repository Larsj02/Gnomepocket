-- Questions to the program and its answers. An answer is a font: the width of each letter is one byte, see reply.rs
-- The game reads a font name only once per start, so every look needs a new name.
local _, ns = ...
local Link = ns.GnomeLink.Link

local NATIVE = "Fonts\\ARIALN.TTF"
local VERSION = 1
local LINKS, HEADS = 1023, 6 -- names per file, files for the first part of an answer
local HEADER = 13 -- bytes before the content: length, checksum, version, kind, session, number, turn, part, parts
local MOST_BYTES = 5600
local PER_FRAME = 500 -- letters measured per frame
local FONT_TIMEOUT = 5
local MOST_PAGES = 255

local PROGRESS, DONE, FAILED = 0, 1, 2 -- kinds of answers

local NO_APP = 10 -- seconds without a sign of the program
local SLOW = 150 -- seconds without news after the program has received the question
local UNSEEN = { 0.15, 0.25, 0.35, 0.35, 0.5, 0.8 } -- seconds between looks until the program has received the question
local SEEN = { 0.3, 0.5, 0.8, 1, 1.5, 2 } -- and after that; every look costs a font name

local function Count(saved, key, most)
    saved[key] = (tonumber(saved[key]) or 0) % most + 1
    return saved[key]
end

-- --------------------------------------------------------- Read a font

local function Letter(i)
    local c = 0xE000 + i
    return string.char(0xE0 + math.floor(c / 4096), 0x80 + math.floor(c / 64) % 64, 0x80 + c % 64)
end

local function Width(text, i)
    text:SetText(Letter(i) .. "T") -- the last letter does not count completely, hence the T
    return text:GetStringWidth()
end

-- Starts to read a font. `wanted` looks at the header, `done` gets the bytes, or nothing if the font is old or damaged.
local function OpenFont(link, n, wanted, done)
    if not link.text then
        link.text = link.frame:CreateFontString(nil, "ARTWORK")
        link.text:SetPoint("TOPLEFT")
        link.text:SetWordWrap(false)
        link.text:SetAlpha(0)
    end
    link.text:SetFont(NATIVE, 12, "")
    link.font = { file = ("%sd%04d.ttf"):format(link.folder, n), start = link.clock, need = HEADER, wanted = wanted, done = done }
end

local function CloseFont(link, bytes)
    local font = link.font
    link.font = nil
    link.text:SetFont(NATIVE, 12, "")
    link.text:SetText("")
    if font then
        font.done(bytes)
    end
end

-- Reads on, a few hundred letters per frame.
local function ReadFont(link)
    local font, text = link.font, link.text
    if not font.low then
        -- The game loads a font only when a text uses it, so measure in every frame.
        local called, ok = pcall(text.SetFont, text, font.file, 64, "")
        local low, high = Width(text, 0), Width(text, 1)
        if called and ok then
            if high - low < 100 then
                return CloseFont(link)
            end
            font.low, font.high = low, high
        elseif link.clock - font.start > FONT_TIMEOUT then
            CloseFont(link)
        end
        return
    end
    for _ = 1, PER_FRAME do
        local n = #font + 1
        if n > font.need then
            break
        end
        font[n] = math.floor((Width(text, n + 1) - font.low) / (font.high - font.low) * 255 + 0.5)
        if n == HEADER then
            font.need = 4 + font[1] * 256 + font[2]
            if font[5] ~= VERSION or font.need > MOST_BYTES or font.need < HEADER or not font.wanted(font) then
                return CloseFont(link)
            end
        end
    end
    if #font < font.need then
        return
    end
    local check = 1
    for i = 5, font.need do
        check = (check * 33 + font[i]) % 65521
    end
    CloseFont(link, check == font[3] * 256 + font[4] and font or nil)
end

local function Content(bytes)
    local out = {}
    for i = HEADER + 1, #bytes, 200 do
        out[#out + 1] = string.char(unpack(bytes, i, math.min(i + 199, #bytes)))
    end
    return table.concat(out)
end

-- ------------------------------------------------- Question and answer

---Ask the program. Questions wait for each other, one is on its way at a time.
---@param name string What it is about
---@param data any Becomes JSON
---@param done fun(data: any, final: boolean) May be called several times, the last time with final = true
---@param fail fun(reason: string)? no_app, slow, damaged, too_large, off, or a reason from the program
function Link:Ask(name, data, done, fail)
    local question = { name = name, data = data, done = done, fail = fail or function() end }
    if not self.shown then
        return question.fail("off")
    end
    self.queue[#self.queue + 1] = question
end

local function Close(link)
    link.question, link.message, link.font = nil, nil, nil
end

local function Fail(link, reason)
    local question = link.question
    Close(link)
    question.fail(reason)
end

function Link:DropQuestions(reason)
    local open = self.queue
    if self.question then
        table.insert(open, 1, self.question)
    end
    self.queue = {}
    Close(self)
    for _, question in ipairs(open) do
        question.fail(reason)
    end
end

local function Later(link, question)
    local waits = question.seen and SEEN or UNSEEN
    question.looks = question.looks + 1
    question.next = link.clock + waits[math.min(question.looks, #waits)]
end

local function Unpack(chunks)
    local ok, raw = pcall(C_EncodingUtil.DecompressString, table.concat(chunks), Enum.CompressionMethod.Zlib)
    if not (ok and raw) then
        return false
    end
    return pcall(C_EncodingUtil.DeserializeJSON, raw)
end

local function Arrived(link, question, kind)
    local ok, data = Unpack(question.chunks)
    question.chunks = {}
    if not ok then
        return Fail(link, "damaged")
    elseif kind == FAILED then
        return Fail(link, tostring(data))
    elseif kind == DONE then
        Close(link)
    else
        Later(link, question)
    end
    question.done(data, kind ~= PROGRESS)
end

-- Reads part 1 until it carries news for our question, then the other parts.
local function Look(link, question)
    local part = #question.chunks + 1
    local n = part == 1 and Count(link.saved, "head", HEADS * LINKS) or (HEADS + part - 2) * LINKS + Count(link.saved, "part", LINKS)
    OpenFont(link, n, function(bytes)
        local mine = bytes[7] * 256 + bytes[8] == link.session and bytes[9] * 256 + bytes[10] == question.message.number
        if part == 1 then
            return mine and bytes[11] ~= question.turn and bytes[12] == 1
        end
        return mine and bytes[11] == question.coming and bytes[12] == part
    end, function(bytes)
        if not bytes then
            question.chunks = {} -- there may be a newer answer by now
            return Later(link, question)
        end
        question.seen, question.looks = link.clock, 0
        link.message = nil -- the program has it
        question.coming = bytes[11]
        question.chunks[part] = Content(bytes)
        if part == bytes[13] then
            question.turn = question.coming
            Arrived(link, question, bytes[6])
        end
    end)
end

local function Start(link)
    local question = table.remove(link.queue, 1)
    if not question then
        return
    end
    link.question = question
    local json = C_EncodingUtil.SerializeJSON({ name = question.name, data = question.data })
    question.message = link:ShowMessage(C_EncodingUtil.CompressString(json, Enum.CompressionMethod.Zlib))
    question.chunks, question.looks = {}, 0
end

-- Called in every frame
function Link:Pump()
    if self.font then
        return ReadFont(self)
    end
    local question = self.question
    if not question then
        return Start(self)
    end
    local message = question.message
    if (message.pages or 1) > MOST_PAGES then
        return Fail(self, "too_large")
    elseif self.message and not message.round then
        return -- the program cannot have read all of it yet
    elseif not question.start then
        question.start = self.clock
        return Later(self, question)
    elseif self.clock - (question.seen or question.start) > (question.seen and SLOW or NO_APP) then
        return Fail(self, question.seen and "slow" or "no_app")
    elseif #question.chunks > 0 or self.clock >= question.next then
        Look(self, question)
    end
end
