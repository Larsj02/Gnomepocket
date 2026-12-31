-- The button at the minimap. It can be moved around it, and hidden in the menu.
local _, ns = ...

local Button = {}
ns.MinimapButton = Button

local SIZE, OUTSIDE = 31, 5
local button, picture

local function Place()
    local angle = math.rad(ns.db.angle or 200)
    local radius = Minimap:GetWidth() / 2 + OUTSIDE
    button:ClearAllPoints()
    button:SetPoint("CENTER", Minimap, "CENTER", math.cos(angle) * radius, math.sin(angle) * radius)
end

local function Follow()
    local x, y = GetCursorPosition()
    local scale, middle, height = Minimap:GetEffectiveScale(), Minimap:GetCenter()
    ns.db.angle = math.deg(math.atan2(y / scale - height, x / scale - middle)) % 360
    Place()
end

-- All consoles that the player has games for
local function Choose(owner)
    MenuUtil.CreateContextMenu(owner, function(_, menu)
        menu:CreateTitle(ns.NAME)
        for _, id in ipairs(ns.db.consoles) do
            local console = ns.Console(id)
            if console then
                menu:CreateButton(console.name, function()
                    ns.Choose(console)
                end)
            end
        end
    end)
end

local function Click(owner, which)
    if which == "RightButton" then
        GameTooltip:Hide()
        Choose(owner)
    else
        ns.Toggle()
    end
end

local function Create()
    button = CreateFrame("Button", "GnomepocketMinimapButton", Minimap)
    button:SetSize(SIZE, SIZE)
    button:SetFrameStrata("MEDIUM")
    button:SetFrameLevel(8)
    -- Ground, ring and light are the game's own, the same that other addons have at the minimap.
    local ground = button:CreateTexture(nil, "BACKGROUND")
    ground:SetTexture("Interface\\Minimap\\UI-Minimap-Background")
    ground:SetSize(24, 24)
    ground:SetPoint("CENTER")
    picture = button:CreateTexture(nil, "ARTWORK")
    picture:SetTexture(ns.ART .. "Map", nil, nil, "TRILINEAR")
    picture:SetSize(18, 18)
    picture:SetPoint("CENTER")
    local ring = button:CreateTexture(nil, "OVERLAY")
    ring:SetTexture("Interface\\Minimap\\MiniMap-TrackingBorder")
    ring:SetSize(50, 50)
    ring:SetPoint("TOPLEFT")
    button:SetHighlightTexture("Interface\\Minimap\\UI-Minimap-ZoomButton-Highlight")
    button:RegisterForDrag("LeftButton")
    button:SetScript("OnDragStart", function()
        GameTooltip:Hide()
        button:SetScript("OnUpdate", Follow)
    end)
    button:SetScript("OnDragStop", function()
        button:SetScript("OnUpdate", nil)
    end)
    button:RegisterForClicks("LeftButtonUp", "RightButtonUp")
    button:SetScript("OnClick", function(_, which)
        Click(button, which)
    end)
    button:SetScript("OnEnter", function()
        GameTooltip:SetOwner(button, "ANCHOR_LEFT")
        GameTooltip:SetText(ns.NAME .. (ns.db.toggle and " (" .. GetBindingText(ns.db.toggle) .. ")" or ""), 1, 1, 1)
        GameTooltip:AddLine(ns.L.OTHER)
        GameTooltip:Show()
    end)
    button:SetScript("OnLeave", function()
        GameTooltip:Hide()
    end)
    Place()
end

function Button.Update()
    if not ns.db.no_button and not button then
        Create()
    end
    if button then
        button:SetShown(not ns.db.no_button)
        local color = ns.Color()
        picture:SetVertexColor(color[1], color[2], color[3])
    end
end

---@return number? x, number? y Its middle in units of the whole screen, nil if it can't be seen
function Button.Center()
    if button and button:IsVisible() then
        local x, y = button:GetCenter()
        return x * button:GetEffectiveScale(), y * button:GetEffectiveScale()
    end
end

---For the addon menu at the minimap, see the TOC file
function _G.Gnomepocket_Toggle(_, which)
    Click(UIParent, which)
end
