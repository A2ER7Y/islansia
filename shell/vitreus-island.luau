-- Logique de l'île Vitreus (refonte UI) — backend Islansia RÉEL, aucun mock.
-- Mécanismes = copies éprouvées de shell/island.luau, adaptées au contrat §4
-- de MATRICE-UI-BACKEND.md (noms exacts). Journal discret : aucun plugin,
-- titre, artiste, numéro, chemin ou contenu privé (§20.1 r.8) — un échec
-- journalise le NOM seul.
--
-- Adaptations documentées par rapport à island.luau :
--   - facts d'appel NUMÉRIQUES 0/1 (contrat) ; aucun fait `mode` (l'île
--     Vitreus n'a pas de cycle de modes : pilule d'appel seule) ;
--   - fact.has_art publié par le TICK (les champs du service media n'émettent
--     aucun événement — passe 38) ;
--   - fact.cava_alive depuis le champ `cava_alive` du pont (toujours présent :
--     vrai sur payload vivant, false sur payload silence — passe 22) ;
--   - battery.percent est déjà 0..100 (capacity noyau, system.rs:216-222) :
--     aucun ×100 ;
--   - config : champs top-level `panel_variant`/`panel_lens_path` (projection
--     M15/M17) ; motion.reduced JAMAIS écrit (piège portail passe 50 — le
--     fait natif d'apparence écrase toute écriture ~100 ms après le boot) ;
--   - contrôles : `audio.volume`/`brightness.level` prennent 0..1
--     (pulse.rs:388, system.rs:345) — conversion % → fraction dans le handler.

-- ============================================================
-- 1. HELPERS (déclarés AVANT tout handler — pas de hoisting Luau)
-- ============================================================

-- Passe 29 : un `sys.call` en échec LÈVE une erreur Luau (logic_luau.rs:1277,
-- map_err mlua::Error::runtime) : sans pcall, l'erreur aborte le reste du
-- handler. Chaque commande passe donc par pcall : un échec produit UNE ligne
-- technique — le nom de commande SEUL, jamais un argument ni un contenu
-- privé — et l'île survit.
local function safe_call(...)
    local name = ...
    local ok = pcall(sys.call, ...)
    if not ok then
        log("vitreus-island: " .. tostring(name) .. " ignoré (service indisponible)")
    end
    return ok
end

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

-- Lissage de l'énergie moyenne (EMA, attaque rapide 0.35 / relâche lente
-- 0.12) : `color_avg` pilote des OPACITÉS (battement du verre, glow). Le
-- fichier CAVA est réécrit ~10 fois par seconde ; la valeur crue ferait
-- scintiller le verre. Le lissage vit ici, pas dans la scène.
local avg_smooth = 0
local function smooth_avg(raw)
    local k = raw > avg_smooth and 0.35 or 0.12
    avg_smooth = avg_smooth + (raw - avg_smooth) * k
    if avg_smooth < 0.01 then avg_smooth = 0 end
    return avg_smooth
end

local function clamp01(v)
    if v ~= v then return 0 end   -- NaN
    if v < 0 then return 0 end
    if v > 1 then return 1 end
    return v
end

-- Opacités du JSON (0..1 côté config.rs, déjà ×100 quand ils viennent d'un
-- service en 0..100) bornés sur [0,100].
local function clamp_pct(v)
    if v < 0 then return 0 end
    if v > 100 then return 100 end
    return v
end

-- Normalisation booléen JSON (true/false) ou 0/1 → 0/1 : la convention des
-- faits est numérique ; le JSON livre des booléens (files.rs:41 → Lua
-- true/false). Accepte les deux formes (prouvé par test_config_bridge).
local function to01(x)
    if x == true or x == 1 then return 1 end
    return 0
end

-- ============================================================
-- 2. CAVA — Color Engine (pont via le service `files` natif de pleamar,
--    pas d'io sandboxé)
-- ============================================================
-- Le binaire islansia-cava écrit, dans le dossier files de la scène
-- (`$XDG_DATA_HOME/pleamar/vitreus-island/state/colors.json`), toutes les
-- ~100 ms : top_left/top_right/bot_left/bot_right (hex OKLCH), energy_avg
-- (0..100, 0 au silence), bands [e0..e15] (0..100), band_colors [hex0..hex15],
-- cava_alive (true vivant / false silence) et heartbeat_ms.
-- Les couleurs hex (4 zones + 16 bandes) passent au .plm via
-- `rgb(fact_R, fact_G, fact_B)` (vitreus-palette.plm, patron M3).
local COLOR_FILE = "state/colors.json"

local function apply_colors(data)
    if type(data) ~= "table" then return end

    -- État du pont : true sur chaque payload vivant, false sur le payload
    -- silence (mort du flux, écrit forcé — passe 22). Champ additif : absent
    -- (pont antérieur) = 0 par prudence.
    fact.cava_alive = to01(data.cava_alive)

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
    local ea = data.energy_avg
    if type(ea) == "number" then
        if ea > 0 then
            -- Champ dédié (passe 36) : énergie AVANT le plancher de luminance,
            -- même normalisation que `bands`. Lissage identique au chemin hex.
            fact.color_avg = smooth_avg(ea)
        else
            -- Silence explicite (mort du flux ou trames nulles) : extinction
            -- IMMÉDIATE, pas de décroissance EMA. Le payload silence n'est
            -- écrit qu'UNE fois (mémoïsation du pont) : une décroissance à
            -- 0.12 resterait figée à ~88 % de la valeur précédente — le
            -- battement du verre ne s'éteindrait jamais.
            avg_smooth = 0
            fact.color_avg = 0
        end
    elseif tl and tr and bl and br then
        -- Repli compat montante (pont ancien sans energy_avg) : dérivation
        -- par hex. Limite connue (passe 22) : le plancher luminance 0.08
        -- maintient color_avg ~31 au silence — levée par le champ dédié.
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

-- Watcher natif : notifié à chaque changement du fichier (mtime, 4×/s) et
-- TIRÉ DÈS L'ENREGISTREMENT quand le fichier existe (files.rs:166-186) —
-- l'état présent au boot est appliqué sans lecture explicite.
local color_watch_started = false
local function start_color_watch()
    if color_watch_started then return end
    color_watch_started = true
    local ok, res = pcall(sys.watch, "files:" .. COLOR_FILE, function(_text)
        local data = sys.ask("files.read", COLOR_FILE, "json")
        if type(data) == "table" then
            apply_colors(data)
        end
    end)
    if not ok or res == false then
        log("vitreus-island: pont couleur inactif (service files indisponible)")
    end
end

-- ============================================================
-- 3. RÉGLAGES ISLANSIA → ÎLE (projection M17, même motif que colors.json)
-- ============================================================
-- Le service `files` de pleamar est CONFINÉ au dossier files de la scène :
-- la route honnête est la PROJECTION — l'app Paramètres réécrit à chaque
-- enregistrement les champs mappés dans `state/config.json` du dossier files
-- (crates/islansia-core/src/projection.rs), et ce watcher suit le motif
-- éprouvé de colors.json. Le fichier est écrit atomiquement, le watcher est
-- notifié par mtime 4×/s : un changement de réglage est visible SANS
-- redémarrage.
--
-- Table de mapping consommée ici (noms de projection.rs:69-87, aucun nom
-- inventé) :
--   island.opacity.resting/.active (0..1) → cfg_op_resting/cfg_op_active ×100
--   island.spectrum.enabled               → spectrum_on (0/1)
--   panel_variant ("a"|"b", top-level)    → panel_variant_b (0/1)
--   panel_lens_path (string, top-level)   → text.lens_path (jamais au
--                                           journal — chemin personnel)
-- Champ NON consommé : island.animation.reduced_motion — motion.reduced est
-- un fait NATIF du portail d'apparence (appearance.rs:10-13) : toute écriture
-- Luau est écrasée ~100 ms après le boot (piège mesuré passe 50). Le moteur
-- titre LIT le fait natif ; la logique ne l'écrit jamais.
local CONFIG_FILE = "state/config.json"

-- Avertissement lentille : UNE fois au plus (pas de hoisting Luau — déclaré
-- AVANT apply_config qui le lit).
local lens_warned = false

local function apply_config(data)
    if type(data) ~= "table" then return end

    local island = data.island
    if type(island) == "table" then
        local op = island.opacity
        if type(op) == "table" then
            if type(op.resting) == "number" then
                fact.cfg_op_resting = clamp_pct(op.resting * 100)
            end
            if type(op.active) == "number" then
                fact.cfg_op_active = clamp_pct(op.active * 100)
            end
        end

        local spec = island.spectrum
        if type(spec) == "table" and spec.enabled ~= nil then
            fact.spectrum_on = to01(spec.enabled)
        end
    end

    -- Variante de panneau (M15) : "b" = verre plié (lens), sinon 0.
    fact.panel_variant_b = (data.panel_variant == "b") and 1 or 0

    -- Chemin de lentille : si chaîne non vide, publié pour l'image de la
    -- scène. JAMAIS journalisé (§20.1 r.8 — chemin personnel). pcall : si la
    -- scène ne déclare pas le text (variante sans verre plié), l'écriture
    -- lèverait (« no text ») et tuerait le reste du callback — un avertissement
    -- UNE fois, le nom seul.
    local lens = data.panel_lens_path
    if type(lens) == "string" and lens ~= "" then
        local wrote = pcall(function() text.lens_path = lens end)
        if not wrote and not lens_warned then
            lens_warned = true
            log("vitreus-island: lentille indisponible (text non déclaré)")
        end
    end
end

local config_watch_started = false
local function start_config_watch()
    if config_watch_started then return end
    config_watch_started = true
    local ok, res = pcall(sys.watch, "files:" .. CONFIG_FILE, function(_text)
        local data = sys.ask("files.read", CONFIG_FILE, "json")
        if type(data) == "table" then
            apply_config(data)
        end
    end)
    if not ok or res == false then
        log("vitreus-island: pont réglages inactif (service files indisponible)")
    end
end

-- ============================================================
-- Glass-1 : store de verre partagé (state/glass.json, JSON).
-- Même fichier lu par omnitia et écrit par l'app Paramètres (Glass-2).
-- Formule Vitreus : tint = 22% + 45%*smoke ; rim base = 10%*rim.
-- Le watcher files: tire dès l'enregistrement si le fichier existe ;
-- absent → facts aux défauts (22 / 10), le verre reste sobre.
-- ============================================================
local GLASS_FILE = "state/glass.json"

local function apply_glass(data)
    if type(data) ~= "table" then return end
    local smoke = data.smoke
    if type(smoke) == "number" then
        smoke = math.max(0, math.min(1, smoke))
        -- Glass-3 : le verre scale avec le % (0 = transparent, 1 = plein verre).
        fact.glass_amount = clamp_pct(100 * smoke)
        fact.glass_tint = clamp_pct(67 * smoke)
    end
    local rim = data.rim
    if type(rim) == "number" then
        -- Le rim blanc scale aussi avec le % (pas de contour sale au repos).
        fact.glass_rim_base = clamp_pct(10 * math.max(0, rim) * (fact.glass_amount / 100))
    end
end

local glass_watch_started = false
local function start_glass_watch()
    if glass_watch_started then return end
    glass_watch_started = true
    local ok, res = pcall(sys.watch, "files:" .. GLASS_FILE, function(_text)
        local data = sys.ask("files.read", GLASS_FILE, "json")
        if type(data) == "table" then
            apply_glass(data)
        end
    end)
    if not ok or res == false then
        log("vitreus-island: store glass inactif (service files indisponible)")
    end
end

-- ============================================================
-- 4. DÉFILEMENT DU TITRE — boucle INFINIE à sens unique (copie island.luau
--    287-429, passe 49/53)
-- ============================================================
-- Le titre long glisse de gauche à droite à vitesse CONSTANTE (90 px/s),
-- sort par la droite, réapparaît par la gauche, recommence sans fin : la
-- phase repart par MODULO (% 1), jamais par rebond. Le défilement NE DÉPEND
-- PAS de l'état de lecture : phase = fonction PURE du temps ((t·v)/span) % 1
-- mesuré par os.clock() — le timer every(16) tire à 12-18 ms réels, la
-- formule absolue ne cumule aucun pas et rend la vitesse exacte après un gel.
--
-- Le Luau écrit `fact.title_phase`, une FRACTION [0,1[ du cycle ; la
-- conversion en pixels vit dans la scène (seule à connaître la géométrie).
-- SOURCE CANONIQUE DU SPAN (passe 49) : le span est le fact `title_span_px`
-- publié par la scène (identité de recette : span = texte + fenêtre + 4×fondu
-- — marquee-title-scroll.md, assertion permanente du harnais titre). Le Luau
-- le LIT, ne le recalcule JAMAIS ; la largeur du texte en est dérivée par la
-- MÊME identité pour le test de débordement (aucune seconde formule de span).
local SCROLL_PX_PER_S = 90       -- vitesse constante du titre, en px/s

-- Visibilité (passe 53 adaptée) : l'île Vitreus n'a pas de fait `mode` — le
-- titre (onglet de barre, M7) est rendu dès qu'une piste existe. Le garde
-- miroir de la scène est donc : une piste chargée. Un fait de visibilité
-- scène→luau supplémentaire serait déclaré au contrat ; il n'y en a pas.
local function title_visible()
    return (fact["media.length"] or 0) > 0
end

local scroll_timer = nil         -- id du timer every() actif, nil si arrêté
local scroll_t0 = nil            -- os.clock() du « zéro » du cycle en cours
local span_locked = nil          -- span utilisé par le cycle en cours
local advance_scroll             -- déclarée ici, assignée plus bas (pas de hoisting)
local poke_title_span            -- idem : demande la (re)publication du span

local function current_span()
    return fact.title_span_px or 0
end

-- Débordement : largeur du texte dérivée de l'identité publiée par la scène
-- (span = texte + fenêtre + 4×fondu) : texte = span − fenêtre − 4×fondu.
-- Débordement ⟺ texte > fenêtre. Aucun recalcul du span (il est LU).
local function title_overflow()
    local span = current_span()
    local win = fact.title_win_w_px or 0
    local fade = fact.title_fade_px or 0
    if win <= 0 or span <= 1 then return false end
    return (span - win - fade * 4) > win
end

-- Arrête la boucle. Tout arrêt (titre court, motion réduit, perte de span)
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

-- Pont de REQUÊTE (passe 49) : au chargement à chaud aucune règle ne tire
-- (piège passe 14) — un fact nouveau resterait à 0. Quand le span manque
-- alors que le titre est chargé, on bascule `title_span_req` : la règle
-- `on change title_span_req` de la scène republie alors le span (une règle
-- `on change` tire bien sur une écriture de fact venant du Luau — sonde P1).
-- La bascule change toujours la valeur, donc la règle tire à chaque demande ;
-- republier un span inchangé ne coûte rien (idempotent).
poke_title_span = function()
    fact.title_span_req = 1 - (fact.title_span_req or 0)
end

-- Avance d'un tick. La phase est recalculée de zéro à chaque tick depuis
-- l'instant de départ : ((t − t0)·v / span) % 1. Si le span change en cours
-- de cycle (latence de mesure), on ré-ancre l'instant de départ en
-- CONSERVANT la phase rendue — le décalage à l'écran ne saute pas d'un pixel.
advance_scroll = function()
    if fact["motion.reduced"] == 1 then
        stop_title_scroll()      -- fait natif du portail : lecture seule ici
        return
    end
    if not title_visible() then
        stop_title_scroll()      -- rien à rendre, boucle annulée (passe 53)
        return
    end
    local span = current_span()
    if span <= 1 then
        poke_title_span()        -- span perdu en cours de cycle : la scène le republie
        stop_title_scroll()
        return
    end
    if not title_overflow() then
        stop_title_scroll()      -- titre raccourci : immobile et centré
        return
    end

    local nowt = os.clock()
    if span_locked ~= nil and span ~= span_locked then
        scroll_t0 = nowt - (fact.title_phase or 0.5) * span / SCROLL_PX_PER_S
    elseif scroll_t0 == nil then
        scroll_t0 = nowt - 0.5 * span / SCROLL_PX_PER_S
    end
    span_locked = span
    fact.title_phase = ((nowt - scroll_t0) * SCROLL_PX_PER_S / span) % 1
end

-- Démarre la boucle si le titre déborde et si le mouvement est autorisé.
-- Ce poll ne fait que DÉMARRER : une boucle déjà active n'est jamais recréée
-- ni ré-ancrée, sinon la phase repartirait deux fois par seconde.
local function start_title_scroll_if_needed()
    if fact["motion.reduced"] == 1 then
        stop_title_scroll()
        return
    end
    if not title_visible() then
        stop_title_scroll()      -- rien à rendre, boucle annulée
        return
    end
    if scroll_timer then
        return
    end
    -- PASSE 49 — le span est le fact publié par la scène : tant qu'il n'est
    -- pas là (chargement à chaud, effacement), on DEMANDE sa republication
    -- et on ne démarre pas — l'ancien calcul démarrait avec un span vide et
    -- la formule de phase divisait par 0 (phase = inf/nan). Le poke n'a de
    -- sens que pour un titre réellement chargé (texte non vide).
    if current_span() <= 1 then
        if (text["media.title"] or "") ~= "" then
            poke_title_span()
        end
        return
    end
    if not title_overflow() then
        stop_title_scroll()      -- titre court : immobile et centré
        return
    end
    -- La boucle démarre au CENTRE (phase 0.5) : un nouveau titre apparaît
    -- lisible immédiatement, puis le modulo enchaîne les cycles sans fin.
    scroll_t0 = os.clock() - 0.5 * current_span() / SCROLL_PX_PER_S
    span_locked = nil
    fact.title_phase = 0.5
    scroll_timer = every(16, advance_scroll)
end

-- Filet de sécurité : la mesure du texte arrive une trame après un changement
-- de morceau, et `title_span_px` après la largeur mesurée ; si le span manque
-- encore (chargement à chaud), ce poll demande sa republication puis démarre.
after(500, function()
    every(500, start_title_scroll_if_needed)
end)

-- Nouvelle piste : la phase repart du CENTRE — début d'un nouveau cycle.
local function restart_title()
    stop_title_scroll()
    fact.title_phase = 0.5      -- centré pendant la latence de mesure
    after(200, start_title_scroll_if_needed)
end

-- ============================================================
-- 5. PROGRESSION DU MORCEAU — POLL-DIFF (copie island.luau 508-674)
-- ============================================================
-- Constat mesuré (pleamar 0.4.31, mpris.rs:186,198-230) : `media.position`
-- n'est relu que sur un signal — la barre n'avançait que si le lecteur
-- parlait. Solution : ancrer la dernière position connue sur l'horloge
-- locale (os.clock()) et extrapoler ; `media_progress` (0..1) est publié
-- 4×/s sans dépendre du lecteur. Passe 38 : les champs du service media
-- n'émettent AUCUN événement (logic_luau.rs:spread_service ne publie que
-- ToRender::Fact, jamais Event::Fact) — les handlers on("fact:media.*")
-- n'ont JAMAIS tiré. La lecture est donc un POLL : le tick compare les
-- valeurs vues et passe chaque changement par les MÊMES gardes.
--
-- Gardes (feuille de route P2-6) :
--   1. Position ABERRANTE (non numérique, NaN, négative, > durée + marge)
--      REFUSÉE : l'ancre courante est conservée, la barre ne saute pas.
--   2. PAUSE : la barre FIGE sur la valeur EXTRAPOLÉE affichée — jamais un
--      re-ancrage qui la ferait sauter au passage en pause.
--   3. Changement de LONGUEUR SEUL : PAS de réinitialisation ; la piste
--      NOUVELLE est détectée par le TITRE (media.trackid n'existe pas dans
--      le vocabulaire 0.4.31).
--   4. REPRISE après veille : un ancrage plus vieux que CLOCK_JUMP_S est
--      préhistorique — ré-invalidation : re-ancrage sur la dernière vérité
--      MPRIS (fraîche au réveil).
-- now(), mpris_position(), media_title() et new_track_progress sont des
-- locaux ré-assignables (pas de hoisting) : le harnais MPRIS (pattern
-- test_mpris_gardes.sh) peut déformer l'horloge et simuler une vérité
-- fraîche. En production : os.clock(), fact["media.position"],
-- text["media.title"].
local POSITION_MARGIN_S = 5      -- au-delà : position jugée aberrante
local CLOCK_JUMP_S = 30          -- écart d'ancrage au-delà duquel la
                                 -- reprise n'extrapole plus

local now = function() return os.clock() end
local mpris_position = function() return fact["media.position"] end
local media_title = function() return text["media.title"] end

local anchor_pos = 0
local anchor_time = nil          -- now() de l'ancrage
local anchor_len = 0
local anchor_playing = false
local anchor_rate = 1

-- Dernières valeurs VUES : le service ne parle pas en événements, le diff
-- du tick déclenche les gardes (nil = jamais vu — le boot les applique).
local seen_title, seen_len, seen_playing, seen_rate, seen_pos =
    nil, nil, nil, nil, nil
local new_track_progress         -- assignée plus bas (pas de hoisting Luau)

-- Garde P2-6 : une position est-elle exploitable ? Tout refus CONSERVE
-- l'ancre courante (la barre ne bouge pas).
local function plausible(pos)
    if type(pos) ~= "number" then return false end
    if pos ~= pos then return false end          -- NaN
    if pos < 0 then return false end             -- négatif : jamais vrai
    if anchor_len > 0 and pos > anchor_len + POSITION_MARGIN_S then
        return false                             -- au-delà de durée + marge
    end
    return true
end

local function reanchor(pos)
    if type(pos) == "number" then anchor_pos = pos end
    anchor_time = now()
end

-- La vérité MPRIS lue, ou l'ancre courante si elle est aberrante : les
-- re-ancrages internes (reprise) ne doivent jamais hériter d'une valeur
-- corrompue.
local function truth_or_anchor()
    local p = mpris_position()
    if plausible(p) then return p end
    return anchor_pos
end

-- Vérité ponctuelle (position réelle ou seek) — aberrante, elle est
-- REFUSÉE : l'ancre reste (garde 1).
local function apply_position(pos)
    seen_pos = pos
    if not plausible(pos) then return end
    reanchor(pos)
end

-- Garde 3 : la longueur seule ne réinitialise PAS — la fraction se recale
-- au tick (clamp01). Première piste (ou retour à aucune) : barre neutre.
local function apply_length(len)
    seen_len = len
    local new_len = (type(len) == "number") and len or 0
    local had_track = anchor_len > 0
    anchor_len = new_len
    if had_track and new_len > 0 then return end
    local p = mpris_position()
    if plausible(p) and new_len > 0 then
        reanchor(p)
        fact.media_progress = clamp01(p / new_len)
    else
        reanchor(0)
        fact.media_progress = 0
    end
end

-- Garde 2 (pause : figer sur l'EXTRAPOLÉ affiché) et garde 4 (reprise :
-- ré-invalider un ancrage préhistorique).
local function apply_playing(playing)
    seen_playing = playing
    local now_playing = playing == true
    if not now_playing and anchor_playing then
        local elapsed = now() - anchor_time
        if elapsed < 0 then elapsed = 0 end
        local pos = anchor_pos + elapsed * anchor_rate
        if anchor_len > 0 and pos > anchor_len then pos = anchor_len end
        reanchor(pos)
    elseif now_playing and not anchor_playing then
        if anchor_time == nil or now() - anchor_time > CLOCK_JUMP_S then
            reanchor(truth_or_anchor())
        end
    end
    anchor_playing = now_playing
end

-- Re-ancrage sur la position AFFICHÉE (avec l'ANCIEN débit) : le nouveau
-- débit s'applique à partir de maintenant, la barre ne saute pas.
local function apply_rate(r)
    seen_rate = r
    if anchor_time == nil then
        if type(r) == "number" and r > 0 then anchor_rate = r end
        return
    end
    local elapsed = now() - anchor_time
    if elapsed < 0 then elapsed = 0 end
    local pos = anchor_pos + elapsed * anchor_rate
    if anchor_len > 0 and pos > anchor_len then pos = anchor_len end
    if type(r) == "number" and r > 0 then anchor_rate = r end
    reanchor(pos)
end

-- Nouvelle piste (garde 3) : la barre REPART — c'est le TITRE qui signale
-- le changement, pas la longueur. Le log ne dit jamais le titre (§20.1 r.8).
new_track_progress = function()
    log("vitreus-island: piste chargée")
    restart_title()
    reanchor(0)
    fact.media_progress = 0
end

-- Tick de 250 ms : extrapole la position et publie la fraction 0..1 (passe
-- 15 : aussi la durée formatée « m:ss / m:ss » — seule l'horloge du Luau
-- avance vraiment entre les signaux MPRIS).
local function fmt_time(s)
    if type(s) ~= "number" or s ~= s or s < 0 then return "--:--" end
    s = math.floor(s + 0.5)
    return string.format("%d:%02d", math.floor(s / 60), s % 60)
end

every(250, function()
    -- Diff des champs du service (aucun événement — constat passe 38) :
    -- chaque changement passe par la garde correspondante. Le boot ne
    -- recentre pas (seen_title nil → premier titre = chargement initial).
    local title = media_title()
    if title ~= seen_title then
        local established = seen_title ~= nil
        seen_title = title
        if established and type(title) == "string" and title ~= "" then
            new_track_progress()
        end
    end
    local len = fact["media.length"]
    if len ~= seen_len then apply_length(len) end
    local playing = fact["media.playing"]
    if playing ~= seen_playing then apply_playing(playing) end
    local rate = fact["media.rate"]
    if rate ~= seen_rate then apply_rate(rate) end
    local pos = fact["media.position"]
    if pos ~= seen_pos then apply_position(pos) end

    -- Pochette : media.art est un TEXTE et la scène ne compare pas les
    -- textes — on publie un booléen numérique, vrai seulement pour un chemin
    -- local (« /… ») : les lecteurs qui donnent une URL ou du base64 ne
    -- dessineront rien de faux. Ici (pas dans un handler fact:media.*, qui
    -- ne tirerait jamais — passe 38).
    local art = text["media.art"]
    fact.has_art = (type(art) == "string" and art:sub(1, 1) == "/") and 1 or 0

    if anchor_time == nil then reanchor(0) end
    if anchor_len <= 0 then
        fact.media_progress = 0
        text.media_time = ""
        return
    end
    local shown = anchor_pos
    if anchor_playing then
        shown = anchor_pos + (now() - anchor_time) * anchor_rate
        if shown > anchor_len then shown = anchor_len end
    end
    fact.media_progress = clamp01(shown / anchor_len)
    text.media_time = fmt_time(shown) .. " / " .. fmt_time(anchor_len)
end)

-- ============================================================
-- 6. TRANSPORT (passe 15) — commandes MPRIS natives
-- ============================================================
-- Boutons transport : media.previous/toggle/next (mpris.rs:241-245 ;
-- permission « media.* » déclarée par la scène). Aucun titre ni chemin
-- journalisé.
on("media_cmd", function(cmd)
    if cmd == 0 then
        safe_call("media.previous")
    elseif cmd == 1 then
        safe_call("media.toggle")
    elseif cmd == 2 then
        safe_call("media.next")
    end
end)

-- ============================================================
-- 7. PRÉCONDITIONS DU SEEK (Phase 3 P3-2 — équivalent Lua des gardes #146)
-- ============================================================
-- Constats amont pleamar 0.4.31 épinglé :
--   - CanSeek EST publié : champ `can_seek` du service media
--     (vocabulary.rs:138), lu de la propriété D-Bus CanSeek (mpris.rs:132-133,
--     défaut false) ; le service refuse déjà media.seek côté natif
--     (mpris.rs:265-266). La garde le lit et refuse en-deçà (fail-closed) —
--     le re-ancrage d'un seek que le lecteur refuserait ne se produit plus.
--   - `media.trackid` N'EXISTE PAS dans le vocabulaire 0.4.31. L'identité de
--     piste disponible côté Luau = le TITRE traité par le poll-diff
--     (seen_title). Un seek est refusé quand le titre VU par le service n'a
--     pas encore été absorbé par le tick — la cible calculée sur l'ancienne
--     durée serait obsolète. Avant le PREMIER tick (seen_title nil), tout
--     seek est refusé (identité pas encore établie — fail-closed).
--   - BORNES : cible FINIE dans [0, length] — payload non numérique ou NaN
--     refusé, durée absente/NaN/négative refusée, cible hors bornes refusée.
-- Tout refus = une ligne douce (le MOTIF seul, jamais d'argument, de titre
-- ni de valeur), l'île survit, la barre ne bouge pas.
local SEEK_OK, SEEK_NOT_SEEKABLE, SEEK_TRACK_CHANGED, SEEK_BORNES = 1, 2, 3, 4
local SEEK_MOTIFS = {
    [SEEK_NOT_SEEKABLE] = "non seekable",
    [SEEK_TRACK_CHANGED] = "piste changée",
    [SEEK_BORNES] = "bornes",
}

local function validate_seek(f)
    if type(f) ~= "number" or f ~= f then
        return false, 0, SEEK_BORNES
    end
    local cs = fact["media.can_seek"]
    if cs ~= true and cs ~= 1 then
        return false, 0, SEEK_NOT_SEEKABLE
    end
    if media_title() ~= seen_title then
        return false, 0, SEEK_TRACK_CHANGED
    end
    local len = fact["media.length"]
    if type(len) ~= "number" or len ~= len or len <= 0 then
        return false, 0, SEEK_BORNES
    end
    local target = clamp01(f) * len
    if target ~= target or target < 0 or target > len then
        return false, 0, SEEK_BORNES
    end
    return true, target, SEEK_OK
end

-- Seek au clic sur la barre : fraction 0..1 → secondes. VALIDATION AVANT
-- l'appel (gardes ci-dessus), PUIS ré-ancrage TOUT DE SUITE (la barre ne
-- recule pas en attendant le signal MPRIS) et demande du seek ; le nouveau
-- `position` revient en rapport et ré-aligne l'ancre (10-luau-logic.md:197).
on("seek_to", function(f)
    local ok, target, code = validate_seek(f)
    if not ok then
        log("vitreus-island: seek refusé (" .. tostring(SEEK_MOTIFS[code] or "bornes") .. ")")
        return
    end
    reanchor(target)
    safe_call("media.seek", target)
end)

-- ============================================================
-- 8. NOTIFICATIONS (copie island.luau 798-833)
-- ============================================================
-- Le hub des commandes (dismiss/clear) ne tourne que si la logique WATCH le
-- service (notifications.rs:353 « sys.watch("notifications", …) is missing »),
-- et le slot LISTENER est UNIQUE (notifications.rs:252) : la déclaration de
-- service dans la scène et ce watcher se l'écrasent. On ne déclare donc PAS
-- le service côté scène : le watcher remplit lui-même le modèle (motif
-- documenté 10-luau-logic.md:260) et garde la liste pour le dismiss par
-- ligne. pcall : une permission manquante lèverait (« use the 'notifications'
-- service ») et tuerait tout le reste du chargement — un log au nom seul
-- garde l'île vivante et le diagnostic lisible.
local notif_rows = {}
local notif_ok, notif_res = pcall(sys.watch, "notifications", function(list)
    notif_rows = (type(list) == "table") and list or {}
    model.notes = notif_rows
    fact.notif_count = #notif_rows
end)
if not notif_ok or notif_res == false then
    log("vitreus-island: service notifications indisponible")
else
    fact.notif_watch_ok = 1
end

-- Dismiss par ligne et tout effacer. Aucun contenu journalisé.
on("dismiss_row", function(i)
    local k = (type(i) == "number") and math.floor(i) or 0
    if k < 0 then k = 0 end
    -- Lot 2 : la ligne k affichée = index global notif_off + k (pagination).
    local idx = (fact.notif_off or 0) + k
    local n = notif_rows[idx + 1]
    if type(n) == "table" and n.id ~= nil then
        safe_call("notifications.dismiss", n.id)
    end
end)

on("clear_notes", function()
    safe_call("notifications.clear")
end)

-- Lot 2 — molette du panneau : pagination bornée (0 .. count-5).
on("panel_page", function(delta)
    local d = (type(delta) == "number") and delta or 0
    local maxoff = #notif_rows - 5
    if maxoff < 0 then maxoff = 0 end
    local off = (fact.notif_off or 0) + d
    if off < 0 then off = 0 end
    if off > maxoff then off = maxoff end
    fact.notif_off = off
end)

-- ============================================================
-- 9. PARAMÈTRES (passe 15)
-- ============================================================
-- Lance l'app iced (fenêtre standard, crash = hors île). Permission
-- `run: "islansia-settings"` déclarée par la scène. pcall : un spawn
-- impossible (permission, binaire absent) lèverait une erreur Luau — un
-- échec produit UNE ligne (le nom seul) et l'île survit.
on("settings_launch", function()
    local ok = pcall(spawn, "islansia-settings", {}, function() end, function() end)
    if not ok then
        log("vitreus-island: lancement paramètres impossible")
    end
end)

-- ============================================================
-- 10. CONTRÔLES — audio/luminosité RÉELS (M13), lecture + réglage
-- ============================================================
-- Services natifs au pin (vocabulary.rs:130-145) : audio (volume/muted…),
-- battery (present/percent/charging), brightness (present/level), network
-- (online/kind/…), bluetooth (present/powered/…).
--
-- COMMANDES AU PIN (probe Master + sous-agent, verdict concordant) :
--   audio.volume   (Num 0..1)  — pulse.rs:388 (serveur son) / system.rs:133
--                                (wpctl en repli)
--   brightness.level (Num 0..1) — system.rs:345 (brightnessctl, permissions)
-- Décision : les réglages sont CÂBLÉS — ctl_volume_writable/ctl_bright_writable
-- valent 1 dès le boot, et les handlers convertissent 0..100 → 0..1.
-- Les watchers écrivent les faits de LECTURE (normalisation bool→0/1, ×100
-- pour les fractions) ; un watcher refusé (permission absente, service non
-- démarré) journalise UNE ligne au nom du service et l'île survit.
fact.ctl_volume_writable = 1
fact.ctl_bright_writable = 1

on("volume_set", function(v)
    if fact.ctl_volume_writable ~= 1 then return end
    if type(v) ~= "number" or v ~= v then return end
    if v < 0 or v > 100 then return end
    safe_call("audio.volume", v / 100)
end)

on("bright_set", function(v)
    if fact.ctl_bright_writable ~= 1 then return end
    if type(v) ~= "number" or v ~= v then return end
    if v < 0 or v > 100 then return end
    safe_call("brightness.level", v / 100)
end)

-- Watchers de lecture : le callback reçoit le rapport COMPLET du service
-- (SysValue::Map → table Lua, clés = champs du vocabulaire). Un champ absent
-- (batterie non présente, pas de rétro-éclairage) laisse le fait tel quel.
local ctl_watch_failed = {}
local function start_service_watch(name, handler)
    local ok, res = pcall(sys.watch, name, handler)
    if (not ok) or res == false then
        if not ctl_watch_failed[name] then
            ctl_watch_failed[name] = true
            log("vitreus-island: service " .. name .. " indisponible")
        end
    end
end

start_service_watch("audio", function(r)
    if type(r) ~= "table" then return end
    local v = r.volume
    if type(v) == "number" then
        fact.audio_pct = clamp_pct(v * 100)     -- audio.volume est 0..1
    end
    fact.audio_muted = to01(r.muted)
end)

start_service_watch("battery", function(r)
    if type(r) ~= "table" then return end
    fact.bat_present = to01(r.present)
    local p = r.percent
    if type(p) == "number" then
        fact.bat_pct = clamp_pct(p)             -- capacity noyau : 0..100 déjà
    end
    fact.bat_charging = to01(r.charging)
end)

start_service_watch("brightness", function(r)
    if type(r) ~= "table" then return end
    fact.bright_present = to01(r.present)
    local l = r.level
    if type(l) == "number" then
        fact.bright_pct = clamp_pct(l * 100)    -- brightness.level est 0..1
    end
end)

start_service_watch("network", function(r)
    if type(r) ~= "table" then return end
    -- Service RÉELlement livré : au premier état reçu seulement (jamais
    -- confondu avec « offline » — un service indisponible n'affiche RIEN).
    fact.net_present = 1
    fact.net_online = to01(r.online)
end)

start_service_watch("bluetooth", function(r)
    if type(r) ~= "table" then return end
    fact.bt_present = to01(r.present)
end)

-- ============================================================
-- 11. MODE APPEL — KDE Connect (signaux réels — passe 30 ; copie
--     island.luau 882-930 SANS la logique de modes)
-- ============================================================
-- API D-Bus RÉELLE, prouvée le 2026-11-14 sur CETTE machine (introspection
-- gdbus du daemon réel + source kdeconnect-kde v26.08.1 — verbatim
-- docs/VALIDATION.md passe 30) : UN SEUL signal
-- callReceived(s event, s number, s contactName) sur
-- org.kde.kdeconnect.device.telephony, event = "callReceived" (sonnerie) ou
-- "missedCall" (manqué = fin réelle d'un appel non répondu).
-- FIN D'APPEL : AUCUN signal (« talking » sort avant le Q_EMIT ; le
-- raccroché d'un appel répondu arrive comme paquet isCancel, aucun signal
-- D-Bus ; aucune propriété d'état d'appel à interroger) → minuterie de garde
-- 4 min ANNONCÉE dans l'UI, ré-armée à chaque nouvelle sonnerie — jamais de
-- prolongement conditionnel possible, annoncé honnêtement.
-- Conséquences d'écoute :
--   - gdbus monitor --dest org.kde.kdeconnect SANS object-path ;
--   - la ligne monitor reçue est <path>: <iface>.callReceived
--     ('callReceived'|'missedCall', <numéro>, <nom>) — on filtre sur le NOM
--     DE MEMBRE puis le 1ᵉʳ argument ; le numéro et le nom du contact ne
--     sont JAMAIS extraits en variable, stockés ni journalisés (§20.1 r.8) ;
--     la ligne D-Bus transite uniquement par le paramètre du callback (imposé
--     par spawn) et meurt avec.
-- L'île Vitreus n'a pas de cycle de modes : la sonnerie ne fait que lever les
-- faits call_active/call_ringing (pilule prioritaire M11) ; la fin les
-- remet à 0 — aucun mode capturé, aucun choix utilisateur à préserver.
local call_timer = nil

local function call_ended()
    -- Un appel manqué isolé (sans sonnerie reçue avant) ne doit PAS écrire
    -- les faits : la fin n'agit que si un appel était réellement actif.
    if fact.call_active ~= 1 then return end
    if call_timer then cancel(call_timer) end
    call_timer = nil
    fact.call_active = 0
    fact.call_ringing = 0
end

local function call_ringing()
    fact.call_active = 1
    fact.call_ringing = 1
    if call_timer then cancel(call_timer) end
    call_timer = after(240000, call_ended)   -- repli ANNONCÉ (fin auto 4 min)
end

-- Route unique de l'événement sémantique : appelée par le callback du
-- monitor (flux D-Bus réel) et par le handler interne on("call_signal") —
-- la sonde (scratch) et --say "emit call_signal 0|1" testent la logique sans
-- le daemon (le payload de --say emit est un NOMBRE — lib.rs:469 — les
-- chaînes ne passent pas) : 0 = sonnerie, 1 = manqué. Le flux réel ne
-- produit QUE les chaînes. La scène de production ne déclare pas l'événement
-- : le handler reste dormant (aucun coût).
local route_call_signal          -- déclarée ici, assignée plus bas (pas de hoisting)
route_call_signal = function(ev)
    if ev == "callReceived" or ev == 0 then
        call_ringing()
    elseif ev == "missedCall" or ev == 1 then
        call_ended()
    end
end
on("call_signal", route_call_signal)

-- ============================================================
-- 12. MONITEUR KDE CONNECT — reprise BORNÉE (passe 51 ; copie island.luau
--     958-1030)
-- ============================================================
-- Constats MESURÉS (sonde M, bus privé, 2026-11-14) :
--   M1 : le monitor lancé SANS propriétaire du nom VIT (« does not have an
--        owner » imprimé, processus vivant) — kdeconnectd ABSENT au boot
--        n'est PAS une mort du monitor ;
--   M2 : daemon démarré PLUS TARD → les signaux arrivent au monitor
--        D'ORIGINE (couvert SANS relance) ;
--   M3 : mort du daemon en plein flux (kill -9) → le monitor SURVIT (ligne
--        filtrée par le parser) ;
--   M4 : daemon réapparu → le MÊME monitor reçoit à nouveau.
-- La relance ne sert donc qu'à la mort RÉELLE du monitor : kill externe,
-- crash de gdbus, bus de session mort — détectée par le callback on_exit du
-- spawn amont (logic_luau.rs:1626-1633), ET SEULEMENT LÀ : kill(id) amont
-- retire d'abord l'enfant (:1236) donc une mort demandée par nous ne
-- relancerait pas (aucune boucle possible). Au rechargement à chaud, l'ancien
-- monitor est tué par l'amont (logic_luau.rs:497-502) : la relance au
-- chargement n'accumule jamais de processus.
local CALL_MONITOR_MAX_FAILS = 3      -- échecs consécutifs → décroché permanent
local CALL_MONITOR_RESTART_MS = 500   -- backoff doublé à chaque relance (500, 1000)
local CALL_MONITOR_STABLE_S = 10      -- un monitor stable ≥ 10 s remet le compteur

local call_monitor_fails = 0
local call_monitor_gone = false       -- décroché permanent : plus AUCUNE relance
local call_monitor_alive_since = nil
local call_monitor_start              -- assignée plus bas (pas de hoisting)

local function call_monitor_line(line)
    -- ÉTANCHÉITÉ (§20.1 r.8) — la ligne D-Bus (numéro 2ᵉ arg + nom du contact
    -- 3ᵉ arg) ne transite QUE ici, paramètre du callback imposé par spawn,
    -- et meurt avec lui : jamais extraite en variable, stockée ni journalisée.
    -- pleamar ne journalise pas les lignes enfants (logic_luau.rs:1606-1612)
    -- et stderr du monitor est nulé (spawn sans { errors = true }).
    -- Seuls le NOM DE MEMBRE puis le 1ᵉʳ argument sont lus (fail-closed :
    -- toute ligne déviée est ignorée silencieusement).
    if not string.find(line, "telephony.callReceived", 1, true) then return end
    if string.find(line, "('callReceived'", 1, true) then
        route_call_signal("callReceived")
    elseif string.find(line, "('missedCall'", 1, true) then
        route_call_signal("missedCall")
    end
end

local function call_monitor_fail()
    -- Un échec de plus : mort RÉELLE du monitor (on_exit) ou spawn impossible
    -- (pcall). Compteur consécutif : 3 échecs → décroché permanent (une seule
    -- ligne technique) ; un monitor stable ≥ 10 s remet le compteur (la borne
    -- sanctionne des échecs CONSECUTIFS). Aucune boucle infinie : le compteur
    -- ne redescend que par un spawn resté vivant, jamais dans la boucle
    -- d'échec.
    if call_monitor_gone then return end
    if call_monitor_alive_since ~= nil
        and os.clock() - call_monitor_alive_since >= CALL_MONITOR_STABLE_S then
        call_monitor_fails = 0
    end
    call_monitor_alive_since = nil
    call_monitor_fails = call_monitor_fails + 1
    if call_monitor_fails >= CALL_MONITOR_MAX_FAILS then
        call_monitor_gone = true
        log("vitreus-island: moniteur kdeconnect indisponible")
        return
    end
    local delay = CALL_MONITOR_RESTART_MS
    for _ = 2, call_monitor_fails do delay = delay * 2 end
    log("vitreus-island: moniteur kdeconnect relancé (essai "
        .. (call_monitor_fails + 1) .. "/" .. CALL_MONITOR_MAX_FAILS .. ")")
    after(delay, function()
        call_monitor_start()
    end)
end

local function call_monitor_exit(_out, _code)
    call_monitor_fail()
end

call_monitor_start = function()
    if call_monitor_gone then return end
    -- pcall : un spawn impossible (permission, binaire absent) LÈVE une erreur
    -- Luau (logic_luau.rs:1146) — compté comme un échec comme les autres,
    -- vers le décroché ; jamais d'erreur brute dans le journal.
    local ok = pcall(spawn, "gdbus",
        { "monitor", "--session", "--dest", "org.kde.kdeconnect" },
        call_monitor_line, call_monitor_exit)
    if not ok then
        call_monitor_fail()
        return
    end
    call_monitor_alive_since = os.clock()
end

call_monitor_start()

-- ============================================================
-- 13. AMORÇAGE DES PONTS DE FICHIERS (même ordre que island.luau:676-677)
-- ============================================================
start_color_watch()
start_config_watch()
start_glass_watch()
