-- probe_blur.luau — diagnostic capture.pixel via facts (le print est invisible dans
-- ce build, constat 12/12). capture_ok : 1 si capture.pixel répond, 0 si erreur.
-- pixel_luma : luma du point (1180,49) ou -1.
local function luma(hex)
    local r = tonumber(string.sub(hex, 2, 3), 16) or 0
    local g = tonumber(string.sub(hex, 4, 5), 16) or 0
    local b = tonumber(string.sub(hex, 6, 7), 16) or 0
    return 0.299 * r + 0.587 * g + 0.114 * b
end

fact.capture_ok = -1
fact.pixel_luma = -1
local ok, hex = pcall(function() return sys.ask("capture.pixel", 1180, 49) end)
fact.capture_ok = ok and 1 or 0
if ok and type(hex) == "string" then
    fact.pixel_luma = luma(hex)
end

local function scan(y)
    local vals = {}
    for x = 1180, 1380, 10 do
        local h = sys.ask("capture.pixel", x, y)
        vals[#vals + 1] = luma(h)
    end
    local mean, var = 0, 0
    for _, v in ipairs(vals) do mean = mean + v end
    mean = mean / #vals
    for _, v in ipairs(vals) do var = var + (v - mean) * (v - mean) end
    return mean, math.sqrt(var / #vals)
end

local ok2, err2 = pcall(function()
    local mi, si = scan(49)
    fact.mean_ile = mi
    fact.std_ile = si
    local mh, sh = scan(200)
    fact.mean_hors = mh
    fact.std_hors = sh
end)
fact.scan_ok = ok2 and 1 or 0
