-- Logique du socle : aucun plugin, mod, titre, chemin ou contenu privé n'est journalisé.

-- Color Engine : pont via le service `files` natif de pleamar (pas d'io sandboxé).
-- Le binaire islansia-cava écrit, dans le dossier files de la scène
-- (`$XDG_DATA_HOME/pleamar/island/state/colors.json`), toutes les ~100 ms :
--   top_left, top_right, bot_left, bot_right : hex OKLCH (gardefou luminance 0.08)
--   bands : [e0..e15] énergies 0..100 (max glissant + headroom 20%)
--   band_colors : [hex0..hex15] couleurs OKLCH par bande (une par TipSpectrum bar)
--
-- Les couleurs hex (4 zones + 16 bandes) sont passées directement au .plm via
-- `let` + `rgb(fact_R, fact_G, fact_B)` — le .plm les binde sur le glow de la
-- bulle et sur le color: de chaque barre TipSpectrum.
local COLOR_FILE = "state/colors.json"

local function hex_to_rgb(hex)
    if not hex or #hex ~= 7 then return 0, 0, 0 end
    local r = (tonumber(hex:sub(2, 3), 16) or 0) / 255
    local g = (tonumber(hex:sub(4, 5), 16) or 0) / 255
    local b = (tonumber(hex:sub(6, 7), 16) or 0) / 255
    return r, g, b
end

local function hex_to_energy(hex)
    if not hex or #hex ~= 7 then return 0 end
    local r = tonumber(hex:sub(2, 3), 16) or 0
    local g = tonumber(hex:sub(4, 5), 16) or 0
    local b = tonumber(hex:sub(6, 7), 16) or 0
    return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255 * 100
end

-- Lissage de l'énergie moyenne (moyenne mobile exponentielle).
-- POURQUOI : `color_avg` pilote des OPACITÉS (fond overlay, pastilles, glow).
-- Le fichier CAVA est réécrit ~10 fois par seconde ; écrire la valeur crue
-- faisait changer la couleur du fond d'un instant à l'autre, et donc d'un mode
-- à l'autre. Attaque rapide, relâche lente : la musique reste réactive sans
-- scintillement. Le lissage vit ici, pas dans la scène.
local avg_smooth = 0
local function smooth_avg(raw)
    local k = raw > avg_smooth and 0.35 or 0.12
    avg_smooth = avg_smooth + (raw - avg_smooth) * k
    if avg_smooth < 0.01 then avg_smooth = 0 end
    return avg_smooth
end

-- Applique les couleurs du JSON vers les facts de la scène.
--   - color_*_R/G/B → composantes RGB des 4 zones, pour `rgb()` dans le .plm
--   - color_avg → énergie moyenne LISSÉE (pastilles index, glow)
--   - band_*_R/G/B → composantes RGB de chaque bande TipSpectrum
--   - band_* → scalaire 0..100 (longueur et intensité du fondu des barres)
local function apply_colors(data)
    if type(data) ~= "table" then return end

    local function set_zone_rgb(prefix, hex)
        local r, g, b = hex_to_rgb(hex or "#000000")
        fact[prefix .. "_R"] = r
        fact[prefix .. "_G"] = g
        fact[prefix .. "_B"] = b
    end
    set_zone_rgb("color_hl", data.top_left)
    set_zone_rgb("color_hr", data.top_right)
    set_zone_rgb("color_bl", data.bot_left)
    set_zone_rgb("color_br", data.bot_right)

    local tl = data.top_left
    local tr = data.top_right
    local bl = data.bot_left
    local br = data.bot_right
    if tl and tr and bl and br then
        local raw = (hex_to_energy(tl) + hex_to_energy(tr) + hex_to_energy(bl) + hex_to_energy(br)) / 4
        fact.color_avg = smooth_avg(raw)
    end

    local bands = data.bands
    local band_colors = data.band_colors
    if type(bands) == "table" then
        for i = 0, 15 do
            local e = bands[i + 1]
            if type(e) == "number" then
                fact["band_" .. i] = e
            end
        end
    end
    if type(band_colors) == "table" then
        for i = 0, 15 do
            local hex = band_colors[i + 1]
            if type(hex) == "string" and #hex == 7 then
                local r, g, b = hex_to_rgb(hex)
                fact["band_" .. i .. "_R"] = r
                fact["band_" .. i .. "_G"] = g
                fact["band_" .. i .. "_B"] = b
            end
        end
    end
end

-- Watcher natif : notifié à chaque changement du fichier (mtime, 4×/s).
local color_watch_started = false
local function start_color_watch()
    if color_watch_started then return end
    color_watch_started = true
    local ok = sys.watch("files:" .. COLOR_FILE, function(_text)
        local data = sys.ask("files.read", COLOR_FILE, "json")
        if type(data) == "table" then
            apply_colors(data)
        end
    end)
    if not ok then
        log("island: pont couleur inactif (service files indisponible)")
    end
end

-- Cycle des modes via molette.
on("mode_step", function(delta)
    fact.mode = (fact.mode + delta) % 4
    if fact.mode < 0 then fact.mode = 3 end
end)

-- Le morceau change : on signale seulement qu'une piste est arrivée (jamais
-- le titre ni l'artiste — règle de confidentialité §20.1).
on("fact:media.length", function(len)
    if len > 0 then
        log("island media: piste chargée")
    end
end)

-- Signal de banc (scripts/session_jetable.sh, contrôle A1f) : il attend la ligne
-- « island expanded: true » dans le journal. C'est un état, jamais un titre.
on("fact:expanded", function(v)
    log("island expanded:", v)
end)

-- ============================================================
-- DIAPORAMA DU TITRE — boucle à SENS UNIQUE, sortie à DROITE, réentrée à GAUCHE
-- ============================================================
-- Le titre glisse de GAUCHE à DROITE à vitesse constante. Entièrement sorti par
-- la droite, il réapparaît par la gauche. Une seule phase, aucun retour :
-- l'ancien moteur montait à 60 px/s puis redescendait à 80 px/s
-- (SCROLL_SPEED / RETURN_SPEED), et figeait sa durée au premier tick tout en
-- recalculant l'amplitude à chaque tick — d'où la vitesse qui changeait « de
-- l'arrière vers le devant ».
--
-- Ce que le Luau écrit : `fact.title_phase`, une FRACTION 0..1 du trajet.
--   0 = titre entièrement à gauche de la fenêtre ; 1 = entièrement à droite.
-- La conversion en pixels est faite DANS LA SCÈNE (title_span, title_shift),
-- qui seule connaît screen.width, la fenêtre et la largeur mesurée du texte.
-- Le Luau ne manipule donc qu'un ratio : les unités restent dans le .plm.
--
-- Le rythme se mesure avec `os.clock()` (exposé par le sandbox Luau 0.4.31 :
-- `luau · os.clock: function`) et NON avec un pas fixe : le timer `every(16,…)`
-- ne tire pas exactement toutes les 16 ms (mesuré 12,1 à 18,2 ms), donc un pas
-- codé en dur faisait dériver la vitesse.
local SCROLL_PX_PER_S = 90       -- vitesse constante du titre, en px/s

local scroll_timer = nil         -- id du timer every() actif, nil si arrêté
local phase = 0                  -- fraction 0..1 du trajet
local last_clock = nil           -- os.clock() du tick précédent
local advance_scroll             -- déclarée ici, assignée plus bas (pas de hoisting)

-- Arrête la boucle. En `motion.reduced`, le repos est le CENTRE (phase 0.5) :
-- le titre reste lisible et immobile, avec un fondu de chaque côté.
local function stop_title_scroll()
    if scroll_timer then
        cancel(scroll_timer)
        scroll_timer = nil
    end
    last_clock = nil
    if fact["motion.reduced"] == 1 then
        phase = 0.5
    end
    fact.title_phase = phase
end

-- Avance d'un tick. Vitesse constante en px/s : le pas de phase vaut
-- `px/s * dt / span`, avec `span` (le trajet complet) fourni par la scène.
-- Une largeur mesurée qui arrive APRÈS le départ ne change donc plus la vitesse.
advance_scroll = function()
    local reduced = fact["motion.reduced"] == 1
    local title_w = fact.title_w_px or 0
    local win_w = fact.title_clip_px or 0
    local span = fact.title_span_px or 0

    if reduced or title_w <= win_w or span <= 1 then
        stop_title_scroll()
        return
    end

    local now = os.clock()
    local dt = last_clock and (now - last_clock) or 0
    last_clock = now
    -- Un tick après un gel du thread ne doit pas faire sauter le titre.
    if dt > 0.1 then dt = 0.1 end

    phase = phase + (SCROLL_PX_PER_S * dt) / span
    if phase >= 1 then
        phase = phase - math.floor(phase)   -- bouclage : sortie à droite, retour à gauche
    end
    fact.title_phase = phase
end

-- Démarre la boucle si le titre déborde et si le mouvement est autorisé.
-- Ce poll ne fait que DÉMARRER : une boucle déjà active n'est jamais recréée,
-- sinon la phase repartirait de zéro plusieurs fois par seconde.
local function start_title_scroll_if_needed()
    if fact["motion.reduced"] == 1 then
        stop_title_scroll()
        return
    end
    local title_w = fact.title_w_px or 0
    local win_w = fact.title_clip_px or 0
    local span = fact.title_span_px or 0
    if title_w <= win_w or span <= 1 then
        stop_title_scroll()      -- titre court : immobile et centré
        return
    end
    if scroll_timer then
        return
    end
    last_clock = os.clock()
    scroll_timer = every(16, advance_scroll)
end

-- Filet de sécurité : la mesure du texte arrive une trame après un changement
-- de morceau, et `title_span_px` après la largeur mesurée.
after(500, function()
    every(500, start_title_scroll_if_needed)
end)

-- Nouvelle piste : la phase repart de 0, le titre rentre par la gauche.
local function restart_title()
    stop_title_scroll()
    phase = 0
    fact.title_phase = 0
    after(200, start_title_scroll_if_needed)
end

on("fact:media.title", restart_title)

-- Mouvement réduit : on fige au centre ; retour à la normale : on repart.
on("fact:motion.reduced", function(val)
    if val == 1 then
        stop_title_scroll()
    else
        phase = 0
        fact.title_phase = 0
        after(200, start_title_scroll_if_needed)
    end
end)

-- Changement de taille : la fenêtre et le trajet changent, on repart proprement.
local function resize_title()
    stop_title_scroll()
    after(300, start_title_scroll_if_needed)
end
on("fact:panel_w_pct", resize_title)
on("fact:panel_h_px", resize_title)

-- ============================================================
-- PROGRESSION DU MORCEAU — avance même sans signal du lecteur
-- ============================================================
-- Constat mesuré (pleamar 0.4.31, src/platform/mpris.rs:186,198-230) :
-- `media.position` (MPRIS `Position`) n'est relu que sur un signal
-- (PropertiesChanged / Seeked / changement de nom de bus). Relevé toutes les
-- 2 s : la valeur est restée à 281 pendant 6 s alors que `playerctl position`
-- passait de 284 à 288, puis elle a sauté. La barre n'avançait donc que si le
-- lecteur parlait — typiquement quand son onglet était ouvert et visible.
--
-- Solution : ancrer la dernière position connue sur l'horloge locale et
-- extrapoler. `media_progress` (0..1) est publié 4 fois par seconde sans
-- dépendre du lecteur. Toute position reçue réaligne l'ancre (recalage
-- périodique du service, seek manuel, changement de piste).
local anchor_pos = 0
local anchor_time = nil          -- os.clock() de l'ancrage
local anchor_len = 0
local anchor_playing = false
local anchor_rate = 1

local function clamp01(v)
    if v ~= v then return 0 end   -- NaN
    if v < 0 then return 0 end
    if v > 1 then return 1 end
    return v
end

local function reanchor(pos)
    if type(pos) == "number" then anchor_pos = pos end
    anchor_time = os.clock()
end

on("fact:media.position", function(pos)
    -- Toute valeur reçue est une vérité ponctuelle (position réelle ou seek) :
    -- on la prend telle quelle et on repart de maintenant.
    reanchor(pos)
end)

on("fact:media.length", function(len)
    anchor_len = (type(len) == "number") and len or 0
    reanchor(fact["media.position"] or 0)
    fact.media_progress = 0
end)

on("fact:media.playing", function(playing)
    reanchor(fact["media.position"] or anchor_pos)
    anchor_playing = playing == true
end)

on("fact:media.rate", function(r)
    if type(r) == "number" and r > 0 then anchor_rate = r end
    reanchor(fact["media.position"] or anchor_pos)
end)

-- Tick de 250 ms : extrapole la position et publie la fraction 0..1.
every(250, function()
    if anchor_time == nil then
        anchor_len = fact["media.length"] or 0
        anchor_playing = fact["media.playing"] == true
        reanchor(fact["media.position"] or 0)
        return
    end
    if anchor_len <= 0 then
        fact.media_progress = 0
        return
    end
    local pos = anchor_pos
    if anchor_playing then
        pos = anchor_pos + (os.clock() - anchor_time) * anchor_rate
        if pos > anchor_len then pos = anchor_len end
    end
    fact.media_progress = clamp01(pos / anchor_len)
end)

start_color_watch()

on("safe_mode", function()
    stop_title_scroll()
    fact.expanded = false
    fact.settings_open = false
    fact.mode = 0
end)
