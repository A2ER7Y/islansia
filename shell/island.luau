-- island.luau — persistance des réglages (spec §15.4 : fichier de config, hot-reload).
-- settings.json est un symlink du dossier de la scène vers ~/.config/islansia/settings.json
-- (recette quirks : path_in valide le nom seulement → le symlink est suivi, watcher aussi).
-- settia écrit ce fichier ; l'île l'applique au démarrage et le suit en direct.

local FILE = "settings.json"
local start_notifs   -- forward-declaration : assigné par le bloc Notifs plus bas

local function apply()
    local s = sys.ask("files.read", FILE, "json")
    if type(s) ~= "table" then return end
    if s.blur_mix ~= nil then fact.blur_mix = tonumber(s.blur_mix) or fact.blur_mix end
    if s.halo ~= nil then fact.halo = tonumber(s.halo) or fact.halo end
    if s.shape_rest ~= nil then fact.shape_rest = tonumber(s.shape_rest) or fact.shape_rest end
    if s.shape_dev ~= nil then fact.shape_dev = tonumber(s.shape_dev) or fact.shape_dev end
    if s.attached_rest ~= nil then fact.attached_rest = (s.attached_rest == true) end
    if s.attached_dev ~= nil then fact.attached_dev = (s.attached_dev == true) end
    if s.smooth ~= nil then fact.smooth = tonumber(s.smooth) or fact.smooth end
    if s.notif_backend == true and start_notifs then start_notifs() end   -- choix settia : île privée
end

-- Au chargement : applique si le fichier existe ; sinon les défauts de la scène restent.
apply()
-- settia (bouton Appliquer) ou un éditeur touche le fichier → l'île suit en direct.
sys.watch("files:" .. FILE, apply)

-- Bouton réglages de l'île (développé, à droite) : toggle settia — 1er clic = lance,
-- re-clic = kill (demande utilisateur). on_exit remet le suivi à nil (fenêtre fermée
-- à la main → le clic suivant relance proprement). kill(id) : arrêt immédiat.
-- spawn(cmd, args, on_line, on_exit) : les callbacks sont exigés (nil refusé).
local SETTIA = "/home/a2er7y/.local/bin/settia"   -- symlink sans espace vers le binaire (la déclaration run tokenise sur les espaces)
local settia_id = nil
on("open_settia", function()
    if settia_id then
        kill(settia_id)
        settia_id = nil
        return
    end
    settia_id = spawn(SETTIA, {}, function() end, function()
        settia_id = nil
    end)
end)

-- ── Mode Lecteur (L1) : extrapolation de position (#6) + contrôles ──
-- Problème mesuré (probe 06/12, builds 0.7.31 et 0.8.3) : mp.position est un
-- snapshot aux rapports et ne bouge PAS pendant la lecture.
-- État du lecteur tel que rapporté par le service (la logique luau ne voit pas
-- `mp` directement : les rapports arrivent par sys.watch, immédiat puis à chaque
-- changement — recette « How far into the song », doc logic §The system services).
local mp_now = { playing = false, title = "", position = 0, length = 0, rate = 1 }
sys.watch("media", function(m)
    local new_track = m.title ~= mp_now.title
    mp_now = m
    fact.has_track = tostring(m.title) ~= ""
    if new_track then
        fact.pos_disp = tonumber(m.position) or 0   -- rebase : nouvelle piste
    end
end)

-- Tick 500 ms : pas de `time` nommé en scène = l'île ne repaint pas en
-- permanence (§16 performance). mp.position est un snapshot aux rapports (#6,
-- probe 06/12 builds 0.7.31 + 0.8.3) ; ce tick avance pos_disp pendant la lecture.
local TICK = 0.5   -- s ; quantum du recalage naturel
every(TICK * 1000, function()
    if not mp_now.playing then return end
    local p = fact.pos_disp + TICK * (tonumber(mp_now.rate) or 1)
    local len = tonumber(mp_now.length) or 0
    if len > 0 and p > len then p = len end
    fact.pos_disp = p
end)

-- Contrôles du lecteur : boutons de l'île (events émis par la scène).
on("media_prev", function() sys.call("media.previous") end)
on("media_toggle", function() sys.call("media.toggle") end)
on("media_next", function() sys.call("media.next") end)

-- ── Wallpaper (couche 1 du shell plein écran) : skwd-wall choisit, l'île dessine ──
-- Le sélecteur skwd-wall-v2 (lancé depuis settia) applique via son démon walld, qui
-- persiste la sélection dans ~/.cache/skwd-wall-v2/last-wallpaper.json
-- { type = "static"|"video"|"we"|"playlist", path, we_id, mute, volume } (contrat
-- vérifié dans skwd-deck : infrastructure/persistence.rs). L'île suit ce fichier :
-- static → model.wp.shot = path (champ image = chemin absolu, réf. §types) ;
-- video → video.open + loop + mute. we/playlist : v1 ignorés. Sans fichier : aucun
-- wallpaper — l'île reste transparente hors bulle (état actuel).
-- Le chemin absolu est refusé par le sandbox files (mesuré : files.read absolu échoue)
-- → même recette que settings.json : launch.sh pose un symlink last-wallpaper.json
-- dans le dossier de la scène vers ~/.cache/skwd-wall-v2/last-wallpaper.json.
local WALLPAPER_JSON = "last-wallpaper.json"
local wp_current = nil
local function apply_wallpaper()
    local ok, w = pcall(sys.ask, "files.read", WALLPAPER_JSON, "json")
    if not ok or type(w) ~= "table" then
        if wp_current ~= nil then
            wp_current = nil
            fact.wp_kind = "aucun"
            pcall(sys.call, "video.close")
        end
        return
    end
    local kind = tostring(w.type or "")
    local path = tostring(w.path or "")
    if kind == "static" and path ~= "" and wp_current ~= "static:" .. path then
        wp_current = "static:" .. path
        pcall(sys.call, "video.close")
        local ok_set = pcall(function() model.wp = { { shot = path } } end)
        if ok_set then fact.wp_kind = "statique" end
    elseif kind == "video" and path ~= "" and wp_current ~= "video:" .. path then
        wp_current = "video:" .. path
        fact.wp_kind = "aucun"   -- le temps que la vidéo charge
        local ok_open = pcall(sys.call, "video.open", path, 2560, 1440)
        if ok_open then
            pcall(sys.call, "video.loop", true)
            pcall(sys.call, "video.mute", true)
            fact.wp_kind = "video"
        end
    end
end
apply_wallpaper()
pcall(function() sys.watch("files:" .. WALLPAPER_JSON, apply_wallpaper) end)
every(3000, apply_wallpaper)   -- poll de secours : la cible du symlink peut apparaître sans déclencher le watch

-- ── Mode Notifications : « l'endroit en bas » — centre de l'île (10 + « … ») ──
-- Backend choisi dans settia (« Notifications : île privée », réglage notif_backend) :
-- false/absent = système — le démon déjà en place (KDE/GNOME…) garde les notifs et
-- l'île ne touche à rien ; true = l'île demande keep + le watch (elle les prend si
-- personne d'autre ne détient org.freedesktop.Notifications — plasmashell le détient
-- ici, vérifié busctl 07/12, et pleamar ne prend pas le nom de force).
-- Aller-retour : le watch, une fois parti, ne se retire pas — revenir à « système »
-- prend effet au prochain lancement de l'île.
local MAXN = 10
local notifs_started = false
start_notifs = function()
    if notifs_started then return end
    notifs_started = true
    pcall(function() sys.call("notifications.keep", true) end)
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
end
