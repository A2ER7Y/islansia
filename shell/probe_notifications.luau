-- probe_notifications.luau — même bloc que le mode Notifs de l'île (copie fidèle).
local ok_keep = pcall(function() sys.call("notifications.keep", true) end)
local MAXN = 10
local ok_watch, err_watch = pcall(function()
    sys.watch("notifications", function(list)
        local slice = {}
        local n = math.min(#list, MAXN)
        for i = 1, n do
            local it = list[i]
            slice[i] = { id = tonumber(it.id) or 0, app = tostring(it.app), title = tostring(it.title), body = tostring(it.body) }
        end
        model.notifs = slice
        fact.notifs_count = #list
        fact.notifs_more = math.max(#list - MAXN, 0)
    end)
end)
if not ok_watch then
    print("notifications indisponibles (démon déjà en place) : " .. tostring(err_watch))
end
