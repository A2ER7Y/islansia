# Islansia — Contexte Projet (Version Réelle)

## What it actually is (based on code inspection, not spec doc)
Post-installation shell environment for Linux desktops. Adapters layer supports Hyprland/KWin/Denial compositors via Wayland IPC sockets. Plugin-driven architecture with capability introspection. Generation-based rollback system using atomic file operations and SHA256 snapshots of config files across ~/.config, /etc/X11/, etc. Safe-mode cascade: N1 (launch pleamar-sh), N2 (write report to journal).

NOT an MMO voxel game — that's the spec, but the actual codebase builds a Wayland-focused launcher environment with plugin architecture supporting compositors + desktop applications.

## Architecture
- 3 crates: islansia-core (contracts/safety logic), islansia-cli (user tools), islansia-settings (app)
- Adapter pattern: CompositorAdapter trait per compositor, native or denial implementation
- Capability system: introspection at boot, report with version + support level
- Generation/rollback: atomic writes, file snapshots up to 4096 files/512MB
- IPC via Unix sockets (Hyprland), subprocess exec (KWin/Denial)

## Key Files
- crates/islansia-core/src/lib.rs — module defs + #[forbid(unsafe_code)]
- crates/islansia-core/src/cava_bridge.rs — pont CAVA→Color Engine ; `write_temp_config` écrit un nom unique par appel (`cava-<pid>-<compteur atomique>.conf`) pour ne pas être flaky sous `cargo test` parallèle
- crates/islansia-core/src/color.rs — types ColorToken/Oklch, conversion énergie→OKLCH→sRGB linéaire, 16 bandes→tokens
- crates/islansia-cli/main.rs — CLI entry point
- crates/islansia-settings/src/main.rs — GUI app entry
- crates/islansia-cava/ — crate exclu du workspace, compile en stable. Pont CAVA : lit 16 bandes raw, normalise 0–100, écrit un JSON (4 zones + 16 bandes normalisées) toutes les 100ms vers `--output`/`ISLANSIA_CAVA_OUTPUT` (dossier `files` de la scène par défaut en sandbox)
- shell/island.plm — scène de l'île : 2 `path` superposés formant un trapèze à 4 coins arrondis (`rt`/`rb` = 0.42 %/0.63 % de `screen.width`) ; fond `coal` 94% + glow `accent` à opacité `color_avg * 0.04%` ; pastille de statut de taille FIXE ancrée sur le bord oblique réel `edge(y)` ; zone de clic filtrée par trapèze (condition écrite EN CLAIR dans le `while` de `on press`/`on scroll` et dans `cursor:`, jamais via une `prop` — une `prop` de scène est partagée entre les copies de `screens: each`) ; TipSpectrum 16 barres horizontales écrites APRÈS les `path` (ordre de rendu = ordre d'écriture) ; titre lecteur SANS `clip` : fondu par lettre via `letter_opacity`, boucle INFINIE à sens unique pilotée par `fact.title_phase` ∈ [0,1[ — `((t·vitesse)/span) % 1`, sortie à droite, rentrée à gauche (passe 14 — voir section « Moteur du titre lecteur ») ; règle `on press right hit` VIDE (sans elle un VRAI clic droit ferme pleamar — wayland.rs:1871, sortie de secours amont) ; fond overlay = **`path` à la géométrie EXACTE du trapèze** (passe 13 : la boîte englobante de la passe 11 laissait ses coins bas peints à 8 % hors des flancs obliques — voile en bas à droite en mode étendu, mesuré au pixel)
- shell/island.luau — logique : s'abonne au watcher natif `sys.watch("files:state/colors.json")` + `sys.ask("files.read", _, "json")` (plus de `io.open`, absent du sandbox) ; applique `top_left/top_right/bot_left/bot_right` + `bands[16]` du JSON CAVA vers `fact.color_*/band_*` ; calcule `fact.color_avg` **lissé** (moyenne mobile 0.35 montée / 0.12 descente) ; titre : boucle infinie à sens unique — `fact.title_phase = ((t·vitesse)/span) % 1` mesuré par `os.clock()`, **indépendante de l'état de lecture** (passe 14 — voir section « Moteur du titre lecteur ») ; progression morceau extrapolée depuis une ancre MPRIS (`media.position` + `os.clock() * rate`) publiée 4×/s dans `fact.media_progress`
- shell/palette.plm — tokens couleur : coal=#15181d, ink=#f2f4f8, accent=#8bd5ca, surface=#1e222a, subdued=#6b7280, warning=#f5a97f, success=#a6da95, overlay=#0d1014
- shell/safe-mode.plm — cascade N1/N2 visible (fact `level`, événements `enter_n1`/`enter_n2` poussés par le superviseur via `pleamar --say safe-mode "emit enter_n2"`) ; **aucun import, hex littéraux** : le banc copie ce fichier SEUL dans la roue figée (A11/A12), rendu OK sans `.luau`
- shell/safe-mode.luau — battement `fact.beat` toutes les 2 s + log « safe-mode vivant » toutes les 10 s ; sonde superviseur : `--say safe-mode "get beat"` doit avancer entre deux lectures espacées
- shell/dock-maquette.plm — maquette du dock en 5 sections (spec §7), scène ISOLÉE jamais chargée par islansia.sh ; launcher_btn pressable, sections ws1/ws2/ws+ avec opacités d'occupation, 3 utilitaires ; importe palette.plm
- docs/VALIDATION.md — écarts à l'architecture de référence (pleamar 0.4.31 : pas de shaders WGSL, TipSpectrum en boxes, pas d'interpolation OKLCH en shader) + rapport de vérification passe 10 (2026-11-11)
- docs/user/spec.md — original spec (describes game version, mostly outdated)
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
- `group` cache les noms internes → ne pas mettre `on press`/`on scroll` sur un nom à l'intérieur d'un group
- **Hot-reload** : peut garder une scène stale malgré des corrections → `pkill pleamar` + relancer
- **Luau sandbox** : `io`/`os` non exposés, timer = `every(ms, fn)` / `after(ms, fn)`, PAS `timer(...)`
- **Permissions** : déclarer les services dans `permissions { services: "clock", "media", "media.*" }`
- **Service media** : MPRIS natif via D-Bus, les champs sont remplis par pleamar
- **Fond overlay** : `color: overlay` avec `opacity: X%` (pas un nombre sans % → interprété comme 800% = opaque)
- **Store de facts GLOBAL entre les copies de `screens: each`** (mesuré passe 13) : un même fact écrit par une règle de CHAQUE copie (ex. `on change title_win_w { title_clip_px = … }`) ne vaut pas par copie — dernier écrivain gagnant ; `--say get` lit ce store partagé alors que `screen.width` lu renvoie celui de la copie 1. Les `let` et `pointer.*` restent par copie À L'ÉVALUATION (règles, `cursor:`). Conséquences : toute sonde/assertion de valeur doit tourner sur UNE copie (`--screen <nom>`) ; la logique Luau multi-écran voit le win/travel de la dernière copie écrivaine (mouvement cohérent via la fraction, vitesse px/s exacte seulement sur la copie correspondante).
- **Mode silence Color Engine** : énergie nulle → `color_avg=0` → glow/overlay à 0, barres TipSpectrum à 0% hors mode lecteur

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
- session-manuelle.sh lance islansia-cava avec `--output "$XDG_DATA_HOME/pleamar/island/state/colors.json"`

## Moteur du titre lecteur (rendu + défilement — boucle infinie, passe 14)
- **PASSE 14 (2026-11-11, ordre utilisateur)** : le titre long défile en **boucle INFINIE à sens unique** — sortie à DROITE, rentrée à GAUCHE, 90 px/s constants, fondu par lettre conservé, **aucun repos ni pause** (l'aller-retour de la passe 12 avec ses repos de 1,5 s faisait « un passage puis un arrêt ») — et le défilement **ne dépend pas de l'état de lecture** : seule la barre de progression se fige en pause. Vérifié : harnais 14/14 PASS, records 90,0 px/s sans lecteur et 89,6 px/s lecteur réel en lecture ; détails `docs/VALIDATION.md` passe 14.
- **Rendu** (inchangé passe 13) : `shell/island.plm` — UN seul `text media.title`, `anchor: center`, positionné `at: screen.width * 50% + title_shift, reader_title_y`, sans `clip` (fondu par lettre via `letter_opacity`), `measure: title_w`. Fenêtre symétrique autour du centre de l'écran.
- **Fenêtre** (inchangée passe 13) : `avail_w_title` = largeur du trapèze à `reader_title_y` ; `title_win_bars = avail_w_title − 2*(sp_gap + sp_len*bar_scale + screen.width*0.1%)` et `title_win_w = min(avail_w_title − screen.width*1.04%, title_win_bars)` (compact 1920 : 120,0 px ; DP-3 : 160,0 ; étendu 1920 : 440,3).
- **Cycle de boucle (passe 14)** : `title_span = title_w.width + title_win_w + title_fade * 4` — le texte doit être ENTIÈREMENT éteint aux deux extrêmes pour que le retour de boucle soit invisible (le fondu s'annule à `win/2 + fade` du centre : 2×fade y suffisent, les 2 fade supplémentaires couvrent l'erreur ±1 glyphe de l'estimation de position) ; **`title_shift = if(title_w.width > title_win_w, (title_phase - 50%) * title_span, 0)`** — phase 0 = texte entièrement à GAUCHE (hors champ, éteint), 0.5 = centré, 1⁻ = entièrement à DROITE (hors champ, éteint). Le wrap 1→0 est donc invisible ; le texte entre par la gauche (sa FIN d'abord, ordre de lecture inversé — c'est le convoyeur choisi par l'utilisateur). Titre court : shift 0, centré immobile.
- **Fondu par lettre À L'EXTÉRIEUR de la fenêtre** (inchangé passe 13) : `letter_opacity: clamp((title_win_w * 50% + title_fade - abs(shift + rang*largeur_moyenne)) / title_fade, 0, 1)` ; `title_fade = min(max(title_win_w * 6%, screen.width * 0.8%), screen.width * 1.04%)`.
- **Logique** (`shell/island.luau`) : `fact.title_phase = ((os.clock() - scroll_t0) * SCROLL_PX_PER_S / span) % 1` avec `SCROLL_PX_PER_S = 90` et `span = title_w_px + title_clip_px + 4*title_fade_px` (calculé côté Luau à partir des trois largeurs pontées). La position en PIXELS vaut `(t·v) − span/2` : elle ne dépend PAS du span, donc la vitesse est exacte même quand la mesure est périmée. Si le span change EN COURS DE CYCLE (latence de mesure), on ré-ancre `scroll_t0` en **conservant la phase rendue** — aucun saut à l'écran. La boucle **démarre au CENTRE** (phase 0.5 : un nouveau titre apparaît lisible, puis le modulo enchaîne) ; `stop_title_scroll` publie aussi 0.5 (tout arrêt = titre recentré : titre court, `motion.reduced`, redimensionnement) ; redémarrage dédupliqué sur `fact:media.title` (passe 13) ; sondage 500 ms qui ne peut que DÉMARRER. Aucune lecture de `media.playing`/`media.position`/`media_progress` dans le défilement.
- **Pont measure/let → fact — TROIS pièges mesurés le 2026-11-11** : (1) `on change` ne tire JAMAIS à la première évaluation (`render.rs:2768-2772`, `before.is_some_and(…)`) ; (2) **le corps d'une règle ne lit PAS `screen.width`** (il vaut 0 — sonde dédiée : les props se lisent, 44/22, mais toute expression contenant `screen.width` renvoie 0 ; c'est ce qui a fait publier `title_win_w = 0` en continu par la règle de la mesure) ; (3) `title_fade` ne varie JAMAIS en compact (plancher 0.8 %·W dominant) : sa règle propre ne tirerait jamais. Solution : chaque règle ne publie que SA propre source — `on change title_w.width { title_w_px = title_w.width }` et `on change title_win_w { title_clip_px = title_win_w; title_fade_px = title_fade }` (le fondu change ⟺ la fenêtre change) ; les facts **persistent lors d'un rechargement à chaud** (constaté : rien à republier) et les props re-transitionnent au chargement frais (les règles tirent). `emit()` depuis le Luau existe (`emit("event")`) mais un `on boot` publiant des lets chaînés à `screen.width` publiait 0 — abandonné.
- **Mesures passe 14** : la mesure `title_w` reste EXACTE (passe 12) ; harnais `scripts/test_moteur_titre.sh` **14/14 PASS** (formule de phase exacte à 0,0008 près aux instants t = 0, 0.5T, 1T, 2.3T ; bornes ; vitesse 90,00 px/s ; 2 wraps observés) ; `--record title_phase` bus privé (aucun lecteur = état « pause ») : 5 cycles/32 s à **90,00 px/s**, dont les 10 dernières secondes à 90,00 ; bus RÉEL (lecteur réel en lecture 100 % des trames) : 7 cycles/39,5 s à **89,59 px/s** ; captures du retour de boucle : amènes symétriques sans coupure (étendu : [597..613] à 0.94 vs [182..202] à 0.06, miroir exact ; compact : [452..464] à 0.93 vs [345..347] à 0.07), texte entièrement éteint entre 0.94 et 0.06 (aucun saut). Détails : `docs/VALIDATION.md` passe 14.

## Écarts documentés à l'architecture
Voir `docs/VALIDATION.md` :
- Shaders WGSL non exposés au .plm en 0.4.31 → couleurs passées via `rgb(fact_R, fact_G, fact_B)` (pont OKLCH dans islansia-cava, pas de shader)
- TipSpectrum en boxes bindées (pas en shader), mais avec couleurs par bande (`band_N_R/G/B`)
- Interpolation OKLCH complète effectuée dans islansia-cava (gardefou luminance, max glissant)

## Panel width
- panel_w_pct expanded = 28% (élargi le 2026-11-08, était 25%)
- panel_w_pct compact = 10%
- panel_h_px expanded = 120px, compact = 44px

## Historique des jalons

| Date | Jalon | Détail |
|------|-------|--------|
| 2026-11-10 | **Lancement du projet** | 205 tests passent (193 workspace + 12 settings), clippy/rustfmt/shellcheck clean, validate_artifacts.py OK, session_jetable.sh 99 ok/9 info (seul C4 rouge : éditions shell/ non commitées), scène île trapèze 4 coins arrondis + TipSpectrum 16 barres + Color Engine OKLCH via islansia-cava. Compilation workspace + settings + crate exclu islansia-cava (stable). Rust 1.65, pleamar 0.4.31 commit 0fe8d911f, Fedora Ultramarine 44. |

## Current State: V1 Dev (Branch `dev`)
Builds clean (workspace + settings crate + crate exclu islansia-cava). 216 `#[test]` functions pass: 193 in the main workspace (153 core unit incl. cava_bridge/color, 9 CLI, 19 launcher, 8 secours, 4 session) + 14 in islansia-settings + 9 in islansia-cava (stable). Clippy silent with `-D warnings` (workspace + settings), rustfmt clean, shellcheck clean on all three scripts. Disposable nested-KWin session bench (`scripts/session_jetable.sh`) : 90 ok, 9 info, 1 ECHEC = C4 uniquement (relève les éditions shell/ non commitées — voir passe 10 dans docs/VALIDATION.md ; l'inventaire du banc est passé de 74 vérifs à HEAD à 83 dans l'arbre, d'où l'écart 99→90 avec la référence passe 9). The shell island is drawn with **2 `path`s** — the `coal` fill at 94% and the `accent` glow over it — forming one trapezoid with 4 rounded corners (`rt`/`rb` = 0.42 %/0.63 % of `screen.width`, radius slid along the sloped sides). Settings app has 5 iced pages (general/privacy/compositor/advanced/theme), bouton d'autorité native par compositeur (KDE/denial/pleamar-wm ; rien sur Hyprland/Unknown). Main focus is launcher/shell infra. Audio MP3 + sprite rendering from the original spec are not in this codebase — this is a Wayland launcher, not the spec's game.

## Testing / Verification Conventions

This project has NO sprite/animation/frame-position code — it is a Wayland launcher/shell environment. Verification is done with:
- `cargo test --workspace --locked` + `cargo test --locked` in `crates/islansia-settings` (excluded from the workspace, see root `Cargo.toml`).
- `cargo clippy ... -- -D warnings` and `cargo fmt --all -- --check` for both the workspace and the settings crate.
- `bash -n` + `shellcheck` (0.11.0) on `islansia.sh`, `scripts/session_jetable.sh`, `scripts/session-manuelle.sh`, `scripts/test_moteur_titre.sh`, `scripts/test_zones_clic.sh`.
- `python3 scripts/validate_artifacts.py` for JSON artifacts (risks, support-matrix, capabilities, schema, Cargo.lock pins/graph).
- `pleamar --check shell/island.plm` + `shell/safe-mode.plm` for scene syntax (pleamar 0.4.31, pinned in `versions.lock`).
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
| bc | — | https://www.gnu.org/software/bc/ | Floating-point math in watchdog backoff calculations |
| weston | 15.0+ | https://wayland.freedesktop.org/weston.html | Lightweight Wayland compositor (alternative for visible window testing) |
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
- Rust 2021 edition, MSRV tracked separately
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
4. ~~Wire the N1/N2 safe-mode cascade and permanent watchdog fully into islansia.sh~~ **essentiellement fait** (watchdog_loop opt-in `ISLANSIA_WATCHDOG=1`, CLI safe-mode → run_n1 → rapport N2 0600, inventory status/confirm-empty ; tests secours.rs + session_tests.rs). **Reste** : le superviseur/CLI ne pousse pas encore `enter_n1`/`enter_n2` vers une scène safe-mode LOCALE en marche (`--say safe-mode "emit enter_n2"`) ; la roue figée du banc tourne sans `.luau` (pas de battement).
5. Session bench (`session_jetable.sh`) not yet in CI — needs KWin + GPU + pleamar binary
6. Câbler le mode Notifications et le mode Appel de l'île (actuellement placeholders texte) au service notifications natif de pleamar
7. Étendre la maquette dock-maquette.plm en dock fonctionnel (données fenêtres via adaptateur, §7) ou maquetter le launcher unifié en cercle (§7.2)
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
- **Dépendance dure** : le placement du dock EST la capacité `workspaces` de l'adaptateur → le dock vient APRÈS le travail adaptateur (P1 KDE / TODO #3), pas avant.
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
