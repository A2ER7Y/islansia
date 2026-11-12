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

-- Pochette : media.art est un TEXTE et la scène ne compare pas les textes.
-- On publie un booléen, vrai seulement pour un chemin local (« /… ») : les
-- lecteurs qui donnent une URL ou du base64 ne dessineront rien de faux.
on("fact:media.art", function(a)
    fact.has_art = (type(a) == "string" and a:sub(1, 1) == "/") or false
end)

-- Signal de banc (scripts/session_jetable.sh, contrôle A1f) : il attend la ligne
-- « island expanded: true » dans le journal. C'est un état, jamais un titre.
on("fact:expanded", function(v)
    log("island expanded:", v)
end)

-- ============================================================
-- DÉFILEMENT DU TITRE — boucle INFINIE à sens unique (passe 14)
-- ============================================================
-- Le titre long glisse de gauche à droite à vitesse CONSTANTE, sort
-- entièrement par la droite, réapparaît par la gauche, et recommence sans
-- fin : la phase repart par MODULO (% 1), jamais par rebond. (L'aller-retour
-- des passes 12-13 — repos de 1,5 s à chaque bord — faisait « un passage,
-- puis une pause » ; l'ordre utilisateur du 2026-11-11 rétablit le convoyeur
-- sans fin, avec des extrêmes éteints par le fondu par lettre.)
--
-- Le défilement NE DÉPEND PAS de l'état de lecture : la phase est une
-- fonction PURE du temps écoulé, ((t·vitesse)/span) % 1 mesuré par
-- os.clock(). Aucune lecture de media.playing, media.position ou
-- media_progress : seule la barre de progression se fige en pause (§ plus bas).
--
-- Le rythme se mesure avec os.clock() (exposé par le sandbox Luau 0.4.31)
-- et NON avec un pas fixe : le timer `every(16,…)` ne tire pas exactement
-- toutes les 16 ms (mesuré 12,1 à 18,2 ms). La formule absolue rend en
-- outre la vitesse exacte après un gel du thread : aucun pas n'y cumule.
--
-- Ce que le Luau écrit : `fact.title_phase`, une FRACTION [0,1[ du cycle.
--   0 = texte entièrement à gauche (hors champ, éteint) ; 0.5 = centré ;
--   1⁻ = entièrement à droite (hors champ, éteint). Le wrap 1→0 est
--   invisible : la scène dimensionne le cycle (title_span = texte + fenêtre
--   + 4×fondu) pour que le texte soit entièrement éteint aux deux extrêmes.
-- La conversion en pixels est faite DANS LA SCÈNE (title_span, title_shift),
-- qui seule connaît screen.width, la fenêtre et la largeur mesurée du texte.
-- Le Luau ne manipule donc qu'un ratio : les unités restent dans le .plm.
local SCROLL_PX_PER_S = 90       -- vitesse constante du titre, en px/s

local scroll_timer = nil         -- id du timer every() actif, nil si arrêté
local scroll_t0 = nil            -- os.clock() du « zéro » du cycle en cours
local span_locked = nil          -- span utilisé par le cycle en cours
local advance_scroll             -- déclarée ici, assignée plus bas (pas de hoisting)

-- Le cycle complet, recalculé à partir des trois largeurs pontées par la
-- scène (texte mesuré + fenêtre + 4×fondu) — identique au `title_span` du
-- .plm. Voir le pont dans island.plm : chaque règle n'y publie que sa propre
-- valeur de déclencheur, l'addition se fait ici.
local function current_span()
    return (fact.title_w_px or 0) + (fact.title_clip_px or 0) + 4 * (fact.title_fade_px or 0)
end

-- Arrête la boucle. Tout arrêt (titre court, motion.reduced, redimensionnement)
-- repose le titre au CENTRE (phase 0.5) : lisible, immobile, fondu de chaque
-- côté — et un état propre identique pour la reprise suivante.
local function stop_title_scroll()
    if scroll_timer then
        cancel(scroll_timer)
        scroll_timer = nil
    end
    scroll_t0 = nil
    span_locked = nil
    fact.title_phase = 0.5
end

-- Avance d'un tick. La phase est recalculée de zéro à chaque tick depuis
-- l'instant de départ : (temps écoulé · vitesse / span) % 1. La position en
-- PIXELS du texte vaut `(temps·vitesse) − span/2` : elle ne dépend PAS du
-- span, donc la vitesse est exacte même quand la mesure du texte est
-- périmée. Si le span change en cours de cycle (latence de mesure documentée
-- passes 12-13 : 1,5 à ~11 s sous injection, < 1,5 s en MPRIS réel), on
-- ré-ancre l'instant de départ en CONSERVANT la phase rendue — le décalage à
-- l'écran ne saute pas d'un pixel et la vitesse redevient exacte aussitôt.
advance_scroll = function()
    if fact["motion.reduced"] == 1 then
        stop_title_scroll()
        return
    end
    local title_w = fact.title_w_px or 0
    local win_w = fact.title_clip_px or 0
    local span = current_span()
    if title_w <= win_w or span <= 1 then
        stop_title_scroll()
        return
    end

    local now = os.clock()
    if span_locked ~= nil and span ~= span_locked then
        scroll_t0 = now - (fact.title_phase or 0.5) * span / SCROLL_PX_PER_S
    elseif scroll_t0 == nil then
        scroll_t0 = now - 0.5 * span / SCROLL_PX_PER_S
    end
    span_locked = span
    fact.title_phase = ((now - scroll_t0) * SCROLL_PX_PER_S / span) % 1
end

-- Démarre la boucle si le titre déborde et si le mouvement est autorisé.
-- Ce poll ne fait que DÉMARRER : une boucle déjà active n'est jamais recréée
-- ni ré-ancrée, sinon la phase repartirait deux fois par seconde.
local function start_title_scroll_if_needed()
    if fact["motion.reduced"] == 1 then
        stop_title_scroll()
        return
    end
    local title_w = fact.title_w_px or 0
    local win_w = fact.title_clip_px or 0
    if title_w <= win_w then
        stop_title_scroll()      -- titre court : immobile et centré
        return
    end
    if scroll_timer then
        return
    end
    -- La boucle démarre au CENTRE (phase 0.5) : un nouveau titre apparaît
    -- lisible immédiatement (comme un titre court), puis le modulo enchaîne
    -- les cycles sans fin. Le « zéro » du cycle est posé un demi-cycle dans
    -- le passé pour que la formule donne exactement 0.5 ici.
    scroll_t0 = os.clock() - 0.5 * current_span() / SCROLL_PX_PER_S
    span_locked = nil
    fact.title_phase = 0.5
    scroll_timer = every(16, advance_scroll)
end

-- Filet de sécurité : la mesure du texte arrive une trame après un changement
-- de morceau, et `title_span_px` après la largeur mesurée.
after(500, function()
    every(500, start_title_scroll_if_needed)
end)

-- Nouvelle piste : la phase repart du CENTRE — début d'un nouveau cycle.
-- PASSE 13 — DÉDUPLICATION : chaque événement `fact:media.title` ré-armait le
-- départ ; un lecteur qui renvoie ses métadonnées (comportement documenté de
-- Firefox) pouvait donc recentrer le titre en continu. On ne redémarre que
-- sur une valeur réellement différente.
local function restart_title()
    stop_title_scroll()
    fact.title_phase = 0.5      -- centré pendant la latence de mesure
    after(200, start_title_scroll_if_needed)
end

local last_title = nil
on("fact:media.title", function(v)
    if v == last_title then return end
    last_title = v
    restart_title()
end)

-- Mouvement réduit : on fige au centre ; retour à la normale : on repart.
on("fact:motion.reduced", function(val)
    if val == 1 then
        stop_title_scroll()
    else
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
-- PASSE 15 : publie aussi la durée formatée (« 1:23 / 4:05 ») — la scène
-- n'a pas de format « time » dans ses slots, et seule l'horloge du Luau
-- avance vraiment (media.position figé entre signaux MPRIS).
local function fmt_time(s)
    if type(s) ~= "number" or s ~= s or s < 0 then return "--:--" end
    s = math.floor(s + 0.5)
    return string.format("%d:%02d", math.floor(s / 60), s % 60)
end

every(250, function()
    if anchor_time == nil then
        anchor_len = fact["media.length"] or 0
        anchor_playing = fact["media.playing"] == true
        reanchor(fact["media.position"] or 0)
        return
    end
    if anchor_len <= 0 then
        fact.media_progress = 0
        text.media_time = ""
        return
    end
    local pos = anchor_pos
    if anchor_playing then
        pos = anchor_pos + (os.clock() - anchor_time) * anchor_rate
        if pos > anchor_len then pos = anchor_len end
    end
    fact.media_progress = clamp01(pos / anchor_len)
    text.media_time = fmt_time(pos) .. " / " .. fmt_time(anchor_len)
end)

start_color_watch()

-- ============================================================
-- TRANSPORT ET PARAMÈTRES (passe 15)
-- ============================================================
-- Boutons transport : les commandes MPRIS natives (mpris.rs:241-245 ;
-- permission « media.* » déjà déclarée). Aucun titre ni chemin journalisé.
on("media_cmd", function(cmd)
    if cmd == 0 then
        sys.call("media.previous")
    elseif cmd == 1 then
        sys.call("media.toggle")
    elseif cmd == 2 then
        sys.call("media.next")
    end
end)

-- Seek au clic sur la barre : fraction 0..1 → secondes. On ré-ancre TOUT DE
-- SUITE (la barre ne recule pas en attendant le signal MPRIS) puis on
-- demande le seek ; le nouveau `position` revient en rapport et ré-aligne
-- l'ancre (10-luau-logic.md:197).
on("seek_to", function(f)
    if type(f) ~= "number" then return end
    local len = fact["media.length"] or 0
    if len <= 0 then return end
    local target = clamp01(f) * len
    reanchor(target)
    sys.call("media.seek", target)
end)

-- Notifications : le hub des commandes (dismiss/clear) ne tourne que si la
-- logique WATCH le service (notifications.rs:353 « sys.watch("notifications",
-- …) is missing »), et le slot LISTENER est UNIQUE (notifications.rs:252) :
-- la déclaration de service dans la scène et ce watcher se l'écrasent. On
-- ne déclare donc PAS le service côté scène : le watcher remplit lui-même
-- le modèle (motif documenté 10-luau-logic.md:260) et garde la liste pour
-- le dismiss par ligne.
local notif_rows = {}
local notif_watch_ok = sys.watch("notifications", function(list)
    notif_rows = (type(list) == "table") and list or {}
    model.notes = notif_rows
end)
if not notif_watch_ok then
    log("island: service notifications indisponible")
end

-- Notifications : dismiss par ligne et tout effacer. Aucun contenu journalisé.
on("dismiss_row", function(i)
    local idx = (type(i) == "number") and math.floor(i) or 0
    if idx < 0 then idx = 0 end
    local n = notif_rows[idx + 1]
    if type(n) == "table" and n.id ~= nil then
        sys.call("notifications.dismiss", n.id)
    end
end)

on("clear_notes", function()
    log("island dbg: clear recu")
    local ok, err = pcall(function() return sys.call("notifications.clear") end)
    log("island dbg: clear pcall ok=", ok, "err=", err)
end)

-- Bouton Paramètres : lance l'app iced (fenêtre standard, crash = hors île).
-- Permission `run: "islansia-settings"` déclarée dans island.plm.
on("settings_launch", function()
    spawn("islansia-settings", {}, function() end, function() end)
end)

-- ============================================================
-- MODE APPEL — KDE Connect (passe 15, rapport d'inspection D-Bus)
-- ============================================================
-- kdeconnectd (26.08.1) émet org.kde.kdeconnect.device.telephony
-- .callReceived(s event, s number, s contactName) SEULEMENT pour « ringing »
-- (event = "callReceived") et « missedCall » ; le décroché (« talking ») et
-- la fin d'appel ne laissent AUCUNE trace D-Bus (prouvé par la source du
-- plugin, identique au master). Conséquences :
--   - on écoute gdbus monitor --dest org.kde.kdeconnect SANS object-path
--     (l'option est un exact-match, jamais un subtree — les signaux vivent
--     sous /modules/kdeconnect/devices/<id>/telephony) ;
--   - on ne parse que le 1er argument (event) : le numéro et le nom du
--     contact ne sont jamais lus ni journalisés (§20.1 r.8) ;
--   - fin d'appel sans « missedCall » : minuterie de sécurité (4 min) qui
--     remet l'île au calme — repli honnête face à l'absence de signal.
local call_timer = nil
local call_last_mode = 0

local function call_ended()
    call_timer = nil
    fact.call_active = false
    fact.call_ringing = false
    fact.mode = call_last_mode or 0
end

local function call_ringing()
    if not fact.call_ringing then
        call_last_mode = fact.mode or 0
    end
    fact.call_active = true
    fact.call_ringing = true
    fact.mode = 3
    if call_timer then cancel(call_timer) end
    call_timer = after(240000, call_ended)
end

local function call_missed()
    if call_timer then cancel(call_timer) end
    call_ended()
end

local call_spawn_ok = spawn("gdbus", { "monitor", "--session", "--dest", "org.kde.kdeconnect" }, function(line)
    if not string.find(line, "telephony.callReceived", 1, true) then return end
    if string.find(line, "('callReceived'", 1, true) then
        call_ringing()
    elseif string.find(line, "('missedCall'", 1, true) then
        call_missed()
    end
end, function(_, _code)
    log("island: kdeconnect absent ou arrêté — mode appel hors service")
end)
if not call_spawn_ok then
    log("island: mode appel indisponible (spawn gdbus refusé)")
end

on("safe_mode", function()
    stop_title_scroll()
    fact.expanded = false
    fact.settings_open = false
    fact.mode = 0
    if call_timer then cancel(call_timer) end
    call_timer = nil
    fact.call_active = false
    fact.call_ringing = false
end)
