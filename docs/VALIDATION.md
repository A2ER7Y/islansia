# Écarts à l'architecture de référence (pleamar 0.4.31)

## Shaders WGSL non exposés au `.plm`

- ✗ Interpolation OKLCH entre zones adjacentes en shader
- ✗ TipSpectrum en shader (binding GPU direct des valeurs CAVA)
- ✗ Morphing SDF à la volée (les pointes de contrôle se déplacent, pas la forme SDF)

Le pipeline OKLCH complet est exécuté dans `islansia-cava` (binaire
Rust, crate exclu) : conversion énergie → OKLCH → sRGB linéaire →
hex, avec garde-fou luminance plancher (0.08) et normalisation via max
glissant (~3 s, headroom 20 %). Les couleurs hex (4 zones + 16 bandes)
transitent par le service `files` natif de pleamar jusqu'au Luau, qui
écrit les composantes RGB individuelles dans des facts (`color_hl_R`,
`band_3_B`, etc.). Le `.plm` les consomme via `rgb(fact_R, fact_G,
fact_B)` (primitif natif de pleamar 0.4.31 pour les couleurs
dynamiques), donc chaque barre TipSpectrum a sa propre couleur OKLCH —
plus de `accent` fixe. `io.open` est inutilisable (absent du sandbox
Luau 0.4.31) ; le pont passe par `sys.watch("files:state/colors.json")`.

## TipSpectrum

16 boxes `.plm` bindées directement aux `fact band_*` (scalaire 0..100
pour l'opacité) + `fact band_*_R/G/B` (composantes RGB pour la couleur
OKLCH par barre). Aucun spring, aucun calcul par frame en Luau — les
valeurs CAVA sont écrites dans les facts et le renderer les lit. La
hauteur max est 2 % de l'écran. Visible uniquement en mode lecteur actif.

- ✓ Token Color Engine par bande : `rgb(band_N_R, band_N_G, band_N_B)`
- ✗ Migration à prévoir vers shader WGSL quand le runtime l'exposera

## Mode silence

Énergie nulle → max glissant → toutes les bandes à 0, zones au bout
sombre du chemin chromatique (violet foncé, luminance ≥ 0.08). Le
glow de la bulle reste à `color: rgb(hl_R, hl_G, hl_B)` avec
`opacity: 0%` (gardé par `if(color_avg > 0, …, 0)`). Sans lecteur,
pas de spectre (les bandes sont à 0).

## Normalisation

Max glissant sur ~200 trames (≈3.3 s à 60 Hz), headroom 1.20×.
Pas de saturation permanente : même une bande au pic du max glissant
ne dépasse pas `1.0 / 1.20 * 100 ≈ 83%` dans le scalaire, ce qui
évite le délavage total des opacités glow.

---

# Rapport de vérification — passe 10 (2026-11-11)

Environnement : Fedora Ultramarine 44, Rust 1.65.0 (pinned), pleamar 0.4.31
(commit 0fe8d911f, binaire `/home/a2er7y/Téléchargements/Islansia-amont/pleamar/target/release/pleamar`),
HEAD `f3ed782` (branche `dev`, arbre avec éditions non commitées), deux sorties
(HDMI-A-2 1920, DP-3 2560), GPU NVIDIA RTX 5070 (Vulkan). Bench : session KWin
jetable imbriquée, bus D-Bus privé, `ISLANSIA_PLEAMAR` + `ISLANSIA_SETTINGS` exportés.
Sondes scènes : copies sous `/tmp` (dépôt non modifié par les sondes).

| # | Commande | Attendu | Obtenu | Code | Limite |
|---|----------|---------|--------|------|--------|
| 1 | `cargo test --workspace --locked` | 193 tests, 0 échec | 0 + 9 CLI + 19 launcher + 8 secours + 4 session + 153 core = **193, 0 échec** | 0 | — |
| 2 | `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` | 12 tests | **14, 0 échec** (+2 nouveaux, cf. #9) | 0 | — |
| 3 | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 avertissement | **0** | 0 | — |
| 4 | `cargo clippy --manifest-path crates/islansia-settings/Cargo.toml --all-targets --locked -- -D warnings` | 0 | **0** | 0 | — |
| 5 | `cargo fmt --all -- --check` | clean | **clean** | 0 | `islansia-cava` (hors workspace) non couvert par ce fmt |
| 6 | `shellcheck` + `bash -n` sur `islansia.sh`, `session_jetable.sh`, `session-manuelle.sh` | clean | **clean** (re-vérifié après modification d'A12b) | 0 | — |
| 7 | `python3 scripts/validate_artifacts.py` | pass | **pass** (180 risk_ids, 11 evidence, 16 lignes matrice dont 1 partial) | 0 | — |
| 8 | `pleamar --check shell/island.plm` · `shell/safe-mode.plm` · `shell/dock-maquette.plm` | ok ×3 | island : ok (77 prop/148 instr/36 règles/8 zones) ; safe-mode : ok (11 instr/2 règles) ; dock-maquette : ok (25 prop/92 instr/4 zones) | 0 ×3 | `palette.plm` seule répond `exit=1` « this is a library » — comportement attendu, validée transitivement par l'import d'island |
| 9 | `cargo +stable test --manifest-path crates/islansia-cava/Cargo.toml` | tests existants passent | **9, 0 échec** (7 + 2 nouveaux : spawn échoué propre, stdout pipé) | 0 | crate stable, hors workspace |
| 10 | Banc `scripts/session_jetable.sh` | 99 ok/9 info/1 échec (C4) | **90 ok, 9 info, 1 échec = C4 uniquement** (A12b aligné puis re-passé) | 1 (attendu) | C4 relève les 6 éditions shell/ non commitées de la session, pas une écriture du banc ; C4→0 au commit |
| 11 | Sonde île (dbus-run-session, `/tmp`) : modes via `--say emit mode_step` | wrap 1→2→3→0 et 0→3 (négatif) | **conforme** | 0 | — |
| 12 | Sonde île : molette réelle `--mouse wheel+@…` sur `zone hit` | 5 notches → mode 1 | **mode = 1** (delta mesuré = 1/notch) | 0 | Mesures pendant les molettes fausses si lues en rafale : chaque `--say` bloque la logique 600 ms (lire APRÈS, espacé) |
| 13 | Sonde île : progression MPRIS extrapolée (piste 200 s, pos 40, playing) | +1/200 par s, figée en pause | **0.205→0.210→0.220 (+0.005/s), pause figée 0.2** | 0 | Bus D-Bus privé (aucun lecteur réel) ; le service réel n'écrase rien |
| 14 | Sonde île : `emit safe_mode` | mode 0, expanded false, settings_open false | **conforme** | 0 | — |
| 15 | Sonde safe-mode : `emit enter_n2`/`enter_n1`, battement `fact.beat` | niveau 1 puis 0 ; beat avance | **conforme** (beat 6→7, log « safe-mode vivant » toutes les 10 s) | 0 | Roue figée du banc lance la scène sans `.luau` : rendu OK, pas de beat (cas testé) |
| 16 | Sonde dock-maquette : clic launcher + `--say press launcher_btn` | `launcher_open` bascule | **true au clic, true→false au press** ; zone [532,50,36,36] active | 0 | Maquette isolée, jamais chargée par islansia.sh |

## Corrections apportées dans cette passe (chacune avec test)

1. `crates/islansia-cava/src/main.rs` : les 2 `.expect()` hors tests (spawn de
   CAVA, `stdout.take()`) remplacés par des erreurs propres via
   `spawn_cava()` ; 2 tests ajoutés (échec de binaire absent avec message
   contextuel, stdout pipé). Zéro `.unwrap()` hors tests dans tout le dépôt ;
   les 5 `.expect()` restants écrivent dans un `String` via `fmt::Write`
   (infaillible par construction).
2. `crates/islansia-settings/src/main.rs` : bug corrigé — `probe_native()` relisait
   `adapter.snapshot()` deux fois (instantané + erreur potentiellement
   contradictoires) ; un seul appel via `state_from_results()` (testé 3 cas).
   Autorité native générique `native_authority()` : KDE → `systemsettings`,
   denial → `denial-settings`, pleamar-wm → `pleamar-wm control` ; Hyprland et
   Unknown → aucun bouton (aucun réglage fantôme, §15.10). 2 tests ajoutés.
3. `shell/safe-mode.plm` réécrite : cascade N1/N2 visible (fact `level`,
   événements `enter_n1`/`enter_n2`, textes et bande d'état par niveau) ;
   `shell/safe-mode.luau` ajouté (battement `fact.beat` 2 s + log 10 s, sonde
   superviseur `--say safe-mode "get beat"`). Contrainte banc respectée :
   aucun import, hex littéraux, scène rendue sans `.luau`.
4. `scripts/session_jetable.sh` : A12b aligné sur la nouvelle géométrie de la
   roue figée (640×150 centré : `640|465|640|150`, capture `660x170+630+455`).
5. `shell/dock-maquette.plm` ajouté : maquette du dock en 5 sections (spec §7),
   scène isolée, jamais chargée par islansia.sh.

## Points d'audit croisés avec le code (interface et adaptateurs)

| Point d'audit | Verdict code | Preuve |
|---|---|---|
| #57/#59 (sockets IPC Hyprland) | **Confirmé côté code** | `core/src/hyprland.rs:15-39` : `XDG_RUNTIME_DIR/hypr/$HIS/.socket(.2).sock`, refus des instances vides/`..` |
| §14.3 socket synchrone (freeze 5 s) | **Confirmé côté code** | `core/src/hyprland.rs:44-58` : connect→write→`shutdown(Write)`→read→drop ; garde multiligne/4096 |
| #132/#161/#160 (denial : layer-shell absent, schéma non résolu) | **Confirmé côté code** | `core/src/denial_adapter.rs:11-22` (`LayerShell = Unavailable`, `ExperimentalDegraded`) ; `versions.lock` `layer_shell=false`, `schema_version=non_resolu_10_ou_28` |
| #162/#163 (limites pleamar-wm) | **Confirmé côté code** | `core/src/pleamar_wm_adapter.rs` tout `Unknown`/`Experimental` ; `versions.lock` commit `c7776d4323df`, `protocoles_a_tester` |
| #113 (hypredging, aucun triplet vérifié) | **Confirmé côté code** | `versions.lock` `[hypredging] enabled=false`, raison risque 113 |
| #91 (panneaux Plasma, API à détecter) | **Non implémenté** — pas de restauration de panneaux dans le code | `core/src/kwin.rs` ne sonde que `VirtualDesktopManager` |
| #124 (bugs iced centrage/dlopen) | **Impossible à vérifier** sans issue source ni repro | aucun numéro/version dans l'audit ; l'app compile et passe le banc B4 (fenêtre visible) |
| #6 (position MPRIS non réévaluée) | **Confirmé côté pleamar** (mesuré passe 9) | contournement Luau vérifié aujourd'hui (#13 du tableau) |
| #4/#54/#60/#48/#66/#75/#77/#96/#119 | **Impossible à vérifier** ici (session Hyprland/Quickshell/COPR absentes) | aucune preuve primaire disponible ; restent non confirmés |

## Non testé / limites de la passe

- Molette sur la session réelle de l'utilisateur (l'injection pleamar couvre
  la chaîne renderer→scène ; le chemin compositeur→pleamar n'est pas rejoué ici).
- TipSpectrum : mesures pixel du 2026-11-11 non refaites (aucun changement du
  `.plm` depuis) ; vérification structurelle + aller-retour des facts seulement.
- Rendu visuel des modes Notifications/Appel : placeholders texte, non capturés.
- Le banc reste en 1 échec (C4) tant que `shell/` n'est pas commité.

---

# Passe 11 (2026-11-11, session KDE/KWin 6.7.5) — Bug A (clic droit) et Bug B (assombrissement)

Environnement : KDE Plasma Wayland (kwin 6.7.5), deux sorties (DP-3 2560 à x=0,
HDMI-A-2 1920 à x=2560), fond d'écran DP-3 animé (les comparaisons pixel tiennent
compte du changement de base entre sessions), HEAD f3ed782 puis commit shell/.
Sondes : copies `/tmp` (dépôt non modifié par les sondes), bus D-Bus privé,
`WAYLAND_DISPLAY=wayland-0` exporté (sans lui, spectacle et plasmashell s'abortent
— SIGABRT, cf. coredumpctl 14:42/14:54).

## Bug A — « un clic droit fait crasher l'interface »

**Reproduction tentée (injection `--mouse right@…`, RUST_BACKTRACE=1)** :
clic droit dans le trapèze (960,10), hors trapèze dans le rectangle de la zone
(875,40), sur settings_btn (1076,18), loin de tout (300,64), sur launcher_btn du
dock, au centre de safe-mode — **6 scénarios, tous exit 0, aucune panic** (les
événements « mouse · right » sont bien délivrés). L'injection ne reproduit PAS le
bug : elle émet `ToRender::Button(1)` directement au renderer et **contourne le
chemin compositeur**.

**Cause réelle (lecture du pin, preuve file:line)** : `wayland.rs:1871-1874` —
pour un VRAI clic droit (0x111, mappé `btn=1` en `wayland.rs:1865-1866`), si
`toutes les surfaces ont right_click_quits=true`, pleamar pose `quit=true` :
c'est la « sortie de secours d'un prototype sans clavier ». Défaut
`right_click_quits: true` (`scene.rs:199`). L'île n'avait AUCUNE règle
`on press right` → **un vrai clic droit fermait pleamar proprement (exit 0,
aucun core dump — d'où l'absence de pleamar dans coredumpctl)**. Ce n'est pas un
crash mémoire : c'est une fermeture amont volontaire.

**Correctif (scène, aucune action bindée)** : règle `on press right <zone> { }`
à corps vide sur `island.plm` (zone `hit`), `dock-maquette.plm` (`launcher_btn`)
et `safe-mode.plm` (`fond`, box renommée). La seule présence d'une règle
`press right` pose `right_click_quits=false` à la compilation
(`compiler.rs:7629-7631` ; documenté `11-language-reference.md:1552` : « A scene
that uses `right` for anything is never closed by a right click »). Le bouton
du milieu (0x112→2) n'a jamais fermé (condition limitée à `btn == 1`).

**Preuves** : `--check` ok ×3 (island 40 règles, dock 8, safe-mode 3) ; sonde de
survie post-correctif (5 événements souris dont 3 clics droits injectés, exit 0,
aucune erreur Luau) ; comportement inchangé pour les autres interactions.

**Limite assumée** : la vérification bout-en-bout par un clic droit RÉEL
(chemin KWin → wl_pointer) n'a pas pu être automatisée — `ydotool`, `wlrctl`,
`dotool`, `kdotool` absents de la machine. Test manuel proposé : lancer
`islansia.sh launch` puis cliquer droit sur l'île — elle doit rester affichée.
Installer `wlrctl` permettrait d'automatiser ce test (à la demande).

## Bug B — « l'écran s'assombrit légèrement quand Islansia tourne »

**Mesure** (spectacle `-b -n -f`, 2 captures/état + témoin sans île ; points
échantillonnés et crops 200×60/200×40 comparés pixel à pixel en Python après
dump `txt:` — la métrique AE d'ImageMagick s'est révélée inutilisable ici, elle
renvoyait 2.4e6 sur un crop de 8000 px) :

| Point | Sans île | Île compacte | Île étendue | Verdict |
|---|---|---|---|---|
| P2 (3520,800) HDMI centre | (20,22,24) ×5 | idem | idem | aucun dim global |
| P3b (3000,64) bande HDMI hors île | (29,31,34) | **(29,31,34)** = identique | **(28,30,33)** | dim = formule exacte de 8 % de `#0d1014` (29×0.92+13×0.08=27.7…) |
| P5 (1300,200) sous la bande | base | base | base | le voile s'arrête à la hauteur de surface (128) |
| P1/P3 (DP-3) | — | — | — | fond d'écran animé : base changeante, vote multi-captures obligatoire |

**Cause** : `island.plm` — le fond overlay (`color: overlay` `#0d1014`,
`opacity: 8%` en expanded) couvrait `size: screen.width, screen.height`, soit la
bande pleine largeur : 8 % de voile sur tout le haut de l'écran **hors de l'île**
en mode étendu. En compact (0 %) : aucun dim (c'est le « teste avec 0 % » demandé).
Aucune opacité sans `%` trouvée dans les scènes (les valeurs nues restantes sont
des bindings de lets/props déjà en %). `dock-maquette.plm` n'est référencé par
aucun script (jamais chargé) ; aucun reste de sonde (aucun pleamar actif au départ) ;
l'interface D-Bus KWin 6.7.5 `/Effects` n'expose pas `loadedEffects` (introspection)
— la mesure pixel prime.

**Correctif à la source** : l'overlay est réduit à la boîte englobante du trapèze
(`from: tl_x, 0; size: screen.width * panel_w_pct, panel_h_px`). Rendu de l'île
inchangé : l'overlay reste peint AVANT les deux `path` (ordre de rendu), sous le
coal à 94 %, et couvre toujours la boîte englobante — seule la bande hors île
s'éclaircit.

**Preuve (après correctif)** : bande hors île **strictement identique** île
étendue vs île arrêtée — DP-3 : **0/12000** pixels différents ; HDMI : **0/8000** ;
bruit même état = 0. Avant correctif : 12000/12000 pixels différaient sur les
mêmes crops (voile + fond animé, delta ≤ 19/canal). Intérieur de l'île : deltas
±2 entre sessions = variation du wallpaper (6 % transparaît sous le coal 94 %),
la formule intérieure étant inchangée. Limite : la fenêtre de mesure suppose le
wallpaper statique (vérifié : 0 diff à 0.4 s d'écart) ; le bureau HDMI était
animé par ailleurs (fenêtres déplacées par l'utilisateur), les zones de mesure
ont été choisies hors de ces perturbations.

---

# Passe 12 (2026-11-11) — recentrage de la plage de défilement du titre

Environnement : KDE Plasma Wayland (kwin 6.7.5), pleamar 0.4.31 (commit 0fe8d911f), HEAD `8de3039`
+ éditions `shell/` non commitées. Sonde : copie de `island.plm`+`island.luau` sous
`/tmp/sonde_titre12/` (nom de scène unique), fond noir opaque, titre `#ff00ff`, 2 repères
`#ffff00` aux bords de la fenêtre (écrits après les `path`), bus D-Bus privé (aucun lecteur
MPRIS), `--screen HDMI-A-2` (1920), mode lecteur (1). Les mesures de texte sont des bbox
de pixels (dump `magick txt:` + Python), jamais du contenu lu.

## Diagnostic mesuré (AVANT correctif)

1. **La mesure est exacte — cause n°4 (mesure sous-estimée) RÉFUTÉE sur ce build.** Titre
   long 89 chars (accents + emoji) : `title_w.width` = 546.62, bbox rendue = 545 px
   (fenêtre élargie par sonde, texte statique). « Hello » : 33.39 mesurés. « Mme Pavoshko » :
   98.58 mesurés.
2. **La plage [0..1] était géométriquement symétrique — cause n°2 (bornes fausses) RÉFUTÉE.**
   Phase 0 → magenta AUCUN (texte entièrement sorti à gauche), phase 1 → AUCUN (sorti à
   droite), phase 0.5 → centré.
3. **« Mme Pavoshko » ne déborde pas** : 98.58 < fenêtre 133.63 (compact 1920) → seuil
   correct, statique, capture marges L=19.5 / R=18.5 px, **non coupée**. Le symptôme rapporté
   ne se reproduit pas sur le code committé `8de3039`.
4. **La cause réelle est le DESIGN du cycle** : le convoyeur « sortie à droite, réentrée à
   gauche » (choix du 2026-11-11) n'a AUCUN repos aligné — phase 0 = texte entièrement HORS
   de la fenêtre, phase 1 = entièrement HORS de l'autre côté, bouclage par SAUT sans pause.
   Le texte ne touche jamais les bords de la zone au repos, et la boucle paraît décalée.

## Formules

- **AVANT** : `title_span = title_w.width + title_win_w + title_gap*2` ;
  `title_shift = (title_phase - 0.5) * title_span` ; boucle sens unique 0→1 avec wrap
  (`phase -= floor(phase)`), aucun repos.
- **APRÈS** : `title_travel = max(title_w.width - title_win_w, 0)` ;
  **`title_shift = (0.5 - title_phase) * title_travel`** — phase 0 = premier caractère au
  bord gauche (`+travel/2`), phase 1 = dernier caractère au bord droit (`-travel/2`) — les
  deux repos sont symétriques autour du centre de la zone. Luau : machine à états
  pause 1,5 s → aller → pause 1,5 s → retour, **vitesse identique 90 px/s dans les deux
  sens**, phase strictement bornée [0,1] (plus de wrap), repos `motion.reduced` au centre
  (phase 0.5), toute nouvelle boucle part du repos départ, offset remis à 0 au changement
  de morceau. `letter_opacity` : zone de fondu déplacée **À L'EXTÉRIEUR** de la fenêtre
  (`win/2 + fade` au lieu de `win/2 - fade`) — sinon le caractère du bord serait éteint
  exactement au repos demandé ; un glyphe mal estimé peut dépasser la fenêtre d'un
  demi-glyphe, absorbé par la marge de 1.04 % entre fenêtre et trapèze.

## Vérifications (sonde HDMI 1920, compact)

| # | Contrôle | Attendu | Obtenu | Code |
|---|----------|---------|--------|------|
| 1 | `pleamar --check` island / safe-mode / dock-maquette | ok ×3 | ok (island 77 prop / 148 instr / 40 règles) | 0 ×3 |
| 2 | Repos phase 0 (figé par sonde) | 1ᵉʳ char au bord gauche | magenta xmin = 894 vs bord 893.5 → **marge 0.5 px** | ✓ |
| 3 | Repos phase 1 (figé) | dernier char au bord droit | magenta xmax = 1025 vs bord 1025.5 → **marge 0.5 px** | ✓ |
| 4 | « Mme Pavoshko » (tient) | centré, immobile, marges égales | x[913..1007], marges 19.5 / 18.5 px | ✓ |
| 5 | « Hello » (court) | centré, immobile | x[948..974], marges 54.5 / 51.5 px | ✓ |
| 6 | Cycle libre `--record` 27 s | pauses ~1.5 s aux deux repos, jambes égales, borné 0..1 | pauses **1.42 / 1.33 s**, jambes **4.6 s** (= 413 px à **89.8 px/s**), phase 0..1 strict | ✓ |
| 7 | Mesure vs phase (emoji / sans emoji) | indépendante de la phase | 546.618 constant (0/0.5/1) ; 509.490 constant | ✓ |
| 8 | Gate Rust : 193 workspace + 14 settings + 9 cava, clippy `-D warnings` ×2, fmt | vert | **vert** | 0 |
| 9 | shellcheck + `bash -n` ×3, `validate_artifacts.py` | clean / pass | **clean / pass** (180 risk_ids) | 0 |
| 10 | Runtime `.luau` | aucune erreur | `running in … handlers`, 0 `runtime error` | ✓ |
| 11 | Banc `session_jetable.sh` | 91 ok / 0 échec hors C4 | voir note C4 ci-dessous | — |

## Limites et observations honnêtes

- **Pont mesure→fact lent sous injection `--say`** (1,5 à ~11 s observés quand le texte ne
  re-rend pas) : sans effet visuel — pendant l'attente le titre est DÉJÀ au repos demandé
  (aligné au bord gauche) ; en bus MPRIS réel la mesure arrive avec le re-rendu du texte
  (< 1,5 s mesuré). Le sondage 500 ms auto-corrige.
- **Excursion transitoire de la mesure sur texte en MOUVEMENT** (546.6 → 611.6 → 546.6 en
  ~0,3 s) : auto-correctrice ; effet = brève fluctuation de la vitesse.
- L'estimation de position par lettre (largeur moyenne) est faussée par les **emoji**
  (~±20 px observés au milieu du cycle) — borné par la marge fenêtre/trapèze ; ne touche
  pas les repos (alignés au bord réel du texte).
- Un clic extérieur sur l'île sonde (elle occupe la place de l'île réelle sur le bureau) a
  brièvement étendu la fenêtre pendant une mesure — perturbation externe, pas du code.
- **Incident à consigner** : le nettoyage de fin de sonde a tué l'île RÉELLE de l'utilisateur
  (`pgrep -x pleamar | head -1` a attrapé le mauvais PID après le `--say quit` de la sonde).
  Elle a été relancée à l'identique dans son bac à sable `session-manuelle` existant
  (`islansia.sh launch`, env du sandbox `/tmp/islansia-manuel.SQQiPu`, socket périmé retiré)
  et vérifiée vivante (`--say island "get mode"` répond).
- **Banc** : C4 attendu (éditions `shell/` non commitées au moment du banc) → **90 ok / 9 info /
  1 échec = C4 uniquement** ; preuve que le banc n'écrit rien : `sha256sum shell/*` identique
  avant/après. **Piège nouveau (outillé)** : le banc nettoie les `pleamar` de la SESSION
  RÉELLE (C3 « processus restants ») — l'île de l'utilisateur a été tuée par le banc et a dû
  être relancée une 2ᵉ fois dans son sandbox (`islansia.sh launch`, socket périmé retiré).
  Après un `session_jetable.sh`, TOUJOURS vérifier et relancer l'île réelle.
- **Pas de test unitaire Luau** : le dépôt n'a pas de harnais de test `.luau` ; la fonction
  d'offset/bornes (expressions `.plm`) et la machine à états (`.luau`) sont vérifiées par le
  harnais du projet (`--record`, `--say`, captures pixel), conformément aux conventions.
- Non testé : la copie DP-3 (2560) de `screens: each` (sonde restreinte à HDMI-A-2) et le
  mode étendu en capture — la formule ne dépend que de `screen.width`/`panel_*` par copie,
  mais la mesure n'a pas été reprise sur ces états.
- L'île réelle a rechargé la scène corrigée à chaud (`get title_travel_px` répond) ; le
  symptôme initial n'a pas pu être rejoué sur la session réelle (aucun titre long en lecture
  pendant la passe).

---

# Passe 13 (2026-11-11) — régressions du lecteur (titre, bandes cava) et voile résiduel

Environnement : KDE Plasma Wayland (kwin 6.7.5), pleamar 0.4.31 (0fe8d911f). HEAD toujours
`8de3039` : **la passe 12 est non commitée** — c'est l'arbre de travail qui est suspect n°1.
Sonde `sonde_titre13` (copie instrumentée de island, /tmp) lancée sur le bus de session
RÉEL (le vrai lecteur MPRIS alimente la sonde — différence clé avec la passe 12 qui
utilisait un bus privé) ET sur bus privé pour les titres contrôlés. Mesures pixel via
dumps `magick txt:` ; `colors.json` factice (16 bandes à 60, orange) écrit dans le dossier
`files` de la sonde APRÈS son démarrage pour rendre les barres mesurables (le watcher ne
relit pas un fichier déjà présent à l'abonnement).

## Bug A — « mode petit : le titre ne défile plus » et Bug C — « mode développé : coupé des deux côtés, immobile »

**Reproduction** : NON reproductible sur l'arbre actuel. Mesures : (1) l'île RÉELLE en
marche défile (phase 1 → 0.83 → 0.47 → 0.10 → 0 → 0.08 en 6 s, `motion.reduced = 0`) ;
(2) la sonde bus réel : phase 0.57 → 0 en 8 s puis cycle complet ; (3) trace frame-par-frame
60-90 s : pauses 1,5 s aux deux repos, jambes ≈ 3,3 s = 89,9 px/s dans les DEUX sens,
phase strictement dans [0,1] ; (4) les plateaux longs de la trace s'expliquent tous (rafales
`--say` = 600 ms de blocage logique chacun ; arrêt correct en développé quand le titre tient).

**Causes réelles établies** :
1. **Fenêtre de latence après changement de titre** (vue par l'utilisateur pendant la passe
   12) : le texte se rend immédiatement avec la nouvelle chaîne mais la mesure
   `title_w.width` et les facts pontés restent périmés (jusqu'à ~11 s mesuré passe 12 sous
   `--say`) → titre centré débordant, statique, coupé des deux côtés = le symptôme exact
   de C ; à la reprise, `start_title_scroll_if_needed` repart du repos départ.
2. **Fondu par lettre trop fin** : `title_fade = max(win×6%, 0.15%·W)` = **8 px en compact**
   (< 1 glyphe) → le caractère du bord était éteint au repos (« Ce soir ne sors p » : la
   queue « as » fondue) et tout petit débordement paraissait tranché. Mesuré : la bbox
   magenta d'un titre de 415 px reste x[889..1036] — une tranche de ~150 px.
3. **Risque tempête de redémarrages** (durci, non observé) : chaque événement
   `fact:media.title` ré-armait la pause de 1,5 s ; mesuré passe 13 : **0 événement en 42 s**
   en régime établi (le titre MPRIS est rempli avant l'abonnement de la logique) — mais le
   comportement « Firefox réécrit ses métadonnées » est documenté.

**Correctifs** : (a) `title_fade = min(max(title_win_w * 6%, screen.width * 0.8%),
screen.width * 1.04%)` — plancher ≈ 1 glyphe (15,4 px à 1920), plafond = la marge trapèze
(rien ne peint hors du trapèze) ; (b) déduplication du redémarrage (`v == last_title →
return`) ; (c) le comportement de repos/cycle reste celui de la passe 12 (conforme à la
commande). **Preuves** : repos figés phase 0/1 = premier/dernier caractère à ~1,5 px des
bords de fenêtre (captures `A_p000/A_p100`) ; cycle libre pauses 1,51/1,47 s, jambes
89,9 px/s ; « Mme Pavoshko » travel=0 dans les deux modes.

## Bug B — « les bandes cava disparaissent quand le titre est trop long »

**Reproduction et cause (mesurées)** : avec `colors.json` factice (bandes=60), **0 pixel de
couleur de barre en compact** alors que `band_4 = 60` est bien lu par `--say`. Cause :
`size: …, sp_h * bar_scale` re-multipliait par `bar_scale` une hauteur qui porte DÉJÀ
`bar_scale` et son plancher → **1,92 × 0,45 = 0,86 px de haut = sous-pixel, invisible**
(même mécanisme que le « 0,69 px ne se voit pas » documenté passe 11). Le commentaire du
code disait déjà « sp_h porte DÉJÀ bar_scale » — le double-produit contredisait le
commentaire. La disparition « avec un titre long » = ce défaut + le titre (statique pendant
la fenêtre de latence de A/C) peint par-dessus la bande y des barres.

**Correctifs** : (a) hauteur rendue = `sp_h` (le plancher gagne) → 1,92 px en compact,
3,96 px en étendu (inchangé) ; (b) **règle de largeur titre/cava** (demandée) :
`title_win_bars = avail_w_title − 2*(sp_gap + sp_len*bar_scale + 0.1%·W)` et
`title_win_w = min(avail_w_title − 1.04%·W, title_win_bars)` — la fenêtre ne mord jamais la
réserve des barres (compact 1920 : 133,6 → 120,0 px ; DP-3 : 160,0 px mesuré sur l'île
réelle ; étendu 1920 : 485,6 → 440,3 px). **Preuves** : 118 px orange à gauche + 93 px à
droite (8 barres × ~15 px attendus) ; au repos, les barres restent hors de la fenêtre à
toute énergie ; pendant les jambes, le balayage des glyphes couvre transitoirement la bande
(inhérent au partage de la bande y — documenté comme limite).

## Bug D — « voile sombre de faible opacité autour de l'île, en bas à droite du mode développé »

**Reproduction (mesurée)** : sonde fond noir, développé : profil y=110 → x 3754..3787 =
**(1,1,2)** = l'overlay 8 % (#0d1014) sur le fond noir — le voile existe dans le triangle
entre le flanc oblique et le coin de la boîte englobante (38,4 × 120 px à chaque coin bas).
Cause : le correctif passe 11 bornait l'overlay à la BOÎTE ENGLOBANTE (`from: tl_x, 0;
size: panel_w·W, panel_h`) dont les coins bas dépassent des flancs obliques (le flanc
rentre de `sdx` = 2 %·W entre le haut et le bas). La mesure passe 11 (bande médiane à
y=64) ne traversait pas les coins.

**Correctif** : l'overlay devient un **`path`** avec la géométrie EXACTE du trapèze coal
(mêmes commandes move/line/curve/close), même position d'écriture (avant les deux `path`,
ordre de rendu conservé). **Preuve post-correctif** : coin bas-droit 30×30 = 888/900 px
(0,0,0) purs (le reste = anticrénelage du flanc), coin bas-gauche idem hors de la courbe ;
intérieur inchangé (20,24,28) ; hors bbox (0,0,0).

## Découverte outillée : le store de facts est GLOBAL entre les copies de `screens: each`

Sans `--screen`, une sonde sur deux copies lit des facts **mélangés** (dernier écrivain
gagnant) : `title_clip_px` valait 120 (HDMI) ou 160 (DP-3) selon la copie qui a écrit en
dernier, alors que `screen.width` lu par `--say` reste celui de la copie 1. Toute assertion
de valeur doit donc tourner sur UNE copie (`--screen <nom>`). Conséquence pour l'île
multi-écran : la logique Luau voit le win/travel de la copie qui a écrit en dernier — le
mouvement reste cohérent (la phase est une fraction convertie par chaque copie avec SON
travel) mais la vitesse en px/s n'est exacte que sur la copie dont le travel correspond.
(Constat de passe 13, non corrigé — conception à revoir si l'exigence de vitesse par copie
devient forte.)

## Harnais de test (demande « test unitaire Luau »)

Aucun interpréteur Luau autonome sur la machine (luau/lua absents) : le harnais
`scripts/test_moteur_titre.sh` exécute les assertions À TRAVERS pleamar (seul exécuteur
Luau disponible). Il génère une sonde instrumentée sous /tmp (dépôt jamais modifié, pont
de test `t_avail_px` ajouté à la copie seule), bus D-Bus privé + `--screen` unique, et
asserte T1 seuil (travel=0) compact+étendu, T2 bornes (travel = W−win), T3 règle de
largeur cava (fenêtre = min des deux bornes), T4 mouvement borné 0..1. **Résultat :
7/7 PASS** (shellcheck clean).

## Porte de validation passe 13

| # | Contrôle | Résultat |
|---|----------|----------|
| 1 | `pleamar --check` island / safe-mode / dock-maquette | ok ×3 (island 82 prop / 148 instr / 40 règles) |
| 2 | cargo test workspace / settings / cava (stable) | 7 × « ok », 14, 9 — 0 échec |
| 3 | clippy `-D warnings` ×2, `fmt --check` | silencieux, clean |
| 4 | shellcheck ×4 (+ test_moteur_titre.sh), validate_artifacts | clean, pass |
| 5 | `scripts/test_moteur_titre.sh` | 7/7 PASS |
| 6 | Repos phase 0/1 (captures pixel) | 1ᵉʳ/1 ᵈᵉʳ caractère à ~1,5 px des bords |
| 7 | Cycle libre (`--record`) | pauses 1,51/1,47 s ; jambes 89,9 px/s ; phase ∈ [0,1] |
| 8 | Barres compactes (colors.json factice) | 118 + 93 px orange (0 avant correctif) |
| 9 | Voile coins (profil pixel) | (0,0,0) hors trapèze — était (1,1,2) uniforme |
| 10 | Banc `session_jetable.sh` | voir note (C4 attendu, éditions shell/ non commitées) |

## Limites honnêtes

- A/C « ne défile jamais » n'est PAS reproductible sur l'arbre corrigé ; le diagnostic
  repose sur l'exclusion mesurée des causes et sur les symptômes cohérents avec la fenêtre
  de latence + le fondu fin. Si l'utilisateur revoit un titre immobile, capturer l'état
  (`--say island "get title_phase"` ×2 espacé) pour trancher.
- Le pont mesure reste lent quand le texte ne re-rend pas (1,5-11 s mesuré) : pendant
  l'attente le titre est déjà au repos départ — mais l'affichage pendant la latence utilise
  la mesure PÉRIMÉE (titre centré coupé) : c'est la limite résiduelle visible d'A/C.
- Bandes vs titre : le balayage des glyphes couvre transitoirement les barres pendant les
  jambes (partage de la bande y en compact) — « toujours visibles » n'est vrai qu'aux repos
  ; déplacer les barres ou le titre serait une décision de design.
- Le store de facts global entre copies (voir ci-dessus) est constaté, non corrigé.

---

# Passe 14 (2026-11-11) — boucle infinie du titre à sens unique + défilement indépendant de la pause

Environnement : KDE Plasma Wayland (kwin 6.7.5), pleamar 0.4.31 (0fe8d911f), branche `dev`
(HEAD `8de3039`, éditions passe 12-14 non commitées). Deux sorties (DP-3 2560 à x=0,
HDMI-A-2 1920 à x=2560). Sonde de capture : copie instrumentée de island sous
`/tmp/captures_titre14/` (fond noir opaque, titre `#ff00ff`, 2 repères `#ffff00` aux bords
de fenêtre écrits après les `path`, pont de gel en copie seule) ; records : copies sous
`/tmp/record_titre14/`. **Aucun titre ni artiste n'est journalisé** (§20.1 règle 8) — le
titre long utilisé est celui fourni par l'utilisateur dans l'ordre (référencé ici par sa
largeur mesurée : 383,8 px en compact 1920).

## Bug A — « le titre ne fait pas de boucle »

**Cause réelle (code d'AVANT, `shell/island.luau`)** : `advance_scroll` bornait la phase
par **clamp + inversion** (`going_back`) aux repos 0/1 avec `PAUSE_S = 1,5 s` à chaque bord
(ancien `island.luau:206-221`) et `title_shift = (0.5 − title_phase) * title_travel`
(`island.plm:482`). La machine était un **aller-retour** (choix de la passe 12), jamais une
boucle : la phase ne repartait à 0 que par la jambe retour ou un changement de morceau
(`restart_title`, `start_title_scroll_if_needed`). Les pistes « clamp au lieu de modulo »
et « fact bloqué à 1 » étaient donc exactes ; la piste « title_span ne compte pas texte +
fenêtre » s'appliquait au convoyeur d'origine (passe 12 l'avait remplacé par `travel`).

**Cause réelle (code d'APRÈS)** : phase = **fonction pure du temps**,
`fact.title_phase = ((os.clock() − scroll_t0) * SCROLL_PX_PER_S / span) % 1`, avec
`title_span = title_w.width + title_win_w + title_fade * 4` et
`title_shift = (title_phase − 50%) * title_span` quand le texte déborde (0 sinon). Le
wrap 1→0 est invisible : à phase 0 et 1⁻ le texte est entièrement hors champ et éteint
(le fondu s'annule à `win/2 + fade` du centre ; 2×fade suffisent, 2 de plus couvrent
l'erreur ±1 glyphe). Démarrage au **centre** (phase 0.5 — un nouveau titre apparaît
lisible immédiatement), tout arrêt recentre (phase 0.5), ré-ancrage **conservant la phase
rendue** quand le span change en cours de cycle (latence de mesure) — aucun saut.

## Bug B — « le titre s'arrête de défiler quand la musique est en pause »

**Diagnostic** : l'hypothèse « mise à jour de `title_phase` partage le timer ou la
condition de `media_progress` » est **absente du code d'avant** (aucune référence à
`media.playing`, `media.position` ou `media_progress` dans le chemin du titre — grep
complet sur `shell/`). **Non reproduite à la mesure** :

| État de lecture | Mesure | Vitesse |
|---|---|---|
| Aucun lecteur (bus D-Bus privé, `media.playing = false` tout du long) | `--record title_phase` 44 s, 32 s de mouvement | **90,00 px/s** (5 wraps), dont **90,00 px/s sur les 10 dernières secondes** |
| Lecteur réel EN LECTURE (`media.playing = 1` sur 100 % des trames de mouvement) | `--record title_phase,media.playing,…` 40 s, bus réel | **89,59 px/s** (7 wraps ; span 501,8 px) |

Le défilement ne dépend donc pas de l'état de lecture, ni dans l'ancien code ni dans le
nouveau. **Hypothèse (non prouvée, présentée comme telle)** pour l'observation utilisateur :
les repos de 1,5 s aux deux bords et le rebond de l'ancienne machine lisaient comme « un
passage puis ça s'arrête ». Le nouveau moteur rend l'indépendance **structurelle** (la
phase ne lit rien d'autre que `os.clock()`).

**Note de données** : pendant le record B, `media_progress` est resté à 0 alors que le
lecteur était en lecture — la longueur/position n'est pas publiée par ce lecteur sur ce
morçeau ; comportement préexistant du service media (contournement ancre+horloge passe 12
non déclenché sans longueur), hors périmètre du moteur de titre.

## Harnais (tests unitaires Luau de la fonction de phase)

`scripts/test_moteur_titre.sh` réécrit — pas d'interpréteur Luau autonome (luau/lua
absents) : les assertions passent À TRAVERS pleamar. Un pont de test (copie sonde
seulement) échantillonne la phase à `every(16)` **sans aucun `--say`** (chaque `--say`
gèle la logique 600 ms) et vérifie :

| # | Assertion | Résultat |
|---|---|---|
| T1a-d | un titre qui tient → phase immobile à 0.5 (compact ET étendu) | PASS |
| T2a-b | `title_clip_px == min(avail−marge, avail−2·(gap+len·scale))` (règle cava) | PASS (120,00004 / 440,319) |
| T3a-b | `title_fade_px == min(max(win·6%, 0.8%·W), 1.04%·W)` | PASS (15,36 / 19,968) |
| T4a-b | phase == `((t−t0)·v/span + 0.5) % 1` aux instants t = 0, 0.5T, 1T, 2.3T | PASS, **err max 0,0008** |
| T5 | 0 ≤ phase < 1 sur toute la fenêtre (0,00024..0,99863) | PASS |
| T6 | vitesse moyenne (horloge réelle, sans IPC) | PASS, **90,00 px/s** |
| T7 | wraps observés (retours de boucle) | PASS, 2 wraps, span 666,5 px |
| T8 | `media.playing == false` pendant la fenêtre et vitesse nominale | PASS |

## Captures du retour de boucle (sonde gelée, titre long fourni)

Gel par occupation du créneau `scroll_timer` (les `--say fact` n'émettent pas
d'événement `fact:X` vers la logique — mesuré — donc gel par poll `every(50)` + timer
no-op ; les timers déjà enregistrés capturent la VALEUR des fonctions locales : réassigner
le local ne les change pas). Phases posées à la main, deux captures par point (vote) —
pixel-attribution par dumps `magick txt:` (repères jaunes = bords de fenêtre ; magenta =
texte) :

| Phase | Mode | Magenta mesuré (px, crop centré) | Prédiction géométrique | Verdict |
|---|---|---|---|---|
| 0.50 | compact | [333..440] (3 votes identiques) | centré dans [340..460] | centré ✓ |
| 0.94 | compact | aucun | texte entièrement éteint dès ~0,94 | pas de coupure ✓ |
| 0.93 | compact | **[452..464]** | texte_left 451,2 | amène de sortie à droite ✓ |
| 0.07 | compact | **[345..347]** | texte_right 348,8 | amène d'entrée à gauche ✓ (miroir) |
| 0.50 | étendu (titre qui TIENT : 383,8 < 440,3) | [187..613] immobile | centré, statique | contrat « tient = centré » ✓ |
| 0.94 | étendu (titre de harnais, 546,6 px) | **[597..613] + [622..625]** | texte_left 596,1 | amène à droite, peint dans le fondu SANS coupure ✓ |
| 0.06 | étendu (idem) | **[182..202]** | texte_right 203,9 | amène à gauche — **miroir exact de 0.94** ✓ |
| 0.98/0.02 | les deux modes | aucun | texte entièrement sorti | wrap invisible ✓ |

Fichiers : `/tmp/captures_titre14/` (A-H + I/J, votes _1/_2/_3).

## Porte de validation passe 14

| # | Contrôle | Résultat |
|---|---|---|
| 1 | `pleamar --check` island / safe-mode / dock-maquette | ok ×3 (island 82 prop / 148 instr / 36 règles) |
| 2 | `cargo test --workspace --locked` | **193, 0 échec** |
| 3 | `cargo test settings` / `cargo +stable test cava` | 14 / 9, 0 échec |
| 4 | `cargo clippy … -D warnings` ×2 / `cargo fmt --check` | silencieux / clean |
| 5 | shellcheck + bash -n (scripts) / validate_artifacts | clean / pass |
| 6 | harnais `scripts/test_moteur_titre.sh` | **14/14 PASS** |
| 7 | records vitesse | 90,00 px/s (sans lecteur) / 89,59 px/s (lecteur réel en lecture) |
| 8 | île réelle | rechargée à chaud, phase en boucle vérifiée (`get title_phase` ×2) |

## Limites honnêtes

- **Ordre de lecture inversé** : le texte entrant par la gauche, sa FIN apparaît d'abord
  (le moteur déplace le texte de gauche à droite). C'est le sens « sortie à droite,
  rentrée à gauche » choisi par l'utilisateur ; le sens opposé (entrée par la droite)
  serait un changement d'un seul signe dans `title_shift`.
- En compact, le texte est **entièrement éteint ~0,3 s par cycle** (la marge 4×fondu
  dépasse la somme des fadings) : un bref blanc entre deux tours, pas un saut.
- Le pont de géométrie repose sur des règles `on change` à source unique (pièges mesurés
  : première évaluation, `screen.width` = 0 dans un corps de règle, fondu constant en
  compact) — le cas « rechargement à chaud sans changement de géométrie » fonctionne car
  les facts **persistent** (constaté) ; une exécution à frais vierge repasse par la
  transition initiale des props qui déclenche les règles.
- Deux captures du premier essai (G/H) ont montré le wallpaper alors que la sonde répondait
  encore (surface momentanément non visible sous charge — frames de 1006 ms constatées
  pendant le run) ; remplacées par la passe finalisée avec votes ×2-3 et `--stall 50`.
- Store de facts global entre copies `screens: each` : inchangé (passe 13) — la vitesse
  px/s n'est exacte que sur la copie dont le span correspond au store.
- Banc `scripts/session_jetable.sh` : **90 ok / 9 info / 1 échec = C4 uniquement** (les
  éditions shell/ de la passe, non commitées — C4→0 au commit). Premier essai avec le
  mauvais binaire (`ISLANSIA_SETTINGS` pointait sur le CLI `islansia`, qui refuse
  `--config` → 15 échecs B) ; réglé avec
  `crates/islansia-settings/target/release/islansia-settings`. Preuve que le banc
  n'écrit rien : `git status --porcelain shell/` = exactement les 2 fichiers de la
  passe (`island.plm`, `island.luau`). Cette fois le banc n'a PAS tué l'île réelle
  (C3 ne compte que sa propre session).


---

# Passe 15 — UI finale : lecteur complet, opacité 50/80 + glass, notifications réelles, mode Appel, Paramètres réel, horloge (2026-11-11)

## Portée

**Mandat utilisateur** : « termine le projet, surtout l'UI, version utilisable à fond » (agents autorisés, progression notée dans PROJECT_CONTEXT.md). Décisions du plan passe 15 respectées : lecteur complet en premier, opacité 50/80 alignée sur la spec §6.1, Mode Appel branché sur KDE Connect, notifications réelles ensuite.

**Fichiers modifiés** : `shell/island.plm` (+47 lignes de déclarations, pochette, transport, notifications, appel, date), `shell/island.luau` (ponts media_cmd/seek_to/dismiss_row/clear_notes/settings_launch, watcher notifications, pont has_art, writer media_time, câblage KDE Connect), `scripts/test_moteur_titre.sh` (ancre de patch mise à jour : la fenêtre titre est réduite de `cov_w`), `scripts/session-manuelle.sh` (lien sandbox `islansia-settings`), `docs/VALIDATION.md`, `PROJECT_CONTEXT.md`. Le dépôt Rust : **aucun fichier touché**.

## Ce qui a été vérifié (mesures et preuves)

| # | Vérification | Méthode | Résultat |
|---|---|---|---|
| 1 | Syntaxe scène | `pleamar --check shell/island.plm` | ok · 124 properties, 492 instructions, 72 rules, 44 zones |
| 2 | Boot logique | journal île réelle | `logic · island.luau running · 18 handlers, 2 timers`, 0 erreur runtime |
| 3 | Permissions reconnues | journal | `commands: islansia-settings, gdbus monitor · services: clock, media, media.*, files, notifications.*` |
| 4 | Performance | cycle île réelle | mean 4,17-4,62 ms / p99 5,3-7,4 ms (budget 165 Hz = 6,06 ms) — aucun « does not keep up » |
| 5 | Transport bout-en-bout | `--say press media_play` / `press seekbar` (île réelle, VRAI bus MPRIS) | event media_cmd / seek_to émis ; le lecteur RÉEL a basculé puis a été rétabli (playerctl pause + position 83 s) ; seek → reanchor → progress 0,5 confirmé |
| 6 | Durée formatée | capture + cohérence | « 0:27 / 5:08 » = 0,0877 × 308 s exact ; écrite par le Luau (media.position figé entre signaux) |
| 7 | Glyphes transport | capture ×2,5 (île DP-3 complète) | \|◀ ▶ ▶\| rendus, centrés sous l'artiste, dans le trapèze |
| 8 | Notifications : prise du nom | `busctl --user status org.freedesktop.Notifications` | PID = l'île |
| 9 | Notifications : affichage | capture ×2,5 | compteur « 4 notifications », 4 lignes « App · titre », 4 croix ×, « Tout effacer », pastilles — aucun débordement |
| 10 | Dismiss par ligne | 2 notifications puis `press dismiss_0` | dismiss_1 disparu du describe (count 2→1) |
| 11 | Clear | `press clear_btn` après restart | zones disparues (count 0) |
| 12 | Icônes compactes | capture ×3,5 | icône Firefox rendue à droite de « 22:55 », aucun chevauchement |
| 13 | Mode Appel (affichage) | `fact call_ringing true` + capture | « Appel entrant » en warning, centré ; enfant `gdbus monitor --dest org.kde.kdeconnect` vivant |
| 14 | Bouton Paramètres | `press settings_btn` (lien sandbox créé) | islansia-settings lancé (PID confirmé), testé puis arrêté |
| 15 | Gate Rust | cargo test/clippy/fmt ×3 crates | 193 + 14 + 9 tests verts, clippy `-D warnings` muet, fmt clean |
| 16 | Gate scripts | shellcheck + bash -n ×4 scripts | clean |
| 17 | Artifacts | validate_artifacts.py | pass (180 risks, schema valid) |
| 18 | Moteur du titre (régression) | `scripts/test_moteur_titre.sh` | **14/14 PASS** (T4b err 0,0008 ; T6 90,00074 px/s ; T7 2 wraps) — fenêtre/fondu re-calés avec `cov_w` |

## Découvertes pleamar 0.4.31 outillées (preuves dans le pin)

1. **Flèche `->` obligatoire pour livrer un `emit` au Luau** — render.rs:3212-3216
   (`if goes_out && !from_logic { to_logic.send(Event::Signal(...)) }`), compiler.rs:2276-2288
   (`let outgoing = c.sym("->")` → `outgoing_signal`). Sans flèche : l'événement ne circule
   qu'entre règles de la scène. Symptôme piégeux : `--say press X` répond « event Y » alors
   que le handler ne tourne jamais, `--check` passe.
2. **Slot LISTENER unique du service notifications** (notifications.rs:252) : la déclaration
   de scène `service notifications { list: notes }` et `sys.watch("notifications", …)` se
   l'écrivent dessus — le dernier gagne. Route retenue : PAS de déclaration de service ; le
   watcher Luau remplit `model.notes = list` (motif 10-luau-logic.md:260) et garde la liste.
3. **Commandes du hub exigeant un watcher** : `sys.call("notifications.*")` sans
   `sys.watch("notifications")` → « the notifications service is not running »
   (notifications.rs:353) ; et `sys.call` en échec **lève** une erreur Luau
   (logic_luau.rs:1277), il ne renvoie pas de valeur d'erreur.
4. **Hot-reload insuffisant après un changement de services** (déclaration, retrait,
   watcher) : la liste du modèle est restée figée après reload ; kill + relaunch requis.
5. **`--object-path` de `gdbus monitor` est un EXACT-MATCH** (jamais un subtree) — prouvé
   par sonde PyGObject (signaux exact + enfant ; seul l'exact est livré). Les signaux
   telephony vivant sous `/modules/kdeconnect/devices/<id>/telephony`, l'écoute se fait
   SANS object-path : `gdbus monitor --session --dest org.kde.kdeconnect`.
6. **KDE Connect 26.08.1 (source prouvée, identique au master)** : le PC n'émet
   `callReceived` que pour `ringing` et `missedCall` ; `talking` et la fin d'appel ne
   produisent AUCUN signal D-Bus → minuterie de sécurité 4 min pour sortir du mode appel.
   Un appareil apparié joignable est présent sur la machine. Vie privée : seul le 1er
   argument (event) est parsé — jamais le numéro ni le nom (§20.1 r.8).
7. `--say "fact X v"` sur un bool : `true`/`false` exigés — `1` est ignoré silencieusement.
8. Sonde SANS dbus-run-session = VRAI bus : ses commandes media.* touchent le lecteur réel
   de l'utilisateur (le test a basculé la lecture, puis l'a rétablie) ; dbus-run-session
   obligatoire pour tout test qui pousse des commandes.

## Limites honnêtes

- **Pochette** : dépend de `media.art` publié par le lecteur comme chemin local (`/…`).
  Le lecteur du jour (Firefox/MPRIS pour une vidéo) n'en publie pas → pas de pochette,
  comportement attendu (garde `has_art`). À re-tester avec un lecteur qui publie une art.
- **Translucidité 50/80 + glass** : compiles et rendu stable, mais le wallpaper sombre et
  uniforme du jour (29,31,34) ne permet pas de mesurer la translucidité au pixel ; KWin
  n'expose pas wlr-screencopy, le bending reste délégué au compositeur (`lens: false`).
  À confirmer visuellement par l'utilisateur sur un fond clair.
- **Appel réel non rejoué** : la chaîne signal→parse→facts est câblée sur le format de
  ligne exact (`/path: interface.member ('callReceived', …)`) et le monitor tourne, mais
  aucun appel n'a pu être déclenché (pas de téléphone en main). Test manuel restant :
  appeler le téléphone appairé et observer le mode 3 ; la minuterie de 4 min remet l'île
  au calme si le signal de fin (inexistant) n'arrive pas.
- **Nom du contact non affiché** : non décidé par l'utilisateur ; le parsing du 3e
  argument du signal serait fragile. Suivi possible.
- **Lignes de notification longues** : un libellé très long peut déborder du trapèze
  (pas de fenêtre par ligne comme le titre) — limitation assumée, documentée en scène.
- **Libellé d'app sur une seule ligne** : le corps (`body`) n'est pas affiché (place) ;
  disponible dans le modèle si voulu plus tard.
- **Store de facts global entre copies** (passe 13) : inchangé — le title_clip/fade du
  store reflète la dernière copie écrivaine ; le rendu par copie reste correct (lets).
- **Doublon d'île supprimé** : le second pleamar (binaire amont, même sandbox) a été tué
  (état documenté comme doublon depuis la passe 15-plan) ; l'île restante tourne depuis
  `shell/` du dépôt (cwd vérifié) et a été relancée proprement après le banc.

---

# Passe 16 — bug « faux clic » hors de la forme (2026-11-11)

## Cause (deux mécanismes runtime, preuves dans le pin)

1. **L'effet visuel de pression n'est pas une propriété de zone** : `finger_light` + `ripple`
   (l'anneau dans le verre) partent sur tout appui bouton gauche livré à la surface, avant
   tout hit-test — `render.rs:1338-1344` (main agent : 1901-1907). Rendu uniquement sur le
   verre (uniforms 129..132). Aucun opt-out scène (properties.surface n'a pas de interrupteur).
2. **La région d'input Wayland = union des AABB des zones actives +3 px** — `render.rs:4144-4152`,
   commitée par `update_input_region` (wayland.rs:633). L'ancienne `zone box hit` rectangulaire
   livrait donc les deux triangles transparents sous les flancs : effet oui (finger light),
   ouverture non (`while` du trapèze) — le « faux clic » rapporté (capture utilisateur 23:48).

## Correctif

`shell/island.plm` : la zone de clic = **5 tranches `zone path` non peintes** (hit_haut à coins
hauts arrondis, hit_milieu_1/2/3 droites, hit_bas à coins bas arrondis ; bandes de 20 % de
panel_h_px ; Bézier des coins sur les flancs comme le path peint), chacune avec `on press`
(toggle), `on scroll` (emit mode_step(wheel)) et `cursor: pointer` ; une seule règle
`on press right hit_haut { }` (right_click_quits=false, scene-wide). Retrait du `zone box hit`
et des deux règles `while` pointer.x/y. Fondements : `Zone::contains` = polygone aplati, courbes
comprises (scene.rs:1595-1600) ; `zone <forme>` non peinte (compiler.rs:2738) ; press+scroll sur
`zone path` mesurés (sonde ph : `press p` → `fact open: false → true` ; `wheel p -3` →
`event mode_step` → Luau `wc: 0 → 1`).

## Vérifié

| # | Test | Méthode | Résultat |
|---|---|---|---|
| 1 | Syntaxe | `--check` ×3 scènes | ok (island : 104 rules, 60 zones) |
| 2 | Régions d'input | `PLEAMAR_REGIONS=1`, île réelle, 2 copies | 5 tranches + Paramètres ; HDMI y 31-47 : couverture dès x=891 (avant : 861) ; triangles transparents hors région → clics non livrés (passage-sous Wayland), zéro effet |
| 3 | Action dans la forme | sonde phit, injection `--mouse` ×5 clics | 5 toggles T,F,T,F,T = chaque clic a touché la forme dans l'état courant (le clic 1 ouvre → géométrie étendue au clic 2, etc.) ; recalcul Bézier : (906,42) compact est dans la forme — pas de faux positif identifiable |
| 4 | Règles droite/scroll | relecture + sonde | press right vide conservé (1 règle suffit, scene-wide) ; wheel → mode_step avec payload |
| 5 | --check safe-mode/dock | | ok |

## Limites honnêtes

- Coins de ~3-5 px au ras des flancs encore dans les AABB des tranches (pad + pas) : clic
  livré (effet possible sur le verre voisin) mais action exacte (contains).
- Le test « point hors forme dans LES DEUX états » : **CLOS en passe 17** —
  `scripts/test_zones_clic.sh`, 3/3 PASS (cf. passe 17 ci-dessous).
- Passage-sous prouvé par la géométrie des régions + sémantique Wayland, non rejoué avec une
  fenêtre réelle en dessous.
- Harnais titre et banc jetable **repassés en passe 17** sur l'arbre committé :
  banc 91 ok / 0 échec (C4=0), harnais titre 14/14.
- Le finger light DANS la forme reste voulu (retour visuel de pression) — conformité « effet et
  action même zone » : dans la forme, effet + ouverture ; hors forme (livré), rien ; non livré,
  rien du tout.

---

# Passe 17 (2026-11-12) — P0 commits des passes 10→16, gate complet, banc, résidu zones clos

**Ordre utilisateur** : « fait avancer le projet avec les suggestions dans le document
contexte » — exécution des axes de PROJECT_CONTEXT.md : housekeeping P2 en préalable, P0
(commits thématiques), P1 « clore les passes 15/16 » (gate + banc + harnais). Aucun code de
scène ni de crate modifié dans cette passe : le gate porte sur l'arbre committé.

## Housekeeping préalable (P2 — une seule autorité)

- Copies racine « Architecture Islansia — pleamar vérifié.md » et « Audit Islansia —
  vérification et sources.md » re-vérifiées byte-identiques aux fichiers suivis
  `docs/spec/` (diff -q muet ; sha256 eea6464e… et 5670a9e8…) puis **supprimées** avant
  tout commit ; références de PROJECT_CONTEXT.md recalées vers `docs/spec/` ; la skill ne
  référençait pas les copies.

## P0 — commits thématiques (l'arbre commité = le produit réel)

Avant : HEAD = passe 11 seulement (736 insertions / 126 suppressions shell/, toute la crate
cava, 6 modules core, 2 tests, 2 scripts et PROJECT_CONTEXT.md hors suivi — un checkout
propre compilait un produit ancien). Après :

| Commit | Contenu |
|---|---|
| f41a989 | Core : adaptateurs compositeurs (factory, Hyprland, KWin, denial, pleamar-wm), pont CAVA hors workspace, détection Wayland par protocoles |
| 3627bdb | CLI : safe-mode N1/N2 délégué (inventaire de l'existant, rapport N2), boucle superviseur/watchdog, tests secours et session |
| a708419 | Paramètres : page Thème, autorité native par compositeur, réglages île (attach, alignement, sorties) et lignes numériques |
| cb7d6fc | Shell : moteur titre en boucle infinie, lecteur complet, notifications réelles, zones de clic en tranches (passes 12 à 16) |
| 3c116c6 | Scripts : session manuelle visible sur le bureau réel, harnais du moteur titre, banc jetable et launcher alignés |

## Gate complet (arbre committé, 2026-11-12)

| Commande | Résultat |
|---|---|
| cargo test --workspace --locked | 193 tests, 0 échec (7 suites) |
| cargo test islansia-settings --locked | 14 tests, 0 échec |
| cargo +stable test islansia-cava --locked | 9 tests, 0 échec |
| clippy -D warnings (workspace ET settings) | silencieux |
| cargo fmt --all -- --check | clean |
| shellcheck + bash -n ×4 scripts (islansia.sh, session_jetable, session-manuelle, test_moteur_titre) | clean |
| python3 scripts/validate_artifacts.py | pass (180 risk_ids, risk_evidence_linked 11, schema valid) |
| pleamar --check ×3 (island, safe-mode, dock-maquette) | ok (island : 124 props, 492 instr, 104 rules, 60 zones) |

## Banc jetable + harnais (arbre committé)

- `scripts/session_jetable.sh` (ISLANSIA_PLEAMAR = pin amont, ISLANSIA_SETTINGS =
  crates/islansia-settings/target/debug) : **91 ok / 9 info / 0 échec**, C1-C4 tous ok,
  **C4 = 0** — la référence passe 11 se reproduit sur le produit COMPLET committé.
- `scripts/test_moteur_titre.sh` : **14/14 PASS** (vitesse 90,004 px/s, 2 wraps observés,
  erreur max de formule 0,0008) — repasse au commit exigée par la passe 16.

## Résidu passe 16 clos — scripts/test_zones_clic.sh (NOUVEAU)

- Assertions : (680,40) hors du trapèze en compact ET en étendu ne bascule JAMAIS
  `expanded` ; (906,42) dans la forme compacte l'ouvre (contrôle positif) ; après ouverture,
  un clic hors forme ne referme pas. **3/3 PASS.** Méthode = pattern du harnais titre :
  sonde /tmp renommée, bus D-Bus privé (dbus-run-session), injection --mouse sur UNE copie
  (--screen HDMI-A-2), lecture --say APRÈS les événements (>600 ms d'écart).
- **Piège outillé** : tuer le PID de `dbus-run-session` LAISSE pleamar orphelin (mesuré :
  3 sondes restées vivantes sur le bureau réel) — tuer AUSSI pleamar par son chemin de
  scène unique ($T/$STEM.plm) ; `tuer_sonde()` le fait, appelée par le trap EXIT.

## Système après banc

- L'île réelle a SURVÉCU au banc cette fois (PID inchangé ; C3 n'a rien tué) — mais son
  socket IPC a été retiré pendant le diagnostic (un processus vivant ne recrée pas le
  chemin) → redémarrage propre par PID avec l'environnement relevé AVANT (HOME/XDG_* de
  /tmp/islansia-manuel.SQQiPu, binaire pin, cwd shell/, --no-hud). Vérifié : --say répond
  (mode=0, color_avg=28,77 → pont CAVA vivant, islansia-cava 761631 intact).
- Toujours vivants : 4 islansia-cava orphelins de vieux bacs à sable (54qrXy, vA8GlI,
  EIUpCX + cava.conf) — nettoyage réservé à l'utilisateur (jamais pkill -f).

## Reste ouvert (inchangé)

- Clic droit RÉEL bout-en-bout (TODO #8) et Mode Appel avec un vrai appel (passe 15, [~]4) :
  exigent wlrctl (à installer avec accord) ou un geste utilisateur documenté.
