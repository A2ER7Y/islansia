-- probe_wallpaper.luau — pose le wallpaper test 1 s après le départ (after fonctionne
-- en mode interactif ; en headless --no-hud il ne tire pas, constat 12/12).
local W = "/home/a2er7y/.cache/skwd-wall-v2/last-wallpaper.json"
local function apply_wp()
    local ok, w = pcall(sys.ask, "files.read", W, "json")
    if not ok or type(w) ~= "table" then return end
    if tostring(w.type) == "static" and tostring(w.path) ~= "" then
        local ok_set = pcall(function() model.wp = { { shot = tostring(w.path) } } end)
        if ok_set then fact.wp_kind = "statique" end
    end
end
apply_wp()
pcall(function() sys.watch("files:" .. W, apply_wp) end)
