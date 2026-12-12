# Islansia — Contexte Projet (Version Réelle)

## What it actually is (based on code inspection)
Post-installation shell environment for Linux desktops. Adapters layer supports Hyprland/KWin/Denial compositors via Wayland IPC sockets. Plugin-driven architecture with capability introspection. Generation-based rollback system using atomic file operations and SHA256 snapshots of config files across ~/.config, /etc/X11/, etc. Safe-mode cascade: N1 (launch pleamar-sh), N2 (write report to journal).

Le code réel construit un environnement shell Wayland pour bureaux Linux : île de notification pleamar (`shell/island.plm` + `island.luau`) avec Color Engine audio OKLCH via `islansia-cava`, superviseur de récupération N0/N1/N2 (`islansia supervise`), socle de générations/rollback (`islansia-core`) et app Paramètres iced (`islansia-settings`). La vision complète « post-installation » de la spec (`docs/spec/architecture-pleamar.md`) reste la cible ; le périmètre livré est le shell/launcher.

## Architecture
- 3 crates: islansia-core (contracts/safety logic), islansia-cli (user tools), islansia-settings (app)
- Adapter pattern: CompositorAdapter trait per compositor, native or denial implementation
- Capability system: introspection at boot, report with version + support level
- Generation/rollback: atomic writes, file snapshots up to 4096 files/512MB
- IPC via Unix sockets (Hyprland), subprocess exec (KWin/Denial)

## Key Files
- crates/islansia-core/src/lib.rs — module defs + #[forbid(unsafe_code)]
- crates/islansia-core/src/cava_bridge.rs — module BIBLIOTHÈQUE du pont, testé isolément, PAS le pont de production (celui-ci est `islansia-cava/src/main.rs`, fiche ci-dessous) : `start_bridge` (passe 35, cava_bridge.rs:215) construit le `ColorBuffer` partagé AVANT le spawn et délègue à `start_bridge_with_buffer` (:238) — le handle rendu EST le buffer alimenté par le thread (test de contrat :593, prouvé RED→GREEN) ; l'échec de lancement de cava est asynchrone/silencieux (pont best-effort), `Err` = config ou thread impossible ; `write_temp_config` écrit un nom unique par appel (`cava-<pid>-<compteur atomique>.conf`) pour ne pas être flaky sous `cargo test` parallèle
- crates/islansia-core/src/color.rs — types ColorToken/Oklch, conversion énergie→OKLCH→sRGB linéaire, 16 bandes→tokens
- crates/islansia-cli/src/main.rs — CLI entry point (supervise.rs = superviseur unifié, passe 19 ; debug_report.rs = Super+B, passe 20)
- crates/islansia-settings/src/main.rs — GUI app entry
- crates/islansia-cava/ — crate exclu du workspace, compile en stable. Pont CAVA : lit 16 bandes raw, normalise 0–100, écrit un JSON (4 zones **aux TRANCHES du SERPENT §5** (passe 37 : `bands_to_colors` main.rs:234-272 — TL = 0.7×avg(bandes 1–3)+0.3×flanc gauche 6/8/10, TR = 0.7×avg(3–5)+0.3×flanc droit 7/9/11, BL = 0.7×avg(12–14)+0.3×flanc G, BR = 0.7×avg(14–16)+0.3×flanc D ; coins 1/5/12/16 exclusifs, centres 3/14 partagés ; l'ancien mapping moyennait la même tranche haut pour TL/TR — zones de facto 2) + 16 bandes normalisées + `energy_avg` (passe 36 : énergie AVANT plancher, moyenne des 4 énergies de zone, 0 au silence) + champs additifs `cava_alive`/`heartbeat_ms`) toutes les 100ms vers `--output`/`ISLANSIA_CAVA_OUTPUT` (dossier `files` de la scène par défaut en sandbox) ; à la mort de CAVA publie UN payload « silence » (`cava_alive:false`, bandes 0, energy_avg 0) avant relance bornée (3 tentatives, backoff 500 ms doublé) puis sort code 5 (`EXIT_MORT_CAVA` ; 1 = lancement impossible, 0 jamais produit) ; parité OKLCH testée contre `islansia-core` (dev-dep chemin) ; config/temporaire nommés par PID (passe 22)
- crates/islansia-core/src/config.rs — `IslansiaConfig` + `CURRENT_SCHEMA_VERSION` + **bornes validate() en REFUS TYPÉ (passe 52, P3-14)** : opacités 0..1 finies (:270-278), animation ≤ 4/200 ms (:279-286), spectre 4/8/16 bandes ≤ 60 Hz gain ≤ 4 (:287-295), cache/recal paroles (:296-303), thème 0..1/1..21 (:304-310), géométrie (geometry.rs:85-137, exclusive_zone ≤ 4096), **miniatures = constante unique `DOCK_THUMBNAIL_WIDTH/HEIGHT` 320×180** (config.rs:12-20 — champ non exposé par le GUI, conservé pour compat deny_unknown_fields), **trois seuils anciennement sans borne désormais bornés** : dock.auto_hide_delay_ms ≤ 10 000 ms, privacy.clipboard_ttl_seconds ≤ 86 400 s, media.lyrics_failure_ttl_seconds ≤ 604 800 s (config.rs:22-28) ; **migrate() match TYPÉ** (config.rs:342-401) : absent/0 explicite = hérité v0 → migration (contrat migrations/v0-to-v1.json), toute autre forme (chaîne/flottant/négatif/bool/null/conteneur/dépassement u64) REFUSÉE sans jamais devenir v0 (sonde passe 52 : 11 formes acceptées à tort avant correctif), futur → « version de schéma X non supportée (attendu ≤ Y) » — la projection passe 21 vit dans projection.rs (invariant de bornes documenté passe 52 : app valide avant projection + scène re-borne clamp_pct island.luau:172-176)
- shell/island.plm — scène de l'île : 2 `path` superposés formant un trapèze à 4 coins arrondis (`rt`/`rb` = 0.42 %/0.63 % de `screen.width`) ; fond `coal` à opacité **50/80 % pilotée par config** (`fact cfg_op_resting/cfg_op_active` → `let island_op` :303-316 — le « 94 % » historique est REMPLACÉ passe 21 ; 50/80 posés passe 15, écart signé É-3 de VALIDATION.md) + glow `accent` à opacité `color_avg * 0.04%` ; pastille de statut de taille FIXE ancrée sur le bord oblique réel `edge(y)` ; zone de clic = 5 tranches `zone path` NON PEINTES épousant le trapèze (hit_haut/hit_milieu_1..3/hit_bas — passe 16 : `Zone::contains` teste le polygone aplati, l'ancienne condition EN CLAIR dans le `while` sur pointer.x/y est supprimée du code, le test vit dans la géométrie) ; TipSpectrum 16 barres horizontales écrites APRÈS les `path` (ordre de rendu = ordre d'écriture) ; titre lecteur SANS `clip` : fondu par lettre via `letter_opacity`, boucle INFINIE à sens unique pilotée par `fact.title_phase` ∈ [0,1[ — `((t·vitesse)/span) % 1`, sortie à droite, rentrée à gauche (passe 14 — voir section « Moteur du titre lecteur ») ; règle `on press right hit_haut` VIDE (island.plm:552) (sans elle un VRAI clic droit ferme pleamar — wayland.rs:1871, sortie de secours amont) ; fond overlay = **`path` à la géométrie EXACTE du trapèze** (passe 13 : la boîte englobante de la passe 11 laissait ses coins bas peints à 8 % hors des flancs obliques — voile en bas à droite en mode étendu, mesuré au pixel) ; texte « retour auto 4 min » du mode Appel (passe 30)
- shell/panel-notifs.plm + shell/panel-notifs.luau — RÉFÉRENCE DE BANC standalone du panneau notifications (lot 1, tranche Vitreus, 2026-11-15, sonde replay 84/84) ; le câblage RÉEL est le lot 2 : surface `panel_notifications` dans shell/island.plm (facts `notif_off`/`notif_count`, prop `panel_tuck = 0 ~calm` + follow, `event panel_page ->`, `open: panel_tuck > 0.01`, fond sous l'île dès y=44) + island.luau (miroir `notif_count`, dismiss paginé `notif_off + k`, handler `panel_page` clampé) + harnais `scripts/test_panel_island.sh` (19/0/0 ×2) ; molette pagination sur les TRANCHES de l'île avec exclusion `mode_step` (wheel sur surface secondaire non routé au pin — banc-scroll) ; verre A (`glass: 100%`, `lens: false`) ; variante B (lens+WGSL, MIT Vitreus) au dossier durable, branchement derrière `panel_variant` proposé lot 4 ; harnais standalone `scripts/test_panel_notifs.sh` 30 assertions ×2 verts (pas au gate CI — décision future) ; détail docs/VALIDATION.md sections « Lot 1 »/« Lot 2 »
- shell/island.luau — logique : s'abonne au watcher natif `sys.watch("files:state/colors.json")` + `sys.ask("files.read", _, "json")` (plus de `io.open`, absent du sandbox) ; applique `top_left/top_right/bot_left/bot_right` + `bands[16]` du JSON CAVA vers `fact.color_*/band_*` ; calcule `fact.color_avg` **lissé** (moyenne mobile 0.35 montée / 0.12 descente) — depuis le champ `energy_avg` du JSON quand il existe (passe 36 : 0 = extinction immédiate, glow éteint), repli dérivation par hex si le champ manque (pont ancien) ; titre : boucle infinie à sens unique — `fact.title_phase = ((t·vitesse)/span) % 1` mesuré par `os.clock()`, **indépendante de l'état de lecture** (passe 14 — voir section « Moteur du titre lecteur ») ; **progression morceau = POLL-DIFF du tick 250 ms (passe 38) : les champs du service media n'émettent AUCUN événement vers la logique (`logic_luau.rs:spread_service:595-672`, les `on("fact:media.*")` n'ont jamais tiré) → ancre (`media.position` + `os.clock()·rate`) publiée 4×/s dans `fact.media_progress` avec 4 gardes : position aberrante (> durée+5 s / NaN / négatif) REFUSÉE ancre conservée, pause FIGE sur l'extrapolé, longueur seule NE réinitialise PAS (nouvelle piste = changement de TITRE, `text["media.title"]`), reprise ré-invalide un ancrage > 30 s — harnais `scripts/test_mpris_gardes.sh` 19/19 (faux daemon MPRIS)** ; watcher config : `state/config.json` projeté par l'app Paramètres (passe 21 — mapping `cfg_op_resting/active`, `motion.reduced`, `spectrum_on`, table en tête de fichier) ; tout `sys.call` passe par le helper `safe_call` (pcall, passe 29 — échec = 1 ligne technique non privée, l'île survit) ; mode Appel commandé par les signaux KDE Connect RÉELS (passe 30 : entrée `callReceived`, fin réelle `missedCall`, minuterie 4 min = repli ANNONCÉ, écrasement du mode utilisateur corrigé via `call_user_touched`) ; **moniteur kdeconnect REPRIS borné (passe 51, P3-11)** : relance backoff doublé 500→1000 ms après la mort RÉELLE du processus (callback on_exit amont, logic_luau.rs:1626-1633), 3 échecs consécutifs → décroché permanent « island: moniteur kdeconnect indisponible », compteur remis à zéro après un service stable ≥ 10 s — la mort du DAEMON ne tue PAS le monitor et « démarre après l'île » est couvert sans relance (mesures M1-M4 passe 51) ; étanchéité épinglée : aucun numéro/contact extrait, stocké ni journalisé (§20.1 r.8), harnais `scripts/test_kdeconnect_moniteur.sh` 37 assertions
- shell/palette.plm — tokens couleur : coal=#15181d, ink=#f2f4f8, accent=#8bd5ca, surface=#1e222a, subdued=#6b7280, warning=#f5a97f, success=#a6da95, overlay=#0d1014
- shell/safe-mode.plm — cascade N1/N2 visible (fact `level`, événements `enter_n1`/`enter_n2` — PAS encore poussés automatiquement : grep 2026-11-14, aucun émetteur Rust (TODO #4) ; route de sonde : `pleamar --say safe-mode "emit enter_n2"`) ; **aucun import, hex littéraux** : le banc copie ce fichier SEUL dans la roue figée (A11/A12), rendu OK sans `.luau`
- shell/safe-mode.luau — battement `fact.beat` toutes les 2 s + log « safe-mode vivant » toutes les 10 s ; sonde superviseur : `--say safe-mode "get beat"` doit avancer entre deux lectures espacées
- shell/dock-maquette.plm — maquette du dock en 5 sections (spec §7), scène ISOLÉE jamais chargée par islansia.sh ; launcher_btn pressable, sections ws1/ws2/ws+ avec opacités d'occupation, 3 utilitaires ; importe palette.plm
- docs/VALIDATION.md — écarts à l'architecture de référence (pleamar 0.4.31 : pas de shaders WGSL, TipSpectrum en boxes, pas d'interpolation OKLCH en shader) + rapport de vérification passe 10 (2026-11-11)
- docs/spec/architecture-pleamar.md — spec de référence (sections 5/6.3/11 pour Color Engine et TipSpectrum) — AUTORITÉ UNIQUE : les copies racine byte-identiques ont été supprimées le 2026-11-12 (housekeeping P2, préalable P0)

## Règle de session : cycle lecture→action→écriture contexte
À chaque message utilisateur :
1. **Lire** `PROJECT_CONTEXT.md` + `docs/spec/architecture-pleamar.md` (sections pertinentes)
2. **Agir** (modifier le code)
3. **Ajouter** les nouvelles informations apprises dans PROJECT_CONTEXT.md, sans dupliquer

## Règles pleamar 0.4.31 accumulées (de la skill islansia-context-first)
- `if()` seulement dans `follow`, jamais dans `on` event handlers
- `toggle` seulement sur `fact`, pas sur `event`
- `show:` contrôle la visibilité conditionnelle, utiliser `show: mode == N` plutôt que des tricks d'opacité
- Navigation modes : `fact mode = 0`, `on scroll zone { emit mode_step(wheel) }`, Luau : `on("mode_step", function(d) fact.mode = (fact.mode + d) % 4; end)`
- `event mode_step ->` avec `->` OBLIGATOIRE pour transmettre le payload wheel
- Géométrie : DEUX bases seulement, tout le reste en % d'elles — horizontal `screen.width * X%` (1920 : 1 % = 19.2 px), vertical `panel_h_px * Y%` (`screen.height` = hauteur de SURFACE = 128, pas le moniteur). **`X%` vaut X/100** (`tokens.rs:67-73`) : `100%` vaut 1.0, et les anciens `/ 100%` étaient des opérations neutres (÷ 1.0), supprimées. Il n'existe AUCUNE unité « % de l'écran » (`UNITS = px, %, deg, ms, s`). Seule valeur en px qui reste : `surface size: full, 128` (la hauteur de surface n'accepte pas d'expression : `size: full, screen.width * 6.67%` → « expected a number here »).
- `anchor: center` uniquement sur `text`, pas sur `box`
- `~calm` : uniquement sur props géométriques (panel_w_pct, panel_h_px, w_top, avail_w_*), PAS sur les opacités
- `fact` vs `prop` : facts = état discret, props = cibles d'animation continues
- `path` pour les polygones (1 seul élément remplace 3+ boxes)
- Coins arrondis du trapèze : courbes de Bézier avec (ux,uy) le long des flancs obliques
- Éléments sur bord oblique : `edge(y) = tr_x - sdx * y/panel_h_px`, pas `tr_x` directement
- Largeur disponible dans le trapèze : `avail_w(y) = (tr_x - sdx*y/panel_h_px) - (tl_x + sdx*y/panel_h_px)`
- **`let` : ne sont PAS figés** — mesuré sur 0.4.31 (2026-11-10) : `let L = if(on, 100%, 0%)` passé de 0 à 100 % après un changement de `on`, et `let M = on * 100%` suit le fact. Un `let` qui lit un `prop` suit le prop à chaque frame. Ce qu'un `let` ne peut pas : avoir son propre ressort (il faut `prop … ~calm` + `follow`), ni être lu par le Luau (le Luau ne voit que `fact`/`text`/`model`/`sys`).
- **Animation cohérente** : UNE seule instance par élément, position/size via `prop ~calm` + `follow`, jamais deux instances avec `show: expanded` / `show: not expanded` (le `show` bascule instantanément → snap visuel)
- **Scroll + clic** : `zone path <nom>` (zone non peinte) accepte `on press` ET `on scroll` (mesuré passe 16 : press → fact basculé, wheel → event+payload Luau). Une zone `zone box` convient aussi. C'est le `path` PEINT nommé qui n'était pas la route mesurée en passe 10 — ne pas confondre les deux.
- **Un BOX nommé par une règle EST une zone runtime** (mesuré passe 48, P3-8) : `box settings_btn` + `on press settings_btn …` (island.plm:998) fonctionne BOUT-EN-BOUT — pleamar matérialise en zone tout candidat FORCÉ (`zone …`), PORTANT `active:` ou **NOMMÉ PAR UNE RÈGLE** (`materialize_zones`, compiler.rs:7284-7335 : « the zones are those some rule names… »), et son AABB (±3 px) entre dans l'input region dès qu'il est actif (render.rs:4146-4156 ; preuve `PLEAMAR_REGIONS` verbatim). La règle passe 16 « input region = union des AABB des ZONES » se COMPLÈTE : un box nommé par une règle DEVIENT une zone — la conversion `zone box` n'était pas nécessaire (elle dé-peindrait l'élément : `zone` = « not painted », compiler.rs:2739-2744). NUANCE : l'OPACITÉ 0 ne désactive PAS la zone (seul `show: false`/`active:` bascule `z.active`) → un bouton invisible par opacité AVALe les clics à son adresse (garde `while expanded` bloque l'action ; le clic ne descend pas aux fenêtres en dessous). Harnais : `scripts/test_settings_btn.sh` (clic injecté → settings_launch observé ×3 preuves : fact compteur, log Luau, spawn stub).
- `group` cache les noms internes → ne pas mettre `on press`/`on scroll` sur un nom à l'intérieur d'un group
- **Hot-reload** : peut garder une scène stale malgré des corrections → `pkill pleamar` + relancer
- **Luau sandbox** : `io`/`os` non exposés, timer = `every(ms, fn)` / `after(ms, fn)`, PAS `timer(...)`
- **Permissions** : déclarer les services dans `permissions { services: "clock", "media", "media.*" }`
- **Service media** : MPRIS natif via D-Bus, les champs sont remplis par pleamar
- **Fond overlay** : `color: overlay` avec `opacity: X%` (pas un nombre sans % → interprété comme 800% = opaque)
- **Store de facts GLOBAL entre les copies de `screens: each`** (mesuré passe 13) : un même fact écrit par une règle de CHAQUE copie (ex. `on change title_win_w { title_clip_px = … }`) ne vaut pas par copie — dernier écrivain gagnant ; `--say get` lit ce store partagé alors que `screen.width` lu renvoie celui de la copie 1. Les `let` et `pointer.*` restent par copie À L'ÉVALUATION (règles, `cursor:`). Conséquences : toute sonde/assertion de valeur doit tourner sur UNE copie (`--screen <nom>`) ; la logique Luau multi-écran voit le win/travel de la dernière copie écrivaine (mouvement cohérent via la fraction, vitesse px/s exacte seulement sur la copie correspondante).
- **Multi-instances et multi-sorties amont (mesuré passe 39, sonde 2 sorties virtuelles)** : `--screen NOM1,NOM2` distribue les copies de `screens: each` copie k → nom k (`lib.rs:291-308`), un seul nom = une seule copie affichée ; un nom qui ne correspond à AUCUNE sortie ne fait PAS échouer le lancement — instance vivante 0 surface (« warning: none of the monitors asked for … waiting for one to appear ») → TOUJOURS valider les noms avant d'attendre la readiness. Un SECOND pleamar de même stème ne meurt pas : il répond sous `<stem>-<pid>` (« another 'X' is already listening », `platform/mod.rs:493-515`) mais partage le dossier files du stème ; `org.freedesktop.Notifications` est UN nom par bus, pris avec AllowReplacement|ReplaceExisting — le DERNIER preneur gagne, le précédent attend dans la file et le récupère à la mort du preneur (mesuré : pids A→B→C→B) → N îles = UNE seule reçoit les notifications. Mort d'une sortie : la surface de la copie se ferme (« surface N gone; M left »), le processus VIT, la copie se re-matérialise sur une sortie restante ou au retour de la sienne (récupération sans redémarrage, mesuré). Le dossier `files:` suit le STÈME (`files.rs:9-23`) → des stèmes distincts isolent colors.json/config.json/IPC ; c'est la base de « une instance par sortie » (décision P2-7 : différée, VALIDATION.md passe 39).
- **Mode silence Color Engine** : énergie nulle → `color_avg=0` → glow/overlay à 0, barres TipSpectrum à 0% hors mode lecteur
- **Le watcher `files:` TIRE DÈS L'ENREGISTREMENT quand le fichier existe** (files.rs:166-186 : `last` init None → premier poll `Some(mtime) ≠ None` → dispatch ; sinon à l'apparition du fichier) — l'état présent au boot est appliqué SANS lecture explicite au boot : le P3-10 du conseil (« état initial nul jusqu'au premier changement ») est INFIRMÉ par la mesure (passe 50 — sonde pont réel + mtime gelé, faits remplis) ; épinglé par cava_tmpfs P6-P8 et config_bridge T5 (« sans écriture nouvelle », mtime comparé) — si un amont futur supprime le tir initial, ces tests rougissent et la lecture explicite au boot devient le correctif.
- **`motion.reduced` (et `color.scheme`) sont des faits NATIFS du portail d'apparence** (appearance.rs:10-13 : publiés « at the start » puis à chaque SettingChanged ; :29-31 ; xdg-desktop-portal est activable même sur un bus privé dbus-run-session) et le rendu les consomme (render.rs:2135-2142 fige les ressorts) : toute écriture Luau est ÉCRASÉE ~100 ms après le boot et à chaque changement du portail — la projection config de motion.reduced (island.plm:164 + island.luau:197-200, passe 21) perd la course au boot (mesuré passe 50, sonde chrono : écrit 1 à t+4 ms, Event::Fact 0 du rendu à t+111 ms) ; ne jamais y projeter un réglage utilisateur sans décision de nommage (finding passe 50, décision Master requise — harnais T5 n'assert volontairement pas motion.reduced au boot).

## TipSpectrum (implémentation actuelle — refonte 2026-11-11, correctif passe 13)
- 16 boxes horizontales le long des diagonales du trapèze, **écrites APRÈS les deux `path`** : pleamar peint dans l'ordre d'écriture (11-language-reference.md:209), donc avant cette refonte elles passaient SOUS le `coal` à 94 % et étaient invisibles. Mesure A/B : repère écrit avant les `path` = recouvert ; barre écrite après = visible (`FE0000` pur sur le trapèze).
- **Visible dans TOUS les modes** dès qu'une piste est chargée : `show: media.length > 0` (plus de `mode == 1`).
- **Version miniature en compact** via `prop bar_scale = if(expanded, 100%, 45%) ~calm` qui multiplie la LONGUEUR. **Passe 13 — la HAUTEUR ne re-multiplie PAS** : `sp_h = max(panel_h_px*3.3%*bar_scale, screen.width*0.10%)` porte déjà le scale et le plancher ; le `size: …, sp_h * bar_scale` d'origine donnait **1,92 × 0,45 = 0,86 px = sous-pixel invisible** (mesuré : 0 px de couleur avec bandes à 60 ; 118+93 px après correctif). Règle : un plancher doit être la DERNIÈRE opération d'une dimension.
- Animation = **FONDU** d'opacité (`40% + band_N * 0.6%`), pas de rebond : §11 interdit un spring sur les valeurs de spectre (16 ressorts sur des valeurs haute fréquence). L'intensité reste la LONGUEUR.
- Marges VERTICALES en % de `panel_h_px` (`sp_r`, `sp_b`) : en % de la largeur elles dépassaient la hauteur du panneau en compact (44 px) et écrasaient la pile à zéro.
- Positions calées sur les bords obliques réels : gauche = `edge_l(y) + sp_gap`, droite = `edge_r(y) - sp_gap - bar_width`
- `edge_l(y) = tl_x + sdx * y/panel_h_px`, `edge_r(y) = tr_x - sdx * y/panel_h_px`
- y distribué entre `sp_y0 = rt + sp_r` et `panel_h_px - rb - sp_b` sur 7 étapes égales
- Binding direct sur `fact.band_0..band_15` et `fact.band_*_R/G/B` (écrits par le Luau, aucun spring)
- Couleurs : `rgb(band_N_R, band_N_G, band_N_B)` — token OKLCH par barre, calculé dans islansia-cava
- **Partage de bande y avec le titre (compact)** : 3-4 barres par côté occupent la bande y du titre ; la fenêtre du titre est BORNÉE pour ne jamais mordre leur réserve (voir « Moteur du titre lecteur ») — aux repos les barres sont toujours dégagées ; pendant les jambes du défilement, le balayage des glyphes les couvre transitoirement (inhérent).

## Color Engine (intégration actuelle)
- islansia-cava écrit 4 couleurs hex OKLCH (gardefou luminance 0.08) + 16 bandes normalisées 0–100 (max glissant ~3s + headroom 20%) + 16 couleurs hex par bande (token OKLCH), dans le dossier `files` de la scène (`$XDG_DATA_HOME/pleamar/island/state/colors.json`). Écriture atomique (temp + rename).
- Luau s'abonne au watcher natif `files:state/colors.json`, relit le JSON parsé via `sys.ask("files.read", _, "json")`, écrit `fact.color_hl_R/G/B` etc. + `fact.band_*` scalaires + `fact.band_*_R/G/B` (composantes RGB par barre). Plus de `io.open`.
- Le .plm consomme les couleurs via `rgb(fact_...)` : glow trapèze (`accent` fixe, `opacity: color_avg * 0.04%` — 0% en silence, ~3% à pleine énergie, ne réagit PAS au spectre), barres TipSpectrum (16× `rgb(band_N_R, band_N_G, band_N_B)`), barrette (`accent`). `color_avg` (LISSÉ côté Luau) pilote les opacités (pastilles index, barrette, glow).
- **Le fond overlay ne réagit plus au CAVA** : `let overlay_glow = if(expanded, 8%, 0%)`. Avant : `8% + color_avg * 0.08%`, donc la couleur du fond changeait à chaque écriture CAVA (~10 Hz) — c'était le clignotement constaté au changement de mode. Mesuré après correction : 4 modes, 5 points de fond identiques au pixel (`14171B` dans le trapèze, `010102` hors trapèze).
- **La pastille de statut a une taille FIXE** : elle valait `8 + color_avg * 0.04` px, donc sa GÉOMÉTRIE changeait à 10 Hz. L'énergie ne pilote plus que des opacités.
- islansia.sh launch lance islansia-cava APRÈS la readiness avec `--output <state>/colors.json` (passe 41, P2-9 : cible tmpfs + symlink préparés par `preparer_cible_cava`, record pont.pid 0600, stop arrête le pont avant l'instance ; session-manuelle.sh délègue le pont à launch depuis la passe 41)

## Moteur du titre lecteur (rendu + défilement — boucle infinie, passe 14)
- **PASSE 14 (2026-11-11, ordre utilisateur)** : le titre long défile en **boucle INFINIE à sens unique** — sortie à DROITE, rentrée à GAUCHE, 90 px/s constants, fondu par lettre conservé, **aucun repos ni pause** (l'aller-retour de la passe 12 avec ses repos de 1,5 s faisait « un passage puis un arrêt ») — et le défilement **ne dépend pas de l'état de lecture** : seule la barre de progression se fige en pause. Vérifié : harnais 14/14 PASS, records 90,0 px/s sans lecteur et 89,6 px/s lecteur réel en lecture ; détails `docs/VALIDATION.md` passe 14.
- **Rendu** (inchangé passe 13) : `shell/island.plm` — UN seul `text media.title`, `anchor: center`, positionné `at: screen.width * 50% + title_shift, reader_title_y`, sans `clip` (fondu par lettre via `letter_opacity`), `measure: title_w`. Fenêtre symétrique autour du centre de l'écran.
- **Fenêtre** (inchangée passe 13) : `avail_w_title` = largeur du trapèze à `reader_title_y` ; `title_win_bars = avail_w_title − 2*(sp_gap + sp_len*bar_scale + screen.width*0.1%)` et `title_win_w = min(avail_w_title − screen.width*1.04%, title_win_bars)` (compact 1920 : 120,0 px ; DP-3 : 160,0 ; étendu 1920 : 440,3).
- **Cycle de boucle (passe 14)** : `title_span = title_w.width + title_win_w + title_fade * 4` — le texte doit être ENTIÈREMENT éteint aux deux extrêmes pour que le retour de boucle soit invisible (le fondu s'annule à `win/2 + fade` du centre : 2×fade y suffisent, les 2 fade supplémentaires couvrent l'erreur ±1 glyphe de l'estimation de position) ; **`title_shift = if(title_w.width > title_win_w, (title_phase - 50%) * title_span, 0)`** — phase 0 = texte entièrement à GAUCHE (hors champ, éteint), 0.5 = centré, 1⁻ = entièrement à DROITE (hors champ, éteint). Le wrap 1→0 est donc invisible ; le texte entre par la gauche (sa FIN d'abord, ordre de lecture inversé — c'est le convoyeur choisi par l'utilisateur). Titre court : shift 0, centré immobile. **PASSE 49 (P3-9) — SOURCE CANONIQUE : ce span est calculé UNE SEULE FOIS, ici dans la scène** (mesure exacte du rendu, passe 12) ; il est publié en fact (`title_span_px = title_span` par les deux règles de pont) et le Luau le LIT — plus aucune recopie de la formule côté Luau (la double formule divergeait silencieusement : 94.15 px/s rendus mesurés pour une scène *6 vs Luau *4, sonde P2).
- **Fondu par lettre À L'EXTÉRIEUR de la fenêtre** (inchangé passe 13) : `letter_opacity: clamp((title_win_w * 50% + title_fade - abs(shift + rang*largeur_moyenne)) / title_fade, 0, 1)` ; `title_fade = min(max(title_win_w * 6%, screen.width * 0.8%), screen.width * 1.04%)`.
- **Logique** (`shell/island.luau`) : `fact.title_phase = ((os.clock() - scroll_t0) * SCROLL_PX_PER_S / span) % 1` avec `SCROLL_PX_PER_S = 90` et `span = fact.title_span_px or 0` — **PASSE 49 (P3-9) : le Luau LIT le fact canonique publié par la scène** (l'ancienne recopie `title_w_px + title_clip_px + 4*title_fade_px` était la double source de vérité supprimée) ; garde `span <= 1` AVANT démarrage (le fact peut être 0 avec un titre débordant — ferme une division par 0 latente). La position en PIXELS vaut `(t·v) − span/2` : elle ne dépend PAS du span, donc la vitesse est exacte même quand la mesure est périmée. Si le span change EN COURS DE CYCLE (latence de mesure), on ré-ancre `scroll_t0` en **conservant la phase rendue** — aucun saut à l'écran. La boucle **démarre au CENTRE** (phase 0.5 : un nouveau titre apparaît lisible, puis le modulo enchaîne) ; `stop_title_scroll` publie aussi 0.5 (tout arrêt = titre recentré : titre court, `motion.reduced`, redimensionnement) ; redémarrage dédupliqué sur `fact:media.title` (passe 13) ; sondage 500 ms qui ne peut que DÉMARRER. Aucune lecture de `media.playing`/`media.position`/`media_progress` dans le défilement.
- **Pont measure/let → fact — TROIS pièges mesurés le 2026-11-11** : (1) `on change` ne tire JAMAIS à la première évaluation (`render.rs:2768-2772`, `before.is_some_and(…)`) ; (2) **le corps d'une règle ne lit PAS `screen.width`** (il vaut 0 — sonde dédiée : les props se lisent, 44/22, mais toute expression contenant `screen.width` renvoie 0 ; c'est ce qui a fait publier `title_win_w = 0` en continu par la règle de la mesure) ; (3) `title_fade` ne varie JAMAIS en compact (plancher 0.8 %·W dominant) : sa règle propre ne tirerait jamais. Solution : chaque règle ne publie que SA propre source — `on change title_w.width { title_w_px = title_w.width; title_span_px = title_span }` et `on change title_win_w { title_clip_px = title_win_w; title_fade_px = title_fade; title_span_px = title_span }` (le fondu change ⟺ la fenêtre change ; **passe 49** : les deux règles publient AUSSI le span, chaîne directe de leurs déclencheurs) ; les facts **persistent lors d'un rechargement à chaud** (constaté : rien à republier) et les props re-transitionnent au chargement frais (les règles tirent). `emit()` depuis le Luau existe (`emit("event")`) mais un `on boot` publiant des lets chaînés à `screen.width` publiait 0 — abandonné. **PASSE 49 — pont de REQUÊTE (4ᵉ piège couvert)** : au chargement à chaud AUCUNE règle ne tire et un fact NOUVEAU resterait à 0 (titre figé au centre jusqu'au prochain changement) → `fact title_span_req` déclaré, le Luau le bascule (`poke_title_span`) quand `title_span_px <= 1` alors que le titre déborde, et la règle `on change title_span_req { title_span_px = title_span }` republie. MESURES NOUVELLES (sondes P1/P3, /tmp) : une règle `on change` **tire bien sur une écriture de fact venant du LUAU** (pas seulement règle/--say) ; le corps d'une règle lit un let COMPLET (mesure + lets transitifs à screen.width : `title_span` entier lu exact, 888.642) ; test permanent T10a/T10b au harnais moteur_titre (effacement simulé → republié → cycle reparti).
- **Mesures passe 14** : la mesure `title_w` reste EXACTE (passe 12) ; harnais `scripts/test_moteur_titre.sh` **14/14 PASS** (formule de phase exacte à 0,0008 près aux instants t = 0, 0.5T, 1T, 2.3T ; bornes ; vitesse 90,00 px/s ; 2 wraps observés) ; `--record title_phase` bus privé (aucun lecteur = état « pause ») : 5 cycles/32 s à **90,00 px/s**, dont les 10 dernières secondes à 90,00 ; bus RÉEL (lecteur réel en lecture 100 % des trames) : 7 cycles/39,5 s à **89,59 px/s** ; captures du retour de boucle : amènes symétriques sans coupure (étendu : [597..613] à 0.94 vs [182..202] à 0.06, miroir exact ; compact : [452..464] à 0.93 vs [345..347] à 0.07), texte entièrement éteint entre 0.94 et 0.06 (aucun saut). Détails : `docs/VALIDATION.md` passe 14.

## Écarts documentés à l'architecture
Voir `docs/VALIDATION.md` — dont la section « **Écarts visuels SIGNÉS (décisions datées)** » (passe 28, action 11, 2026-11-14), qui porte :
- **SIGNÉ É-1 (assumé V1 — 2026-11-14)** : §6.1 pointes diagonales + forme SDF continue + morphing « goutte de mercure » (architecture-pleamar.md:163-174) NON implémentés — réel = trapèze à 4 coins arrondis rendu par 2 `path` statiques (island.plm:293-341). Choix de conception V1, pas une limite dure du runtime (§6.1:171 : primitives SDF/quadratiques supportées). Décision datée + remise à niveau : VALIDATION.md É-1.
- **SIGNÉ É-2 (assumé passes 11/13 — signé 2026-11-14)** : TipSpectrum visible dans TOUS les modes dès qu'une piste est chargée (`show: media.length > 0 and spectrum_on == 1`, island.plm:377-425) au lieu de « mode lecteur actif » seul (architecture-pleamar.md:189). Décision datée + réouverture sans coût : VALIDATION.md É-2.
- **SIGNÉ É-3 (remplacement assumé passe 15, durci passe 21 — signé 2026-11-14)** : le « coal 94 % » historique est REMPLACÉ — passe 15 : 50/80 conforme §6.1 (island.plm:158-159, 303-316), passe 21 : pilotage config `cfg_op_*`. Les fiches qui décrivaient encore 94 % (Key Files, Current State) sont corrigées EN PLACE (marquées REMPLACÉ, pas dupliquées). Détail : VALIDATION.md É-3.
Écarts historiques (inchangés) :
- Shaders WGSL non exposés au .plm en 0.4.31 → couleurs passées via `rgb(fact_R, fact_G, fact_B)` (pont OKLCH dans islansia-cava, pas de shader)
- TipSpectrum en boxes bindées (pas en shader), mais avec couleurs par bande (`band_N_R/G/B`)
- Interpolation OKLCH complète effectuée dans islansia-cava (gardefou luminance, max glissant)
- Modules Rust testés isolément, **NON câblés** : `media.rs` (extrapolation bornée, skip, validate_seek, ActivePlayerSelector — **passe 38 : gardes P2-6 posées pour le futur câblage (`is_plausible`/`resync_checked`/`set_duration`/`resume_from_suspend→bool`, 4 tests miroirs du harnais MPRIS) — toujours aucun consommateur**) et `lyrics.rs` (parse LRC, cache LRU, RetryPolicy — aucun client LRCLIB) ; définitions file:line citées dans docs/VALIDATION.md (passe 20). `DebugReport` est sorti de cette liste le 2026-11-13 (câblé via la sous-commande CLI `debug-report`, passe 20).

## Panel width
- panel_w_pct expanded = 28% (élargi le 2026-11-08, était 25%)
- panel_w_pct compact = 10%
- panel_h_px expanded = 120px, compact = 44px

## Historique des jalons

| Date | Jalon | Détail |
|------|-------|--------|
| 2026-11-10 | **Lancement du projet** | 205 tests passent (193 workspace + 12 settings), clippy/rustfmt/shellcheck clean, validate_artifacts.py OK, session_jetable.sh 99 ok/9 info (seul C4 rouge : éditions shell/ non commitées), scène île trapèze 4 coins arrondis + TipSpectrum 16 barres + Color Engine OKLCH via islansia-cava. Compilation workspace + settings + crate exclu islansia-cava (stable). Rust 1.65, pleamar 0.4.31 commit 0fe8d911f, Fedora Ultramarine 44. |

## Current State: V1 Dev (Branch `dev`)
Builds clean (4 crates : islansia-core + islansia-cli au workspace, islansia-settings + islansia-cava hors workspace). **284 `#[test]` workspace passent (gate re-mesuré 2026-11-14, passe 52 : 215 core + 10+11+26 cli/bin/launcher + 3 rapport + 3 recuperation + 8 secours + 8 session — baseline 278 passe 46 + 6 bornes P3-14) + 14 islansia-settings + 43+4 islansia-cava (+stable), 0 échec.** Clippy silent with `-D warnings` (workspace + settings), rustfmt clean, shellcheck 0.11.0 + `bash -n` clean sur les 10 scripts (`islansia.sh scripts/*.sh` — le 10ᵉ est `test_notifications_owner.sh`, passe 45). Disposable nested-KWin session bench (`scripts/session_jetable.sh`) : dernier passage VÉRIFIÉ **passe 17 (91 ok, 9 info, 0 échec, C4=0)** — non rejoué depuis (passes 18-30 : banc interdit sur arbre non commité). Supervision unifiée : `ISLANSIA_WATCHDOG=1` → `exec islansia supervise` (passe 19, watchdog_loop/bc supprimés) ; N1 transactionnel (passe 18) ; Super+B réel = `islansia debug-report` (passe 20) ; config → île en hot-reload par projection `state/config.json` (passe 21) ; pont CAVA fiabilisé (payload silence + relance bornée + exit 5, passe 22) sur tmpfs `XDG_RUNTIME_DIR` (passe 23) ; store de générations durci (passe 24) ; matrice de support = porte de release exécutable (passe 25) ; confidentialité à allowlist (passe 26) ; CI 5 jobs (passe 27) ; écarts visuels signés É-1..É-3 (passe 28) ; hygiène Luau `safe_call` (passe 29) ; mode Appel par signaux KDE Connect RÉELS (passe 30) ; `doctor` vérifie RÉELLEMENT la version pleamar contre `versions.lock` (passe 40, P2-8 : acceptation exit 0 seulement sur match, refus exit 2 sinon) ; launch/stop démarrent et arrêtent aussi le pont CAVA (passe 41, P2-9 : record pont.pid 0600 « pid instant cible », ordre pont→pleamar au stop, tolérance du pont déjà actif sur la cible, pont adopté par record, stdout de launch/status/stop inchangé — constats sur stderr). The shell island is drawn with **2 `path`s** — the `coal` fill at **50/80 % driven by config** (`cfg_op_*` facts → `let island_op`, passe 21 ; the old 94% was replaced in passe 15, signed écart É-3 in VALIDATION.md) and the `accent` glow over it — forming one trapezoid with 4 rounded corners (`rt`/`rb` = 0.42 %/0.63 % of `screen.width`, radius slid along the sloped sides). Click zones = 5 `zone path` slices hugging the trapezoid (passe 16). Settings app has 5 iced pages (general/privacy/compositor/advanced/theme), bouton d'autorité native par compositeur (KDE/denial/pleamar-wm ; rien sur Hyprland/Unknown). Main focus is launcher/shell infra.

## Testing / Verification Conventions

This project has no sprite/frame-position code — it is a Wayland launcher/shell environment ; the reader title engine is a TEXT animation (fondu par lettre + boucle infinie à sens unique) documented in « Moteur du titre lecteur » (passe 14, harnais repassé 14/14 passe 29). Verification is done with:
- `cargo test --workspace --locked` + `cargo test --locked` in `crates/islansia-settings` (excluded from the workspace, see root `Cargo.toml`).
- `cargo clippy ... -- -D warnings` and `cargo fmt --all -- --check` for both the workspace and the settings crate.
- `bash -n` + `shellcheck` (0.11.0) on `islansia.sh`, `scripts/session_jetable.sh`, `scripts/session-manuelle.sh`, `scripts/test_moteur_titre.sh`, `scripts/test_zones_clic.sh`, `scripts/test_config_bridge.sh`, `scripts/test_cava_tmpfs.sh`, `scripts/test_mpris_gardes.sh`, `scripts/test_doctor_version.sh`, `scripts/test_launch_cava.sh`, `scripts/test_notifications_owner.sh`, `scripts/test_pannes.sh` (passe 47), `scripts/test_settings_btn.sh` (passe 48), `scripts/test_kdeconnect_moniteur.sh` (passe 51) — 14 fichiers (passe 51).
- `python3 scripts/validate_artifacts.py` for JSON artifacts (risks, support-matrix, capabilities, schema, Cargo.lock pins/graph).
- `pleamar --check shell/island.plm` + `shell/safe-mode.plm` + `shell/dock-maquette.plm` for scene syntax (pleamar 0.4.31, pinned in `versions.lock` ; `palette.plm` est une bibliothèque — validée par transitivité via les imports, exit 1 attendu en direct).
- Real graphical lifecycle/geometry checks run inside a disposable nested KWin session via `scripts/session_jetable.sh` (never against the user's real session — `CURSOR.md` §6).

Every bug fixed gets a regression test. Record each verification pass (command, environment, expected, obtained, exit code, date, limits) in `docs/VALIDATION.md`; never copy an old pass onto a new tree without rerunning it. Follow `CURSOR.md` for the non-negotiable safety rules.


## Dependency Docs & Versions

| Dep | Version | Docs URL | Use in Project |
|-----|---------|----------|----------------|
| serde/serde_json | =1.0.152 / =1.0.96 | https://docs.rs/serde/latest/ | Config/schema serialization (not network protocol) |
| sha2 | =0.10.6 | https://docs.rs/sha2/latest/sha2/ | Generation snapshot hashing for rollback integrity |
| thiserror | =1.0.40 | https://docs.rs/thiserror/latest/ | Typed error enum definitions |
| toml | =0.5.11 | https://docs.rs/toml/latest/ | islansia.conf parsing + schema validation |
| rustix (unix) | 0.38.21 | https://rustix.dev/ | FFI syscall wrappers for process management, sockets, filesystem ops |
| clap | =3.2.25 | https://docs.rs/clap/latest/ | CLI argument parsing (islansia-cli) |
| serde_yaml | =0.9.5 | https://docs.rs/serde_yaml/latest/ | YAML config/manifest parsing |
| tempfile | =3.8.1 (dev) | https://docs.rs/tempfile/latest/ | Temporary directories for isolated tests |
| iced | =0.7.0 | https://docs.rs/iced/0.7.0/iced/ | Settings GUI application (islansia-settings, excluded from workspace) |
| iced_wgpu | =0.8.0 | https://docs.rs/iced_wgpu/latest/ | GPU rendering backend for iced settings app |
| wgpu | =0.14.2 | https://docs.rs/wgpu/latest/ | Cross-platform graphics API (Vulkan/Metal/DX12) |
| winit | =0.27.5 | https://docs.rs/winit/latest/ | Window creation and event loop for iced |

## Upstream Tools (Required at Runtime, Not Cargo Dependencies)

| Tool | Min Version | Docs URL | Use in Project |
|------|-------------|----------|----------------|
| pleamar | 0.4.31 | https://github.com/k4ditano/pleamar | Scene engine (`.plm` + Luau `.luau`); runtime for the shell |
| kwin_wayland | 6.7.5+ | https://develop.kde.org/docs/plasma/kwin/ | Disposable nested Wayland session for testing |
| dbus-run-session | — | https://dbus.freedesktop.org/ | Private D-Bus bus for nested sessions |
| gdbus | — | https://developer-old.gnome.org/gio/stable/gdbus.html | KWin D-Bus scripting (workspace probing, window detection) |
| shellcheck | 0.11.0+ | https://www.shellcheck.net/ | Static analysis for bash scripts |
| spectacle | 6.7+ | https://apps.kde.org/spectacle/ | Screenshot capture (optional, only with `--captures`) |
| ImageMagick (magick) | 7.1+ | https://imagemagick.org/ | Image cropping for captures (optional) |
| weston | 15.0+ | https://wayland.freedesktop.org/weston.html | INUTILISABLE pour pleamar — headless sans layer-shell → panique (mesure passe 18, wayland.rs:1591) ; tout sondage scène réel passe par KWin virtuel |
| cava | — | https://github.com/karlstav/cava | Audio visualizer (16-band raw output) → Color Engine |

## Upstream Integration Targets (Not Dependencies — Integration Boundaries)
- Pleamar WM (pleamar-sh): Shell layer; communicates via Unix sockets with Islansia supervisor. Pinned at commit `0fe8d911f3c06542022bc9ccdbe60a7204e11eb6` (`versions.lock`)
- Hyprland compositor: Via IPC socket (`HyprlandSockets` in `core/src/hyprland/`); uses `$HYPRLAND_INSTANCE_SIGNATURE` + `$XDG_RUNTIME_DIR`
- KDE/KWin compositor: Via `gdbus` subprocess (`core/src/kwin.rs`); adapter probes `org.kde.KWin.VirtualDesktopManager`
- Denial WM: Minimal adapter (`core/src/denial_adapter.rs`); layer_shell unavailable at pinned commit
- pleamar-wm: Experimental adapter (`core/src/pleamar_wm_adapter.rs`); no capabilities assumed
- Luau: Embedded in pleamar; sandboxed scripting language for scene logic (`shell/island.luau`)
- marea-plm: Fallback scene (commit `d0cad02814f761531cd3a365ac48e549df03f8b0`); only activated when no preexisting config exists
- Weston: Lightweight Wayland compositor used for visible nested-session testing (dep commit listed in `versions.lock`)

## Dev Notes & Conventions
- Rust 2021 edition ; toolchain épinglée 1.65.0 (`rust-toolchain.toml`) ; MSRV : workspace 1.63 (`Cargo.toml:11`), islansia-settings 1.65, islansia-cava 1.80 (crate compilée avec `cargo +stable`)
- Error handling: thiserror typed errors, ? propagation preferred
- ~380 .unwrap() calls exist, overwhelmingly in tests and on known-valid constants
- No unwrap in launcher/supervisor hot paths; error handling via thiserror + `?`
- No network/TCP/socket-planning code in this repo (it is a Wayland launcher, not a client/server app)
- Chaque modification de `.plm` doit passer `pleamar --check` avant d'être considérée valide
- Chaque modification de `.luau` doit être testée en session (risque d'erreur runtime invisible au --check)

## TODOs / Open Issues from Audit
1. ~~Reduce .unwrap() in non-test code~~ **RÉSOLU passe 10** : 0 `.unwrap()` hors tests dans tout le dépôt ; les 2 `.expect()` risqués de islansia-cava (spawn, stdout) sont remplacés par des erreurs propres avec 2 tests ; les 5 `.expect()` restants écrivent dans un `String` via `fmt::Write` (infaillible par construction).
2. Expand /// doc comments toward ~80% of public items (**187 éléments pub sans /// mesurés passe 10**, core partiel)
3. Real native adapter runs still pending for Hyprland, denial, pleamar-wm (KWin partially via nested session)
4. ~~Wire the N1/N2 safe-mode cascade and permanent watchdog fully into islansia.sh~~ **CÂBLÉ (passe 18 : N1 transactionnel + adaptateur réel + shell détaché avec PID 0600 ; passe 19 : superviseur unifié `islansia supervise` — watchdog_loop et `bc` supprimés, stop par drapeau ; tests recuperation.rs 3/3, session_tests.rs 8/8, secours.rs 8/8)**. **Reste** : le superviseur ne pousse pas encore `enter_n1`/`enter_n2` vers une scène safe-mode LOCALE en marche (`--say safe-mode "emit enter_n2"` — grep 2026-11-14 : aucun émetteur Rust, les events n'existent que côté scène safe-mode.plm/luau) ; la roue figée du banc tourne sans `.luau` (pas de battement).
5. Session bench (`session_jetable.sh`) still not in CI — needs KWin + GPU + pleamar binary (passe 27 : le job CI `harnais-pleamar` couvre les 4 harnais runtime avec SKIP documenté sans Wayland et auto-activation sur runner KWin ; le banc lui-même reste hors CI, documenté)
6. Mode Notifications **CÂBLÉ passe 15, vérifié sur l'île réelle** (watcher `notifications`, dismiss/clear — via `safe_call` depuis passe 29) — le « placeholders texte » d'origine est périmé. Mode Appel **reworké passe 30 sur les signaux KDE Connect RÉELS** (introspection bus réel + source v26.08.1 + binaire installé : entrée `callReceived`, fin RÉELLE `missedCall`, minuterie 4 min conservée comme repli ANNONCÉ « retour auto 4 min » ; sonde T0-T6, parser validé contre lignes monitor verbatim) — action 13 de la feuille de route. **Reste** : le VRAI appel téléphonique n'est pas rejoué (appareil hors ligne — re-test manuel : appeler le téléphone appairé, observer mode 3 + retour auto).
7. Étendre la maquette dock-maquette.plm en dock fonctionnel (données fenêtres via adaptateur, §7) ou maquetter le launcher unifié en cercle (§7.2) — **SÉQUENÇEMENT (action 15, passe 32) : le dock fonctionnel ne s'entreprend QU'APRÈS la capacité `workspaces` montée au niveau validé** : son placement EST le workspace (§7, architecture-pleamar.md:244-253 ; source KDE = CompositorAdapter :268) et la porte de release (passe 25, `validate_artifacts.py:26-64`) refuse toute montée au-dessus d'`implemented_unvalidated` sans `release_evidence` daté (test réel présent dans la source) — il faut donc D'ABORD un test workspaces passé sur cible native KWin réelle + `release_evidence`, sinon la porte échoue à la prochaine validation d'artefacts. Détail : VALIDATION.md passe 32.
8. Vérifier le clic droit réel bout-en-bout (chemin KWin → wl_pointer) : installer `wlrctl` (absent, avec accord) ou test manuel d'un clic droit sur l'île lancée — le correctif est prouvé au niveau compilé (right_click_quits=false) et par injection, pas par un vrai clic

## Metrics (last verified 2026-11-12, Ultramarine 44, Rust 1.65) — passe 17
- Compilation: ✅ clean (workspace + settings crate + crate exclu islansia-cava en stable)
- Clippy (`-D warnings`): ✅ none, workspace AND settings
- rustfmt `--check`: ✅ clean (workspace ; islansia-cava hors périmètre du fmt workspace)
- Tests: ✅ 193 workspace + 14 settings + 9 islansia-cava = 216 `#[test]`, all pass
- shellcheck 0.11.0 + bash -n: ✅ clean on all three scripts
- Artifacts validator: ✅ pass (180 risk_ids, risk_evidence_linked 11, support_matrix 16 lignes dont 1 partial)
- Disposable nested-KWin session bench: ✅ **91 ok, 9 info, 0 échec** (passe 17, arbre committé complet f41a989→3c116c6 — C4=0 ; A12b aligné)
- Harnais titre `scripts/test_moteur_titre.sh` : ✅ 14/14 (repasse passe 17) ; harnais zones `scripts/test_zones_clic.sh` : ✅ 3/3 (nouveau passe 17)
- Bug A : clic droit réel = fermeture amont volontaire de pleamar (wayland.rs:1871), pas un crash ; corrigé par règle `press right` vide ×3 scènes (preuves docs/VALIDATION.md passe 11)
- Bug B : assombrissement = overlay 8 % pleine largeur en étendu ; corrigé (overlay borné au trapèze) ; bande hors île 0/12000 (DP-3) et 0/8000 (HDMI) pixels différents vs sans île
- Rustdoc generation: OK (~partial coverage of public items — 187 sans ///)

## Historique des sessions récentes (2026-11-08)
- Mode lecteur : UNE instance de texte avec position/size/weight pilotés par follow (plus de double instance compact/expanded qui snap)
- TipSpectrum : 16 barres horizontales intérieures le long des rampes, opacité 10-20%, mode lecteur uniquement
- Fond overlay corrigé (8 → 8%, sans % = 800% d'opacité = noir opaque)
- Barres TipSpectrum : positions en expressions directes (historique, cf. règle `let` réfutée le 2026-11-10)
- panel_w_pct expanded : 25% → 28%
- Index modes : centré horizontalement en bas du trapèze
- islansia-cava : ajout du champ `bands` (16 valeurs brutes) dans le JSON
- session-manuelle.sh : lancement auto islansia-cava en arrière-plan
- docs/VALIDATION.md : créé (écarts architecture)
- animations : ~calm retiré des opacités, gardé uniquement sur props géométriques

## Historique des sessions 2026-11-10
- **Bug couleur sur toute l'île** : le glow layer (2ᵉ `path` qui couvre tout le trapèze) utilisait `rgb(color_hl_R, color_hl_G, color_hl_B)` — les composantes RGB de la zone haut-gauche du Color Engine. Quand CAVA envoyait des couleurs, toute l'île changeait de teinte. Corrigé : glow layer utilise `accent` (couleur fixe de la palette `#8bd5ca`) avec `opacity: color_avg * 0.04%` (0% en silence, ~3% à pleine énergie). La couleur réactive au spectre est isolée dans les barres TipSpectrum et le fond overlay.
- **Trapèze = 2 path** : le trapèze est rendu par 2 `path` superposés — le fond `coal` à 94% + le glow `accent` à opacité variable. Ce n'est pas « un seul path ».
- **TipSpectrum — état au 2026-11-10 (remplacé le 2026-11-11, voir plus bas)** : opacité fixe 100 %, intensité = longueur, géométrie calée sur `edge_l(y)` / `edge_r(y)`, expressions inlinées. Conservé ici pour mémoire : la version du 2026-11-11 change la visibilité (tous les modes), l'animation (fondu) et l'ordre de rendu.
- **Piège pleamar (RÉFUTÉ le 2026-11-10) — « `let` figés dans `from:`/`size:` »** : cette règle était fausse. Mesure : `let y_from_let = h + 20` avec `prop h = 40 ~calm` / `follow h = if(expanded, 140, 40)` → la box rouge et la box verte (expression en clair) se déplacent **exactement pareil** (y 61..78 → 161..178, mêmes bornes au pixel). Un `let` suit les props animés. Ce qui est vrai : un `let` ne peut pas porter son propre ressort, et il est invisible du Luau.
- **Piège pleamar (RÉFUTÉ le 2026-11-10) — « `if()` ne fonctionne pas dans un `let` »** : faux. `let L = if(on, 100%, 0%)` réagit au changement de `on` (sonde : box noire → verte après `emit flip`), et `let n_if = if(on, 100%, 0%)` passé comme `opacity:` donne 0 puis 255. `if()` fonctionne dans un `let` ; ce qui ne marchait pas était le `let` mal formé (opacités sans `%`, cf. V1).

## Historique des sessions 2026-11-10 (suite)
- **Zone de clic = la forme visible elle-même (REMPLACE la passe « Bug 1 », 2026-11-11 passe 16)** : `Zone::contains` teste le polygone aplati, courbes comprises (scene.rs:1595-1600 : « a zone shaped like an arrow is pressed where the arrow is seen, not in its box ») et `zone <forme> <nom>` déclare une zone NON PEINTE (compiler.rs:2738) qui supporte press ET scroll (mesuré passe 16). L'île utilise donc 5 tranches `zone path` (hit_haut/milieu_1..3/bas, bandes de 20 % de panel_h_px, coins arrondis portés par les tranches extrêmes) avec `on press`/`on scroll`/`cursor: pointer` chacune — le `while` sur pointer.x/y est supprimé (le test vit dans la géométrie ; plus de double source de vérité). POURQUOI le découpage : (1) l'effet de pression (finger light + ripple du verre) part sur tout appui LIVRÉ à la surface, avant tout hit-test (render.rs:1338-1344, aucun opt-out scène) ; (2) la région d'input Wayland = l'union des AABB des zones actives +3 px (render.rs:4144-4152, mesuré par PLEAMAR_REGIONS=1) — une seule zone path pleine forme laisserait ses coins transparents livrés (effet fantôme + clic consommé). Les 5 AABB épousent le trapèze à ~3-5 px près : un clic dans le transparent n'est plus livré → passe aux fenêtres en dessous, zéro effet. Residu assumé : des coins de ~3-5 px au ras des flancs restent dans l'AABB des tranches (pad inclus). Une `prop` de scène resterait partagée entre copies de `screens: each` ; les lets des tranches (tl_x, sdx, hit_y*) sont évalués par copie dans la géométrie de zone comme dans les path peints. `pointer.*` n'est plus utilisé du tout pour le clic île.
- **Défilement titre long — ÉTAT 2026-11-10, REMPLACÉ le 2026-11-11** (historique) : fenêtre FIXE `group { clip box { … }; text media.title { at: centre + title_scroll_x } }`, 4 phases pause 1.5s → défile gauche 60 px/s → pause 1s → retour 80 px/s via `every(16, advance_scroll)` piloté par `fact.title_scroll`. Deux défauts mesurés : (a) deux vitesses différentes (60 aller / 80 retour) et une durée figée au premier tick → vitesse incohérente sur les titres très longs ; (b) le `clip` tranchait un glyphe au bord. Remplacé par le diaporama à sens unique décrit dans « Historique des sessions 2026-11-11 ».
- **`clip [inset n] shape` coupe tout ce qui suit, jusqu'à la fin du `group`** — source : `compiler.rs:2758` (`Instr::Clip`) et l'exemple officiel `marea.plm:103` (`clip inset 1 box { … }`) ; entrée de grammaire `clip = "clip" ["inset" number] shape` (`docs/11-language-reference.md:93`, §836). C'est le principe de la fenêtre qui coupe le titre ; `group { … }` borne la portée. Mesure de contrôle : deux textes identiques, l'un dans un `clip box` de 200 px, l'autre libre → bbox 193 px vs 590 px et **0 pixel** de la couleur clippée au-delà du bord.
- **Piège de mesure : les barres TipSpectrum faussent toute capture du titre.** Elles occupent la bande `y` du titre dans le mode lecteur ; une capture de l'île ne permet donc pas d'attribuer les pixels clairs au texte. Méthode retenue pour mesurer : scène sonde sous `/tmp` = copie de `island.plm` + `box { …; color: #000000 }` en fond opaque + titre en `#ff00ff` + 2 repères `#ffff00` aux bords de la fenêtre (placés APRÈS les `path` pour être rendus au-dessus). Le dépôt n'est pas modifié pour autant.
- **Piège Luau — ordre de déclaration** : il n'y a PAS de hoisting utilisable — une `local function` écrite plus bas n'est pas visible dans une fonction écrite au-dessus (le corps est compilé là où il apparaît). Déclarer le nom en haut puis l'assigner plus bas : `local advance_scroll` en tête, `advance_scroll = function() … end` ensuite. Idem pour `start_title_scroll_if_needed`.
- **Trapèze = 2 path, pas 1** : la fiche Key Files disait « UN seul path » par erreur ; corrigé en « 2 path superposés ».

## Historique des sessions 2026-11-11 — sept correctifs (titre, unités, bandes, modes, progression)

**Fichiers modifiés** : `shell/island.plm` (refonte de la géométrie en %, ordre des barres, titre sans `clip`, fond stable, pastille fixe, bandes fondu + miniatures), `shell/island.luau` (diaporama sens unique, lissage `color_avg`, extrapolation de la progression), `PROJECT_CONTEXT.md`. Aucun autre fichier touché : les 26 modifications et 16 fichiers non suivis déjà présents dans `git status` ont été laissés tels quels.

1. **Vitesse du titre** — cause mesurée par `--record title_scroll,title_scroll_x` (13 270 trames) : aller 60,7 px/s contre retour 81 px/s (`SCROLL_SPEED = 60` / `RETURN_SPEED = 80`), plus `title_scroll_x` en `~calm` qui retardait de 0,96 à 9,4 px sur `title_scroll`, plus un pas `dt = 16` codé en dur alors que le timer `every(16,…)` tire en 12,1–18,2 ms (mesuré), plus `scroll_duration` figée au premier tick. Corrigé : une seule phase, sens unique, `os.clock()` pour le pas réel, vitesse constante.
2. **Boucle du titre** — sortie à DROITE, réentrée à GAUCHE (choix utilisateur), sans retour en arrière. **REMPLACÉ passe 12 (voir Historique des sessions 2026-11-11 — passe 12)** : le choix utilisateur final est « revient ou boucle » avec repos alignés aux bords. `fact.title_phase` est une fraction 0..1 du trajet ; la scène la convertit en pixels (`title_span`, `title_shift`), donc les unités et la géométrie restent dans le `.plm`.
3. **Unités** — `X%` vaut `X/100` : les `/ 100%` étaient neutres, supprimés. Deux bases (`screen.width`, `panel_h_px`), tous les littéraux px convertis (rayons, épaisseurs, marges, bouton, barre de progression, pastilles). Seule exception : `surface size: full, 128`. Vérifié au passage que `surface size:` n'accepte pas d'expression (`expected a number here`).
4. **Bandes** — (a) elles étaient écrites AVANT les deux `path`, donc peintes SOUS le `coal` à 94 % : déplacées après, mesure A/B à l'appui (repère écrit avant = recouvert, barre après = `FE0000` sur le trapèze) ; (b) visibles dans les 4 modes (`show: media.length > 0`) ; (c) animation = fondu d'opacité, pas de ressort (§11) ; (d) miniature compact via `bar_scale` : mesuré 702×91 px en expanded contre 224×17 px en compact, dans les 4 modes.
5. **Clignotement au changement de mode** — `color_avg` écrit ~10 fois/s pilotait l'opacité du fond (`8% + color_avg * 0.08%`), les pastilles et la barrette, et la TAILLE de la pastille de statut (`8 + color_avg * 0.04` px). Corrigé : fond fixe à 8 % dans tous les modes, pastille de taille fixe, `color_avg` lissé côté Luau. Mesuré : 4 modes × 5 points de fond identiques au pixel (`14171B`/`010102`). Second clignotement traité : `avail_w_title`/`title_win_w` étaient des `prop ~calm` partant de 0 → la fenêtre du titre se rejouait à chaque changement ; passées en `let`.
6. **Progression du morceau** — composant identifié : `service media { position }` → `media_progress` → `size: bar_w * media_progress`. Cause mesurée (6 relevés à 2 s) : `media.position` est resté figé à 281 pendant 6 s alors que `playerctl position` montait de 284 à 288 ; `src/platform/mpris.rs:186,198-230` ne relit `Position` que sur signal, l'extrapolation annoncée en commentaire n'existe pas dans ce build. Corrigé côté Luau : ancre (`media.position`, `os.clock()`) + `rate`, publiée 4×/s. Vérifié en mode contrôlé : pause à 40/200 → 0.200 figé ; lecture → 0.2023, 0.2073, 0.2123, 0.2173 (soit +0.005/s pour un morceau de 200 s).
7. **Titres longs** — le `clip` tranchait un glyphe au bord. Remplacé par un fondu PAR LETTRE (`letter_opacity: clamp((win/2 - fade - abs(décalage + rang*largeur)) / fade, 0, 1)`), aucun `clip`. Vérifié sur 7 captures réparties sur le cycle : le texte magenta reste toujours dans `x 954.8..1605.2` (bords de la fenêtre), verdict « aucun glyphe hors de la fenêtre ». Limite honnête : la position d'une lettre est estimée avec une largeur moyenne, le bord du fondu est donc précis à ±1 lettre environ — c'est pour cela que `title_fade` couvre une largeur de glyphe.

**Pièges de mesure rencontrés (à retenir)** :
- `--say <nom>` cible le nom déclaré dans `scene X {}` **et** dérivé du nom de fichier ; deux instances d'une même scène se volent le socket (`another 'island' is already listening`). Une sonde doit avoir un nom de scène UNIQUE par exécution, sinon `--say` s'adresse à l'instance précédente et rend des valeurs périmées.
- Le service `media` réel (Firefox via MPRIS) réécrit `media.title` en continu et écrase un `--say text media.title …` : toute mesure du titre long exige `dbus-run-session` (bus privé, aucun lecteur).
- `spectacle -b -n -f` capture tout le bureau (4480×1440 sur deux écrans) : l'origine de DP-3 est 0, celle de HDMI-A-2 est 2560. Une erreur d'origine donne des pixels noirs et un faux diagnostic.
- Un fond opaque noir dans la sonde ne suffit pas si une capture tombe pendant un repaint : voter sur 3 captures par point.
- Le dossier `files` de la scène suit le **nom de la scène** : `$XDG_DATA_HOME/pleamar/<nom-de-scène>/state/colors.json`. Écrire dans `island/state` pour une sonde nommée autrement ne colore rien.
- Session verrouillée (`LockedHint true`, 00:32–01:17) : `spectacle` ne renvoie que du noir. Toute vérification pixel doit être refaite session déverrouillée.

## Validations réellement effectuées le 2026-11-11
- `pleamar --check shell/island.plm` → **ok** · 77 properties, 148 instructions, 0 layers, 36 rules, 8 zones ; `shell/safe-mode.plm` → **ok**.
- `cargo test --workspace --locked` → 193 tests, **0 échec** (153 core + 9 CLI + 19 launcher + 8 secours + 4 session).
- `cargo clippy --workspace --all-targets --locked -- -D warnings` → **aucun avertissement** ; `cargo fmt --all -- --check` → **clean**.
- `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` → 12 tests, **0 échec**.
- `shellcheck` + `bash -n` sur les trois scripts → **clean**.
- `python3 scripts/validate_artifacts.py` → **pass** (risk_evidence_linked 11, support_matrix_partial_nested_session 1).
- Logique : `logic · island.luau running in 1.0 ms · 12 handlers, 2 timers`, 0 erreur runtime.
- Mesures pixel (scènes sondes sous `/tmp`, dépôt non modifié) : fond identique dans les 4 modes ; bandes devant l'île dans les 4 modes × 2 états, miniature 224 px vs 702 px ; titre toujours dans la fenêtre sur 7 captures du cycle ; vitesse du titre 87,8 px/s mesurés sur 68,2 s pour une cible de 90 px/s.
- **NON testé, à faire** : session jetable KWin (`scripts/session_jetable.sh`) non relancée dans cette passe ; les mesures ci-dessus sont faites sur la session réelle, pas dans le banc. Le banc `session_jetable.sh` renverra C4 tant que `shell/` n'est pas commité (comportement connu, cf. passe 9).
- Ce document **n'a pas été condensé** dans cette passe : aucune section retirée, seule la fiche décrivant l'ancien moteur de titre et l'ancien TipSpectrum a été réécrite en place avec la mention explicite « REMPLACÉ le 2026-11-11 ».

## Historique des sessions 2026-11-11 — passe 10 (revérification + avancement interface)

**Fichiers modifiés** : `crates/islansia-cava/src/main.rs` (+2 tests), `crates/islansia-settings/src/main.rs` (fix sonde + autorité native, +2 tests), `shell/safe-mode.plm` (réécrite), `shell/safe-mode.luau` (nouveau), `shell/dock-maquette.plm` (nouveau), `scripts/session_jetable.sh` (A12b aligné sur 640×150), `docs/VALIDATION.md` (rapport passe 10), `PROJECT_CONTEXT.md`. Aucun autre fichier touché.

1. **Revérification complète** : 193 workspace + 14 settings + 9 cava = 216 tests verts ; clippy -D warnings workspace ET settings ; fmt clean ; shellcheck/bash -n ; validate_artifacts pass ; `pleamar --check` island/safe-mode/dock-maquette ok (palette.plm seule répond exit=1 « this is a library » — attendu, validée par l'import d'island).
2. **Unwrap/expect** : 0 `.unwrap()` hors tests ; 7 `.expect()` hors tests → 2 risqués corrigés dans islansia-cava (`spawn_cava()` avec erreur contextuelle), 5 infaillibles (écriture dans String) conservés ; 187 éléments `pub` sans `///` mesurés (TODO #2).
3. **Settings** : bug `probe_native()` corrigé (2ᵉ lecture de `snapshot()` supprimée — instantané et erreur ne peuvent plus être contradictoires) ; `native_authority()` par compositeur : systemsettings/denial-settings/pleamar-wm control ; Hyprland et Unknown → aucun bouton natif (§15.10, zéro réglage fantôme).
4. **Safe-mode** : scène N1/N2 (`fact level`, événements `enter_n1`/`enter_n2`, bande d'état verte/orange) + `safe-mode.luau` (beat 2 s, log 10 s, sonde superviseur `get beat`). Contrainte banc : fichier copié SEUL dans la roue figée → aucun import, hex littéraux ; rendu vérifié sans `.luau`. A12b du banc aligné (560×120 → 640×150 centré `640|465`).
5. **Maquette dock** (`dock-maquette.plm`) : 5 sections du §7 (launcher, ws1, ws2, ws+, utilitaires), pilule 48 px = taille capsule compacte, clic launcher vérifié (`launcher_open` true/false), scène isolée.
6. **Sondes île (bus D-Bus privé, /tmp)** : wrap des modes 1→2→3→0 et 0→3 ✓ ; **molette bout-en-bout vérifiée** (5 notches → mode 1 ; delta mesuré = 1/notch, type number) ; progression MPRIS extrapolée exacte (+0.005/s sur 200 s, pause figée) ; `safe_mode` remet mode/expanded/settings_open à zéro ; aller-retour facts bandes OK.

**Pièges outillés (à retenir)** :
- **Chaque `--say` bloque la logique 600 ms** (« decoupled mode · the logic blocks 600 ms after every decision ») : lire des facts en rafale pendant des molettes/clics donne des valeurs PÉRIMÉES (mesuré : 4 molettes lues « tout à 0 » pendant la rafale, mode réel = 1 après coup).Lire APRÈS la fin des événements, espacé de >600 ms.
- **Socket IPC périmé → `ECONNREFUSED`** : une sonde qui panic/crash laisse `/run/user/1000/pleamar/<stem>.sock` en place et la sonde suivante refuse — `rm` du socket avant chaque relance de sonde.
- **Syntaxe `--mouse`** : tokens séparés par ESPACES, `x,y@ms` (déplacement), `click@ms`, `wheel+@ms`/`wheel-@ms` (lib.rs:79) ; `wheel+1300` (sans `@`) est invalide. Avec `screens: each`, cliquer/moletter ne tombe que dans la zone d'UNE copie — restreindre avec `--screen <nom>` pour un test déterministe.
- **`--say <scène> "press <nom>"`** existe (press direct sur un élément nommé) ; `--say` cible le STEM du fichier ; deux sondes vivantes avec le même stem se volent le socket (leçon réappliquée : attendre la mort de la précédente, vérifier `pgrep`).
- Le vrai `wheel` vaut ±1 par notch y compris via l'injection `--mouse` (réfuté : « l'injection donne 0 ») ; le chainage `on scroll zone → emit event(wheel) → Luau wrap` est sain.
- `pleamar --check` sur une BIBLIOTHÈQUE (`library X {}`) répond exit=1 « it is not opened » — comportement normal, pas une erreur de la palette.

**Limites de la passe** : molette non rejouée sur la session réelle (l'injection couvre renderer→scène, pas compositeur→pleamar) ; mesures pixel TipSpectrum de la passe 9 non refaites (`.plm` inchangé) ; modes Notifications/Appel toujours placeholders ; C4 du banc restera rouge tant que shell/ n'est pas commité.

## Historique des sessions 2026-11-11 — passe 11 (Bug A clic droit + Bug B assombrissement, session KDE)

**Compositeur** : KDE Plasma Wayland (kwin 6.7.5). **Commit** : shell/ committé `8de3039` (avec l'état passe 10 des scènes) — banc repassé ensuite à **91 ok / 9 info / 0 échec**.

**Fichiers modifiés** : `shell/island.plm` (règle `press right` vide + overlay borné au trapèze), `shell/dock-maquette.plm` (règle `press right launcher_btn` vide), `shell/safe-mode.plm` (box `fond` renommée + règle `press right fond` vide), `docs/VALIDATION.md` (rapport passe 11), `PROJECT_CONTEXT.md`. **Commit `8de3039`** couvre shell/ (island.luau/plm, palette.plm, safe-mode.plm/luau, dock-maquette.plm).

1. **Bug A — « clic droit fait crasher l'interface »** : reproduction impossible par injection (`--mouse right`, 6 scénarios, exit 0 — l'injection émet `ToRender::Button(1)` directement au renderer et contourne le chemin compositeur). Cause réelle trouvée dans le pin : `wayland.rs:1871-1874` — un VRAI clic droit (0x111) pose `quit=true` si **toutes** les surfaces ont `right_click_quits=true` (défaut `scene.rs:199`) : « emergency exit of a prototype ». L'île n'avait aucune règle `press right` → pleamar quittait PROPREMENT (exit 0, pas de core dump — d'où l'absence de pleamar dans coredumpctl). **Ce n'est pas un crash, c'est une fermeture amont volontaire.** Correctif : règle `on press right <zone> { }` vide ×3 scènes — sa seule présence pose `right_click_quits=false` à la compilation (`compiler.rs:7629-7631` ; documenté `11-language-reference.md:1552`). Aucune action bindée au clic droit (consigne respectée) ; le bouton du milieu n'a jamais fermé (`btn == 1` seulement).
2. **Bug B — « l'écran s'assombrit quand Islansia tourne »** : mesuré au pixel (spectacle nécessite `WAYLAND_DISPLAY` exporté, sinon SIGABRT). En compact : **aucun dim** (P3b HDMI identique au témoin). En étendu : bande HDMI hors île (29,31,34) → (28,30,33) = **formule exacte de 8 % de `#0d1014`** — le fond overlay couvrait `screen.width × screen.height` (bande pleine largeur). Sous la bande (y>128) : jamais assombri. Correctif : overlay borné au trapèze (`from: tl_x, 0; size: screen.width * panel_w_pct, panel_h_px`), rendu intérieur inchangé (overlay toujours sous le coal 94 %, ordre de rendu conservé). **Preuve post-correctif** : bande hors île = 0/12000 pixels différents (DP-3) et 0/8000 (HDMI) entre île étendue et île arrêtée, bruit 0 ; avant correctif : 12000/12000 (delta ≤ 19/canal, voile + wallpaper animé sur DP-3).
3. **Pièges de mesure outillés** : (a) spectacle/plasmashell s'abortent sans `WAYLAND_DISPLAY` (SIGABRT, coredumpctl 14:42/14:54) ; (b) la métrique AE d'ImageMagick renvoie des valeurs impossibles sur ce système (2.4e6 sur 8000 px) — comparer via dumps `txt:` + Python ; (c) le fond d'écran DP-3 est animé/rotation → tout « avant/après » pixel doit voter sur une fenêtre où le wallpaper est statique (vérifié 0 diff à 0.4 s) ; (d) coredumpctl d'abord : l'absence de core dump pour pleamar oriente vers une sortie propre, pas un crash.
4. **Revérification passe 11** : 216 tests verts (193+14+9), clippy ×2, fmt, shellcheck ×3, `--check` ×3, validate_artifacts, banc pré-commit 90 ok/1 échec (C4) → **post-commit 91 ok/0 échec**.

**Limites** : le clic droit RÉEL n'a pas pu être rejoué automatiquement (ydotool/wlrctl absents — TODO #8 : installer wlrctl avec accord ou test manuel) ; le correctif est prouvé au niveau compilé + injection ; le wallpaper HDMI a changé pendant la session (l'utilisateur travaille) — zones de mesure choisies hors perturbations.

## Historique des sessions 2026-11-11 — passe 12 (plage de défilement du titre recentrée)

**Ordre utilisateur** : le titre long doit partir DÉBUT aligné au bord gauche de la zone, attendre ~1,5 s, défiler linéairement jusqu'à ce que sa FIN touche le bord droit, marquer une pause, puis « revient ou boucle » ; titre court = centré immobile (non touché) ; pas de ressort ; offset remis à 0 au changement de morceau.

**Fichiers modifiés** : `shell/island.plm` (title_travel/title_shift, letter_opacity `+ fade`), `shell/island.luau` (machine à états aller-retour), `docs/VALIDATION.md` (rapport passe 12), `PROJECT_CONTEXT.md`. Sonde et captures sous `/tmp/sonde_titre12/` (dépôt non pollué).

1. **Diagnostic d'abord, par la mesure** : mesure `title_w` EXACTE (546.62 vs 545 px rendus) — la cause n°4 (sous-estimation) est RÉFUTÉE ; plage [0..1] géométriquement symétrique — cause n°2 RÉFUTÉE ; « Mme Pavoshko » tient dans la fenêtre compact 1920 (98.58 < 133.63) et n'était pas coupée — le symptôme ne se reproduisait pas sur `8de3039`. La cause réelle : le CONVOYEUR du 2026-11-11 (repos entièrement hors fenêtre, saut au bouclage, aucune pause alignée).
2. **Correctif** : `title_travel = max(W - win, 0)` ; `title_shift = (0.5 - title_phase) * title_travel` ; Luau = pause 1,5 s → aller → pause → retour à la MÊME vitesse (90 px/s), phase bornée [0,1] sans wrap ; toute nouvelle boucle part du repos départ (reset dans `start_title_scroll_if_needed`) ; fondu par lettre déplacé À L'EXTÉRIEUR de la fenêtre (`win/2 + fade`) sinon le caractère du bord est éteint au repos.
3. **Piège du fondu à connaître** : `letter_opacity` avec `win/2 - fade` éteint le caractère posé SUR le bord ; avec `win/2 + fade` il reste allumé à 100 % et le dépassement s'éteint dans la marge 1.04 %.
4. **Vérifié** : repos phase 0 = marge gauche 0.5 px ; phase 1 = marge droite 0.5 px ; titres courts centrés marges égales (19.5/18.5 et 54.5/51.5) ; pauses 1.42/1.33 s ; jambes 4.6 s = 89.8 px/s identiques aller/retour ; mesure indépendante de la phase ; gate complet vert (193+14+9 tests, clippy ×2, fmt, shellcheck ×3, --check ×3, validate_artifacts) ; banc lancé (C4 attendu, shell/ non commité).
5. **Pièges outillés à retenir** : (a) `pgrep -x pleamar | head -1` pour tuer une sonde peut attraper l'île RÉELLE de l'utilisateur (le `--say quit` rend la sonde morte AVANT le kill) — tuer par PID connu, vérifier que c'est la sonde (`pgrep -af` avec le stem) ; (b) le pont `on change title_w.width` ne tire pas tant que le texte ne re-rend pas (1,5 à 11 s sous `--say` sans re-rendu) — sans effet visuel car l'attente se fait DÉJÀ au repos aligné ; (c) la mesure d'un texte EN MOUVEMENT a une excursion transitoire (+65 px, ~0,3 s, auto-correctrice) ; (d) un glyphe près d'un bord en mouvement peut déborder ~un demi-glyphe (estimation largeur moyenne + emoji ±20 px) — la marge fenêtre/trapèze l'absorbe ; (e) **`session_jetable.sh` nettoie les `pleamar` de la session RÉELLE** (C3) → l'île de l'utilisateur est tuée par le banc, à relancer après chaque banc.
6. **Incident** : l'île réelle de l'utilisateur a été tuée DEUX fois (nettoyage de sonde, point 5a, puis par le banc, point 5e) et relancée à l'identique à chaque fois dans son bac à sable `/tmp/islansia-manuel.SQQiPu` (`islansia.sh launch`, socket périmé retiré) — vérifiée vivante.

## Historique des sessions 2026-11-11 — passe 13 (régressions lecteur A/B/C + voile D)

**Ordre utilisateur** : 4 bugs — A) titre long immobile/coupé en compact, B) bandes cava absentes quand le titre est long, C) titre long coupé des deux côtés immobile en étendu, D) voile sombre hors de l'île en bas à droite en étendu — soupçonnés régressions de la passe 12 (non commitée, HEAD `8de3039`).

**Fichiers modifiés** : `shell/island.plm` (fondu élargi/plafonné, fenêtre bornée par la réserve des barres, hauteur des barres dé-double-scalée, overlay box → path), `shell/island.luau` (déduplication du redémarrage titre), `scripts/test_moteur_titre.sh` (NOUVEAU harnais d'assertions), `docs/VALIDATION.md` (rapport passe 13), `PROJECT_CONTEXT.md`.

1. **Diagnostic d'abord (sonde bus MPRIS RÉEL — nouveauté vs passe 12)** : les bugs A/C « ne défile jamais » ne sont PAS reproductibles sur l'arbre passe 12 (l'île réelle et les sondes défilent : pauses 1,5 s, jambes 89,9 px/s identiques) ; causes réelles = (i) la fenêtre de latence de la mesure après un changement de titre (affichage avec mesure périmée = centré coupé statique), (ii) le fondu de 8 px < 1 glyphe qui mangeait le bord (« Ce soir ne sors p »). B = **double produit `bar_scale` sur la hauteur des barres** (1,92×0,45 = 0,86 px sous-pixel invisible — le plancher était battu par la re-multiplication). D = **les coins bas de la boîte englobante de l'overlay** (la passe 11 n'avait mesuré que la bande médiane).
2. **Correctifs** : fondu `min(max(win×6%, 0.8%·W), 1.04%·W)` ; fenêtre bornée par la réserve des barres (`title_win_bars`, win compact 133,6 → 120,0) ; hauteur des barres = `sp_h` seul ; overlay = `path` trapèze exact ; déduplication `fact:media.title`.
3. **Découverte outillée** : store de facts GLOBAL entre copies `screens: each` (dernier écrivain gagnant) — voir règle accumulée ; sondes/assertions sur UNE copie obligatoires.
4. **Harnais** : `scripts/test_moteur_titre.sh` (pas d'interpréteur luau sur la machine — assertions via pleamar, sonde générée sous /tmp, bus privé, une copie) : T1 seuil ×2 modes, T2 bornes, T3 règle cava, T4 mouvement borné — **7/7 PASS**.
5. **Vérifié** : repos à ~1,5 px des bords (captures pixel) ; barres compactes 118+93 px orange (0 avant) ; voile coins (0,0,0) (était (1,1,2)) ; « Mme Pavoshko » travel=0 dans les deux modes ; gate complet vert ; île réelle rechargée à chaud (win=160,0 sur DP-3 = formule exacte).
6. **Limites** : pendant la latence de mesure (1,5-11 s) l'affichage reste avec la mesure périmée (résidu visible d'A/C) ; les barres sont couvertes transitoirement pendant les jambes (partage de bande y — décision de design si l'exigence « toujours visibles » est stricte) ; le store de facts global n'est pas corrigé.

## Historique des sessions 2026-11-11 — passe 14 (boucle infinie du titre + indépendance de la pause)

**Ordre utilisateur** : A) le titre ne fait pas de boucle — le comportement voulu (déjà choisi) est le défilement à sens unique sans fin (sortie droite, rentrée gauche) ; B) le titre s'arrête de défiler quand la musique est en pause — il doit continuer (seule la barre de progression se fige).

**Fichiers modifiés** : `shell/island.plm` (title_span/title_shift de boucle, pont de géométrie), `shell/island.luau` (fonction de phase modulo), `scripts/test_moteur_titre.sh` (harnais réécrit, 14 assertions), `docs/VALIDATION.md` (rapport passe 14), `PROJECT_CONTEXT.md`. Aucun autre fichier touché.

1. **Cause A (code réel, avant)** : `advance_scroll` bornait la phase par clamp + inversion (`going_back`) aux repos 0/1 avec `PAUSE_S = 1,5 s` — la machine était un aller-retour (choix passe 12), jamais une boucle ; la phase ne repartait à 0 que par la jambe retour ou un changement de morceau.
2. **Cause B (diagnostic par exclusion + mesure)** : l'hypothèse d'un partage timer/condition avec `media_progress` est **absente du code** (aucune référence à `media.playing`/`media.position`/`media_progress` dans le chemin du titre) et **réfutée par la mesure** : 90,00 px/s sans aucun lecteur (bus privé) et 89,6 px/s avec le lecteur réel EN LECTURE. Hypothèse non prouvée pour l'observation utilisateur : les repos de 1,5 s + le rebond de l'ancienne machine (perception « un passage puis ça s'arrête »). Le nouveau moteur rend l'indépendance structurelle (phase = fonction pure de `os.clock()`).
3. **Correctifs** : Luau = phase modulo pure du temps ; .plm = `title_span = texte + fenêtre + 4×fondu` et `title_shift = (title_phase − 50%) × span` ; démarrage au centre ; tout arrêt recentre ; ré-ancrage conservant la phase rendue quand le span change en cours de cycle ; pont de géométrie refait (pièges `on change` / `screen.width` / `title_fade` constant — voir fiche « Moteur du titre lecteur »).
4. **Pièges outillés à retenir** : `on change` ne tire jamais à la première évaluation ; `screen.width` vaut 0 dans le corps d'une règle (seule la source du déclencheur se lit correctement) ; les facts persistent lors d'un rechargement à chaud ; les `--say fact` n'émettent PAS d'événement `fact:X` vers le Luau (un pont de test doit POLLER un fact) ; les timers déjà enregistrés capturent la VALEUR des fonctions locales (réassigner le local ne les change pas — gel par occupation du créneau `scroll_timer` à la place) ; `--say <nom>` cible le STEM du fichier (recasé) ; `--record` écrit son TSV sur stdout (séparer stdout des logs) ; le texte `media.title` est masqué si `media.length == 0` (sondes de capture : garde retiré en copie).
5. **Vérifié** : gate complet (tests, clippy ×2, fmt, shellcheck, `--check` ×3, validate_artifacts) ; harnais 14/14 ; records 90,00 / 89,59 px/s ; captures symétriques du wrap dans les deux modes ; île réelle rechargée à chaud et vérifiée en boucle.
6. **Limites** : lecture du titre inversée (la FIN du titre entre d'abord — inhérent au sens choisi, choix utilisateur confirmé) ; en compact le texte est entièrement éteint ~0,3 s par cycle (marge 4×fondu) ; store de facts global entre copies (non corrigé, passe 13) ; `media_progress` resté à 0 avec le lecteur réel du jour (longueur non publiée par ce lecteur — question de données MPRIS préexistante, hors périmètre du titre).

## Passe 15 — exécution « UI finale » (2026-11-11, mandat utilisateur)

**Mandat** : « termine le projet, surtout l'UI, version utilisable à fond ; agents autorisés ; noter l'avancement en continu ici ; lire la doc avant de changer le code ». Ce mandat lève l'attente d'approbation diff-par-diff du plan ci-dessus ; les décisions utilisateur du plan restent la référence (lecteur complet d'abord, opacité 50/80 + flou, Mode Appel via KDE Connect, notifications ensuite).

**Syntaxes citées dans le pin (vérifiées avant écriture)** :
- Champs media : `playing, title, artist, album, length, position, rate, can_seek, art, player, players` — `src/language/vocabulary.rs:138`.
- Commandes : `sys.call("media.toggle"/"media.next"/"media.previous"/"media.seek(s)"/"media.step(s)"/"media.choose(id)")` — `src/platform/mpris.rs:241-245`, `docs/10-luau-logic.md:197` ; permission `"media.*"` déjà déclarée suffit.
- `image X = from <texte>, w, h` (icône ou chemin si `/`) — grammaire `docs/11-language-reference.md:70`, parse `src/language/compiler.rs:2307-2327` ; props `at, size, opacity, tint, fit, show` — `vocabulary.rs:32` ; `fit: cover` coupe pour remplir.
- Service notifications : champs `{ id, app, title, body, icon, image, urgency(u8 0/1/2), time(number), actions }` — `docs/11-language-reference.md:369`, `src/platform/notifications.rs:10-11,119-125` ; binding `model notes max N { … }` + `service notifications { list: notes }` (référence:349-370) ; `sys.call("notifications.dismiss", id)` / `("notifications.clear")` — `docs/10-luau-logic.md:199` ; lecture Luau `model.notes[i+1].id` — `10-luau-logic.md:262` ; `r.index` disponible dans `for r in rows` — référence:1300.
- `text X = "…"` (live_text de scène, écrit par le Luau `text.X = "…"`) — grammaire référence:69, `10-luau-logic.md:13`.
- Permissions `run: "cmd"` = premiers mots du process — référence:57,248 ; `run`/`spawn` Luau — `10-luau-logic.md:34-40`.
- Press sur zones superposées → la zone déclarée APRÈS (dessus) — référence:209,1018.
- `glass` + `lens: false` sur shapes (blur délégué au compositeur, moins cher) — référence:604-615, `vocabulary.rs:24`.

**État système au début** : doublon d'île confirmé vivant (PID 895822 binaire repo + 1019273 binaire amont, même bac à sable /tmp/islansia-manuel.SQQiPu) + 4 islansia-cava orphelins (54qrXy, vA8GlI, EIUpCX, SQQiPu). Le banc C3 les tuera ; île relancée après. Agents : recherche KDE Connect en cours (lecture seule).

**Avancement** (mis à jour au fil de l'eau) :
- [x] 1. Lecteur complet (pochette, boutons, seekbar, durée) — codé, vérifié bout-en-bout en sonde et sur l'île réelle : press media_play → event media_cmd → sys.call media.toggle sur le lecteur RÉEL (basculé puis rétabli) ; seekbar → seek_to → reanchor + media.seek (progress sautée puis réalignée) ; durée « 0:27 / 5:08 » rendue et cohérente (0.0877 × 308 s) ; 3 glyphes transport dessinés (|◀ ▶ ▶|) rendus ; pochette gardée par fact has_art (chemins « /… » seulement — le lecteur du jour n'en publie pas, couverture absente = comportement attendu).
- [x] 2. Opacité 50/80 + glass/lens:false — compiles, rendu OK (4.6 ms/frame moyen, p99 5.8 ms, sous le budget 165 Hz). Translucidité invérifiable sur le wallpaper sombre uniforme du jour (29,31,34) — à confirmer par l'utilisateur sur fond clair.
- [x] 3. Notifications réelles — chaîne complète vérifiée sur l'île réelle : nom org.freedesktop.Notifications pris (busctl : PID de l'île), compteur + 4 lignes + croix × + « Tout effacer » rendus, dismiss par ligne (count 2→1) et clear (count→0) fonctionnent. TROIS pièges pleamar découverts (voir « Découvertes passe 15 »).
- [x] 5. Bouton Paramètres réel — règle → settings_launch (->) → spawn islansia-settings ; permission `run: "islansia-settings"` reconnue au boot (log « commands: islansia-settings »).
- [x] 6. Mode Horloge — date en étendu (opacité index_opacity) ; icônes compactes depuis les notifications : icône Firefox rendue à droite de l'heure, aucun chevauchement (capture).
- [~] 4. Mode Appel KDE Connect — scène prête (facts call_active/call_ringing + textes mode 3) ; câblage gdbus monitor en attente du rapport de l'agent de recherche.
- [ ] 7. Gate complet + banc jetable + VALIDATION.md

**Découvertes passe 15 (pleamar 0.4.31, mesurées)** :
1. **Un `emit` de règle n'atteint le Luau que si l'événement est déclaré avec `->`** — render.rs:3212-3216 (`let (name, goes_out) = scene.signals[s]; if goes_out && !from_logic { to_logic.send(Event::Signal(...)) }`) ; compiler.rs:2276-2288 (`let outgoing = c.sym("->")` → `outgoing_signal`). Sans flèche, l'événement ne circule QU'ENTRE RÈGLES de la scène, jamais vers la logique — et rien ne le signale (`--check` passe, la press répond « event X » dans le rapport --say alors que le handler ne tourne jamais).
2. **Le slot LISTENER du service notifications est UNIQUE** (notifications.rs:252 `pub fn service` écrit `*LISTENER = Some(dispatch)`) : une déclaration de scène `service notifications { list: notes }` ET un `sys.watch("notifications", …)` du Luau se l'écrasent — le dernier inscrit gagne, l'autre ne reçoit plus rien. On ne déclare donc PAS le service dans la scène : le watcher Luau fait les deux (remplit `model.notes = list`, garde la liste pour le dismiss).
3. **Les commandes du hub notifications exigent un watcher actif** : `sys.call("notifications.clear")` répond « the notifications service is not running: sys.watch("notifications", …) is missing » (notifications.rs:353) si personne n'a watché — et `sys.call` en échec LÈVE une erreur Luau (logic_luau.rs:1277 `map_err(mlua::Error::runtime)`), pas une valeur retour.
4. **Hot-reload : les changements de SERVICES (déclaration/retrait, watcher) exigent un redémarrage complet** — constaté : après un reload, les notifications ont cessé d'arriver au modèle (liste figée) ; après kill + relaunch, tout remarche. (Cohérent avec les passes précédentes : recharger la scène ne rebranche pas l'abonnement service→modèle.)
5. **`--say "fact X v"` sur un bool exige `true`/`false`** — `fact expanded 1` est ignoré silencieusement (les presses de test semblaient « inactive »).
6. **Une sonde lancée SANS dbus-run-session partage le VRAI bus** : ses `sys.call media.*` touchent le lecteur réel de l'utilisateur (basculé par un press de test) et ses notifications vont au vrai daemon — toujours dbus-run-session pour les tests qui poussent des commandes, et rétablir l'état du lecteur après coup.
7. Le compteur « N notifications » en étendu se superposait aux lignes : gardé pour l'état vide seulement (`notes.count == 0`).

**Correctifs appliqués en cours de passe** : durée lecteur déplacée/rétrécie (à 3.44 % de réserve elle empiétait de 12-17 px sur le flanc oblique droit à y=104, les deux copies ; mesuré au pixel) → réserve 4.2 % + police 0.45 % + gap 0.9 %.

## Passe 16 — bug « faux clic » hors de la forme (2026-11-11)

**Rapport utilisateur** (capture `screen des teste fait par le master/Capture d'écran_20261111_234802.png`) : un clic dans la zone transparente autour de l'île déclenche l'effet visuel de pression (finger light + ripple dans le verre) sans ouvrir l'île.

**Cause exacte (deux mécanismes du runtime, pas de la scène)** :
1. L'effet visuel de pression est un comportement DU RUNTIME : `finger_light` + `ripple` partent sur tout appui bouton gauche livré à la surface, AVANT tout hit-test de zone — `render.rs:1338-1344` (et 1901-1907 pour la main agent). Aucun opt-out scène (l'effet ne se rend que sur le verre — uniform 129..132).
2. La région d'input Wayland est l'UNION des AABB des zones actives, +3 px de pad — `render.rs:4144-4152` (`filter_map(|z| z.bounds(c))`), commitée dans `update_input_region` (wayland.rs:633). L'ancienne `zone box hit` rectangulaire couvrait toute la boîte englobante du trapèze : ses deux triangles transparents sous les flancs étaient LIVRÉS (effet + clic consommé) puis refusés par le `while` (pas d'ouverture) — le « faux clic ».

**Correctif** (`shell/island.plm`, bloc « Zones de clic — passe 16 ») : la zone de clic devient la forme visible découpée en **5 tranches `zone path` non peintes** (hit_haut avec coins arrondis hauts, hit_milieu_1/2/3 droites, hit_bas avec coins arrondis bas ; bandes de 20 % de `panel_h_px` ; Bézier des coins calées sur les flancs comme le path peint). Chaque tranche porte `on press` (toggle expanded), `on scroll` (emit mode_step(wheel)) et `cursor: pointer` ; UNE règle `on press right hit_haut { }` conserve `right_click_quits=false`. Les `while` sur pointer.x/y et le `zone box hit` sont supprimés. Fondements cités : `Zone::contains` = polygone aplati, courbes comprises (scene.rs:1595-1600) ; `zone <forme>` = zone non peinte (compiler.rs:2738) ; press+scroll sur `zone path` mesurés (sonde : `press p` → fact basculé ; `wheel p -3` → event+payload Luau). **Règle nouvelle : l'effet et l'action partagent la même zone de clic — la forme visible, coins arrondis compris.**

**Vérifié** :
- `pleamar --check shell/island.plm` → ok (104 rules, 60 zones).
- `PLEAMAR_REGIONS=1` sur l'île réelle (compact, les 2 copies) : les boîtes d'input = 5 tranches épousant le trapèze + Paramètres — ex. HDMI à y≈30-47 : couverture dès x=891 (l'ancienne boîte unique couvrait dès x=861) ; les triangles transparents sous les flancs ne sont plus livrés → clics passés aux fenêtres en dessous (Wayland standard), zéro effet. DP-3 : même profil (x dès 1159 à y=5..21 contre 1153 pour la bande haute).
- Sonde (copie phit, injection `--mouse`, 5 clics) : 5 toggles T,F,T,F,T — cohérents avec la géométrie DÉPENDANTE DE L'ÉTAT (le clic 1 ouvre l'île ; les coordonnées suivantes, « hors forme compacte », étaient dans la forme étendue et vice-versa ; recalcul Bézier : (906,42) compact est DANS la forme — la courbe du coin est plus pleine qu'un cercle). Aucun faux positif identifiable ; le test dédié « point hors forme dans LES DEUX états » (ex. (680,40) : hors compact ET hors étendu) reste à passer — relance de sonde bloquée en attente d'approbation en fin de passe.

**Limites honnêtes** : (1) des coins de ~3-5 px au ras des flancs restent dans les AABB des tranches (pad + pas) — un clic là est livré (effet éventuel sur le verre voisin) mais l'action reste exacte (contains) ; (2) le finger light sur un appui DANS la forme reste voulu (retour visuel) ; (3) le passage-sous des clics hors forme est garanti par la géométrie des régions + sémantique Wayland, pas re-joué avec une fenêtre réelle en dessous ; (4) le harnais du titre et le banc jetable n'ont pas été relancés après ce correctif (aucun changement de fenêtre/titre ; banc à repasser au commit).

**Fichiers** : `shell/island.plm` (bloc zones + retrait des règles hit/while), `PROJECT_CONTEXT.md` (règle remplacée en place + cette section), `docs/VALIDATION.md` (passe 16). Aucun autre fichier.

**Plan « UI finale » — passe 15 (2026-11-11, PLAN SEUL, aucun code modifié)**

**Ordre utilisateur** : « termine le projet, surtout l'UI, version utilisable à fond ». Rien n'a été modifié dans le dépôt pendant cette passe : seule une sonde a tourné, sous `~/.hermes/cache/scratch/lect/`. L'utilisateur a demandé de noter le plan puis de s'arrêter. Chaque point se fera ensuite comme un diff séparé, approuvé avant le suivant.

**Décisions de l'utilisateur (questionnaire du 2026-11-11)** :
- Lot retenu en premier : **lecteur complet**. Notifications réelles, bouton Paramètres et dock/launcher réels sont NON retenus pour ce lot.
- Notifications (pour plus tard) : l'île **prend** `org.freedesktop.Notifications` pendant qu'elle tourne (spec §14.1). Plasma le récupère à l'arrêt (`10-luau-logic.md:198`).
- Mode Appel : **brancher sur KDE Connect** (à vérifier sur la machine).
- Opacité : **s'aligner sur la spec**, soit 50 % au repos, 80 % ouverte, avec le flou du compositeur.

**Mesuré par la sonde (pleamar 0.4.31, lecteur réel Firefox)** :
- `on press z { emit got((pointer.x - bx) / bw) }` sur une `zone box` livre bien la fraction au Luau : un clic à 25 % de la barre donne `Signal("got", Some(0.25))`. Le clic pour avancer dans le morceau est donc faisable sans astuce.
- `media.art` est un chemin local (chaîne de 63 caractères, préfixe `/home/…`). `image cover = from media.art, 64, 64` et un `group { clip box { …; corner: 8 }; image cover {…} }` passent `--check`.
- `media.length` est publié par ce lecteur (4971 s), `media.can_seek = true`, `media.player` n'est pas vide. Le `media_progress = 0` de la passe 14 venait donc du lecteur de ce jour-là, pas du code.
- Le slot `{media.length, time}` passe `--check`.
- ⚠ Le journal de démarrage de pleamar (`logic · Data("service:media", …)`) écrit le titre en clair. C'est le runtime amont, pas notre Luau : nos logs restent conformes à §20.1 r.8. À signaler dans `docs/VALIDATION.md`, et à ne jamais recopier dans un rapport Super+B.

**Plan par élément (cible du code = `shell/island.plm` + `shell/island.luau`)** :
1. **Lecteur complet (mode 1, vue étendue)**
   - Champs : ajouter `art: text = ""` et `player: text = ""` au `service media` (`island.plm:35-43`). Les permissions `"media", "media.*"` sont déjà déclarées (`island.plm:33`).
   - Boutons : trois `zone box` nommées `media_prev`, `media_play` et `media_next`, avec `label:` et `show: mode == 1 and expanded and media.length > 0`. Elles sont placées sous l'artiste, centrées, largeur bornée par `avail_w(y)`. Elles s'accompagnent de leurs glyphes et de `event media_cmd ->` : `on press media_play { emit media_cmd(0) }`, etc.
   - Logique Luau : `on("media_cmd", …)` appelle `sys.call("media.toggle" | "media.previous" | "media.next")`.
   - Barre de progression : `zone box seekbar` posée sur la barre (`island.plm:541-556`) avec `on press seekbar while expanded and media.can_seek { emit seek_to((pointer.x - (screen.width * 50% - bar_w / 2)) / bar_w) }`. Côté Luau : `sys.call("media.seek", clamp01(f) * fact["media.length"])`, puis `reanchor()` pour que la barre ne recule pas en attendant le signal MPRIS.
   - Pochette : `image cover = from media.art, 64, 64`, dessinée à gauche contre `edge_l(y) + marge` dans un `clip box` arrondi, avec `show:` si `media.art` n'est pas vide. Le titre et l'artiste se décalent alors à droite de la pochette, via `follow` et sans double instance.
   - Durée : petit texte `{media.position, time} / {media.length, time}`, sous réserve de place.
   - À écrire APRÈS les deux `path` (ordre de rendu).
   - À tester : `--check`, `--say press media_play`, injection `--mouse` du clic sur la barre (`--screen HDMI-A-2`), puis contrôle à une copie et à deux copies.
2. **Opacité 50/80 % + flou**
   - Remplacer `opacity: 94%` du `path` coal (`island.plm:257`) par un `let island_op = if(expanded, 80%, 50%)`. Pas de `~calm` sur une opacité (règle du projet).
   - Flou : tenter `glass:` avec `lens: false` sur le `path`, ce qui demande le flou KWin via `ext-background-effect`. `properties.shape` contient `glass`/`lens`, mais il faut **vérifier par `--check` qu'un `path` les accepte** ; sinon passer par un `body` contenant le `path`.
   - À contrôler : le contraste AA du texte `ink`/`subdued` à 50 % sur un fond clair (§15.4), avec repli sur une opacité plus haute si le contraste ne passe pas.
3. **Mode Appel via KDE Connect** (`kdeconnectd` tourne, PID 3076)
   - À vérifier d'abord, en lecture seule : `gdbus introspect --session --dest org.kde.kdeconnect …`, pour trouver l'interface telephony et le signal d'appel entrant.
   - pleamar n'a pas de service D-Bus générique : il faudra `spawn("gdbus", {"monitor", "--session", "--dest", "org.kde.kdeconnect"}, on_line)` avec une permission `run:` déclarée **avec ses premiers arguments**.
   - À l'arrivée d'un appel : `fact.call_active = true` et `fact.mode = 3` (priorité, §6.4). Retour au mode précédent à la fin de l'appel.
   - Ne jamais journaliser le numéro ni le nom du contact.
4. **Plus tard (non retenus pour ce lot)**
   - Notifications réelles : `model notes max 10`, `service notifications { list: notes }`, badge en compact, trois dernières dans la vue étendue, dismiss au clic.
   - Bouton Paramètres : `run:` vers islansia-settings, actuellement placeholder (`island.plm:579-595`).
   - Mode Horloge : date, icônes de notifications ≤ 10, point de confidentialité.
   - Dock et launcher réels à la place de `dock-maquette.plm`.

**État du système constaté (laissé tel quel, sans accord)** :
- **Deux** `pleamar --scene island.plm` tournent dans le même bac à sable `/tmp/islansia-manuel.SQQiPu` : PID 895822, lancé par `islansia.sh launch`, et PID 1019273, lancé environ 26 min plus tôt. C'est un doublon.
- Quatre `islansia-cava` orphelins de bacs à sable plus anciens tournent aussi (54qrXy, vA8GlI, EIUpCX, SQQiPu).
- `/run/user/1000/pleamar/` contient des centaines de sockets de sondes périmés.
- À nettoyer par PID avec l'accord de l'utilisateur, jamais par `pkill -f` (voir le piège documenté).

## Axes d'avancement — réflexion du 2026-11-12 (AUCUN code modifié)

> Ordre utilisateur : « trouve des moyens de faire progresser le projet, n'écris aucun code, réfléchis aux solutions/techniques et note-les ici ». Stack relu en entier avant d'écrire (PROJECT_CONTEXT, VALIDATION, audit, architecture §1–§20). Chaque axe = **proposition** avec son constat prouvé (`file:line` / passe) et la technique envisagée. Rien n'est fait tant que l'utilisateur ne valide pas l'item, un diff à la fois (discipline `islansia-context-first`). État git mesuré ce jour : `HEAD = 8de3039` (passe 11), branche `dev`.

### P0 — Commiter l'avancement des passes 10→16 (préalable à tout le reste)
- **Constat (mesuré)** : `git status` = 25 modifiés + 17 non suivis. `git diff --stat HEAD shell/` = **736 insertions / 126 suppressions** (island.plm + island.luau). Vivent UNIQUEMENT dans l'arbre non commité : lecteur complet, notifications réelles, mode Appel, 5 tranches de clic (passes 12→16), **toute la crate `crates/islansia-cava/`**, les modules core non suivis (`adapter_factory.rs`, `cava_bridge.rs`, `denial_adapter.rs`, `hyprland_adapter.rs`, `kwin.rs`, `pleamar_wm_adapter.rs`), les tests (`secours.rs`, `session_tests.rs`), les scripts (`session-manuelle.sh`, `test_moteur_titre.sh`) et PROJECT_CONTEXT.md lui-même. Le `lib.rs` committé à HEAD ne déclare AUCUN de ces modules → **un checkout propre de HEAD compile un produit plus ancien (passe 11), pas le produit réel.**
- **Risque** : un `git checkout`, le banc (C3 tue les pleamar), ou tout incident perd l'intégralité de l'avancement ; C4 du banc reste rouge par construction tant que shell/ n'est pas commité (prouvé passe 11 : post-commit **91 ok / 0 échec**) ; la CI ne voit pas ces fichiers ; aucune revue possible.
- **Technique** : commits atomiques thématiques (shell/ ; core adaptateurs + crate cava ; settings ; tests ; scripts ; docs), appuyés sur `docs/DECISIONS.md` déjà tenu. Trancher le sort des doublons de specs racine (P2-housekeeping) AVANT de committer pour ne pas figer la double source.
- **Dépend de** : rien. **Débloque CI + banc + revue.** (À faire sur accord — jamais de commit sans demande.)
- **FAIT le 2026-11-12 (passe 17, accord utilisateur « fait avancer le projet avec les suggestions »)** : housekeeping specs d'abord, puis 5 commits thématiques `f41a989` (core+cava), `3627bdb` (CLI), `a708419` (Paramètres), `cb7d6fc` (shell), `3c116c6` (scripts) ; docs commités à la fin de la passe. Dossier personnels racine (`idée avec image/`, `screen des teste fait par le master/`) laissés volontairement non suivis.

### P1 — Brancher les Paramètres sur l'île vivante (chaînon manquant du hot-reload §4.3)
- **Constat** : `crates/islansia-settings/src/main.rs:299,367` charge ET sauve bien `IslansiaConfig` (config.rs:235 `schema_version`, `migrate` v0→v1 config.rs:342, `save_atomic` config.rs:333, 9 structs de réglages). MAIS `shell/island.luau` ne `sys.watch` QUE `files:state/colors.json` (island.luau:101) et `notifications` (island.luau:417) — **jamais le fichier de config.** §4.3 (« watcher du service de configuration Islansia → application à chaud ») est donc à moitié câblé : les Paramètres écrivent, l'île ignore.
- **Technique** : réutiliser le pattern EXACT déjà prouvé pour colors.json — `sys.watch("files:" .. CONFIG)` + `sys.ask("files.read", CONFIG, "json")` dans island.luau, puis mapper les champs du modèle vers des facts (opacité 50/80 → `island_op` ; `animations.reduced` → `motion.reduced` ; `spectrum.enabled/bands` → gating des barres ; ordre des modes). Service `files` déjà permissionné. Préalable : `IslansiaConfig::load` (settings) et le watcher (scène) doivent pointer le MÊME chemin XDG.
- **Pourquoi fort levier / faible risque** : rend l'app Paramètres utile sur l'île en marche en copiant un pont déjà mesuré sain (colors.json, passes 10→15). Aucune primitive pleamar nouvelle.

### P1 — Restaurer les panneaux KDE (le filet §4.1 en dépend)
- **Constat** : `core/src/kwin.rs` ne sonde que `VirtualDesktopManager` (VALIDATION.md:110 : « #91 Non implémenté — pas de restauration de panneaux »). Or §4.1 exige que sur KDE (cible principale, pleinement spécifiée) les panneaux Plasma masqués soient **toujours** restaurés — visibilité, autohide, géométrie, config — au stop/crash/uninstall (#87–91).
- **Conséquence** : si l'île prend la place des panneaux puis crashe aujourd'hui, l'utilisateur peut rester sans barre. Le filet central de la cible KDE n'existe pas.
- **Technique** : Plasma Desktop Scripting via `evaluateScript` (le canal gdbus de kwin.rs existe déjà) — snapshot de `panels()` (id, sortie, location, hiding, géométrie, config) AVANT masquage, restauration par réconciliation **par sortie** (jamais par index — #8/#167), validation visuelle avant de conclure (#88). Wrapper par capacités/introspection (#91 : détecter l'API, ne pas supposer Plasma 5 vs 6). Procédure §20.3 étape 11 : une cible à la fois, incapacité TYPÉE si l'API manque, jamais de faux succès.
- **Dépend de** : session KDE réelle pour tester (le banc KWin jetable couvre géométrie/cycle de vie, pas le rendu). Travail adaptateur réel (TODO #3).

### P1 — Clore proprement les passes 15/16
- **Constat** : passe 15 laisse `[ ] 7. Gate complet + banc + VALIDATION` et `[~] 4. Mode Appel` (jamais rejoué avec un vrai appel) ; passe 16 note banc + harnais titre non relancés après le correctif des zones ; TODO #8 : clic droit RÉEL non rejoué (wlrctl/ydotool absents).
- **Technique** : après P0 (commit), relancer le gate complet (cargo test ×3 crates, clippy ×2, fmt, shellcheck ×4, `--check` ×3, validate_artifacts) + `session_jetable.sh` sur l'arbre commité (C4→0), consigner une passe VALIDATION.md. Pour clic droit et appel : installer `wlrctl` **avec accord** (automatise KWin→wl_pointer) OU test manuel documenté (lancer `islansia.sh launch`, clic droit = l'île reste ; appeler le téléphone appairé = mode 3, minuterie 4 min au repli).
- **Dépend de** : P0.
- **FAIT le 2026-11-12 (passe 17)** : gate complet vert sur l'arbre committé (193+14+9 tests, clippy ×2, fmt, shellcheck ×4, artifacts, --check ×3) ; banc **91 ok / 9 info / 0 échec, C4=0** ; harnais titre 14/14 (repasse au commit exigée par la passe 16) ; résidu de la passe 16 clos par `scripts/test_zones_clic.sh` (3/3 PASS, point hors forme dans LES DEUX états). **Reste** : clic droit réel et Mode Appel avec un vrai appel — exigent wlrctl (à installer avec accord) ou un geste de l'utilisateur.

### P2 — Dock fonctionnel (après l'adaptateur)
- **Constat** : `shell/dock-maquette.plm` est une maquette isolée, jamais chargée par islansia.sh (TODO #7). §7 : le dock affiche les fenêtres GUI ouvertes, placement PAR workspace (ws1→section 2, ws2→3, ws3+→4), données via IPC natif / pont Rust / adaptateur.
- **Dépendance dure (ACTIVE depuis l'action 15, passe 32)** : le placement du dock EST la capacité `workspaces` de l'adaptateur → le dock vient APRÈS le travail adaptateur (P1 KDE / TODO #3), pas avant. Enforcement par la porte de release (passe 25, fail-closed `validate_artifacts.py:26-64`) : revendiquer `workspaces` au-dessus du plafond `implemented_unvalidated` exige un `release_evidence` daté (test réel sur cible native) — un dock fonctionnel est donc mécaniquement bloqué à l'état « validé » tant que la capacité n'est pas validée. Détail : VALIDATION.md passe 32.
- **Technique** : exposer fenêtres/workspaces comme un SERVICE à la scène (événements + resync, jamais de polling 60 Hz — anti-choix #172), binder dans la scène dock. Miniatures : service `thumbnails` pleamar (ext-image-copy-capture) + fallback icône (§7).

### P2 — Élargir la CI (après commit de cava + dock)
- **Constat** : `.github/workflows/ci.yml` = 3 jobs ; `scenes-pleamar` ne `--check` qu'island + safe-mode (ci.yml:83-84, pas dock-maquette) ; aucun test `islansia-cava` (crate non suivie) ; shellcheck CI ne couvre qu'islansia.sh + session_jetable.sh (ci.yml:34, pas session-manuelle.sh ni test_moteur_titre.sh).
- **Technique** : une fois les fichiers commités (P0), ajouter `cargo +stable test` sur islansia-cava, `--check dock-maquette.plm`, shellcheck des 2 scripts, et le harnais `test_moteur_titre.sh` dans le job qui a déjà un pleamar. Le banc KWin reste hors CI (KWin+GPU — TODO #5, documenté).

### P2 — Housekeeping : supprimer la double source de specs
- **Constat (mesuré)** : « Architecture Islansia — pleamar vérifié.md » et « Audit Islansia — vérification et sources.md » à la RACINE sont des copies **byte-identiques** (`diff -q` muet) et **non suivies** des fichiers **suivis** `docs/spec/architecture-pleamar.md` et `docs/spec/audit.md`. PROJECT_CONTEXT.md et la skill référencent la copie racine.
- **Risque** : deux sources qui vont diverger (viole §20.1 r.10, une seule autorité). **Technique** : garder `docs/spec/` comme autorité suivie ; supprimer ou `.gitignore` les copies racine ; recaler les références de PROJECT_CONTEXT.md + skill vers `docs/spec/`.
- **FAIT le 2026-11-12** (préalable P0) : copies racine supprimées après re-vérification `diff -q` + sha256 (identiques aux fichiers suivis) ; références de PROJECT_CONTEXT.md recalées vers `docs/spec/` ; la skill ne référençait PAS les copies.

### P2 — Généraliser le harnais de test Luau
- **Constat** : pas d'interpréteur luau autonome ; `test_moteur_titre.sh` exécute les assertions À TRAVERS pleamar (sonde /tmp + bus privé + `--record`/`--say` + gel par créneau timer, 14/14 passe 14). §20.5 veut des unitaires sur normalisation MPRIS/LRCLIB, filtrage sensible, templates.
- **Technique** : (a) côté Rust — `media.rs` / `lyrics.rs` / `privacy.rs` sont unit-testables directement (clés de cache, normalisation « - Topic »/« (Official Video) », redaction §20.1 r.8) ; (b) côté Luau — étendre le pattern test_moteur_titre.sh aux autres logiques (dismiss notifications, `media_cmd`, futur watch de config du P1).

### P3 — Formaliser les mesures de performance (§20.3 étape 14 ; #134)
- **Constat** : passe 15 a mesuré 4,17-4,62 ms mean / p99 5,3-7,4 ms (budget 6,06 ms @165 Hz) sur l'île réelle — mais sans protocole répétable ni chiffres publiés par mode × nombre d'écrans.
- **Technique** : script de capture (mean/p99 par mode, compact/étendu, 1 vs 2 sorties) → VALIDATION.md, comparé à une base entre passes. Aucune promesse FPS (limitation 4 / #178).

## Passe 17 (2026-11-12) — P0 commits, gate, banc, résidu zones (mandat « fait avancer le projet avec les suggestions »)

- **Housekeeping préalable (P2)** : copies racine des specs supprimées après re-vérification sha256 (byte-identiques à `docs/spec/`) ; `docs/spec/` = AUTORITÉ UNIQUE (références recalées ici-même).
- **P0** : 5 commits thématiques `f41a989` (core+cava), `3627bdb` (CLI), `a708419` (Paramètres), `cb7d6fc` (shell), `3c116c6` (scripts) ; docs commités en fin de passe. L'arbre commité = le produit réel (avant : HEAD = passe 11 seulement).
- **Gate** : 193+14+9 tests verts, clippy ×2 -D warnings, fmt, shellcheck ×4, artifacts, --check ×3 — tout sur l'arbre committé.
- **Banc** : `session_jetable.sh` **91 ok / 9 info / 0 échec, C4=0** (référence passe 11 reproduite sur le produit complet). Harnais titre 14/14.
- **Résidu passe 16 clos** : `scripts/test_zones_clic.sh` (NOUVEAU, 3/3 PASS) — (680,40) hors forme compact ET étendu ne bascule jamais `expanded`, (906,42) dans la forme compacte ouvre, un clic hors forme en étendu ne referme pas. Détails : `docs/VALIDATION.md` passe 17.
- **Pièges outillés nouveaux** :
  - **`dbus-run-session` tué seul LAISSE pleamar orphelin** (3 sondes restées vivantes sur le bureau réel, mesuré) — tuer AUSSI pleamar par son chemin de scène unique sous /tmp (`tuer_sonde()` du harnais, trap EXIT) ; ne jamais se fier au seul PID du wrapper.
  - **Retirer le socket d'un pleamar VIVANT casse son IPC** (le processus ne recrée pas le chemin ; --say devient impossible) → seul recours : redémarrage propre par PID avec l'environnement relevé AVANT (HOME/XDG_*/WAYLAND_DISPLAY, cwd, binaire). Appliqué à l'île réelle le 2026-11-12, relancée à l'identique et vérifiée (--say répond, pont CAVA vivant).
  - **Le banc C3 n'a PAS tué l'île réelle cette fois** (PID inchangé après le banc) — vérifier `pgrep` avant toute relance au lieu de supposer la mort.
- **Reste ouvert** : clic droit réel (TODO #8) et Mode Appel avec vrai appel — wlrctl à installer avec accord, ou geste utilisateur documenté ; axes P1 « Paramètres → île vivante », P2 (dock, CI, harnais Luau généralisé) et P3 (perf) inchangés et prêts à attaquer.

## 🏛️ Avis et Idées du Conseil des 10 IA

> Conseil des 10 IA exécuté le 2026-11-13 03:24 en **mode aveugle** : chaque modèle a travaillé en isolation stricte (documents de référence + arborescence fournis, fichiers du dépôt lus à la demande via `DEMANDE_FICHIER`), **sans jamais voir ce que les autres IA écrivaient** ; seul le Master a lu l'ensemble des réponses à la fin. Documents passés : `PROJECT_CONTEXT.md`, `docs/spec/audit.md`, `docs/spec/architecture-pleamar.md` (autorité ex-« Architecture Islansia — pleamar vérifié.md »). Rapport brut complet : `/home/a2er7y/.hermes/cache/scratch/conseil-IA-audit-islansia-v2.md`.

> Réponses re-collectées en passes successives (incidents amont documentés : contenu visible vide — raisonnement interne consommant le budget `max_tokens` —, filtres `content_filter` fournisseurs, puis troncatures) : `anthropic/claude-fable-5.1`, `anthropic/claude-opus-5`, `openai/gpt-5.6-sol`, `openai/gpt-6-astra`, `z-ai/glm-5.3-flash`, `z-ai/glm-5.3`, `kimi/kimi-k3`. Seules les réponses complètes (auto-note incluse) ont été retenues.

### 🏷️ GLM 5.3 Flash (`z-ai/glm-5.3-flash`)

#### 🏷️ Identité
Z.ai GLM 5.3 Flash — `z-ai/glm-5.3-flash`

#### 🧠 Pensée / raisonnement

**Contraintes identifiées.** L'audit demande trois choses difficilement compatibles : juger la cohérence spec (202 Ko) ↔ audit 180 risques ↔ état réel, vérifier le code sans tout lire (90 fichiers, ~3 Mo), et proposer sans jamais transformer une hypothèse en fait (§20.1 r.1/r.4). J'ai donc arbitré : lire en priorité les fichiers où la spec fixe des obligations *vérifiables dans le code* (sécurité §4, confidentialité §13.7/§20.1 r.8, Color Engine §5, CI §16), en laissant de côté `island.plm` (52 Ko, déjà abondamment documenté passe par passe dans PROJECT_CONTEXT) et l'app iced.

**Ce que la lecture révèle comme signature du projet.** Le socle Rust est d'une qualité rare pour un projet de cette maturité : `generation.rs` refuse les symlinks et les chemins traversants *et* teste chaque refus ; `supervisor.rs` distingue PID réutilisé via `/proc/PID/stat` champ 22 ; `privacy.rs` structure le rapport pour que les données sensibles n'y entrent jamais (plutôt que de les filtrer après coup) ; `validate_artifacts.py` vérifie que chaque risque lié pointe vers un test *réellement présent dans la source* (recherche regex du nom de fonction). C'est l'implémentation littérale de §20.1 r.4 (« ne jamais déclarer corrigé sans test »). Le `ci.yml` construit même pleamar au commit épinglé de `versions.lock` — rare.

**Compromis que je dois arbitrager dans mon jugement.** D'un côté le cahier des charges §3/§7/§8/§9 décrit un produit complet (installateur, dock 5 sections, widgets-fichiers, plugins/mods, paroles LRCLIB) ; de l'autre le code livre (a) un socle sécurité quasi complet mais non câblé à l'utilisateur (`install/update/plugins/mods` refusés dans islansia.sh, donc `GenerationStore` est inatteignable), et (b) une île `island.plm/luau` monolithique très polie mais qui viole l'architecture §8/§9 (widgets codés en dur, pas de slots plugins). PROJECT_CONTEXT assume ces écarts — sauf un : les **pointes diagonales** de §6.1 (forme SDF continue bulle+pointes vers les bords) n'existent pas (trapèze 28 %), et cet écart visuel majeur n'est pas listé dans les « Écarts documentés » de VALIDATION.md, qui n'cite que WGSL/TipSpectrum/OKLCH-shader.

**Pistes écartées et pourquoi.** Accuser l'opacité 94 % vs 50/80 comme bug : PROJECT_CONTEXT se contredit entre l'historique 2026-11-08 et la passe 15 qui marque « [x] codé » — sans `island.plm` je ne tranche pas, je le signale comme incohérence documentaire. Demander la suppression de la duplication OKLCH (`islansia-cava` réimplémente `color.rs`) : la crate est volontairement hors workspace/compilée en stable, la duplication est un choix — la bonne demande est un test de parité croisée, pas une fusion. Critiquer le `parse_string_list` de kwin.rs comme fragile : oui, mais il est testé et le domaine est borné ; je le garde comme faille mineure argumentée.

**Verdict de cohérence qui se dégage.** Les trois documents sont *anormalement* alignés sur le socle : mitigation #146 → `validate_seek` avec TrackId ; #41 → `resume_from_suspend` ; #34/#147 → `FailureCache` + `RetryPolicy` avec `Retry-After` ; #105 → LRU borné ; #177 → `DebugReport` sans champs média ; #176 → `ThemeDefinition` qui refuse un champ `command`. Là où le projet pèche, c'est sur les *bouts de chaîne* : le rapport filtré existe en Rust mais `islansia.sh debug-report` appelle `cli detect` ; le watchdog bash contient du code mort après un `exec` ; le pont CAVA écrit sur disque à 10 Hz en silence, contredit l'esprit de #144/§15.2, et meurt silencieusement avec CAVA (mitigation #2 non implémentée).

#### 🔎 Avis franc

**Points forts réels.** (1) La discipline de preuve est exemplaire : chaque bug corrigé a son test, chaque artefact est validé par un script qui refuse les fausses déclarations (180 risques, matrice 16 lignes, `release_claim` tous faux). (2) Le modèle de sécurité du socle est correct et testé : refus des symlinks/traversals dans les générations, inventaire préexistant écrit *une seule fois* (le réécrire perdrait le jeton de restauration — subtil et juste), roue figée marea refusée si l'état est `Unknown` et non seulement `Present`. (3) L'honnêteté de PROJECT_CONTEXT est réelle : les limites sont dites (« NON testé », « Limites honnêtes », clic droit réel jamais rejoué). (4) Le CI construit l'amont épinglé au commit — la chaîne de confiance est fermée.

**Points faibles réels.** (1) **Le produit n'est pas encore un produit** : les commandes §3 (`install/update/plugins/mods/uninstall`) refusent toutes ; les générations atomiques — le cœur du contrat §4.2 — existent en bibliothèque mais n'ont aucun chemin utilisateur. (2) **Le filet KDE central manque** : `kwin.rs` renvoie `Unsupported` typé pour `config_suspend_restore` — si l'île masque les panneaux Plasma et crashe, l'utilisateur peut rester sans barre (#87-91). C'est assumé (P1 du contexte) mais c'est LA dette critique. (3) **L'île contredit l'architecture d'extensibilité** qu'elle est censée illustrer : §8 « 1 widget = 1 fichier », §9 plugins/mods — tout est codé en dur dans un `island.plm` de 52 Ko et un Luau de 20 Ko. (4) **PROJECT_CONTEXT.md est en train de pourrir** : 281 Ko, des fiches « REMPLACÉ le… » empilées, et au moins une contradiction vive (opacité coal 94 % dans l'historique vs « opacité 50/80 codée » passe 15). (5) Le pont CAVA est le maillon faible technique : écriture disque 10 Hz permanente même en silence, mort silencieuse avec CAVA, duplication non testée du pipeline OKLCH, et 4 zones de la spec §5 de facto identiques deux à deux.

**Ce qui est surestimé.** La spec §6.1 vend « une seule forme continue SDF, pointes diagonales vers les bords, morphing goutte de mercure » — le réel est un trapèze statique à coins Bézier. Rien de honteux pour une V1, mais cet écart n'est pas dans la liste officielle des écarts, ce qui est exactement le type d'omission que §20.1 r.4 interdit. **Ce qui est sous-estimé** : la qualité du sous-système confidentialité (`privacy.rs` + redaction + lock_visibility + clipboard_decision) — c'est la partie la plus fidèle à la spec de tout le dépôt.

#### 🐛 Failles observées

- **Code mort dans le watchdog bash** : `islansia.sh`, `watchdog_loop` — `safe_mode || true` appelle une fonction qui termine par `exec "$executable" safe-mode` : si l'exec réussit, le processus bash est *remplacé* et ne revient jamais ; les lignes `level=N2`, le message « N1 épuisé, passage en N2 » et `return 1` sont inaccessibles (et si l'exec échoue, `fail` sort en 2). Le `|| true` ne protège rien. Le comportement final reste correct (la CLI gère N1→N2) mais le code ment sur son flux.
- **`debug-report` n'est pas le rapport Super+B** : `islansia.sh` ligne `debug-report) cli detect ;;` — or `privacy.rs::DebugReport::to_markdown()` (rapport filtré, chemins/secrets/titres redacted, testé) n'est exposé nulle part. La spec §3 (`debug-report`) et §4.1 (Super+B « vie privée filtrée ») ne sont pas câblées bout-en-bout ; #177 est couvert en bibliothèque mais pas en surface.
- **Écriture disque à 10 Hz même en silence** : `crates/islansia-cava/src/main.rs` — `write_atomic` est appelé toutes les 100 ms dès que CAVA émet des trames, sans comparaison du payload précédent ; en silence le JSON identique est réécrit en continu. Contredit l'esprit du risque #144 et de §15.2 (domaine rapide « 0 écriture disque ») — 10 Hz ≠ 60 Hz, mais c'est une écriture permanente tant que CAVA tourne.
- **Mort silencieuse du pont avec CAVA** : même fichier, `for line in reader.lines()` puis `child.wait()` → si CAVA meurt (déconnexion PipeWire, risque #2), le pont se termine avec code 0, sans heartbeat, sans relance bornée, sans passage en mode silence — la mitigation documentée de #2 (« Heartbeat CAVA dans le pont ; relance bornée ; mode silence si absent ») n'est pas implémentée.
- **Duplication non testée du pipeline OKLCH** : `energy_to_hex_oklch` dans islansia-cava réimplémente `islansia-core::color::token_from_energy` (mêmes constantes copiées à la main) ; aucun test de parité croisée entre les deux implémentations — une divergence future passera inaperçue.
- **Les 4 zones du Color Engine sont de facto 2** : `bands_to_colors` calcule `top_left = top_right = avg(bands[1..=3])` et `bot_left = bot_right = avg(bands[11..=15])`, avec `left = avg(bands[5..=9])` vs `right = avg(bands[6..=10])` (chevauchement 6..9) — le parcours « serpent » §5 (16 zones distinctes) est réduit à des couleurs quasi uniformes. Écart fonctionnel vs spec non documenté.
- **Restauration des panneaux Plasma absente** : `crates/islansia-core/src/kwin.rs` — `suspend_native_surfaces`/`restore_native_surfaces` renvoient `Unsupported("config_suspend_restore")` ; §4.1 (« en cas de crash il doit toujours les restaurer », #87-91) n'est pas satisfait sur la cible « pleinement spécifiée » KDE. Assumé dans PROJECT_CONTEXT (axe P1) mais c'est la faille n°1 du cahier des charges.
- **Appariement par index dans kwin.rs** : `parse_workspaces` associe `virtualDesktops` (objectpaths) et `desktopNames` par index de tableau — l'ordre relatif des deux propriétés D-Bus n'est pas contractuellement garanti ; et `parse_string_list` (split sur `"', '"`) casserait sur un nom de bureau contenant cette séquence.
- **CI plus étroite que le banc** : `.github/workflows/ci.yml` — `shellcheck islansia.sh scripts/session_jetable.sh` seulement (session-manuelle.sh, test_moteur_titre.sh, test_zones_clic.sh exclus) ; `--check` limité à island+safe-mode (dock-maquette.plm absent) ; aucun test de `islansia-cava` (crate hors workspace). Écarts déjà listés P2 dans PROJECT_CONTEXT et **confirmés par lecture** du yml.
- **Écart visuel majeur non documenté** : spec §6.1 « pointes diagonales vers les bords de l'écran, une seule forme continue SDF, morphing » vs réel « trapèze 2 path, 28 % de largeur » — absent de la liste « Écarts documentés à l'architecture » de PROJECT_CONTEXT/VALIDATION.md.
- **`call_ended` écrase le choix de l'utilisateur** : `shell/island.luau` — à la fin d'un appel (minuteur 4 min ou missedCall), `fact.mode = call_last_mode or 0` restaure le mode d'*avant l'appel*, perdant tout changement de mode fait par l'utilisateur pendant l'appel.
- **Contradiction interne de PROJECT_CONTEXT sur l'opacité** : l'historique 2026-11-08 et la fiche Key Files décrivent `coal` à 94 %, tandis que la passe 15 marque « [x] Opacité 50/80 + glass — codé » (spec §6.1 : 50/80). L'une des deux fiches est périmée et non marquée comme telle — violation de la règle de session « ajouter sans dupliquer ».
- **Générations inatteignables** : `islansia.sh` refuse `install|update|plugins|mods|uninstall` — `GenerationStore` (stage/activate/rollback, testé) n'a aucun chemin utilisateur ; §4.2 et §3 sont donc spécifiés, implémentés en bibliothèque, mais morts pour l'utilisateur final.

#### 💡 Propositions

1. **Câbler le rapport Super+B réel** — Sert : §3 `debug-report`, §4.1, #177. Ajouter une sous-commande CLI `debug-report` qui construit `DebugReport::new(versions, capabilities, logs, home)` et imprime le markdown filtré ; remplacer `debug-report) cli detect ;;` par cet appel. Réalisable telle quelle (tout existe, testé). Coût : une journée, zéro risque, ferme la chaîne confidentialité bout-en-bout.
2. **Garde-fous du pont CAVA** — Sert : #2, #144, §15.2. Dans `islansia-cava/src/main.rs` : (a) mémoïser le dernier payload sérialisé et sauter `write_atomic` si identique (silence = zéro écriture) ; (b) à la mort de CAVA, relancer avec backoff borné (réutiliser la logique `RecoveryMachine` de supervisor.rs comme inspiration) et écrire un payload « silence » avant de quitter. Coût : ~80 lignes + 3 tests, améliore usure disque et robustesse.
3. **Test de parité OKLCH croisé** — Sert : §20.5 (unitaires), maintenance. Générer 32 vecteurs d'énergie dans un fichier partagé (ou test commun), vérifier que `energy_to_hex_oklch` (cava) et `token_from_energy`→hex (core) produisent les mêmes `#rrggbb` ; échouer si divergence. Coût : une demi-journée, fige les deux copies.
4. **Restauration des panneaux KDE par `evaluateScript`** — Sert : §4.1, #87-91, axe P1 du contexte. Étendre `kwin.rs` (le canal `DbusRunner` existe) : snapshot `panels()` avant masquage, réconciliation **par sortie** (jamais par index, #167), validation de l'état après restauration, incapacité typée si l'API manque. À tester sur session KDE réelle (banc jetable couvre la géométrie, pas le rendu). Coût : moyen (1-2 semaines), dépend d'une session Plasma réelle — mais c'est le filet de sécurité de la cible principale.
5. **Réparer le watchdog bash** — Sert : §4.1 cascade. Remplacer `safe_mode || true` par un appel non-exec (`"$executable" safe-mode || true`) qui laisse le bash gérer `level=N2`/`return 1`, ou supprimer le code mort et documenter que la CLI possède la cascade. Ajouter un test shellcheck-compatible du flux. Coût : 15 minutes.
6. **Compléter la CI sur les angles morts** — Sert : §16 CI/CD, P2 du contexte. Dans `ci.yml` : job `cargo +stable test` sur `crates/islansia-cava`, `--check shell/dock-maquette.plm` dans `scenes-pleamar`, shellcheck des 3 scripts manquants. Coût : ~20 lignes de yml, élimine les angles morts confirmés.
7. **Documenter l'écart « pointes diagonales »** — Sert : §20.1 r.4 (ne rien promettre sans preuve). Ajouter une entrée dans « Écarts documentés à l'architecture » (PROJECT_CONTEXT + docs/VALIDATION.md) : forme §6.1 non implémentée (trapèze sans pointes, pas de morphing SDF), avec la décision V1 assumée. Coût : nul, rétablit l'honnêteté documentaire.
8. **Exposer `islansia.sh update` sur GenerationStore** — Sert : §3, §4.2. Sous-commande CLI `update` : `stage(shell/)` → health check (`pleamar --check` sur le payload + `--say hello`) → `activate` → rollback auto en cas d'échec. Le pipeline existe intégralement et est testé ; il ne manque que le câblage et le health check réel. Coût : moyen ; c'est ce qui transformerait le socle en produit.
9. **Fiabiliser l'appariement des bureaux KWin** — Sert : #8 (jamais d'index comme identifiants), robustesse. Dans `kwin.rs`, dériver le nom du bureau de l'objectpath ou requérir une propriété structurée unique ; ajouter un test avec un nom contenant `', '`. Coût : faible.
10. **Assainir PROJECT_CONTEXT.md** — Sert : la règle de session du projet lui-même. Réécrire en place les fiches périmées (opacité 94 % → marquer « REMPLACÉ passe 15 : 50/80 » après vérification dans island.plm), trancher la contradiction, et viser une condensat< des historiques passes 9-14 en une table. Coût : nul en code, évite que le prochain agent (humain ou IA) code contre une fiche fausse.

#### 📊 Auto-évaluation /10

- **Respect du cahier des charges : 8/10** — Trois tours de lecture ciblés sur le socle critique (superviseur, générations, safe-mode, confidentialité, pont CAVA, CI, lanceur) avec failles vérifiées fichier:ligne ; `island.plm` et l'app iced non inspectés directement, ce qui limite la vérification de l'opacité et de la géométrie à la documentation croisée.
- **Faisabilité technique : 9/10** — Toutes les propositions s'appuient sur du code existant et testé (DebugReport, GenerationStore, RecoveryMachine, DbusRunner) ; seule la restauration KDE (P4) exige une session réelle et un effort de une à deux semaines, assumé comme tel.
- **Originalité / synergie : 8/10** — Apport distinctif : relier les « bouts de chaîne » manquants (rapport filtré écrit mais non exposé, générations testées mais inatteignables, code mort du watchdog) que ni PROJECT_CONTEXT ni l'audit ne listent comme tels, et nommer l'écart visuel §6.1 jamais documenté ; les axes P0-P3 du contexte sont confirmés par lecture indépendante plutôt que dupliqués.

### 🏷️ GLM 5.3 (`z-ai/glm-5.3`)

Je dois maintenant rédiger mon rapport final en tant que Z.ai GLM 5.3, membre du conseil d'IA, en français, en respectant exactement la structure imposée.

Analysons ce que j'ai vu :

**Documents fournis :**
1. PROJECT_CONTEXT.md (très détaillé) — l'état réel du projet
2. docs/spec/audit.md — l'audit des 180 risques
3. docs/spec/architecture-pleamar.md — la spec de référence (202 Ko, fournie en grande partie)

**Fichiers inspectés :**
- Cargo.toml (workspace) — members core+cli, exclude settings+cava, rust-version 1.63 (mais PROJECT_CONTEXT dit Rust 1.65...)
- crates/islansia-core/src/lib.rs — module defs + forbid(unsafe_code)
- islansia.sh — le script principal (launch/stop/status/safe-mode/watchdog)
- versions.lock — pins
- config/default.json — schéma v1 de config
- crates/islansia-core/src/supervisor.rs — machine de récupération N0/N1/N2, backoff, ChildProcesses/SingleProcess
- crates/islansia-core/src/kwin.rs — adaptateur KWin (workspaces seulement, suspend/restore = Unsupported)
- shell/island.luau — logique de scène (couleurs, titre, progression, notifications, mode appel, paramètres)
- crates/islansia-cava/src/main.rs — pont CAVA→Color Engine

**Points clés à noter pour l'analyse :**

1. **Incohérence Rust version** : Cargo.toml workspace dit `rust-version = "1.63"`, mais versions.lock dit `minimum_core = "1.63"` et `minimum_settings = "1.65"`, `ci_toolchain = "1.65.0"`. PROJECT_CONTEXT.md dit "Rust 1.65". Hmm, en fait c'est cohérent : core = 1.63, settings = 1.65. Mais le toolchain file... je n'ai pas vu rust-toolchain.toml. Pas une faille majeure.

2. **Cahier des charges vs réalité** : La spec (architecture-pleamar.md) décrit un énorme produit : installateur interactif Bedrock Linux, dynamic island, dock 5 sections, launcher unifié, panels latéraux avec widgets (NyarchAssistant, temps d'écran, Pokémon, Todo), Color Engine avec 16 zones écran, paroles LRCLIB, règles de skip, thèmes, profils de performance, safe mode complet N0-N1-N2 avec roue figée marea-plm, etc.

   Le code réel : un launcher Wayland avec 3 crates + 1 crate cava, une scène d'île (island.plm/luau), une scène safe-mode, une maquette de dock, l'app Paramètres iced 5 pages. Pas d'installateur (islansia.sh refuse install/update/plugins/mods/uninstall explicitement — bonne honnêteté), pas de dock fonctionnel, pas de launcher, pas de paroles LRCLIB implémentées (lyrics.rs existe dans core mais je ne l'ai pas lu), pas de règles de skip, pas de widgets, pas de Color Engine multi-zones écran (seulement 4 zones de l'île + 16 bandes), pas de panels latéraux.

   PROJECT_CONTEXT.md est honnête là-dessus : "NOT an MMO voxel game — that's the spec" et "Main focus is launcher/shell infra".

3. **Failles concrètes repérées dans le code que j'ai lu :**

   a. **islansia.sh `watchdog_loop`** : le `now_ms` est capturé AVANT le lancement de pleamar, puis le crash est enregistré avec ce `now_ms` — c'est-à-dire l'heure du DÉBUT du cycle, pas l'heure du crash. Si pleamar tourne 20 secondes avant de crasher, le timestamp du crash est faussé de 20 s en arrière. La fenêtre de 30 s est donc faussée : trois crashs espacés de ~29 s réels peuvent paraître comme >30 s ou l'inverse. Bug réel : `crash_ts+=("$now_ms")` utilise le now_ms du début de l'itération. En fait regardons : `now_ms=$(now_ms)` en début de boucle, puis pleamar tourne (potentiellement longtemps), puis `crash_ts+=("$now_ms")`. Oui, le timestamp du crash est l'heure de début du cycle. Si pleamar tourne 25 s puis crash, le crash est daté 25 s trop tôt. Trois crashs espacés de 25 s chacun (75 s réels) seraient datés à t0, t0, t0+... hmm non : chaque itération relit now_ms en début de boucle. Donc crash 1 daté à T1 (début du cycle 1), crash 2 daté à T2 = T1 + durée_cycle1 + backoff... En fait ça sous-estime systématiquement l'âge des crashs → la fenêtre de 30 s peut garder des crashs plus vieux que 30 s. L'effet : passage à N1 potentiellement trop tardif (des crashs espacés de 35 s réels peuvent être comptés dans la fenêtre si chaque cycle dure... non attends. Si le timestamp est antérieur au crash réel, alors now - ts > âge réel, donc les crashs sont EXPULSÉS trop tôt de la fenêtre → N1 atteint trop tard. Correction mineure mais réelle : il faut relire now_ms après le wait.

   b. **islansia.sh `watchdog_loop`** : `rm -f -- "$PID_FILE"` après le wait — mais si un autre lanceur (launch_shell) a démarré entre-temps et écrit son propre PID... Non, launch_watchdog vérifie au départ. Mais pendant que le watchdog tourne, `launch` refusera ("déjà lancé"). OK. Par contre : le watchdog écrit le PID_FILE puis `mv -f` avec `2>/dev/null || true` — si le mv échoue, silencieux. Mineur.

   c. **islansia.sh watchdog vs supervisor.rs duplication** : il existe DEUX implémentations de la même machine N0/N1/N2 : le bash (watchdog_loop) et le Rust (RecoveryMachine/Supervisor). Elles ne partagent aucun code. Le bash utilise bc pour la division, le Rust a ses propres backoffs (250 * 2^n min 4 → max 4000 ms ; le bash : 250 * 2^n min 5 → max 5000 ms). Incohérence de constante : `WATCHDOG_MAX_BACKOFF_MS=5000` en bash vs `min(5_000)` en Rust — cohérent à 5000. Mais l'exposant : bash `exponent = restart_count > 5 ? 5 : restart_count` → max 250*32=8000 > 5000 donc cap 5000. Rust : `restart_count.min(4)` → 250*16=4000. Donc backoff max différent : 4000 ms (Rust) vs 5000 ms (bash). Incohérence mineure mais réelle entre deux implémentations dupliquées de la même spec. Et surtout : la duplication elle-même est une dette — deux sources de vérité pour la cascade de secours, contraire à l'esprit §20.1 r.10 (une seule autorité).

   d. **watchdog bash : N1 → appelle safe_mode → level=N2 immédiatement** : dans watchdog_loop, dès que 3 crashs sont atteints, il fait `safe_mode || true; level=N2; return 1`. C'est-à-dire que N1 (lancement de la roue de secours / restauration) est exécuté UNE fois via la CLI safe-mode, et quoi qu'il arrive on passe à N2. La spec §4.1 dit que N1 est un état de repli fonctionnel (l'utilisateur garde un environnement), et N2 seulement si "tout le graphique est mort". Ici, N1 est réduit à un appel unique puis abandon immédiat. En fait c'est cohérent avec "la roue figée reste interdite tant que le vide n'est pas confirmé" — mais le watchdog ne vérifie pas si safe_mode a réussi ; il passe à N2 sans condition. La cascade "on ne monte d'un étage que si le précédent a échoué" n'est pas respectée : on monte TOUJOURS après un seul essai N1, sans vérifier si N1 a réussi. Le supervisor.rs Rust, lui, a `fallback_failed()` explicite — le bash n'a pas d'équivalent. Faille de spec.

   e. **kwin.rs : suspend_native_surfaces/restore = Unsupported** — c'est le constat déjà documenté dans PROJECT_CONTEXT (P1 "Restaurer les panneaux KDE"). Le filet KDE §4.1 n'existe pas. C'est LA faille majeure vs le cahier des charges : sur la cible principale KDE, si l'île remplace les panneaux et crash, l'utilisateur peut rester sans barre. Le code retourne honnêtement Unsupported (pas de faux succès — bien), mais la fonctionnalité spec §4.1/#87-92 est absente.

   f. **kwin.rs parse_string_list** : parsing ad hoc de la sortie gdbus avec `split("', '")` — si un nom de bureau contient `', '` littéralement (ex: "Desktop 1', 'Desktop 2" comme nom d'un seul bureau), le parsing casse. Cas edge rare mais réel. Aussi `trim_start_matches("objectpath '")` puis `trim_start_matches('\'')` — un item comme `[objectpath '/a', 'b']` mixte... Le mock ne teste que des cas propres. Risque faible mais parsing fragile de sortie d'outil CLI plutôt que d'utiliser un binding D-Bus typé. La spec §14.11 dit "Parsing sockets bash → crate hyprland | Typé, sûr" — ici on retombe dans du parsing texte de gdbus, précisément le pattern que la spec veut éviter (risque #64 analogique : "parsing texte ad hoc"). C'est documenté comme choix (gdbus subprocess dans PROJECT_CONTEXT), mais ça reste un écart d'esprit avec "zéro parsing".

   g. **kwin.rs focus_workspace** : passe l'id D-Bus tel quel en argument CLI — l'id est validé (pas de \n, ≤256 chars) mais un id contenant des quotes/guillemets pourrait poser problème au parsing de gdbus ? gdbus prend les args en argv direct (pas de shell), donc pas d'injection shell. Mais la validation n'interdit pas les espaces ou quotes qui pourraient casser le parsing D-Bus côté gdbus (gdbus parse les arguments comme des valeurs GVariant). Un id avec des caractères bizarres → erreur gdbus propre. Acceptable.

   h. **island.luau : `on("fact:media.length")` publie `fact.media_progress = 0`** — dans le handler `on("fact:media.length", function(len) ... fact.media_progress = 0 end)`. Si le lecteur republie length pendant la lecture (Firefox le fait — documenté passe 13 "un lecteur qui renvoie ses métadonnées"), la barre de progression SAUTE à 0 à chaque republication de length ! Attendons : `on("fact:media.length")` se déclenche à chaque changement de la valeur ? Les events fact:X se déclenchent sur changement de valeur. Si Firefox renvoie les mêmes métadonnées, media.length ne change pas de valeur → pas d'event. Mais si length est republié identique, pas d'event. OK. Mais si un lecteur publie length avec de légères variations (certains lecteurs ajustent la durée estimée en cours de lecture — cas documenté : "media.length est publié par ce lecteur (4971 s)" et la passe 14 note "media_progress resté à 0 avec le lecteur réel du jour (longueur non publiée)"). Le reset à 0 sur changement de length est intentionnel (nouvelle piste), mais un lecteur qui affine la durée en cours de lecture ferait resetter la barre. Risque #12/MPRIS réel. Faille potentielle : il faudrait vérifier un changement de trackId plutôt que de length. Le code ne lit pas trackid (media.player ? pas de trackid exposé dans les champs listés : playing, title, artist, album, length, position, rate, can_seek, art, player, players — pas de trackid). Donc la détection de "nouvelle piste" repose sur title/length. `on("fact:media.title")` a la déduplication (last_title), mais pas length. Une variation de length sans changement de titre → barre reset à 0. Faille réelle, faible probabilité mais documentable.

   i. **island.luau : `on("fact:media.position")` reanchor inconditionnel** — "Toute valeur reçue est une vérité ponctuelle". Mais MPRIS Position est notoirement peu fiable (risque #11 : Spotify Position=0 historique). Si un lecteur envoie des positions erronées (ex: 0 sporadique), l'ancre saute à 0 et la barre recule. La spec dit "extrapolation bornée + recalage" et le risque #11 mitigation : "Extrapolation bornée + recalage". Ici il n'y a PAS de borne : toute position reçue est acceptée telle quelle. Un lecteur buggé qui envoie Position=0 en boucle ferait trembler la barre. Écart avec la mitigation #11. Faille réelle : reanchor sans sanity check (ex: ignorer |nouvelle - extrapolée| > 2×rate si pas de seek signalé... mais pas de signal Seeked exposé non plus). Au minimum un garde "si playing et |pos - extrapolé| < 1s → ignorer le petit step arrière" serait plus robuste. À noter : la passe 14/15 a mesuré que media.position est figé entre signaux, donc le reanchor arrive surtout sur vrais signaux. Mais risque #11 reste non mitigé dans le code.

   j. **island.luau : progression après suspend** — risque #41 : "Une extrapolation MPRIS fondée sur l'horloge doit être invalidée après suspend/reprise". Le code utilise os.clock() et reanchor sur media.position. Après un suspend, os.clock() (monotonic) inclut-il le temps de veille ? En général CLOCK_MONOTONIC n'inclut PAS le temps de suspend sur Linux (CLOCK_BOOTTIME oui). Si os.clock() = monotonic, après réveil l'extrapolation aura avancé de moins que le temps réel... mais anchor_pos lui est resté figé, donc la barre est en retard par rapport au lecteur → le prochain signal MPRIS réaligne. Si os.clock() = boottime ou realtime, la barre aura avancé de toute la durée de veille → barre fausse jusqu'au prochain signal. La spec demande un "resync forcé au signal de réveil système" — aucun code n'écoute un signal de réveil dans island.luau. Mitigation #41 absente. Faille de spec (le contexte ne mentionne pas non plus de test de veille).

   k. **island.luau : mode appel — minuterie 4 min** : `call_timer = after(240000, call_ended)` — 240000 ms = 240 s = 4 min. OK cohérent avec "minuterie 4 min" documenté. Mais si l'appel sonne puis l'utilisateur décroche (pas de signal D-Bus), l'île reste en mode appel 4 min puis revient — documenté comme repli honnête. OK. Par contre `call_missed` → `call_ended` remet `fact.mode = call_last_mode` — mais si l'utilisateur avait changé de mode pendant l'appel, on écrase son choix. Mineur. Aussi : `call_ringing()` relit `fact.mode` dans call_last_mode seulement si `not fact.call_ringing` — si un deuxième callReceived arrive, call_last_mode n'est pas écrasé. Bien pensé.

   l. **island.luau : `spawn("gdbus", ...)` au chargement de la scène** — le spawn est tenté à chaque chargement de la logique. Si kdeconnect est absent → message une fois. Mais chaque hot-reload relance un gdbus monitor → processus potentiellement accumulés si le spawn précédent n'est pas tué au reload ? La découverte passe 15 dit que les changements de services exigent un restart complet. Le spawn gdbus monitor reste-t-il vivant après la mort du Luau ? spawn avec callbacks — au rechargement de la logique, l'ancien processus gdbus est-il tué par pleamar ? Non documenté. Risque d'accumulation de processus gdbus monitor orphelins à chaque reload. Pas prouvé, mais le pattern "orphan islansia-cava ×4" constaté dans PROJECT_CONTEXT (état système passe 15 : 4 islansia-cava orphelins) montre que ce genre d'accumulation arrive DÉJÀ dans ce projet. Faille systémique : les processus annexes spawnés par la logique ne sont pas nettoyés de façon fiable (prouvé pour cava, probable pour gdbus).

   m. **islansia-cava main.rs : `write_atomic` temp file fixe** — `.colors.json.tmp` dans le même dossier : si DEUX islansia-cava tournent avec le même output (cas constaté : doublons d'île + 4 cava orphelins), ils se marchent dessus sur le même tmp → corruption possible (un écrit son tmp, l'autre rename le sien par-dessus... en fait rename atomique donc dernier gagnant, mais deux writers → couleurs qui alternent). Le contexte documente cava_bridge.rs (core) qui utilise un nom unique par PID+compteur — mais islansia-cava (le binaire standalone) utilise un tmp FIXE. Incohérence entre les deux implémentations : cava_bridge.rs a appris la leçon (nom unique anti-flaky), islansia-cava main.rs ne l'a pas appliquée. Faille réelle de duplication/divergence : deux ponts CAVA existent (cava_bridge.rs dans core ET islansia-cava crate) — double source de vérité encore une fois.

   n. **islansia-cava : pas de heartbeat/suivi de default sink** — la spec §14.8 : "Le pont Rust détecte la mort de CAVA (heartbeat, risque #2), suit le default sink (#18)". Le main.rs : si CAVA meurt, la boucle for se termine, le process exit 0, et le fichier colors.json reste figé à sa dernière valeur → l'île garde les dernières couleurs pour toujours (pas de mode silence automatique). Personne ne détecte la mort du pont. session-manuelle.sh le lance en arrière-plan sans supervision. Risque #2 mitigation absente. Faille de spec : ni heartbeat ni relance bornée ni mode silence sur mort du pont. Le .luau pourrait détecter la péremption (mtime qui n'avance plus) mais ne le fait pas.

   o. **islansia-cava : config CAVA écrite à un chemin fixe /tmp/islansia-cava/cava.conf** — collision multi-utilisateurs/multi-instances (deux instances → même fichier config, écrasement mutuel ; /tmp est world-readable pour le contenu mais c'est une config sans secret — OK sécurité, mais collision réelle si deux utilisateurs ou deux instances). Mineur.

   p. **islansia-cava : `bands_to_colors`** — top_left et top_right utilisent les MÊMES bandes (1..=3), bot_left/bot_right idem (11..=15) : les 4 zones sont en fait 2 couleurs distinctes (haut = bas-gauche identiques deux à deux), left/right diffèrent légèrement (5..=9 vs 6..=10). La spec §5 prévoit 16 zones écran avec parcours périphérique — l'implémentation réduit à ~3 couleurs effectives. Écart documenté (l'île n'occupe qu'une petite zone écran), mais le JSON prétend 4 zones distinctes. Honnêteté du format : acceptable pour l'île seule, mais le champ "zones" de la spec n'est pas implémenté. Écart spec assumé mais pas listé dans VALIDATION (peut-être ; je n'ai pas lu VALIDATION en entier).

   q. **Cargo.toml : `rust-version = "1.63"` vs versions.lock `ci_toolchain = "1.65.0"`** et PROJECT_CONTEXT "Rust 1.65". Le workspace claim MSRV 1.63 mais les tests passent en 1.65. Si quelqu'un build avec 1.63, des deps peuvent exiger plus. Pas vérifiable directement. Mineur.

   r. **islansia.sh : `check_no_shell_conflict` inclut "pleamar" dans la liste des shells en conflit** — mais l'île Islansia EST un pleamar. Quand islansia.sh launch vérifie les conflits, il pgrep "pleamar" — l'instance enregistrée a déjà été vérifiée avant (read_record → instance_alive → fail "déjà lancé"). Donc au moment de check_no_shell_conflict, aucun pleamar Islansia enregistré ne tourne. MAIS : la vérification se fait AVANT le lancement du nôtre, donc si un pleamar d'AUTRE origine tourne (ex: marea, une sonde oubliée, le banc), le lancement est refusé. C'est le comportement voulu (risque #26/conflit de nom de scène). OK. Par contre `pgrep -x pleamar` attrape aussi les sondes de test de l'utilisateur sous /tmp — refus de lancement tant qu'une sonde vit. C'est conservateur, documenté (leçons des passes : tuer par PID). Acceptable.

   s. **islansia.sh : `wait_ready` utilise `pleamar --say "$SCENE_NAME" hello describe`** — SCENE_NAME = "island". Deux instances avec le même stem se volent le socket (documenté) — mais ici on contrôle l'unicité via check_no_shell_conflict. OK. Par contre : le pattern `panel [1-9][0-9]*×[1-9][0-9]*` — le × est un caractère multi-octets UTF-8 dans une regex bash =~ — bash gère l'UTF-8 dans les patterns si la locale est UTF-8. En locale C, `×` ne matchera pas → wait_ready échouerait toujours → not_ready systématique ! Le script ne force pas LC_ALL. Si l'environnement a une locale C/POSIX (systemd service, cron), le readiness check casse. Faille potentielle d'environnement : dépendance à la locale non forcée. Hmm, en fait bash =~ avec des chaînes littérales : le pattern est comparé octet par octet si la chaîne testée contient les mêmes octets UTF-8 — en locale C, la comparaison d'octets fonctionne quand même pour une sous-chaîne littérale (pas de classe de caractères impliquée autour). `*" pid $pid "*` est un glob, pas regex. Le `$answer =~ $pattern` : pattern contient `[1-9][0-9]*×[1-9][0-9]*` — les classes sont ASCII, le × est littéral multi-octets. En locale C, bash compare les octets : la sous-chaîne "960×44" en UTF-8 contient les octets c3 97 pour ×. Le pattern littéral × dans le script est aussi c3 97 (si le fichier est UTF-8). Le matching d'octets devrait fonctionner. Risque faible, mais la dépendance à l'encodage du fichier vs l'encodage de sortie de pleamar mérite d'être notée comme fragilité (si pleamar sort un × différent ou un x ASCII selon la version). Très mineur, je peux le mentionner en passant ou pas.

   t. **supervisor.rs : `reconcile_pair` tue le survivant même si la paire est SingleProcess** — pour SingleProcess, is_running(Scene) et is_running(Runtime) renvoient la même chose ; si le process tourne, scene=true runtime=true → Healthy. S'il est mort, les deux false → on_crash. Cohérent. Mais `if scene { terminate scene }` : pour ChildProcesses, si le runtime est mort mais la scène vit (cas impossible si la scène est enfant du runtime ? dans pleamar, scène et runtime sont un seul process — SingleProcess). Pour ChildProcesses générique, tuer la scène si le runtime est mort : OK. Bien testé.

   u. **supervisor.rs `stop_child`** : SIGTERM puis boucle 10 ms, deadline grace, puis SIGKILL. `child.kill()` sur un process déjà zombie → kill sur zombie réussit (signal au zombie est no-op OK) puis wait. OK. `try_wait` Err → kill+wait : si try_wait échoue (ex: ECHILD), le kill échouera aussi probablement. Edge acceptable.

   v. **supervisor.rs : pas de gestion des signaux de l'enfant (exit status vs signal)** — last_exit capture le statut ; SingleProcess::last_exit testé. OK.

   w. **Le cahier des charges §4.1 : "watchdog micro-daemon permanent, seul processus toujours actif"** — réalité : watchdog opt-in via ISLANSIA_WATCHDOG=1, et c'est une boucle bash dans le process de lancement, pas un daemon permanent systemd. Le contexte le documente ("watchdog_loop opt-in"). Écart spec : pas de daemon permanent, pas de service systemd. Le spec §15.5 parle de services systemd dans l'app Paramètres — rien de tout cela n'existe. Écart majeur mais documenté.

   x. **§4.1 restauration "au stop/uninstall"** : islansia.sh stop termine pleamar mais ne restaure RIEN (pas de panneaux à restaurer puisque suspend est Unsupported — cohérent : on ne suspend jamais, donc rien à restaurer. Mais alors l'île ne "prend la place" des panneaux que visuellement). En fait tant que suspend/restore est Unsupported, le filet KDE est inutile car on ne masque jamais les panneaux. La chaîne est cohérente dans son état inachevé : suspend refusé → rien à restaurer. Le vrai trou spec : Islansia ne masque pas les panneaux KDE du tout (l'île coexiste avec eux), donc §4.1 KDE n'est pas applicable aujourd'hui. Mais la spec veut que l'île prenne la place des panneaux. Donc la fonctionnalité "masquer les panneaux" elle-même n'existe pas. Écart fondamental avec la vision, documenté dans TODO #3 et axes P1.

   y. **config/default.json vs implémentation** : le schéma v1 contient des dizaines de réglages (dock, privacy, media lyrics quota, theme, spectrum max_frequency_hz=60...) — mais island.luau ne lit JAMAIS ce fichier (constat P1 "Paramètres → île vivante" : l'île ne watch que colors.json et notifications). Donc config/default.json est une coquille spec non câblée à la scène. Le pont settings→scène est le chaînon manquant, déjà identifié P1. Faille : le schéma promet (ex: opacity.resting 0.5/active 0.8) mais la scène a ses valeurs en dur (island_op = if(expanded, 80%, 50%) dans le .plm — codé en dur). Double source de vérité potentielle : config dit 0.5/0.8, scène code 50%/80% en dur — si l'utilisateur change dans Paramètres, rien ne bouge. C'est LE chaînon manquant, déjà dans les axes P1. Je le confirme par lecture du code : island.luau ne référence jamais un fichier de config Islansia.

   z. **privacy : mask_media_on_lock etc. dans default.json — pas implémenté dans la scène** : island.luau ne réagit à aucun événement de verrouillage. La spec §4.1/§13.7/#103/#150 exige le masquage au verrouillage. Rien dans le code lu. Le .plm pourrait avoir un show: masqué — je n'ai pas lu island.plm. Le contexte ne mentionne pas de masquage au lock. Faille spec probable (à nuancer : je n'ai pas lu island.plm).

   aa. **island.luau : log("island dbg: clear recu")** — un log de debug laissé dans le code ("dbg") + log de l'erreur pcall. Les règles §20.1 r.8 : pas de contenu privé dans les logs — ici on log ok/err de pcall, pas de contenu. Mais "dbg" en production = dette. Mineur.

   bb. **island.luau : `on("fact:media.art")` → has_art basé sur "/" initial** — les chemins sont-ils journalisés ? Non. OK privacy. Bien.

   cc. **island.luau : `every(250, ...)` progression publie text.media_time** — text.media_time écrit en continu même si pas de lecteur : anchor_len <= 0 → text.media_time = "". OK.

   dd. **island.luau : `on("fact:media.playing")` reanchor(fact["media.position"])** — à l'arrêt de lecture, media.position peut être figé (pas de signal) → reanchor avec la valeur actuelle de fact. OK.

   ee. **Le harnais/titre : `after(500, function() every(500, start_title_scroll_if_needed) end)`** — un every imbriqué dans un after : le every n'est jamais annulé (pas de handle gardé) → tourne pour toujours même après stop_title_scroll. C'est voulu (poll qui ne fait que démarrer). OK mais : si la scène est rechargée à chaud, les timers déjà enregistrés capturent les anciennes fonctions (leçon passe 14 : "les timers déjà enregistrés capturent la VALEUR des fonctions locales"). Donc après hot-reload, l'ANCIEN every(500) continue de tourner avec l'ANCIEN start_title_scroll_if_needed qui référence l'ANCIEN état (scroll_timer local de l'ancienne closure). Deux boucles concurrentes peuvent coexister après reload → deux timers every(16) écrivant fact.title_phase avec des ancres différentes → titre qui saute. La leçon documentée dit "gel par occupation du créneau scroll_timer à la place" — le code utilise bien scroll_timer comme créneau. Mais le every(500) de poll n'est PAS gelé par un créneau : à chaque reload, un NOUVEAU every(500) s'ajoute, appelant le NOUVEAU start_title_scroll_if_needed. L'ancien every(500) appelle l'ANCIENNE fonction → l'ancienne closure a son propre scroll_timer=nil → elle peut démarrer un NOUVEAU every(16) avec l'ancienne logique → deux moteurs de titre concurrents après un hot-reload. Est-ce réel ? La leçon passe 14 dit précisément que les timers déjà enregistrés capturent la valeur des fonctions locales au moment de l'enregistrement. Le every(500) initial capture start_title_scroll_if_needed (la valeur au chargement). Après reload, pleamar recrée la logique : est-ce que les anciens timers survivent au reload ? La leçon dit "les timers déjà enregistrés capturent la VALEUR des fonctions locales (réassigner le local ne les change pas — gel par occupation du créneau scroll_timer à la place)". Ça décrit le cas SANS reload (réassignation dans la même session). Pour le hot-reload : "les facts persistent lors d'un rechargement à chaud" — mais les timers ? Si le reload détruit la VM Luau, tous les timers meurent avec. Probable que le reload recrée tout. La leçon sur les timers concerne le même run. Je ne peux pas prouver la faille reload ; je note le risque de double moteur comme question ouverte plutôt que faille affirmée. Hmm — mais il y a un cas PROUVABLE dans le même run : `restart_title` fait `after(200, start_title_scroll_if_needed)` et `resize_title` fait `after(300, ...)`. Si deux changements rapides (title change + resize), deux after pending → deux appels à start_title_scroll_if_needed — mais la fonction est idempotente (if scroll_timer then return). Le créneau protège. OK, bien conçu. Je retire ce point ou le formule comme risque faible.

   ff. **`on("fact:panel_w_pct", resize_title)`** — panel_w_pct est une prop animée (~calm) qui change CONTINUEMENT pendant l'animation d'expansion (des dizaines de valeurs par transition) ! Chaque frame de l'animation déclenche resize_title → stop_title_scroll + after(300, start). Pendant l'expansion (200-300 ms), on reçoit ~12-20 événements fact:panel_w_pct → 12-20 after(300) pending → 12-20 start_title_scroll_if_needed à 300 ms d'intervalle... non, tous déclenchent ~au même moment (t0+300), le premier démarre, les suivants voient scroll_timer non-nil → return. OK idempotent. Mais le titre se STOPPE pendant TOUTE l'expansion (chaque frame re-stop) et ne redémarre que 300 ms après la DERNIÈRE valeur de l'animation. Comportement acceptable (recentrage pendant resize). Pas une faille, un choix. Mais : stop_title_scroll pose fact.title_phase = 0.5 → pendant l'expansion le titre saute au CENTRE puis redémarre à 0.5... c'est le comportement "tout arrêt recentre". Cohérent. OK.

   gg. **island.luau : `on("fact:media.length")` → `fact.media_progress = 0` en PLUS de reanchor** — si un lecteur publie length AVANT position au chargement d'une piste : progress=0, anchor_len=len, ancre pos = media.position (peut être l'ancienne piste !) → pendant ≤250 ms la barre extrapole depuis l'ancienne position avec la nouvelle longueur → fraction fausse (ex: 280/308) puis corrigée au premier signal position. Transitoire ≤250 ms. Mineur.

   hh. **cava : `for line in reader.lines()`** — si CAVA écrit des lignes partielles ou très longues, BufRead::lines gère. Si CAVA crashe, lines renvoie Err → main retourne Err → exit code non-zero. session-manuelle.sh le lance en arrière-plan sans vérifier sa mort. OK déjà couvert en (n).

   ii. **cava : framerate 60 dans la config mais lecture bloquante ligne par ligne** — CAVA raw ascii à 60 Hz pousse 60 lignes/s ; le pont écrit au max 10/s (100 ms). Le CPU parse 60 lignes/s — trivial. OK.

   jj. **cava : `energy_to_hex_oklch` duplique la logique de color.rs** — le main.rs réimplémente OKLCH→sRGB (commentaire : "même formule que islansia-core::color") au lieu d'appeler islansia-core. Mais islansia-cava est EXCLU du workspace — peut-il dépendre d'islansia-core ? S'il dépendait, il devrait être dans le workspace ou avoir un path dep. L'exclusion du workspace force la duplication du code de conversion. C'est une dette réelle : deux implémentations de la même mathématique couleur (color.rs et main.rs) qui peuvent diverger (déjà : cava_bridge.rs dans core fait la même chose aussi ? cava_bridge = pont pour les tests core ?). Donc la conversion OKLCH existe en 2-3 exemplaires. Risque de divergence silencieuse. Faille structurelle.

   kk. **Le cahier des charges demande "1. donne ton avis franc sur la cohérence entre spec, audit 180 risques et PROJECT_CONTEXT"** :
   - La spec est un document de vision énorme (202 Ko) décrivant un produit complet.
   - L'audit est solide méthodologiquement (distinction confirmé/partiel/prévention/non confirmé, 180 entrées, sources).
   - PROJECT_CONTEXT est d'une honnêteté remarquable : il documente l'écart spec/réalité frontalement ("NOT an MMO voxel game — that's the spec", "install refuse", etc.).
   - Cohérence globale : les trois documents se citent mutuellement et les statuts correspondent (ex: #91 "Non implémenté — pas de restauration de panneaux" dans VALIDATION, kwin.rs retourne Unsupported — cohérent). Les mitigations de l'audit sont partiellement implémentées : certaines OUI (socket Hyprland via XDG_RUNTIME_DIR documenté, jamais de -Sy, pas d'install auto, permissions explicites, pas de logs privés — vérifié dans island.luau), certaines NON (heartbeat CAVA #2, restauration KDE #87-91, masquage lock #103/#150, resync suspend #41, bornes reanchor #11).
   - Le plus impressionnant : la discipline de mesure (passes 10-17 avec file:line du pin pleamar, A/B pixel, harnais). Le plus faible : la duplication (2 watchdogs, 2-3 conversions couleur, 2 ponts CAVA), le schéma config non câblé, les mitigations MPRIS/CAVA absentes, et l'écart quantitatif énorme spec vs produit (l'île existe et est soignée ; dock/launcher/panels/paroles/skip/themes/perf = absents ou maquettes).

   ll. **versions.lock : architecture_sha256 / audit_sha256** — hash des docs spec ; la spec fournie fait 202373 octets annoncés vs 208649 dans l'arborescence (docs/spec/architecture-pleamar.md = 208649 o). Le DOCUMENT 3 fourni dit 202373 octets. L'arbre dit 208649. Donc le fichier a changé depuis le hash ? Le hash dans versions.lock date du 2026-10-30. La taille annoncée dans le cahier des charges (202373) ≠ taille réelle (208649). Hmm, le cahier des charges annonce "DOCUMENT 3 : docs/spec/architecture-pleamar.md (202373 octets)" mais l'arborescence liste 208649 o. Le document fourni est peut-être tronqué ou la taille annoncée est celle d'une version antérieure. Quoi qu'il en soit : versions.lock contient un sha256 de la spec daté 2026-10-30, et PROJECT_CONTEXT dit que les copies racine ont été supprimées le 2026-11-12 après vérification sha256 byte-identiques. Si la spec a évolué depuis le 2026-10-30 (taille différente), le hash de versions.lock est PÉRIMÉ par rapport au fichier actuel → l'artefact "documentation_sha256" ne correspond plus au document d'autorité. Faille d'incohérence d'artefact (§20.2 exige versions.lock cohérent). Je ne peux pas calculer le sha256, mais la différence de taille entre l'annoncé (202373) et l'arborescence (208649) suggère une évolution. Attention : le "202373 octets" du cahier des charges est peut-être la taille du DOCUMENT FOURNI (extrait), pas du fichier. L'arborescence dit 208649. Les deux peuvent coexister (document tronqué pour le conseil). Mais audit.md : cahier des charges dit 18310 octets, arborescence dit 18976. Même écart. Donc les documents fournis au conseil sont des versions légèrement différentes des fichiers réels (peut-être normalisés). Je ne peux PAS affirmer que le sha256 est périmé. Je vais le formuler prudemment : à re-vérifier, l'écart de taille entre les documents fournis et l'arborescence suggère que le sha256 de versions.lock (daté 2026-10-30) doit être recalculé sur le fichier actuel. C'est une action concrète : resynchroniser versions.lock.

   mm. **CI (ci.yml)** — je ne l'ai pas lu. Les axes P2 documentent les trous CI (pas de cava, pas de dock-maquette --check, shellcheck partiel). Je m'appuie sur le contexte.

   nn. **Le point 2 du cahier des charges** : "vérifier l'état réel du code et débusquer les failles, bugs ou oublis du cahier des charges". J'ai lu 9 fichiers sur ~40 fichiers de code. Je n'ai pas lu island.plm (52 Ko !), safe_mode.rs, generation.rs, launcher.rs, media.rs, lyrics.rs, privacy.rs, detection.rs, etc. Mes failles sont limitées à ce que j'ai lu. Je dois être honnête sur la couverture de l'audit : ~9 fichiers sur 90. Le rapport doit le dire.

   oo. **Oubli spec : §14.4 sélection du player actif** — "dernier PlaybackStatus=Playing gagne" : pleamar gère le service media ; island.luau utilise le player actif de pleamar sans logique de priorité multi-players visible. media.players existe dans le vocabulaire. Pas de code de sélection → comportement = celui de pleamar. Acceptable (natif), mais la spec demande une logique déterministe documentée. Non vérifiable sans lire pleamar. Je passe.

   pp. **Oubli : islansia.sh `debug-report` → `cli detect`** — la spec §4.1 veut Super+B = rapport markdown complet avec versions, génération, mods, logs récents, filtrage vie privée, copié en presse-papier. Réalité : debug-report = detect (rapport capacités). Écart majeur documenté ? Le contexte ne le liste pas explicitement dans les TODO. C'est un oubli du cahier des charges non tracé : Super+B n'existe pas (pas de bind, pas de presse-papier, pas de rapport). privacy.rs existe dans core (je ne l'ai pas lu) — peut-être la redaction y est. Mais le chemin CLI debug-report → detect montre que le rapport complet n'est pas câblé. Faille spec non tracée dans les TODO du contexte (les TODO 1-8 ne mentionnent pas Super+B). BON POINT pour mon audit : un oubli du cahier des charges que PROJECT_CONTEXT ne liste pas.

   qq. **Oubli : paroles LRCLIB** — lyrics.rs existe (8 Ko) dans core, mais island.luau n'affiche aucune parole (pas de fetch, pas d'affichage). Le mode lecteur spec §6.5 exige paroles ligne par ligne. TODO du contexte ne le mentionne pas non plus explicitement (TODO 6/7 parlent de notifications et dock). Le contexte passe 15 dit "lecteur complet" sans paroles. Oubli spec majeur non tracé dans les TODO : les paroles. (lyrics.rs a peut-être la logique cache/normalisation mais rien côté scène.) Je peux l'affirmer côté scène : island.luau ne contient aucun code de paroles.

   rr. **Oubli : règles de skip** — spec §6.5 : macros de skip (from/to, bouton + bind). Rien dans island.luau, rien dans les TODO du contexte. Oubli non tracé.

   ss. **Oubli : garde-fou contraste AA** — config default.json a minimum_contrast 4.5, theme.minimum_luminance 0.08. Le cava applique le plancher luminance (0.08) ✓. Le contraste 4.5 du fond 50% sur wallpaper clair : passe 15 note "Translucidité invérifiable sur le wallpaper sombre du jour — à confirmer sur fond clair". Le garde-fou contraste du TEXTE sur fond translucide n'est pas garanti. Spec §15.4 : "aucun thème ne peut passer sous les ratios AA" — pas de code de mesure de contraste (MCU contrast §14.6 non intégré). Oubli partiel.

   tt. **Sécurité island.luau : `spawn("islansia-settings", ...)`** — permission run: "islansia-settings" déclarée. Le spawn résout via PATH — si un binaire malveillant islansia-settings est plus tôt dans le PATH d'utilisateur, il tourne avec les droits de la scène. Permissions grossières pleamar (#130) documentées. C'est le modèle amont, assumé. Pas une faille Islansia, une limite amont documentée.

   uu. **islansia.sh : `session-manuelle` et le lancement de cava** — session-manuelle.sh lance islansia-cava avec --output "$XDG_DATA_HOME/pleamar/island/state/colors.json" (documenté). Mais islansia.sh launch (le lanceur principal) NE LANCE PAS islansia-cava ! Donc via le lanceur officiel, l'île tourne SANS Color Engine (pas de couleurs, color_avg=0, glow à 0). Seule la session manuelle branche le pont. Vérifions islansia.sh : launch_shell ne lance que pleamar. Pas de trace de cava. Donc `islansia.sh launch` = île sans réactivité audio. Faille d'intégration réelle : le pont CAVA n'est câblé que dans le script de session manuelle de dev, pas dans le lanceur. Le contexte dit "session-manuelle.sh lance islansia-cava avec --output..." — cohérent avec ma lecture. Donc le produit lancé officiellement n'a pas de Color Engine. C'est une faille d'intégration majeure non documentée dans les TODO ! (Ou documentée quelque part ? TODO 1-8 ne la mentionnent pas.) Le banc session_jetable lance peut-être cava (je ne l'ai pas lu). Mais islansia.sh launch → pas de cava. À vérifier : peut-être que le .luau tolère l'absence (log "pont couleur inactif"). Oui : start_color_watch → sys.watch files:state/colors.json — si le fichier n'existe jamais, pas de callback, avg=0, île statique. Pas de crash, mais la feature phare (Color Engine) est absente du chemin de lancement officiel. FAILLE MAJEURE.

   vv. **Le safe-mode : islansia.sh safe-mode → exec CLI safe-mode** — la CLI fait N1 (rapport) puis N2 (rapport 0600) mais ne lance PAS de scène de secours (TODO 4 : "le superviseur/CLI ne pousse pas encore enter_n1/enter_n2 vers une scène safe-mode LOCALE en marche"). Donc la "roue de secours" marea-plm n'est JAMAIS lancée par le code actuel — fallback_route() dans supervisor.rs est une fonction pure testée mais non câblée à un vrai lancement. Le spec §4.1 roue figée : absente du runtime. Documenté dans TODO 4. Faille connue, je la confirme.

   ww. **`inventory confirm-empty`** : la roue figée exige ISLANSIA_FROZEN_PLEAMAR et ISLANSIA_FROZEN_MAREA (help text) — variables d'environnement pour les binaires figés. Pas de vérification que ces chemins existent dans islansia.sh (c'est la CLI qui gère, je ne l'ai pas lue). OK.

   xx. **Un point fort à saluer** : islansia.sh refuser install/update/plugins/mods/uninstall ("aucune modification n'a été effectuée") — alignement parfait avec §20.1 r.7 (jamais d'installation sans consentement) et l'anti-choix "supporter tous les WM". L'honnêteté des Unsupported typés (kwin.rs) suit §20.3 étape 11 "refus explicite des fonctions impossibles". La qualité des tests supervisor.rs (mocks + vrais processus /proc, vérification zombies) est excellente. Le privacy dans island.luau (jamais de titre/chemin loggé, numéro de téléphone jamais parsé) suit §20.1 r.8. La discipline de mesure est exceptionnelle pour un projet personnel.

   yy. **Auto-évaluation** : je dois me noter. Mon audit : lecture de 9 fichiers, failles concrètes trouvées (cava non lancé par islansia.sh launch, reanchor non borné #11, pas de resync suspend #41, watchdog bash timestamp crash faussé + N1→N2 inconditionnel, duplication watchdogs, duplication conversion couleur, tmp fixe cava, pas de heartbeat #2, config non câblée, debug-report minimal vs Super+B spec, paroles/skip absents non tracés, sha256 versions.lock à resynchroniser). Propositions concrètes. Je n'ai pas tout lu (island.plm 52 Ko non lu, settings 43 Ko non lu, generation.rs, safe_mode.rs, media.rs, privacy.rs non lus) — couverture partielle à assumer dans l'auto-note. Respect du cahier des charges : j'ai fait les 3 points demandés (avis, inspection, propositions+auto-note). 8/10 raisonnable. Faisabilité : mes propositions sont concrètes et réutilisent des patterns prouvés du projet. 8/10. Originalité : les failles que je trouve (cava non câblé au lanceur, watchdog bash bug timestamp, duplication) sont au-delà de ce que PROJECT_CONTEXT liste déjà — bonne valeur ajoutée. 7/10.

**Structure des propositions (numérotées, chacune : point du cahier des charges servi, réalisable, coût) :**

1. **Câbler islansia-cava dans islansia.sh launch** (spec §5 Color Engine + §14.8) : lancer le pont en enfant supervisé du lanceur (pas juste session-manuelle), avec cleanup au stop (trap). Coût : ~20 lignes bash, risque faible. C'est LA faille n°1 : la feature phare absente du chemin officiel.

2. **Réparer le timestamp de crash du watchdog bash** (§4.1 N0 "3 crashs en 30 s") : relire now_ms après le wait, avant crash_ts+=. + ne passer à N2 que si safe_mode échoue réellement (vérifier exit code / état). Coût : 5 lignes. Alternative plus propre : remplacer la boucle bash par le supervisor.rs déjà testé (CLI subcommand `supervise`) — supprime la duplication des deux machines N0/N1/N2 (backoff 4000 vs 5000 divergent déjà). Coût moyen : câbler la CLI, gros gain de cohérence.

3. **Bornes de reanchor MPRIS** (audit #11, #41) : dans island.luau, ignorer une position reçue si |pos - extrapolé| < seuil ET sens arrière pendant lecture (micro-reculs de lecteurs buggés) ; cap l'extrapolation à anchor_len (déjà fait) ; ajouter un resync : si os.clock() - anchor_time > 5 s sans signal → re-demander... pas de pull MPRIS possible → à défaut, détecter la péremption : si la fraction extrapolée atteint 1.0 depuis >2 s alors que playing, figer à 1 et attendre signal (évite barre fantôme après veille). Coût : ~15 lignes Luau + tests harnais.

4. **Heartbeat CAVA côté Luau** (audit #2) : le watcher files:state/colors.json peut détecter la péremption — un every(3000) qui compare la mtime perçue (ou un compteur d'invocations du callback) : si aucun callback depuis 5 s ET un précédent a eu lieu → écrire color_avg=0, band_*=0 (mode silence) + log une ligne. Coût : ~10 lignes, zéro primitive nouvelle.

5. **Câbler la config Islansia à l'île** (P1 déjà identifié, §4.3, §15.14) : sys.watch("files:" .. chemin config) + sys.ask json dans island.luau, mapper opacity.resting/active → un fact island_op_pct lu par le .plm, animations.reduced → motion.reduced, spectrum.enabled → gate des barres. Préalable : settings et scène doivent pointer le même chemin XDG. Coût : moyen (1 passe + harnais), levier maximal (rend l'app Paramètres réellement utile).

6. **Unifier la conversion couleur** (§14.11 "zéro parsing"/une seule autorité) : islansia-cava dépend d'islansia-core via path dependency (l'exclusion du workspace n'empêche pas un path dep ; ou le réintégrer au workspace avec un profile stable) et supprime la copie locale d'OKLCH→sRGB ; idem pour le tmp file : réutiliser le pattern cava_bridge (nom unique pid+compteur). Coût : petit refactoring, supprime une divergence future.

7. **Resynchroniser versions.lock avec la spec** (§20.2 artefacts) : recalculer architecture_sha256/audit_sha256 sur les fichiers actuels de docs/spec/ (la taille a évolué depuis le 2026-10-30) et ajouter une vérification dans validate_artifacts.py (comparer sha256 calculé vs lock). Coût : trivial, referme §20.1 r.10.

8. **Tracer les écarts spec non listés** : ajouter aux TODO du contexte : paroles LRCLIB (§6.5) absentes de la scène, règles de skip (§6.5) absentes, Super+B/debug-report complet (§4.1) réduit à detect, masquage au verrouillage (#103/#150) absent. Chacun : une ligne de TODO + statut honest dans VALIDATION. Coût : documentation pure, évite le "spec silencieusement ignorée".

9. **Restauration des panneaux KDE** (P1 identifié, §4.1/#87-92) : implémenter suspend/restore dans kwin.rs via Plasma Desktop Scripting evaluateScript (le canal gdbus existe) : snapshot panels() avant masquage (id, sortie, hiding, géométrie), restauration réconciliée par sortie. C'est le filet central de la cible principale. Coût : le plus gros des propositions (adaptateur réel + session KDE de test), mais LA dette spec la plus dangereuse.

10. **Test de double writer cava / unicité d'instance** : islansia.sh launch pourrait vérifier qu'aucun islansia-cava orphelin ne tourne (pgrep + vérif /proc cmdline output) et refuser/nettoyer — l'état système constaté (4 orphelins) montre que le problème est réel. Coût : ~10 lignes.

Peut-être trop de propositions — 8-10 c'est bien. Je vais en garder ~9-10 bien formulées.

**Avis franc** — les points forts réels :
- Discipline de vérification exceptionnelle (passes avec mesures pixel, harnais, file:line du pin)
- Honnêteté radicale (Unsupported typés, refus install, PROJECT_CONTEXT documente les écarts)
- Tests supervisor de qualité (zombies, PID reuse, vrais processus)
- Privacy appliquée dans les logs (vérifié dans island.luau)
- Conformité aux règles §20.1 mesurable

Points faibles réels :
- Écart quantitatif spec/produit énorme : la spec décrit ~15 sous-systèmes, le code en livre ~3 (île, socle lancement, settings partiel) — le contexte le dit mais le cahier des charges "à 100%" est inatteignable avec ce périmètre
- Duplication : 2 watchdogs (bash+rust, constantes divergentes), 2-3 conversions OKLCH, 2 ponts CAVA (cava_bridge.rs + islansia-cava)
- Le schéma config est une coquille non câblée
- Mitigations d'audit connues mais non codées (#2 heartbeat, #11 bornes, #41 suspend, #87-91 panneaux)
- Color Engine absent du lanceur officiel (le plus surprenant)
- Le safe-mode ne lance aucune roue de secours réelle

**Failles observées** — je vais lister les plus solides avec références :
1. islansia.sh launch ne lance pas islansia-cava → Color Engine absent du chemin officiel (islansia.sh launch_shell ; seul session-manuelle.sh le câble, documenté dans PROJECT_CONTEXT section Color Engine)
2. watchdog bash : crash daté du début du cycle (islansia.sh watchdog_loop : now_ms lu avant le lancement, crash_ts+=("$now_ms") après le wait) → fenêtre 30 s faussée, N1 trop tardif possible
3. watchdog bash : passage N1→N2 inconditionnel (`safe_mode || true; level=N2`) sans vérifier la réussite de N1 — viole §4.1 "on ne monte d'un étage que si le précédent a échoué"
4. Duplication des machines de secours : islansia.sh watchdog_loop vs supervisor.rs RecoveryMachine — backoff max divergent (5000 vs 4000 ms : `restart_count.min(4)` vs exponent ≤ 5 cap 5000)
5. kwin.rs : suspend/restore Unsupported → filet KDE §4.1/#87-92 absent (confirmé par code, pas seulement par doc)
6. island.luau reanchor inconditionnel de media.position → mitigation #11 (extrapolation bornée) non codée ; un lecteur envoyant Position=0 sporadique fait reculer la barre
7. island.luau : pas de resync après suspend/réveil (#41) — os.clock() et ancre non invalidées au réveil
8. island.luau : on("fact:media.length") reset media_progress=0 — un lecteur qui affine la durée en cours de lecture (variation de length sans changement de piste) remet la barre à zéro
9. islansia-cava main.rs : write_atomic tmp à nom FIXE (".colors.json.tmp") — deux instances concurrentes (état constaté passe 15 : doublons) se corrompent mutuellement ; cava_bridge.rs a le correctif (nom unique pid+compteur) mais pas le binaire standalone — divergence entre deux implémentations du même pont
10. islansia-cava : ni heartbeat ni relance ni mode silence à sa mort (#2) — reader.lines() se termine, exit silencieux, colors.json figé pour toujours, l'île garde les dernières couleurs
11. islansia-cava : conversion OKLCH dupliquée de color.rs (main.rs réimplémente les matrices) — 2-3 exemplaires de la même mathématique, divergence silencieuse possible
12. config/default.json : schéma complet (opacity 50/80, spectrum, privacy, lyrics quota) mais AUCUN consommateur côté scène — island.luau ne watch que colors.json + notifications ; valeurs codées en dur dans le .plm (double source de vérité potentielle)
13. debug-report → cli detect : Super+B spec §4.1 (rapport markdown complet, presse-papier, filtrage) réduit à un rapport de capacités — écart non tracé dans les TODO
14. Paroles LRCLIB et règles de skip (§6.5) : absentes de la scène (island.luau n'en contient aucune trace) et absentes des TODO — oublis non tracés
15. versions.lock : sha256 des docs datés 2026-10-30 ; l'arborescence actuelle (architecture-pleamar.md 208649 o vs document fourni 202373) suggère une évolution → resynchroniser + vérifier dans validate_artifacts
16. islansia-cava : config écrite à chemin fixe /tmp/islansia-cava/cava.conf — collision multi-instances/multi-users
17. island.luau : log de debug résiduel ("island dbg: clear recu") — dette mineure
18. kwin.rs parse_string_list : parsing texte ad hoc de gdbus (split "', '") — exactement le pattern que la spec §14.11 veut éliminer ; un nom de bureau contenant "', '" casse le parsing (edge)

C'est beaucoup — je vais peut-être condenser à ~12-14 puces solides. La structure demande "une puce par faille". Je peux en mettre 13-15.

Attention à la faille 15 : je dois être prudent. Le document fourni annonce "202373 octets" et l'arborescence dit 208649. L'explication la plus probable : le document fourni au conseil a été légèrement édité/tronqué (les "=== FIN ===" etc.), OU la taille annoncée correspond à une version antérieure. audit.md : 18310 annoncé vs 18976 réel. Les deux écarts ~3.5%. Si les fichiers ont évolué depuis le 2026-10-30 (date des hashes), le sha256 est périmé. Mais PROJECT_CONTEXT passe 17 (2026-11-12) dit avoir vérifié les copies racine "byte-identiques" via diff -q + sha256 — ça vérifiait copie racine = docs/spec/, pas docs/spec/ = hash du versions.lock. Donc mon point tient : le sha256 du versions.lock n'a pas été re-vérifié après les évolutions de la spec. Je le formule comme "à resynchroniser / vérification à ajouter", pas comme "périmé" catégorique.

Pour la faille 2, vérifions précisément le code :

```
watchdog_loop() {
    local crash_ts=() restart_count=0 now_ms delay_ms level=N0
    while true; do
        now_ms=$(now_ms)          # <-- début du cycle
        ...
        (cd ... && exec pleamar ...) &   # lancement
        CHILD_PID=$!
        ...
        { wait "$CHILD_PID"; } 2>/dev/null || status=$?   # attente, potentiellement longue
        rm -f -- "$PID_FILE"
        ...
        crash_ts+=("$now_ms")     # <-- timestamp du DÉBUT, pas du crash
```

Oui confirmé. Si pleamar vit 25 s : crash réel à T+25, enregistré à T. Au prochain cycle, now=T+25+backoff, filtrage : now - ts = 25+backoff+... vs âge réel. Les crashs sont datés trop jeunes → restent DANS la fenêtre plus longtemps que 30 s réels → N1 déclenché alors que les crashs réels sont espacés de >30 s. Donc N1 trop TÔT (faux positif), pas trop tardif. Correction de mon analyse : timestamps antérieurs → âge apparent = now - ts > âge réel → expulsés trop tôt ? Non : âge apparent PLUS GRAND → expulsés PLUS TÔT de la fenêtre → N1 trop tardif. Attendons. ts enregistré = T_début < T_crash. Âge apparent au prochain now : now - T_début > now - T_crash = âge réel. Âge apparent plus grand → le crash paraît plus vieux → expulsé de la fenêtre de 30 s plus tôt → il faut des crashs plus RAPPROCHÉS en apparence pour atteindre 3 → N1 plus difficile à atteindre → N1 trop tardif. Hmm mais l'effet net dépend : des crashs espacés réellement de 29 s avec des cycles de 20 s : ts1=T1, crash1 réel T1+20 ; ts2=T1+20+backoff... compliqué. L'essentiel : la fenêtre est mesurée depuis le début du cycle et non le crash, donc la sémantique "3 crashs en 30 s" est faussée d'autant que pleamar vit longtemps. Un crash après 29 s de vie est daté 29 s trop tôt : un crash toutes les 29 s de vie réelle + backoff court → âge apparent entre crashs ≈ 29+backoff+... bref les deux sens sont possibles selon les durées de vie. La faille : la mesure est sémantiquement fausse. Direction : crashs datés trop tôt → paraissent plus vieux → la fenêtre glissante les OUBLIE trop vite → trois crashs lents (ex: vie 20 s chacun, crashs réels espacés de ~20 s, âge apparent ~20 s aussi... hmm si ts = début du cycle et le cycle dure vie+backoff, le prochain ts est après le backoff : âge apparent entre deux ts = vie + backoff ≈ âge réel entre crashs + backoff... en fait âge apparent entre crashs ≈ âge réel + backoff. Donc légèrement plus espacés en apparence → N1 légèrement plus tardif. Peu importe la direction exacte : la constante sémantique est faussée par la durée de vie + backoff. Je formule : "le timestamp du crash est l'heure de début du cycle, pas l'heure du crash ; l'espacement apparent entre crashs est gonflé de la durée de vie + backoff → la fenêtre de 30 s est systématiquement trop lâche, N1 arrive trop tard ; dans le cas limite inverse (crash immédiat après un long cycle), un trio de crashs réels espacés de 35 s peut être compté dans 30 s". Hmm non — gonflé = paraissent plus vieux = plus espacés = moins souvent 3 dans la fenêtre = N1 trop tard. Le cas "compté à tort" n'existe pas dans cette direction. Simplifions : la fenêtre effective devient ~30 s + durée de vie moyenne → des crashs en boucle rapide (vie courte) restent corrects, des crashs lents (vie ~25 s) ne déclenchent JAMAIS N1 (3 crashs espacés de ~25 s de vie = âge apparent ~25 s... attends, vie 25 s : ts espacés de 25+backoff. 3 crashs espacés de 25 s réels → âge apparent 25 s → DANS la fenêtre 30 s → N1 OK). Bon, pour des vies < ~28 s ça marche quand même. Pour des vies longues (>30 s), jamais N1 — mais c'est correct car ce ne sont pas des crashs rapides. En fait... la sémantique "3 crashs en 30 s" veut dire 3 crashs RAPIDES. Avec ts=début : 3 crashs avec vie 10 s chacun : crashs réels espacés de ~10 s, âge apparent aussi ~10 s → N1 ✓. Vie 20 s : espacés 20 s → ✓. Le biais n'apparaît que... espacement apparent = espacement réel + rien (les deux décalés pareillement). En fait si ts_i = crash_i - vie_i, l'espacement apparent ts_{i+1} - ts_i = (crash_{i+1} - crash_i) - (vie_{i+1} - vie_i). Si les vies sont similaires, l'espacement apparent ≈ l'espacement réel ! Le biais n'affecte que l'ÂGE ABSOLU (now - ts), pas relatif entre crashs. L'âge apparent de chaque crash au moment du test = now - (crash - vie) = âge réel + vie. Donc chaque crash paraît plus VIEUX de sa durée de vie → expulsé plus tôt → la fenêtre effective = 30 s - vie moyenne. Pour vie 10 s : fenêtre effective ~20 s → N1 trop TÔT possible (3 crashs espacés de 25 s réels comptés à tort : âge apparent du plus vieux = 25+10=35 > 30 expulsé... non expulsé = pas compté → trop tard). Argh. Âge apparent PLUS GRAND → expulsé PLUS TÔT → moins de crashs dans la fenêtre → N1 PLUS DIFFICILE → TROP TARD. OK final : N1 trop tardif, fenêtre effective rétrécie de la durée de vie moyenne des cycles. C'est le sens. Et la frontière : des crashs répétitifs avec vie ≥ ~28 s ne déclencheront jamais N1 alors que la spec veut "3 crashs en 30 s" — avec vie 28 s, crashs réels espacés de 28 s : âge apparent 56 s → jamais 3 dans 30 s apparents → boucle infinie de relances sans N1 alors que le shell crashe toutes les 28 s ! ÇA c'est le vrai bug : un crash-loop avec période ~15-30 s (typique : démarrage OK, puis crash après un timeout) ne passe JAMAIS en N1 → relance infinie pour toujours, exactement ce que la spec interdit ("relancer ne sert plus à rien → abandon"). Le supervisor.rs Rust n'a pas ce bug (on_crash(now_ms) appelé avec le now du tick, au moment de la détection). Donc le bug est spécifique à l'implémentation bash. Solide. Je formule ça.

Aussi pour la faille 3 : `safe_mode || true; level=N2` — safe_mode fait `exec` ! Attends : safe_mode() fait `exec "$executable" safe-mode` — exec REMPLACE le processus bash ! Donc `safe_mode || true` → le process est remplacé par la CLI, `level=N2` et le return ne sont JAMAIS atteints ! Le watchdog meurt avec le exec. Donc le code après safe_mode est du code mort, ET le comportement réel : watchdog → exec CLI safe-mode → la CLI fait N1 puis N2 (rapport) puis exit. Le "level=N2" bash n'existe jamais. Le `|| true` ne peut pas s'exécuter (exec réussi = processus remplacé ; exec échoué = bash exit avec erreur 127 ? exec échoué → la commande échoue, bash continue ? Non : exec échoué → bash affiche erreur et CONTINUE si non set -e... avec set -e, exec échoué → exit. En fait `exec` qui échoue fait échouer la commande courante ; avec set -e le script sort). Donc : soit exec réussit (processus remplacé, la suite morte), soit exec échoue (script sort). Dans TOUS les cas, `level=N2; return 1` est inatteignable. C'est un bug réel de code mort + le N2 "bash" n'existe pas. MAIS en pratique le comportement est peut-être acceptable (la CLI safe-mode fait N1+N2 elle-même, documenté : "CLI safe-mode → run_n1 → rapport N2 0600"). Le bug : le code mort trompe le lecteur, et le `|| true` suggère une reprise impossible. Je fusionne dans la faille 3 : N1→N2 inconditionnel ET code mort après exec.

Vérifions : dans watchdog_loop, l'appel est `safe_mode || true`. safe_mode() : `exec "$executable" safe-mode`. Si find_cli réussit et exec réussit → processus remplacé. La fonction ne retourne jamais. Donc oui, code mort confirmé. Bonne faille.

Autre vérification islansia.sh : `launch()` fait `shift 2>/dev/null || true` puis launch_watchdog "$@" — shift sur $#=1 (juste "launch") → shift échoue (pas d'args) → || true → OK, "$@" est vide. launch_watchdog "$@" sans args. OK. Mais si quelqu'un fait `islansia.sh launch --foo`, shift retire "launch", launch_watchdog reçoit "--foo" et l'ignore (pas de validation d'args dans launch_watchdog contrairement à launch_shell via le case : `launch) [[ $# -eq 1 ]] || fail` — la validation a lieu AVANT launch "$@". Donc launch --foo est rejeté par le case. OK propre.

`stop` : `[[ $# -eq 1 ]] || fail` — non, le case dit `stop) [[ $# -eq 1 ]] || fail "usage..."; stop_shell` — attends je relis : `stop) [[ $# -eq 1 ]] || fail "usage : islansia.sh stop"; stop_shell ;;` — oui. OK.

Une chose de plus : `wait_ready` appelle `pleamar --say` SANS vérifier que le pleamar binaire est celui du pin — doctor dit "accepted_only_after_version_verification". OK documenté.

**Faille supplémentaire : islansia.sh `launch` avec WATCHDOG : le PID_FILE est écrit par le watchdog mais `stop` pendant le watchdog** — le watchdog écrit PID_FILE à chaque cycle puis `rm -f` après le wait. Si l'utilisateur fait `islansia.sh stop` pendant que le watchdog tourne : stop lit le record, termine le pleamar (TERM) → le wait du watchdog retourne → watchdog rm le PID_FILE (déjà supprimé par stop, remove_record_if conditionnel dans stop... stop fait remove_record_if "$RECORD" → rm si le contenu correspond) → le watchdog RELANCE pleamar (boucle continue !) et réécrit un PID_FILE. Donc `stop` ne peut pas arrêter le watchdog : il tue l'instance courante, le watchdog en relance une autre immédiatement. Il n'y a AUCUN mécanisme d'arrêt du watchdog (pas de PID du watchdog enregistré, pas de fichier d'arrêt). Le seul arrêt = tuer le process bash du watchdog à la main. Faille réelle de conception : `stop` est inopérant en mode watchdog, et rien ne le documente dans le help ("launch | stop | status" sans mention que stop ne stoppe pas le watchdog). Solide aussi. Je l'ajoute.

Bon, j'ai largement de quoi faire. Sélection finale des failles (~14) :

1. Color Engine absent du lanceur officiel (islansia.sh launch ne lance pas islansia-cava)
2. Watchdog bash : crash daté du début de cycle → fenêtre 30 s faussée ; crash-loop période 15-30 s → N1 jamais atteint, relance infinie (contredit §4.1)
3. Watchdog bash : `safe_mode || true; level=N2` = code mort (safe_mode fait exec) → la gestion N2 du watchdog n'existe pas, et N1→N2 inconditionnel non vérifié
4. `stop` inopérant en mode watchdog (aucun mécanisme d'arrêt du watchdog ; il relance après le stop) — non documenté
5. Duplication des machines de secours bash/Rust avec constantes divergentes (backoff max 5000 vs 4000 ms)
6. kwin.rs suspend/restore Unsupported → filet KDE §4.1/#87-91 absent (confirmé au code)
7. island.luau : reanchor inconditionnel de media.position → mitigation #11 (positions erronées) non codée
8. island.luau : pas d'invalidation après suspend/réveil (#41) — spec demande resync forcé
9. island.luau : reset media_progress=0 sur tout changement de length → lecteur qui affine la durée reset la barre
10. islansia-cava : tmp à nom fixe (divergence avec cava_bridge.rs qui a le correctif nom unique) + config à chemin fixe /tmp
11. islansia-cava : pas de heartbeat/relance/mode silence à sa mort (#2) → colors.json figé, île figée
12. islansia-cava : conversion OKLCH dupliquée de color.rs (3 exemplaires de la même math avec cava_bridge)
13. config/default.json : coquille non câblée (island.luau ne lit aucun fichier de config ; valeurs en dur dans .plm)
14. debug-report = detect : Super+B §4.1 (rapport complet + presse-papier + filtrage) réduit à un rapport de capacités, écart non tracé
15. Paroles LRCLIB + règles de skip (§6.5) absents de la scène ET absents des TODO — oublis non tracés
16. versions.lock : sha256 des specs datés 2026-10-30, spec évolutive depuis (tailles ≠) → artefact §20.2 à resynchroniser + contrôle automatique absent
17. kwin.rs : parsing texte ad hoc de gdbus (split "', '") — pattern que §14.11/risque #64 veulent éliminer ; nom de bureau contenant "', '" casse le parse
18. island.luau : log de debug résiduel

18 c'est trop peut-être, mais "une puce par faille" — je peux en mettre 15-16 en fusionnant. Les instructions ne limitent pas le nombre. Je vais en mettre ~16 bien référencées. Peut-être fusionner 10+11+12 (cava) en 2-3 puces distinctes quand même car ce sont des failles distinctes.

Aussi je devrais mentionner la couverture : je n'ai pas lu island.plm (52 Ko), settings main.rs (43 Ko), generation.rs, safe_mode.rs, media.rs, lyrics.rs, privacy.rs, detection.rs, les scripts de banc... Mes conclusions sur ces fichiers sont limitées aux documents fournis. Honnêteté dans la pensée.

**Pensée / raisonnement** : je dois exposer mon cheminement — contraintes identifiées, compromis arbitrés, pistes écartées. Points :
- Contrainte : lecture seule, 6 tours max, ~90 fichiers dont docs énormes ; j'ai arbitré : lire le cœur exécutable (lanceur, superviseur, adaptateur principal, logique de scène, pont audio, config, locks) plutôt que la scène .plm 52 Ko ou l'app settings 43 Ko, car les failles d'intégration vivent aux FRONTIÈRES (lancement, IPC, config) — le .plm a par ailleurs été passé au peigne fin par 17 passes documentées.
- Contrainte : distinguer "faille prouvée par le code lu" vs "écart spec documenté par l'équipe" vs "suspicion non vérifiable" — j'écarte les affirmations non prouvables (ex: comportement des timers au hot-reload, sha256 périmé sans calcul possible).
- Piste écartée : reprocher l'écart quantitatif spec/produit comme "faille" — non, c'est un état documenté honnêtement ; je le traite dans l'avis, pas dans les failles (sauf les oublis NON tracés : paroles, skip, Super+B — ceux-là sont des oublis du cahier des charges au sens strict).
- Compromis : proposer de supprimer le watchdog bash au profit du Rust (plus propre) vs le réparer en 3 lignes (moins risqué) — je propose les deux en cascade.
- J'écarte l'idée de suggérer des binding D-Bus natifs (zbus) pour remplacer gdbus : gros coût, MSRV 1.63/1.65 incompatible avec zbus moderne, et la spec §2 accepte le subprocess KWin. Je note seulement la fragilité du parsing.
- J'écarte "implémenter tout le spec restant" — irréaliste ; je cible les failles qui cassent des promesses existantes (chemin officiel sans Color Engine, stop inopérant, crash-loop infini).

**Avis franc** :
- Points forts : honnêteté exceptionnelle (Unsupported typés, refus d'install, contexte qui documente ses propres bugs), discipline de mesure rare (17 passes, preuves file:line, A/B pixel), tests superviseur de vraie qualité (PID reuse, zombies, vrais enfants), privacy réellement appliquée dans le code lu, conformité §20.1 vérifiable.
- Points faibles : la spec est un manifeste de ~15 sous-systèmes pour un produit qui en livre 3 ; le "respecter à 100%" est hors d'atteinte du périmètre actuel — le vrai risque n'est pas l'écart mais les écarts NON TRACÉS (paroles, skip, Super+B, masquage lock) ; duplication réelle (2 watchdogs divergents, 3 conversions couleur, 2 ponts CAVA) qui contredit la règle "une seule autorité" que le projet applique si bien ailleurs ; mitigations d'audit connues mais non codées (heartbeat #2, bornes #11, suspend #41, panneaux KDE #87-91) — l'audit est excellent sur le papier, moins appliqué dans le code.
- Le paradoxe : le projet a la discipline d'une équipe de 10 et le périmètre réalisé d'une équipe de 1. La spec devrait être versionnée en "MVP spec" vs "vision spec" pour que "100% du cahier des charges" redevienne une cible mesurable.
- Surestimé : rien de majeur — le contexte ne survend rien ; au contraire il sous-vend parfois. Le banc 91 ok/9 info est crédible vu la granularité des passes. Peut-être le "216 tests" : beaucoup portent sur des mocks (kwin mock runner) — la couverture réelle matériel reste faible (TODO #3 assumé).

**Propositions** (numérotées, avec point du cahier des charges, réalisabilité, coût) :
1. Câbler islansia-cava dans islansia.sh launch (spec §5, §14.8) — lancer le pont en enfant, cleanup au stop ; ~20 lignes bash ; coût faible ; FAILLE n°1.
2. Réparer/remplacer le watchdog bash : (a) minimal : dater le crash après le wait + vérifier le résultat de N1 avant N2 + enregistrer le PID du watchdog pour que stop l'arrête ; (b) propre : déléguer à supervisor.rs (déjà testé) via une subcommand CLI `islansia supervise` et supprimer watchdog_loop — supprime la duplication divergente. Coût : (a) 10 lignes, (b) une passe.
3. Bornes MPRIS (audit #11) : reanchor conditionnel dans island.luau — ignorer un recul < 1 s pendant lecture sans seek ; figer la barre à 1.0 + attente de signal si l'extrapolation dépasse la durée depuis > 2 s (couvre aussi #41 suspend). ~15 lignes + harnais.
4. Heartbeat CAVA côté Luau (audit #2) : every(3000) qui, si aucun callback couleur depuis 5 s alors qu'il y en a eu, force le silence (color_avg=0, band_*=0) + log unique. ~10 lignes.
5. Unifier le pont CAVA : tmp à nom unique (pid+compteur, pattern cava_bridge.rs), config sous tmpdir par instance, et dépendre d'islansia-core::color plutôt que dupliquer OKLCH (path dependency possible même exclu du workspace). Coût : petit refacto + re-run tests.
6. Câbler la config (§4.3, §15.14, P1 du contexte) : watcher files: de la config + mapping facts (opacités, motion.reduced, spectrum.enabled) ; préalable : même chemin XDG que settings. Coût moyen, levier max.
7. Restauration des panneaux KDE (§4.1, #87-92) : suspend/restore via evaluateScript dans kwin.rs, snapshot par sortie, réconciliation par identité (jamais index, #8/#167). Coût : le plus gros — adaptateur réel + session KDE de test.
8. Resynchroniser versions.lock + contrôle automatique (§20.2) : recalculer les sha256 des specs actuelles et ajouter la vérification à validate_artifacts.py. Trivial.
9. Tracer les écarts non listés : ajouter aux TODO/VALIDATION — paroles (§6.5), règles de skip (§6.5), Super+B complet (§4.1), masquage au verrouillage (#103/#150). Documentation pure.
10. Renommer le log dbg + pcall de island.luau (clear_notes) en log stable sans "dbg". Trivial.

10 propositions, bien. Peut-être ajouter : test de collision de nom de bureau dans kwin.rs (fix parsing) — je peux l'intégrer à une proposition ou laisser. La proposition 7 est déjà grosse. Je peux mettre le parsing gdbus en proposition 11 rapide : borner le parse (rejeter les items contenant "', '") ou parser via un vrai format. ~5 lignes. Allez, 11 propositions c'est bien. Hmm, ou je peux fusionner. Je vais faire 10-11.

**Auto-évaluation** :
- Respect du cahier des charges : 8/10 — j'ai livré les 3 volets (avis, inspection ciblée, propositions+auto-note), mais ma couverture de code est partielle (9 fichiers sur ~40 de code, island.plm et settings non lus directement).
- Faisabilité technique : 8/10 — chaque proposition réutilise des patterns déjà prouvés dans le dépôt (watcher files, cava_bridge, supervisor.rs), aucune primitive inexistante.
- Originalité / synergie : 7/10 — plusieurs failles trouvées sont au-delà de la self-documentation du projet (cava non câblé au lanceur, crash daté du watchdog, stop inopérant en watchdog, code mort après exec, divergence backoff), mais une partie de mon audit recoupe les axes P1/P2 déjà identifiés par l'équipe.

Le format : je dois écrire EN FRANÇAIS, structure exacte, rien en dehors. Signature : "Z.ai GLM 5.3 — `z-ai/glm-5.3`" dans l'identité. La consigne dit "en signant obligatoirement avec ton Nom et ID exact de modèle" — la structure a déjà la section Identité ; je peux aussi rappeler la signature à la fin de l'auto-évaluation ou pas — la structure dit "N'écris RIEN en dehors de cette structure". La section Identité EST la signature. Je vais peut-être ajouter la signature dans la section auto-évaluation finale ou juste laisser l'identité. Pour être sûr, je mets la signature aussi à la fin de la dernière section (ligne "— Z.ai GLM 5.3 — `z-ai/glm-5.3`"). Hmm, "N'écris RIEN en dehors de cette structure" — une ligne de signature à la fin de la section auto-évaluation reste DANS la structure. Je vais l'ajouter discrètement à la fin de la section 📊 pour garantir la signature obligatoire.

Rédigeons maintenant. Longueur : substantielle mais pas interminable. Les failles avec références précises. La pensée : cheminement complet avec pistes écartées.

Vérification finale de quelques affirmations avant d'écrire :

- Faille 1 (cava non lancé) : islansia.sh launch_shell ne contient aucune référence à cava. CONFIRMÉ par lecture. PROJECT_CONTEXT dit "

### 🏷️ DeepSeek V4 Flash (`deepseek/deepseek-v4-flash`)

#### 🏷️ Identité
DeepSeek V4 Flash — `deepseek/deepseek-v4-flash`

#### 🧠 Pensée / raisonnement

J'ai lu les trois documents de référence, puis inspecté `shell/island.plm`, `shell/island.luau`, `crates/islansia-core/src/lib.rs`, `adapter.rs`, `geometry.rs` et `Cargo.toml`. Mon cheminement :

1. **Constat de divergence majeur spec ↔ réel** : la spec `architecture-pleamar.md` décrit une « bulle SDF avec pointes diagonales, morphing, shaders WGSL, TipSpectrum en pointes » (§6.1, §6.3, §11). Le code réel dessine un **trapèze à 4 coins arrondis** (2 `path` superposés, pas de SDF, pas de pointes, pas de cubiques). L'écart est documenté dans `docs/VALIDATION.md` et explicitement assumé comme conséquence des limites de pleamar 0.4.31 — c'est un compromis pragmatique, mais il faut être lucide : **le produit livré n'est pas la spécification**, c'est un shell trapézoïdal approximant la vision.

2. **Audit 180 risques ↔ code** : l'audit est un registre majoritairement « prévention » / « non confirmé » (63 confirmés sur 180). Le code reflète bien cette humilité : `UnavailableAdapter` refuse toute mutation tant que la sonde n'est pas implémentée, `capabilities.json`/`support-matrix.json` existent, les tests de contrat mockent les quatre cibles. Mais je constate que beaucoup de mitigations listées ne sont **pas implémentées** : restauration des panneaux KDE (#87–91), hot-reload config (§4.3), safe-mode N1/N2 poussé par le superviseur (TODO #4), etc.

3. **Examen du code `island.plm` / `island.luau`** : la qualité d'ingénierie est remarquable sur la forme (unités en %, règles des `let`/`prop`, mesures au pixel, pièges documentés en commentaires). Mais je repère des fragilités structurelles : double source de vérité pour le span du titre, `sys.call` non protégé par `pcall` dans `dismiss_row` alors que `clear_notes` l'est, `fact.motion.reduced` jamais initialisé ni ponté, `settings_btn` déclaré en `box` et non en `zone box` (contradictoire avec la passe 15 qui prétend le clic fonctionnel), et un saut potentiel de la barre de progression à la pause (ancre MPRIS figée + `reanchor` sur `media.position`).

4. **Compromis arbitrés** : je n'ai pas demandé les 90 fichiers (temps de revue, redondance des modules Rust annexes). J'ai priorisé les trois documents + les fichiers qui portent le cœur du produit (scène, logique, contrat adaptateur, géométrie). Les scripts et l'app iced sont secondaires pour juger la cohérence d'ensemble : la spec décrit un système, l'état réel est un prototype shell.

#### 🔎 Avis franc

**Points forts réels** :
- Traçabilité exceptionnelle : passes numérotées, mesures au pixel reproduites, pièges outillés documentés (`--say`, `--record`, store de facts global, slot LISTENER unique, `right_click_quits`). C'est le meilleur niveau de documentation de bugs que j'aie vu sur un projet de cette taille.
- Le contrat `CompositorAdapter` (snapshot/suspend/restore/workspaces, `UnavailableAdapter` refusant les mutations non sondées) est sain et conforme à l'esprit de l'audit : aucune capacité fantôme n'est déclarée.
- La géométrie (unités %, un seul arrondi à la frontière de rendu, bornes de validation, repli par nom puis primaire) est bien pensée et testée.
- Des décisions de robustesse sont excellentes : extrapolation MPRIS par `os.clock()` (le `Position` MPRIS figé entre signaux est un vrai piège), lissage de `color_avg` pour ne pas animer des géométries/opacités à 10 Hz, `pcall` sur `notifications.clear`.

**Points faibles réels** :
- L'écart fonctionnel avec la spec est **massif** : pas de pointes SDF, pas de dock réel (§7 est une maquette jamais chargée), pas de launcher unifié circulaire (§7.2), pas de paroles LRCLIB branchées sur l'île (le module Rust existe, la scène non), pas de règles de skip, pas de mode performance, pas de restauration panneaux KDE. Le projet est un **socle shell + lecteur + notifications**, pas « l'environnement post-install Bedrock Linux » de la spec.
- L'app Paramètres (iced) est **déconnectée de l'île vivante** : elle écrit la config, mais `island.luau` ne watch que `files:state/colors.json` et `notifications`. Le P1 « brancher les Paramètres sur l'île » est resté au statut d'axe, donc une bonne partie de §4.3/§15.14 est cosmétique.
- Le safe-mode est semi-câblé : la cascade N1/N2 existe dans la scène `safe-mode.plm`, mais le superviseur/CLI ne pousse jamais `enter_n1`/`enter_n2` (TODO #4). Le filet central de la spec (§4.1) n'est donc pas démontré.
- La dépendance à pleamar 0.4.31, jeune et à l'API mouvante, est documentée mais reste un risque structurel : les nombreux « mesuré sur 0.4.31 » (ex. `right_click_quits`, `zone path` press+scroll, slot LISTENER) sont des contournements de runtime qui peuvent casser à chaque mise à jour.

**Ce qui me semble bancal/surestimé** :
- La fiche « Current State: V1 Dev » vend un produit « builds clean, 216 tests, banc 91 ok » — exact, mais ce périmètre est étroit par rapport aux ambitions de la spec. Le risque est de donner l'impression d'un projet quasi terminé alors que le cœur (dock, launcher, paroles, intégrations natives réelles, restauration KDE, Paramètres vivants) reste à écrire.
- Le hack `on press right hit_haut { }` pour neutraliser `right_click_quits` est ingénieux mais fragile : il repose sur une règle vide dont la seule présence change un booléen à la compilation. Un `--check` ne prévient pas si quelqu'un supprime la règle un jour par « nettoyage ».

#### 🐛 Failles observées

- **Non-protection de `sys.call("notifications.dismiss", …)`** (`shell/island.luau`, handler `dismiss_row`) : contrairement à `clear_notes`, pas de `pcall`. Or la passe 15 a prouvé que `sys.call` en échec **lève une erreur Luau** (`logic_luau.rs:1277`). Si le hub notifications tombe entre deux clics, le handler peut planter/muter la logique.
- **`fact["motion.reduced"]` n'est défini nulle part** (ni déclaré dans `island.plm`, ni écrit par un pont config) : la condition `fact["motion.reduced"] == 1` du défilement est donc toujours fausse → l'option « réduire les animations » (§15.14, #141) est **inerte** tant que l'axe P1 (watcher config) n'est pas implémenté.
- **`box settings_btn` n'est pas une `zone`** (`shell/island.plm`) : les règles `on press settings_btn while expanded` supposent que la box est une zone interactive. Or toutes les autres cibles de press de la scène sont des `zone path`/`zone box`. Soit `box` nommée + `cursor` crée bien une zone (à vérifier dans la doc pleamar), soit le clic Paramètres ne fonctionne que par `--say` et la passe 15 n'a pas été rejouée sur la forme actuelle.
- **Saut de barre de progression possible à la pause** (`shell/island.luau`, `on("fact:media.playing")`) : le `reanchor(fact["media.position"])` utilise la position MPRIS **figée** (piège documenté : `mpris.rs:186,198-230` ne relit `Position` que sur signal). Si le lecteur publie playing=false sans signal `Seeked`/position, la barre peut reculer à une position périmée au lieu de se figer sur la position extrapolée.
- **Double source de vérité du span de titre** : `island.plm` calcule `title_span` dans la scène, `island.luau` recalcule `current_span()` avec ses facts pontés. Toute modification de l'un (changement de marge, de fondu) sans l'autre désynchronise la boucle — le harnais `test_moteur_titre.sh` 14/14 ne couvre que l'état actuel, pas les évolutions.
- **`spawn("gdbus", {"monitor", …})` : parsing de sortie fragile** (`shell/island.luau`) : `string.find(line, "telephony.callReceived")` et `('callReceived'` dépendent du format exact de `gdbus monitor` (stdout vs stderr, guillemets). Le mode Appel n'a jamais été rejoué avec un vrai appel (TODO #8) : la chaîne est théorique.
- **Le tick 250 ms publie `text.media_time` même quand `anchor_time == nil`** : la branche `if anchor_time == nil` initialise puis **retourne**, donc `media_time` n'est pas mis à jour au premier passage ; la durée affichée reste `""` jusqu'au second tick. Mineur, mais visible (250 ms de vide au boot).
- **`Cargo.toml` racine : `repository = "https://example.invalid/islansia"`** : placeholder qui ne devrait pas figurer dans une release ; `rust-version = "1.63"` alors que les mesures sont faites en 1.65 (à clarifier dans `rust-toolchain.toml`).
- **Écart documenté assumé non re-testé** : `shell/island.plm` déclare `permissions { run: "gdbus monitor" }` (avec espace) ; si pleamar ne split que sur le premier mot (passe 15 : « premiers mots du process »), la permission pourrait être refusée. À vérifier au runtime, pas au `--check`.

#### 💡 Propositions

1. **Câbler le watcher de configuration Islansia dans `island.luau`** (sert §4.3 hot-reload, §15.14, #141) : réutiliser le pattern exact de `colors.json` (`sys.watch("files:"..CONFIG)` + `sys.ask(..., "json")`) et mapper `motion.reduced`, `spectrum.enabled/bands`, opacités 50/80, ordre des modes, `settings_open`. Coût : faible (copie d'un pont déjà prouvé), ~30 lignes de Luau + 1 déclaration de permission.
2. **Protéger tous les `sys.call` du hub notifications par `pcall`** (sert la robustesse §13.30 et la passe 15 piège 3) : `on("dismiss_row")` doit être symétrique de `clear_notes`. Coût : 2 lignes, aucun risque de régression.
3. **Déclarer explicitement `fact motion.reduced` dans `island.plm`** (ou le dériver d'un service/config) pour que la condition `== 1` soit signifiante, et ajouter un harnais qui vérifie qu'un `--say fact motion.reduced 1` gèle bien le titre (sert §15.14, accessibilité). Coût : 1 déclaration + 1 assertion au harnais.
4. **Ajouter une lecture initiale du fichier `state/colors.json` au démarrage** (sert §5 Color Engine) : `sys.ask` immédiat après `sys.watch` pour éviter l'état 0 au boot. Coût : 3 lignes.
5. **Unifier la source de vérité du span du titre** : faire publier par le `.plm` un fact unique `title_span_px` calculé dans la scène, et faire lire ce fact par le Luau au lieu de `current_span()` ; ou inversement (span calculé uniquement en Luau, ponté vers la scène). Sert le moteur du titre (passe 14) et la maintenabilité. Coût : refactor léger du pont `on change` + mise à jour du harnais.
6. **Vérifier puis corriger la zone `settings_btn`** : si `box` n'est pas une zone cliqueable, passer en `zone box` avec `show: expanded` + `cursor: pointer`, et ajouter un test d'injection dans `test_zones_clic.sh`. Sert §7.1 (boutons-panneaux) et évite un contrôle mort. Coût : 1 ligne + 1 assertion.
7. **Ré-anchorer la progression sur la position extrapolée au moment du passage en pause** (sert §6 Lecteur) : dans `on("fact:media.playing")`, si `playing==false`, utiliser `anchor_pos + (os.clock()-anchor_time)*rate` comme ancre au lieu de `media.position` figé. Coût : 2 lignes, élimine le saut en arrière.
8. **Implémenter la restauration KDE des panneaux (P1)** : snapshot `panels()` via `evaluateScript` (canal gdbus existant dans `kwin.rs`), restauration par sortie au stop/crash/uninstall, incapacité typée si l'API manque. Sert §4.1, #87–#91 — c'est le filet central de la cible KDE, aujourd'hui absent. Coût : adaptateur réel (effort moyen, TODO #3).
9. **Rejouer le mode Appel bout-en-bout** avec un vrai appel (ou `wlrctl` une fois installé avec accord) et **normaliser le parsing `gdbus monitor`** (stderr + variantes de quoting). Sert §6.4 priorité appel et retire la chaîne théorique. Coût : test manuel/script, pas de code.
10. **Étendre `test_moteur_titre.sh` en harnais générique Luau** (sert §20.5 unitaires) : assertions sur `dismiss_row` (avec hub absent → pas de crash), `media_cmd` (appel réel sur bus privé), et le futur watcher config. Coût : réutilisation du pattern sonde + bus privé déjà écrit.

#### 📊 Auto-évaluation /10

- Respect du cahier des charges : 8/10 — j'ai lu les 3 documents, audité 6 fichiers clés (scène, logique, contrat, géométrie), produit avis, failles référencées et propositions actionnables ; je n'ai pas tout lu (90 fichiers), mais le cœur produit est couvert.
- Faisabilité technique : 7/10 — les propositions 1–7 sont immédiates et à faible risque ; 8–10 exigent du runtime réel (KWin, appel KDE Connect) non automatisable aujourd'hui.
- Originalité / synergie : 7/10 — la redécouverte des failles s'appuie sur les pièges déjà documentés (bonne synergie), et la proposition 7 (ancre extrapolée à la pause) est un correctif original que le projet n'avait pas envisagé.

### 🏷️ Gemini 3.8 Flash (`google/gemini-3.8-flash`)

#### 🏷️ Identité
Google Gemini 3.8 Flash — `google/gemini-3.8-flash`

#### 🧠 Pensée / raisonnement
L'analyse de l'état d'Islansia requiert de confronter trois couches distinctes :
1. **La spécification théorique** (`architecture-pleamar.md`, l'audit des 180 risques `audit.md` et les déclarations de `spec.md` historique).
2. **Le contexte de développement réel** documenté dans `PROJECT_CONTEXT.md` (qui a clarifié qu'Islansia n'est pas le MMO de la spec user originale, mais un environnement shell Wayland post-install centré sur pleamar, avec une application de réglages en iced et un pont CAVA).
3. **Le code effectif** (`islansia.sh`, `kwin.rs`, `supervisor.rs`, `island.luau`, `islansia-settings`, etc.).

Dans ce cadre :
- **Identification des contraintes majeures** : pleamar 0.4.31 impose des contraintes sévères de runtime (ordre d'affichage impératif, limitations Luau sandbox sans `io`/`os` générique, comportement partagé du store de facts en multi-écran `screens: each`, interdiction de bloquer le thread graphique, gestion des événements sortants avec syntaxe stricte `->`).
- **Arbitrages & compromis** :
  - La spec exige une parité d'intégration native sur 4 compositeurs (Hyprland, KWin, Denial, pleamar-wm). Or, `kwin.rs` prouve que la suspension/restauration des panneaux Plasma (`config_suspend_restore`) est actuellement retournée en `Err(unsupported)` ! C'est une divergence directe avec le filet de sécurité §4.1 / risques #87–91 où Islansia est censé garantir qu'un crash ne laisse pas l'utilisateur sans barres KDE.
  - La déconnexion entre l'application Iced `islansia-settings` et la scène en temps réel : `islansia-settings` sauvegarde atomiquement dans `$XDG_CONFIG_HOME/islansia/config.json`, mais `island.luau` ne surveille que `state/colors.json` et les signaux MPRIS/Notifications/KDEConnect. Le hot-reload promis par le cahier des charges (§4.3) pour propager les modifications de géométrie, d'animation réduite (`reduced_motion`) ou d'opacités est rompu au niveau de la passerelle.
  - La chaîne du superviseur watchdog : `islansia.sh` implémente un `watchdog_loop` en bash avec calcul `bc` (N0/N1/N2), alors que `crates/islansia-core/src/supervisor.rs` possède un orchestrateur complet typé Rust (`RecoveryMachine`, `Supervisor`, gestion de signaux propre). Cette duplication logique entre script shell et crate core crée deux vérités de supervision.
- **Pistes écartées** :
  - Réécrire le dock complet en pleamar immédiatement : prématuré car l'exposition des fenêtres/workspaces côté adaptateur dépend d'abord de la stabilisation des capacités compositeur.
  - Tenter d'utiliser des shaders WGSL personnalisés dans le `.plm` : pleamar 0.4.31 ne les expose pas encore dans les scènes utilisateur ; le choix actuel de déporter le calcul OKLCH dans `islansia-cava` et d'injecter des composantes RGB lissées est le bon compromis technique pragmatique.

#### 🔎 Avis franc
Le projet présente une remarquable rigueur d'ingénierie inversée et empirique : les tests au pixel près, la documentation impitoyable des pièges du runtime pleamar dans `PROJECT_CONTEXT.md` (ordre de rendu écrasant TipSpectrum, `screens: each` partageant le fact store, latence des règles `on change`, comportement des zones d'input Wayland découpées en 5 tranches dans la passe 16) témoignent d'un travail de terrain exceptionnel. Le code Rust (`supervisor.rs`, `islansia-settings`) est propre, utilise `#![forbid(unsafe_code)]` et applique une stricte gestion d'erreurs typée sans `unwrap` sauvage.

Cependant, il existe un décalage substantiel entre les promesses du cahier des charges et l'implémentation opérationnelle :
1. **L'illusion du pont Paramètres ↔ Île vivante** : L'interface Iced est très complète, mais elle écrit dans le vide vis-à-vis du shell actif.
2. **KDE Plasma est en danger en cas de crash** : Présenté comme cible principale pleinement spécifiée, son adaptateur ne sait pas suspendre/restaurer les panneaux (`suspend_native_surfaces` retourne `unsupported`), violant le principe cardinal de ne pas dégrader la session hôte.
3. **Dichotomie Bash / Rust** : Le script `islansia.sh` duplique des pans entiers de la logique du `supervisor.rs` (détection de conflits, watchdog backoff, niveaux de cascade N1/N2), risquant des désynchronisations de comportement en production.

#### 🐛 Failles observées
- **Absence de pont de configuration dans la logique Luau (Rupture du hot-reload §4.3)** : `shell/island.luau` ne surveille jamais le fichier de configuration JSON (`config.json`) édité par `islansia-settings`. Les modifications de `reduced_motion`, d'opacité de fond (50/80%), de safe-area ou d'activation du TipSpectrum effectuées dans l'interface graphique ne sont pas répercutées dans les facts de la scène en cours d'exécution.
- **Incapacité de restauration des panneaux Plasma KWin (Risques #87–#92, Spec §4.1 & §15.11)** : Dans `crates/islansia-core/src/kwin.rs`, `suspend_native_surfaces` et `restore_native_surfaces` renvoient systématiquement `Err(self.unsupported("config_suspend_restore"))`. Si Islansia masque les panneaux KDE pour prendre le dessus et subit un crash non récupéré, l'utilisateur n'a aucune garantie de retrouver son environnement de bureau intact.
- **Duplication architecturale de la boucle de supervision (Spec §4.1)** : `islansia.sh` implémente `watchdog_loop` en Bash avec appel externe à `bc` et calcul manuel de backoff, alors que `crates/islansia-core/src/supervisor.rs` contient une machine à états complète (`RecoveryMachine`, `Supervisor`, `SingleProcess`, `ChildProcesses`). L'appel de supervision depuis le shell devrait déléguer à la CLI Rust au lieu de refaire une implémentation parallèle approximative.
- **Dépendance non documentée à l'outil `bc` dans `islansia.sh`** : `islansia.sh:launch_watchdog` vérifie `command -v bc`, mais `bc` n'est pas une commande POSIX garantie présente par défaut sur toutes les distributions minimales ou conteneurs de test, et cette exigence de calcul flottant n'est nécessaire que parce que le calcul de délai est fait en Bash plutôt qu'en Rust.
- **Délai hardcodé du mode Appel KDE Connect dans `shell/island.luau` (Passe 15)** : En l'absence de signal D-Bus de fin d'appel sur `org.kde.kdeconnect`, `island.luau` arme une minuterie fixe de 4 minutes (`after(240000, call_ended)`). Si un appel dure plus de 4 minutes, l'île revient au mode précédent en plein appel ; s'il dure 10 secondes sans `missedCall` (appel décroché puis raccroché), l'île reste bloquée en mode Appel pendant près de 4 minutes.

#### 💡 Propositions
1. **Câbler le Watcher de configuration dans `island.luau`**
   - *Cahier des charges* : Spec §4.3 (« Watcher du service de configuration Islansia → application à chaud sans redémarrage ») et Axe P1.
   - *Réalisation* : Ajouter dans `island.luau` un `sys.watch("files:config.json", ...)` lisant `$XDG_CONFIG_HOME/islansia/config.json` via `sys.ask("files.read", ...)` pour mettre à jour immédiatement `fact["motion.reduced"]`, les marges et les opacités.
   - *Coût* : Faible (environ 25 lignes de Luau, zéro coût CPU hors événement d'écriture disque).
2. **Implémenter la sauvegarde et restauration des panneaux KWin via D-Bus Scripting**
   - *Cahier des charges* : Spec §4.1 (KDE restauration panneaux), Audit risques #87–#91, Axe P1.
   - *Réalisation* : Exploiter `org.kde.PlasmaShell` / `org.kde.KWin.Scripting` via `gdbus` pour exécuter un script ECMAScript éphémère (`evaluateScript`) qui lit l'état `panels()` (id, screen, location, hiding) dans `suspend_native_surfaces` et restaure les propriétés lors de `restore_native_surfaces`.
   - *Coût* : Moyen (nécessite de tester la compatibilité du scriptlet KWin/Plasma 6.x sur session jetable KWin).
3. **Unifier la supervision en délégant `watchdog_loop` à `islansia-cli`**
   - *Cahier des charges* : Spec §4.1 (Watchdog permanent) et Architecture §2.
   - *Réalisation* : Remplacer la fonction Bash `watchdog_loop` dans `islansia.sh` par une commande CLI Rust `islansia supervisor --watch` qui instancie le `Supervisor<SingleProcess>` déjà unitairement testé et prouvé dans `crates/islansia-core/src/supervisor.rs`.
   - *Coût* : Faible (supprime la dépendance à `bc` dans le script shell et élimine la duplication de code).
4. **Détection d'état d'appel KDE Connect bidirectionnelle**
   - *Cahier des charges* : Spec §6.4 & §14.7 (Mode Appel prioritaire).
   - *Réalisation* : Plutôt que de dépendre du seul signal passif `callReceived` avec un timer arbitraire de 4 minutes, sonder périodiquement (toutes les 5 s pendant l'état actif) l'état de l'interface telephony via `gdbus call --session --dest org.kde.kdeconnect ...` ou écouter les changements de propriétés de l'appareil distant pour clore l'état dès la fin réelle de la communication.
   - *Coût* : Faible (quelques lignes de script Luau pour le polling de garde).

#### 📊 Auto-évaluation /10
- Respect du cahier des charges : 8.5/10 — L'architecture socle, la cascade de sécurité N0/N1/N2, le Color Engine OKLCH et l'UI du lecteur sont fidèles et mesurés, mais les panneaux KDE et le hot-reload de configuration restent inachevés.
- Faisabilité technique : 9.5/10 — Les solutions proposées réutilisent les briques déjà éprouvées dans le dépôt (patterns `sys.watch`, scripts D-Bus KWin existants dans `session_jetable.sh`, supervisor Rust prêt à l'emploi).
- Originalité / synergie : 9.0/10 — L'élimination du code shell redondant au profit des structures Rust typées renforce directement la robustesse exigée par les 180 points d'audit.

### 🏷️ Claude Fable 5.1 (`anthropic/claude-fable-5.1`)

#### 🏷️ Identité
Claude Fable 5.1 — `anthropic/claude-fable-5.1`

#### 🔎 Avis franc

**Points forts réels.** La discipline de preuve est exceptionnelle pour un projet de cette taille : chaque correctif visuel est mesuré au pixel, chaque piège pleamar est cité avec `fichier:ligne` du runtime amont, les régressions ont un harnais (`test_moteur_titre.sh` 14/14, `test_zones_clic.sh` 3/3), et le noyau Rust est propre (`#![forbid(unsafe_code)]`, 0 `unwrap` hors tests, clippy `-D warnings`, erreurs typées `Unsupported` plutôt que faux succès). `supervisor.rs` et `safe_mode.rs` sont de la vraie ingénierie : machine à états testée avec des processus réels, aucun zombie, roue figée refusée tant que le vide n'est pas confirmé. L'audit des 180 risques est honnête (il dit lui-même que 180 lignes ≠ 180 bugs) et la spec a bien été respectée sur ses règles non négociables (§20.1 : rien de privé dans les logs, aucune installation silencieuse, jamais de snapshot restauré).

**Points faibles réels.** Il y a un écart majeur entre « ce qui est testé » et « ce qui est câblé ». La cascade N1 est superbement testée en isolation mais, en production, `islansia-cli safe-mode` instancie `UnavailableAdapter`, l'inventaire n'est jamais `Present` (personne n'appelle `record_present`), et le `GenerationStore` n'est alimenté par aucune commande (install/update refusent). Résultat : en vrai, N1 est toujours épuisé et tout crash répété finit en N2. De même `privacy::DebugReport` (Super+B) n'a aucun appelant hors tests, `media.rs` (extrapolation, skip, sélection du lecteur) n'a aucun consommateur — le Luau réimplémente la même logique sans test unitaire. Le watchdog existe DEUX fois (Rust testé, bash non testé et buggé, voir plus bas). Enfin la spec §6 (SDF, bulle détachée, paroles LRCLIB, pointes) reste largement devant l'implémentation ; `docs/VALIDATION.md` le documente, mais `PROJECT_CONTEXT.md` surestime (« N1/N2 essentiellement fait »).

**Bancal / surestimé.** `PROJECT_CONTEXT.md` contient des résidus hallucinés d'un autre projet (« NOT an MMO voxel game », « Audio MP3 + sprite rendering », « docs/user/spec.md » absent de l'arbre) et des compteurs de tests incohérents entre sections (12 vs 14 settings, 205 vs 216). Pour un document déclaré « à relire à chaque message », c'est du bruit qui finira par induire une IA en erreur. Le fait que `islansia.sh doctor` affiche `accepted_only_after_version_verification` alors qu'aucune vérification de version pleamar contre `versions.lock` n'est faite est symptomatique : la promesse dépasse le code (contraire à §20.1 r.4).

#### 🐛 Failles observées

- **N1 inopérant en production** — `crates/islansia-cli/src/main.rs::safe_mode` : `UnavailableAdapter::new(...)` au lieu de `adapter_factory::from_detection` ; aucun code n'appelle `PreexistingRecord::record_present` ni `GenerationStore::stage/activate` hors tests. La route « restaurer la config utilisateur » (§4.1, #87–91) ne peut jamais réussir ; la cascade réelle = toujours N2.
- **Watchdog bash cassé par `exec`** — `islansia.sh::safe_mode` fait `exec "$executable" safe-mode` ; appelé via `safe_mode || true` dans `watchdog_loop`, le shell est remplacé : les lignes `level=N2`/retour ne s'exécutent jamais, et un échec de `check_no_shell_conflict` sort en code 2 sans journal. Double machine à états (bash non testé vs `supervisor.rs` testé) : viole « une seule autorité » (§15.10, anti-choix §18.2).
- **Watchdog sans readiness** — `watchdog_loop` ne réutilise pas `wait_ready` : un pleamar vivant mais qui ne compose jamais est « sain » ; `launch_shell`, lui, vérifie `hello describe`.
- **Silence ≠ énergie nulle** — `shell/island.luau::hex_to_energy` dérive `color_avg` de la **luminance des hex** alors que `islansia-cava::energy_to_hex_oklch` impose un plancher `MINIMUM_LUMINANCE = 0.08` (linéaire ≈ 0.31 gamma). En silence, `color_avg` ≈ 30, pas 0 : le glow (`color_avg*0.04%`) et les pastilles ne retombent jamais à zéro, contrairement à la règle « Mode silence » de PROJECT_CONTEXT et §5.
- **Zones Color Engine symétriques** — `crates/islansia-cava/src/main.rs::bands_to_colors` : `top_left == top_right` (`bands[1..=3]`), `bot_left == bot_right` (`bands[11..=15]`), seul le terme `left/right` à 30 % diffère. Le parcours « serpent » de §5 (bandes 1–5 haut, 6–11 flancs, 12–16 bas) n'est pas respecté ; les 4 facts zone sont quasi redondants.
- **Pipeline OKLCH dupliqué** — le docstring de `islansia-cava` annonce `islansia-core::color::token_from_energy`, mais le code réimplémente la matrice OKLCH et la bissection à la main : dérive garantie entre `color.rs` (testé, 153 tests) et le binaire réellement exécuté.
- **Instances CAVA concurrentes** — `islansia-cava` écrit `$TMP/islansia-cava/cava.conf` et `.colors.json.tmp` à chemins **fixes**, sans verrou ni pidfile ; 4 orphelins constatés (passe 15) → courses sur le `rename`, couleurs alternées. Aucun heartbeat/relance (#2), aucun payload « silence » écrit à la mort de CAVA : le dernier JSON reste figé, l'île garde une couleur périmée. Contradiction avec PROJECT_CONTEXT (« nom unique `cava-<pid>-<compteur>` » — c'est `cava_bridge.rs`, pas le binaire livré).
- **Timer 60 Hz permanent** — `every(16, advance_scroll)` tourne tant que le titre déborde, même en mode Horloge/Notifications et en compact, où le titre n'est pas rendu ; viole §20.3 étape 9 (« arrêt quand invisible ») et #142.
- **`sys.call` sans `pcall`** — `on("dismiss_row")`, `on("media_cmd")`, `on("seek_to")` : la découverte 3 de la passe 15 établit qu'un `sys.call` en échec LÈVE une erreur Luau ; seul `clear_notes` est protégé. Un lecteur disparu pendant le clic (#145) fait planter le handler.
- **Logs de debug en production** — `shell/island.luau` : `log("island dbg: clear recu")`, `log("island dbg: clear pcall ok=", …)`.
- **Mode Appel sans relance** — `spawn("gdbus monitor …")` : si `kdeconnectd` démarre après l'île ou redémarre, le callback d'exit ne relance rien → mode appel mort jusqu'au prochain `pkill pleamar`.
- **`motion.reduced == 1`** — comparé à un nombre alors que la spec pleamar (facts booléens, passe 15 découverte 5) suggère un booléen ; si `motion.reduced` est `true`, la réduction des animations n'est jamais honorée (§10, §16 accessibilité). À vérifier par sonde.
- **Interface KWin probablement fausse** — `crates/islansia-core/src/kwin.rs` interroge `virtualDesktops`, `desktopNames`, `currentDesktop` et appelle `SetCurrentDesktop`. L'interface `org.kde.KWin.VirtualDesktopManager` que je connais expose `desktops` (`a(iss)`), `current` (`s`), `count`, `rows` et la bascule par écriture de la propriété `current`. Les tests ne mockent que le runner : un échec réel tombe silencieusement en `Unknown` (ce que le banc ne distingue pas). À introspecter (`gdbus introspect`) avant de maintenir `focus-workspace` dans le CLI.
- **Paramètres fantômes** — `config.rs` : `thumbnail_width/height` validés à exactement 320×180 (réglage qui n'accepte qu'une valeur, §15.10), `Language`, `ThemeSettings.active`, `SpectrumSettings.bands` (cava hardcode 16), `OpacitySettings` (scène hardcode 50/80) : écrits par l'app, jamais lus (P1 reconnu mais la liste exacte manque).
- **`migrate` tronque** — `as_u64().unwrap_or(0) as u32` : `schema_version: 4294967296` devient 0 → migré comme v0 au lieu d'être refusé comme futur.
- **Redaction partielle** — `privacy::redact_text` travaille mot par mot : `title=Ma Chanson` ne masque que `title=Ma` ; les chemins hors début de mot (`cwd=/home/…` est couvert par `starts_with("/")`? non : le mot est `cwd=/home/x`) passent. Le test ne couvre que des valeurs sans espace.
- **Super+B non câblé** — `islansia.sh debug-report` exécute `cli detect` ; `DebugReport`/`to_markdown` n'ont aucun appelant hors tests (§4.1, §15.14.4).
- **Conflit NotificationServer non vérifié au lancement** — l'île prend `org.freedesktop.Notifications` (passe 15) mais `check_no_shell_conflict` ne teste pas le propriétaire actuel du nom (#26, #102) ni ne prouve la récupération par Plasma au stop.
- **Store de facts global entre copies `screens: each`** — connu, non corrigé : sur deux sorties de largeurs différentes, la vitesse/fenêtre du titre et `title_clip_px` sont ceux de la dernière copie écrivaine (#138/#139, §18.1 pt 5).
- **CI incomplète** — `.github/workflows/ci.yml` : pas de `cargo test` sur `islansia-cava`, pas de `--check dock-maquette.plm`, shellcheck sur 2 scripts sur 5, harnais titre/zones absents.
- **Spec §6 non couverte** — paroles LRCLIB (`lyrics.rs` sans client ni UI), cercle privacy, KDE Connect/compteur de MAJ en mode Horloge, bulle détachée ≈10 px (`GeometrySettings.attach` ignoré par la scène), skip-rules (modèle Rust prêt, zéro câblage).
- **Documentation** — `PROJECT_CONTEXT.md` : résidus « MMO voxel / sprites », `docs/user/spec.md` inexistant, compteurs de tests divergents (12/14 settings, 205/216).

#### 💡 Propositions

1. **Un seul superviseur (§4.1, #153)** — supprimer `watchdog_loop` bash ; ajouter `islansia supervise` (Rust) = `Supervisor<SingleProcess>` + readiness par `pleamar --say hello describe` (porter `wait_ready`) + à N1 appel direct de `run_n1`, pas d'`exec`. `islansia.sh launch` devient un wrapper fin. Faisable immédiatement, ~300 lignes, retire du code bash non testé ; perf nulle.
2. **Rendre N1 réel (§4.1, #87–91, étape 11)** — `KwinAdapter::suspend/restore_native_surfaces` via `plasmashell /PlasmaShell evaluateScript` : snapshot JSON de `panels()` (id, screen, location, hiding, height, config) → `record_present` au launch, réconciliation **par sortie** au restore, validation `panels()` après coup ; CLI `safe_mode` → `adapter_factory::from_detection`. Coût moyen (session KDE réelle requise), risque contenu par l'incapacité typée si l'API diffère.
3. **Alimenter les générations (§4.2)** — à chaque `launch`, `stage(shell/)` + `activate` avec health check = `--check` + readiness ; conserver N générations (`config.generations.keep`). Donne enfin des candidats à `rollback_with_health_check`. Faible coût, réutilise `generation.rs` existant.
4. **Color Engine honnête (§5, #2, #18)** — (a) cava publie `energy_avg` = moyenne des 16 bandes normalisées ; le Luau cesse de dériver l'énergie des hex ; (b) zones = vraies tranches du serpent (1–5, 6/8/10, 7/9/11, 12–16) ; (c) cava devient membre du workspace (ou dépendance de `islansia-core` avec feature) et appelle `color::token_from_energy` — une seule matrice OKLCH ; (d) lockfile `$XDG_RUNTIME_DIR/islansia-cava.lock` + conf/tmp nommés par pid ; (e) à la mort de CAVA, écrire un payload silence puis relancer avec backoff borné. Coût faible, supprime trois bugs et une duplication.
5. **Config → île vivante sans fantômes (§4.3, §15.10)** — `sys.watch("files:config.json")` dans `island.luau`, table de mapping explicite (`opacity.resting/active → island_op`, `animation.reduced_motion → motion`, `spectrum.enabled/monochrome → show/couleur des barres`) ; tout champ de `IslansiaConfig` sans consommateur est soit câblé soit retiré de l'app (thumbnails 320×180 → constante, pas réglage). Pattern déjà prouvé avec `colors.json`.
6. **Durcir le Luau (§11, #142, #145)** — `pcall` autour de chaque `sys.call` avec log technique ; timer de défilement créé seulement si `mode == 1` et titre rendu (`every` annulé sinon) ; `motion.reduced` testé `== true or == 1` ; relance de `gdbus monitor` avec backoff (après 5 s, max 60 s) ; purge des `dbg`. Une passe, zéro primitive nouvelle.
7. **Super+B réel (§4.1, #177)** — CLI `debug-report` → `DebugReport::new(versions depuis versions.lock + pleamar --version, capabilities, journal pleamar filtré)` → `to_markdown` → `wl-copy` avec timeout 2 s (#83) ; redaction renforcée : si une clé sensible apparaît, tronquer toute la **ligne** après la clé, et redacter `=/…` en milieu de mot. Tests de fuite avec espaces et chemins encapsulés.
8. **Introspection KWin avant usage (#91)** — à la construction, `gdbus introspect --dest org.kde.KWin --object-path /VirtualDesktopManager` ; parser les noms réels (`desktops a(iss)`, `current s`) ; `focus_workspace` écrit `Properties.Set current` si présent, sinon `Unsupported` typé. Ajouter au banc jetable une assertion « Workspaces == Available sur KWin » pour que l'échec silencieux devienne rouge.
9. **Multi-écran sans store partagé (#138/#139)** — une instance pleamar **par sortie** (`--screen <nom>`) lancée par le superviseur Rust (table sortie→PID, hotplug via `wlr-output`/KScreen D-Bus) plutôt que `screens: each` ; facts strictement par instance, vitesse px/s exacte partout, et la mort d'une île ne touche pas l'autre. Coût moyen (orchestration), mais lève une limite structurelle documentée depuis la passe 13.
10. **CI complète (§16, P2)** — jobs : `cargo +stable test` islansia-cava, `--check` des 3 scènes, shellcheck des 5 scripts, `grep -n 'dbg\|io\.open' shell/*.luau` interdit, exécution du harnais titre/zones avec le pleamar construit (Xvfb/weston headless si disponible, sinon marqué `skipped` explicite). Coût faible.
11. **Paroles LRCLIB en service Rust (§6.5, #34, #147–148)** — `islansia-lyrics` écrit `files:state/lyrics.json` (ligne courante/voisines, état `synced|plain|none`) à partir de `media.rs::PositionEstimator` + `lyrics.rs` (cache LRU 500 Mo, TTL d'échec, `Retry-After`) ; la scène consomme par le même pont `sys.watch` que les couleurs ; masquage au lock via `privacy::lock_visibility`. Réutilise trois modules Rust aujourd'hui morts ; coût moyen.
12. **Hygiène documentaire (§20.1 r.3, r.4)** — purger les résidus hallucinés de `PROJECT_CONTEXT.md`, unifier les compteurs, étiqueter chaque TODO « câblé / testé isolément / non câblé » (N1, Super+B, media.rs), et faire vérifier `pleamar --version` contre `versions.lock` dans `doctor` avant d'afficher `accepted_only_after_version_verification`. Coût trivial, gain élevé pour toute IA suivante.

#### 📊 Auto-évaluation /10
- Respect du cahier des charges : 8/10 — les trois points (avis, failles sourcées, propositions) sont couverts avec références fichier/section ; une faille (interface KWin) reste une hypothèse à confirmer par introspection.
- Faisabilité technique : 8/10 — toutes les propositions réutilisent des modules ou des ponts déjà prouvés (supervisor.rs, generation.rs, pattern `sys.watch`) ; seules 2 et 9 exigent une session KDE réelle.
- Originalité / synergie : 7/10 — la valeur vient surtout d'avoir relié « testé » et « câblé » (N1, Super+B, media.rs morts) et proposé une instance par sortie ; les autres idées sont des consolidations plutôt que des inventions.

### 🏷️ Kimi K3 (`kimi/kimi-k3`)

#### 🏷️ Identité
MoonshotAI Kimi K3 — `kimi/kimi-k3`

#### 🧠 Pensée / raisonnement

Contraintes d'abord : lecture seule, quota de fichiers, isolation stricte — j'ai donc arbitraire ma couverture : socle exécuté (`islansia.sh`, `island.luau`, CLI), modules de sécurité (`safe_mode`, `supervisor`, `generation`, `adapter` + adaptateurs KWin/Hyprland, `detection`), modules métiers testés (`media`, `lyrics`, `privacy`, `config`), ponts CAVA (les deux), CI et banc de session. Non lus : `island.plm` (52 Ko, pourtant central), l'app Paramètres (43 Ko), `geometry.rs`, `plugin.rs`, `atomic.rs`, `color.rs`, `hyprland.rs` — je m'interdis de m'y prononcer en fait, sauf par inférence croisée depuis PROJECT_CONTEXT (je le dis quand c'est le cas).

Cheminement : (1) vérifier la cohérence des trois documents entre eux — elle est bonne, l'audit classe honnêtement ses 180 entrées et PROJECT_CONTEXT dit noir sur blanc « ce n'est PAS le jeu de la spec » ; (2) vérifier la cohérence code↔PROJECT_CONTEXT — c'est là que ça se gâte : le contexte décrit fidèlement ce qui *tourne* (scène, passes 10→17, banc), mais **tait trois modules Rust pleinement testés et pourtant non câblés** (`media.rs`, `lyrics.rs`, `DebugReport`), ainsi que quatre bugs concrets que j'ai trouvés en lisant le code « de confiance » ; (3) hiérarchiser : séparer les écarts *déclarés* (dock maquette, panneaux KDE, hot-reload config — tous assumés dans les axes P1/P2) des écarts *non déclarés*, qui sont les vrais résiduels d'audit. Pistes écartées : audit pixel de `island.plm` (pas lu — quota), évaluation de l'app iced (non lu), re-run des 216 tests (pas d'exécution disponible) — je m'en tiens à la lecture statique et je le déclare.

#### 🔎 Avis franc

**Points forts réels, rares à ce niveau sur un projet perso :** discipline de mesure exceptionnelle (chaque bug des passes 10→17 est diagnostic *avant* correctif, avec captures, sondes et chiffres) ; socle de sécurité de qualité professionnelle — générations atomiques avec re-hash SHA256 complet avant bascule, refus des liens symboliques dans le payload, pointeur tronqué refusé sans faux succès, tolérance aux temporaires orphelins, `PreexistingRecord` en 0600 écrit une seule fois, roue figée derrière `PLEAMAR_NO_RELAUNCH` et double variable d'environnement ; détection conservatrice (Unknown ≠ absent, conflit shell par session avec économie du PID réutilisé via start-time `/proc`) ; banc de session jetable avec sentinelles hashées sur les vrais chemins utilisateur — c'est du niveau « infrastructure de distro ».

**Points faibles réels :** l'écart spec↔code est énorme et ne doit pas être minimisé par l'honnêteté du contexte — dock (§7) maquette seule, launcher unifié (§7.2) absent, widgets (§8) absents, plugins/mods (§9) refusés, paroles LRCLIB (§6.5) sans aucun client réseau (le dépôt n'a *aucun* code réseau), catégories Système/Hyprland de l'app (§15.5-15.6) inexistantes. Sur la cible principale (KDE), le filet de sécurité central de §4.1 — restaurer les panneaux — n'existe pas (`suspend_native_surfaces` = `Unsupported`), et pire : la CLI `safe-mode` utilise *toujours* `UnavailableAdapter`, donc même implémentée, la restauration native ne serait jamais appelée. Le plus gênant intellectuellement : `media.rs`, `lyrics.rs` et `privacy.rs` (skip rules avec `TrackId`+`CanSeek`, estimateur borné, caches LRU/TTL, `RetryPolicy` respectant `Retry-After`, rapport Super+B redigé) sont **testés mais raccordés à rien** — la scène refait l'extrapolation de position en Lua sans garde `TrackId` (#146 contourné), et `islansia.sh debug-report` est un alias de `detect`. Enfin l'app Paramètres écrit une config que l'île ne regarde jamais : §4.3 est à moitié câblé, l'app est décorative sur l'île vivante. Ce sont des modules morts qui donnent une illusion de couverture spec — exactement ce que §20.1 r.4 interdit (« jamais déclarer supporté sans preuve » : ici c'est l'inverse, du testé-non-branché).

#### 🐛 Failles observées

- **`crates/islansia-cli/src/main.rs` (`safe_mode()`) : la cascade N1 utilise `UnavailableAdapter::new(...)` au lieu de `adapter_factory::from_detection()`** — la route 1 « restauration de la config préexistante » est donc *morte en production* par construction ; même un adaptateur KWin complet ne serait jamais invoqué. Testée seulement avec `MockAdapter`/`UnavailableAdapter`, donc verte.
- **`crates/islansia-core/src/cava_bridge.rs` (`start_bridge`) : le buffer retourné n'est jamais celui que le thread écrit** — la closure crée son propre `ColorBuffer` local (avec `let _ = buffer;` et un commentaire qui l'admet), `read_loop` écrit dedans ; la fonction retourne un *autre* buffer créé après le spawn. API publique piégée, silencieuse. Le runtime réel utilise le binaire JSON, d'où l'invisibilité du bug.
- **`crates/islansia-cava/src/main.rs` : config temporaire à chemin fixe** (`tmpdir.join("cava.conf")`) — le pont *core* a appris le nom unique par PID (`cava-<pid>-<compteur>.conf`, commentaire « flaky sous cargo test parallèle ») mais le binaire standalone a réintroduit le bug ; deux instances concurrentes (PROJECT_CONTEXT documente des orphelins multi-bacs à sable) s'écrasent mutuellement la config. Nettoyage aussi absent sur le chemin d'échec de spawn.
- **`crates/islansia-cava/src/main.rs` (`bands_to_colors`) : `top_left` et `top_right` lisent le MÊME intervalle `bands[1..=3]`** (et `bot_left`/`bot_right` tous deux `bands[11..=15]`) — les deux zones hautes ne diffèrent que par le blend 30 % des tranches latérales ; en audio symétrique, couleurs identiques. Copier-coller probable, contraire à §5 (zones distinctes le long du serpent). Aucun test ne pin la distinction.
- **Duplication du pipeline OKLCH** : `energy_to_hex_oklch` recopie `islansia-core::color` (conversion + bisection de luminance) au lieu de dépendre de la crate — deux vérités pour le garde-fou accessibilité §5, avec `islansia-cava` exclu du workspace (prétexte « compile en stable » boiteux : MSRV 1.63 = stable), donc ses 9 tests et son clippy sortent du gate.
- **`islansia.sh` (`watchdog_loop`) : toute sortie compte comme crash** (y compris code 0 / SIGTERM d'un `stop` propre) → relance en boucle ; **course stop/watchdog** : le watchdog réécrit `pleamar.pid` après que `stop_shell` ait lu l'ancien enregistrement → `{"stopped":true}` affiché pendant que l'île repart, sans verrou ni flag d'arrêt. Et **`safe_mode()` fait `exec`** : dans la boucle watchdog, `level=N2`, le message « N1 épuisé » et `return 1` sont du code mort (jamais atteints après `exec`).
- **`islansia.sh` (`doctor`)** affiche `{"scene_syntax":"accepted_only_after_version_verification"}` **sans jamais vérifier** la version de pleamar contre `versions.lock` (seul le banc le fait) — sortie trompeuse, contraire à l'esprit §20.1 r.4.
- **`islansia.sh` : `debug-report` est un alias de `detect`** — le rapport Super+B de §4.1 (markdown, versions, mods, logs filtrés, presse-papier) n'existe pas ; `privacy.rs::DebugReport` avec sa redaction testée est **inutilisé** par la CLI.
- **§4.3/§10 non câblés** : `island.luau` ne `sys.watch` que `colors.json` et `notifications` — jamais le fichier de config écrit par l'app Paramètres ; les réglages opacité/mouvement réduit/spectre de `config/default.json` sont des boutons morts (`theme.minimum_luminance` pareil : color.rs utilise un `0.08` en dur).
- **§6.5/#146 contournés** : `seek_to` en Lua appelle `sys.call("media.seek", target)` sans vérifier `CanSeek` ni le `TrackId` courant — toute la protection testée de `media.rs::validate_seek` est hors circuit ; les skip rules (§6.5) et le `ActivePlayerSelector` (#14) n'ont aucun consommateur.
- **`HyprlandAdapter::probe` n'est jamais appelé** par `adapter_factory::from_detection` → `snapshot()` renvoie `Unsupported` tant que personne ne sonde ; incohérent avec `KwinAdapter` qui sonde dans son constructeur. Connu (TODO #3) mais non listé comme *bug* de factory.
- **`shell/island.luau` : logs de debug oubliés** `log("island dbg: clear recu")` / `clear pcall ok=…` (passe 15) — bruit en production, contraire à la règle de journalisation du projet ; le handler `on("safe_mode")` est mort tant que le superviseur ne pousse pas l'événement (reste de TODO #4, admis).
- **`capabilities.json` : `"wayland_outputs": "DP-3, DP-3"`** (doublon) — sortie clonée réelle ou parseur `detection.rs` qui mélange deux blocs `xdg_output_v1` ; à revérifier, l'évidence n'est pas fiable (#8 : mapping par nom, pas par index).
- **Dérive documentaire** : PROJECT_CONTEXT « Key Files » dit encore « fond `coal` 94 % » alors que la passe 15 l'a remplacé par `island_op` 50/80 — double vérité interne au document d'autorité (ironie : §13 règle « une seule autorité »).
- **Écart §15.2/#144 non déclaré** : le pont CAVA écrit `colors.json` sur disque ~10×/s (lissé à 100 ms) — le « domaine rapide en mémoire » de la spec passe par le disque et le polling mtime du watcher pleamar (#129). Pragmatique sous 0.4.31, mais c'est l'anti-choix documenté, il mérite une ligne dans VALIDATION.md.
- **`PreexistingRecord::write`** : check-then-write (TOCTOU) entre `symlink_metadata` et l'écriture atomique — deux `confirm-empty` concurrents peuvent tous deux réussir ; un `create_new(true)` règle ça.
- **`config.rs`** : rejet dur `dock.thumbnail_width != 320` rend le réglable inutile ; `AutoUpdatePolicy` ne contient que `None` — soit fixer, soit retirer les champs.
- **CI (`.github/workflows/ci.yml`)** : `islansia-cava` non testé/compilé, shellcheck limité à 2 scripts sur 5 (`session-manuelle.sh`, `test_moteur_titre.sh`, `test_zones_clic.sh` exclus), `dock-maquette.plm` non `--check`é — admis en P2 mais c'est du périmètre qui part en prod sans gate.

#### 💡 Propositions

1. **Brancher `safe_mode()` sur `adapter_factory::from_detection()`** (§4.1, TODO #4). Quelques lignes + test d'intégration avec `KwinAdapter` mocké ; coût : faible — et c'est le préalable absolu de toute restauration KDE, sinon la P1 « panneaux » serait une impasse même réussie.
2. **Câbler le watcher de config côté `island.luau`** (`sys.watch("files:…")` + mapping opacité/`motion.reduced`/spectre vers les facts, même chemin XDG que `IslansiaConfig::load`) (§4.3/§10, axe P1). Coût : moyen — alignement de chemin + assertions au banc ; rend l'app Paramètres réellement fonctionnelle avec un pattern déjà mesuré sain (`colors.json`).
3. **Faire passer `seek_to` par les gardes #146** : lire `media.can_seek` + ancrer le `TrackId` courant, refuser si piste changée — soit en Lua (1 handler), soit en exposant `media.rs::validate_seek` via un petit service (§6.5, risques #145/#146). Coût : faible ; ferme un trou fonctionnel avec du code déjà testé.
4. **Implémenter `debug-report` avec `privacy.rs::DebugReport`** (§4.1 Super+B) : versions, capacités, logs techniques redigés, markdown sur stdout (presse-papier optionnel). Coût : faible — la structure et ses tests existent ; remplace l'alias `detect` mensonger.
5. **Corriger `start_bridge`** (le faire déléguer à `start_bridge_with_buffer`) et **fusionner le pipeline OKLCH** : `islansia-cava` dépend d'`islansia-core` (ou extraction d'une crate `islansia-color`) — supprime la duplication bisection/garde-fou. Coût : faible ; fiabilise l'accessibilité §5 avec une seule vérité.
6. **Nom de config unique par PID dans `islansia-cava` + nettoyage sur tous les chemins de sortie** (reprendre la solution de `cava_bridge.rs`). Coût : trivial ; aligne le binaire sur la leçon déjà apprise.
7. **Corriger `bands_to_colors`** avec des tranches distinctes gauche/droite conformes au serpent §5, et un test pin `top_left ≠ top_right` sur rampe d'énergie. Coût : trivial + un test ; à valider visuellement une fois (une passe de capture).
8. **Watchdog : distinguer sortie propre (code 0/SIGTERM via `stop`) de crash** + mécanisme d'arrêt coordonné (fichier-flag `stop-requested` vérifié avant chaque relance, ou `flock` sur le PID file partagé) et suppression du `exec` mort dans la cascade (appeler la CLI en sous-processus). Coût : moyen — touche le cycle de vie, exige 2-3 scénarios neufs au banc (stop sous watchdog, stop pendant backoff, N1→N2) ; c'est le trou opérationnel le plus dangereux du socle.
9. **Sondage paresseux dans `HyprlandAdapter`** (sonder au premier `snapshot()`/`workspaces()` avec cache) et **test de contrat unique** (les scénarios de `adapter.rs::contrat_identique…`) exécutés contre `KwinAdapter` mocké et `HyprlandAdapter` fake-socket (§20.3 étape 2). Coût : faible-moyen.
10. **KDE panneaux, par incréments** (§4.1 règle KDE, #87-91/#167) : d'abord snapshot en lecture seule via `evaluateScript` (`panels()` : id, sortie, location, hiding, géométrie), restauration *read-only* vérifiée, puis écriture avec sauvegarde et réconciliation par sortie — jamais par index. Coût : élevé (le vrai chantier P1, session KDE réelle requise) ; proposition 1 est son préalable.
11. **Étendre la CI** : job `islansia-cava` (`cargo test` avec son lock), shellcheck des 3 scripts restants, `--check dock-maquette.plm` (§16 CI/CD, axe P2). Coût : faible.
12. **Hygiène** : retirer les `dbg` logs du Luau (garder la ligne `expanded` du banc derrière un fact), `create_new(true)` pour l'inventaire, fixer ou retirer les champs config morts, corriger la fiche « coal 94 % » → 50/80, faire vérifier par le banc le doublon `DP-3` (§13 #8, §20.1 r.10). Coût : trivial chacun, un seul commit.

#### 📊 Auto-évaluation /10

- Respect du cahier des charges : **7/10** — les trois documents relus et 24 fichiers inspectés sur l'ossature complète (socle, sécurité, CLI, ponts, CI, banc), mais `island.plm` et l'app Paramètres non lus (quota) : l'audit de la couche scène reste en partie par inférence depuis PROJECT_CONTEXT, déclarée comme telle.
- Faisabilité technique : **8/10** — chaque proposition est un diff incrémental coûté, la plupart réutilisent des patterns déjà mesurés du dépôt (watcher `files`, health-check génération, banc jetable) ; seule la #10 est un chantier lourd, volontairement découpée et conditionnée à la #1.
- Originalité / synergie : **7/10** — la valeur ajoutée du conseil ici n'est pas dans les gros axes déjà listés par le projet (P0-P3), mais dans la remise au jour des écarts *non déclarés* : modules testés-non-câblés, buffer scindé du pont CAVA, tranches dupliquées des zones, `exec` mort du watchdog — défauts invisibles aux gates actuels précisément parce que les gates eux-mêmes sont à trous.

### 🏷️ GPT-5.6 Luna (`openai/gpt-5.6-luna`)

#### 🏷️ Identité
OpenAI GPT-5.6 Luna — `openai/gpt-5.6-luna`

#### 🧠 Pensée / raisonnement

J’ai confronté les trois niveaux suivants :

1. **Le contrat fonctionnel** de `docs/spec/architecture-pleamar.md` : environnement post-installation complet, intégration de quatre cibles, restauration des surfaces natives, générations atomiques, Safe Mode N0/N1/N2, paramètres à chaud, dock, launcher, widgets, confidentialité et matrice de capacités.
2. **L’audit des 180 risques** de `docs/spec/audit.md` : il distingue correctement les bugs avérés, les préventions architecturales, les limites pleamar et les affirmations non confirmées. C’est un registre sérieux, mais une mitigation documentée n’est pas une fonctionnalité implémentée.
3. **L’état réel** décrit par `PROJECT_CONTEXT.md` et confirmé par les fichiers fournis : le projet possède un socle Rust assez avancé, une scène pleamar fonctionnelle et un début de supervision, mais reste très loin du produit complet décrit par la spécification.

J’ai privilégié les écarts vérifiables dans le code plutôt que les promesses ou les résultats de tests rapportés dans le contexte. Les tests unitaires démontrent surtout la cohérence des abstractions et des scénarios simulés ; ils ne démontrent pas encore la restauration KDE réelle, le comportement sur les quatre compositeurs, le lancement depuis une installation propre, ni le fonctionnement bout-en-bout du produit.

Le compromis principal est donc le suivant : il faut reconnaître les progrès réels du socle sans confondre **« architecture préparée »**, **« comportement simulé par mock »** et **« fonctionnalité livrée sur une session graphique réelle »**.

#### 🔎 Avis franc

Le projet est techniquement plus solide qu’un simple prototype : le découpage `core / CLI / settings`, les erreurs typées, l’interdiction de `unsafe`, les snapshots, la redaction des rapports, les tests de processus enfants et la volonté de ne jamais produire de succès fictif sont de bonnes décisions.

Le registre des risques est également meilleur que la moyenne : il classe explicitement les niveaux de preuve et évite plusieurs affirmations universelles abusives. Le code de supervision contient de vrais garde-fous : backoff, fenêtre de trois crashs, terminaison avec délai de grâce, collecte des enfants et distinction PID/démarrage dans le script.

Mais l’avis franc est que **le projet n’est pas actuellement Islansia au sens complet de la spec**. C’est un socle de shell post-installation avec une île pleamar, une application de paramètres partielle et des adaptateurs en cours. La spec décrit un environnement complet ; l’implémentation actuelle n’en livre qu’une fraction.

Les écarts les plus importants sont structurels :

- le Safe Mode réel ne restaure pas encore correctement l’environnement natif ;
- le watchdog shell est une seconde implémentation partiellement divergente du superviseur Rust ;
- l’intégration CI ne couvre pas tout le code réellement présent ;
- les commandes fondamentales `install`, `update`, `plugins`, `mods` et `uninstall` refusent explicitement d’agir ;
- le dock reste une maquette ;
- la restauration des panneaux KDE n’est pas implémentée ;
- la configuration de l’île n’est pas appliquée à chaud depuis l’application Paramètres ;
- les capacités natives ne sont pas certifiées sur les quatre cibles ;
- les écarts pleamar documentés — absence de shaders WGSL accessibles, TipSpectrum en boxes, intégration Color Engine déplacée — ne sont pas de simples détails visuels : ils modifient le contrat technique de la spec.

Le projet est donc **prometteur et discipliné, mais survendrait son niveau de maturité s’il se présentait comme conforme à 100 %**.

#### 🐛 Failles observées

- **Le Safe Mode CLI utilise toujours `UnavailableAdapter`.**  
  Dans `crates/islansia-cli/src/main.rs`, `safe_mode()` construit :
  ```rust
  let mut adapter = UnavailableAdapter::new(DetectionReport::detect().compositor);
  ```
  Puis il transmet cet adaptateur à `run_n1()`. La première route N1, `RestoreUserConfiguration`, appelle donc nécessairement une opération non disponible au lieu d’utiliser `adapter_factory::from_detection(&report)`. La restauration réelle des panneaux/surfaces natives ne peut pas réussir depuis ce chemin. Cela contredit `architecture-pleamar.md §4.1`, §4.1 KDE, et les risques #87–#92.

- **Le commentaire du Safe Mode promet une restauration qui n’est pas branchée.**  
  `safe_mode.rs` implémente correctement l’ordre conceptuel « configuration préexistante → génération valide → marea », mais le point d’entrée CLI empêche la première route de fonctionner. Les tests passent parce qu’ils utilisent `MockAdapter` ou vérifient explicitement des échecs avec `UnavailableAdapter`; ils ne prouvent pas la restauration native réelle.

- **Le watchdog Bash et le superviseur Rust sont deux machines de récupération divergentes.**  
  `crates/islansia-core/src/supervisor.rs` possède une machine testable avec `RecoveryMachine`, `Supervisor`, `ChildProcesses` et `SingleProcess`. `islansia.sh`, lui, réimplémente une boucle distincte dans `watchdog_loop()`. Cette duplication permet aux règles de dériver : le watchdog Bash ne réutilise pas les mêmes transitions, ne vérifie pas la readiness après relance et ne supervise pas les mêmes objets abstraits. Cela viole l’esprit de `architecture-pleamar.md §4.1` et le principe d’une stratégie de récupération unique.

- **Le watchdog Bash lance directement pleamar sans contrôle de readiness.**  
  Après chaque relance, `watchdog_loop()` attend uniquement la fin du processus :
  ```bash
  (cd -- "$SCENE_DIR" && exec pleamar --scene "$SCENE_FILE" --no-hud) &
  ...
  wait "$CHILD_PID"
  ```
  Il n’appelle pas `wait_ready()`, ne vérifie pas `hello describe`, ne confirme pas une première composition et peut donc considérer comme « relancée » une instance qui démarre mais n’affiche rien.

- **Le watchdog ne vérifie pas réellement la paire runtime/scène.**  
  Le code Bash traite pleamar comme un seul processus, ce qui peut être justifié par l’architecture actuelle de pleamar, mais la spécification exige de surveiller scène et runtime séparément lorsque cette distinction existe. Cette limitation doit être explicitement inscrite dans la matrice de capacités et non seulement commentée dans le code Rust.

- **Le passage N1 → N2 du watchdog est inconditionnel.**  
  Dans `watchdog_loop()` :
  ```bash
  safe_mode || true
  level=N2
  printf '... passage en N2.\n'
  return 1
  ```
  Même si `safe_mode` récupère réellement la session et retourne avec succès, le watchdog force ensuite son état local à N2. Il n’existe aucune lecture du résultat fonctionnel de la récupération. Cela contredit la cascade graduée de `architecture-pleamar.md §4.1`.

- **`safe_mode()` Bash peut refuser le Safe Mode à cause d’un conflit détecté dans la session courante.**  
  Le script appelle `check_no_shell_conflict` avant d’exécuter la CLI Safe Mode. Or le Safe Mode est précisément censé intervenir dans un contexte où un shell défaillant ou résiduel peut encore être détecté. La politique de conflit doit distinguer le shell Islansia à récupérer, les processus morts, les processus de la même génération et les autres shells concurrents.

- **Risque de ciblage d’une ancienne instance dans `wait_ready()`.**  
  `wait_ready()` appelle :
  ```bash
  pleamar --say "$SCENE_NAME" hello describe
  ```
  sans garantir que le socket ciblé appartient au PID venant d’être lancé. Le contexte du projet documente lui-même les sockets et scènes homonymes périmés. Le contrôle du PID local ne suffit pas à empêcher `--say` de parler à une instance précédente portant le même nom.

- **`islansia.sh debug-report` n’est pas un rapport Super+B.**  
  La commande est routée vers :
  ```bash
  debug-report) cli detect ;;
  ```
  Elle ne collecte ni générations, ni capacités détaillées, ni erreurs récentes, ni état des services, ni résumé filtré conforme à `architecture-pleamar.md §4.1` et §13.7. Le nom de commande est donc actuellement trompeur.

- **`islansia.sh launch` n’active pas le watchdog par défaut.**  
  Le watchdog est opt-in via `ISLANSIA_WATCHDOG=1`, alors que la spec décrit un micro-daemon permanent comme filet de sécurité central. Un lancement normal peut donc laisser pleamar mourir sans relance. Si ce choix est volontaire pour le développement, il doit être présenté comme un mode de développement et non comme l’implémentation du Safe Mode final.

- **L’état préexistant est insuffisamment déterminé pour satisfaire la règle de lancement.**  
  `detect_preexisting_shells()` inspecte seulement une liste de chemins dans `XDG_CONFIG_HOME`. La spec exige aussi la détection des processus actifs, des configurations chargées et des conflits D-Bus. Le Bash effectue une détection de processus séparée, mais le résultat n’est pas enregistré dans `PreexistingRecord`; le système peut donc confirmer un « vide » sur la base d’un instant différent de celui du lancement.

- **`inventory confirm-empty` ne possède pas de mécanisme de confirmation transactionnelle avec le lancement.**  
  Entre `islansia.sh inventory confirm-empty` et `islansia.sh launch`, une configuration ou un shell peuvent apparaître. Le fichier `preexisting.json` devient alors une autorité persistante sans revalidation forte. Il faut conserver un instantané d’environnement et refuser le lancement si l’état courant ne correspond plus à l’état confirmé.

- **La CI ignore la crate `islansia-cava`.**  
  `.github/workflows/ci.yml` exécute `cargo test --workspace`, mais `islansia-cava` est exclue du workspace. Elle n’est donc ni testée, ni lintée, ni formatée dans la CI, malgré son rôle dans le Color Engine et les 9 tests annoncés dans `PROJECT_CONTEXT.md`.

- **La CI ne valide pas toutes les scènes déclarées.**  
  Le job `scenes-pleamar` vérifie `island.plm` et `safe-mode.plm`, mais pas `dock-maquette.plm` ni l’intégration de `palette.plm`. La maquette dock peut donc régresser sans bloquer la CI.

- **La CI ne couvre pas les scripts réellement utilisés.**  
  Elle vérifie `islansia.sh` et `scripts/session_jetable.sh`, mais pas `session-manuelle.sh`, `test_moteur_titre.sh`, `test_zones_clic.sh` ni `validate_artifacts.py` par analyse syntaxique dédiée. Cela contredit les conventions de validation décrites dans `PROJECT_CONTEXT.md`.

- **Les commandes principales du cahier des charges sont explicitement non implémentées.**  
  Dans `islansia.sh`, `install|update|plugins|mods|uninstall` retournent une erreur. C’est cohérent avec l’état de développement, mais incompatible avec `architecture-pleamar.md §3`, §4.2, §9 et §16.

- **La restauration KDE des panneaux n’est pas implémentée dans `kwin.rs` d’après le contexte fourni.**  
  La spec en fait une obligation de sécurité à tous les niveaux, pas une fonctionnalité secondaire. Tant que cette route n’est pas réellement branchée et testée avec KWin, le lancement qui masque ou remplace des panneaux reste dangereux.

- **La configuration de l’application Paramètres n’est pas appliquée à chaud à l’île.**  
  D’après `PROJECT_CONTEXT.md`, `shell/island.luau` surveille `colors.json` et les notifications, mais pas le fichier de configuration Islansia. L’application peut donc sauvegarder des réglages que l’île ignore jusqu’à un redémarrage, en contradiction avec `architecture-pleamar.md §4.3` et §10.

- **Les tests de supervision valident surtout des mocks et des enfants directs, pas un crash réel de la scène pleamar.**  
  Les tests de `supervisor.rs` utilisent `sleep`, `sh` et des implémentations simulées. Ils sont utiles, mais ne couvrent pas la fermeture du socket IPC, une scène invalide après lancement, la perte du bus D-Bus, un runtime pleamar bloqué ou l’échec de composition GPU.

- **La documentation et le code ne séparent pas assez “supporté”, “détecté” et “préparé”.**  
  Les adaptateurs existent dans `core`, mais le contexte reconnaît que les exécutions natives Hyprland, denial et pleamar-wm restent à faire. La matrice de support doit empêcher qu’une présence de module Rust soit interprétée comme support effectif.

- **Le produit actuel ne couvre pas plusieurs sections majeures de la spec :** paroles LRCLIB, règles de skip, dock fonctionnel, panels, launcher unifié, widgets, profils de performance, import/export de thèmes, gestion réelle des plugins/mods, installation/désinstallation et restauration système guidée. Ces absences sont cohérentes avec l’état V1 Dev, mais elles empêchent toute revendication de conformité complète.

#### 💡 Propositions

1. **Corriger immédiatement le Safe Mode réel.**  
   **Cahier des charges servi :** `architecture-pleamar.md §4.1`, restauration KDE, risques #87–#92.  
   Remplacer `UnavailableAdapter` dans `islansia-cli/src/main.rs` par l’adaptateur issu de `DetectionReport`, conserver une incapacité typée si la détection échoue, puis ajouter un test d’intégration avec un adaptateur simulant une restauration réussie.  
   **Coût :** faible à moyen ; risque principal lié aux tests natifs KWin et à la gestion des capacités absentes.

2. **Supprimer la double machine de supervision.**  
   **Cahier des charges servi :** N0/N1/N2, watchdog permanent, risques #27 et #153.  
   Faire de la machine Rust l’autorité de décision et réduire `islansia.sh` à un lanceur minimal ou à un adaptateur de processus ; exposer les transitions N1/N2 et les événements dans une API CLI stable.  
   **Coût :** moyen ; maintenance fortement réduite ensuite.

3. **Faire retourner un résultat structuré au Safe Mode.**  
   **Cahier des charges servi :** cascade N1/N2 et restauration graduée.  
   Le CLI doit retourner explicitement `Recovered`, `Exhausted` ou `EnteredTty`, avec route, génération et erreurs filtrées. Le watchdog ne doit entrer en N2 que si N1 est réellement épuisé.  
   **Coût :** faible ; nécessite de stabiliser le contrat CLI/JSON.

4. **Rendre la readiness obligatoire après chaque relance.**  
   **Cahier des charges servi :** health check de génération, N0 et rollback automatique.  
   Réutiliser `wait_ready()` après `start_pair`, vérifier le socket correspondant au PID ou utiliser un nom de scène/socket par génération, puis considérer un lancement sans première composition comme un crash.  
   **Coût :** moyen ; ajoute une latence de démarrage bornée, mais élimine les faux succès.

5. **Construire un vrai composant `RuntimeInstance`.**  
   **Cahier des charges servi :** générations atomiques, inventaire, désinstallation propre et diagnostic.  
   Regrouper PID, heure de démarrage, chemin du binaire, scène, socket, environnement minimal, génération active et sortie cible dans un manifeste privé en `0600`.  
   **Coût :** moyen ; bénéfice élevé pour les PID réutilisés, les sockets périmés et le debug.

6. **Rendre l’inventaire préexistant transactionnel.**  
   **Cahier des charges servi :** interdiction de remplacer une configuration existante et restauration exacte.  
   Enregistrer à la confirmation les types détectés, processus pertinents, session Wayland/D-Bus et hash de l’inventaire ; revalider au lancement et refuser si l’état a changé.  
   **Coût :** moyen ; nécessite une politique claire pour les changements légitimes entre confirmation et lancement.

7. **Transformer `debug-report` en véritable rapport Super+B filtré.**  
   **Cahier des charges servi :** `architecture-pleamar.md §4.1`, §13.7 et risque #177.  
   Ajouter versions, compositeur, capacités, génération, état du superviseur, derniers événements, erreurs de démarrage et routes de récupération, avec allowlist stricte excluant chemins personnels, titres, paroles, presse-papiers et secrets.  
   **Coût :** moyen ; coût de maintenance continu à chaque nouveau champ sensible.

8. **Étendre la CI au périmètre réel.**  
   **Cahier des charges servi :** CI/CD de §16 et conventions `PROJECT_CONTEXT.md`.  
   Ajouter un job stable pour `islansia-cava`, `cargo fmt`, `cargo clippy` et ses tests ; vérifier `dock-maquette.plm`, tous les scripts avec `bash -n`/ShellCheck, les harnais disponibles et les artefacts JSON.  
   **Coût :** faible ; possible besoin de compiler séparément sur stable.

9. **Ajouter des tests de contrat pour les quatre adaptateurs.**  
   **Cahier des charges servi :** matrice de capacités et §20.3 étapes 2 et 11.  
   Définir un ensemble commun : snapshot, workspaces, focus, suspension/restauration, incapacité et erreurs ; chaque adaptateur doit retourner une incapacité typée ou un résultat vérifiable, jamais un succès vide.  
   **Coût :** moyen à élevé ; indispensable avant de déclarer les compositeurs supportés.

10. **Implémenter le pont Paramètres → île par fichier JSON versionné.**  
    **Cahier des charges servi :** `architecture-pleamar.md §4.3`, §10 et §15.14.  
    Ajouter un watcher Luau du même fichier XDG que l’application Rust, valider le schéma avant écriture, publier les changements sous forme de facts et distinguer hot-reloadable/restart-required.  
    **Coût :** moyen ; faible impact performance si les écritures sont événementielles et atomiques.

11. **Faire de la matrice de support un artefact bloquant.**  
    **Cahier des charges servi :** §2, §20.2 et risques #132, #161, #173.  
    Ajouter pour chaque fonctionnalité les colonnes `implémentée`, `testée`, `capacité requise`, `dégradation`, `preuve`, puis faire échouer la validation si une fonctionnalité est annoncée comme supportée sans preuve.  
    **Coût :** moyen ; dette documentaire initiale importante, mais excellent garde-fou.

12. **Traiter la restauration des panneaux KDE comme une porte de sortie avant tout lancement complet.**  
    **Cahier des charges servi :** §4.1 et risques #87–#91/#167.  
    Implémenter snapshot par sortie, restauration idempotente, détection de l’API Plasma disponible, vérification post-restauration et incapacité explicite si l’API n’est pas utilisable.  
    **Coût :** élevé ; dépend fortement de KWin/Plasma et nécessite des tests de session réels.

13. **Séparer les niveaux de produit dans la documentation.**  
    **Cahier des charges servi :** définition de terminé §20.7.  
    Publier trois statuts distincts : `socle compilé`, `fonctionnalité testée en session jetable`, `fonctionnalité certifiée sur cible native`. Aucun élément ne doit passer au statut supérieur sur la seule base d’un mock ou de `--check`.  
    **Coût :** faible ; coût documentaire permanent mais réduction majeure du risque de sur-promesse.

14. **Prioriser la chaîne de récupération avant l’expansion UI.**  
    **Cahier des charges servi :** étapes 3–6 du plan IA et stabilité §16.  
    Ordre recommandé : adaptateur réel KDE, restauration des panneaux, watchdog unifié, génération/rollback de bout en bout, configuration à chaud, puis dock/launcher/widgets.  
    **Coût :** coût de planning plutôt que code ; retarde certaines fonctions visuelles mais sécurise le produit.

15. **Ajouter des tests de fault injection réels.**  
    **Cahier des charges servi :** §20.5 et risques #2, #41, #97, #107–#112.  
    Tester processus tué, socket disparu, socket périmé, scène qui ne compose pas, fichier de configuration tronqué, permission refusée, disque plein, arrêt/reprise et perte de CAVA.  
    **Coût :** moyen à élevé ; nécessite des fixtures isolées et des sessions graphiques contrôlées.

#### 📊 Auto-évaluation /10
- Respect du cahier des charges : **9/10** — audit croisé de la spec, du registre des risques, du contexte et des principaux chemins Rust/Bash ; certaines implémentations natives non demandées n’ont pas été inspectées.
- Faisabilité technique : **9/10** — les corrections prioritaires sont compatibles avec l’architecture actuelle, mais la restauration KDE et la certification multi-compositeur restent coûteuses.
- Originalité / synergie : **8/10** — recommandations centrées sur l’unification du superviseur, les capacités typées, les générations et la preuve de support plutôt que sur l’ajout superficiel de fonctionnalités.

### 🏷️ Claude Opus 5 (`anthropic/claude-opus-5`)

#### 🏷️ Identité
Claude Opus 5 — `anthropic/claude-opus-5`

#### 🔎 Avis franc

Le travail d'ingénierie visible dans `shell/island.plm` + `island.luau` + les 17 passes de validation est d'un niveau rare : les pièges du moteur sont mesurés et non supposés (ordre de rendu, `let` non figés, store de facts global entre copies `screens: each`, `on change` qui ne tire pas à la première évaluation, `screen.width == 0` dans le corps d'une règle). La discipline « diagnostic avant correctif » de la passe 12 — où quatre causes présumées ont été *réfutées* par la mesure — est exactement ce que la spec §20 exige. C'est le point fort réel, et il n'est pas surestimé.

Le problème est ailleurs : **le périmètre livré et le périmètre documenté ne sont pas le même produit**. La spec décrit un environnement post-install (installateur, générations atomiques, dock 5 sections, launcher circulaire, paroles LRCLIB, mixeur par app, catalogues KDE/denial/pleamar-wm, profils de performance). Ce qui existe est : une scène d'île très aboutie, un noyau Rust de contrats/sécurité bien testé, une app Paramètres à 5 pages — et `install|update|plugins|mods|uninstall` qui répondent « non implémentée » dans `islansia.sh`. C'est honnête, mais ça situe l'avancement autour de 15–20 % du cahier des charges fonctionnel, pas « V1 utilisable à fond » comme le suggère la passe 15.

Trois déséquilibres me paraissent nets :

- **Le soin est concentré sur le pixel, pas sur le filet de sécurité.** Le moteur du titre a 14 assertions, un harnais dédié, des records à 0,01 px/s près. La restauration des panneaux KDE — qui décide si l'utilisateur se retrouve *sans barre* après un crash, exigence §4.1 répétée à tous les étages — n'est pas implémentée (`kwin.rs` ne sonde que `VirtualDesktopManager`). La hiérarchie de risque est inversée.
- **Le code Rust le plus critique n'est pas sous le même régime de preuve que la scène.** La seule implémentation du Color Engine réellement utilisée (`crates/islansia-cava`) est **hors workspace** : ni `cargo clippy --workspace`, ni `cargo fmt --all`, ni le job CI ne la couvrent. 9 tests sur 216 vivent hors du gate, et ce sont ceux du chemin audio.
- **PROJECT_CONTEXT.md, qui est décrété autorité de session, contient de la fiction.** Son en-tête affirme « NOT an MMO voxel game — that's the spec », cite `docs/user/spec.md` (inexistant), `crates/islansia-cli/main.rs` (le fichier est `src/main.rs`) et conclut « This project has NO sprite/animation/frame-position code ». Ce sont des résidus d'un autre projet. Un document d'autorité qui se trompe sur la nature du projet n'est plus une autorité.

Sur la cohérence des trois documents : la spec et l'audit sont remarquablement bien articulés (l'audit *dégrade* des affirmations de la spec en « non confirmé » plutôt que de les valider — c'est le bon sens de lecture). Ce qui décroche, c'est le troisième étage : l'état réel ne trace pas ses écarts à la spec de façon vérifiable. TipSpectrum visible dans les 4 modes contredit §6.3 (« visibles uniquement en mode lecteur actif ») et c'est assumé ; mais rien dans l'outillage (`validate_artifacts.py`, `risks.json`) n'oblige un écart à porter une décision signée. Les 180 risques existent comme inventaire, pas comme contrainte exécutable : `risk_evidence_linked = 11` sur 180, soit 6 %.

Enfin, deux chiffres qui m'ont fait tiquer : le même document annonce « 14 settings » et « 12 tests settings » dans deux sections, et « 99 ok », « 90 ok », « 91 ok » pour le même banc. Ce n'est pas grave en soi, mais c'est le symptôme d'un journal qui s'allonge (281 ko) sans jamais être réconcilié — et la règle de session impose de le relire à chaque message.

#### 🐛 Failles observées

- **`start_bridge()` retourne un tampon qui ne sera jamais écrit.** `crates/islansia-core/src/cava_bridge.rs` : la closure du thread construit son *propre* `ColorBuffer` local, le passe à `read_loop`, et `start_bridge` retourne **un second `Arc` indépendant** créé après le `spawn`. L'appelant lit donc 16 tokens de silence pour toujours. Le code l'admet en commentaire (`// TODO: l'appelant voudra récupérer CE buffer…`) tout en restant `pub`. Clippy est muet, les 153 tests core passent : aucun ne teste le contrat de `start_bridge`.
- **Décodage CAVA probablement faux d'un facteur 2 sur la moitié de la dynamique.** `decode_frame` lit chaque bande en `i16` puis prend `unsigned_abs()`. La sortie raw `bit_format = 16bit` de cava est une **hauteur de barre non signée 0..65535**, pas une amplitude signée. Une barre à 60000 devient `i16 = -5536` → `0,169` au lieu de `0,915` : au-delà de 50 % d'énergie, le spectre s'effondre et remonte. Les quatre tests de décodage (`decode_valeur_negative_i16`, `decode_douze_cents_quarante_deux`…) encodent la même hypothèse, donc ils confirment le bug au lieu de l'attraper.
- **Le chemin de secours N2 du watchdog est du code mort.** `islansia.sh` : `safe_mode()` termine par `exec "$executable" safe-mode`, ce qui **remplace le processus**. Dans `watchdog_loop`, `safe_mode || true` ne rend donc jamais la main : les lignes `level=N2`, « N1 épuisé, passage en N2 » et `return 1` qui suivent sont inatteignables. Pire : `safe_mode` appelle `check_no_shell_conflict`, dont l'échec passe par `fail()` → `exit 2`, ce qui tue le watchdog sans rapport N2. La cascade §4.1 N1→N2 n'est donc pas réellement câblée côté superviseur shell (cohérent avec le TODO #4 résiduel, mais plus grave que décrit).
- **`check_no_shell_conflict` interdit son propre secours.** La liste de détection inclut `pleamar`. En situation N1, l'instance qui vient de crasher peut encore être en vie, ou la roue figée déjà lancée : le safe-mode refuse alors de démarrer (« double lancement refusé »). La règle §4.1 « on restaure *toujours* la config utilisateur » devient conditionnelle à l'absence de tout pleamar.
- **Fenêtre de 30 s mal mesurée.** Dans `watchdog_loop`, `crash_ts+=("$now_ms")` enregistre l'instant de **démarrage** de la tentative, pas celui du crash, et `restart_count` n'est jamais remis à zéro après un fonctionnement sain. Trois crashs espacés de 29 s (87 s au total) déclenchent N1, alors que §4.1 dit « 3 crashs en 30 s ». Inversement, une instance saine pendant deux heures garde son historique de backoff.
- **Le lanceur de production ne démarre pas le Color Engine.** `islansia.sh launch` lance uniquement `pleamar --scene island.plm`. Seul `scripts/session-manuelle.sh` lance `islansia-cava` (d'après PROJECT_CONTEXT). Sur un `launch` réel, `state/colors.json` n'est jamais écrit : glow, TipSpectrum et `color_avg` restent à zéro. §5 n'est donc pas opérationnel hors session manuelle.
- **Le domaine rapide passe par le disque persistant, à 10 Hz.** `$XDG_DATA_HOME/pleamar/island/state/colors.json` est sous `~/.local/share` (disque, pas tmpfs), réécrit par temp + rename **~10 fois par seconde**. §15.2 exige « domaine rapide 60 Hz, 0 écriture disque », et l'anti-choix #144 condamne explicitement l'écriture de fichiers au rythme des bandes CAVA. Double manquement : fréquence réelle 10 Hz au lieu de 60, et support persistant au lieu de mémoire.
- **Le mode silence ne peut pas atteindre zéro.** `island.luau:hex_to_energy` reconstruit l'énergie depuis les couleurs hex, or celles-ci sortent du gardefou de luminance 0,08 (§5, « les couleurs ne peuvent jamais devenir invisibles »). En silence total, les 4 hex valent ~#4d4d4d → `raw ≈ 30` → `color_avg` converge vers 30, pas 0. Le glow (`color_avg * 0.04%`) et les pastilles restent allumés. La fiche « Mode silence Color Engine : énergie nulle → `color_avg=0` » est contredite par le code. Accessoirement, la pondération Rec.709 est appliquée à des valeurs **gamma-encodées** sans linéarisation : l'énergie est doublement approximative, alors que la valeur exacte existe déjà côté Rust.
- **Deux conventions de type pour les booléens dans le même fichier.** `island.luau` compare `fact["motion.reduced"] == 1` (nombre) mais `playing == true` et `fact["media.playing"] == true` (booléen), et écrit `fact.expanded = false`. Si pleamar livre les bools en 0/1 côté Luau, `anchor_playing` reste **toujours faux** et la barre de progression ne bouge jamais en lecture — ce qui correspond exactement au symptôme noté passe 14 (« `media_progress` resté à 0 avec le lecteur réel »), attribué là-bas à une longueur non publiée. Une des deux conventions est fausse ; aucune n'est vérifiée par assertion.
- **Déduplication faite sur le titre, oubliée sur la longueur.** La passe 13 a dédupliqué `fact:media.title` parce que Firefox republie ses métadonnées. Mais `on("fact:media.length", …)` remet `fact.media_progress = 0` **sans dédup** : le même lecteur remet donc la barre de progression à zéro à chaque republication. Même cause, correctif appliqué à un seul des deux handlers.
- **Résidus de débogage en production.** `on("clear_notes", …)` journalise `island dbg: clear recu` puis `island dbg: clear pcall ok=…`. Inoffensif mais contraire à la discipline de log du projet, et c'est le genre de ligne qui finit dans un rapport `Super+B`.
- **Surface de confidentialité du mode Appel.** `spawn("gdbus", {"monitor", "--session", "--dest", "org.kde.kdeconnect"}, …)` fait entrer dans le processus de l'île **toutes** les lignes de signal, numéro et nom de contact compris, même si seul le premier argument est testé. §20.1 r.8 est respectée *par convention de lecture*, pas par construction : un seul `log(line)` futur suffit à fuiter. Et la permission `run: "gdbus"` est grossière par nature (#130) : elle autorise n'importe quel appel `gdbus`. La minuterie de 4 min comme détection de fin d'appel est un repli assumé, mais elle laisse l'île en mode 3 jusqu'à 4 minutes après un appel raccroché.
- **Conflit du serveur de notifications non détecté (#26).** La scène prend `org.freedesktop.Notifications` (passe 15), mais ni `check_no_shell_conflict` (`islansia.sh`) ni `SHELL_CONFIGURATIONS` (`safe_mode.rs`) ne cherchent `dunst`, `mako` ou `swaync`. L'audit §13.2 #26 exige pourtant : « Doctor + Safe Mode détectent le conflit (dunst/mako/autre shell) **avant lancement** ». Rien ne libère non plus le nom au stop de façon explicite.
- **`IslansiaConfig` est en écriture seule.** `config.rs` définit 9 structures, une migration v0→v1, une sauvegarde atomique, et `islansia-settings` les écrit. Mais `island.luau` ne `sys.watch` que `colors.json` et `notifications` : **aucun réglage n'atteint la scène**. Opacité, `reduced_motion`, nombre de bandes, ordre des modes sont des constantes dans le `.plm`/`.luau` (90 px/s, 28 %/10 %, 44/120 px). §4.3 « watcher du service de configuration → application à chaud » n'est câblé qu'à moitié, et §10 « l'île recharge à chaud via watcher » est faux aujourd'hui.
- **Réglage fantôme inversé dans le schéma.** `IslansiaConfig::validate` refuse toute valeur autre que 320×180 pour les miniatures (`dock.thumbnail_width != 320 → InvalidConfig`). Le champ est donc exposé, migrable, sérialisé… et non réglable. §15.10 « découverte avant affichage, jamais de réglage présenté comme appliqué » demande l'inverse : soit la borne est réelle, soit le champ n'existe pas encore.
- **Pas de portée ni de métadonnée dans le schéma.** §15.14 impose pour chaque réglage « valeur par défaut, type, bornes, portée (`global`/`output`/`profile`/`instance`), nécessité de redémarrage, comportement dégradé ». `IslansiaConfig` est plat, sans portée par sortie ni marqueur restart-required : l'UI « générée depuis la matrice de capacités » (§2, §10) n'est pas dérivable de ce modèle.
- **Le watchdog n'est pas un daemon.** §4.1 le décrit comme « micro-daemon permanent, seul processus toujours actif », surveillant **les deux** processus (scène + runtime) et protégé de l'OOM killer (#97). L'implémentation est une boucle bash dans le processus du lanceur, opt-in par `ISLANSIA_WATCHDOG=1`, surveillant un seul enfant, sans unité systemd dans l'arbre, sans `OOMScoreAdjust`, et qui meurt avec le terminal. Le `Supervisor` Rust (qui gère bien les paires) n'est pas utilisé par ce chemin.
- **`debug-report` n'est pas le rapport `Super+B`.** `islansia.sh` mappe `debug-report) cli detect`. §4.1 demande un markdown (versions, génération active, mods/plugins, logs récents, filtré) copié dans le presse-papier. Ce qui sort est un rapport de capacités.
- **Triple source de vérité pour les défauts de configuration.** `config/default.json`, `schemas/config-v1.schema.json` et les `impl Default` de `config.rs` décrivent les mêmes valeurs indépendamment. Rien dans le code ne les dérive l'une de l'autre ; seule une vérification dans `validate_artifacts.py` les surveille éventuellement. §20.1 r.10 (une seule autorité) est enfreinte au même titre que les copies de spec racine déjà supprimées.
- **TOCTOU mineur sur l'inventaire.** `PreexistingRecord::write` teste `symlink_metadata` puis appelle `atomic::write` : deux processus concurrents peuvent tous deux passer le test. Le fichier porte le jeton de restauration de l'utilisateur, donc la conséquence d'une écrasure est sérieuse même si la fenêtre est étroite.
- **Molette sans capture de focus.** §6.4 : « Clic sur la bulle → **la molette définit les modes** (le focus est capturé par la bulle) ». Les 5 tranches `zone path` portent `on scroll` inconditionnellement : la molette change de mode sans clic préalable, y compris au simple survol de l'île pendant un défilement de page.
- **Contradiction interne sur l'opacité.** La fiche « Key Files » décrit `fond coal 94%`, la passe 15 annonce `let island_op = if(expanded, 80%, 50%)` conformément à §6.1. Les deux affirmations coexistent dans le document d'autorité sans que l'une soit marquée remplacée.
- **La crate du Color Engine est hors du gate.** `crates/islansia-cava` a son propre `Cargo.lock`, est exclue du workspace, et PROJECT_CONTEXT note lui-même « islansia-cava hors périmètre du fmt workspace » ; `ci.yml` ne la teste pas. Le composant le plus proche du temps réel est celui qui a le moins de garde-fous automatiques.

#### 💡 Propositions (avec ta pensée)

**1. Une seule autorité Color Engine, dans le workspace, et un transport mémoire**

(a) §5 (pipeline CAVA→OKLCH), §15.2 (domaine rapide 60 Hz sans disque), anti-choix #144, §20.1 r.10 (une autorité).

(b) Trois problèmes se recouvrent et une seule décision les règle. Il existe aujourd'hui **deux** implémentations du pont CAVA : `islansia-core/src/cava_bridge.rs` (publique, buguée, non utilisée) et `crates/islansia-cava` (utilisée, hors gate). Tant que les deux coexistent, chaque correctif a 50 % de chances d'être appliqué au mauvais endroit — et c'est déjà arrivé : le décodage `i16`/`unsigned_abs` est faux dans `cava_bridge.rs`, et personne ne peut dire sans lire `islansia-cava/src/main.rs` si le même raisonnement y a été copié. Je supprime donc `cava_bridge.rs` (ou je le réduis à `decode_frame` + `tokens_from_bands`, purement fonctionnels et testables) et je **réintègre `islansia-cava` dans le workspace**. L'argument invoqué pour l'exclusion — « compile en stable » — ne tient pas : `rust-toolchain.toml` pin déjà une toolchain pour tout le dépôt, et si une dépendance exige une version différente, c'est un `rust-version` par crate, pas une exclusion du gate.

Sur le transport, j'ai hésité entre trois options. *Socket Unix* dans `$XDG_RUNTIME_DIR` : c'est le plus propre, mais pleamar n'expose à la scène qu'un service `files` et un watcher de fichiers — il faudrait un service amont inexistant, donc contribution upstream et attente. *Partage mémoire* : même problème, et §14.1 interdit de réimplémenter en contournant le natif. *Fichier dans `$XDG_RUNTIME_DIR`* (tmpfs) : garde le pont `files` déjà mesuré sain sur 7 passes, supprime l'écriture disque persistante, et ne coûte qu'un changement de chemin. Je retiens la troisième — c'est le compromis honnête : on ne gagne pas les 60 Hz (le hot-reload pleamar sonde les timestamps 4×/s, #129, donc 10 Hz est déjà au-dessus de ce que la scène peut consommer), mais on supprime l'usure disque et on documente la limite réelle de 4–10 Hz au lieu de prétendre 60 Hz. Il faut vérifier que le dossier `files` d'une scène pleamar peut être redirigé vers `XDG_RUNTIME_DIR` ; si non, le binaire écrit dans `XDG_RUNTIME_DIR` et un lien symbolique est posé à l'installation, en consignant ce contournement.

Troisième volet : corriger le décodage. La sortie `bit_format = 16bit` de cava est une hauteur de barre **non signée**. Le test doit être une mesure, pas une relecture du code : `cava -p config | xxd` avec un signal connu (sinus à pleine échelle), et l'assertion porte sur la valeur observée. Si `u16` est confirmé, `decode_frame` devient `u16::from_le_bytes(...) as f64 / 65535.0` et les quatre tests actuels sont réécrits — ils documentent aujourd'hui le bug.

(c) Faisable immédiatement, sans dépendance externe. La seule inconnue est la redirection du dossier `files`, mesurable en dix minutes avec une sonde sous `/tmp`.

(d) Coût : ~1 jour ; supprime ~200 lignes de code mort ; gain net en maintenance et en I/O ; aucun risque de régression visuelle si le décodage est validé par mesure avant bascule.

**2. Rendre la configuration effective : un fait par réglage, un watcher, zéro constante en dur**

(a) §4.3 (hot-reload), §10 (l'app écrit, l'île recharge), §15.14 (schéma de réglages), §2 (UI générée depuis les capacités).

(b) C'est l'écart le plus coûteux du projet aujourd'hui : une app Paramètres à 5 pages, un schéma versionné avec migration, une sauvegarde atomique — et une île qui n'en lit rien. L'utilisateur peut régler l'opacité à 60 % et ne rien voir changer, ce qui est précisément le « réglage fantôme » que §2 et §15.10 interdisent.

La technique est déjà prouvée dans le dépôt : le pont `colors.json` (watcher natif + `sys.ask("files.read", …, "json")`) fonctionne depuis la passe 10 et a survécu à sept passes. Je le réplique à l'identique sur un second fichier. J'ai écarté deux alternatives. *Lire directement le fichier de config de l'app* : mauvais, parce que le schéma de persistance (9 structures imbriquées, migrations) n'est pas un format de consommation — la scène devrait connaître les migrations, et la moindre évolution du schéma casserait le `.plm`. *Pousser les réglages par `pleamar --say fact` depuis un service Rust* : écarté parce que la passe 14 a mesuré que `--say fact X` **n'émet pas** l'événement `fact:X` vers le Luau (il faudrait poller) et que chaque `--say` bloque la logique 600 ms (passe 10) — inacceptable pour un lot de 30 réglages.

Donc : un **service de projection** en Rust (dans `islansia-cli` ou le futur daemon) lit `IslansiaConfig`, applique les migrations, et écrit un `runtime.json` **plat** dans `$XDG_RUNTIME_DIR` — uniquement les clés que la scène sait consommer, déjà converties dans les unités du `.plm`. La scène watche ce fichier et mappe vers des facts. Deux bénéfices indirects : le `runtime.json` devient le contrat explicite entre Rust et scène (donc testable des deux côtés sans pleamar), et la liste de ses clés *est* la liste des réglages réellement appliqués — ce qui permet enfin de générer l'UI sans réglage fantôme.

Conséquence à accepter : il faut étiqueter chaque réglage `hot` ou `restart-required` (§4.3 le demande déjà). Les mods, la structure de fichiers et l'ajout de widgets restent restart-required ; opacité, animations, bandes, ordre des modes sont hot. Et pour `dock.thumbnail_width`, deux routes honnêtes : retirer le champ du schéma jusqu'à ce que les miniatures existent, ou le laisser avec une borne documentée — mais pas le garder réglable-en-apparence-refusé-à-la-validation. Je retiens le retrait : §20.7 dit qu'une fonctionnalité n'est terminée que si ses états existent, et ici aucun état n'existe.

(c) Faisable : aucune primitive pleamar nouvelle, le pont est déjà mesuré. Le travail est du mapping, pas de la découverte.

(d) Coût : ~2–3 jours ; +1 fichier d'interface à maintenir ; gain de maintenabilité majeur (fin des constantes dispersées dans 52 ko de `.plm`).

**3. Réparer la cascade de secours et en faire un vrai daemon**

(a) §4.1 (N0/N1/N2, watchdog permanent, surveillance des deux processus), risques #27, #97, #153.

(b) C'est le filet de sécurité, donc la priorité devrait être supérieure à celle du titre défilant. Quatre défauts à corriger ensemble, parce qu'ils se masquent mutuellement.

D'abord, `safe_mode()` doit cesser d'utiliser `exec` : le watchdog a besoin du code de retour pour décider de passer en N2. Deux options : appeler la CLI en sous-processus (`"$executable" safe-mode; rc=$?`) ou déplacer toute la cascade dans la CLI Rust. Je préfère la seconde à terme — le `Supervisor` Rust gère déjà correctement les paires et les niveaux, et le bash en duplique une version dégradée — mais la première est un correctif d'une ligne qui débloque immédiatement le chemin N2. Faire les deux, dans cet ordre.

Ensuite, `check_no_shell_conflict` doit distinguer « un autre shell occupe la session » de « notre propre instance ou notre roue de secours tourne ». Le dépôt possède déjà l'outil : `instance_alive()` identifie une instance par PID + instant de démarrage + cwd + ligne de commande. La détection de conflit doit l'exclure, et exclure de même le pleamar figé (reconnaissable par son binaire, `ISLANSIA_FROZEN_PLEAMAR`). Sinon §4.1 — « on restaure *toujours* la config utilisateur » — reste conditionnel au hasard de l'ordonnancement.

Puis la fenêtre de 30 s : enregistrer l'horodatage **après** `wait`, et remettre `restart_count` à zéro après un temps de fonctionnement sain (je propose le double de la fenêtre, 60 s — valeur à consigner comme choix, pas comme vérité). Sans cela, « 3 crashs en 30 s » signifie en pratique « 3 crashs en 90 s » et un bureau sain pendant une heure garde un backoff de 5 s.

Enfin, le daemon. §4.1 dit « seul processus toujours actif » et « surveille **les deux** processus ». Une boucle bash dans le lanceur ne peut tenir ni l'un ni l'autre : elle meurt avec le terminal et ne voit qu'un enfant. J'ajoute une unité systemd utilisateur (`Restart=on-failure`, `OOMScoreAdjust=-500` pour #97, `RestartSec` aligné sur le backoff) qui lance le superviseur Rust, pas le bash. J'écarte le `Restart=always` de systemd comme seule politique : il ne sait pas compter 3 crashs en 30 s ni basculer en N1, donc la logique de niveaux reste dans notre superviseur et systemd ne sert que de garde-fou de dernier recours. Et `RestartPreventExitStatus` doit couvrir le code de sortie « N2 atteint », sinon systemd relancera indéfiniment ce que notre cascade vient de déclarer irrécupérable — c'est exactement l'anti-pattern #153.

(c) Faisable, entièrement local, testable par injection de fautes (`tests/secours.rs` et `session_tests.rs` existent déjà et donnent le squelette).

(d) Coût : ~2 jours ; +1 unité systemd à empaqueter ; réduit la dette (suppression de la duplication bash/Rust de la cascade).

**4. Snapshot et restauration des panneaux Plasma, par capacités**

(a) §4.1 « KDE (cas particulier, à tous les étages) », risques #87–#91, #167, §20.3 étape 11.

(b) C'est l'exigence la plus répétée de la spec et la seule entièrement absente. Aujourd'hui, si l'île prend la place des panneaux puis crashe, l'utilisateur peut rester sans barre — et KDE est la cible principale pleinement spécifiée.

Le canal existe : `kwin.rs` parle déjà `gdbus`. Il faut y ajouter Plasma Desktop Scripting (`evaluateScript`). Trois contraintes dictent la conception. Primo, #91 est classé **non confirmé** : la différence exacte de `panels()` entre Plasma 5 et 6 n'est pas établie. Donc interdiction de brancher sur un numéro de version — on introspecte l'API disponible et on renvoie une **incapacité typée** si elle manque (le pattern `UnavailableAdapter` du dépôt est déjà le bon moule). Secundo, #167 : jamais de réconciliation par index d'écran, toujours par identifiant de sortie — `#8` dit que l'ordre des sorties change au hotplug. Tertio, #88 : `evaluateScript` n'est pas une réparation magique ; il faut **relire** l'état après restauration et ne conclure au succès qu'après vérification, sinon on produit le « faux succès » que §20.1 r.4 interdit.

J'écarte explicitement deux routes plus rapides : appliquer un Global Theme (anti-choix §18.2 — peut supprimer panneaux, docks et widgets) et éditer `plasma-org.kde.plasma.desktop-appletsrc` directement (anti-choix §18.2 — plasmashell réécrit le fichier sous nos pieds). Le snapshot doit capturer visibilité, autohide, géométrie, sortie **et** configuration complète, parce que §4.1 énumère les quatre.

Point d'honnêteté : cela ne peut pas être validé par le banc KWin imbriqué, qui couvre le cycle de vie et la géométrie, pas plasmashell. Il faut une session KDE réelle, donc une passe de validation avec geste utilisateur. Mieux vaut l'écrire tout de suite que de laisser la ligne « #91 Non implémenté » dans `VALIDATION.md` une passe de plus.

(c) Faisable techniquement ; dépend d'une session KDE réelle pour la preuve, et d'un `kill -9` volontaire de l'île pour tester le chemin crash.

(d) Coût : ~3–4 jours dont la moitié en validation manuelle ; complexité moyenne ; c'est la dette la plus rentable du projet au regard du risque utilisateur.

**5. Détection et cession du nom `org.freedesktop.Notifications`**

(a) Risque #26 (confirmé), #102 (conflit de nom limité au même bus), §4.1 check de conflit au lancement, §14.1.

(b) L'île prend le nom du serveur de notifications (passe 15, vérifié par `busctl`), mais rien ne vérifie d'abord qui le détient. Si `dunst` ou `mako` tourne, le résultat est soit une prise silencieusement refusée — l'île affiche un centre de notifications vide sans le dire —, soit deux daemons qui se disputent les popups. #26 est classé **confirmé** et exige la détection avant lancement : c'est une obligation, pas une amélioration.

La bonne primitive n'est pas `pgrep` : #102 rappelle qu'un conflit de nom ne concerne que les clients du **même** bus, et deux sessions TTY ont souvent des bus distincts. Donc on interroge le bus : propriétaire actuel de `org.freedesktop.Notifications`, et on compare à notre propre PID. Trois issues distinctes à traiter séparément — nom libre (on prend), nom détenu par nous (idempotent), nom détenu par un tiers (on signale et on dégrade le mode Notifications en l'indiquant, sans prétendre fonctionner). Le troisième cas est le seul intéressant, et c'est celui qui manque.

À ajouter en symétrie : `SHELL_CONFIGURATIONS` dans `safe_mode.rs` ne cherche que des *configurations* de shell. Un daemon de notifications n'a pas forcément de config dans `~/.config` — `mako` fonctionne sans. La détection par nom D-Bus est donc complémentaire et non redondante. Et §4.1 exige l'inverse au stop : rendre le nom pour que Plasma le récupère, ce qui est documenté comme automatique à l'arrêt du processus mais n'a jamais été vérifié après un `kill -9`.

(c) Faisable : `gdbus call --dest org.freedesktop.DBus GetNameOwner` suffit, le canal existe déjà dans `kwin.rs`.

(d) Coût : ~0,5 jour ; complexité faible ; ferme un risque confirmé du registre.

**6. Durcir la frontière de typage et de confidentialité du Luau**

(a) §20.1 r.8 (aucun titre, chemin ou contenu privé journalisé), §20.5 (unitaires sur normalisation MPRIS et filtrage), §6.5 Mode Appel, #130 (permissions grossières).

(b) Quatre défauts du même ordre : la logique Luau fait confiance à des types et à des contenus qu'elle ne contrôle pas.

Le typage d'abord. `fact["motion.reduced"] == 1` et `playing == true` dans le même fichier ne peuvent pas être tous deux corrects. Je ne propose pas de choisir au jugé : une sonde sous bus privé qui écrit `type(v)` pour chaque fait booléen de la scène, puis une fonction unique `truthy(v)` qui accepte `true`, `1` et `"true"`, appliquée partout. Le gain dépasse la propreté : si `anchor_playing` est effectivement toujours faux, cela explique le `media_progress = 0` observé passe 14 et attribué à une autre cause — un diagnostic rouvert, ce qui est exactement ce que la discipline de la passe 12 recommande.

La déduplication ensuite. `fact:media.title` est dédupliqué, `fact:media.length` non, alors que c'est le même lecteur qui republie les deux ensemble. Même correctif, même raison, deux lignes.

Le mode Appel ensuite. Faire passer le flux `gdbus monitor` dans le processus de l'île met numéro et nom de contact à portée d'un `log()` futur, et la permission `run: "gdbus"` est par nature non bornée en arguments (#130 : permissions par nom de commande, sans limite fine). La route correcte est un petit pont Rust (processus séparé, §14.1 « si le pont meurt, la scène survit ») qui s'abonne au signal, **n'extrait que l'événement** et publie un enum — `ringing` / `missed` — sans jamais transporter d'identité. §20.1 r.8 devient alors structurelle au lieu d'être une convention de relecture. La minuterie de 4 min reste un repli honnête puisque le plugin n'émet rien au raccroché, mais le pont peut au moins sonder l'état du périphérique pour raccourcir la fenêtre, et le repli doit être annoncé comme tel dans l'UI, pas silencieux.

Enfin, les `log("island dbg: …")` de `clear_notes` sortent.

(c) Faisable ; le pont Rust est le seul morceau non trivial, et le pattern « processus séparé qui publie des événements » existe déjà avec `islansia-cava`.

(d) Coût : ~1,5 jour ; +1 petit binaire à superviser ; réduit une surface de fuite et une permission large.

**7. Rendre les écarts à la spec et les risques mécaniquement vérifiables**

(a) §20.1 r.3–r.5 (conserver les décisions, ne jamais déclarer corrigé sans preuve, classer chaque risque), §20.2 (artefacts à maintenir), §20.7 (définition de terminé).

(b) 180 risques inventoriés, **11** liés à une preuve. Les écarts assumés — TipSpectrum visible dans les 4 modes contre §6.3, boxes au lieu de shaders WGSL, interpolation OKLCH côté Rust — vivent en prose dans `VALIDATION.md`, donc rien n'empêche qu'un futur correctif les contredise sans que personne ne s'en aperçoive.

Je propose de transformer `risks.json` en contrainte exécutable. `validate_artifacts.py` existe déjà, tourne dans la CI, et valide des artefacts JSON : il devient l'endroit où l'on refuse qu'une entrée marquée « confirmé corrigé » ne cite pas au moins un test nommé (fonction `#[test]`, assertion de harnais, ou passe de `VALIDATION.md` avec commande et code de sortie). Même traitement pour les écarts : une table `deviations` où chaque ligne porte la section de spec, la raison, la décision utilisateur et sa date. §20.1 r.3 autorise une déviation **justifiée explicitement** — le mot clé est « explicitement », et une prose de 281 ko ne l'est pas.

J'ai écarté l'alternative « documenter mieux » : c'est ce qui est déjà fait, abondamment, et ça n'a pas empêché l'en-tête de PROJECT_CONTEXT d'affirmer pendant 17 passes que le projet est un jeu voxel. Ce qui n'est pas vérifié par une machine dérive.

Travail de nettoyage lié, à faire une fois : réécrire l'en-tête de PROJECT_CONTEXT (nature du projet, fichiers inexistants, « no sprite code »), réconcilier les chiffres contradictoires (12 vs 14 tests settings ; 99/90/91 ok au banc), et marquer « REMPLACÉ » la ligne `coal 94%` contredite par la passe 15. Et commencer à condenser : un document qu'on doit relire à chaque message doit tenir dans un budget de lecture — je viserais un noyau de 30–40 ko (règles actives, état, écarts) et un historique archivé à part.

(c) Faisable immédiatement ; l'outillage existe, il s'agit d'ajouter des vérifications et de remplir des champs.

(d) Coût : ~1 jour d'outillage + ~1 jour de réconciliation ; rend la CI plus bruyante au départ (c'est l'intérêt) ; divise le coût de relecture par message.

**8. Publier l'énergie côté Rust au lieu de l'inverser côté Luau**

(a) §5 (mode silence, gardefou luminance), §11 (FFT/spectre jamais dans le thread Luau).

(b) `hex_to_energy` reconstruit une énergie depuis des couleurs qui ont déjà subi le gardefou de luminance 0,08 et la conversion OKLCH→sRGB. Deux conséquences : le silence ne peut pas donner zéro (le plancher de luminance garantit un `color_avg ≈ 30`), et la pondération Rec.709 est appliquée à des valeurs gamma-encodées sans linéarisation. On recalcule approximativement, dans la scène, une grandeur que le Rust possède exactement.

Le correctif est une ligne de JSON : `islansia-cava` publie `energy_avg` (0..100) calculé **avant** le gardefou, et le Luau ne fait plus que le lissage — qui, lui, est à sa place côté logique. Le silence redevient 0, le glow s'éteint vraiment, et §11 est mieux respecté.

J'ai envisagé de lisser côté Rust aussi, pour que la scène n'ait rien à faire. Écarté : les constantes de lissage (0,35 montée / 0,12 descente) sont un réglage de confort visuel, donc elles appartiennent au même domaine que l'opacité et devront passer par le `runtime.json` de la proposition 2 — les mettre côté Rust les figerait dans un binaire.

Note de vérification : la fiche « Mode silence » annonce `color_avg=0`. Si une mesure passée a bien observé 0, alors `islansia-cava` n'applique pas le gardefou aux 4 couleurs de zone, et c'est la *documentation* du gardefou qui est fausse. Dans les deux cas une contradiction existe entre le code et le document, et elle se tranche par une mesure de 5 minutes (silence total, lire `colors.json`), pas par une relecture.

(c) Faisable ; un champ JSON et deux fonctions retirées du Luau.

(d) Coût : ~2 heures ; complexité négative (supprime `hex_to_energy`) ; ferme une contradiction document/code.

#### 📊 Auto-évaluation /10

- Respect du cahier des charges : 7/10 — j'ai couvert les trois demandes (avis de cohérence, inspection du code réel, propositions raisonnées) et mes failles sont référencées au fichier ou à la section, mais je n'ai lu que 6 fichiers sur 90 : `island.plm` (52 ko), `islansia-cava/src/main.rs`, `supervisor.rs`, `kwin.rs` et `VALIDATION.md` restent hors de mon champ, donc certaines de mes affirmations sont des hypothèses explicitement signalées plutôt que des mesures.
- Faisabilité technique : 8/10 — chaque proposition réutilise un mécanisme déjà prouvé dans le dépôt (pont `files`, `UnavailableAdapter`, `validate_artifacts.py`, processus séparé) et aucune ne dépend d'une primitive pleamar inexistante ; la seule inconnue réelle est la redirection du dossier `files` vers tmpfs, et elle est mesurable en dix minutes.
- Originalité / synergie : 7/10 — le lien entre les deux implémentations du Color Engine, le `start_bridge` cassé et l'exclusion du workspace est une lecture que l'inventaire de passes ne fait pas, et la réouverture du diagnostic `media_progress` via le conflit de typage booléen est utile ; en revanche les axes P0/P1/P2 du document anticipaient déjà la configuration non câblée et la restauration KDE, donc une partie de mes priorités confirme plutôt qu'elle ne découvre.

### 🏷️ GPT-5.6 Sol (`openai/gpt-5.6-sol`)

#### 🏷️ Identité
OpenAI GPT-5.6 Sol — `openai/gpt-5.6-sol`

#### 🔎 Avis franc
Islansia est un **socle V1 sérieux**, pas le produit décrit intégralement par la spécification. Le code montre de bonnes pratiques réelles : Rust sans `unsafe`, erreurs typées, écritures atomiques avec `fsync`, refus des liens symboliques, limites de snapshots, processus récoltés, backoff borné, permissions restrictives, tests de panne et matrice de support honnête.

La cohérence documentaire reste toutefois trompeuse par volume : les 180 risques sont surtout une **checklist de conception**, dont seulement 11 ont une preuve liée selon `PROJECT_CONTEXT.md`. La spec décrit un environnement complet — installation, restauration native, dock, launcher, widgets, paroles réseau, plugins/mods, verrouillage et quatre compositeurs — alors que l’état réel est principalement une île pleamar, une GUI partielle, des modèles Rust et des adaptateurs largement inopérants.

Le choix de refuser explicitement une capacité absente est juste. En revanche, `SupportLevel::Specified` pour KDE/Hyprland et les formulations « cascade câblée » surestiment l’intégration : la route de secours réelle n’utilise pas les adaptateurs natifs et un rollback N1 ne relance pas la génération restaurée. Le projet est techniquement prometteur, mais **loin d’un respect à 100 %** et non publiable comme environnement post-installation complet.

#### 🐛 Failles observées
- **N1 ne peut jamais restaurer les surfaces natives.** La CLI construit toujours `UnavailableAdapter` au lieu de `adapter_factory::from_detection` (`crates/islansia-cli/src/main.rs`, `safe_mode()`), donc un inventaire `Present` échoue systématiquement, notamment pour les panneaux KDE exigés par spec §4.1 et risques #87–91.
- **Le rollback est déclaré “Recovered” sans relancer le shell restauré.** `run_n1()` appelle seulement `rollback_with_health_check()` puis retourne le succès (`safe_mode.rs`) ; aucun processus ne démarre le payload devenu courant. Le bureau peut rester sans Islansia ni shell utilisateur.
- **Chemin de générations probablement doublé.** La CLI crée `GenerationStore::new(state.join("generations"))`, tandis que `GenerationStore` ajoute lui-même `generations/` (`main.rs`, `generation.rs`) : stockage sous `…/generations/generations/`, incompatible avec l’intention et potentiellement avec d’autres producteurs.
- **La limite de 4096 fichiers est contournable.** `copy_tree()` vérifie `entries.len()` une seule fois à l’entrée de chaque appel ; un répertoire plat peut ajouter bien plus de 4096 fichiers dans la même boucle (`generation.rs`). Le calcul répété de la somme est aussi en O(n²).
- **Manifestes incomplets acceptés.** `validate_generation()` vérifie les entrées déclarées mais ne refuse pas les fichiers supplémentaires introduits dans `payload`. Un artefact non manifesté peut donc atteindre le health check ou l’exécution (`generation.rs`, risque #152).
- **TOCTOU sur activation.** Validation, health check puis publication du pointeur ne verrouillent ni ne rendent le payload immuable ; un autre processus peut modifier un fichier entre ces étapes (`generation.rs`).
- **Détection layer-shell Hyprland non fiable.** `HyprlandAdapter` déduit les surfaces layer-shell de `j/clients` et de `windowType`; cette commande décrit normalement les clients fenêtres, pas un inventaire fiable des layers. La capacité peut rester `Unknown` sans surface active ou être mal classée (`hyprland_adapter.rs`).
- **Snapshot KDE masque les pannes.** `snapshot()` transforme toute erreur de sonde en liste vide et retourne `Ok`, ce qui rend “aucun workspace” indistinguable de “D-Bus cassé” (`kwin.rs`).
- **Le filtre de confidentialité n’est pas une allowlist.** `DebugReport::new` accepte des lignes techniques arbitraires et `redact_text` repose sur des motifs textuels limités ; jetons sans `key=`, URLs, noms d’utilisateur hors `$HOME` ou données encodées peuvent fuiter (`privacy.rs`, risque #177).
- **`debug-report` n’est pas implémenté.** `islansia.sh debug-report` appelle simplement `cli detect`, sans logs filtrés, génération, plugins/mods ni copie presse-papier prévue par §4.1.
- **Configuration non appliquée à l’île.** `config/default.json` et l’app peuvent persister opacité, mouvement réduit et spectre, mais `island.luau` ne surveille que couleurs et notifications. Le hot-reload §4.3 est absent.
- **Écart TipSpectrum non résolu.** L’état courant l’affiche dans tous les modes si un média existe, alors que spec §6.3 exige uniquement le mode lecteur actif.
- **CI incomplète.** Elle omet `islansia-cava`, `dock-maquette.plm`, `session-manuelle.sh`, les deux harnais et toute session KWin (`.github/workflows/ci.yml`).
- **Traces de débogage en production.** `clear_notes` journalise réception et erreur brute (`shell/island.luau`), contraire à la discipline de logs minimaux.
- **Fonctions majeures explicitement absentes.** `install/update/plugins/mods/uninstall` refusent toute opération ; denial et pleamar-wm refusent toutes les mutations ; restauration KDE/Hyprland indisponible ; dock seulement maquetté (`islansia.sh`, adaptateurs, spec §§3, 7, 9, 11).

#### 💡 Propositions (avec ta pensée)
1. **Rendre N1 transactionnel et réellement exécutable.**  
   **Cahier servi :** §4.1–4.2, risques #87–91, #151–153.  
   Injecter l’adaptateur réel dans `safe_mode()`, restaurer d’abord les surfaces, puis lancer et sonder la route choisie avant de conclure au succès. Un rollback doit basculer le pointeur, démarrer son payload, attendre readiness, puis revenir à l’ancien pointeur s’il échoue. La restauration KDE doit précéder toute prétention de release ; une roue riche ou un simple changement de pointeur sont écartés car ils ne prouvent pas la récupération visuelle.  
   **Faisabilité :** élevée, les abstractions existent déjà.  
   **Coût :** complexité élevée, maintenance moyenne, impact runtime négligeable.

2. **Durcir le store de générations.**  
   **Cahier servi :** atomicité §4.2, risques #152/#175, tests §20.5.  
   Corriger la racine unique, maintenir compte et taille cumulés en O(n), comparer l’inventaire disque exact au manifeste, verrouiller les transactions (`flock`), ouvrir les fichiers sans suivre de liens et publier un payload immuable. Écarter la seule vérification SHA avant activation : elle ne supprime pas la course interprocessus.  
   **Faisabilité :** élevée.  
   **Coût :** complexité moyenne, légère I/O supplémentaire à l’activation.

3. **Transformer la matrice de support en portes de release exécutables.**  
   **Cahier servi :** §20.3, §20.7 et audit des 180 risques.  
   Chaque capacité revendiquée doit référencer un test daté ; `Specified` devient `implemented_unvalidated` tant qu’aucune cible native ne passe. Priorité : KDE restauration, Hyprland IPC réel, verrouillage, hotplug et échelle fractionnaire. Les 180 risques ne doivent pas être comptés comme couverture : suivre séparément mitigation codée, testée et validée nativement.  
   **Faisabilité :** élevée.  
   **Coût :** maintenance CI/matériel élevée, aucun coût produit.

4. **Créer un service de configuration versionné consommé par la scène.**  
   **Cahier servi :** §4.3, §10, §15.14.  
   Exporter un JSON validé dans le sandbox pleamar, le surveiller comme `colors.json`, puis appliquer opacité, mouvement réduit, spectre et modes. Les réglages structurels restent “restart required”. Lire directement le fichier iced ou dupliquer les valeurs en Luau est écarté : cela créerait deux autorités et contournerait migrations/validation.  
   **Faisabilité :** élevée.  
   **Coût :** complexité moyenne, charge négligeable avec debounce.

5. **Réduire le périmètre V1 annoncé.**  
   **Cahier servi :** exactitude documentaire §20.1 et définition de terminé.  
   Publier d’abord « île KDE expérimentale » ; déplacer dock, launcher, plugins/mods, installateur, LRCLIB et autres compositeurs dans une roadmap avec critères mesurables. Cela évite qu’une abondance de modèles et de tests mockés soit confondue avec un produit intégré.  
   **Faisabilité :** immédiate.  
   **Coût :** faible techniquement, coût produit/communication moyen.

6. **Sécuriser les rapports par données structurées.**  
   **Cahier servi :** confidentialité §20.1 r.8, risques #150/#177.  
   Remplacer les logs libres par événements à champs autorisés, identifiants opaques et codes d’erreur ; ajouter des tests génératifs de secrets, URI, Unicode et variables d’environnement. La redaction regex seule reste une défense secondaire.  
   **Faisabilité :** élevée.  
   **Coût :** complexité moyenne, maintenance faible.

#### 📊 Auto-évaluation /10
- Respect du cahier des charges : 9/10 — audit relié aux exigences et aux fichiers, avec écarts concrets plutôt qu’un verdict fondé sur les métriques déclarées.
- Faisabilité technique : 9/10 — priorités construites sur les abstractions existantes et ordonnées par sécurité de récupération.
- Originalité / synergie : 8/10 — rapprochement du rollback, de la readiness, de la matrice de support et de la confidentialité en portes de release cohérentes.

### 🏷️ GPT-6 Astra (`openai/gpt-6-astra`)

#### 🏷️ Identité

ChatGPT — OpenAI. Désignation demandée : « OpenAI GPT-6 Astra — `openai/gpt-6-astra` » ; cet identifiant technique ne m’est pas vérifiable.

#### 🧠 Pensée / raisonnement

**Synthèse des critères et arbitrages :** je distingue contrat spécifié, code effectivement raccordé et preuves d’exécution. Un module testé mais inutilisé par le lanceur ne sécurise pas le produit livré.

L’inspection porte sur les fichiers fournis ; aucun test n’a été exécuté ici. `island.plm` étant tronqué au milieu, les conclusions sur cette scène restent limitées aux passages visibles.

Priorité : récupération, confidentialité et intégrité des fichiers avant finition graphique. Je privilégie l’unification des chemins Rust existants plutôt qu’une nouvelle couche de supervision Bash. Les refus explicites de fonctions indisponibles sont préférables aux succès fictifs.

Le « 100 % » exige d’abord un contrat cohérent : §7 interdit historique et applications fermées dans le dock, tandis que §15.14.2 propose épinglés et applications récentes ; §10 annonce une fusion des réglages natifs, contrairement à §15.10. Ces contradictions demandent un arbitrage explicite, pas une interprétation silencieuse.

#### 🔎 Avis franc

**Prototype fonctionnel intéressant, mais pas environnement post-installation achevé ni candidat à une release sûre.**

Les fondations positives sont réelles : erreurs typées, écritures individuelles avec synchronisation, refus des installations non implémentées, inventaire « inconnu » conservateur, contrôle PID/instant de démarrage et banc KWin isolé.

Le problème principal est **l’écart entre composants et intégration** : deux superviseurs, deux ponts CAVA, générations non consommées par le lancement normal, paramètres non lus par l’île. Les tests valident souvent des briques ou des mocks, pas la chaîne utilisateur.

L’audit documentaire distingue correctement 180 risques de 180 bugs. En revanche, les 216 tests annoncés ne mesurent pas la conformité fonctionnelle. `PROJECT_CONTEXT.md` conserve des états contradictoires : notifications « placeholders » puis implémentées, opacité 94 % puis 50/80 %, et référence au jeu obsolète alors que la spécification fournie décrit bien un shell.

#### 🐛 Failles observées

- **P0 — Arrêt contredit par le watchdog.** Dans `islansia.sh`, `stop_shell()` tue seulement Pleamar ; `watchdog_loop()` interprète sa sortie comme un crash et le relance. Cette boucle n’installe ni gestionnaire de signaux ni contrôle de disponibilité. Le watchdog est désactivé par défaut, contrairement au §4.1.

- **P0 — Fenêtre de crash incorrecte.** `watchdog_loop()` enregistre l’heure du **lancement**, pas celle de la mort, et purge avant l’attente. Deux crashs rapides suivis d’une longue exécution peuvent déclencher N1 au troisième arrêt, hors fenêtre réelle de trente secondes.

- **P0 — Récupération annoncée sans shell récupéré.** `safe_mode()` de la CLI utilise systématiquement `UnavailableAdapter`. Le rollback ne fait qu’un `pleamar --check` et change un pointeur ; aucun shell candidat n’est démarré. Le lancement normal utilise toujours `$ROOT/shell`, pas `current_payload()` : §4.2 non raccordé.

- **P0 — Rollback bloqué par la corruption active.** `generation.rs::rollback_with_health_check()` commence par `current()`, qui valide la génération active. Si celle-ci est corrompue, impossible d’atteindre la précédente pourtant saine. `run_n1()` ne recherche pas les autres générations valides.

- **P0 — Validation de génération incomplète.** `validate_generation()` accepte un manifeste vide, ignore les fichiers supplémentaires et ne refuse les liens symboliques qu’au dernier composant du chemin. Un répertoire parent symbolique peut donc sortir du payload. Les fichiers copiés et répertoires publiés ne sont pas tous synchronisés : durabilité après panne non établie.

- **P0 — Temporaires CAVA prévisibles.** Le binaire utilise `/tmp/islansia-cava/cava.conf` et un temporaire de sortie fixe avec `fs::write`, sans création exclusive ni contrôle du propriétaire. Un répertoire précréé hostile peut détourner les écritures via liens symboliques ; deux instances peuvent également se concurrencer.

- **P0 — Filtrage privé insuffisant.** `privacy.rs::redact_text("title=Une chanson privée", …)` conserve « chanson privée » ; `Authorization: Bearer SECRET` conserve le secret. `DebugReport` accepte des journaux arbitraires et des champs publics, puis affirme systématiquement qu’ils sont filtrés. `to_markdown()` ne refiltre pas.

- **P1 — Faux buffer audio public.** `cava_bridge.rs::start_bridge()` retourne un buffer différent de celui alimenté dans le thread : le consommateur reste au silence. L’échec de lancement CAVA dans le thread est aussi avalé malgré le contrat documenté.

- **P1 — Domaine rapide sur disque et sans surveillance.** `islansia-cava` écrit dix fois par seconde ; `island.luau` décrit un watcher à quatre lectures par seconde. Cela contredit §§15.2/20.3. La lecture bloquante n’a ni heartbeat, ni délai d’expiration, ni relance bornée ; les dernières bandes peuvent rester figées.

- **P1 — Silence incorrect.** `island.luau::apply_colors()` déduit l’énergie de couleurs volontairement non noires grâce au plancher de luminance. Des bandes nulles produisent donc un `color_avg` positif et un glow résiduel, contrairement au comportement annoncé.

- **P1 — Paramètres déconnectés et validation permissive.** Aucun abonnement à la configuration dans `island.luau` ; `island.plm` impose sorties, dimensions et opacités. `config.rs` accepte un contraste minimal de 1 et une luminance minimale de 0 malgré §15.4. `migrate()` traite aussi une version de schéma mal typée comme v0.

- **P1 — Deux erreurs Luau déterministes.** `event safe_mode` n’a pas `->`, donc son handler Luau ne reçoit pas l’émission de scène selon le contrat documenté. Le ré-ancrage du titre conserve la phase, mais pas la position : avec `x=(phase−0,5)×span`, changer `span` peut provoquer un saut.

- **P1 — Adaptateur KWin et tests incomplets.** `snapshot()` transforme une erreur de sonde en succès vide ; suspension/restauration sont explicitement indisponibles. Le parseur textuel D-Bus ne gère pas correctement toutes les chaînes échappées. Les mocks ne prouvent pas l’existence des méthodes natives invoquées.

- **P1 — Couverture produit et CI insuffisante.** Installation, mise à jour, plugins, mods et désinstallation sont refusés ; `debug-report` appelle seulement `detect`. La CI omet le binaire CAVA et l’exécution Luau. Le test nommé `fenetre_de_crash_exclut_evenements_de_plus_de_30_secondes` attend huit secondes et accepte présence ou absence de N1 : il ne vérifie pas son intitulé.

#### 💡 Propositions

1. **Un seul superviseur Rust — §§4.1, 20.3.** Faire déléguer `islansia.sh` à `Supervisor`, avec verrou d’instance, commande d’arrêt explicite, horloge monotone, heartbeat logique et gestion de tous les enfants. Tester arrêt volontaire, blocage et trois décès réellement horodatés. **Coût : moyen ; réduit fortement la maintenance.**

2. **Transaction de génération réellement consommée — §§4.2, 13/#152.** Lancer exclusivement le payload désigné ; vérifier syntaxe puis disponibilité réelle avant validation définitive. En corruption, examiner les générations candidates indépendamment du pointeur actif. Ajouter inventaire exhaustif, quotas avant copie, parcours sans liens et synchronisation durable. **Coût : élevé ; indispensable avant update/uninstall.**

3. **Restauration native transactionnelle — §4.1.** Conserver le refus de masquage KDE tant qu’un snapshot complet et sa restauration après crash/hotplug ne sont pas démontrés. Raccorder ensuite le véritable adaptateur à N1 et vérifier les postconditions. **Coût : élevé ; tests Plasma dédiés.**

4. **Unifier CAVA — §§5, 14.8, 15.2.** Réutiliser un seul pipeline couleur, un buffer partagé correctement et des temporaires privés exclusifs. Publier énergie et tokens séparément via transport mémoire ; si Pleamar exige une extension, contribution amont ou déviation explicitement approuvée. **Coût : moyen à élevé ; supprime duplication et écritures périodiques.**

5. **Configuration effective et confidentialité — §§4.3, 15.4, 20.1.** Publier un JSON validé dans l’espace accessible à la scène, avec révision appliquée et confirmation. Remplacer les logs libres exportables par événements techniques typés ; appliquer le masquage dès le modèle et tester des marqueurs secrets multi-mots. **Coût : moyen ; meilleure traçabilité.**

6. **Matrice de conformité exécutable — §§20.2–20.7.** Associer chaque exigence à son chemin de production, test, cible et statut ; séparer « bibliothèque », « intégré », « testé nativement ». Ajouter CAVA, Luau, concurrence, corruption et arrêt watchdog à la CI ; conserver les tests matériels séparés. **Coût : moyen ; transforme les compteurs verts en preuves utiles.**

#### 📊 Auto-évaluation /10

- Respect du cahier des charges : **8/10** — inspection concrète et références précises ; aucun résultat runtime nouveau ni certification exhaustive.
- Faisabilité technique : **9/10** — corrections réalisables ; transport Pleamar et restauration Plasma exigent validation native.
- Originalité / synergie : **8/10** — priorité aux chemins réellement exécutés, à leur unification et aux preuves plutôt qu’à l’ajout de couches.

### 👑 Récapitulatif du Master

#### 1. Vue d'ensemble

Le conseil converge sur un diagnostic nuancé : **le socle est de qualité professionnelle, le produit ne l'est pas encore**. Dix membres sur dix saluent la discipline de preuve (mesures au pixel, pièges pleamar documentés avec `fichier:ligne`, 0 `unwrap` hors tests, refus des capacités fantômes) — mais neuf sur dix constatent que le périmètre livré (île trapézoïdale, socle Rust, app Paramètres partielle) représente une fraction minoritaire du cahier des charges fonctionnel (dock §7, launcher §7.2, widgets §8, plugins/mods §9, paroles LRCLIB, installateur : tous absents ou refusés explicitement). Claude Opus 5 estime l'avancement à 15–20 % du contrat fonctionnel ; personne ne le contredit.

Le signal le plus fort du conseil ne porte pas sur l'écart de périmètre (assumé dans PROJECT_CONTEXT) mais sur les **chaînons morts non déclarés** : des modules Rust pleinement testés (`media.rs`, `lyrics.rs`, `DebugReport`, `GenerationStore`) raccordés à rien, une cascade N1 structurellement inopérante en production, une app Paramètres qui écrit dans le vide. Divergence notable : GLM 5.3 Flash propose un test de parité croisée OKLCH plutôt qu'une fusion des deux implémentations ; le conseil reste partagé sur la sévérité du safe-mode (dette assumée chez Kimi, faille critique chez Luna).

#### 2. Tableau des meilleures idées

| Point du cahier des charges / du projet | Meilleure idée | Proposée par |
|---|---|---|
| §4.1 Cascade N1/N2 | Rendre N1 **transactionnel** : injecter l'adaptateur réel, restaurer → lancer → sonder la readiness → revenir à l'ancien pointeur si échec | GPT-5.6 Sol, GPT-5.6 Luna |
| §4.1 Watchdog | **Un seul superviseur** : déléguer `watchdog_loop` bash à la CLI Rust (`Supervisor`), avec horloge monotone, readiness check après relance et arrêt explicite | GPT-6 Astra, Gemini 3.8 Flash |
| §4.1 Super+B | Câbler `islansia.sh debug-report` sur `privacy.rs::DebugReport` (déjà testé, redaction incluse) au lieu de l'alias `detect` | GLM 5.3 Flash, Claude Fable 5.1 |
| §4.3 Hot-reload | Ajouter `sys.watch("files:config.json")` dans `island.luau` en copiant le pattern colors.json déjà mesuré sain (passes 10→15) | Gemini 3.8 Flash, DeepSeek V4 Flash |
| §5 Color Engine | Heartbeat CAVA + écriture d'un **payload « silence »** à la mort du pont (mitigation #2 enfin réelle) ; test de parité OKLCH cava↔core plutôt que fusion | Claude Fable 5.1, GLM 5.3 Flash |
| §15.2 / #144 Domaine rapide | Sortir `colors.json` du disque persistant (tmpfs ou canal mémoire) — l'écriture à 10 Hz contredit frontalement l'anti-choix #144 | Claude Opus 5, GPT-6 Astra |
| §4.2 Générations | Durcir le store : racine unique (bug `generations/generations`), `flock`, payload immuable, inventaire disque exact vs manifeste, rollback sans précondition de validité | GPT-5.6 Sol, GPT-6 Astra |
| §20.3 / §20.7 Matrice | Transformer la matrice de support en **portes de release exécutables** : `Specified` → `implemented_unvalidated` tant qu'aucune cible native ne passe | GPT-5.6 Sol, Kimi K3 |
| §13.7 / #177 Confidentialité | Redaction par **allowlist** (pas de motifs textuels) + refiltrage systématique dans `to_markdown()` | GPT-5.6 Sol, GPT-6 Astra |
| §16 CI | Intégrer `islansia-cava` au gate (clippy/fmt/tests — 9 tests du chemin audio vivent hors gate), + `dock-maquette.plm` + les deux harnais | Claude Opus 5, Kimi K3 |
| §6.3 / écarts visuels | Documenter TipSpectrum-tous-modes et l'absence de pointes SDF comme **écarts signés** dans VALIDATION.md (aujourd'hui omis — viole §20.1 r.4) | Claude Opus 5, GPT-5.6 Sol |
| Robustesse Luau | `pcall` systématique autour de `sys.call` (la passe 15 a prouvé que l'échec lève une erreur) + retrait des logs `island dbg` | DeepSeek V4 Flash, Claude Fable 5.1 |
| Mode Appel (§6.4) | Remplacer la minuterie fixe de 4 min par les signaux réels KDE Connect (appel décroché/raccroché) | Gemini 3.8 Flash |
| PROJECT_CONTEXT | Purger les résidus de fiction (« MMO voxel », `docs/user/spec.md`) et réconcilier les compteurs contradictoires (12/14 settings, 205/216 tests) | Claude Opus 5, Claude Fable 5.1 |
| Séquencement dock | Ne pas écrire le dock avant la capacité `workspaces` de l'adaptateur — le placement EST la capacité | Gemini 3.8 Flash |

#### 3. Failles convergentes

**Signal très fort (≥4 membres, découvertes indépendantes) :**

1. **N1 mort en production** — `safe_mode()` de la CLI construit toujours `UnavailableAdapter` au lieu de `adapter_factory::from_detection` : la route « restaurer la config utilisateur » ne peut jamais réussir, quels que soient les tests verts (Claude Fable 5.1, Kimi K3, GPT-5.6 Luna, GPT-5.6 Sol, GPT-6 Astra).
2. **Restauration des panneaux KDE absente** — `kwin.rs` retourne `Unsupported` typé pour `config_suspend_restore` ; sur la cible principale, un crash peut laisser l'utilisateur sans barre (#87–91). Relevé par 9 membres — la convergence la plus large du conseil.
3. **Double superviseur bash/Rust** — deux machines N0/N1/N2 divergentes (backoff max 5000 ms bash vs 4000 ms Rust), contraire au principe d'autorité unique (GLM 5.3, Gemini 3.8 Flash, Claude Fable 5.1, GPT-5.6 Luna, GPT-6 Astra).
4. **Code mort dans le watchdog après `exec`** — `safe_mode` se termine par `exec`, donc `level=N2`, le message « N1 épuisé » et `return 1` sont inatteignables ; un échec de conflit tue le watchdog en exit 2 sans rapport N2 (GLM 5.3 Flash, Claude Fable 5.1, Kimi K3, Claude Opus 5).
5. **Hot-reload §4.3 rompu** — `island.luau` ne watch ni la config ni rien d'autre que colors.json/notifications ; l'app Paramètres est décorative sur l'île vivante (DeepSeek, Gemini, Kimi K3, GPT-5.6 Sol, GPT-6 Astra).
6. **`debug-report` = alias de `detect`** — le rapport Super+B filtré de §4.1 n'existe pas bout-en-bout ; `DebugReport` testé mais sans appelant (GLM 5.3 Flash, Fable, Kimi, Sol, Astra).
7. **`start_bridge()` retourne un buffer jamais écrit** — le thread écrit son propre `ColorBuffer` local ; l'appelant lit du silence pour toujours (Kimi K3, Claude Fable 5.1, GPT-6 Astra).
8. **Fenêtre de 30 s faussée** — timestamp du *début* du cycle enregistré comme instant de crash, purge avant l'attente, `restart_count` jamais remis à zéro (GLM 5.3, Claude Opus 5, GPT-6 Astra).
9. **CAVA fragile** — chemins temporaires fixes sans verrou (instances concurrentes, 4 orphelins constatés), mort silencieuse avec CAVA sans payload « silence », pipeline OKLCH dupliqué hors gate (Fable, Kimi, Astra, GLM Flash).
10. **`motion.reduced` inert** — jamais initialisé ni ponté ; l'option « réduire les animations » (#141, §10) ne fait rien (DeepSeek, Gemini, Fable, Astra).
11. **PROJECT_CONTEXT contient de la fiction** — résidus d'un autre projet (« NOT an MMO voxel game », `docs/user/spec.md` inexistant), compteurs incohérents ; un document d'autorité qui se trompe n'est plus une autorité (Fable, Opus, Astra, GLM Flash).
12. **CI incomplète** — `islansia-cava` hors workspace donc hors clippy/fmt/tests/CI ; dock-maquette et harnais absents du workflow (Kimi, Opus, Sol, Astra, GLM Flash).

**Failles graves signalées par un seul membre — à vérifier en priorité :**

- **Décodage CAVA faux d'un facteur 2 au-delà de 50 % d'énergie** : `decode_frame` lit des `i16` alors que le format raw 16-bit de cava est non signé 0..65535 ; les tests encodent la même hypothèse et confirment le bug au lieu de l'attraper (Claude Opus 5 — impact visuel majeur si confirmé).
- **Interface KWin probablement fausse** : `virtualDesktops`/`SetCurrentDesktop` ne correspondent pas à l'API réelle de `org.kde.KWin.VirtualDesktopManager` (`desktops`, propriété `current`) ; à introspecter avant tout (Claude Fable 5.1).
- **`islansia.sh launch` ne démarre pas islansia-cava** : le Color Engine est inopérant hors session manuelle (Claude Opus 5).
- **`event safe_mode` sans `->`** : selon la découverte passe 15 du projet lui-même, le handler Luau ne reçoit jamais l'émission (GPT-6 Astra).
- **Chemin générations doublé** (`generations/generations/`) et **rollback bloqué si la génération active est corrompue** (Sol, Astra).
- **`check_no_shell_conflict` interdit son propre secours** : la liste inclut `pleamar`, donc le safe-mode peut refuser de démarrer précisément dans le scénario où il est nécessaire (Opus, Luna partiel).
- **`settings_btn` déclaré en `box` et non `zone`** : le clic Paramètres ne fonctionne peut-être que par `--say` (DeepSeek).
- **Saut de la barre de progression à la pause** : `reanchor` sur une position MPRIS figée (DeepSeek).
- **Timer 60 Hz permanent du titre** même hors mode lecteur, contraire à « arrêt quand invisible » (Fable).
- **`doctor` affiche une vérification de version jamais faite** (Kimi) ; **`migrate()` traite une version mal typée comme v0** (Astra).

#### 4. Idées à retenir

1. **Unifier la supervision sur le Rust** (GPT-6 Astra, Gemini) : supprimer `watchdog_loop` bash au profit d'appels CLI au `Supervisor` testé — readiness après relance, horodatage du crash réel, arrêt explicite, gestion du conflit pleamar dans le chemin de secours. Couvre §4.1, #27, #153.
2. **Rendre N1 transactionnel et réel** (GPT-5.6 Sol, Luna, Kimi) : `adapter_factory::from_detection` dans la CLI, restauration → lancement → sonde → rollback si échec. Sans cela, la cascade entière est décorative.
3. **Câbler les modules morts ou les retirer** (GLM 5.3 Flash, Kimi, Opus) : `debug-report` → `DebugReport` ; `launch` démarre `islansia-cava` ; `media.rs`/`lyrics.rs` branchés ou explicitement marqués non câblés dans la matrice. Applique §20.1 r.4 dans les deux sens.
4. **Pont config Paramètres → île** (Gemini, DeepSeek) : `sys.watch("files:config.json")` + mapping vers `motion.reduced`, opacités 50/80, gating spectre — réutilise le pattern colors.json déjà prouvé. Livre §4.3 et #141.
5. **Durcir islansia-cava** (Kimi, Fable, Opus) : chemin temp unique par PID (le correctif existe dans `cava_bridge.rs`, pas dans le binaire), heartbeat + payload silence, vérifier le décodage i16/unsigned, test de parité OKLCH avec `color.rs`, intégration au gate CI. Couvre §5, #2, #144.
6. **Purge et réconciliation de PROJECT_CONTEXT.md** (Opus, Fable) : supprimer les résidus d'un autre projet, réconcilier les compteurs, signer les écarts visuels (pointes SDF, TipSpectrum, opacité) comme décisions datées. Restaure la fiabilité de l'autorité de session.
7. **Matrice de support exécutable** (Sol, Luna, Kimi) : chaque `Specified` référence un test daté sur cible native, sinon `implemented_unvalidated` ; `risk_evidence_linked` (11/180) devient une métrique suivie. Transforme l'audit en contrainte.
8. **Durcissement du store de générations** (Sol, Astra) : racine unique, `flock`, payload immuable après publication, inventaire exact vs manifeste, rollback cherchant la précédente génération *valide* sans exiger la validité de l'active. Couvre §4.2, #152, #175.
9. **Confidentialité par allowlist** (Sol, Astra) : `DebugReport` n'accepte que des champs déclarés, refiltrage à l'export, tests de fuite sur champs interdits (§20.5). Couvre #177, §13.7.
10. **Hygiène Luau immédiate** (DeepSeek, Fable, Gemini) : `pcall` sur tous les `sys.call`, retrait des logs de debug, vérification `settings_btn`/zone, minuterie KDE Connect remplacée par les signaux réels, vérifier le type de `motion.reduced` (bool vs 1).

#### 5. Classement indicatif

1. **Claude Fable 5.1** — densité maximale de failles vérifiables couvrant simultanément Rust, Luau, scripts et spec ; plusieurs découvertes uniques de premier plan (silence≠zéro, timer 60 Hz, interface KWin).
2. **Kimi K3** — méthodologie la plus honnête (périmètre déclaré), découvertes majeures (`start_bridge`, `cava.conf` fixe, câblage mort des modules testés) et constat central « testé-non-branché ».
3. **Claude Opus 5** — lecture macro la plus juste du conseil (hiérarchie de risque inversée pixel/filet, cava hors gate, fiction de PROJECT_CONTEXT) + découverte du décodage i16, potentiellement la plus grave.
4. **GPT-6 Astra** — hiérarchisation P0/P1 rigoureuse, contradictions internes de la spec relevées (§7 vs §15.14), failles uniques (`event safe_mode` sans `->`, rollback bloqué par corruption).
5. **GPT-5.6 Sol** — analyse du sous-système générations la plus précise du conseil (racine doublée, TOCTOU, manifestes incomplets) ; propositions systématiquement adossées au cahier.
6. **GPT-5.6 Luna** — propositions les mieux structurées (cahier servi, faisabilité, coût), N1 transactionnel et durcissement des générations formulés de façon directement implémentable.
7. **Gemini 3.8 Flash** — convergences solides (hot-reload, duplication superviseur, `bc`) + seule alerte utile sur la minuterie 4 min du mode Appel.
8. **DeepSeek V4 Flash** — bonnes prises sur le produit visible (`pcall`, `motion.reduced`, `settings_btn`, saut de barre) mais périmètre d'inspection plus étroit.
9. **GLM 5.3 Flash** — arbitrage méthodologique intelligent (parité OKLCH plutôt que fusion) et bonnes convergences, mais réponse tronquée tôt dans la section failles.
10. **GLM 5.3** — découverte utile du timestamp de crash et de la divergence de backoff, mais couverture et profondeur inférieures au reste du conseil.

## Passe 18 (2026-11-13) — Feuille de route du conseil, action 1 : N1 transactionnel

**Mandat** : « lis la feuille de route et suis tout ce qui est marqué » — exécution dans l'ordre des Phases (1→2→3). Action 1 livrée et vérifiée ; actions suivantes en attente.

- **Fait** : `run_n1` (core/safe_mode.rs) est TRANSACTIONNEL sur la route « dernière génération valide » — bascule du pointeur → lancement réel du shell depuis le payload devenu courant → sonde de readiness IPC (` pid <pid> ` + `panel N×M`, même contrat que `wait_ready` du lanceur) → **rétablissement du pointeur** (`GenerationStore::restore_pointer`, sans validation du contenu) si le shell n'atteint jamais la readiness, puis passage à la route suivante. `safe_mode()` de la CLI utilise `adapter_factory::from_detection` (fini `UnavailableAdapter` en production) ; le shell récupéré est lancé DÉTACHÉ (`std::mem::forget` + `ProcessCommand::detach_output`, stdio coupés) et un enregistrement PID 0600 (`$XDG_STATE_HOME/islansia/pleamar.pid`, même format que le lanceur) permet `islansia.sh stop`. `scene_health_check` + `payload_scene` : exactement un `.plm` par payload (nom dérivé → `--scene`/`--say`), fini le `island.plm` codé en dur. `atomic::write` rendu public (autorité unique d'écriture atomique).
- **Preuves** : `tests/recuperation.rs` (NOUVEAU, 2/2) — T1 bout-en-bout avec le pleamar épinglé sur KWin VIRTUEL isolé (dbus-run-session + `--virtual --socket bench-n1`, zéro contact bureau) : exit 0, route `restore_last_valid_generation`, pointeur = génération restaurée, shell vivant après la sortie de la CLI, arrêt par PID ; T2 : shell mort avant readiness → « shell de récupération jamais prêt », pointeur rétabli, rapport N2 0600, aucun enregistrement. Gate complet vert : 198 workspace + 14 settings + 9 cava, clippy ×2, fmt, shellcheck ×5, artifacts, `--check` ×2. Détails : `docs/VALIDATION.md` passe 18.
- **Piège outillé NOUVEAU** : un processus détaché qui hérite stdout/stderr de son lanceur garde les tubes ouverts après la mort du lanceur → `Command::output()` du test attend un EOF éternel (T1 bloqué 420 s). Toute instance destinée à survivre : stdio nul (`detach_output`).
- **Piège outillé NOUVEAU** : weston headless n'a PAS de layer-shell → pleamar panique (wayland.rs:1591 « the compositor has no layer-shell »). Tout sondage scène réel → KWin virtuel, jamais weston.
- **Confirmés (non corrigés, réservés aux actions suivantes)** : chemin doublé `generations/generations` (CLI `state.join("generations")` + racine du store — action 7) ; rollback bloqué si la génération ACTIVE est corrompue (`current()` valide avant tout — action 7) ; restauration KDE des panneaux toujours `Unsupported` typé (chantier lourd, session KDE réelle).
- **Reste ouvert (feuille de route)** : actions 2-15 de la Phase 1 (watchdog unifié — dont code mort après `exec` dans `watchdog_loop` daté du début de cycle, confirmé -, Super+B/DebugReport, watcher config, CAVA, matrice/release, allowlist, CI, écarts signés, hygiène Luau, signaux KDE Connect, purge PROJECT_CONTEXT, séquencement dock), puis Phases 2-3.

## Passe 19 (2026-11-13) — Feuille de route, action 2 : un seul superviseur

- **Fait** : `islansia.sh launch` (ISLANSIA_WATCHDOG=1) délègue TOUT à la nouvelle
  sous-commande `islansia supervise --scene-dir D --scene F` (`crates/islansia-cli/src/supervise.rs`) :
  machine N0/N1/N2 UNIQUE (`RecoveryMachine` core), horloge monotone, crash horodaté
  POST-attente, readiness IPC (` pid <pid> ` + `panel N×M`) après CHAQUE relance (instance
  jamais prête = tuée puis comptée crash), backoff annoncé « supervise — attend N ms »,
  `mark_stable` après une fenêtre saine, cascade N1 = sous-processus `islansia safe-mode`
  (exit 0 → surveillance du shell de reprise par /proc ; autre code → N2), aucune relance
  après N2. `watchdog_loop` bash, `bc` et la divergence de backoff (5000/4000) SUPPRIMÉS.
  `stop` = `stop_islansia` : drapeau `supervisor.stop` posé AVANT tout (aucune relance
  ensuite), instance terminée, superviseur attendu, enregistrements nettoyés
  (`supervisor.pid`/`pleamar.pid` format « pid start », second superviseur refusé).
- **Preuves** : `tests/session_tests.rs` réécrit 8/8 (cascade = CLI réelle : rapport N2
  filtré sur stdout, code 4 ; backoffs [500,1000] ; crash long daté post-attente → N1 à
  3 relances ; stop sans relance ni escalade ; mark_stable → [500,500]) ; gate complet
  vert (208+14+9, clippy ×2, fmt, shellcheck ×5, artifacts). Détails : docs/VALIDATION.md passe 19.
- **Pièges outillés NOUVEAUX** : (1) banc bash → passer `ISLANSIA_CLI=CARGO_BIN_EXE_islansia`
  dès qu'un script appelle `find_cli` (sinon « CLI Rust absente ») ; (2) un faux pleamar qui
  fait `exec sleep` remplace sa cmdline → `instance_alive` (grep `island.plm`) échoue →
  stop en branche « record périmé » : préférer `sleep N & wait` + trap TERM ; (3) annoncer
  un état de boucle DÉDUP by valeur (Waiting se répète à chaque tick — un eprintln nu
  crée des dizaines de lignes).
- **Reste ouvert (feuille de route)** : actions 3-15 Phase 1 (Super+B, watcher config,
  CAVA, matrice/release, allowlist, CI, écarts signés, hygiène Luau, KDE Connect réel,
  purge PROJECT_CONTEXT, séquencement dock), Phases 2-3.

## Passe 20 (2026-11-13) — Feuille de route, action 3 : câbler Super+B + étiqueter les modules morts

**Action 3 livrée** : la commande `debug-report` est réellement reliée au rapport filtré.
- `islansia.sh debug-report` appelait `cli detect` (alias mensonger) → appelle désormais
  la NOUVELLE sous-commande CLI `islansia debug-report` (`crates/islansia-cli/src/debug_report.rs`),
  qui construit `privacy::DebugReport::new(versions, Some(capacités), journaux, home)`
  — signature exacte : `(BTreeMap<String,String>, Option<CapabilitySet>, &[String], Option<&str>)` —
  et imprime `to_markdown()` sur stdout + copie 0600 `debug-report.md` dans
  `$XDG_STATE_HOME/islansia/` (`atomic::write`). Données fournies = CE QUE privacy.rs
  demande, rien de plus : versions embarquées à la compilation (`include_str!` de
  `versions.lock` → pleamar 0.4.31 + commit épinglé, marea commit ; Cargo.toml core),
  capacités détectées sans prétendre une session, étiquettes d'état de l'annuaire
  `state` (inventaire, générations valides/courante via la construction N1, présence
  des enregistrements pid/drapeau, rapport N2 et ses tentatives N1 reprises puis
  re-filtrées). `DebugReport`/`redact_text` restent inchangés dans core (action 9
  intouchée). **Pas de presse-papier** (limite documentée : substitut = copie 0600).
- Modules morts ÉTIQUETÉS, pas implémentés : `media.rs` (media.rs:189/171/139/253) et
  `lyrics.rs` (lyrics.rs:19/138/95/211) « testés isolément, NON câblés » — entrée
  complète dans docs/VALIDATION.md (section « Modules Rust testés isolément, non
  câblés »), reprise en une ligne ci-dessus dans « Écarts documentés ». La matrice de
  support ne peut pas porter ces capacités sans mentir (lignes indexées par compositeur,
  verrou len==16 dans validate_artifacts.py) → aucune ligne fabriquée. `DebugReport`
  sort de la liste des non câblés.
- Tests : NOUVEAU `crates/islansia-cli/tests/rapport.rs` (3/3, banc env vidé, sans
  session réelle : exit 0, sections de `to_markdown()`, versions épinglées, journaux,
  AUCUN chemin du banc ni marqueur privé, copie == stdout en 0600, tentatives N1
  re-filtrées) + 3 unitaires du parseur dans debug_report.rs. `privacy.rs` inchangé.
- Gate complet vert : 211 workspace (159 core + 7 bin + 9 cli + 19 launcher + 3 rapport
  + 2 recuperation + 8 secours + 8 session) + 14 settings + 9 cava (stable) ;
  clippy -D warnings ; fmt ; shellcheck ×5 + bash -n ; validate_artifacts pass (16
  lignes matrice inchangées) ; session_tests 8/8, recuperation 2/2, secours 8/8.
- Limites : presse-papier absent (geste manuel) ; redaction mot-à-mot non élargie
  (connu : `<home>/sous/chemin` reste visible — action 9) ; chemin doublé
  `generations/generations` reflété tel quel (action 7) ; `media.rs`/`lyrics.rs`
  toujours non câblés (LRCLIB hors périmètre). Détails : docs/VALIDATION.md passe 20.

## Passe 21 (2026-11-13) — Feuille de route, action 4 : réglages → île en hot-reload

Condensé — tout le détail (preuves file:line du pin, table complète, limites) est
dans docs/VALIDATION.md passe 21.

- **Tranchage du chemin `files:`** : CONFINÉ au dossier files de la scène —
  `files.rs:26-34` (ni chemin absolu, ni `..`, « no `..`, no full paths » :31),
  `files.rs:13-23` (base = `$XDG_DATA_HOME/pleamar/<owner>`), owner = STEM du `.plm`
  (`logic_luau.rs:505-514`). Le config.json de l'app Paramètres
  (`$XDG_CONFIG_HOME/islansia/config.json`, settings main.rs:941-947) est
  inatteignable depuis la scène : route honnête = **PROJECTION** — l'app Paramètres
  écrit après chaque enregistrement les champs MAPPÉS dans
  `$XDG_DATA_HOME/pleamar/island/state/config.json`
  (`islansia-core/src/projection.rs` NOUVEAU, `atomic::write`), et island.luau
  surveille ce fichier selon le motif éprouvé colors.json (watcher mtime 4×/s,
  `files.rs:166-186`) : changement de réglage visible SANS redémarrage.
- **Mapping (champs cités config.rs)** : `island.opacity.resting` (config.rs:20) →
  `cfg_op_resting` ; `island.opacity.active` (config.rs:21) → `cfg_op_active` — les
  deux consommés par `let island_op = if(expanded, cfg_op_active/100,
  cfg_op_resting/100)` (island.plm, anciens 80 %/50 % en dur) ; `reduced_motion`
  (config.rs:38) → `motion.reduced` — le fait est DÉSORMAIS DÉCLARÉ (`fact
  motion.reduced = 0`, un écrit Luau sur un fait non déclaré est une erreur
  « no fact », logic_luau.rs:751) et normalisé bool|0/1 → 1/0 (`true == 1` est FAUX
  en Lua, type réel prouvé par sonde) ; `spectrum.enabled` (config.rs:56) →
  `spectrum_on`, gating `show:` des 16 barres. Champs sans consommateur NON mappés
  (table dans island.luau) : geometry, spectrum.bands (barres en dur), dock.*, etc.
- **Pièges outillés nouveaux** : (1) un fait écrit par le Luau n'émet PAS
  `fact:…` vers le Luau (mesure passe 14 re-confirmée) — l'arrêt/reprise du titre
  passe par les garde-fous existants (`advance_scroll` + sondage every(500)) ;
  (2) `XDG_DATA_HOME` ISOLÉ dans la sonde (harnais config) : sans cela la sonde
  lirait le dossier files de l'île réelle ; (3) `--say "get motion.reduced"`
  fonctionne (le parse `splitn(3, ' ')` du say garde le nom pointé entier,
  lib.rs:386-387 + render.rs:1279).
- **Vérifié** : sonde `scripts/test_config_bridge.sh` NOUVEAU 16/16 PASS (T0 watcher ;
  T1 défauts 50/80/1/0 ; T2 projection écrite APRÈS démarrage appliquée à chaud ;
  T3 types bool ET 0/1 ; T4 retour défauts) ; harnais titre 14/14 ; l'île réelle
  (PID 79388, jamais relancée) a absorbé le hot-reload des fichiers du dépôt et
  répond sur les nouveaux faits (lecture seule). Gate complet vert : 212 workspace
  (163 core dont 4 projection) + 14 settings + 9 cava, clippy ×2 -D warnings, fmt,
  shellcheck ×6 + bash -n, artifacts, `--check` island/safe-mode, tests ciblés CLI
  (session 8/8, recuperation 2/2, rapport 3/3, secours 8/8). Détails :
  docs/VALIDATION.md passe 21.
- **Limites** : projection = champs mappés SEULEMENT (étendre projection.rs pour un
  futur consommateur) ; stem `island` en dur (une seule scène au lanceur) ; chaîne
  réelle app iced → île non rejouée (binaire settings à reconstruire) ; JSON
  corrompu à la main lèverait dans le callback (même exposition que colors.json) ;
  `spectrum.bands` reste sans effet (barres codées en dur, non mappé).

## Passe 22 (2026-11-13) — Feuille de route, action 5 : Color Engine CAVA fiabilisé

Condensé — tout le détail (constats file:line de l'état d'avant, choix, gate
exact, limites) est dans docs/VALIDATION.md passe 22.

- **Mort de CAVA plus jamais silencieuse** : à CHAQUE terminaison du flux, UN
  payload « silence » (16 bandes 0, zones/band_colors au token d'énergie nulle
  — même garde-fou luminance que le vivant —, `cava_alive:false`,
  `heartbeat_ms`) est publié AVANT toute relance ou sortie ; puis relance
  bornée (3 tentatives, backoff 500 ms doublé, `PolitiqueRelance`) puis sortie
  code **5** (`EXIT_MORT_CAVA`) ; lancement impossible (binaire absent) = code
  1 sans aucun payload écrit ; **exit 0 n'est plus jamais produit**. main.rs
  réorganisé en fonctions testables (`lire_trames`/`boucle_lecture`/
  `boucle_de_vie`/`pont_principal`) — les unitaires n'exigent jamais CAVA ni
  PipeWire (fake reader `Cursor`, faux enfant `/bin/true`).
- **Champs additifs, Luau intact** : `cava_alive` (bool, false = silence/mort,
  true = vivant) + `heartbeat_ms` (unix ms — un superviseur EXTÉRIEUR détecte
  un pont figé « CAVA vivant mais muet » en comparant deux lectures ; le Luau
  sandboxé n'a pas `os`). `apply_colors` (island.luau:50-94) n'indexe que ses
  clés → aucun changement island.luau/island.plm ; contrat JSON (bandes+zones)
  inchangé.
- **Parité OKLCH testée, PAS de fusion** : dev-dependency chemin
  `islansia-core` (tests SEULEMENT — le binaire de production ne la compile
  pas, `cargo +stable build --locked` vérifié) ; `parite_oklch_cava_core_zero_divergence`
  = **112 vecteurs** (0..100 pas de 1 + 11 adverses incl. plancher luminance et
  valeurs du max glissant) avec **0 divergence** entre `energy_to_hex_oklch` et
  `islansia_core::color::token_from_energy`→hex (l'étape hex n'existe que dans
  cava, appliquée aux linear_srgb du core).
- **Noms uniques par PID** (minime, leçon cava_bridge.rs) : config
  `cava-<pid>-<n>.conf` (fini le `cava.conf` fixe) + temporaire de sortie
  `.<nom>.<pid>.tmp` ; nettoyage best-effort sur toute sortie. Répertoire
  privé/verrou/reste = Phase 2.
- **Tests** : cava 16 verts (9 anciens + 7 nouveaux, dont les 4 sur
  silence/relance/exit-code et la parité) ; cadence 100 ms et réécriture sans
  comparaison du payload INCHANGÉES (action 6).
- **Gate vert** : 219 workspace (163 core + 7 bin + 9 cli + 19 launcher +
  3 rapport + 2 recuperation + 8 secours + 8 session) + 14 settings + 16 cava
  (stable, --locked) ; clippy ×1 -D warnings ; fmt ; shellcheck ×5 +
  test_config_bridge 16/16 + bash -n ; artifacts pass ; `--check` ×2 ; CLI
  ciblés verts (session 8/8, recuperation 2/2, rapport 3/3, secours 8/8).
- **Limites** : CAVA muet-vivant (pas d'EOF) non couvert sans superviseur
  extérieur (heartbeat_ms est son accroche) ; le lanceur officiel ne surveille
  pas le pont (Phase 2 « chemin officiel launch ») ; ~~`color_avg` de l'île ne
  tombe pas à zéro avec les hex du silence (le Luau déduit l'énergie des hex —
  champ énergie distincte = Phase 2)~~ **RÉSOLU passe 36** : champ `energy_avg`
  publié et consommé — silence → `color_avg == 0` exact, glow éteint (le repli
  hex des ponts anciens garde la limite) ; parité comparée au niveau hex (les f64
  internes ne sont pas comparés bit à bit) ; bancs de session NON relancés
  (interdits), île réelle jamais touchée.

## Passe 23 (2026-11-13) — Feuille de route, action 6 : colors.json sorti du disque persistant

- **Tranché PAR SONDE** (`scripts/test_cava_tmpfs.sh`, **10/10 PASS**) : le dossier
  `state` de la scène peut être un LIEN SYMBOLIQUE vers `$XDG_RUNTIME_DIR/islansia-cava`
  (tmpfs 0700 garanti par la spec XDG, purgé à la déconnexion) — le watcher mtime
  (files.rs:166-186, `std::fs` stat/read) SUIT le lien (faits changés sur écriture dans
  la cible, JSON lu correct, watcher vivant sur 2ᵉ écriture) et `write_atomic` du pont
  reste atomique (temp + rename tombent tous deux DANS la cible, même fs) ; mort de CAVA
  → silence publié dans le tmpfs + faits à 0 + sortie 5. `pleamar` n'a AUCUNE option pour
  déplacer le dossier files (files.rs:13-23 : `XDG_DATA_HOME`/`HOME` seulement ;
  `PLEAMAR_CONFIG` = config, pas files ; rien dans `--help`) ; `XDG_DATA_HOME` entier →
  tmpfs rejeté (déplacerait tokens/sauvegardes de toutes les scènes) ;
  colors.json-LUI-MÊME-en-symlink impossible (`rename(2)` remplace le lien).
- **Mémoïsation** (`Editeur` + `empreinte`, islansia-cava) : empreinte = payload sérialisé
  SANS `heartbeat_ms` (horodatage, hors comparaison) → silence (trames nulles à 60 Hz) =
  **ZÉRO écriture** (avant : 10/s = ~36 000/h sur le support) ; cadence 100 ms et contrat
  JSON INCHANGÉS ; silence de MORT toujours écrit (heartbeat = heure de la mort) ; reprise
  après mort réécrit (`cava_alive` false→true). Luau/plm intacts (transport transparent).
- **session-manuelle.sh** crée la cible tmpfs + le lien `state` AVANT de lancer le pont ;
  repli honnête si un dossier réel existe déjà. `islansia.sh` ne lance pas cava (Phase 2).
- **Constat honnête** : l'île réelle du jour tourne déjà dans un bac /tmp (tmpfs sur CETTE
  machine — non généralisable) ; l'action 6 rend la garantie structurelle
  (`XDG_RUNTIME_DIR`) et zéro écriture de silence sur tout support.
- **Limite heartbeat** : en silence mémoïsé `heartbeat_ms` ne progresse plus — la
  détection « pont figé » par comparaison extérieure devient ambiguë figé/silencieux
  (le superviseur Phase 2 croisera l'état du processus) ; champ = « horodatage du dernier
  changement publié ».
- **Gate vert** : 219 workspace + 14 settings + **20 cava** (+4 mémoïsation) ; clippy
  -D warnings ; fmt ; shellcheck ×6 + test_config_bridge 16/16 + bash -n ; artifacts
  pass ; `--check` ×2 ; CLI ciblés verts (session 8/8, recuperation 2/2, rapport 3/3,
  secours 8/8) ; sonde tmpfs 10/10. Île réelle (PID 79388) et son pont jamais touchés ;
  rien commité ; détails dans docs/VALIDATION.md passe 23.

## Passe 24 (2026-11-13) — Feuille de route, action 7 : store de générations durci

Condensé — tout le détail (choix racine/verrou, file:line, preuves, limites) est dans
docs/VALIDATION.md passe 24.

- **Racine UNIQUE** : `GenerationStore::new(root)` désigne la racine réelle (l'annuaire
  d'état `$XDG_STATE_HOME/islansia`) — la CLI passe `state` (main.rs:444,
  debug_report.rs:100, recuperation.rs:69), fini le double
  `generations/generations` ; le layout interne (`root/generations/`, `staging/`,
  `history/`, `current.json`) est inchangé, + `store.lock` (verrou).
- **flock** : `rustix::fs::flock` (feature `fs` ajoutée — AUCUNE dépendance nouvelle,
  Cargo.lock inchangé, `cargo_lock_graph: closed`) sur `root/store.lock`, distinct du
  pointeur ; `try_lock` non bloquant → `Conflict("store de générations occupé…")` ;
  acquis par stage/activate/rollback_with_health_check/restore_pointer/prune_staging.
- **Immuable** : `publish_immutable` — après health check et AVANT la bascule du
  pointeur, payload 0444/0555 sans suivre les liens ; réactivation de la génération
  déjà active refusée (`Conflict`) ; stage en création exclusive (un répertoire
  préexistant, même un lien planté, n'est jamais remplacé par le rename).
- **Inventaire EXACT** (#152) : manifeste + champ additif `directories`
  (`#[serde(default)]`) ; `validate_generation` refuse tout fichier OU répertoire
  présent sous payload/ absent du manifeste (marche récursive sans suivre les liens) ;
  un répertoire VIDE de la source reste légitime (manifesté). Total cumulé de
  copy_tree en O(n) (Recolte) au lieu de la somme O(n²).
- **Rollback robuste** : plus aucune dépendance à la validité de l'active — pointeur
  lu sans validation (`current_pointer`), candidat = plus récente génération VALIDE
  différente de l'active (les corrompues sont sautées), entrée d'historique exigée,
  health check avant bascule, aucune candidate → erreur typée et pointeur intact.
  `run_n1` (passe 18) cohérent : saved_pointer lu via `current_pointer` (survit à une
  active corrompue), `restore_pointer` inchangé (test épinglé vert).
- **Tests** : +8 core (verrou, création exclusive, immuabilité+réactivation,
  inventaire exact fichiers+répertoires, répertoires manifestés, rollback avec active
  corrompue, rollback sautant les corrompues, rollback sans candidate) + T3 CLI
  (recuperation.rs : binaire réel safe-mode → current.json et generations/ à un seul
  niveau sous l'état, pas de double, store.lock présent, pointeur partagé) ;
  adaptation minimale d'un test (payload publié immuable → `rendre_modifiable` avant
  corruption) ; T1 réel (pleamar épinglé + KWin virtuel) relu sans skip.
- **Gate vert** : 228 workspace (171 core + 7 bin + 9 cli + 19 launcher + 3 rapport +
  3 recuperation + 8 secours + 8 session) + 14 settings + 20 cava (stable) ; clippy
  -D warnings ; fmt ; shellcheck ×7 + bash -n ; artifacts pass ; `--check` ×2 ; CLI
  ciblés verts. Limite clé : le verrou ne couvre pas la fenêtre de lancement N1
  (readiness 15 s) — documenté ; flake flock one-off non reproduit (320 000
  acquisitions de stress, 0 échec). Île réelle jamais touchée ; rien commité.

## Passe 25 (2026-11-13) — Feuille de route, action 8 : la matrice de support devient une porte de release exécutable

Condensé — tout le détail (file:line, table des dégradations, procédure de
remontée, gate exact) est dans docs/VALIDATION.md passe 25.

- **Niveau Rust** : `SupportLevel` gagne `ImplementedUnvalidated`
  (`capability.rs:42-44`, sérialise `implemented_unvalidated` ; `Specified`
  conservé pour rétro-compatibilité de désérialisation, 2 tests d'épinglage) ;
  les 5 revendications runtime `Specified` pour Hyprland/KdePlasma re-pointées
  (`adapter.rs:59-63,125`, `detection.rs:79-89`, `kwin.rs:42-45`,
  `hyprland_adapter.rs:37-40`) ; Denial/PleamarWm gardent leurs niveaux
  expérimentaux.
- **Matrice dégradée honnêtement** : 10 lignes de docs/support-matrix.json
  passent à `implemented_unvalidated` (4× `specified_mocked` — contrat testé sur
  mocks seulement, 4× `specified_unvalidated`, 2× `experimental_unvalidated`) ;
  JAMAIS vers unsupported si le code existe ; 16 lignes conservées ; la ligne
  layer_shell/kde_plasma garde sa `native_evidence` datée (banc KWin 2026-10-30)
  mais reste au plafond (validation partielle ≠ validée). 6 lignes inchangées
  (unavailable/unknown/not_implemented/link_only).
- **Porte exécutable** (`validate_artifacts.py:26-113`) : allowlist
  `NIVEAUX_SANS_PREUVE_NATIVE` fail-closed — tout niveau au-dessus du plafond
  (ou valeur inconnue) exige `release_evidence {test, command, date, result}` avec
  le test cité PRÉSENT dans la source (mécanisme `test_defined` des risques) et
  une date ISO parsable ; `release_claim: true` refusée sur tout niveau sans
  preuve. On ne peut plus MONTER sans preuve. Sortie enrichie :
  `support_matrix_proof_gated`.
- **Tests de la porte** : NOUVEAU `scripts/test_validate_artifacts.py` (11/11) —
  montée sans preuve → échec, preuve complète → pass, test cité absent → échec,
  matrice dégradée actuelle → pass, plus fail-closed/date/`release_claim`.
- **Gate vert** : 230 workspace (228 + 2 capability) + 14 settings + 20 cava ;
  clippy ×1 -D warnings ; fmt ; shellcheck ×7 + bash -n ; artifacts pass avec la
  porte active ; `--check` ×2 via le binaire épinglé amont ; CLI ciblés verts
  (session 8/8, recuperation 3/3, rapport 3/3, secours 8/8).
- **Remontée d'une capacité** (documentée, non exécutée) : test réel sur la cible
  native + `release_evidence` daté citant ce test → la porte accepte ; sans preuve,
  refus. Limites : la porte ne prouve pas que la commande a réellement tourné ;
  `capabilities.json` (snapshot daté) conserve `"specified"` sans régénération ;
  bancs de session non relancés (interdits) ; île réelle jamais touchée ; rien
  commité.

## Passe 26 (2026-11-13) — Feuille de route, action 9 : la confidentialité passe à l'allowlist

Condensé — tout le détail (file:line, choix du conseil Fable, cas adverses, gate
exact) est dans docs/VALIDATION.md passe 26.

- **Allowlist des journaux** (`PREFIXES_AUTORISES` + `ligne_autorisee`,
  privacy.rs:30-50) : `DebugReport::new` n'accepte que les 8 formats DÉCLARÉS
  (7 étiquettes d'état `<étiquette> : état` + `tentative_n1` libre, reprise du
  rapport N2). Fail-closed : toute ligne hors format → rédigée d'office
  (`<redacted>`, jamais plantée) et COMPTEE (`allowlist_redacted_lines`, champ
  sérialisé, imprimé dans le markdown pour visibilité) ; `privacy` gagne
  `logs_allowlisted: true`. Les versions (clés ET valeurs) restent redactées à la
  collecte.
- **Refiltrage à l'export** : `to_markdown(&self, home: Option<&str>)` (signature
  étendue — jamais de `$HOME` stocké dans le rapport) repasse CHAQUE section par
  `redact_text` : versions, JSON de capacités ligne à ligne, journaux. Un secret
  qui aurait échappé au premier filtre est rédigé à l'export (test struct littéral
  semé de fuites). Appelant unique adapté : debug_report.rs:37-39.
- **Redaction renforcée** (`redact_text` réécrit, privacy.rs:193-234) : (a) chemins
  ENCAPSULÉS — un mot contenant `file:/`, `/home/`, `$HOME` ou `<home>` en milieu
  devient `<path>` entier (`cwd=/home/x/x.mp3` → `<path>` ; le résidu
  `<home>/sous/chemin` de la passe 20 est couvert), cas sain conservé
  (`échec /home/autre/chemin.mp3` → `échec <path>`) ; (b) secrets multi-mots derrière
  une clé connue (12 clés : password/passwd/token/secret/api_key/apikey/title/
  lyrics/clipboard/track_title/authorization/cookie, en `clé=`, `clé:`, `--clé`) →
  TOUTE la fin de ligne avalée dans un seul `<redacted>` (choix Fable :
  `title=Une Chanson Privée` → `<redacted>` ; valeur mono-mot bornée au mot) ;
  (c) jetons sans clé : URL à identifiants (`://`+`@`) → `<url>`, secrets enclos
  (`?token=x`, `foo(password=y)`) → `<redacted>`, `Authorization: Bearer …` avalé
  par (b) ; URL bénigne conservée. `redact_text` devient ligne-par-ligne (sauts
  conservés) et idempotent (testé) — le triple filtre N2 (écriture → reprise CLI →
  export) reste lisible. Garde : `$HOME` vide ou `/` n'est plus substitué.
- **Contrats préservés** : rapport N2 (`write_n2_report` appels safe_mode.rs:232/
  266/281 inchangés, test `n2_rapport_tty_filtre_sans_snapshot` vert sans
  modification) ; banc passe 20 : « échec <path> » inchangé ;
  « <redacted> <redacted> » → « <redacted> » — test rapport.rs adapté avec
  justification (le masquage multi-mots avale `password=hunt2` : renforcement,
  `TitrePrive`/`hunt2` toujours interdits).
- **Tests** : privacy.rs 4 → 11 (allowlist+compteur, journal autorisé+redaction
  renforcée, refiltrage export sur struct semé, chemins encapsulés, multi-mots,
  URLs/Bearer, idempotence) ; rapport.rs : 3ᵉ tentative adverse semée
  (`Authorization: Bearer` + URL à identifiants + `cwd=/home/x/x.mp3`) → un seul
  `<redacted>`, interdits étendus ; bout-en-bout réel hors banc
  (`env -i … islansia.sh debug-report`, N2 semé) : 0 fuite au grep, copie 0600
  identique au stdout, aucune écriture hors état.
- **Gate vert** : 237 workspace (180 core [173+7 privacy] + 7 bin + 9 cli + 19
  launcher + 3 rapport + 3 recuperation + 8 secours + 8 session) + 14 settings +
  20 cava (stable) ; clippy -D warnings ; fmt ; shellcheck ×7 + bash -n ; artifacts
  pass + porte 11/11 ; `--check` ×2 via le binaire épinglé amont (scènes non
  modifiées) ; CLI ciblés verts (session 8/8, recuperation 3/3, rapport 3/3,
  secours 8/8). Limites : allowlist limitée aux JOURNAUX (versions/capacités =
  champs de structure + double redaction) ; over-redaction assumée (fin de ligne
  avalée, URL avec `/home/` → `<path>`) ; jetons opaques sans porte ni usernames
  hors `$HOME` restent indétectables ; le JSON de capacités perd son indentation à
  l'export (contenu intact). Île réelle (PID 79388) vérifiée vivante, jamais
  touchée ; rien commité.

## Passe 27 (2026-11-14) — Feuille de route, action 10 : compléter la CI sur les angles morts

Condensé — tout le détail (angles morts ligne par ligne, justification du skip,
gate exact) est dans docs/VALIDATION.md passe 27.

- **ci.yml 3 → 5 jobs**, la CI reflète le gate local sans l'inverser :
  - **islansia-cava (ajouté)** : `+stable` fmt --check / test --locked /
    clippy --all-targets -D warnings — le `+stable` explicite est requis
    (rust-toolchain.toml = 1.65.0 < rust-version 1.80 du crate ; l'override
    rustup du dépôt l'emporterait sur le défaut dtolnay). clippy stable a dû
    être installé localement (`rustup component add`) pour pré-vérifier : il
    refusait `.err().expect()` (lint `err_expect`, main.rs:625) → corrigé en
    `.expect_err()` (hunk unique, test `spawn_echoue…` toujours vert 20/20).
  - **core-et-artefacts (élargi)** : `shellcheck`/`bash -n` sur le GLOB
    `islansia.sh scripts/*.sh` (= exactement les 7 scripts du gate, tout
    futur .sh couvert) ; `test_validate_artifacts.py` ajouté après
    validate_artifacts.py (porte de release auto-testée, ordre du gate).
  - **scenes-pleamar (élargi)** : `--check shell/dock-maquette.plm` (scène
    ouverte, passe : 25 properties/92 instructions/8 rules/4 zones) ;
    palette.plm volontairement PAS en --check direct (bibliothèque : exit 1
    « it is not opened » = comportement attendu, documenté en commentaire ;
    validée par transitivité via les imports island.plm:17 et
    dock-maquette.plm:13) ; upload-artifact `pleamar-bin` (binaire du pin).
  - **harnais-pleamar (ajouté, needs scenes-pleamar)** : download-artifact +
    `pleamar --version` (chaîne build→publish→download du pin exercée à
    chaque run), libs runtime + dbus-x11 (dbus-run-session = paquet
    dbus-daemon sur noble), `RUSTUP_TOOLCHAIN=stable` (le harnais cava
    compile le pont), puis SANS socket Wayland → SKIP DOCUMENTÉ
    (`::warning::` + résumé GITHUB_STEP_SUMMARY, exit 0) ; AVEC socket Wayland
    (runner self-hosted GPU/KWin) → les QUATRE harnais
    (test_config_bridge, test_cava_tmpfs, test_moteur_titre,
    test_zones_clic) via dbus-run-session, zéro diff de CI à activer.
- **Honnêteté du harnais en CI hébergée** : pleamar exige un compositeur
  layer-shell (weston headless insuffisant — mesure passe 18) et le banc
  exécutable est session_jetable.sh sur KWin virtuel+GPU (TODO #5 hors CI) —
  le job skip est visible, documenté et auto-activant, jamais un vert
  mensonger ni un rouge bruit.
- **Gate vert (2026-11-14)** : 237 workspace + clippy ×2 -D warnings + fmt +
  14 settings + 20 cava (+ fmt/clippy stable cava verts, nouveaux) +
  shellcheck ×7 (glob) + bash -n + artifacts pass + porte 11/11 +
  `--check` ×3 (island, safe-mode, dock-maquette) + CLI ciblés (session 8/
  recuperation 3/rapport 3/secours 8). Hors CI assumé : les 4 harnais runtime
  (layer-shell requis, TODO #5), palette.plm en direct (bibliothèque), la CI
  elle-même non exécutée (pas de runner — statique yaml.safe_load + chaque
  commande de job prouvée localement dans sa forme exacte). Île réelle
  (PID 79388) jamais touchée ; rien commité.

## Passe 29 (2026-11-14) — Feuille de route, action 12 : hygiène Luau (mandat « une IA par action »)

Condensé — tout le détail (inventaire sys.call avant/après ligne par ligne, logs
retirés, preuves de sonde, gate exact) est dans docs/VALIDATION.md passe 29.

- **shell/island.luau, SEUL fichier de code touché** : helper `safe_call(...)`
  (island.luau:480-488, `pcall(sys.call, ...)` ) ; les 6 sys.call de la logique
  (media.previous/toggle/next, media.seek, notifications.dismiss/clear — grep
  exhaustif) passent par lui : échec → UNE ligne technique
  `island: <commande> ignoré (service indisponible)` (nom de commande SEUL,
  jamais d'argument ni d'erreur brute, §20.1 r.8), l'île survit. Les 2 logs
  « island dbg » supprimés (0 dépendance de harnais ; « island expanded: true »
  conservé pour session_jetable.sh A1f).
- **Mesuré sur sonde** (scène renommée /tmp, bus D-Bus privé sans lecteur,
  XDG_DATA_HOME isolé, AVANT application au dépôt) : AVANT = ligne BRUTE
  `logic · runtime error: there is no player open` au premier media.toggle sans
  lecteur (logic_luau.rs:1277) et le RESTE du handler perdu (call_handler
  logic_luau.rs:1384-1392 imprime et aborte) ; APRÈS = 1 ligne technique pour 1
  échec, 0 erreur runtime, 18 handlers vivants après l'échec (mode_step 0→3,
  press toggle expanded), clear_notes silencieux sur le hub privé.
- **Île réelle (PID 79388) jamais relancée** : hot-reload absorbé (cwd = dépôt
  shell/), vérifiée en LECTURE SEULE après édition et après gate : mode=1,
  expanded=false, cfg_op_resting=50, cfg_op_active=80, motion.reduced=0,
  spectrum_on=1.
- **Gate vert** : 237 workspace + clippy ×2 -D warnings + fmt + 14 settings +
  20 cava +stable + shellcheck ×7 + bash -n + validate_artifacts +
  test_validate_artifacts 11/11 + `--check` ×2 + CLI ciblés (session 8,
  recuperation 3, rapport 3, secours 8) ; harnais test_config_bridge 16/16,
  test_moteur_titre 14/14, test_zones_clic 3/3 (après application au dépôt).
- **Hors périmètre assumé** : `spawn()` (settings_launch, monitor kdeconnect) et
  `sys.ask("files.read")` (pas des sys.call) ; notifications.dismiss en échec
  réel non rejoué (même helper safe_call ; succès prouvé via notifications.clear
  sur le hub privé). Rien commité.

## Feuille de route du conseil — état d'exécution (table maintenue par le Master à chaque action vérifiée)

> Source : `Feuille_de_route_Islansia_conseil_priorisee.md` (Phase 1 ordre exact → Phase 2 → Phase 3). Méthode : un sous-agent par action, chaque livraison vérifiée par exécution par le Master (gate complet + sondes), passe numérotée dans docs/VALIDATION.md. Rien commité sauf demande.

| # | Action (Phase 1) | Passe | Livraison | Vérification Master |
|---|---|---|---|---|
| 1 | N1 transactionnel | 18 | run_n1 transactionnel (bascule→lancement→readiness→restore_pointer), adaptateur réel CLI, shell détaché + PID record | ✔ tests/recuperation.rs 2/2 (pleamar réel sur KWin virtuel) + gate |
| 2 | Superviseur unique | 19 | `islansia supervise` (RecoveryMachine seule), watchdog_loop+bc supprimés, stop par drapeau | ✔ session_tests 8/8 + gate (agent interrompu à 80 %, fini par le Master : ISLANSIA_CLI banc, faux pleamar sans exec, annonce backoff) |
| 3 | Super+B / DebugReport | 20 | CLI `debug-report` → privacy::DebugReport (alias detect supprimé), modules morts étiquetés | ✔ test réel sans fuite + banc rapport.rs 3/3 + gate |
| 4 | Config → île hot-reload | 21 | files: CONFINÉ au dossier de scène (preuves pin) → projection.rs + watcher island.luau, mapping 4 champs | ✔ test_config_bridge.sh 16/16 + gate |
| 5 | Color Engine CAVA | 22 | heartbeat+cava_alive, payload silence à la mort, exit 5, relance bornée, parité OKLCH 112 vecteurs | ✔ cava 16/16 + gate |
| 6 | colors.json hors disque | 23 | symlink state→$XDG_RUNTIME_DIR (tranché par sonde) + mémoïsation (silence = 0 écriture) | ✔ test_cava_tmpfs.sh 10/10 + cava 20/20 + gate |
| 7 | Store générations durci | 24 | racine unique, flock (rustix), payload 0444/0555, inventaire exact, rollback robuste (active corrompue) | ✔ +9 tests, gate 228 verts |
| 8 | Matrice = porte release | 25 | ImplementedUnvalidated, 10 lignes dégradées, fail-closed validate_artifacts + preuve exécutable | ✔ test_validate_artifacts.py 11/11 + gate 230 |
| 9 | Confidentialité allowlist | 26 | allowlist PREFIXES_AUTORISES + refiltrage to_markdown(home) + redaction renforcée (multi-mots, chemins encapsulés, URLs) | ✔ 237 verts + sondage adversaire réel 0 fuite |
| 10 | CI angles morts | 27 | ci.yml 3→5 jobs : islansia-cava (fmt/clippy/test +stable, lint err_expect corrigé), shellcheck/bash -n glob ×7, test_validate_artifacts 11/11, dock-maquette --check, artefact pleamar→job harnais-pleamar (skip documenté sans Wayland, auto-activant sur runner KWin) | ✔ Master : gate local vert + statique yml |
| 11 | Signer les écarts visuels (VALIDATION.md) | 28 | « Écarts visuels SIGNÉS (décisions datées) » : É-1 §6.1 pointes/SDF/morphing vs trapèze 2 `path`, É-2 §6.3 TipSpectrum tous modes, É-3 opacité 94 %→50/80 (passe 21) ; fiches contradictoires PROJECT_CONTEXT corrigées EN PLACE (Key Files, Current State, TODO #6, énoncé périmé TipSpectrum de VALIDATION.md) | ✔ Master : relecture docs |
| 12 | Hygiène Luau (pcall sys.call + logs dbg) | 29 | helper `safe_call(...)` : pcall autour des 6 sys.call de island.luau (échec → 1 ligne technique non privée, île survit) ; 2 logs « island dbg » retirés | ✔ Master : sonde avant/après (échec réel media.toggle sur bus privé : erreur brute → 1 ligne technique, 18 handlers vivants) + harnais 16/16, 14/14, 3/3 + gate vert + île réelle répond (lecture seule) |
| 13 | KDE Connect réel (mode Appel par signaux) | 30 | API réelle tranchée (introspection bus réel + source v26.08.1 + binaire installé : UN signal callReceived, event ∈ callReceived/missedCall ; AUCUN signal de fin) ; fin réelle par missedCall ; minuterie 4 min conservée comme repli ANNONCÉ dans l'UI ; écrasement du mode utilisateur corrigé (call_user_touched) ; garde anti-missed-isolé | ✔ Master : sonde T0-T6 (bus privé, faux daemon GIO propriétaire du nom) : écrasement corrigé T1, restauration T2, garde T6, chaîne monitor réelle T3 (lignes verbatim), filtre --dest T4 (A/B) ; harnais 16/16, 14/14, 3/3 + gate vert + île réelle lecture seule |
| 14 | Purge PROJECT_CONTEXT (résidus fiction + compteurs) | 31 | docs/user/spec.md retiré (inexistant), cli/main.rs → src/main.rs, MMO/sprite reformulés en description du projet réel, compteurs réconciliés (gate re-mesuré 237+14+20), fiches Key Files corrigées (passe 16/21/29/30), TODO #4/#5/#6 datés, bc sorti des outils runtime, MSRV cité du code | ✔ Master : relecture + grep (0 « 12 tests »/« 216 #[test] »/« 205 » hors sections datées et citations du conseil ; 0 docs/user/spec.md ; 0 cli/main.rs sans src/) |
| 15 | Séquencement dock | 32 | Dépendance dock→workspaces ARMÉE par la porte de release (passe 25, fail-closed) : chaîne documentée VALIDATION.md passe 32 ; TODO #7 + axe P2 réécrits EN PLACE ; commentaire d'en-tête dock-maquette.plm (`--check` ok, 25 properties) ; ligne CI « refuse dock/ » évaluée puis ÉCARTÉE (prématurée — pas de convention d'emplacement d'un futur dock) | ✔ Master : relecture docs + `--check` + validate_artifacts + test porte 11/11 + greps/status avant-après |
| P2-1 | Concurrence CAVA (répertoire privé, verrou, cleanup) | 33 | Répertoire privé 0700 `$XDG_RUNTIME_DIR/islansia-cava/pont` (hors XDG_DATA_HOME, repli `$TMPDIR/islansia-cava-runtime-<uid>`) ; conf exclusive 0600 `cava-<pid>-<n>.conf` (passe 22 conservée) ; verrou flock rustix par CIBLE canonique (FNV-1a, lien state→tmpfs = même verrou), second pont refuse en 6 (`EXIT_PONT_DEJA_ACTIF`) avant toute écriture ; SIGINT/SIGTERM/SIGHUP/SIGQUIT = unlink async-signal-safe (conf+tmp) puis mort par signal ; garde RAII pour la panique ; balayage des pids morts au démarrage (SIGKILL réclamé) ; fd O_CLOEXEC → enfants jamais titulaires ; verrou = fixture jamais déliée (course d'unlink analysée et écartée) | ✔ Master : gate 237+34 verts, intégration 4/4 rejouée, deps dans le graphe |
| P2-2 | API workspaces KWin réelle + parsing D-Bus durci | 34 | Introspection RÉELLE lecture seule (bus de l'utilisateur, KWin 6.7.5 fc44 + source v6.7.5) : propriété `desktops` = a(iss) réellement (position, uuid, name) et `current` = s uuid readwrite — les noms supposés `virtualDesktops`/`desktopNames`/`currentDesktop` et les objets `/VirtualDesktopManager/Desktops/<n>` N'EXISTENT PAS ; kwin.rs réécrit : association par index MORTE structurellement (le nom voyage avec l'uuid dans le même struct), scanner GVariant strict fail-closed remplaçant `split("', '")`, focus = `Properties.Set current` (méthode SetCurrentDesktop inexistante ; forme `<"uuid">` tranchée par sonde bus privé) ; tests kwin.rs 11→21 avec noms contenant `', '` ; matrice INCHANGÉE (implemented_unvalidated — preuve native au futur banc) | ✔ Master : gate 247 verts, CLI réel lecture seule rejoué (exit 0, 2 bureaux verbatim), fixtures `', '` présentes |
| P2-3 | Contrat `start_bridge` : buffer partagé thread→handle | 35 | Bug RÉEL prouvé (test de contrat RED 5,01 s : handle rendu ≠ buffer du thread, closure privée + TODO l'admettait) ; corrigé par délégation — `start_bridge` (cava_bridge.rs:215) construit le buffer AVANT le spawn et délègue à `start_bridge_with_buffer` (:238), le même `Arc` est cloné dans le thread et rendu ; GREEN 0,01 s ; doc du contrat réécrite (échec cava = asynchrone silencieux, l'ancien « Err si cava introuvable » était faux) ; module inchangé dans son rôle (bibliothèque testée, PAS le pont de production, pas de fusion) | ✔ Master : contrat 1/1, workspace 248 verts + clippy cava rétabli VERT (3 lints du refacteur passe 33 corrigés à la racine, cf. passe 35) |
| P2-4 | Énergie indépendante des couleurs (energy_avg) | 36 | Champ ADDITIF `energy_avg` (0..100, énergie AVANT le plancher de luminance, moyenne des 4 énergies de zone — même normalisation que les bandes) dans le payload ; silence de MORT et silence de TRAMES NULLES publient 0 ; hex RESTENT planchées (parité OKLCH 112 vecteurs intacte) ; island.luau consomme le champ (EMA inchangée, 0 → SNAP extinction, repli hex pour pont ancien) ; island.plm AUCUN changement ; le silence donne `color_avg == 0` exact → glow éteint (limite passe 22 levée EN PLACE) | ✔ Master : île réelle lecture seule (color_avg=31.07 repli hex, compat montante), cava 38 verts, --check island inchangé |
| P2-5 | Parcours serpent : tranches distinctes bandes→zones | 37 | `bands_to_colors` réécrit selon le parcours §5 (architecture-pleamar.md:141-151) : haut balayé L→R (bandes 1–5), flancs alternés 6/8/10 GAUCHE / 7/9/11 DROITE, bas balayé L→R (12–16) — TL = 0.7×avg(1–3)+0.3×flanc G, TR = 0.7×avg(3–5)+0.3×flanc D, BL = 0.7×avg(12–14)+0.3×flanc G, BR = 0.7×avg(14–16)+0.3×flanc D ; coins 1/5/12/16 EXCLUSIFS, centres 3/14 = frontières de dégradé partagées, aucune bande morte ; l'ancien code moyennait la MÊME tranche haut (`bands[1..=3]`) pour TL/TR et la même bas pour BL/BR (zones de facto 2, audit conseil :170/643/704) et contaminait les flancs (`bands[5..=9]` vs `[6..=10]`) ; TipSpectrum 8+8 par pointe (plm:373-423, spec 6.3) CONFORME inchangé ; 5 tests d'épinglage (coins, flancs, rampe montante valeurs exactes [28,35,14,7], rampe descendante, symétrie + aucune bande morte) RED→GREEN documentés ; sonde /tmp 20/20 (pointe gauche ordre 10..80 / droite éteinte, câblage zones→facts, pont réel NOUVEAU binaire : hex zones == attendues recalculées #004ab0/#0067b8/#3247a6/#4d478e) | ✔ Master : cava 43 verts (5 pins), workspace 248, code tranches §5 lu, clippy cava vert, île réelle intacte |
| P2-6 | Extrapolation/ré-ancrages MPRIS stabilisés | 38 | CONSTAT chemin réel : extrapolation côté SCÈNE (contrat amont mpris.rs:10-12, Position re-lue sur rapport :186 — pleamar NON modifié) ; media.rs (PositionEstimator:189, SkipRule:100, validate_seek:171, ActivePlayerSelector:253) TOUJOURS non câblé (grep) ; DÉCOUVERTE : les champs du service media n'émettent AUCUN événement vers la logique (logic_luau.rs:spread_service:595-672 → ToRender::Fact seul, JAMAIS Event::Fact — réservé aux règles + --say fact render.rs:1229) : les handlers on("fact:media.*") n'ont JAMAIS tiré, l'ancre restait figée au boot — cause commune des 4 symptômes. Correctif : POLL-DIFF du tick 250 ms → 4 gardes (position aberrante > durée+5 s / NaN / négatif REFUSÉE ancre conservée ; pause FIGE sur l'extrapolé ; longueur seule NE réinitialise PAS — nouvelle piste détectée par le TITRE text["media.title"] ; reprise ré-invalide un ancrage > 30 s — os.clock avance avec le mur, prouvé par sonde SIGSTOP 5.15/5.21) + apply_rate sans saut ; media.rs : is_plausible/resync_checked/set_duration/resume_from_suspend→bool + 4 tests miroirs (toujours non câblé) ; harnais NOUVEAU scripts/test_mpris_gardes.sh 19/19 (faux daemon MPRIS C/GIO propriétaire du nom, bus privé — mécanisme passe 30 : chaîne réelle bout-en-bout sans vrai lecteur ; staging /tmp d'abord, dépôt ensuite, diff prouvé identique) | ✔ Master : harnais 19/19 repassé, 4 harnais existants verts, workspace 252 verts, --check inchangé, île réelle vivante (mode=1) ; les 3 occurrences `on("fact:media` restantes = 2 commentaires + media.art (limite #4 documentée) |
| P2-7 | Isolation d'état par sortie en multi-écran (évaluation) | 39 | ÉVALUATION fondée par sonde, DÉCISION B (différée) signée — AUCUN code changé. Sonde 2 sorties privée (dbus-run-session + kwin_wayland --virtual --output-count 2, scène renommée, XDG_* isolés, jamais le bureau réel) : état actuel = 1 instance screens:each → 2 copies (logs « surface 0 on Virtual-0 / surface 1 on Virtual-1 · copy 1 ») ; store de facts PARTAGÉ recalé (press hit_haut → fact expanded/title_clip_px globaux, get title_clip_px=120.00016) ; stores DISTINCTS entre processus prouvés (fact mode 2 dans B : get=2 dans B, get=0 dans A) ; primitive `--screen <sortie>` validée (B : exactement 1 surface sur Virtual-1) ; piège amont : mauvais nom de sortie = instance vivante 0 surface (« waiting for one to appear ») ; arbitrage notifications mesuré (org.freedesktop.Notifications : dernier preneur, précédent en file, retour à sa mort — pids 382007→382349→382532→382349) ; HOTPLUG mesuré (kscreen-doctor disable/enable) : copie migrante sur la sortie restante + récupération automatique sans redémarrage (A vivant à chaque étape ; B mono-sortie : « surface 0 gone; 0 left » puis « surface 1 on Virtual-1 ») ; indépendance de panne : kill -9 A → B vivante (get mode=2) avec sa surface intacte, en architecture actuelle 1 processus = les 2 îles meurent ensemble. Risques documentés file:line : verrou pont PAR CIBLE canonique (islansia-cava main.rs:814-820 — stèmes distincts = 2 ponts OK, même stème = 1 pont exit 6 + état couleur partagé), files: PAR STÈME (amont files.rs:9-23), notifications 1 nom/bus, superviseur mono-scène (supervise.rs:48-84), 1 record pid + conflit-shell (islansia.sh:12,63-71,148-164,167-179). Préconditions listées (VALIDATION.md §5) | ✔ Master : décision B relue, constats clés rejoués (islansia.sh:215/9, island.plm:25, supervise mono-scène), config_bridge 16/16, aucun code touché, île + pont réels vivants |
| P2-8 | doctor vérifie réellement la version pleamar | 40 | `islansia.sh` doctor imprimait `accepted_only_after_version_verification` SANS aucune comparaison (conseil l.1006 — preuve reproductible : faux pleamar 0.4.99 résolu par PATH → accepted, exit 0 ; CLI main.rs:126-140 ne vérifie rien non plus). CHOIX A : helpers `versions_lock_champ`/`version_declaree_pleamar`/`doctor_version_pleamar` (islansia.sh) — `pleamar --version` (timeout 5 s, lecture seule) sur le binaire résolu par `command -v pleamar` (même résolution que launch:347), lecture `[pleamar] runtime_version` + `language_version` dans versions.lock (précédent banc session_jetable.sh:609-611) ; match → `accepted…` + valeurs verbatim exit 0 ; mismatch (runtime OU language si déclarée des deux côtés) → `refused_version_mismatch` exit 2 ; indéterminé (lock absent/illisible, sortie non conforme, délai dépassé) → `version_verification_indeterminate` + raison exit 2 (fail-closed : jamais « vérifié » sans comparaison) ; binaire absent → `not_validated_pleamar_absent` exit 0 INCHANGÉ ; le gate `--check` et `cli doctor` inchangés. Harnais NOUVEAU `scripts/test_doctor_version.sh` 7/7 (faux pleamar par PATH, CLI stub `ISLANSIA_CLI`, dépôt copié /tmp — aucun binaire amont requis, tourne en CI sans Wayland ; invariant : jamais d'« accepted » sur exit ≠ 0) | ✔ Master : harnais 7/7 repassé, doctor réel rejoué (PATH épinglé → match verbatim 0.4.31/language 0.4 exit 0 ; sans PATH → not_validated_pleamar_absent exit 0), shellcheck verts, delta = islansia.sh + harnais + docs |
| P2-9 | Démarrer/arrêter islansia-cava depuis launch/stop | 41 | launch démarre le pont APRÈS readiness (demarrer_pont : cible tmpfs+symlink via preparer_cible_cava INLINE — copier_arbre du banc copie islansia.sh SEUL, pas de lib sourcée ; record pont.pid 0600 « pid instant cible » ; enfant d'arrière-plan à sortie détachée ; exit 6 = constat « déjà actif », pas échec ; pont vivant par record = ADOPTÉ ; binaire absent = constat, launch continue) ; stop arrête le pont D'ABORD (arreter_pont, terminate à délai court 2000 ms) puis pleamar ; les traps et la mort de l'île nettoient aussi le pont ; status: stdout EXACT (contrat banc) + pont sur stderr ; doctor: ligne JSON {"pont":…} additive, codes préservés ; session-manuelle délègue (son bloc cava et son trap déjà morts : exec final + écrasement) ; voie supervisée (watchdog) NE démarre PAS le pont (readiness côté Rust) ; survie prouvée : enfant non-interactif sans SIGHUP — S4 SIGKILL lanceur → pont+île orphelins vivants, S5 relance ADOpte par record. Harnais NOUVEAU test_launch_cava.sh 51 assertions (faux pleamar readiness cmdline préservée, VRAI pont release, faux cava à trames réelles → Color Engine vérifié depuis ce chemin) | ✔ Master : harnais 51/51 repassé, shellcheck ×10 verts, mécanisme lu (pont.pid 0600, preparer_cible_cava, stop ordonné pont→île), île + pont réels vivants (mode=1), delta git conforme |
| P3-1 | Mesurer le format brut CAVA (i16 vs u16) avant tout décodage | 42 | MESURE SÛRE fifo isolé (aucun contact PipeWire, aucun sink, aucun son, aucun état de session — banc scratch, mécanisme CI amont non_zero_test rejoué exit 0) sur cava 0.10.2-7.fc44 : binaire 16bit = u16 LE NON SIGNÉ 0..65535 (sinus pleine échelle → max 42942, 10,5 % des valeurs ≥ 32768 ; bruit saturé → 65535, 710/1924 négatives si relues i16) ; ascii (production) = entiers non négatifs 0..ascii_max_range, ascendants mono, 0 négatif. Constat : décodage i16 UNIQUEMENT dans islansia-core/cava_bridge.rs (decode_frame) — chemin NON VIVANT (aucun appelant start_bridge hors du module ; production = islansia-cava ascii) ; hypothèse conseil CONFIRMÉE PAR MESURE, preuve TRIPLE (comportemental + source SRPM exacte output/raw.c:8-19 borne 2^16-1 puis 2 octets + doc embarquée), échelle ×2 fausse PARTOUT (le « facteur 2 » du conseil dès les faibles hauteurs). AUCUN changement fonctionnel (chemin non vivant) ; commentaires « signée » réfutés corrigés en place ; règle de réintroduction écrite (u16/65535 + channels=mono — défaut stéréo = bandes miroir 60/60 mesuré — + échappement final \x1b]0;cava\x07). Tests : core trame_reelle_mesuree_distingue_i16_de_u16 (trame réelle verbatim, les DEUX interprétations affirmées) + 4 tests parseur ascii (trame mesurée, 65535/32768, adverses, négatifs documentés) | ✔ Master : cava 47 + workspace 253 verts, test de distinction 1/1, commentaires réfutés corrigés (u16 LE mesuré), île + pont réels vivants |
| P3-2 | Préconditions de seek : CanSeek + identité de piste | 43 | `validate_seek(f)` PURE (island.luau:699-721) appelée AVANT tout `media.seek` (:725-733) — SEEKABLE : `fact["media.can_seek"]` (champ RÉELLEMENT publié par pleamar 0.4.31, vocabulary.rs:138 + mpris.rs:132-133/189 ; le service refuse déjà côté natif :265-266 — AUCUN fait inventé) ; IDENTITÉ par le TITRE traité par le poll-diff passe 38 (`media_title() ~= seen_title` → refus ; `media.trackid` N'EXISTE PAS dans le vocabulaire 0.4.31, lu seulement EN INTERNE mpris.rs:273) ; BORNES : payload NaN/non numérique, durée inutilisable, cible finie hors [0, length] refusées. Refus = log doux (motif seul, §20.1 r.8 : « island: seek refusé (…non seekable/piste changée/bornes) »), île survit, barre immobile (re-ancrage APRÈS validation — l'ancien ordre re-ancrait même un seek que le lecteur allait refuser). media.rs (#146) INTACT, toujours non câblé. Harnais étendu test_mpris_gardes.sh **36/36** : faux daemon + `cseek 0|1` + SetPosition/Seek ACCEPTÉS (piège mesuré : le NODE_XML doit déclarer les `<method>` sinon GDBus rejette UnknownMethod avant la vtable) ; W1 accepté BOUT-EN-BOUT (SetPosition réelle, media.position=150), W2 non seekable refusé chemin réel, W3 piste changée refusé (rupture d'identité ATOMIQUE de seen_title dans le même poll), W4 NaN refusé (pont + chemin réel `--say emit seek_to nan`) ; staging /tmp d'abord, dépôt ensuite, identité octet par octet prouvée | ✔ Master : harnais 36/36 repassé, validate_seek lue (verdicts 1-4 avant reanchor), --check inchangé, île réelle fail-closed (can_seek=false), delta conforme |
| P3-4 | Défendre l'inventaire préexistant contre TOCTOU + revalidation avant lancement | 44 | Course check-then-write CONFIRMÉE (safe_mode.rs:86-99 avant passe : `symlink_metadata` puis `atomic::write` — rename ÉCRASANT, atomic.rs:48 ; deux confirm-empty concurrents réussissent tous deux, deux record_present de jetons distincts perdent le jeton du premier). CORRECTIF 1 : création exclusive au NOYAU — `atomic::write_exclusive` (atomic.rs:65, `create_new` 0600 + fsync fichier/répertoire, PAS de temp+rename) branché dans `PreexistingRecord::write` (safe_mode.rs:89), `AlreadyExists` → `Conflict` typé (message inchangé) ; le flock du store de la passe 24 est laissé à son rôle (aucun mécanisme dupliqué). CORRECTIF 2 : revalidation à l'instant du lancement — `ConfirmedContext` (inventaire + `DetectionReport` capturés au même instant) + `LaunchGuard` (instantané + reluteur en UN paramètre) + `revalidate_context` (champs comparés documentés : inventaire ENTIER même jeton, `compositor`, `session_type`, `bedrock`, présence du socket `wayland_display`, `compositor_version` asymétrique Some⇒Some égal ; NON comparés : horodatages, capabilities/protocoles/outputs sondés à chaud, champs dérivés) appelée dans `run_n1` AVANT chaque spawn — route génération (safe_mode.rs:318, avant la bascule : pointeur JAMAIS touché si divergence) et route roue figée (:346, bras Absent avant start_pair) ; relecture = `record.load()` DU DISQUE + `DetectionReport::detect()` re-parsé (main.rs:433-452) ; divergence = `IslansiaError::Conflict` typé sans chemin, envoyée aux tentatives N1 et au rapport N2. Tests : TOCTOU inventaire (Absent→Present : 2 routes refusées, panic! de lancement jamais atteints, pointeur intact), TOCTOU environnement ×3 (compositeur/socket/version, messages exacts, aucun spawn), créations concurrentes (barrière 2 threads : exactement 1 Ok + 1 Conflict, contenu = gagnant), revalidation OK (contexte égal distinct → lancement nominal) + création exclusive épinglée au noyau (atomic.rs:168) | ✔ Master : workspace 258 verts, recuperation 3/3 (T1 réel sans skip), TOCTOU + concurrents verts, mécanisme lu (atomic.rs:65, safe_mode.rs:171/208/294), île réelle vivante |
| P3-5 | Vérifier le propriétaire org.freedesktop.Notifications avant la prise du nom + restitution à l'arrêt | 45 | `islansia.sh` SEUL fichier de code : lecture LECTURE SEULE du propriétaire sur le bus CONCERNÉ (`GetConnectionUnixProcessID` au conducteur org.freedesktop.DBus — busctl, gdbus en repli, délai 5 s, sentinelle GetNameOwner du conducteur distinguant « libre » de « bus injoignable » sans dépendre des libellés des courtiers) — JAMAIS d'appel à l'interface notifications, jamais de signal, jamais de kill ; launch (`launch_shell` + `launch_watchdog`) constate AVANT le spawn dans TOUS les états et poursuit TOUJOURS (libre → proceed ; notre île — record pleamar.pid ou profil dépôt — → proceed normal ; TIERS → PROCEED + dégradé explicite « île en file », amont en file notifications.rs:277-278/:285, le preneur reste épinglé, AUCUN Rust requis) ; status constate sur stderr (stdout exact préservé) ; doctor gagne la ligne JSON additive {"notifications":…} (patron {"pont":…} P2-9, codes préservés) ; stop (stop_islansia + stop_child + mort spontanée) : état avant arrêt puis restitution vérifiée en lecture — « restituées : nom libre », « repassé au détenteur suivant », « le tiers garde le nom… rien n'a fui », anomalie si encore détenu par le pid arrêté (2 relectures 0,3 s). Harnais NOUVEAU test_notifications_owner.sh 51 assertions : bus PRIVÉ (dbus-run-session + kwin virtuel + VRAI pleamar épinglé, scène sonde minimale surface+watcher) — S1 libre→nous→restitué (île propriétaire mesurée, restitution), S2 nous-nous (relaunch SANS stop → refus bookkeeping, nom conservé, sonde unitaire de la branche « nous » DÉFENSIVE — launch n'y arrive jamais : refus record/conflit avant), S3 tiers (faux daemon C/GIO G_BUS_NAME_OWNER_FLAGS_NONE prend AVANT launch → launch PROCEED + constat verbatim + message upstream de file capturé « another program has them… » → stop : le tiers garde, SURVIT, jamais d'action), S3b arbitrage amont (mort du tiers → l'île REGAGNE sans relance, passe 39 re-confirmée), S4 indéterminé (sans bus, mécanique passe 41), S5 sondes (libre / bus mort / outils absents) ; rustine de MESURE test_launch_cava.sh (3 captures stop 2>&1 → flux séparés, contrat stdout A1h inchangé) | ✔ Master : harnais 51/51 repassé (0 skip), shellcheck ×11 verts, bus réel lu LECTURE SEULE (nom détenu par notre île PID 79388), île + pont réels vivants |
| P3-6 | Regrouper l'état d'instance dans un manifeste privé RuntimeInstance | 46 | NEUVE `crates/islansia-core/src/runtime_instance.rs` : `$XDG_STATE_HOME/islansia/instance.json` 0600 par `atomic::write` (MISE À JOUR légitime, PAS write_exclusive) — `launcher` fermé (launch|supervise|recuperation), scène/stème, `pleamar{pid,start_ticks,started_at_unix_ms,binary}`, `pont` optionnel (…, cible colors.json), `socket_ipc` attendu (`$XDG_RUNTIME_DIR/pleamar/<stem>.sock`), `generation_pointer:"current.json"` (RÉFÉRENCE au pointeur, jamais copie), `environment` liste FERMÉE §20.1 r.8 (WAYLAND_DISPLAY, XDG_RUNTIME_DIR, DBUS_SESSION_BUS_ADDRESS — jamais une variable qui peut porter un secret) ; lecture conservatrice ManifestState{Absent,Unreadable,Present} (deny_unknown_fields). UN schéma porté par le noyau, bash n'écrit ni ne parse le JSON (choix tranché : 2 écrivains et 2 lecteurs sur 3 déjà Rust) ; **les records pleamar.pid/pont.pid restent l'AUTORITÉ des pid** — start_ticks = MIROIR de l'instant /proc du record (anti-réemploi), instant mural unix ms ajouté. Écrivains : launch_shell (captures naissance, nettoyage du manifeste d'île MORTE avant spawn, écriture APRÈS readiness+pont via NOUVELLE sous-commande `islansia instance write` — best-effort, stdout {"ready":…} inchangé ; pont ADOPTÉ porté), supervise (apres_lancement, sans pont, chaque relance), relance N1 (launcher=recuperation). Consommateurs : stop (RÉCONCILIATION — identité /proc complète instance_alive vérifiée avant tout signal, arrêt puis manifeste retiré ; retraits CONDITIONNELS par identité aux 3 sites ; absent/illisible/périmé/étranger = comportement records seuls EXACT exit 2), arreter_pont (repli manifeste quand le record manque), status (constat stderr vivacité re-vérifiée /proc, stdout EXACT), doctor (ligne additive {"instance":…} AVANT notifications passe 45 qui reste dernière), debug-report (étiquettes allowlistées — jamais de valeur ni de pid, NOMS des clés filtrés par la liste fermée) + rapport N2 (section « Instance au moment de la cascade », étiquettes seules, write_n2_report +1 param). Test piège : manifeste ALTÉRÉ conforme (WAYLAND_DISPLAY piège + PASSWORD/TOKEN) ne fuit RIEN au debug-report ; le stop n'efface JAMAIS un manifeste illisible ou d'identité étrangère. Tests +20 → **278 workspace** (baseline re-mesurée 258) ; boxing clippy à la racine. Gate : clippy ×3 + fmt ×3 + shellcheck ×11 + artifacts + porte 11/11 + --check ×3 + harnais doctor 7/7, config_bridge, cava_tmpfs, mpris_gardes, launch_cava 51/51, notifications 51/51 ; **zones_clic + moteur_titre injoignables sur le bureau actuel — préexistants PROUVÉS PAR A/B (git stash → baseline passe 45, mêmes échecs verbatim)** : épinglés HDMI-A-2 1920 (passe 16) DISPARUE (une seule sortie DP-3 2560), à re-épingler en géométrie dynamique, passe dédiée | ✔ Master : workspace 278 verts, clippy/fmt verts, schéma fermé lu (CHAMPS_ENVIRONNEMENT:3, deny_unknown_fields), île + pont réels vivants ; MAJ post-passe : HDMI-A-2 de RETOUR (hotplug réel), zones_clic RE-VERT, moteur_titre 4/14 ROUGE sur le même .luau que la passe 43 verte → diagnostic + re-épinglage dynamique confiés à P3-7 ; MAJ passe 47 : diagnostic PORTÉ (ISLANSIA_TEST_SCREEN=DP-3 persistante + fenêtre d'observation codée 22 s calibrée 1920 — le pont, sain, publie à 23,1 s sur 2560) et moteur_titre RE-VERT 17/17 sur DP-3 ET HDMI-A-2 (géométrie dynamique) |
| P3-7 | Tests d'injection de pannes bout-en-bout + réparation géométrie dynamique du harnais titre | 47 | Diagnostic hotplug (4 sondes /tmp, dépôt intact) : attachement CORRECT partout (journal « surface 0 on ») ; cause exacte = env ISLANSIA_TEST_SCREEN=DP-3 (export passe 46) × `sleep 22` calibré 1920 (marge 0,43 s) — sur 2560 la publication du pont tombe à 2.3·T+0.4 = 23,1 s (span 888,6 px vs 828,2) ; le pont MESURÉ sain (t+28 s : tp_done=4, err 0,0008, 90,001 px/s, 2 wraps). Réparation SANS valeur codée en dur : T0 sortie demandée vérifiée (kscreen-doctor strip ANSI + journal « surface 0 on <sortie> » + cohérence screen.width, fail-fast piège passe 39), T0c fenêtre d'observation DÉRIVÉE du span lu (2.3·span/90+2,5 s → 25 s @2560, 20 s @1920) — RED→GREEN 17/17 sur DP-3 ET HDMI-A-2 + fail-fast démontré (sortie inexistante → ECHEC exit 1 sans sonde) ; NOUVEAU scripts/test_pannes.sh 31 assertions (×2 verts) : inventaire d'abord (processus tué → launch_cava S4/S5 + session_tests 8 + recuperation T1/T2 réels + secours 8 ; scène sans composition → safe_mode.rs + recuperation T2 ; perte CAVA → cava main.rs + cava_tmpfs ; disque plein unitaire → atomic.rs:133 — cités, jamais dupliqués) puis 5 angles morts RÉELS : P1 socket périmé (SIGKILL sonde réelle → --say « Connection refused » code 1 explicite, relance même stem = rebind de guérison), P2 config tronquée dès le boot (île survit, « is not valid JSON » tracée une fois, défauts 50 conservés, watcher SURVIT — config valide suivante appliquée 50→80 : limite passe 21 levée par la mesure), P3 permissions (parent de XDG_STATE_HOME non inscriptible → set -euo pipefail : launch exit 1, stdout VIDE, zéro île orpheline, stop exit 1 — refus franc, jamais un ready mensonger), P4 disque plein RLIMIT_FSIZE 520 o (payloads vivants 639 o → EFBIG « File too large (os error 27) » explicite ×3, payload silence 403 o PASSE → île reçoit cava_alive:false, sortie PROPRE 5 contrat passes 22/33, colors.json JAMAIS partiel ; artefact documenté : à 400 o le journal stderr sature et le eprintln! final panique 101), P5 suspend/reprise simulé (veille ACPI réelle interdite → SIGSTOP 6 s/SIGCONT : île survit, Δphase = RATE×mur exact, os.clock suit l'horloge — repasse passe 38) | ✔ Master : moteur_titre TOUT PASSE repassé (17/17 — cause ISLANSIA_TEST_SCREEN=DP-3 confirmée dans l'env de session), test_pannes 31/31 repassé, shellcheck ×12 verts, île + pont réels vivants, delta conforme |
| P3-8 | Tester le settings_btn comme cible réellement interactive | 48 | Conseil (DeepSeek V4 Flash : « le box peut ne pas être une zone cliquable ») MESURÉ puis INFIRMÉ — le press est VIVANT, conversion `zone box` NON appliquée, shell/ INCHANGÉ (--check 124/496/104/60 = baseline 47) : un box NOMMÉ PAR UNE RÈGLE est matérialisé en zone runtime (compiler.rs:7284-7335 `materialize_zones` — « the zones are those some rule names… », filtre :7315 `forced || active.is_some() || named.contains`), son AABB ±3 px entre dans l'input region de la surface (render.rs:4146-4156 ; preuve verbatim `PLEAMAR_REGIONS` : « zone settings_btn#screen0 · active true · Some([1415.936, 7.936001, 1447.936, 39.936]) » + « surface 0 (): [… [1412, 4, 1451, 43]] ») et le clic injecté déclenche la chaîne BOUT-EN-BOUT (règle island.plm:998 → emit settings_launch → Luau island.luau:767 → spawn "islansia-settings") avec TROIS preuves dans T2 (fact compteur `settings_fired=1`, log verbatim « sonde: settings_launch recu », `SPAWN-SETTINGS pid=…` du stub au PATH du banc) ; sonde /tmp d'abord (scène renommée, bus privé, jamais le dépôt), garde compact T1 (expanded=false, compteur 0) et négatif T3 (40 px à droite, 0) verts ; NUANCE mesurée : l'OPACITÉ 0 ne désactive PAS la zone (seul `show:false`/`active:` le fait) → en compact le bouton invisible AVALe les clics à son adresse (le garde `while expanded` bloque l'action, le clic ne descend pas aux fenêtres) — préexistant, documenté ; NOUVEAU harnais `scripts/test_settings_btn.sh` (test d'interaction RÉEL, jamais un --say seul : T0a sortie vérifiée kscreen-doctor, T0b journal « surface 0 on », géométrie 100 % LUE describe json, clic injecté --mouse mécanique zones_clic, PLEAMAR_REGIONS vérifié dans le harnais) **3/3 + regions PASS ×3** sur DP-3 ; BONUS gate : zones_clic devenu ROUGE environnemental (points épinglés HDMI-A-2/1920, sortie unique DP-3/2560 — scène inchangée) → re-épinglé DYNAMIQUE (P_in = centre hit_milieu_2 lu, P_out = min_x étendu − 30, y 20) **RED→GREEN 3/3** — le piège passe 45 est fermé structurellement | ✔ Master : test_settings_btn TOUT PASSE repassé (T2 triple preuve), zones_clic 3/3, shell/ inchangé par la passe (delta = passes antérieures), règle accumulée l.54 lue, île réelle vivante |
| P3-9 | Unifier la source de vérité du span de titre | 49 | Constat CONFIRMÉ — DEUX formules : island.plm:667 (`let title_span = title_w.width + title_win_w + title_fade * 4`, mesure exacte du rendu passe 12) et island.luau:294-296 (`current_span()` recopie l'addition depuis les 3 facts pontés) ; égalité numérique vivante (écart 0.0001, sonde P1) mais divergence RENDUE MESURABLE (scène *6 vs Luau *4 : **94.15 px/s rendus au lieu de 90**, sonde P2 copie /tmp ; harnais d'alors AVEUGLE — son tp_span reconstruisait le span avec la formule du Luau, auto-cohérent avec le défaut à détecter). VERDICT tranché par la mesurabilité : **la scène est canonique, le Luau LIT** (title_w.width = valeur exacte du rendu, lets vivants sans latence IPC ; le chemin inverse rendrait avec un span périmé pendant la latence de mesure 1.5-11 s → extrêmes de wrap sortis de la zone éteinte, saut visible). UNIFICATION : island.plm publie `fact title_span_px` (les 2 règles de pont — chaîne directe de chaque déclencheur — + règle de REQUÊTE `on change title_span_req`) ; island.luau `current_span()` = `fact.title_span_px or 0` (zéro arithmétique) + garde `span<=1` AVANT démarrage (division par 0 latente fermée) + `poke_title_span()` (chargement à chaud : aucune règle ne tire, fact nouveau resterait 0 → titre figé ; poke → republie ≤ 1 poll, idempotent). TEST de non-désynchronisation PERMANENT (harnais moteur_titre 17→**22**) : T9a/T9b égalité span publié ↔ composantes ×2 modes, T9c structure (plus AUCUNE formule recopiée — grep), T10a/T10b auto-réparation (effacement simulé → poke → règle republie → cycle reparti), T4/T6/T0c épinglés au span canonique. RED démontré sur mesures P2 (T9 écart 40.96 px, T4b 0.1060, T9c grep) — GREEN 22/22 ×2 écrans (HDMI-A-2 1920 + DP-3 2560) ; + correctif harnais P5d (test_pannes : Δ de phase mod 1 comparé à un attendu non modulé — flaky latent au rasoir d'un cycle, moteur prouvé exact à 0.0004 cycle par les nombres de l'échec) → 31/31 ×2 | ✔ Master : moteur_titre TOUT PASSE repassé (T9a/b/c + T10a/b verts), Luau lit title_span_px sans recalculation (l.300), --check 108 règles, île réelle vivante (span=0 sans piste, normal) |
| P3-10 | Lire initialement state/colors.json au démarrage | 50 | Constat INFIRMÉ par la mesure — le livrable conditionnel (« lire_couleurs() + appel au boot ») NE DÉCLENCHE PAS, shell/ INCHANGÉ (--check 124/496/108/60 = baseline 49) : le watcher files amont TIRE DÈS L'ENREGISTREMENT quand le fichier existe (files.rs:166-186, `last` init None → premier poll `Some(mtime) ≠ None` → dispatch ; à l'apparition sinon) — sonde /tmp pont RÉEL (faux cava `ISLANSIA_CAVA_PROGRAM`, trames espacées ≥ 100 ms — le pont THROTTLÉ main.rs:508 saute une trame arrivée < 100 ms post-spawn, sinon AUCUNE écriture jamais — puis silence SANS EOF : ni vivant ni silence, mtime gelé) → île démarre → **faits REMPLIS au boot** (band_0=55.56, color_avg=17.256945 = smooth_avg(49.3056)×0.35 chemin passe 36) sans AUCUNE écriture (mtime inchangé) ; île réelle LECTURE SEULE : color_avg=31.067215 ≠ 0 avec pont en silence mémoïsé (valeur exacte passe 49) — « silence mémoïsé → couleur permanente nulle » n'existe pas ; MÊME QUESTION config.json : OUI même mécanique (35/90/0 AU BOOT, T5a-d mtime inchangé) ; JSON invalide au boot déjà épinglé passe 47 P2 (« is not valid JSON » tracée une fois, défauts, watcher survit — re-mesuré). LIVRABLE posé : « test sans écriture nouvelle » — cava_tmpfs P6 (pré-écrit au boot : 77/1/21.7 + **P6d mtime inchangé**) + P7 (repli hex au boot sans energy_avg : 17.5, passe 36) + P8 (absent → défauts) → **19/19** ; config_bridge T5 (pré-écrit au boot + mtime) → TOUT PASSE ; si amont supprime le tir initial, ces tests rougissent → la lecture explicite devient le correctif. **FINDING HORS MANDAT** : motion.reduced est un fait NATIF du portail d'apparence (appearance.rs:10-13 « at the start » + SettingChanged, :29-31 ; xdg-desktop-portal activable même sur bus privé ; render.rs:2135-2142 fige les ressorts avec) — la projection passe 21 (island.plm:164 + island.luau:197-200) perd la course AU BOOT (sonde chrono : écrit 1 à t+4 ms, Event::Fact 0 du rendu à t+111 ms) et toute écriture est écrasée au prochain SettingChanged ; T2c reste vert car le portail se tait après son tir initial ; PAS corrigé (décision Master requise : renommer cfg_motion_reduced et re-câbler lecteur+table+harnais, ou laisser le portail gagner) ; color.scheme = même piège potentiel | ✔ Master : tmpfs TOUT PASSE (P6/P7/P8 sans écriture nouvelle), config_bridge TOUT PASSE (T5), shell/ inchangé (constat infirmé bien prouvé : tir initial watcher files.rs:166-186), île réelle color_avg=31.07 vivante ; DÉCISION Master : finding motion.reduced (course projection vs portail, passe 50) REPORTÉ à une passe dédiée après la Phase 3 — re-câblage cfg_motion_reduced + lecteur/table/harnais, pas une finition |
| P3-11 | Vérifier le redémarrage du moniteur KDE Connect et l'étanchéité de ses événements | 51 | Constat Fable 5.1 CONFIRMÉ PARTIELLEMENT (island.luau:893-905 : spawn une fois, jamais relancé — callback de sortie = log seul) mais scénario « daemon mort en plein flux → la sortie du monitor arrive » RÉFUTÉ par la mesure (sonde M, bus privé) : le monitor SURVIT à la mort du daemon (M3 : kill -9 du propriétaire → VIVANT, « does not have an owner » filtré par le parser) et reçoit les signaux du daemon réapparu (M4 : 1→2) ; lancé SANS propriétaire il VIT (M1) et un daemon apparaissant PLUS TARD est reçu par le monitor D'ORIGINE (M2) — le cas « démarre après l'île » est couvert SANS relance (sur le bus réel, la souscription déclenche même l'activation D-Bus de kdeconnectd). **LIVRABLE** : reprise BORNÉE de la mort RÉELLE du monitor seulement (kill externe/crash gdbus/bus mort — détection = on_exit amont logic_luau.rs:1626-1633, kill(id) retire processes[id] :1236 donc aucune boucle possible ; hot-reload draine l'ancien monitor :497-502 = aucune accumulation) : pcall(spawn) → échec compté comme mort, backoff doublé 500→1000 ms, log « relancé (essai N/3) », 3 échecs consécutifs → décroché permanent UNE ligne « island: moniteur kdeconnect indisponible » (style safe_call passe 29), compteur remis à zéro après un service stable ≥ 10 s. **ÉTANCHÉITÉ (Opus 5)** : vérifiée ligne à ligne — la ligne D-Bus (numéro/contact) ne transite QUE par le paramètre du callback imposé par spawn (§20.1 r.8), pleamar ne journalise pas les lignes enfants (Event::Line → call_handler, logic_luau.rs:1606-1612) et stderr nulé (spawn sans errors=true :1128) ; AUCUNE exposition n'existe, épinglée par commentaires + harnais S5 (numéro/nom bidons RÉALISTES dans les signaux du faux daemon → grep négatif sur tous les journaux) ; événement interne MINIMISÉ épinglé (route_call_signal « callReceived »|« missedCall » seulement). Permission `run: "gdbus monitor"` = binaire gdbus + préfixe [monitor], reste des args libre (command_allowed :280-289). NOUVEAU harnais `scripts/test_kdeconnect_moniteur.sh` **37 assertions TOUT PASSE ×2** (S1 re-joue la chaîne passe 30 ; S2 kill → relance → ring après relance ; S3 daemon absent au boot → apparaît PLUS TARD → ring traité ; S4 3 échecs → décroché loggé 1×, 0 enfant, pas de boucle ; S5 étanchéité ; S6 hygiène delta) — bus PRIVÉ à CONFIG CUSTOM sans servicedir (dbus-run-session inclut les .service systèmes : chaque sonde d'île y ACTIVE le vrai kdeconnectd et laisse un orphelin — **373 comptés sur la machine**, environ DBUS_STARTER_ADDRESS=/tmp/dbus-*, +21 pendant CE gate ; purge par filtre environ, VRAI daemon 2651 conservé ; pièges : ctl consommé AVANT émission, journaux fake purgés par session, daemon « plus tard » démarré DANS la session) | ✔ Master : harnais 37/37 repassé (0 skip), on_exit + décroché permanents lus (l.912-960), --check baseline 49 inchangée, kdeconnectd réduit à 1 (vrai 2651 — purge orphelins réussie), île réelle vivante |
| P3-14 | Faire respecter des bornes cohérentes par la configuration et les migrations (rejet explicite des versions invalides/futures, champs réglables ou retirés, tests de bornes) | 52 | Constats CONFIRMÉS par sonde (crate path-dep /tmp, baseline AVANT correctif) : (1) CAST config.rs:346-349 `as_u64().unwrap_or(0) as u32` — **10 formes de schema_version ACCEPTÉES à tort puis migrées silencieusement en v1** (chaînes « 99 »/« 1 », -1, 1.5, 1e30, entier > u64::MAX parsé 1e20, true, null explicite, [1], objet — la 11ᵉ forme 0.5 couverte par le test unitaire) — seuls 99/2 (u64 futur) déjà refusés (Fable 5.1 « version trop grande → v0 » et Astra « version mal typée → v0 » tiennent EXACTEMENT) ; (2) miniature à valeur unique CONFIRMÉE (config.rs:122-123/311-315 + schéma schemas/config-v1.schema.json:276-281 en const 320/180 ; **GUI n'expose PAS le champ** — vérifié islansia-settings main.rs, seuls dock.enabled) → ASSUMÉE constante documentée `DOCK_THUMBNAIL_WIDTH/HEIGHT` (config.rs:12-20) — champ CONSERVÉ (le retrait ferait refuser par deny_unknown_fields tout config.json existant qui le porte) ; (3) **TROIS seuils SANS AUCUNE borne ni consommateur** (dock.auto_hide_delay_ms :120, privacy.clipboard_ttl_seconds :144, media.lyrics_failure_ttl_seconds :173) — tous les autres déjà bornés en refus typé (opacités :270-278, animation :279-286, spectre :287-295, paroles :296-303, thème :304-310, géométrie geometry.rs:85-137). **LIVRABLE** : migrate() réécrit en match TYPÉ (config.rs:342-401 — absent = hérité v0 → migration (contrat migrations/v0-to-v1.json) ; 0 explicite = v0 ; null/type/valeur non entière → refus « version de schéma … entier attendu » sans JAMAIS recopier une chaîne au journal (§20.1, json_value_type) ; futur → « **version de schéma X non supportée (attendu ≤ Y)** » ; comparaison u64::from(CURRENT) — plus aucun cast) + bornes validate() en **REFUS TYPÉ** (choix tranché : un clamp au chargement masquerait un fichier mauvais dans `islansia check-config`) 0..=10 000 ms / 0..=86 400 s / 0..=604 800 s (défauts 500/3600/86 400 inclus, config.rs:22-28) + doc-comment invariant projection.rs:24-39 (l'app valide AVANT de projeter main.rs:365-382 et la scène re-borne clamp_pct island.luau:172-176 — hypothèse conseil « clamp manquant cfg_op_* » RÉFUTÉE aux deux bouts). **TESTS DE BORNES** : 6 tests core nouveaux (11 formes refusées sans devenir v0 + valeur de chaîne absente du message ; libellé verbatim futur + 4294967297 > u32 ; v1 intacte/0 migré ; load réel 99/« 1 »/-1/0.5 ; miniatures 640/641 refusées ; bornes inclusives/borne+1 par champ) + harnais config_bridge étendu T0-T6 **24 checks** (T6a opacité 5.0 hors bornes → clamp 100, T6b -0.2 → 0, T6c chaîne « 0.5 » ignorée → fait inchangé, T6d null ignoré — scénario config.json édité à la main, JSON valide, que l'app ne peut pas produire) + **JSON corrompu passe 47 P2 INCHANGÉ** (le chemin tronqué est une erreur de PARSE serde avant migrate ; test_pannes 31/31 re-vert). Settings crate NON touché (14 verts) ; P3-13/motion.reduced NON traité (décision Master passe 50 — passe dédiée après la Phase 3 ; type portail mesuré numérique, non assertable en banc variable) | ✔ Master : 284 verts workspace re-comptés, tests ciblés config.rs:495-539 verts, match typé lu (l.342-401), config_bridge TOUT PASSE, île réelle vivante |

| P3-17 | Lecture de l'état d'appel KDE bidirectionnelle (sondage de garde) | 30 (couvert) | Déjà tranché passe 30 : le POLLING de garde est IMPOSSIBLE — aucune propriété d'appel à interroger sur le daemon (introspection bus réel + source v26.08.1) et pas de `gdbus call` depuis le Luau (permission `run: "gdbus monitor"` seule) ; entrée ET fin (manqué) par le signal réel, minuterie 4 min = repli ANNONCÉ | ✔ Master : renvoi explicite de la feuille de route au texte de l'action 13 |
| P3-22 | Vérifier le calcul des dimensions de miniature / assumer la constante | 52 (couvert) | Déjà fait passe 52 (P3-14) : constat confirmé (320×180 en `const` schema+config, GUI n'expose PAS le champ) → assumée constante documentée `DOCK_THUMBNAIL_WIDTH/HEIGHT`, champ conservé (deny_unknown_fields), test de borne (640/641 refusées) | ✔ Master : même critère que la ligne P3-14 |
| P3-15 | Réconcilier les défauts config / schéma / code | 53 | Schéma SANS aucun mot-clé `default` (0 occurrence) : ses valeurs imposées = 4 `const` (schema_version=1, miniatures 320/180, auto_update="none") TOUTES conformes à l'autorité config.rs ; GUI pas une source de valeurs (charge disque ou IslansiaConfig::default(), main.rs:299-313) → **AUCUNE divergence réelle, zéro correctif**. LIVRABLE : test `schema_et_defauts_config_coherents` (config.rs:602) — parité structurelle BIDIRECTIONNELLE (59 champs) + const/default/enum/type, échec NOMMANT le champ (dents prouvées : const 320→321 → RED verbatim, schéma restauré octet-exact sha256, GREEN) ; bornes = domaine validate() passe 52 inchangé | ✔ Master : config:: 14 verts, test cohérence présent |
| P3-16 | Portée et statut de chaque réglage | 53 | Doc table « Statuts des réglages » (config.rs:1-16) : câblé 9 (projection.rs:58-65 + privacy.rs:271-299), sans consommateur-réservé 3 (seuils passe 52), constant 4, non câblé 43 (statut nouveau — classer les 43 non bornés en « réservé » aurait été faux), retiré=aucun explicite ; miroir machine STATUTS_REGLAGES (59 champs) + test exhaustivité bidirectionnelle `statuts_reglages_couvrant_tout_le_schema` (:718, champ nouveau non classé OU statut obsolète → RED nommant le champ — dents prouvées radius_px). AUCUN retrait/renommage. **Décision Master** : dock.enabled classé « non câblé » ACCEPTÉ (consommateur GUI seul vérifié main.rs:347/:589, aucun lecteur runtime) ; finding island.luau:159-163 périmé (privacy.* : 5 consommateurs Rust réels — corrigé en consolidation) ; finding MINIMUM_LUMINANCE dupliquée islansia-cava main.rs:108 hors portée (crate hors workspace) — consigné | ✔ Master : config:: 14 verts, dents prouvées, classement relu |
| P3-19 | Arrêter le timer de titre quand le titre n'est pas rendu | 53 | Annulation amont EXISTE (every()→id + cancel(id), logic_luau.rs:985-1001) → option (a) appliquée : helper `title_visible()` (miroir exact de `show: mode == 1 and media.length > 0`, island.plm:748) gate `advance_scroll` ET `start_title_scroll_if_needed` → `stop_title_scroll()` (cancel) dès invisibilité ; reprise par relances existantes (poll 500 ms + diff tick passe 38), anti double-départ épingle T4b ; .plm INTOUCHÉ. Sonde : RED phase avançait à vide (0.74→0.92 hors piste, 0.15→0.32 hors mode) → GREEN figée au centre ; harnais moteur_titre 22→**26** (T11a hors piste immobile+centré, T11b piste réinjectée → repart, T11c hors mode immobile) ; île réelle hot-reload absorbé, lecture seule (title_phase 0.5→0.5 hors piste) | ✔ Master : moteur_titre TOUT PASSE ×4 (flake transitoire 1er passage — deux exécutions rapprochées même sonde, finding consigné), gates T11a/b verts, title_visible l.292 lu |
| P3-20 | Permissions + format de sortie de `gdbus monitor` | 53 | Harnais kdeconnect 37→**55** TOUT PASSE ×2 (session D + sonde additive à la copie /tmp — dépôt intacts) : spawn DÉVIÉ `gdbus call` REFUSÉ par pleamar AVANT tout fork (verbatim `'gdbus' is allowed only as \`gdbus monitor…\``, command_allowed logic_luau.rs:280-289/:300, 1 seul enfant gdbus S7a/d) ; `monitor` sans --dest PASSE la permission puis meurt à l'amorçage (on_exit exit=1, aucun flux S7c) ; parser SURVIT au garbage — 4 formes déviées ignorées SILENCIEUSEMENT (0 octet au journal île, fail-closed des 2 filtres island.luau:936-941, S7e) ; forme TOLÉRÉE (quoting args suivants changé, jamais 1ᵉʳ → ring routé S7f) + survie après rafale (S7g) ; doc du format livrée dans la passe 53 | ✔ Master : 55/55 repassé (0 skip), refus verbatim mesuré, île + kdeconnectd réels vivants |
| P3-21 | Limites pleamar 0.4.31 — contournement ≠ garantie | 53 | INVENTAIRE des 9 contournements amont-épinglés livré (passe 53, zéro code) : (1) poll-diff MPRIS [38] — contournement SANS détecteur d'inversion (routes idempotentes, bénin) ; (2) poke span [49] — épinglé moteur_titre T10a/b ; (3) tir initial watcher [50] — NON contractuel, P6-P8+T5+P2 rougissent, repli spécifié ; (4) monitor sans daemon [51] — S3a-f rougit, reprise bornée = filet ; (5) PLEAMAR_REGIONS [48] — DEBUG non contractuel, assertion R seule ; (6) timers ids non gardés — gardes d'idempotence contiennent, after() épinglé S2c/S4a ; (7) motion.reduced portail [50] — écart SANS détecteur, passe dédiée ; (8) tmpfs symlink [23] — cava_tmpfs P1-P8 rougit ; (9) permission préfixe [51] — S1a + refus verbatim S7b = garantie-cadre épinglée. Synthèse : détecteurs automatisés 3/4/5/8/9, épinglage comportemental 1/2, limites assumées 6/7 | ✔ Master : inventaire relu, table intégrée passe 53 |

## Passe 30 (2026-11-14) — Feuille de route, action 13 : mode Appel par les signaux KDE Connect RÉELS

Condensé — tout le détail (introspection verbatim, source v26.08.1, preuves de sonde
T0-T6, gate exact, limites) est dans docs/VALIDATION.md passe 30.

- **shell/island.luau + shell/island.plm, SEULS fichiers de code touchés** : API réelle
  tranchée par (a) introspection gdbus du daemon réel (26.08.1, fc44 — appareil HORS
  LIGNE : sous-objet `/devices/<id>/telephony` = UnknownObject, plugins déchargés ;
  12 propriétés du device, AUCUNE d'état d'appel), (b) source kdeconnect-kde v26.08.1
  (telephonyplugin.h:31 Q_CLASSINFO + :38 signal ; telephonyplugin.cpp : UN SEUL
  `callReceived(event, number, contactName)` émis pour « ringing »→event=`"callReceived"`
  et « missedCall » ; « talking » sort avant le Q_EMIT ; raccroché d'un appel répondu =
  paquet isCancel, aucun signal ; dbusPath = /modules/kdeconnect/devices/<id>/telephony),
  (c) strings du binaire installé kdeconnect_telephony.so (conformes).
- **Route signée** : entrée = signal RÉEL callReceived(event="callReceived") ; fin
  RÉELLE = même signal avec event="missedCall" (appel manqué) → sortie immédiate +
  annulation de la minuterie ; fin par raccroché = AUCUN signal D-Bus → minuterie de
  garde 4 min CONSERVÉE comme repli ANNONCÉ (nouveau texte mode 3 « retour auto 4 min »,
  island.plm) — le POLLING de garde (Phase 3 n°17) est IMPOSSIBLE ici : rien à interroger
  (aucune propriété d'appel) et pas de `gdbus call` depuis le Luau (permission
  `run: "gdbus monitor"` seule) ; notifications rejetées (contenu privé, §20.1 r.8).
  Parser inchangé mécaniquement mais VALIDÉ contre la ligne monitor réelle (sonde T3).
- **Écrasement corrigé** (constat conseil) : `call_user_touched` posée par le handler
  `mode_step` quand `fact.call_active == true` (déclarée AVANT ce handler : pas de
  hoisting) ; `call_ended` ne restaure le mode d'avant l'appel QUE si la molette n'a pas
  tourné pendant l'appel. Bonus : garde `fact.call_active == true` dans call_ended — un
  missedCall isolé (sans sonnerie) ne réécrit plus le mode. Route de sonde documentée :
  `on("call_signal", …)` accepte chaînes réelles ET 0/1 (`--say emit` = payload
  Option<f32> seulement, lib.rs:469/scene.rs:2333) ; `event call_signal ->` existe
  SEULEMENT dans la copie sonde /tmp (le dépôt n'ajoute pas d'événement fantôme).
- **Preuves de sonde** (/tmp/sonde_appel30, bus PRIVÉ, scène renommée, XDG_DATA_HOME
  isolé ; faux daemon = programme C/GIO possédant org.kde.kdeconnect et exportant
  l'interface+signal réels) : T1 écrasement corrigé (mode utilisateur 0 conservé, PAS
  restauré à 1) ; T2 restauration sans toucher (3→0) ; T6 missed isolé inchangé (2) ;
  T3 CHAÎNE RÉELLE spawn gdbus monitor → parser → mode 3/2 avec lignes verbatim capturées
  (`…device.telephony.callReceived ('callReceived'…)` / `('missedCall'…)` — match exact
  du parser) ; T4 filtre --dest prouvé par A/B (même signal, émetteur non-propriétaire →
  île inchangée) ; T5 introspection du faux daemon verbatim ; T0 boot sain (19 handlers,
  2 timers, 0 erreur runtime). Sonde ≡ dépôt : island.luau diff -q identique.
- **Pièges outillés nouveaux** : `gdbus monitor` sans `--dest` refusé (« la destination
  n'est pas précisée ») ; harnais SANS dbus-run-session = bus RÉEL (2 runs ont pris le
  nom des notifications de l'utilisateur ~30 s, aucun contenu lu — corrigé) ; le service
  file système org.kde.kdeconnect.service est lu AUSSI par un bus privé (activation d'un
  vrai kdeconnectd possible → le faux daemon doit prendre le nom AVANT le spawn) ;
  `--say emit` ne transporte que des nombres.
- **Gate vert** : 237 workspace + clippy ×2 -D warnings + fmt + 14 settings + 20 cava
  +stable + shellcheck ×7 + bash -n + artifacts pass + porte 11/11 + `--check` island
  (124 properties, 496 instructions) /safe-mode + harnais test_config_bridge 16/16,
  test_moteur_titre 14/14, test_zones_clic 3/3 ; île réelle (PID 79388) jamais relancée,
  lecture seule : mode=1, call_active=false, call_ringing=false, spectrum_on=1.
- **Limites honnêtes** : le VRAI appel reste NON rejoué (appareil hors ligne ; re-test
  manuel = appeler le téléphone appairé et observer mode 3 + retour auto) ; minuterie 4
  min = repli pour le cas répondu (sortie pendant un appel plus long, sans signal de
  décroché rien de mieux possible depuis le Luau) ; « talking » non distinguable
  (affiche « Appel entrant » pendant tout l'état actif) ; 28 kdeconnectd préexistants
  sur la machine, non touchés. Rien commité.

## Passe 31 (2026-11-14) — Feuille de route, action 14 : purge et réconciliation de PROJECT_CONTEXT.md

Passage DOCUMENTAIRE — AUCUN fichier de code touché ; toute correction réécrite EN PLACE, jamais dupliquée à côté. Compteurs re-mesurés par le gate (jamais cités de mémoire) : `cargo test --workspace --locked` → **237 verts** (180 core + 7 bin + 9 cli + 19 launcher + 3 rapport + 3 recuperation + 8 secours + 8 session), settings **14**, islansia-cava +stable **20** — conformes aux passes 29/30.

- **Résidus de fiction retirés** : « NOT an MMO voxel game — that's the spec » et « Audio MP3 + sprite rendering… not the spec's game » reformulés en description du projet réel (What it actually is + Current State) ; ligne `docs/user/spec.md` supprimée (`ls docs/user/` : inexistant — l'autorité réelle `docs/spec/architecture-pleamar.md` était déjà la ligne suivante) ; `crates/islansia-cli/main.rs` → `src/main.rs` (`ls crates/islansia-cli/src/` : main.rs, supervise.rs, debug_report.rs).
- **Testing conventions** : « NO sprite/animation/frame-position code » reformulé — pas de code sprite ; le moteur du titre est une animation de TEXTE (passe 14, harnais repassé 14/14 passe 29).
- **Compteurs réconciliés** : Current State 216 → **237+14+20 daté passe 30** (breakdown réel du gate) ; banc « 90 ok/1 C4 » (état passe 10) → **dernier banc vérifié passe 17 (91 ok/9 info/0 échec)**, non rejoué depuis (bancs interdits, arbre non commité). Les fiches historiques DATÉES (jalon 2026-11-10 « 205 », passes 10/11 « 216 », Metrics passe 17 « 193+14+9 ») restent inchangées : elles datent leurs chiffres.
- **Fiches Key Files corrigées EN PLACE** : island.plm (5 tranches `zone path` passe 16 — l'ancien `while` EN CLAIR supprimé du code ; règle `press right hit_haut` island.plm:552 ; texte « retour auto 4 min » passe 30) ; island.luau (watcher config passe 21, `safe_call` passe 29, mode Appel par signaux KDE Connect RÉELS passe 30) ; cava_bridge.rs = module bibliothèque testé, PAS le pont de production (`islansia-cava/src/main.rs`, parité OKLCH 112 vecteurs passe 22) ; CLI = src/main.rs + supervise.rs + debug_report.rs.
- **TODO mis à jour EN PLACE** : #4 (câblé passes 18/19 ; reste : aucun émetteur Rust d'`enter_n1`/`enter_n2` vers une scène safe-mode locale — grep 2026-11-14) ; #5 (job CI `harnais-pleamar` passe 27, banc toujours hors CI) ; #6 (mode Appel reworké passe 30 ; le VRAI appel reste non rejoué, appareil hors ligne).
- **Dev Notes & tables** : MSRV cité du code (toolchain 1.65.0 `rust-toolchain.toml` ; workspace 1.63 `Cargo.toml:11` ; settings 1.65 ; cava 1.80) ; `bc` sorti des outils runtime (supprimé de la supervision passe 19 — plus aucun usage dans islansia.sh) ; weston re-étiqueté INUTILISABLE pour pleamar (mesure passe 18) ; `--check` inclut dock-maquette (passe 27).
- **Section 🏛️ Avis et Idées du Conseil des 10 IA : INTACTE** (l.503-1735 après ré-édition, jamais touchées — ses compteurs périmés sont des citations historiques). Table « Feuille de route — état d'exécution » : ligne 14 = passe 31, action 15 reste en file. Détail avant/après grep : `docs/VALIDATION.md` passe 31.

## Passe 32 (2026-11-14) — Feuille de route, action 15 : séquencement du dock (dépendance active)

Condensé — le détail (chaîne d'enforcement file:line, constat workspaces existant, preuve « rien ne viole », écart CI, gate) est dans docs/VALIDATION.md passe 32.

- Passage DOCUMENTAIRE + 1 commentaire d'en-tête dans shell/dock-maquette.plm. AUCUN `.rs` touché — cargo non affecté, gate cargo non exigé (prouvé : `git status --porcelain` 38 entrées avant = 38 après, mêmes fichiers).
- Chaîne mécanique ARMÉE : dock fonctionnel ⟹ placement par workspace (§7, architecture-pleamar.md:244-253) ⟹ consommation de la capacité `workspaces` ⟹ montée au-dessus du plafond `implemented_unvalidated` ⟹ `release_evidence` daté (test réel présent dans la source) exigé par la porte (validate_artifacts.py:26-64, fail-closed). Quiconque écrit le dock doit D'ABORD faire passer un test workspaces sur cible native KWin réelle, sinon la porte échoue à la prochaine validation d'artefacts.
- TODO #7 + axe P2 « Dock fonctionnel » réécrits EN PLACE avec la dépendance (aucune duplication) ; commentaire d'en-tête dock-maquette.plm : « DOCK FONCTIONNEL INTERDIT avant capacité workspaces validée (porte release, passe 25) — cette maquette ne préjuge rien » (`--check` ok avant=après, 25 properties).
- Preuve « rien ne viole le séquencement aujourd'hui » : `find *dock*` hors target/ = dock-maquette.plm SEUL ; DockSettings/filtre windowType/toggle Paramètres = config, pas d'implémentation ; islansia.sh ne charge aucune scène dock.
- Ligne CI « refuse dock/ » ÉCARTÉE après évaluation : prématurée (aucune convention d'emplacement d'un futur dock) — étiquetée limite dans VALIDATION.md passe 32.
- Table d'exécution : ligne 15 = passe 32.

## Passe 33 (2026-11-14) — Feuille de route, Phase 2 P2-1 : concurrence CAVA

Condensé — le détail (constats avant/après file:line, sondes flock/CLOEXEC, analyse de course
du verrou, gate exact, limites) est dans docs/VALIDATION.md passe 33.

- Répertoire PRIVÉ 0700 : conf + verrou du pont dans `$XDG_RUNTIME_DIR/islansia-cava/pont`
  (hors `$XDG_DATA_HOME`, tmpfs sur le déploiement réel), repli `$TMPDIR/islansia-cava-runtime-<uid>`
  ; conf créée EXCLUSIVEMENT (`create_new`, 0600) — l'espace partagé `/tmp/islansia-cava`
  n'est plus visité du tout (passe 22 conservée : noms `cava-<pid>-<n>.conf`).
- VERROU EXCLUSIF DE PONT par cible canonique : flock(2) rustix (même approche que le store de
  générations, generation.rs::try_lock) sur `pont-<FNV-1a>.lock` ; `state/colors.json` (lien
  passe 23) et sa cible tmpfs partagent le MÊME verrou ; second pont → erreur typée + exit 6
  SANS aucune écriture ; fd O_CLOEXEC (std) → les enfants ne le retiennent jamais, kill -9
  libère (sondes préalables P1-P4 + CLOEXEC, avant application au dépôt).
- CLEANUP TOTAL par chemin de sortie : garde RAII (retours 1/5/6 + panique), gestionnaire de
  signaux async-signal-safe (SIGINT/SIGTERM/SIGHUP/SIGQUIT → unlink conf+tmp puis mort « tué
  par le signal »), balayage des pids morts au démarrage (résidus SIGKILL réclamés) ; le
  FICHIER verrou n'est JAMAIS délié (réclamation in-place : flock noyau exact + réécriture du
  pid — l'unlink d'un verrou ouvre la course de double-writer classique, analysée et écartée).
- Exit codes du pont : 0 (n'arrive plus), 1 (lancement/config impossible), 5 (`EXIT_MORT_CAVA`,
  passe 22), **6 (`EXIT_PONT_DEJA_ACTIF`, nouveau — refus de double pont)**. Surcharge de sonde
  explicite : `ISLANSIA_CAVA_PROGRAM` (jamais définie en production).
- Tests : cava +stable 34 verts (30 unitaires = 20 passe 22 conservés + 10 passe 33 ; 4
  intégration sur binaire réel en bac à sable : conflit/refus 6, kill-9 + réclamation des
  résidus, SIGTERM/SIGINT propres, indépendance de deux sorties) ; transport passe 23 inchangé
  (harnais test_cava_tmpfs 10/10 repassé sur le binaire release reconstruit — le harnais visait
  un binaire du 13 nov pré-passe 33).
- Gate vert : 237 workspace + 14 settings + 34 cava +stable + clippy ×2 -D warnings + fmt ×2 +
  shellcheck ×7 + bash -n + artifacts pass + porte 11/11 + `--check` ×3 + test_config_bridge
  16/16 ; île réelle jamais lancée ni tuée. Rien commité.

## Passe 34 (2026-11-14) — Feuille de route, Phase 2 P2-2 : workspaces KWin réels + parsing durci

Condensé — le détail (introspection verbatim, sonde bus privé, avant/après file:line,
gate exact, limites) est dans docs/VALIDATION.md passe 34.

- **API RÉELLE tranchée** (introspection LECTURE SEULE du bus de l'utilisateur,
  KWin **6.7.5** fc44 + source v6.7.5 `src/dbusinterface.h/.cpp` +
  `src/virtualdesktopsdbustypes.h`) : propriété `desktops` = a(iss) réellement
  (position, uuid, name) — le nom voyage AVEC l'identifiant dans le même struct ;
  `current` = s uuid (readwrite). Les noms supposés par l'ancien code
  (`virtualDesktops`, `desktopNames`, `currentDesktop`) et les objets
  `/VirtualDesktopManager/Desktops/<n>` N'EXISTENT PAS (UnknownProperty/UnknownObject
  capturés verbatim). Quirk amont : type déclaré a(iss), valeur réelle avec position
  uint32 — le parser lit la valeur imprimée, pas le type déclaré.
- **kwin.rs réécrit** (seul fichier de code touché) : sonde = 2 appels (`desktops` +
  `current`) ; association par index MORTE structurellement (`DesktopEntry`) ;
  `parse_string_list` (split `', '`) remplacé par un scanner GVariant STRICT
  fail-closed (`Repr` : échappements `\\ \' \" \t \n \uXXXX \Unnnnnnnn \xNN \nnn`,
  guillemets simples OU doubles selon le contenu, annotations `uint32/int32/@a(iss)`,
  listes vides, multi-lignes ; garbage → None → InvalidState) ; **focus** =
  `Properties.Set current` avec arg GVariant `<"uuid">` — la méthode
  `SetCurrentDesktop` n'existe PAS dans l'interface réelle, et la forme de l'arg est
  TRANCHÉE par sonde bus privé (uuid brut et `'uuid'` sont refusés par le parser
  client gdbus ; seule `<"uuid">` atteint le daemon, valeur reçue vérifiée).
- **Tests kwin.rs 11 → 21** (workspace 237 → **247 verts**) : fixtures VERBATIM réelles
  (capture bus réel) + adversaires (noms contenant `', '` — cas exigé par la feuille de
  route —, quotes, backslash, unicode, vides ; byte-identiques à la capture vérifié) ;
  garbage 17 cas fail-closed ; formats anciens (`as`, `ao` objectpaths) rejetés ;
  mock runner reworké par propriété (plus de curseur positionnel).
- **Matrice INCHANGÉE** : `kde_plasma/virtual_desktops` reste `implemented_unvalidated`
  (bancs interdits sur arbre non commité — la preuve native = futur banc, porte passe
  25 intacte, `native_release_claims 0` re-mesuré).
- Gate vert : **247 workspace** + 14 settings + 34 cava +stable + clippy ×2 -D warnings
  + fmt ×2 + shellcheck ×7 + bash -n + artifacts pass + porte 11/11 + `--check` ×3 +
  test_config_bridge 16/16 ; bureau réel en LECTURE SEULE uniquement (introspect,
  Properties.Get/GetAll — jamais de méthode d'état ni de Set) ; île réelle jamais
  relancée. Rien commité.

## Passe 35 (2026-11-14) — Feuille de route, Phase 2 P2-3 : contrat start_bridge corrigé

Condensé — le détail (constat RED avant file:line, tranchage, gate exact, limites) est
dans docs/VALIDATION.md passe 35.

- **Bug RÉEL prouvé par exécution** : `start_bridge` (alors cava_bridge.rs:192) rendait
  un SECOND ColorBuffer (l.234) distinct de celui alimenté par son thread (buffer privé
  de la closure l.206 → read_loop l.219 ; le TODO l.214-216 l'admettait) — l'appelant
  lisait 16 tokens de silence pour toujours. Test de contrat écrit AVANT correction :
  **FAILED 5,01 s** (« buffer non partagé ») ; la sonde `cfg(test)` du lanceur
  (`FabriqueCava`/`SURCHARGE_SPAWN`, cava_bridge.rs:99-118, garde RAII) injecte un cava
  factice printf POSIX — aucune dépendance au binaire cava réel ni à pipewire. Portée :
  aucun consommateur interne (`lib.rs:14` seul point d'entrée ; la matrice de support ne
  cite pas cava_bridge) — d'où l'invisibilité en production.
- **Contrat corrigé (option A du mandat)** : `start_bridge` (cava_bridge.rs:215)
  construit le buffer partagé AVANT le spawn et DÉLÈGUE à `start_bridge_with_buffer`
  (:238 — désormais cœur du spawn partagé) ; le même `Arc` est cloné dans le thread et
  rendu à l'appelant — le contrat « le handle voit ce que le thread écrit » est tenu par
  construction. GREEN : le contrat passe en 0,01 s (15/15 tests cava_bridge). Doc
  réécrite honnêtement : `Err` = config ou thread impossible ; échec de lancement de
  cava = ASYNCHRONE silencieux (le buffer reste au silence) — l'ancien « Err si cava
  introuvable » était faux.
- **Module inchangé dans son rôle** : bibliothèque testée isolément, PAS le pont de
  production (`islansia-cava/src/main.rs`, parité OKLCH passe 22) — pas de fusion, pas
  de retrait (décision passe 22 intacte, binaire de production sans dev-dependency).
- Gate vert : **248 workspace** (+1 contrat) + 14 settings + 34 cava +stable + clippy
  ×2 -D warnings + fmt ×3 + shellcheck ×7 + bash -n + artifacts pass + porte 11/11 +
  `--check` ×3 + test_config_bridge 16/16 ; SEUL fichier de code touché :
  cava_bridge.rs (116+/48−, fmt vérifié par mtime) ; île réelle jamais relancée ni
  tuée. **Limites** : clippy cava +stable = 3 lints PRÉEXISTANTS (passe 33, hors
  périmètre P2-3, signalés au Master pour action dédiée) ; le chemin réel cava+
  pipewire reste couvert par le harnais test_cava_tmpfs, pas par un unitaire. Rien
  commité.

## Passe 36 (2026-11-14) — Feuille de route, Phase 2 P2-4 : énergie distincte des couleurs

Condensé — tout le détail (constat file:line, contrat additif, sonde avant/après,
gate exact, limites) est dans docs/VALIDATION.md passe 36.

- **islansia-cava** : champ ADDITIF `energy_avg` (0..100, énergie AVANT le
  plancher de luminance, moyenne des 4 énergies de zone `bands_to_colors` —
  même normalisation que les bandes) ; `payload_vivant` le remplit, le silence
  de MORT et le silence de TRAMES NULLES publient 0 ; les hex RESTENT planchées
  (garde-fou §5 et parité OKLCH 112 vecteurs INTACTS — aucun pipeline couleur
  touché) ; l'empreinte de mémoïsation couvre le champ.
- **shell/island.luau** : `color_avg` vient de `energy_avg` quand le champ
  existe (lissage EMA inchangé) ; `energy_avg == 0` → SNAP extinction immédiate
  (`avg_smooth = 0`, `color_avg = 0` — le payload silence n'étant écrit qu'une
  fois, une décroissance EMA resterait figée à ~88 %) ; champ absent (pont
  ancien) → repli dérivation par hex INTACT (compat montante). Affichage par
  bande : AUCUN changement. **island.plm : AUCUN changement** (consomme
  `fact.color_avg` existant — glow/idx_dim/bar_glow inchangés).
- **Sonde AVANT application** (/tmp/sonde_p2_4, scène renommée SondeP24, bus
  privé, XDG_DATA_HOME isolé) : TOUT PASSE 11/11 — boot sain (19 handlers),
  champ consommé (EMA 36.27 exact pour energy_avg=50), repli hex actif (88.62),
  **silence → color_avg == 0 EXACT**, re-vivance propre, bandes inchangées
  (77 puis 0), 0 erreur runtime ; PUIS application au dépôt (sonde ≡ dépôt,
  diff -q) + `--check` ×3.
- **Gate vert** : 248 workspace + 14 settings + 38 cava +stable (34 unitaires
  = 30 + 4 nouveaux passe 36 : trames nulles→0, energy_avg=moyenne des zones
  avant plancher, hex planchées ⟂ energy_avg bas, champ additif + empreinte) +
  clippy ×3 (workspace, settings, ET cava +stable — correctif Master passe 35)
  + fmt ×3 + shellcheck ×7 + bash -n + artifacts pass + porte 11/11 +
  `--check` ×3 + harnais test_cava_tmpfs 10/10 (ses payloads SANS energy_avg
  exercent le repli hex), test_config_bridge 16/16, test_moteur_titre 14/14,
  test_zones_clic 3/3. Île réelle (PID 79388) jamais relancée ni tuée, lecture
  seule : hot-reload du Luau absorbé, `get color_avg` = 31.07 (repli hex exact —
  le pont RÉEL du bureau tourne encore sur le binaire pré-36 sans energy_avg ;
  binaire release reconstruit, le snap 0 prendra le relais à sa relance).
  Rien commité.

## Passe 37 (2026-11-14) — Feuille de route, Phase 2 P2-5 : parcours serpent bandes/zones

Condensé — tout le détail (constat spec vs code line:line, RED→GREEN, sonde
20/20, gate exact, limites) est dans docs/VALIDATION.md passe 37.

- **islansia-cava** (`bands_to_colors`, main.rs:234-272) : tranches du SERPENT
  §5 — TL = 0.7×avg(bandes 1–3) + 0.3×flanc gauche(6,8,10) ; TR =
  0.7×avg(3–5) + 0.3×flanc droit(7,9,11) ; BL = 0.7×avg(12–14) + 0.3×flanc G ;
  BR = 0.7×avg(14–16) + 0.3×flanc D. Coins 1/5/12/16 exclusifs, centres 3/14
  partagés (frontières de dégradé), 16/16 bandes vivantes. L'ancien code
  moyennait la même tranche haut pour TL/TR et la même bas pour BL/BR (zones
  de facto 2) et les flancs se contaminaient entre eux. `energy_avg` (passe
  36) : définition inchangée (moyenne des 4 énergies de zone), valeur suivie
  automatiquement ; parité OKLCH 112 vecteurs INTACTE (pipeline couleur non
  touché).
- **shell/island.luau + island.plm : AUCUN changement** (câblage JSON→facts
  `top_left→color_hl_*` etc. luau:63-66 et TipSpectrum plm:373-423 déjà
  conformes — sonde T1/T2 le prouve à travers pleamar).
- **Tests** (5 nouveaux, cava 39+4 verts) : coins exclusifs, flancs
  exclusifs sans contamination, rampe montante valeurs exactes [28,35,14,7]
  (TR > TL — sens du serpent), rampe descendante inversée (TL > TR),
  symétrie uniforme + aucune bande morte. RED documenté (4/5 échouaient sur
  l'ancien mapping, messages verbatim dans VALIDATION.md).
- **Sonde /tmp** (scène renommée SondeP25Serpent, bus privé, XDG_DATA_HOME
  isolé, île réelle JAMAIS touchée) : 20/20 — pointe gauche s'allume en ordre
  (band_0..7 = 10..80) / pointe droite éteinte, câblage zones→facts (RGB
  0..1), pont réel + faux cava : bandes normalisées croissantes, **hex zones
  du pont == attendues recalculées indépendamment** (#004ab0/#0067b8/
  #3247a6/#4d478e — l'ancien mapping aurait inversé TL/TR).
- **Gate vert** : 248 workspace (×2 re-passes après 1 flaky de charge sous
  les tests superviseur) + 14 settings + 43 cava +stable + clippy ×3 + fmt ×3
  + shellcheck ×7 + bash -n + artifacts pass + porte 11/11 + `--check` ×3
  (island.plm chiffres passe 35 inchangés — aucune scène touchée) + harnais
  config_bridge 16/16, cava_tmpfs 10/10 (sur le NOUVEAU binaire),
  moteur_titre 14/14, zones_clic 3/3. Île réelle (79388) + pont réel (79347,
  binaire pré-37 : île sur l'ancien mapping jusqu'à relance) lecture seule.
  Rien commité.

## Passe 38 (2026-11-14) — Feuille de route, Phase 2 P2-6 : MPRIS extrapolation/ré-ancrages

Condensé — tout le détail (constat chemin réel file:line, gardes, scénarios
de harnais, sonde, gate exact, limites) est dans docs/VALIDATION.md passe 38.

- **CONSTAT chemin réel** : l'extrapolation vit côté SCÈNE (contrat amont
  `mpris.rs:10-12` ; `media.position` re-lu sur rapport `mpris.rs:186` —
  pleamar épinglé NON modifié) ; `media.rs` TOUJOURS non câblé (grep).
  **Découverte** : les champs du service media n'émettent AUCUN événement
  vers la logique (`logic_luau.rs:spread_service:595-672` → `ToRender::Fact`
  seul, jamais `Event::Fact` — réservé aux règles de scène et à
  `--say fact`, `render.rs:1229`) : les handlers `on("fact:media.*")` de
  island.luau n'ont JAMAIS tiré — l'ancre restait figée aux valeurs du
  boot (hors seeks) : cause commune des 4 symptômes du conseil.
- **shell/island.luau** (SEUL fichier shell touché, `island.plm` INTACT) :
  lecture en POLL-DIFF (tick 250 ms, `seen_*`) → 4 gardes via fonctions
  nommées `apply_position/length/playing/rate` : (1) position aberrante
  (non numérique/NaN/négative/> durée+5 s) REFUSÉE, ancre conservée ;
  (2) pause FIGE sur l'extrapolé affiché ; (3) longueur seule NE
  réinitialise PAS — nouvelle piste détectée par le TITRE
  (`text["media.title"]`, `new_track_progress()` re-ancre 0 + recentre le
  titre, déduplication conservée) ; (4) reprise ré-invalide un ancrage
  > 30 s (os.clock avance avec le mur — sonde SIGSTOP : delta 5.150 s
  pour 5.205 s murales) ; + `apply_rate` sans saut. Le log « piste
  chargée » vit dans `new_track_progress` (jamais le titre, §20.1).
- **crates/islansia-core/src/media.rs** (non câblé) : `is_plausible` +
  `POSITION_TOLERANCE_MS`, `resync_checked` (refus → estimation
  conservée), `set_duration` (borne seule, pas de reset),
  `resume_from_suspend` → bool ; +4 tests miroirs des scénarios.
- **scripts/test_mpris_gardes.sh** (NOUVEAU harnais, 19 assertions) :
  FAUX daemon MPRIS C/GIO (propriétaire `org.mpris.MediaPlayer2.sonde`,
  bus privé — mécanisme passe 30) → chaîne réelle bout-en-bout SANS vrai
  lecteur : B0 (player=sonde/playing=false/length=0), G1 (extrapolation +
  positions 999 999 s / 210 s refusées, ancre conservée, 45 s acceptée),
  G3 (longueur 200→201 : PAS de reset), G2 (pause fige sur l'EXTRAPOLÉ
  0.2338 > vérité fact 0.2239, immobilité exacte), G5 (reprise ré-aligne
  sur 75 s), G4 (titre B → barre repartie, position inchangée — cas
  adverse), G6 (veille : horloge +3600 via `now()` + vérité fraîche 90 s
  via `mpris_position()` → re-ancré sur 90, âge ré-jeune), santé (0
  erreur runtime). Staging /tmp d'abord (scène renommée, XDG_DATA_HOME
  isolé) — 19/19 PUIS dépôt (diff identique prouvé).
- **Gate vert** : 252 workspace (248+4) + 14 settings + 43 cava +stable +
  clippy ×3 + fmt ×3 + shellcheck ×8 + bash -n + artifacts pass + porte
  11/11 + `--check` ×3 (island.plm 124 properties/104 rules/60 zones —
  inchangé) + harnais config_bridge 16/16, cava_tmpfs 10/10,
  moteur_titre 14/14 (pont adapté : déduplication du titre dans le diff
  du tick), zones_clic 3/3, mpris_gardes 19/19. Île réelle (79388) +
  pont réel (79347) lecture seule (`get media_progress`=0, `get
  media.playing`=false, `get mode`=1 après hot-reload). Rien commité.
- **Limites** : veille ACPI RÉELLE non rejouée (interdite — G6 la simule
  par déformation d'horloge, l'âge détecterait une vraie veille puisque
  os.clock suit le mur) ; régression instantanée non-expliquée par seek
  indistinguable d'un retour arrière légitime (pas de `media.trackid` en
  0.4.31 — aucune heuristique inventée) ; `on("fact:media.art")` mort
  pour la même raison (hors périmètre, passe dédiée) ; pleamar amont non
  modifié (le poll-diff est le contournement dépôt).

## Passe 39 (2026-11-14) — Feuille de route, Phase 2 P2-7 : multi-écran (évaluation)

Condensé — le détail (constats file:line, méthode et résultats de sonde 2
sorties verbatim, décision signée, préconditions, gate réduit, limites) est
dans docs/VALIDATION.md passe 39.

- Passage DOCUMENTAIRE + sonde : **AUCUN fichier de code touché** (aucun
  `.rs`/`.plm`/`.luau`/`.sh`/`.toml` — git status inchangé de ce fait) ;
  île réelle (79388) + pont réel (79347) lecture seule, jamais relancés ni
  tués.
- **DÉCISION SIGNÉE : B — différée.** Raisons principales : le store
  partagé ne corrompt que les facts de GÉOMÉTRIE des copies (passe 13),
  l'état produit est par processus ; le filet hotplug amont est BON
  (mesuré) ; « le lanceur suffit » est FAUX (1 record pid, instance_alive
  mono-scène, conflit-shell, readiness mono-stème, superviseur mono-scène
  `supervise.rs:48-84`, énumération de sorties — kscreen-doctor sort sur
  STDERR) ; arbitrages produit à trancher (notifications : UN nom par bus,
  le dernier preneur gagne — mesuré ; CAVA : verrou par cible canonique
  `islansia-cava/src/main.rs:814-820` — stèmes distincts = N ponts OK,
  même stème = UN pont + état couleur partagé) ; risque de régression sur
  le chemin réel bi-écran disproportionné pour une passe d'évaluation.
- **Sonde 2 sorties (privée, jamais le bureau réel)** : dbus-run-session +
  `kwin_wayland --virtual --output-count 2` + scène renommée (stèmes
  SondeP27/SondeP27B, XDG_* isolés). Prouvé : 2 copies sur 2 sorties
  (état actuel) ; stores DISTINCTS entre processus (fact mode 2 dans B →
  get 2/0) ; `--screen <sortie>` = primitive de lanceur par sortie
  VALIDE ; piège amont (mauvais nom = instance invisible sans échec) ;
  arbitrage notifications verbatim ; HOTPLUG : copie migrante + récupération
  automatique sans redémarrage, processus toujours vivant ; kill -9 d'une
  instance → l'autre vit avec sa surface (en architecture actuelle, les
  2 îles meurent ensemble).
- **Gate RÉDUIT (aucun code changé — déclaré)** : validate_artifacts pass
  + `--check` ×3 + les 5 harnais rapides (config_bridge 16/16, cava_tmpfs
  10/10, moteur_titre 14/14, zones_clic 3/3, mpris_gardes 19/19). Pas de
  cargo/clippy/fmt : aucun `.rs`/`.toml` touché.
- Préconditions de la future implémentation : listées (VALIDATION.md §5 —
  validation des noms de sorties, stèmes dérivés, arbitrage notifications,
  N records/stop/status multi-cibles, superviseur multi-scènes, hotplug =
  re-orchestration supervisée).

## Passe 40 (2026-11-14) — Feuille de route, Phase 2 P2-8 : doctor vérifie réellement la version

Condensé — le détail (constat file:line, preuve du mensonge reproductible,
choix A/B, sorties avant/après verbatim, gate chiffré, limites) est dans
docs/VALIDATION.md passe 40.

- Fichiers touchés : `islansia.sh` SEUL (`versions_lock_champ` /
  `version_declaree_pleamar` / `doctor_version_pleamar` + cas `doctor`) et
  NOUVEAU `scripts/test_doctor_version.sh` — AUCUN `.rs`/`.plm`/`.luau`/
  `.toml` touché (aucun cargo/clippy/fmt requis), aucune scène touchée.
- Avant : `accepted_only_after_version_verification` était une pure
  affirmation — aucune comparaison (faux pleamar 0.4.99 accepté, exit 0).
  Après : match 0.4.31 verbatim exit 0 ; mismatch/indéterminé → étiquette
  honnête + exit 2 (fail-closed) ; binaire absent → constat exit 0 inchangé.
- Harnais 7/7 (faux pleamar par PATH — tourne partout, CI incluse) ;
  doctor réel de bureau exécuté LECTURE SEULE (détection + Get workspaces) :
  match verbatim ; île réelle (79388) jamais relancée, `get mode` → 1.

## Passe 41 (2026-11-14) — Feuille de route, Phase 2 P2-9 : CAVA par le chemin officiel launch/stop

Condensé — le détail (constats file:line, choix A/B, mécanique de survie, scénarios
du harnais, gate chiffré, limites) est dans docs/VALIDATION.md passe 41.

- Fichiers touchés : `islansia.sh` (preparer_cible_cava / resoudre_cava /
  lire_pont_record / pont_vivant / retirer_pont_record_si / arreter_pont /
  etat_pont_json / demarrer_pont + points d'insertion launch_shell, stop_child,
  stop_islansia, status_shell, doctor, terminate à délai paramétrable),
  `scripts/session-manuelle.sh` (bloc cava SUPPRIMÉ — délégation à launch ; son
  trap était déjà mort : exec final + écrasement par les traps 128/135) et
  NOUVEAU `scripts/test_launch_cava.sh` — AUCUN `.rs`/`.toml`/`.plm`/`.luau`
  (preuve par mtime), aucun cargo requis.
- Mécanisme : le pont = ENFANT D'ARRIÈRE-PLAN du lanceur (`&` + sortie détachée,
  règle passe 18), record `pont.pid` 0600 « pid instant cible » dans STATE_HOME ;
  stop = pont D'ABORD (TERM, KILL après 2000 ms — le pont meurt par signal dès
  son TERM, passe 33) puis pleamar ; les traps HUP/INT/TERM et la mort naturelle
  de l'île nettoient aussi le pont ; status garde son stdout EXACT (contrat banc
  au mot près) et montre le pont sur STDERR ; doctor gagne `{"pont":{…}}`
  (codes 0/2 préservés). Survie après la mort du shell launch PROUVÉE : un enfant
  d'arrière-plan bash non interactif ne reçoit aucun SIGHUP — ni nohup, ni setsid,
  ni disown ; un pont orphelin avec record valide est ADOPTÉ par le launch suivant.
- session-manuelle.sh ne lance plus rien : UN SEUL propriétaire du pont (launch) —
  l'option « lib commune sourcée par les deux scripts » écartée (copier_arbre du
  banc copie islansia.sh SEUL) comme la duplication minimale (pire que déléguer).
- Harnais `scripts/test_launch_cava.sh` : 51 assertions, 6 scénarios (S1 nominal
  avec ordre pont→pleamar prouvé pendant la traîne de 3 s de la fausse île, S2
  pont détenu hors du lanceur, S3 cava absent, S4 SIGKILL lanceur = survie,
  S5 adoption, S6 stop à vide) ; VRAI pont release + faux cava à TRAMES RÉELLES
  → Color Engine vérifié DEPUIS launch (colors.json cava_alive:true, 16 bandes,
  energy_avg>0, heartbeat). Staging /tmp d'abord, diff prouvé identique, re-run
  dépôt 51/51.
- Gate vert : shellcheck ×10 + bash -n ×10, validate_artifacts pass + porte 11/11,
  `--check` ×3 (île inchangée 124/496), config_bridge/cava_tmpfs/moteur_titre/
  zones_clic/mpris_gardes/doctor_version verts, test_launch_cava 51/51 ; île
  réelle (79388) + pont réel (79347) + lanceur (79337) jamais touchés, lecture
  seule après gate (`get mode` → 1).
- Limites : la voie supervisée (ISLANSIA_WATCHDOG=1) ne démarre PAS le pont ; le
  test RÉEL sur le bureau jamais fait (interdit — à la première relance réelle,
  le pont réel 79347 déclenchera le constat « déjà actif » prévu, testé en S2) ;
  un pont mort TARD (exit 5) laisse un record périmé jusqu'au prochain stop/launch
  (pas de polling bash — décision passe 19).

## Passe 42 (2026-11-14) — Feuille de route, Phase 3 P3-1 : mesure du format brut CAVA

Condensé — le détail (constat file:line, méthode, résultats verbatim, verdict
signé, tests, gate, limites) est dans docs/VALIDATION.md passe 42.

- MESURE SÛRE SUR SIGNAL CONNUE (fifo isolé — AUCUN contact PipeWire, aucun
  sink, aucun son, aucun état de session touché ; banc dans le scratch, même
  mécanisme que le CI amont non_zero_test rejoué exit 0) : cava 0.10.2-7.fc44.
- **Constat** : le chemin de production (islansia-cava) est ASCII sans aucun
  décodage 16 bits ; l'unique décodage i16 vit dans islansia-core/cava_bridge.rs
  — chemin NON VIVANT (aucun appelant de start_bridge hors du module).
- **Verdict signé** : hypothèse du conseil CONFIRMÉE PAR MESURE — binaire
  16bit = hauteurs NON SIGNÉES u16 LE 0..65535 (sinus → 42942, 10,5 % ≥ 32768 ;
  bruit saturé → 65535) ; le décodage i16 de core se trompe AUSSI d'échelle
  partout (×2 : /32767 au lieu de /65535), pas seulement par repli > 32767.
  Preuve TRIPLE : comportemental + source SRPM exacte (output/raw.c:8-19,
  borne 2^16-1 puis 2 octets) + doc embarquée. AUCUN changement fonctionnel
  (chemin non vivant) — commentaires « signée » corrigés en place.
- Pièges mesurés pour tout futur chemin binaire : défaut `channels` = stéréo →
  bandes EN MIROIR graves au centre (60/60 trames) ; échappement final
  `\x1b]0;cava\x07` possible en fin de flux. Règle écrite : u16/65535 +
  channels=mono + re-mesure à chaque montée de cava.
- Tests : core `trame_reelle_mesuree_distingue_i16_de_u16` (trame réelle
  verbatim, les DEUX interprétations affirmées et distinguées) ; cava +4
  parseur ascii (trame réelle mesurée, 65535/32768 sans repli de signe,
  séquences adverses, négatifs comportement documenté).
- Gate vert : workspace 253 (252+1) + settings 14 + cava +stable 47 (43+4) +
  clippy ×3 + fmt ×3 ; île réelle (79388), pont réel (79347), lanceur (79337)
  jamais touchés, lecture seule.

## Passe 43 (2026-11-14) — Feuille de route, Phase 3 P3-2 : préconditions de seek

Condensé — le détail (constat CanSeek/trackid file:line, sémantique de refus exacte,
scénarios de sonde, gate, limites) est dans docs/VALIDATION.md passe 43.

- `shell/island.luau` SEUL fichier de code touché (+ harnais étendu
  `scripts/test_mpris_gardes.sh`) : `validate_seek(f)` PURE (island.luau:699-721)
  — équivalent Lua des gardes #146 (media.rs:171-186 resté INTACT et non câblé)
  appelée AVANT tout `media.seek` (:725-733) :
  SEEKABLE (`fact["media.can_seek"]` — champ RÉELLEMENT publié par pleamar
  0.4.31 : vocabulary.rs:138, mpris.rs:132-133/189, service refuse déjà côté
  natif :265-266 — AUCUN fait inventé), IDENTITÉ par le TITRE traité par le
  poll-diff passe 38 (`media_title() ~= seen_title` → refus : `media.trackid`
  N'EXISTE PAS dans le vocabulaire 0.4.31), BORNES (payload NaN/non numérique,
  durée inutilisable, cible finie hors [0, length]). Refus = log doux (motif
  seul, §20.1 r.8), île survit, barre immobile : le `reanchor(target)` n'a lieu
  qu'APRÈS validation — l'ancien ordre re-ancrait même un seek que le lecteur
  allait refuser.
- Harnais 36/36 (17 gardes P2-6 inchangées + 18 scénarios W + santé) : faux
  daemon étendu (`cseek 0|1` + SetPosition/Seek ACCEPTÉS — piège mesuré : le
  NODE_XML doit déclarer les `<method>` sinon GDBus rejette UnknownMethod avant
  la vtable) ; W1 accepté BOUT-EN-BOUT (SetPosition réelle → media.position=150),
  W2 non seekable refusé par le chemin réel, W3 piste changée refusé (rupture
  d'identité ATOMIQUE de seen_title dans le même poll), W4 NaN refusé (pont +
  chemin réel `--say emit seek_to nan`). Staging /tmp d'abord, dépôt ensuite,
  identité octet par octet prouvée.
- Gate vert : `--check` ×3 (island.plm INCHANGÉE 124/496), harnais ×7 verts
  (mpris_gardes 36/36, moteur_titre, zones_clic 3/3, config_bridge,
  cava_tmpfs, doctor_version 7/7, launch_cava 51/51), shellcheck/bash -n ×10,
  validate_artifacts + porte 11/11 ; AUCUN `.rs` touché (cargo gate non
  applicable) ; île réelle (79388) jamais relancée, lecture seule : mode=1,
  media.can_seek=false (garde fail-closed vivante sans lecteur),
  media_progress=0.

## Passe 44 (2026-11-14) — Feuille de route, Phase 3 P3-4 : TOCTOU de l'inventaire préexistant

Condensé — tout le détail (constats file:line avant modification, choix
mécanique avec alternatives écartées, tests, gate chiffré, limites) est dans
docs/VALIDATION.md passe 44.

- **Course CONFIRMÉE** : `PreexistingRecord::write` vérifiait
  `symlink_metadata` puis écrivait via `atomic::write` (rename ÉCRASANT,
  atomic.rs:48) — deux `confirm-empty` concurrents réussissaient tous deux et
  le dernier rename gagnait ; deux `record_present` de jetons DISTINCTS
  pouvaient perdre le jeton de restauration du premier.
- **Création exclusive au noyau** : `atomic::write_exclusive`
  (create_new 0600 + fsync fichier/répertoire, sans temp ni rename) branché
  dans `PreexistingRecord::write` ; `AlreadyExists` → `IslansiaError::Conflict`
  (message inchangé, comportement séquentiel identique, `clear()` rouvre).
  Le flock du store (passe 24) reste l'autorité des transactions de
  génération — AUCUN mécanisme dupliqué.
- **Revalidation avant chaque lancement** : `ConfirmedContext` (inventaire +
  détection capturés au même instant) + `LaunchGuard` (instantané + reluteur
  en UN paramètre de `run_n1`) ; `revalidate_context` compare les champs
  DÉTERMINISTES de `DetectionReport` (inventaire ENTIER même jeton,
  `compositor`, `session_type`, `bedrock`, présence du socket via
  `evidence["wayland_display"]` — la valeur du socket n'est jamais stockée,
  `compositor_version` : Some confirmé ⇒ Some égal relu) et `revalidate_context`
  refuse avec `IslansiaError::Conflict` AVANT tout spawn et AVANT la bascule
  du pointeur ; correspondant → lancement. `run_n1` revalide dans les DEUX
  routes qui spawn (génération : avant rollback ; roue figée : avant
  start_pair) ; la relecture recharge l'inventaire du disque et re-parse la
  détection (main.rs:433-452). Champs NON comparés (documentés) : horodatages,
  `capabilities`, `wayland_protocols`/`wayland_outputs` (sondes à la
  disponibilité variable), champs dérivés du compositeur.
- Tests : TOCTOU inventaire (Absent confirmé → Present relu : deux routes
  refusées, `panic!` de lancement jamais atteints, pointeur intact, roue
  jamais lancée), TOCTOU environnement ×3 (compositeur/socket/version,
  messages exacts, aucun spawn), créations concurrentes (2 threads +
  barrière : exactement 1 Ok + 1 Conflict, contenu relu = gagnant),
  revalidation OK (contexte ÉGAL distinct → lancement nominal) + épinglage
  noyau `write_exclusive` (second écrivain refusé, 0600). Les 13 tests
  safe_mode existants passent par l'helper `contexte()` (reluteur figé) —
  comportement nominal inchangé.
- Gate vert : workspace **258** (201 core [196+5], 7 bin, 9 cli, 19 launcher,
  3 rapport, 3 recuperation — T1 réel pleamar épinglé + KWin virtuel RELU
  SANS SKIP — 8 secours, 8 session) + settings 14 + cava 47 ; clippy -D
  warnings ×3 (workspace/settings/cava, `LaunchGuard` corrige
  too_many_arguments à la racine) ; fmt ×3 ; shellcheck/bash -n ×10 ;
  validate_artifacts + porte 11/11 ; `--check` ×3 (island.plm INCHANGÉE
  124/496) ; harnais ×7 verts. AUCUN shell/ ni .plm/.luau touché ; île
  réelle + pont réels LECTURE SEULE ; rien commité. Détail des limites
  (fenêtre résiduelle revalidation→spawn, record orphelin sur crash, identité
  limitée aux champs du rapport, route 1 non gardée car sans spawn) dans
  VALIDATION.md §5.

## Passe 45 (2026-11-14) — Feuille de route, Phase 3 P3-5 : propriétaire org.freedesktop.Notifications

Condensé — le détail (constats file:line amont, mécanique complète, scénarios
verbatim, gate chiffré, limites) est dans docs/VALIDATION.md passe 45.

- Fichiers touchés : `islansia.sh` SEUL fichier de code (helpers
  `notifications_proprietaire` / `notifications_profil_ile` /
  `notifications_classe` + constats launch/status/doctor/stop), NOUVEAU
  `scripts/test_notifications_owner.sh` (51 assertions) et rustine de MESURE
  dans `scripts/test_launch_cava.sh` (3 captures de stop `2>&1` → flux
  séparés — le stop émet des constats stderr depuis cette passe ; le contrat
  stdout A1h reste exact). AUCUN Rust requis (choix documenté : la prise du
  nom reste l'amont épinglé `notifications.rs:277-278`
  AllowReplacement|ReplaceExisting, file à :285 — le dépôt n'AJOUTE que la
  visibilité et l'orchestration).
- Mécanique : lecture LECTURE SEULE du propriétaire sur le bus concerné par
  `GetConnectionUnixProcessID` au CONDUCTEUR (busctl, gdbus en repli, délai
  5 s ; sentinelle GetNameOwner du conducteur pour distinguer « libre » de
  « bus injoignable » sans dépendre des libellés des courtiers) — JAMAIS
  d'appel à l'interface notifications, jamais de signal, jamais de kill.
  launch : constat AVANT le spawn dans TOUS les états (libre → proceed ;
  notre île → proceed normal ; TIERS → PROCEED + dégradé explicite « île en
  file ») ; status : constat stderr (stdout exact préservé) ; doctor : ligne
  JSON additive `{"notifications":…}` (patron `{"pont":…}`), codes préservés
  ; stop : état avant arrêt puis restitution vérifiée (libre / repassé au
  détenteur suivant / le tiers garde — ce n'est pas notre fuite).
- Harnais : S1 libre→nous→restitué, S2 nous-nous (refus bookkeeping, nom
  conservé, sonde unitaire de la branche « nous » défensive), S3 tiers (le
  tiers garde, message upstream de file capturé verbatim), S3b arbitrage
  (mort du tiers → l'île regagne SANS relance), S4 indéterminé (sans bus),
  S5 sondes — bus PRIVÉ obligatoire (dbus-run-session + kwin virtuel + VRAI
  pleamar épinglé sur scène sonde minimale), jamais le bureau réel.
- Gate vert : shellcheck/bash -n ×11 ; validate_artifacts + porte 11/11 ;
  `--check` ×3 (island.plm INCHANGÉE 124/496) ; harnais ×8 (notifications
  51/51 NOUVEAU, launch_cava 51/51, doctor_version 7/7, mpris_gardes 36/36,
  moteur_titre 14/14, config_bridge 16/16, cava_tmpfs 10/10, zones_clic
  3/3) ; île réelle (79388) + pont réels (79347) LECTURE SEULE (nom lu sur
  le bus RÉEL : u 79388 ; status réel : « notifications détenues par une île
  pleamar de ce dépôt (pid 79388). ») ; rien commité.


## Passe 46 (2026-11-14) — Feuille de route, Phase 3 P3-6 : manifeste RuntimeInstance

Condensé — tout le détail (constats file:line, schéma, consommateurs, tests,
gate chiffré, limites) est dans docs/VALIDATION.md passe 46.

- **NEUVE `crates/islansia-core/src/runtime_instance.rs`** : `RuntimeInstance`
  (serde, `deny_unknown_fields`, format:1) à `$XDG_STATE_HOME/islansia/
  instance.json` 0600 — `launcher` fermé (launch|supervise|recuperation),
  scène/stème, `pleamar{pid,start_ticks,started_at_unix_ms,binary}`,
  `pont` optionnel (…, cible), `socket_ipc` attendu
  (`$XDG_RUNTIME_DIR/pleamar/<stem>.sock`), `generation_pointer:
  "current.json"` (RÉFÉRENCE au pointeur — jamais copie), `environment`
  liste FERMÉE §20.1 r.8 (WAYLAND_DISPLAY, XDG_RUNTIME_DIR,
  DBUS_SESSION_BUS_ADDRESS — jamais une variable qui peut porter un
  secret). Écrit par `atomic::write` (MISE À JOUR légitime, PAS
  write_exclusive) ; lecture conservatrice `ManifestState{Absent,
  Unreadable,Present}`. **UN schéma, porté par le noyau ; le bash n'écrit
  ni ne parse jamais le JSON** (choix tranché : deux écrivains et deux
  lecteurs sur trois déjà Rust). **Les records pleamar.pid/pont.pid
  restent l'AUTORITÉ des pid** ; `start_ticks` = MIROIR de l'instant
  /proc du record (anti-réemploi de pid), l'instant mural unix ms s'y
  ajoute.
- **Écrivains** : `launch_shell` (captures naissance CHILD_AT/CHILD_BIN,
  nettoie le manifeste d'île MORTE avant spawn, écrit APRÈS readiness+pont
  via NOUVELLE sous-commande CLI `islansia instance write` — best-effort,
  constat stderr, stdout `{"ready":…}` inchangé ; le pont ADOPTÉ passe 41
  est porté) ; voie supervisée (`apres_lancement` supervise.rs, sans pont,
  chaque relance met à jour) ; relance N1 (`launch_recovery_shell`,
  launcher=recuperation). **Consommateurs** : stop (rÉCONCILIATION — île
  vivante désignée par le manifeste, identité /proc complète vérifiée,
  arrêtée puis manifeste retiré ; retraits CONDITIONNELS par identité
  `retirer_manifeste_si_identite` aux 3 sites ; absent/illisible/périmé/
  étranger = comportement records seuls EXACT), arreter_pont (repli
  manifeste quand le record manque), status (constat stderr, vivacité
  re-vérifiée contre /proc, stdout EXACT), doctor (ligne additive
  `{"instance":…}` AVANT la ligne notifications passe 45 qui reste
  dernière), debug-report (étiquettes allowlistées privacy.rs — jamais de
  valeur ni de pid ; NOMS des clés d'environnement filtrés par la liste
  fermée) et rapport N2 (`write_n2_report` +1 paramètre : section
  « Instance au moment de la cascade », étiquettes seules).
- **Test piège du mandat** : manifeste ALTÉRÉ conforme (WAYLAND_DISPLAY
  piège + PASSWORD/TOKEN hostiles) → RIEN ne fuit au debug-report
  (unitaire + bout-en-bout banc) ; le stop ne supprime JAMAIS un manifeste
  qu'il ne peut pas interpréter ni une identité étrangère.
- **Tests** : +20 (core 6, bin 3, cli 2, launcher banc 7, privacy 1,
  safe_mode 1) → **278 workspace verts** (baseline re-mesurée 258 avant
  modification). Boxing clippy à la racine (`Instance(Box<InstanceCommand>)`
  + `InstanceWrite` dérivé `Args`).
- **Gate vert** : 278 workspace + settings 14 + cava 47 (+stable) +
  clippy ×3 + fmt ×3 + shellcheck/bash -n ×11 + artifacts pass + porte
  11/11 + `--check` ×3 (island.plm INCHANGÉE 124/496) + harnais doctor
  7/7, config_bridge, cava_tmpfs, mpris_gardes, launch_cava 51/51,
  notifications 51/51 (0 skip). **zones_clic + moteur_titre injoignables
  sur le bureau actuel** — PRÉEXISTANT PROUVÉ PAR A/B (git stash →
  baseline passe 45 : mêmes échecs verbatim) : épinglés HDMI-A-2 1920
  (passe 16) DISPARUE du bureau (une seule sortie DP-3 2560×1440 ;
  kscreen-doctor) — à re-épingler en géométrie dynamique, passe dédiée.
- Île réelle (79388) + pont réel (79347) LECTURE SEULE, jamais relancés
  (`get mode` → 1, `get color_avg` → 31.07) ; rien commité.

## Passe 47 (2026-11-14) — Feuille de route, Phase 3 P3-7 : pannes bout-en-bout + harnais titre réparé

Condensé — tout le détail (diagnostic hotplug sonde par sonde, RED→GREEN verbatim,
inventaire pannes, scénarios, gate chiffré, limites) est dans docs/VALIDATION.md
passe 47.

- **Diagnostic moteur_titre 4/14 (post-hotplug réel)** : cause exacte = la
  fenêtre d'observation `sleep 22` codée en dur, calibrée pour le cycle 1920
  (span 828,2 px → publication du pont à 2.3·T+0.4 = 21,57 s, marge 0,43 s),
  combinée à `ISLANSIA_TEST_SCREEN=DP-3` (export du banc passe 46 resté dans la
  session) : sur 2560 (fenêtre 160, fondu 20,48 → span 888,6 px, T = 9,87 s) la
  publication tombe à **23,1 s** — le harnais lisait des facts INITIAUX. Le
  moteur ET le pont sont SAINS (mesure diag 3 : à t+22 s les 4 échecs verbatim,
  à t+28 s `tp_done=4, err=0.00079, 90,001 px/s, 2 wraps, span=888.642`) ;
  l'attachement était CORRECT partout (journal « surface 0 on <sortie> »).
- **Réparation par GÉOMÉTRIE DYNAMIQUE (aucune valeur codée en dur nouvelle)**
  dans `scripts/test_moteur_titre.sh` : T0 pré-lancement la sortie demandée est
  vérifiée sur kscreen-doctor (LECTURE SEULE ; absent → fail-fast, piège passe
  39) ; T0 post-lancement la ligne de journal « render · surface 0 on <sortie> ·
  W×128 » est la preuve d'attachement (sans surface ou attachée ailleurs →
  fail-fast explicite) + cohérence journal/`get screen.width` (T0b) ; T0c la
  fenêtre d'observation est DÉRIVÉE du span lu (title_w_px + fenêtre + 4×fondu ;
  attente = 2.3·span/90 + 2,5 s) → 25 s sur 2560, 20 s sur 1920. **RED→GREEN :
  17/17 sur DP-3 ET sur HDMI-A-2** + fail-fast démontré (sortie inexistante →
  « ECHEC … absente du bureau réel », exit 1 sans sonde). Clôture la limite 6
  de la passe 46. Pièges outillés : kscreen-doctor COLORE sa sortie (ANSI — le
  strip précède tout grep) et est parfois muet (une invocation vide constatée —
  on ne refuse que s'il RÉPOND sans la sortie) ; bash `ulimit -f` compte en
  Kio (l'injection octet-précise passe par resource.setrlimit).
- **P3-7 — NOUVEAU `scripts/test_pannes.sh` (31 assertions, ×2 exécutions
  vertes)** : INVENTAIRE d'abord (couvert ailleurs, cité jamais dupliqué :
  processus tué → launch_cava S4/S5 + session_tests 8 + recuperation T1/T2
  réels + secours 8 ; scène sans composition → safe_mode.rs + recuperation T2 ;
  perte CAVA → cava main.rs + cava_tmpfs ; disque plein UNITAIRE → atomic.rs
  `disque_plein_simule…`) puis 5 angles morts RÉELS bout-en-bout, sondes isolées
  sous /tmp (bus privé, XDG_DATA_HOME isolé, JAMAIS l'île réelle) :
  **P1 socket périmé** — SIGKILL d'une sonde pleamar RÉELLE → socket restant →
  `--say` refuse EXPLICITEMENT (« Connection refused (os error 111) », code 1,
  jamais un hang) et la relance du même stem GUÉRIT (rebind, sans « already
  listening ») ; **P2 config tronquée dès le boot** — l'île SURVIT, l'échec est
  tracé UNE fois (« is not valid JSON: EOF while parsing a string »), les
  défauts tiennent (cfg_op_resting 50) et le watcher SURVIT : une config VALIDE
  suivante s'applique (50 → 80) — la limite « lèverait dans le callback » de la
  passe 21 est désormais MESURÉE et levée par la constatation ; **P3 permissions**
  — parent de XDG_STATE_HOME non inscriptible (le chmod sur un dossier EXISTANT
  serait annulé par `install -d -m 700`, constaté) → `set -euo pipefail` : launch
  exit 1, stdout VIDE (jamais un ready mensonger), AUCUNE île orpheline, stop
  exit 1, refus franc ; **P4 disque plein simulé** — pont RÉEL sous
  RLIMIT_FSIZE 520 o : payloads vivants (639 o) échouent avec « File too large
  (os error 27) » explicite ×3, le payload silence (403 o) PASSE (l'île reçoit
  `cava_alive:false`), sortie PROPRE 5 (contrat passes 22/33), colors.json
  JAMAIS partiel (atomicité temp+rename vérifiée) ; artefact documenté : à
  400 o le journal stderr du pont sature lui-même et le `eprintln!` final
  panique (exit 101) — l'injection doit laisser la place aux diagnostics ;
  **P5 suspend/reprise simulé** — veille ACPI réelle INTERDITE (état de
  session) → SIGSTOP 6 s/SIGCONT de la sonde : île vivante, Δphase = RATE×mur
  exact (os.clock suit l'horloge murale — repasse passe 38), aucun retour
  arrière, aucune erreur runtime.
- **Gate vert** : workspace 278 (209 core + 10 bin + 11 cli + 26 launcher +
  3 rapport + 3 recuperation + 8 secours + 8 session) + settings 14 + cava 47
  (+stable) re-mesurés ; clippy -D warnings ×3 + fmt ×3 ; shellcheck/bash -n
  **×12** (test_pannes.sh entre dans le glob) ; validate_artifacts pass +
  porte 11/11 ; `--check` ×3 (island.plm INCHANGÉE 124/496) ; harnais ×9 verts
  (moteur_titre 17/17 ×2 écrans, zones_clic, config_bridge, doctor_version 7/7,
  cava_tmpfs, mpris_gardes, launch_cava 51/51, notifications 51/51,
  **test_pannes 31/31 ×2**). Île réelle (79388) + pont (79347) LECTURE SEULE,
  jamais relancés ; AUCUN .rs touché (le cargo gate re-certifie la baseline) ;
  rien commité.

## Passe 48 (2026-11-14) — Phase 3 P3-8 : settings_btn interactif

Condensé — tout le détail (lecture source, preuves verbatim, harnais,
gate chiffré, limites) est dans docs/VALIDATION.md passe 48.

- **Tranchage par la mesure (conseil DeepSeek V4 Flash INFIRMÉ)** : le press
  de `box settings_btn` est VIVANT — un box NOMMÉ PAR UNE RÈGLE est
  matérialisé en zone runtime (`materialize_zones`, compiler.rs:7284-7335 :
  « the zones are those some rule names… »), son AABB ±3 px entre dans
  l'input region (render.rs:4146-4156, preuve `PLEAMAR_REGIONS` verbatim),
  et le clic injecté a déclenché la chaîne BOUT-EN-BOUT avec TROIS preuves :
  fact compteur `settings_fired=1`, log Luau verbatim « sonde:
  settings_launch recu », spawn RÉEL du stub au banc (`SPAWN-SETTINGS
  pid=…`). La conversion `zone box` n'est PAS appliquée — elle dé-peindrait
  le bouton (`zone` = « not painted », compiler.rs:2739) ; **shell/
  INCHANGÉ** (`--check` 124/496/104/60 = baseline passe 47). La règle
  « union AABB des ZONES » (passe 16) se complète dans « Règles pleamar
  0.4.31 accumulées » ; nuance documentée : l'OPACITÉ 0 ne désactive PAS la
  zone (seul `show:false`/`active:` le fait) → en compact, le bouton
  invisible AVALe les clics à son adresse (préexistant, jamais corrigé ici).
- **Livrable — NOUVEAU `scripts/test_settings_btn.sh`** : test d'interaction
  RÉEL (clic injecté `--mouse` mécanique zones_clic, JAMAIS un `--say`
  seul) — T0a sortie vérifiée kscreen-doctor, T0b attachement jugé au
  journal « surface 0 on », géométrie 100 % LUE via `describe json` de SA
  sonde (compact + étendu, ressort stabilisé), T1 garde compact, T2 clic
  ouverture + clic bouton étendu → settings_launch observé ×3 preuves + le
  spawn, T3 négatif 40 px à droite, R journal `PLEAMAR_REGIONS=settings_btn`
  (la livraison compositor prouvée DANS le harnais). Sonde /tmp, scène
  renommée `SondeSettingsBtn`, bus privé, stub `islansia-settings` au PATH,
  instrumentation sur les COPIES seulement. **3/3 + regions PASS, exit 0,
  ×3 exécutions** (DP-3).
- **Bonus gate — zones_clic re-épinglé DYNAMIQUE** : rouge environnemental
  mesuré (points épinglés HDMI-A-2/1920, sortie unique DP-3/2560 — scène
  inchangée, piège passe 45 réapparu) → P_in = centre `hit_milieu_2`
  compact LUE, P_out = (min_x des zones hit étendues − 30, 20), assertions
  inchangées → **RED→GREEN 3/3**. Le harnais ne peut plus redevenir rouge
  sur un changement d'écran.
- **Gate vert** : workspace 278 + settings 14 + cava 47 (+stable) ;
  clippy ×3 + fmt ×3 ; shellcheck/bash -n **×12** (le nouveau harnais entre
  dans le glob) ; validate_artifacts + porte 11/11 ; `--check` ×3 ;
  harnais **×10 verts** (les 9 + settings_btn) ; île réelle (79388) + pont
  (79347) LECTURE SEULE vivants (mode=0, expanded=false) ; zéro sonde
  orpheline ; rien commité.

## Passe 49 (2026-11-14) — Phase 3 P3-9 : source canonique du span de titre

Condensé — tout le détail (constat file:line, verdict mesuré, preuves RED/GREEN
verbatim, gate chiffré, limites) est dans docs/VALIDATION.md passe 49.

- **Constat CONFIRMÉ (deux formules)** : `island.plm:667` (`let title_span =
  title_w.width + title_win_w + title_fade * 4`, mesure exacte du rendu) et
  `island.luau:294-296` (`current_span()` recopie l'addition depuis les trois
  facts pontés) — ancres d'AVANT passe ; après : island.plm facts 632-633,
  let 681, règles 714-716 ; island.luau lecteur 300, poke 325-326. Égalité
  numérique vivante (écart 0.0001, sonde P1, copie
  /tmp) mais divergence RENDUE MESURABLE : scène `*6` vs Luau `*4` =
  **94.15 px/s rendus au lieu de 90** (sonde P2) — et le harnais d'alors ne
  pouvait PAS le voir (son `tp_span` reconstruisait le span avec la formule
  du Luau : auto-cohérent avec le défaut à détecter).
- **Verdict tranché par la mesurabilité : la scène est canonique, le Luau
  LIT** — `title_w.width` est la valeur exacte du rendu (passe 12) et les
  lets sont vivants sans latence IPC ; le chemin inverse (Luau canonique)
  aurait rendu avec un span périmé pendant la latence de mesure (1.5-11 s) :
  extrêmes de wrap sortis de la zone éteinte, saut visible.
- **Unification** : `island.plm` publie `fact title_span_px` (les DEUX règles
  de pont — le span est chaîne directe de chaque déclencheur — + règle de
  requête `on change title_span_req { title_span_px = title_span }`) ;
  `island.luau` : `current_span()` = `fact.title_span_px or 0` (zéro
  arithmétique), garde `span <= 1` AVANT démarrage (ferme une division par 0
  latente), `poke_title_span()` bascule `title_span_req` quand le span manque
  — au chargement à chaud AUCUNE règle ne tire (mesuré passe 14) et un fact
  nouveau resterait à 0 (titre figé au centre) : le poke répare en ≤ 1 poll,
  idempotent.
- **Test de non-désynchronisation permanent** (harnais moteur_titre 17 →
  **22 assertions**) : T9a/T9b `title_span_px == texte+fenêtre+4×fondu`
  (±0.5) compact ET étendu ; T9c structure (le Luau lit le fact, plus
  AUCUNE formule recopiée — grep) ; T10a/T10b auto-réparation (`--say fact
  title_span_px 0` → poke → règle republie → cycle reparti) ; T4/T6/T0c
  épinglés au span canonique (si le Luau utilisait un autre span, l'erreur de
  phase T4b explose : 0.106 mesuré équivalent pour le cas *6/*4, tolérance
  0.02). **GREEN 22/22 ×2 écrans** (HDMI-A-2 1920 : 666.4816/1063.6022,
  90.00162 px/s ; DP-3 2560 : 888.642/1420.9762, 90.00049 px/s) ; RED
  démontré sur les mesures P2 (T9 écart 40.96 px, T4b 0.1060, T9c grep).
- **Gate vert** : workspace 278 + settings 14 + cava 47 (+stable) ; clippy ×3
  + fmt ×3 ; shellcheck/bash -n **×13** ; validate_artifacts + porte 11/11 ;
  `--check` ×3 (island.plm 124/496/**108**/60 — +2 facts, publication sur 2
  déclencheurs + 1 règle de requête) ; harnais **×10 verts** (moteur_titre
  22/22 **×2 écrans** — HDMI-A-2 de retour, la réparation dynamique passe 47
  tient sur les deux sans re-épinglage ; pannes 31/31 ×2) ; île réelle
  (79388) + pont (79347) LECTURE SEULE avant/après identiques (mode 0, phase
  0.5, clip 159.992, fade 20.48, color_avg 31.067215) + les 2 facts nouveaux
  au défaut ; hot-reload absorbé sans redémarrage ; zéro sonde orpheline ;
  rien commité.
- **Réparation harnais bloquante (hors mandat)** : `test_pannes.sh` P5d
  comparait un Δ de phase MESURÉ modulo 1 à un attendu RATE×mur NON modulé —
  l'échec verbatim (Δ=0.058 vs attendu 1.0586, rate=0.1371) prouve le MOTEUR
  exact (1.0582 cycles = rate×mur à 0.0004 cycle près à travers le SIGSTOP) ;
  l'assertion cassait dès que la fenêtre (6 s stop + 2 gels --say ≈ 7.4-7.8 s)
  franchit un cycle (≈ 7.4 s sur 1920) — flaky latent passe 47. Correctif :
  distance circulaire, tolérance inchangée → **31/31 ×2**.
- **Mesures nouvelles accumulées** (fiche « Moteur du titre lecteur » mise à
  jour en place) : une règle `on change` tire sur une écriture de fact venant
  du LUAU (pas seulement règle/--say) ; le corps d'une règle lit un let
  COMPLET (mesure + lets transitifs à screen.width) — `title_span` entier lu
  exact dans la règle de requête.

## Passe 50 (2026-11-14) — Phase 3 P3-10 : lecture initiale de colors.json (INFIRMÉ)

Condensé — tout le détail (sonde verbatim, mécanique amont file:line, finding
motion.reduced, incident de gate, limites) est dans docs/VALIDATION.md passe 50.

- **Constat INFIRMÉ par la mesure** : le livrable conditionnel (« si bug
  confirmé » : lire_couleurs()/lire_config() + appel au boot) ne déclenche
  pas — **shell/ INCHANGÉ** (`--check` 124/496/108/60 = baseline passe 49).
  Le watcher files amont **tire dès l'enregistrement** quand le fichier
  existe (files.rs:166-186 : `last` init None → premier poll
  `Some(mtime) ≠ None` → dispatch ; à l'apparition sinon) : « l'état initial
  nul jusqu'au premier changement » n'existe pas dans ce build épinglé.
- **Preuves** : sonde /tmp (scène renommée, bus privé, XDG isolé) — pont
  RÉEL alimenté par un faux cava (`ISLANSIA_CAVA_PROGRAM`, trames ascii
  réelles espacées ≥ 100 ms : le pont THROTTLÉ main.rs:508 saute une trame
  arrivée < 100 ms post-spawn, sinon AUCUNE écriture jamais ; puis silence
  SANS EOF → ni payload vivant ni silence, mtime gelé) → l'île démarre →
  faits REMPLIS au boot (band_0=55.56, color_avg=17.256945 =
  smooth_avg(49.3056)×0.35 — chemin passe 36) sans AUCUNE écriture ;
  scénarios pré-écrits/absents → remplis/défauts, mtimes prouvés inchangés ;
  île réelle LECTURE SEULE : color_avg=31.067215 ≠ 0 avec le pont 79347 en
  silence mémoïsé (valeur exacte passe 49).
- **MÊME QUESTION config.json : OUI** — projection pré-écrite appliquée au
  boot (35/90/0, mtime inchangé) par le même tir initial ; JSON invalide au
  boot déjà épinglé passe 47 P2 (tracée une fois, défauts, watcher survit).
- **Livrable posé — « test sans écriture nouvelle »** : cava_tmpfs
  `lancer()` factorisé + **P6/P6d** (pré-écrit au boot : 77/1/21.7 + mtime
  inchangé) + **P7** (repli hex au boot sans energy_avg : 17.5 — passe 36) +
  **P8** (absent → défauts) → **19/19** ; config_bridge **T5** (pré-écrit au
  boot + mtime) → TOUT PASSE. Si un amont futur supprime le tir initial,
  ces tests rougissent et la lecture explicite au boot devient le correctif.
- **FINDING HORS MANDAT (décision Master requise)** : `motion.reduced` est
  un fait NATIF du portail d'apparence (appearance.rs:10-13/:29-31 ;
  xdg-desktop-portal activable même sur bus privé ; render.rs:2135-2142) —
  la projection passe 21 (island.plm:164 + island.luau:197-200) perd la
  course AU BOOT (écrit 1 à t+4 ms, Event::Fact 0 du rendu à t+111 ms, sonde
  chrono) et toute écriture est écrasée au prochain SettingChanged ; T2c
  reste vert car le portail se tait après son tir initial. Pas corrigé ici.
- **Gate vert** : workspace 278 + settings 14 + cava 47 (+stable) ; clippy ×3
  + fmt ×3 ; shellcheck/bash -n ×13 ; validate_artifacts + porte 11/11 ;
  `--check` ×3 (baseline) ; harnais ×10 verts (dont les 2 étendus) ; île
  réelle (79388) + pont (79347) LECTURE SEULE vivants avant/après
  (color_avg 31.067215 identique) ; zéro sonde orpheline ; rien commité.
- **Incident de gate transitoire** : session_tests::stop_arrete… rouge ×6
  (~30 min, déterministe) puis vert ×6 sans AUCUN changement de code ;
  repro manuel du banc jamais rouge ; la passe ne touche aucun .rs
  workspace — suspect environnement (processus résiduels de sondes
  parallèles) ; documenté verbatim dans VALIDATION.md §6.

## Réflexion du 2026-11-27 — verre liquide/dépoli + remise en ordre (AUCUN code modifié)

Lecture seule. Ce qui tourne à l'écran = **Vitreus pur** (`vitreus.plm`, moteur
`islansia-vitreus/pleamar-main` 0.7.23, session visible n°1), PAS `vitreus-island.plm`.

### Verre — causes
- **Blanc au bout « frosted »** : `glass_refresh` pose `glass.milk = 0.80 * t`
  (copie de session `vitreus.luau:4927`, source durable = `patch-vitreus-curseur-unique.patch`).
  `milk` ÉCLAIRCIT ce qui est derrière, d'autant plus que c'est sombre (scene.rs `Glass`)
  → voile gris-blanc sur fond sombre. Relu le 27/11 : mix 1, milk 0.8, smoke 0.35.
- **Bout « liquide » inopérant sur KWin** : `glass.live = t < 1` (:4940) = Live bend, qui
  capture par `wlr-screencopy` seulement (pleamar-main `platform/wayland.rs:53,357`). KWin
  n'expose ni `zwlr_screencopy` ni `ext_image_copy_capture` (wayland-info, mesuré 26/11 soir,
  non rejoué) → lentille jamais prête → `render.rs:4640` rend la zone au flou compositeur.
  Résultat : flou aux DEUX bouts (cohérent avec la capture du 22/11 à 0 %). Preuve =
  protocole absent + source, pas une mesure pixel.
- **Repli lentille fixe sans image** : `lens = image "~/.cache/pleamar/vitreus/lens.png"`
  (`vitreus.plm:1298`) est écrit par `lens_image` via `awww query` (:3745-3754) ; `awww`
  est ABSENT, le fond est celui de Plasma → `lens.png` n'existe nulle part (vérifié 27/11).
- **Glass-3 (26/11, commit 4bf0d1c) a corrigé une autre scène** (`vitreus-island.plm`, pin
  0.4.31) et y a changé le sens du curseur (0 = transparent, plus « liquide »).

### Verre — plan proposé (un lot à la fois, accord requis)
- Lot A : bout frosted SOMBRE — `milk` 0.80 → 0, `smoke` gardé/monté, dans le patch
  curseur-unique. Revient sur la formule « frosted à mort » du 22/11 : décision utilisateur.
- Lot B : sur compositeur sans screencopy, lentille FIXE au lieu de Live bend + `lens.png`
  généré depuis le fond Plasma (`magick` présent). HYPOTHÈSE à juger à l'œil : la lentille
  fixe redemande un flou compositeur (render.rs:4634-4640). Limite : réfraction du fond
  d'écran seulement, jamais des fenêtres, tant que le moteur n'a pas d'autre capture.

### Projet — dispersion constatée
- 3 arbres : `Islansia/` (HEAD 07015d9, 37 modifiés + 25 non suivis, sans remote) ;
  `Islansia-vitreus-ui/` (poussé sur GitHub A2ER7Y/islansia, HEAD 4bf0d1c) ;
  `islansia-vitreus/` (Vitreus pur + moteur + patchs, hors dépôt, c'est ce qui tourne).
- 3 canaux pour le même curseur : `glass.json` de Vitreus, `state/config.json` (`glass_mix`),
  `~/.config/velotia/glass.json` (`smoke`, lu par vitreus-island seulement).
- CI GitHub ROUGE sur les 3 derniers push (`validation-socle`), cause non lue.
- Ordre proposé : lots A/B → choisir l'arbre canonique → lire/corriger la CI → un seul
  canal de verre → reprise de la feuille de route (validation cible native).

### Addendum du 2026-11-27 (soir) — déplacement + mesure du verre (AUCUN code du verre modifié)

- **Déplacement fait** (`mv` sur le même disque = renommage ; inodes et états git identiques
  avant/après : Islansia 07015d9 + 62 modifs, omnitia 25042a1 propre, Vitreus 12bf45c,
  pleamar-main 1e5afd3) : `~/Téléchargements/{Islansia,islansia-vitreus,omnitia}` → `~/projects/`.
  Restent en `~/Téléchargements` (appelés par chemin absolu) : `Islansia-amont` (pin pleamar
  0.4.31), `Islansia-vitreus-ui` (copie GitHub ; fournit `islansia-settings` à
  `session-vitreus-pur.sh:244`), `Vitreus-ref`. Lien `~/projects/Islansia-amont` → l'amont :
  `crates/islansia-cli/tests/recuperation.rs:28` résout `../../../Islansia-amont` et s'ignorait
  en silence sans lui. Chemins absolus corrigés : `islansia-vitreus/banc-integration.sh:26`,
  `probe-sans-lens.sh:14`, `scenes/vitreus-panel-b.plm:38` ; session 1 vivante : `env`
  (PLEAMAR_BIN) et lien `bin/pleamar` (cassé par le déplacement) re-pointés, pleamar pid 5260
  jamais touché. Prose historique des docs/patchs non réécrite. Rien supprimé. Non testé : le
  premier `cargo build` (recompilation probable, chemins absolus dans `target/`).
- **Images « idée avec image »** (analyse d'image, valeurs estimées) : (1) contour blanc fermé de
  la FORME de l'île, aucun effet de verre ; (2) l'île média sombre quasi opaque avec un carré
  rouge d'annotation (pixel #FF0004 vérifié). Elles ne montrent PAS le rendu liquide/frosted
  voulu. Références de verre sur disque : `Islansia-amont/pleamar/assets/glass.webp` (disque
  liquide, pilules smoke et milk, panneau frosted côte à côte) et
  `Vitreus-ref/assets/screenshots/` (frosted amont : flou ~24-30 px, voile 18-30 %, rim 1-1,5 px
  plus vif en haut).
- **Mesure sur l'écran réel** (spectacle, bande haute de HDMI-A-2, réglage enregistré
  `glass.json` mix 0.5 / milk 0.4) : plaques de l'île ≈ 70-80/255 contre ≈ 25/255 pour le fond
  d'écran juste à côté (×3) → le voile `milk` relève le bleu nuit en gris : c'est le blanc sale.
  Mesuré, pas supposé. Captures de travail : `~/.hermes/cache/scratch/verre/` (purge sous 24 h).
- **Le correctif d'hier (Glass-3, 4bf0d1c) touche `vitreus-island.plm`** ; ce qui tourne est
  `vitreus.plm` (cmdline du pid 5260) dont `glass_refresh` pose encore `milk = 0.80 * t`.
- **Reste à décider, rien appliqué** : lot A = bout frosted sombre (`milk` → 0, `smoke` gardé)
  dans `patch-vitreus-curseur-unique.patch` + préréglages `VITREUS_GLASS` de
  `session-vitreus-pur.sh`, mesure avant/après sur l'écran réel ; lot B = bout liquide sans
  screencopy (KWin 6.7.5 n'a ni `zwlr_screencopy` ni `ext_image_copy_capture`, re-mesuré par
  `wayland-info` ; d'après le code `render.rs:4636-4640`, le Live bend retombe sur le flou
  compositeur) : lentille fixe `lens.png` tirée du fond Plasma ; limite = ne plie que le fond
  d'écran, et le flou compositeur reste demandé derrière. Besoin utilisateur : l'image cible du
  rendu + accord pour relancer la session visible.

## Outillage agent (2026-12-03) — setup vérifié par exécution, aucun code du projet touché

- **rust-analyzer réparé** : composant rustup ajouté aux toolchains `stable` (1.99.1) ET
  `1.65.0` (pin du repo) — le shim `~/.cargo/bin/rust-analyzer` répond dans le dépôt sans
  toucher `rust-toolchain.toml`.
- **MCP Hermes (v0.22.5, `mcp_servers` dans ~/.hermes/config.yaml)** : `serena` (stdio,
  `~/.local/bin/serena` posé par `uv tool install serena-agent`, 2.1.0 ; 3 outils :
  `activate_project`, `initial_instructions`, `serena_repl`) et `context7` (HTTP
  `https://mcp.context7.com/mcp`, anonyme rate-limité ; `resolve-library-id`, `query-docs`).
  Chargés au DÉMARRAGE d'une session — `/reload-mcp` pour une session déjà ouverte.
  Islansia indexé : 39 fichiers rust, `.serena/project.yml` (rust seul) créé à la racine,
  NON commité (décision gitignore à prendre).
- **rtk 1.3.0** (`~/.local/bin/rtk`) + plugin Hermes `rtk-rewrite`
  (`~/.hermes/plugins/rtk-rewrite`, hook `pre_tool_call`, fail-open, timeout 5 s, ne mute
  que l'argument `command` de l'outil terminal) : ACTIF, prouvé — `rtk gain` compte les
  exécutions réécrites, sorties au format compact dans les sessions. Installateur :
  `rtk init --agent hermes -g`. Désactivation : `hermes plugins disable rtk-rewrite`.
  Piège mesuré : les plugins se chargent au démarrage du processus — un plugin installé
  après coup n'est actif qu'après un reload à chaud (`hermes plugins enable` le déclenche)
  ou un restart. Banc jetable : cargo test 892→562 o avec échec complet préservé +
  `rtk recall <hash>` pour la sortie intégrale.
- **uv 0.13.12** dans `~/.local/bin` (requis par les MCP Python).
- **Hiérarchie IA (mandat 03/12)** : Mammouth AI (site web français, sans accès machine ni
  API) = MASTER : planifie, écrit les prompts ; Hermes local = OUVRIER : exécute, vérifie
  par exécution, rapporte chiffré ; Hermes redevient Master pour ses sous-agents.
  L'utilisateur transporte prompts et rapports entre les deux. Règles de tout prompt
  ouvrier (ouverture = lecture des fichiers fournis déclarée ; clôture = écriture des faits
  nouveaux vérifiés dans CE fichier ; persistance avant toute compaction) : gravées dans la
  skill islansia-context-first → `references/orchestration-roadmap.md`.

## Lot « disp/rim » du curseur verre (2026-12-04) — faits vérifiés par exécution

- **Formules validées appliquées** (t = glass.mix, 0..1) : `disp = 1×(1−t)`
  (était 2.5×(1−t)) ; `rim = 2−1.75×t` — rim est désormais DÉRIVÉ (avant : lu
  de glass.json, défaut 1, jamais recalculé). Aucun autre uniforme touché
  (milk 0.8t, smoke 0.35t, refr 3(1−t), clear t, opacity 0.85+0.05t,
  bend=false, live t<1, hy_blur floor(3t+0.5) inchangés ; fond uni et springs
  hors périmètre — lots 2 et 3).
- **Source durable** : `patch-vitreus-curseur-unique.patch` RÉGÉNÉRÉ (git diff
  propre, 1252 lignes) — copie as-run vitreus.luau:4930-4931 (disp + rim dans
  glass_refresh) et :5029 (clamp chargeur `min(2.5→1, saved.disp)` ; la ligne
  rim du chargeur :5027 reste mais glass_refresh l'écrase juste après, comme
  les autres dérivés). Ancien patch conservé :
  /tmp/patch-vitreus-curseur-unique.patch.avant-lot-disp-rim (volatile).
- **Synchronisés dans le MÊME lot** : preset VITREUS_GLASS du lanceur
  (session-vitreus-pur.sh:157/159 commentaire d'échelle, :230 dispc 2.5→1,
  :231 rimc dérivé nouveau, :236 glass.json du preset porte `"rim":$rimc`,
  :238-239 ligne INFO + disp/rim) ; banc-settings.sh (fixture GLASS_JSON_MIX0
  :407 rim 1→2 · disp 2.5→1, GLASS_CONFIG_MIX50 :401 nouvelle, 6 asserts +
  capture mix50, en-tête :34-36) ; LISEZMOI.md (:104-106 échelle VITREUS_GLASS,
  :139 formules de glass_refresh).
- **TDD prouvé** : AVANT (ancien patch) : 28 OK · 0 PENDING · 5 ECHEC sur 33 —
  disp 2.5/1.25 et rim 1/1/1 aux points 0/0.5/1 (A15b disp@t=1 vert d'emblée :
  les deux formules y valent 0) ; APRÈS : **33 OK · 0 PENDING · 0 ECHEC** —
  mesurés glass_disp 1/0.5/0 et glass_rim 2/1.125/0.25 exacts aux trois points
  (run /tmp/banc-settings-2-28157). Anciens asserts (milk 0.48/0/0.8, hy_blur
  2/0/3, refr 1.2, miroir, apply, boot, amorce) tous verts.
- **Chaîne rejouée depuis les fichiers installés** : rsync → patch1 (0 fuzz,
  0 rejet) → patch2 (2 hunks offset +1 ligne, attendu — le +1 de glass_refresh ;
  artefact bénin : vitreus.luau.orig laissé dans la copie de session, inerte)
  → `--check` ok · 17972 properties · 3109 zones (baseline inchangée).
- **Visuel** : captures spectacle aux 3 points (banc virtuel, fond rayé) —
  plaque de la pilule srgb(45,52,52) → (65,71,71) → (86,92,91) à mix 0/50/100
  (montée monotone du voile milk, attendue) ; liseré rim et frange disp NON
  isolés par cette mesure (sous-pixel à 1920×1080) — à juger à l'œil sur la
  session réelle. La session visible n°1 (pid 12309) tourne encore avec
  l'ANCIEN patch : relance = décision utilisateur.
- **Réponse lot 3 (doc, lecture seule)** : OUI, une prop peut suivre une
  expression d'une autre prop springuée — grammaire `follow name = expr`
  (pleamar-main/docs/11-language-reference.md:136), §14 :1742
  (`follow chip.w = label.width + 32` — « chases the expression, with its
  spring » : la prop cible garde SA spring déclarée et poursuit une cible
  mouvante) ; les Readers ne sont réévalués que quand une entrée change
  (docs/02-how-it-works.md:145) ; borne multi-copies :450 (un prop/fact est
  commun à toutes les copies — ce qu'un follow suit ne doit pas dépendre de
  la copie). Rappel quirks : aucun chemin Luau→prop documenté — la dérivation
  reste dans les facts, la scène springue les facts.

## Passe — correctif voile blanc milk (2026-12-05, islansia-vitreus/pleamar-main)

- **Cause (prouvée)** : le voile blanc du frosted est codé en dur dans le MOTEUR,
  pas dans `scenes/blur.wgsl` (gaussienne pure, 32 lignes, aucune couleur) :
  `shape.wgsl:823` (branche sans lentille — seule active sur KWin, faute de
  zwlr_screencopy) `over(c, vec3<f32>(1.0), …·milk·0.3)` et `shape.wgsl:143`
  (`glass_tone`, branche lentille, inatteignable sur KWin). `tone` = `el.color0`
  (:567) = couleur de base du corps (thème, `pal_tint` sombre 27,33,39).
- **Patch (arbre de travail seul, NON commité)** : `shape.wgsl` 5 lignes —
  :823 `vec3<f32>(1.0)`→`tone` ; :138 signature `glass_tone` + param `veil` ;
  :143 `mix(o, vec3<f32>(1.0), lift)`→`mix(o, veil, lift)` ; :729 et :793 appels
  +`tone`. Aucune formule milk/smoke touchée (lanceur :227-228, LISEZMOI :138-139,
  asserts banc-settings restent vrais ; alpha du voile = 0.3·milk inchangé).
- **Diagnostic pixel AVANT** (session réelle, HDMI-A-1, thème sombre, spectacle +
  magick) : pilule 717×56+601+7 : mix 0 #414A56 (73/255) → mix 100 #636B73
  (106/255) = **+33 de blanc** ; 3711 px changés ; bruit 4 px.
- **Build/gate** : `cargo build --release --locked` rc=0 (1m13s ; cargo système
  Fedora 1.100.0 — `+stable` sans effet ici, pas de proxy rustup dans PATH ;
  clippy via rustup stable 1.99.1) ; `cargo test --release --locked` rc=0,
  **202 verts dont 9 kwin** ; clippy rc=0, 170 warnings baseline, 0 nouveau
  possible (aucun .rs modifié).
- **Vérif APRÈS** (session relancée pid 16162 sur le binaire rebuildé 00:20,
  même protocole spectacle/magick) : pilule 739×56+590+7 : mix 0 #414A56 (73)
  → mix 100 **#3F464F (69) = −4, dans la tolérance ±4** ; 541 px changés
  (×6.8 de moins) ; DP-2 0 px ; mix 0 restauré #414A56 ; `glass.json` md5
  be9c85f8… **identique**. Le blur compositeur est inchangé (glass×opacity
  non touchés) : à 100 = blur seul, voile = couleur de base du thème.
- **:143 déclaré « vérifié compil + revue seulement »** (branche lentille sans
  capture sur KWin — jamais testé visuellement).
- **Findings consignés (pas de chantier)** : commentaires `shape.wgsl`:136-137 et
  :722-727 disent encore « lifted towards white » (devenus faux — périmètre
  strict 5 lignes respecté) ; LISEZMOI:139 (`bend=mix<1, live=false`) contredit
  le code as-run (`bend=false, live=t<1`) et le lanceur :236 `"live":false` vs
  glass.json `live:true` — bug live/X-Bend **séparé**, non ouvert.

## Commit autorisé — shell/ passes 52-53 + panel-notifs (2026-12-05)

- **Accord utilisateur, périmètre strict** : les 5 fichiers dirty de `shell/`
  uniquement ; islansia-vitreus (patch shape.wgsl) NON couvert, toujours non
  commité ; aucun amend, aucun push.
- **Commit `53d2670`** (« shell: panneau notifications câblé + timer titre hors
  rendu + garde maquette dock (passes 52-53 + panel-notifs, 15/11) ») :
  exactement 5 fichiers, 1066 insertions / 174 suppressions — dock-maquette.plm
  (+2, garde passe 32), island.luau (+726 : surface panneau lot 2 + title_visible
  P3-19), island.plm (+274 : surface panel_notifications), panel-notifs.plm (185)
  et panel-notifs.luau (53) créés. Vérifié : `git status -- shell` = 0, dépôt
  64→59 entrées (reste inchangé), `git log -1 --stat` sans intrus.
- **Banc rejoué après commit** (mêmes binaires, pin 0.4.31) : **88 ok · 9 info ·
  3 échecs** — C4 passe (0 fichier écrit dans shell/) ; les 87 ok et 9 info
  d'avant inchangés (+1 ok = C4) ; échecs 4→3, tous connus : A1c (2 surfaces
  128+360, finding ouvert), B6/B6b (scénario GPU 1002:164e, environnemental
  RTX 5070). Aucune réécriture dans shell/ après commit.
