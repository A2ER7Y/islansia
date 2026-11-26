-- Logique du socle : aucun plugin, mod, titre, chemin ou contenu privé n'est journalisé.

-- Color Engine : pont via le service `files` natif de pleamar (pas d'io sandboxé).
-- Le binaire islansia-cava écrit, dans le dossier files de la scène
-- (`$XDG_DATA_HOME/pleamar/island/state/colors.json`), toutes les ~100 ms :
--   top_left, top_right, bot_left, bot_right : hex OKLCH (gardefou luminance 0.08)
--   energy_avg : énergie moyenne 0..100 AVANT le plancher de luminance — même
--     normalisation que bands ; 0 au silence (mort du flux ou trames nulles)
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
--   - color_avg → énergie moyenne LISSÉE (pastilles index, glow) : depuis
--     energy_avg quand le champ existe (0 = extinction immédiate), sinon
--     déduite des hex (repli pont ancien — ne tombe pas à zéro au silence)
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
            -- 0.12 resterait figée à ~88 % de la valeur précédente — le glow
            -- ne s'éteindrait jamais.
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

-- ============================================================
-- RÉGLAGES ISLANSIA → ÎLE (passe 21, même motif que colors.json)
-- ============================================================
-- Le service `files` de pleamar est CONFINÉ au dossier files de la scène :
-- pas de chemin absolu, pas de `..` (pleamar src/platform/files.rs:26-34,
-- « no `..`, no full paths ») ; le dossier vaut
-- `$XDG_DATA_HOME/pleamar/<stem-du-.plm>/` (files.rs:13-23, owner = stem du
-- .plm, logic_luau.rs:508-514). La scène ne peut donc PAS lire
-- `$XDG_CONFIG_HOME/islansia/config.json` écrit par l'app Paramètres
-- (crates/islansia-settings/src/main.rs:941-947) : la route honnête est une
-- PROJECTION — l'app réécrit à chaque enregistrement les champs mappés dans
-- `state/config.json` du dossier files de la scène
-- (crates/islansia-core/src/projection.rs), et ce watcher suit le motif
-- éprouvé de colors.json : sys.watch("files:…") + sys.ask("files.read",
-- …, "json"). Le fichier est écrit atomiquement par l'app (atomic.rs), le
-- watcher est notifié par mtime 4×/s (files.rs:166-186) : un changement de
-- réglage est visible SANS redémarrage.
--
-- TABLE DE MAPPING (chaque champ existe dans crates/islansia-core/src/config.rs) :
--   | Champ IslansiaConfig                        | config.rs | Fact écrit       | Consommateur |
--   | island.opacity.resting   (0..1, défaut .50) | :20, :27  | cfg_op_resting   | island.plm `let island_op` (branche repos) |
--   | island.opacity.active    (0..1, défaut .80) | :21, :28  | cfg_op_active    | island.plm `let island_op` (branche ouverte) |
--   | island.animation.reduced_motion (bool)      | :38, :47  | motion.reduced   | island.luau advance_scroll/start_title_scroll_if_needed (arrêt du défilement titre) |
--   | island.spectrum.enabled  (bool, défaut vrai)| :56, :66  | spectrum_on      | island.plm `show:` des 16 barres TipSpectrum |
--
-- CHAMPS NON MAPPÉS (aucun consommateur, volontairement non projetés) :
-- island.enabled/attach/edge/alignment/outputs/geometry/hide_on_lock,
-- island.animation.enabled/duration_scale/stagger_ms,
-- island.spectrum.bands/max_frequency_hz/gain/monochrome (les 16 barres sont
-- codées en dur), dock.*, media.*, extensions.*, theme.*, language.
-- (privacy.* CORRIGÉ passe 53 : 5 champs SONT consommés en Rust par
-- privacy.rs:271-299 — clipboard_history/text_only, mask_media/lyrics/
-- notifications_on_lock ; ils ne passent PAS par la projection, l'île ne
-- les projette donc pas, mais « aucun consommateur » était faux.)
--
-- TYPES : le JSON livre des booléens (files.rs:41 → Lua true/false) alors que
-- la convention des faits est numérique (0/1) — la normalisation accepte les
-- deux formes (true/1), et le type réel est prouvé par la sonde
-- scripts/test_config_bridge.sh (bool ET 0/1).
local CONFIG_FILE = "state/config.json"

-- Opacités du JSON (0..1, borné côté config.rs:270-278) → faits en % (0..100).
local function clamp_pct(v)
    if v < 0 then return 0 end
    if v > 100 then return 100 end
    return v
end

local function apply_config(data)
    if type(data) ~= "table" then return end
    local island = data.island
    if type(island) ~= "table" then return end

    local op = island.opacity
    if type(op) == "table" then
        if type(op.resting) == "number" then
            fact.cfg_op_resting = clamp_pct(op.resting * 100)
        end
        if type(op.active) == "number" then
            fact.cfg_op_active = clamp_pct(op.active * 100)
        end
    end

    -- motion.reduced : booléen JSON ou 0/1, normalisé en 1/0. L'écriture d'un
    -- fait par le Luau n'émet PAS d'événement fact:… vers le Luau (mesure
    -- passe 14) : l'arrêt/reprise du défilement passe par les garde-fous
    -- existants (advance_scroll et le sondage every(500) relisent le fait).
    local anim = island.animation
    if type(anim) == "table" and anim.reduced_motion ~= nil then
        fact["motion.reduced"] = (anim.reduced_motion == true or anim.reduced_motion == 1) and 1 or 0
    end

    local spec = island.spectrum
    if type(spec) == "table" and spec.enabled ~= nil then
        fact.spectrum_on = (spec.enabled == true or spec.enabled == 1) and 1 or 0
    end
end

local config_watch_started = false
local function start_config_watch()
    if config_watch_started then return end
    config_watch_started = true
    local ok = sys.watch("files:" .. CONFIG_FILE, function(_text)
        local data = sys.ask("files.read", CONFIG_FILE, "json")
        if type(data) == "table" then
            apply_config(data)
        end
    end)
    if not ok then
        log("island: pont réglages inactif (service files indisponible)")
    end
end

-- Cycle des modes via molette.
-- Passe 30 : un changement de mode PENDANT un appel (fact.call_active) est un
-- choix de l'utilisateur — la fin d'appel (call_ended, bloc mode appel plus
-- bas) ne le réécrira pas. La variable est déclarée ICI, avant ce handler :
-- il n'y a pas de hoisting en Luau, le bloc mode appel est plus bas.
local call_user_touched = false
on("mode_step", function(delta)
    fact.mode = (fact.mode + delta) % 4
    if fact.mode < 0 then fact.mode = 3 end
    if fact.call_active == true then
        call_user_touched = true
    end
end)

-- Le morceau change : on signale seulement qu'une piste est arrivée (jamais
-- le titre ni l'artiste — règle de confidentialité §20.1). PASSE 38 : le log
-- vit dans le diff du titre du tick (bloc progression) — les champs du
-- service media n'émettent pas d'événement (voir le constat plus bas).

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

-- PASSE 53 (P3-19) — VISIBILITÉ : le titre n'est rendu qu'en mode Lecteur
-- avec une piste (island.plm : `show: mode == 1 and media.length > 0`).
-- Hors de cet état, la boucle every(16) n'a RIEN à animer — l'annulation
-- amont existe (cancel(id), pleamar logic_luau.rs:998) : elle est utilisée
-- via stop_title_scroll ci-dessous. La reprise passe par les relances déjà
-- en place (sondage every(500), restart_title du diff du tick passe 38) ;
-- le garde `if scroll_timer then return end` interdit tout double départ.
local function title_visible()
    if fact.mode ~= 1 then return false end
    return (fact["media.length"] or 0) > 0
end

local scroll_timer = nil         -- id du timer every() actif, nil si arrêté
local scroll_t0 = nil            -- os.clock() du « zéro » du cycle en cours
local span_locked = nil          -- span utilisé par le cycle en cours
local advance_scroll             -- déclarée ici, assignée plus bas (pas de hoisting)
local poke_title_span            -- idem : demande la (re)publication du span

-- PASSE 49 (P3-9) — SOURCE CANONIQUE DU SPAN : une seule formule, dans la
-- scène (island.plm : `title_span = title_w.width + title_win_w + title_fade
-- * 4`, mesure exacte du rendu). Le Luau ne recalcule PLUS l'addition : il lit
-- le fact `title_span_px` publié par le pont `on change` de la scène. La
-- recopie de la formule ici était la double source de vérité supprimée par la
-- passe 49 — divergence rendue mesurable (sonde P2, copie /tmp) : scène *6
-- contre Luau *4 = 94.15 px/s rendus au lieu de 90, et le harnais d'alors ne
-- pouvait pas le voir (il reconstruisait le span avec la formule du Luau).
local function current_span()
    return fact.title_span_px or 0
end

-- Arrête la boucle. Tout arrêt (titre court, motion.reduced, redimensionnement,
-- visibilité P3-19)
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

-- PASSE 49 (P3-9) — pont de REQUÊTE : la scène ne republie `title_span_px`
-- que sur CHANGEMENT de la mesure ou de la fenêtre, et au chargement à chaud
-- aucune règle ne tire (piège mesuré passe 14) — un fact nouveau resterait à
-- 0 jusqu'au prochain changement de texte ou de fenêtre. Quand le span manque
-- alors que le titre déborde, on bascule `title_span_req` : la règle
-- `on change title_span_req` de la scène republie alors le span (mesuré sonde
-- P1 : une règle `on change` tire bien sur une écriture de fact venant du
-- Luau). La bascule change toujours la valeur, donc la règle tire à chaque
-- demande, et republier un span inchangé ne coûte rien (idempotent).
poke_title_span = function()
    fact.title_span_req = 1 - (fact.title_span_req or 0)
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
    if not title_visible() then
        stop_title_scroll()      -- P3-19 : rien à rendre, boucle annulée
        return
    end
    local title_w = fact.title_w_px or 0
    local win_w = fact.title_clip_px or 0
    local span = current_span()
    if title_w <= win_w or span <= 1 then
        if title_w > win_w and span <= 1 then
            poke_title_span()        -- span perdu (chargement, effacement) : la scène le republie
        end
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
    if not title_visible() then
        stop_title_scroll()      -- P3-19 : rien à rendre, boucle annulée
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
    -- PASSE 49 (P3-9) — le span est le fact publié par la scène : tant qu'il
    -- n'est pas là (chargement à chaud, effacement), on DEMANDE sa
    -- republication et on ne démarre pas — l'ancien calcul démarrait avec un
    -- span vide et la formule de phase divisait par 0 (phase = inf/nan).
    if current_span() <= 1 then
        poke_title_span()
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
-- de morceau, et `title_span_px` après la largeur mesurée ; si le span manque
-- encore (chargement à chaud — aucune règle ne tire, passe 14), ce poll
-- demande sa republication à la scène (poke_title_span) puis démarre.
after(500, function()
    every(500, start_title_scroll_if_needed)
end)

-- Nouvelle piste : la phase repart du CENTRE — début d'un nouveau cycle.
-- PASSE 13 — DÉDUPLICATION : un lecteur qui renvoie ses métadonnées
-- (comportement documenté de Firefox) ne doit pas recentrer le titre en
-- continu — on ne redémarre que sur une valeur réellement différente.
-- PASSE 38 : ce handler `on("fact:media.title")` n'a JAMAIS tiré (les champs
-- du service media n'émettent pas d'événement — constat dans le bloc
-- progression) ; la déduplication vit dans le diff du tick.
local function restart_title()
    stop_title_scroll()
    fact.title_phase = 0.5      -- centré pendant la latence de mesure
    after(200, start_title_scroll_if_needed)
end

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
-- PASSE 38 (Phase 2 P2-6) — CONSTAT CHEMIN RÉEL : les champs du service
-- media n'émettent AUCUN événement vers la logique —
-- logic_luau.rs:spread_service (:595-672) met à jour le cache des faits
-- (`c.facts.insert`) et n'envoie que `ToRender::Fact` au rendu, jamais
-- `Event::Fact` (réservé aux faits écrits par une règle et à `--say fact`,
-- render.rs:1229) ; les handlers `on("fact:media.*")` n'ont donc JAMAIS
-- tiré en production : l'ancre restait figée aux valeurs du boot (hors
-- seeks) — cause commune des positions erronées, de la pause non figée, de
-- la longueur qui varie et de la reprise après suspend. La lecture est donc
-- un POLL : le tick (plus bas) compare les valeurs vues et passe chaque
-- changement par les MÊMES gardes (fonctions nommées apply_*).
--
-- Gardes (feuille de route P2-6) :
--   1. Position ABERRANTE (non numérique, NaN, négative, > durée + marge)
--      REFUSÉE : l'ancre courante est conservée, la barre ne saute pas.
--      Marge : un lecteur dépasse rarement la fin de plus de quelques
--      secondes ; au-delà, donnée corrompue ou piste suivante d'un lecteur
--      bavard. Négatif : impossible via MPRIS (plafonné à 0 par pleamar,
--      seconds() mpris.rs:120-121) — garde maintenue par défense.
--   2. PAUSE : la barre FIGE sur la valeur EXTRAPOLÉE affichée — jamais un
--      re-ancrage qui la ferait sauter au passage en pause.
--   3. Changement de LONGUEUR SEUL : PAS de réinitialisation (ré-édition
--      des métadonnées, stream) ; la piste NOUVELLE est détectée par le
--      TITRE (text["media.title"], lu du même cache) — `media.trackid`
--      n'existe pas dans le vocabulaire pleamar 0.4.31 (vocabulary.rs:138).
--   4. REPRISE après veille : un ancrage plus vieux que CLOCK_JUMP_S est
--      préhistorique — ré-invalidation : re-ancrage sur la dernière vérité
--      MPRIS (fraîche au réveil : le rapport de statut re-lit Position,
--      mpris.rs:186).
-- now(), mpris_position() et media_title() sont des locaux ré-assignables :
-- les closures partagent la variable, donc le harnais (pont de test de la
-- copie sonde) peut déformer l'horloge et simuler une vérité fraîche. En
-- production : os.clock(), fact["media.position"], text["media.title"].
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
local new_track_progress        -- assignée plus bas (pas de hoisting Luau)

local function clamp01(v)
    if v ~= v then return 0 end   -- NaN
    if v < 0 then return 0 end
    if v > 1 then return 1 end
    return v
end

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
    log("island media: piste chargée")
    restart_title()
    reanchor(0)
    fact.media_progress = 0
end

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

start_color_watch()
start_config_watch()

-- ============================================================
-- PROTECTION DES COMMANDES SYSTÈME (passe 29 — hygiène Luau)
-- ============================================================
-- Un `sys.call` en échec LÈVE une erreur Luau (logic_luau.rs:1277,
-- `map_err(mlua::Error::runtime)` — prouvé passe 15) : sans pcall, l'erreur
-- aborte le reste du handler concerné et crache une erreur runtime brute
-- dans le journal. Chaque commande passe donc par pcall : un échec produit
-- UNE ligne technique — le nom de commande SEUL, jamais un argument ni un
-- contenu privé (§20.1 r.8) — et l'île survit.
local function safe_call(...)
    local name = ...
    local ok = pcall(sys.call, ...)
    if not ok then
        log("island: " .. tostring(name) .. " ignoré (service indisponible)")
    end
    return ok
end

-- ============================================================
-- TRANSPORT ET PARAMÈTRES (passe 15)
-- ============================================================
-- Boutons transport : les commandes MPRIS natives (mpris.rs:241-245 ;
-- permission « media.* » déjà déclarée). Aucun titre ni chemin journalisé.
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
-- PRÉCONDITIONS DU SEEK (Phase 3 P3-2 — équivalent Lua des gardes #146)
-- ============================================================
-- media.rs::validate_seek (crates/islansia-core/src/media.rs:171-186) refuse
-- un seek hors capacités (CanSeek/CanControl) ou quand le lecteur/piste a
-- changé pendant le scrub ; ce module Rust reste non câblé (aucun
-- consommateur — passe 38). Constats amont pleamar 0.4.31 épinglé :
--   - CanSeek EST publié : champ `can_seek` du service media
--     (vocabulary.rs:138), lu de la propriété D-Bus CanSeek
--     (mpris.rs:132-133, défaut false quand le lecteur ne la donne pas) ;
--     le service refuse d'ailleurs déjà media.seek côté natif
--     (mpris.rs:265-266). La scène déclare déjà le champ (island.plm
--     service media `can_seek: bool = false`) : AUCUN fait inventé, la
--     garde le lit et refuse en-deçà (fail-closed) — le re-ancrage d'un
--     seek que le lecteur refuserait ne se produit plus.
--   - `media.trackid` N'EXISTE PAS dans le vocabulaire 0.4.31
--     (vocabulary.rs:138 ; mpris:trackid est lu EN INTERNE pour
--     SetPosition, mpris.rs:273, jamais exposé en champ). L'identité de
--     piste disponible côté Luau = le TITRE traité par le poll-diff
--     (seen_title, passe 38). Sémantique choisie : un seek est refusé
--     quand le titre VU par le service n'a pas encore été absorbé par le
--     tick (media_title() ~= seen_title) — la piste a changé (ou change)
--     et new_track_progress est sur le point de retoucher l'ancre ; le
--     target (fraction de l'ANCIENNE barre × ancienne durée) serait
--     obsolète. Une fois le changement absorbé, le seek redevient valable :
--     c'est la même fenêtre « lecteur ou piste modifié pendant le scrub »
--     que ferme validate_seek (media.rs:178-184). Avant le PREMIER tick
--     (seen_title nil), tout seek est refusé (identité pas encore établie
--     — fail-closed).
--   - BORNES : cible FINIE dans [0, length] — payload non numérique ou NaN
--     refusé, durée absente/NaN/négative refusée, cible hors bornes
--     refusée (défense : clamp01 garantit déjà [0, len] pour une fraction
--     finie ; la garde refuse ce que le clamp ne répare pas).
-- Tout refus = une ligne douce (le MOTIF seul, jamais d'argument, de titre
-- ni de valeur — §20.1 r.8), l'île survit, la barre ne bouge pas (pas de
-- re-ancrage d'un seek refusé).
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
        log("island: seek refusé (" .. tostring(SEEK_MOTIFS[code] or "bornes") .. ")")
        return
    end
    reanchor(target)
    safe_call("media.seek", target)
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
    fact.notif_count = #notif_rows
end)
if not notif_watch_ok then
    log("island: service notifications indisponible")
end

-- Notifications : dismiss par ligne et tout effacer. Aucun contenu journalisé.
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

-- Bouton Paramètres : lance l'app iced (fenêtre standard, crash = hors île).
-- Permission `run: "islansia-settings"` déclarée dans island.plm.
on("settings_launch", function()
    spawn("islansia-settings", {}, function() end, function() end)
end)

-- ============================================================
-- MODE APPEL — KDE Connect (passe 15 ; signaux réels — passe 30, action 13)
-- ============================================================
-- API D-Bus RÉELLE, prouvée le 2026-11-14 sur CETTE machine par
-- (a) introspection gdbus du daemon réel (kdeconnectd 26.08.1, fc44) —
--     verbatim dans docs/VALIDATION.md passe 30 ;
-- (b) source kdeconnect-kde v26.08.1 (plugins/telephony/telephonyplugin.{h,cpp})
--     : Q_CLASSINFO("D-Bus Interface", "org.kde.kdeconnect.device.telephony")
--     (telephonyplugin.h:31), objet /modules/kdeconnect/devices/<id>/telephony
--     (dbusPath(), telephonyplugin.cpp:66) — chargé SEULEMENT quand l'appareil
--     est joignable (appareil hors ligne du jour = UnknownObject) ;
--     UN SEUL signal callReceived(s event, s number, s contactName), émis avec
--     event = "callReceived" (sonnerie) ou "missedCall" (manqué = fin réelle
--     d'un appel non répondu) ;
-- (c) chaînes du binaire installé
--     /usr/lib64/qt6/plugins/kdeconnect/kdeconnect_telephony.so :
--     "org.kde.kdeconnect.device.telephony", "callReceived", "missedCall".
-- FIN D'APPEL : AUCUN signal — « talking » sort avant le Q_EMIT
-- (telephonyplugin.cpp:29-32) ; le raccroché d'un appel RÉPONDU arrive comme
-- paquet isCancel → fermeture de la notification, aucun signal D-Bus ; il
-- n'existe AUCUNE propriété d'état d'appel à interroger (introspection de
-- l'objet device : type, name, iconName, verificationKey, statusIconName,
-- isReachable, reachableAddresses, activeProviderNames, isPaired,
-- isPairRequested, isPairRequestedByPeer, pairState — aucune d'appel). Le
-- sondage de garde (Phase 3 n°17) est donc IMPOSSIBLE ici : rien à
-- interroger, et le Luau sandboxé n'a pas de gdbus call direct. Route signée :
--   - entrée : signal RÉEL callReceived(event="callReceived") ;
--   - fin réelle : le MÊME signal avec event="missedCall" (appel manqué) ;
--   - fin par raccroché : minuterie de garde 4 min, ANNONCÉE dans l'UI
--     (texte mode 3 « retour auto 4 min », island.plm), ré-armée à chaque
--     nouvelle sonnerie — jamais de prolongement conditionnel possible
--     (aucun signal de décroché), annoncé honnêtement.
-- Conséquences d'écoute :
--   - gdbus monitor --dest org.kde.kdeconnect SANS object-path (l'option est
--     un exact-match, jamais un subtree — le sous-objet /telephony n'apparaît
--     qu'appareil joignable) ;
--   - la ligne monitor reçue est <path>: <iface>.callReceived ('callReceived'|
--     'missedCall', <numéro>, <nom>) — on filtre sur le NOM DE MEMBRE puis le
--     1er argument ; le numéro et le nom du contact ne sont JAMAIS extraits
--     en variable, stockés ni journalisés (§20.1 r.8) ; la ligne D-Bus transite
--     uniquement par le paramètre du callback (imposé par spawn) et meurt avec.
local call_timer = nil
local call_last_mode = 0
-- call_user_touched est déclarée PLUS HAUT (avant le handler mode_step, qui la
-- pose quand la molette tourne pendant l'appel) : pas de hoisting Luau.

local function call_ended()
    -- Un appel manqué isolé (sans sonnerie reçue avant) ne doit PAS réécrire
    -- le mode courant : la fin n'agit que si un appel était réellement actif.
    if not (fact.call_active == true) then return end
    if call_timer then cancel(call_timer) end
    call_timer = nil
    fact.call_active = false
    fact.call_ringing = false
    -- Passe 30 — correction de l'écrasement (constat du conseil) : le mode
    -- d'AVANT l'appel n'est restauré que si l'utilisateur n'a PAS changé de
    -- mode pendant l'appel ; son choix prime, jamais réécrit.
    if not call_user_touched then
        fact.mode = call_last_mode or 0
    end
    call_user_touched = false
end

local function call_ringing()
    if not fact.call_ringing then
        call_last_mode = fact.mode or 0
        call_user_touched = false
    end
    fact.call_active = true
    fact.call_ringing = true
    fact.mode = 3
    if call_timer then cancel(call_timer) end
    call_timer = after(240000, call_ended)   -- repli ANNONCÉ (UI mode 3)
end

-- Route unique de l'événement sémantique : appelée par le callback du monitor
-- (flux D-Bus réel) et par le handler interne on("call_signal") — la sonde
-- (/tmp) et --say "emit call_signal 0|1" testent la logique sans le daemon
-- (le payload de --say emit est un NOMBRE — lib.rs:469, ExternalSignal(…,
-- Option<f32>, scene.rs:2333 — les chaînes ne passent pas) : 0 = sonnerie,
-- 1 = manqué. Le flux réel ne produit QUE les chaînes).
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
-- MONITEUR KDE CONNECT — reprise BORNÉE (passe 51, Phase 3 P3-11)
-- ============================================================
-- Constats MESURÉS (sonde M, bus privé dbus-run-session, 2026-11-14) :
--   M1 : `gdbus monitor --dest org.kde.kdeconnect` lancé SANS propriétaire du
--        nom VIT (« The name … does not have an owner » imprimé, processus
--        vivant 2 s après) — kdeconnectd ABSENT au boot n'est PAS une mort
--        du monitor ;
--   M2 : daemon démarré PLUS TARD → les signaux arrivent au monitor
--        D'ORIGINE (le cas « le service démarre après l'île » du conseil est
--        couvert SANS relance ; sur le bus réel, la souscription déclenche en
--        outre l'activation D-Bus de kdeconnectd par son fichier .service) ;
--   M3 : mort du daemon en plein flux (kill -9) → le monitor SURVIT —
--        l'hypothèse du conseil « la sortie du monitor arrive alors » est
--        RÉFUTÉE : il imprime seulement « does not have an owner » (ligne
--        filtrée par le parser : aucun member callReceived) ;
--   M4 : daemon réapparu → le MÊME monitor reçoit à nouveau (signaux 1 → 2).
-- La relance ne sert donc qu'à la mort RÉELLE du monitor : kill externe,
-- crash de gdbus, bus de session mort. Le mécanisme de détection est le
-- callback on_exit du spawn amont (logic_luau.rs:1626-1633 : Event::Process
-- retire l'enfant de running et appelle la 4ᵉ fonction avec (out, code)) —
-- ET SEULEMENT LÀ : kill(id) amont retire d'abord processes[id] (:1236) donc
-- une mort demandée par nous ne relancerait pas (aucune boucle possible).
-- Au rechargement à chaud, l'ancien monitor est tué par l'amont
-- (logic_luau.rs:497-502 c.running.drain + kill) : la relance au chargement
-- n'accumule jamais de processus.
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
    -- pleamar ne journalise pas les lignes enfants (logic_luau.rs:1606-1612,
    -- Event::Line → call_handler seul point d'entrée) et stderr du monitor est
    -- nulé (spawn sans { errors = true } → Stdio::null, logic_luau.rs:1128).
    -- Seuls le NOM DE MEMBRE puis le 1ᵉʳ argument sont lus.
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
    -- ligne technique, style safe_call passe 29) ; un monitor stable ≥ 10 s
    -- remet le compteur (la borne sanctionne des échecs CONSECUTIFS, pas trois
    -- morts espacées de jours). Aucune boucle infinie : le compteur ne
    -- redescend que par un spawn resté vivant, jamais dans la boucle d'échec.
    if call_monitor_gone then return end
    if call_monitor_alive_since ~= nil
        and os.clock() - call_monitor_alive_since >= CALL_MONITOR_STABLE_S then
        call_monitor_fails = 0
    end
    call_monitor_alive_since = nil
    call_monitor_fails = call_monitor_fails + 1
    if call_monitor_fails >= CALL_MONITOR_MAX_FAILS then
        call_monitor_gone = true
        log("island: moniteur kdeconnect indisponible")
        return
    end
    local delay = CALL_MONITOR_RESTART_MS
    for _ = 2, call_monitor_fails do delay = delay * 2 end
    log("island: moniteur kdeconnect relancé (essai "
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
    -- Luau (logic_luau.rs:1146 map_err runtime) — compté comme un échec comme
    -- les autres, vers le décroché ; jamais d'erreur brute dans le journal.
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
