-- Panneau notifications — lot 1 (tranche Vitreus), mécanisme clip/mix.
-- Banc (scripts/test_panel_notifs.sh). Aucun contenu privé au journal
-- (§20.1 r.8) : on logge l'événement, jamais la chaîne.
--
-- Motifs repris de l'île réelle (shell/island.luau:798-820) :
--   sys.watch("notifications") = le hub des commandes (dismiss/clear) ne
--   tourne que si la logique écoute le service ; slot LISTENER unique.
--   sys.call protégé par pcall (hygiène passe 29).

local function safe_call(...)
    local ok, err = pcall(sys.call, ...)
    if not ok then
        log("panel-notifs: appel service refusé (détail hors journal)")
    end
    return ok
end

local notif_rows = {}
local notif_watch_ok = sys.watch("notifications", function(list)
    notif_rows = (type(list) == "table") and list or {}
    model.notes = notif_rows
    fact.notif_count = #notif_rows
end)
fact.notif_watch_ok = notif_watch_ok and 1 or 0
if not notif_watch_ok then
    log("panel-notifs: service notifications indisponible")
end

-- Dismiss par ligne : la ligne k affichée = index global notif_off + k.
on("dismiss_row", function(i)
    local k = (type(i) == "number") and math.floor(i) or 0
    if k < 0 then k = 0 end
    local idx = (fact.notif_off or 0) + k
    local n = notif_rows[idx + 1]
    if type(n) == "table" and n.id ~= nil then
        safe_call("notifications.dismiss", n.id)
    end
end)

on("clear_notes", function()
    safe_call("notifications.clear")
end)

-- Molette : pagination bornée (0 .. count-5), jamais négative.
on("panel_page", function(delta)
    local d = (type(delta) == "number") and delta or 0
    local maxoff = #notif_rows - 5
    if maxoff < 0 then maxoff = 0 end
    local off = (fact.notif_off or 0) + d
    if off < 0 then off = 0 end
    if off > maxoff then off = maxoff end
    fact.notif_off = off
end)
