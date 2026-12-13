-- probe_windows.luau — preuve du champ uuid dans les records services.window (KDE).
local written = false
sys.watch("window", function(w)
    local list = w.list or {}
    fact.win_n = #list
    local first = list[1]
    if first and type(first.uuid) == "string" then
        fact.uuid_len = #first.uuid
        if not written then
            written = true
            pcall(sys.call, "files.write", "probe-first-uuid.txt", first.uuid)
        end
    else
        fact.uuid_len = -1
    end
end)
