-- probe_thumbs.luau — mosaïque live + comptes + test minimize/stale.
sys.call("thumbnails.live", "all")

sys.watch("thumbnails", function(t)
    local list = t.list or {}
    local pic, stale = 0, 0
    for _, s in ipairs(list) do
        if type(s.picture) == "string" and #s.picture > 0 then pic = pic + 1 end
        if s.stale == true then stale = stale + 1 end
    end
    fact.n_shots = #list
    fact.n_pic = pic
    fact.n_stale = stale
    fact.cap = (t.capturing == true)
end)

-- Test minimize → stale, piloté par emits (after/every ne tirent pas en --no-hud) :
--   pleamar --say probe_thumbs "emit min_test"  → minimise la 1re fenêtre (stale attendu)
--   pleamar --say probe_thumbs "emit restore_test" → la restaure
local first_id = nil
sys.watch("window", function(w)
    local list = w.list or {}
    if list[1] then first_id = tonumber(list[1].id) end
end)
on("min_test", function()
    if first_id then pcall(sys.call, "window.minimize", first_id) end
end)
on("restore_test", function()
    if first_id then pcall(sys.call, "window.restore", first_id) end
end)
