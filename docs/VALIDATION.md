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
hauteur max est 2 % de l'écran. **Visibilité (énoncé périmé)** : la phrase
historique « visible uniquement en mode lecteur actif » décrivait la spec
§6.3, pas l'état réel — depuis la refonte du 2026-11-11 les 16 barres portent
`show: media.length > 0 and spectrum_on == 1` (island.plm:377-425) : visibles
dans TOUS les modes dès qu'une piste est chargée. Écart §6.3 SIGNÉ plus bas
(« Écarts visuels SIGNÉS (décisions datées) », É-2).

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

## Modules Rust testés isolément, non câblés (état à la passe 20)

Constat vérifié passe 20 (grep sur tout `crates/` hors tests : zéro
référencement hors du fichier de définition). Ces modules existent, sont
testés unitairement, mais n'ont AUCUN appelant de production :

- `crates/islansia-core/src/media.rs` — extrapolation de position bornée
  (`PositionEstimator`, media.rs:189, `resume_from_suspend` media.rs:231),
  règles de skip (`SkipRule::validate` media.rs:107, `skip_target`
  media.rs:139), validation de seek (`validate_seek` media.rs:171),
  sélection du lecteur actif (`ActivePlayerSelector` media.rs:253).
  **NON câblé** : l'île (Luau) réimplémente l'extrapolation sans ces gardes
  et aucun service ne consomme ces fonctions ; le raccordement exigera un
  pont Rust→scène (aucun client réseau ni démon média n'existe encore).
- `crates/islansia-core/src/lyrics.rs` — parse LRC (`parse_lrc` lyrics.rs:19,
  `current_line` lyrics.rs:81), cache LRU borné (`BoundedLyricsCache`
  lyrics.rs:138), cache d'échec TTL (`FailureCache` lyrics.rs:95), politique
  de réessai respectant `Retry-After` (`RetryPolicy` lyrics.rs:211).
  **NON câblé** : aucun client LRCLIB (aucun réseau dans ce dépôt) et la
  scène n'affiche aucune parole ; l'implémentation reste à faire.
- `DebugReport` (`crates/islansia-core/src/privacy.rs:22`, `to_markdown`
  privacy.rs:53) — **CÂBLÉ passe 20** : sous-commande CLI `debug-report`
  (`crates/islansia-cli/src/debug_report.rs`) + armature `islansia.sh`
  (fin de l'alias mensonger `debug-report → detect`) ; sort de cette liste.

La matrice de support (`docs/support-matrix.json`) ne peut pas porter
media.rs/lyrics.rs sans mentir : ses lignes sont indexées par compositeur
(16 lignes, verrou `len == 16` dans `scripts/validate_artifacts.py`), alors
qu'il s'agit de fonctionnalités média sans cible compositeur ; aucun artefact
fantôme n'a été fabriqué, l'étiquetage honnête reste cette entrée documentaire
(reprise en une ligne dans PROJECT_CONTEXT.md, règle « pas de copie »).

## Écarts visuels SIGNÉS (décisions datées)

> Ajouté passe 28 (action 11 de la feuille de route, 2026-11-14), selon la
> proposition du Master : les écarts visuels sont explicitement documentés
> comme écarts au lieu d'être présentés comme conformes (§20.1 r.4). AUCUN
> code ni scène modifié par cette signature — action documentaire. Chaque
> écart : spec (file:line), état réel mesuré (file:line), raison,
> DÉCISION DATÉE, périmètre de remise à niveau.

### É-1 — §6.1 Forme : pointes diagonales / SDF unique / morphing vs trapèze 2 `path` statique

- **Spec** : `docs/spec/architecture-pleamar.md:163-165` (POINTES partant de
  la bulle, montent EN DIAGONALE vers les bords de l'écran), `:171` (« Une
  seule forme continue … définie en **SDF pleamar** … le morphing
  bulle↔pointes est le cas d'usage exact pour lequel le moteur SDF existe »),
  `:174` (springs sur les points de contrôle → morphing « goutte de mercure »).
- **État réel** : `shell/island.plm:293-341` — un trapèze à 4 coins arrondis
  rendu par DEUX `path` superposés (fond `coal` :304-321 avec
  `opacity: island_op` :316, glow `accent` :323-341). Aucune pointe vers les
  bords, aucune forme SDF unique fusionnée, aucun morphing de la forme (seules
  taille, opacité et contenu s'animent).
- **Raison** : choix de conception V1 (trapèze ≈ bulle, géométrie simple
  correctement mesurée depuis la passe 11). Ce n'est PAS une limite dure du
  runtime : §6.1:171 lui-même note que les primitives SDF et les courbes
  quadratiques sont réellement supportées en 0.4.31. C'est l'omission relevée
  par le conseil (GLM 5.3 Flash : « écart visuel majeur non documenté » —
  absent de la liste officielle des écarts jusqu'ici).
- **DÉCISION DATÉE : assumé V1 — 2026-11-14.**
- **Remise à niveau** : réouverture quand la forme complète §6.1 sera attaquée
  (après la Phase 1 de la feuille de route — décision Master) : fusion SDF
  bulle+pointes et morphing springs sur les points de contrôle. Jusque-là,
  toute documentation ou capture présentant la forme doit dire « trapèze »,
  jamais « bulle à pointes ».

### É-2 — §6.3 TipSpectrum : visible dans tous les modes vs « mode lecteur actif »

- **Spec** : `docs/spec/architecture-pleamar.md:189` (« **Visibles uniquement
  en mode lecteur actif** ; sinon pointes noires et vides ») ; §6.5 mode
  Lecteur `:218` (« Pointes-spectre actives »).
- **État réel** : `shell/island.plm:377-425` — chacune des 16 barres porte
  `show: media.length > 0 and spectrum_on == 1` (défauts déclarés :158-160,
  `spectrum_on = 1`) : visibles dans LES 4 MODES dès qu'une piste est chargée
  et que `island.spectrum.enabled` (config projetée, passe 21) est vrai.
- **Raison** : refonte du 2026-11-11 (décision utilisateur passes 11/13,
  consignée PROJECT_CONTEXT section « TipSpectrum » : « Visible dans TOUS les
  modes dès qu'une piste est chargée ») — spectre continu quel que soit le
  mode ; le gating strict par mode de la spec n'a jamais été rétabli.
  `spectrum_on` (passe 21) ajoute un interrupteur config, pas un retour au
  §6.3.
- **DÉCISION DATÉE : assumé (décision passes 11/13 du 2026-11-11) — signé
  2026-11-14.**
- **Remise à niveau** : réouverture immédiate et sans coût si le Master exige
  le strict §6.3 : remplacer le `show:` des 16 barres par
  `mode == 1 and media.length > 0 and spectrum_on == 1` (+ harnais zones).

### É-3 — Opacité du fond : « coal 94 % » → 50/80 pilotés par config (passe 21)

- **Spec** : `docs/spec/architecture-pleamar.md:172` (« Fond noir, opacité
  **50 % au repos / 80 % actif**, transition animée ») ; cohérent avec §10:379
  (« Contrôle total : opacités 50/80 »).
- **État réel** : `shell/island.plm:158-159` (`fact cfg_op_resting = 50`,
  `fact cfg_op_active = 80`) consommés par
  `let island_op = if(expanded, cfg_op_active / 100, cfg_op_resting / 100)`
  (:303) appliqué au `path` `coal` (`opacity: island_op` :316) — donc 50/80
  PAR DÉFAUT, pilotables par `island.opacity.resting/active` (projection
  passe 21, harnais `test_config_bridge.sh` 16/16) ; `glass` sans `lens:` posé
  passe 15.
- **Historique signé** : la fiche d'origine « fond `coal` 94 % » (pré-passe
  15) était un écart vs §6.1 ; remplacé en **passe 15 (2026-11-11)** par 50/80
  en dur, puis rendus configurables en **passe 21 (2026-11-13)**. Les fiches
  PROJECT_CONTEXT qui décrivaient encore 94 % (Key Files, Current State) sont
  corrigées EN PLACE ce jour avec la mention « REMPLACÉ passe 21 » — jamais
  une copie corrigée à côté (règle de session « ajouter sans dupliquer »).
- **DÉCISION DATÉE : remplacement assumé (passe 15, durci passe 21) — signé
  2026-11-14.**
- **Remise à niveau** : aucune — l'état courant EST la conformité §6.1 ; une
  divergence future ne peut venir que d'une projection config non conforme
  (défauts 50/80 gardés par `test_config_bridge.sh` T1/T4).

### Ce qui n'est PAS signé ici (hors périmètre « écart visuel »)

- TipSpectrum en boxes `.plm` vs shader WGSL : déjà documenté dans la section
  « TipSpectrum » ci-dessus (limites 0.4.31), non re-signé.
- Écarts fonctionnels, non visuels : 4 zones Color Engine de facto identiques
  deux à deux, paroles LRCLIB/règles de skip absentes, dock = maquette,
  restauration panneaux KDE `Unsupported` — suivis ailleurs (PROJECT_CONTEXT).
- Autres mesures visuelles de §6.1/§6.3 (hauteur max 2 % des barres, zone des
  pointes 1-2 % de l'écran, transition ~200 ms) : NON mesurées ce jour →
  aucun verdict, rien de signé par défaut (§20.1 r.4). Le commentaire
  historique island.plm:343 (« SOUS le `coal` à 94 % ») décrit l'état pré-passe
  15 : laissé tel quel (périmètre : aucun changement de scène).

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

## Passe 18 (2026-11-13) — Feuille de route, action 1 : N1 transactionnel (mandat « suis la feuille de route »)

**Constats du conseil vérifiés dans le code avant écriture** (hypothèse ≠ fait) :
- `crates/islansia-cli/src/main.rs:311` : `safe_mode()` construisait `UnavailableAdapter` →
  la route N1 « configuration préexistante » ne pouvait jamais réussir en production
  (confirmé). Message d'erreur identique quel que soit l'adaptateur (`adapter.rs:71-76`),
  donc les tests existants gardent leur valeur.
- `main.rs` (safe_mode) : « Recovered » sans lancer aucun shell après rollback (confirmé).
- `kwin.rs:163,167` : `config_suspend_restore` = `Unsupported` typé (confirmé) — la
  restauration KDE réelle reste un autre chantier ; l'incapacité est enregistrée.

**Modifié** : `crates/islansia-core/src/supervisor.rs` (`ProcessCommand.detach_output`),
`crates/islansia-core/src/generation.rs` (`restore_pointer` + test), `crates/islansia-core/src/safe_mode.rs`
(`run_n1` transactionnel : bascule → lancement → readiness → rétablissement du pointeur ;
+2 tests, 8 sites d'appel mis à jour), `crates/islansia-core/src/atomic.rs` + `lib.rs`
(`atomic::write` rendu public, autorité unique), `crates/islansia-cli/src/main.rs`
(adaptateur réel via `adapter_factory::from_detection`, `payload_scene` (exactement un
`.plm` par payload), `scene_health_check` généralisé, sonde de readiness (pid + `panel N×M`,
même contrat que `wait_ready`), `launch_recovery_shell` (spawn réel, détaché via
`std::mem::forget`, stdio coupés), enregistrement PID 0600 pour `islansia.sh stop`),
NOUVEAU `crates/islansia-cli/tests/recuperation.rs` (2 tests).

**Piège outillé nouveau** : un processus détaché qui hérite des tubes stdout/stderr de son
lanceur les garde ouverts après la mort du lanceur → `Command::output()` attend un EOF
qui n'arrive jamais (le test T1 a bloqué 420 s avant correctif). Correctif : `detach_output`
sur `ProcessCommand` (stdio nul) pour tout lancement destiné à survivre au lanceur.

**Vérifié** :
- Tests par processus réel (NOUVEAU, `tests/recuperation.rs`, 2/2 PASS) :
  - T1 : 2 générations activées → `islansia safe-mode` sur session KWin **virtuelle isolée**
    (dbus-run-session + `--virtual --socket bench-n1`, aucune contact avec le bureau réel ;
    même mécanique que session_jetable.sh ; pleamar épinglé 0.4.31) → exit 0, JSON
    `{"level":"n1","route":"restore_last_valid_generation"}`, pointeur resté sur la
    génération restaurée, enregistrement `pleamar.pid` 0600 écrit, shell vivant APRÈS la
    sortie de la CLI avec `--scene sonde-n1.plm`, arrêt propre par PID.
  - T2 : faux pleamar qui accepte `--check` et meurt sur `--scene` → « shell de récupération
    jamais prêt », **pointeur rétabli** à la génération d'avant bascule, rapport N2 0600
    identique au stdout, aucun enregistrement PID, aucun chemin exposé.
- Gate complet : 198 tests workspace (156 core + 9 cli + 2 recuperation + 19 launcher +
  8 secours + 4 session) + 14 settings + 9 islansia-cava (stable) verts ; clippy `-D
  warnings` ×2 clean ; fmt clean ; shellcheck ×5 + bash -n OK ; validate_artifacts pass ;
  `pleamar --check` island/safe-mode ok.
- weston headless est INUTILISABLE pour pleamar (pas de layer-shell → panique
  wayland.rs:1591 « the compositor has no layer-shell ») : tout sondage scène réel passe
  par KWin virtuel.

**Limites honnêtes** :
- Toute la route est validée « testée en session jetable (KWin virtuel) » ; le niveau
  « validé sur cible native » (KDE réelle, panne réelle, restauration de l'existant) reste
  ouvert et exige un geste utilisateur.
- La route « configuration préexistante » reste une incapacité typée tant que la
  restauration KDE des panneaux n'existe pas (chantier séparé de la feuille de route).
- Le chemin doublé `generations/generations` (CLI : `state.join("generations")` + racine
  du store) est CONFIRMÉ mais volontairement NON corrigé ici (action 7 de la feuille de
  route) ; les tests utilisent le chemin de la CLI tel qu'il est pour rester fidèles.

## Passe 19 (2026-11-13) — Feuille de route, action 2 : un seul superviseur (mandat « une IA par action, vérifiée »)

**Constats du conseil vérifiés avant écriture** (tous re-confirmés dans le code) :
- `watchdog_loop` (islansia.sh) : crash daté du `now_ms` du DÉBUT du cycle (ligne 270 vs 300),
  code mort après `exec` (`safe_mode` remplace le bash → `level=N2`/`return 1` jamais
  atteints), pas de readiness après relance, `restart_count` jamais remis à zéro,
  `stop` inopérant sous watchdog, backoff bash cap 5000 vs Rust cap 4000 (divergence).
- Machine Rust déjà complète et testée : `RecoveryMachine`/`Supervisor`/`SingleProcess`
  (core/supervisor.rs) — jamais câblée au lanceur.

**Architecture livrée** (banc exécuté par un sous-agent, interrompu puis terminé et corrigé
par le Master — toute pièce ci-dessous re-vérifiée par exécution) :
- NOUVEAU `crates/islansia-cli/src/supervise.rs` : sous-commande `islansia supervise
  --scene-dir D --scene F` = LA boucle de supervision. Machine N0/N1/N2 UNIQUE
  (`RecoveryMachine`) ; horloge monotone (`Instant`) ; crash horodaté au moment où sa
  mort est constatée ; readiness IPC après CHAQUE lancement (` pid <pid> ` + `panel N×M`,
  même contrat que `wait_ready`, sonde partagée avec le lanceur de récupération N1) ;
  instance jamais prête = arrêtée (TERM→KILL) puis comptée comme crash ; backoff annoncé
  une fois par relance programmée (« supervise — attend N ms ») ; historique remis à zéro
  après une période saine d'une fenêtre complète (`mark_stable`) ; cascade N1 = la CLI
  `safe-mode` EXISTANTE en sous-processus (exit 0 récupéré → surveillance du shell de
  reprise par enregistrement PID contre /proc ; roue figée sortie 0 → N2 ; autre code →
  N2) ; plus aucune relance après N2 ; arrêt explicite par drapeau `supervisor.stop`
  vérifié avant chaque relance, PID du superviseur enregistré (`supervisor.pid`, format
  « pid start », départ d'un second superviseur refusé).
- `islansia.sh` : `launch_watchdog` = préambule inchangé puis `exec cli supervise` —
  la boucle bash `watchdog_loop`, `bc`, l'horodatage et les niveaux bash sont SUPPRIMÉS ;
  `stop` → `stop_islansia` : drapeau posé d'abord (aucune relance ensuite possible),
  instance terminée, superviseur attendu jusqu'à sa sortie (TERM→KILL par PID connu en
  dernier recours), drapeau nettoyé ; sans superviseur, stop simple inchangé.
- `supervisor.rs` (core) : `pid_start_time` et `terminate_external` (TERM→KILL par
  PID+instant) rendus réutilisables ; `CRASH_WINDOW_MS` exposé.
- `session_tests.rs` réécrit (8 tests, tous verts) : cascade = CLI RÉELLE (plus de
  FAUX_CLI ni faux bc) ; T1 3 crashs → N1 → cascade réelle → N2 code 4 avec rapport
  filtré sur stdout ; T2 exactement 3 relances ; T3 backoffs [500, 1000] (machine Rust,
  divergence 250 supprimée) ; T4 fenêtre 30 s ; T5 crash après longue vie daté
  POST-attente → N1 à 3 relances (l'ancienne boucle bash aurait demandé 4) ; T6 instance
  jamais prête = 3 sondes puis N1 ; T7 `stop` arrête instance ET superviseur sans
  relance ni escalade, tous les enregistrements nettoyés ; T8 mark_stable : backoffs
  [500, 500] après une période saine de 30 s.

**Corrections du Master sur le banc interrompu** (3 causes diagnostiquées par exécution) :
1. `ISLANSIA_CLI` non transmis au banc → « CLI Rust absente » (la délégation et la
   cascade exigent la CLI réelle) ; correctif : `env ISLANSIA_CLI=CARGO_BIN_EXE_islansia`.
2. Faux pleamar `exec sleep` → la cmdline du process vivant ne contient plus
   `island.plm` → `instance_alive` (contrat du lanceur) ne reconnaît plus l'instance →
   stop en branche « record périmé » ; correctif : `sleep N & wait` + `trap kill` TERM
   (cmdline préservée, pas d'orphelin).
3. Le superviseur n'annonçait jamais le backoff (test T3 vide) ; correctif : annonce une
   fois par relance programmée (dédup par `restart_at_ms`, le tick répète Waiting).

**Gate** : 208 workspace + 14 settings + 9 cava (stable) verts ; clippy `-D warnings` ×2 ;
fmt ; shellcheck ×5 + bash -n ; validate_artifacts ; `islansia.sh` sans `bc` ni
`watchdog_loop` ; `recuperation.rs` toujours 2/2.

**Limites honnêtes** : la supervision est validée sur banc bash (faux pleamar, CLI
réelle) — niveau « testé isolément » ; le niveau « validé sur cible native » (panne réelle
d'une île pleamar sur KWin) reste ouvert ; la fenêtre `mark_stable` (1×30 s saine) est un
choix documenté dans supervise.rs, pas une valeur de spec.

## Passe 20 (2026-11-13) — Feuille de route, action 3 : câbler Super+B (DebugReport) + étiqueter les modules morts

**Constats du conseil vérifiés avant écriture** (grep sur tout `crates/` hors tests) :
- `islansia.sh:388` : `debug-report) cli detect ;;` — l'alias mensonger confirmé ; le
  help disait « doctor | debug-report  Diagnostics en lecture seule ».
- `privacy.rs` : `DebugReport::new(versions: BTreeMap<String,String>, capabilities:
  Option<CapabilitySet>, technical_logs: &[String], home: Option<&str>)` + `to_markdown()`
  (`privacy.rs:22-73`) + `redact_text` (`privacy.rs:78`) — testés en unitaire, ZERO
  appelant hors tests.
- `media.rs` / `lyrics.rs` : zéro référencement hors de leur propre fichier — modules
  morts cités par le Master confirmés (voir entrée « Écarts documentés » en tête de ce
  document, avec les file:line des définitions).

**Modifié** :
- NOUVEAU `crates/islansia-cli/src/debug_report.rs` : sous-commande `islansia
  debug-report`. Construit `DebugReport::new` avec CE QUE privacy.rs demande et rien
  de plus : versions réellement connues du binaire (`islansia`, `islansia_core`
  via `include_str!` du Cargo.toml — version 0.1.0 ; `pleamar_epingle` 0.4.31 + commit
  et `marea_plm_epingle` via `include_str!` de `versions.lock`, parseur TOML minimal
  unit-testé), capacités = `DetectionReport::detect().capabilities` (sans prétendre
  une session), journaux techniques = étiquettes d'état de `$XDG_STATE_HOME/islansia/`
  (inventaire préexistant, générations valides + courante via la MÊME construction
  `GenerationStore::new(state.join("generations"))` que la cascade N1, présence des
  enregistrements `pleamar.pid`/`supervisor.pid`/`supervisor.stop`, présence du rapport
  N2 et reprise de ses lignes « Tentatives N1 »). `home` est passé tel quel à la
  redaction de `DebugReport::new`. Sortie : markdown filtré sur stdout + copie 0600
  `debug-report.md` dans l'état (`atomic::write`, autorité unique). Zéro unwrap hors
  tests ; jamais de texte d'erreur brut dans les journaux (un io::Error pourrait porter
  un chemin).
- `crates/islansia-cli/src/main.rs` : variante `Command::DebugReport` + routage.
- `islansia.sh` : `debug-report) cli debug-report ;;` (fin de l'alias) + help honnête
  (`doctor` séparé de `debug-report`, description du rapport filtré).
- NOUVEAU `crates/islansia-cli/tests/rapport.rs` (3 tests d'intégration, banc style
  secours.rs : env vidé via `env_clear`, `CARGO_BIN_EXE_islansia`, aucune session réelle).
- `docs/VALIDATION.md` (entrée « Modules Rust testés isolément, non câblés » + cette
  section) et `PROJECT_CONTEXT.md` (ligne d'écart + condensé passe 20).

**Tests** (`tests/rapport.rs`, 3/3) :
- `rapport_debug_markdown_sur_stdout_copie_0600_identique` : exit 0 ; titre + sections
  attendues de `to_markdown()` (`# Rapport de diagnostic Islansia`, `- Données privées :
  non collectées…`, `## Versions`, `## Capacités`, `## Journaux techniques filtrés`) ;
  versions embarquées vérifiées (`islansia 0.1.0`, `pleamar_epingle 0.4.31 + commit
  épinglé`) ; détection honnête (`"complete": false`) ; 7 journaux d'état d'un annuaire
  vierge ; AUCUN chemin du banc ni marqueur privé (`WAYLAND_DISPLAY`/`HYPRLAND_INSTANCE_…`
  semés de marqueurs, jamais sortis) ; copie `debug-report.md` == stdout EXACTEMENT,
  mode 0600 ; aucune écriture hors `state`.
- `rapport_debug_filtre_les_tentatives_n1_du_rapport_n2` : rapport N2 semé avec
  `title=TitrePrive password=hunt2 /home/autre/chemin.mp3` → le diagnostic reprend les
  tentatives en `<redacted> <redacted>` / `<path>` ; `TitrePrive`, `hunt2`, `autre`,
  `chemin.mp3` et le chemin du banc absents de la sortie ET de la copie.
- `rapport_debug_hors_etat_ecrit_son_dossier_et_reste_reproductible` : deux exécutions,
  dossier d'état créé, copie remplacée proprement, stdout == fichier ; détection
  `unknown` sans marqueur de session.
- Unitaires dans `debug_report.rs` (3) : parseur TOML minimal (section exacte, lignes
  sans `=`, champ absent), verrous embarqués, extraction « Tentatives N1 ».
- `DebugReport` reste unitaire dans core (privacy.rs inchangé — le schéma de redaction
  n'est PAS touché, action 9).

**Gate** (exact, 2026-11-13, arbre non commité passe 18+19+20) :
1. `cargo test --workspace --locked` → **211 verts, 0 échec** (159 core + 7 bin cli
   [dont 3 unitaires debug_report] + 9 cli + 19 launcher + 3 rapport (NOUVEAU) +
   2 recuperation + 8 secours + 8 session).
2. `cargo clippy --workspace --all-targets --locked -- -D warnings` → **0 avertissement**.
3. `cargo fmt --all -- --check` → **clean**.
4. `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` → **14 verts**.
5. `cargo +stable test --manifest-path crates/islansia-cava/Cargo.toml --locked` → **9 verts**.
6. `shellcheck` ×5 (`islansia.sh`, `session_jetable.sh`, `session-manuelle.sh`,
   `test_moteur_titre.sh`, `test_zones_clic.sh`) + `bash -n islansia.sh scripts/*.sh`
   → **clean**.
7. `python3 scripts/validate_artifacts.py` → **pass** (180 risk_ids, 11 evidence,
   16 lignes matrice dont 1 partial — inchangé, aucune ligne fabriquée).
8. `cargo test -p islansia-cli --locked` ciblé : session_tests **8/8**, recuperation
   **2/2**, secours **8/8**.
Vérification bout-en-bout hors banc : `env -i HOME=<banc> XDG_STATE_HOME=<banc> bash
islansia.sh debug-report` → exit 0, markdown sur stdout, copie `debug-report.md`
identique au stdout (cmp muet), 0600 dans un dossier 0700.

**Limites honnêtes** :
- **Pas de presse-papier** : la spec §4.1 (Super+B) demande la copie dans le
  presse-papier ; aucun outillage wl-copy n'est requis ni invoqué ici — la copie 0600
  `debug-report.md` dans l'état est le substitut documenté ; le collage reste un geste
  manuel. À câbler plus tard si le Master l'ordonne.
- **Redaction inchangée** : le schéma de `redact_text` (mot par mot) n'est pas élargi
  (action 9) ; connu : la partie du chemin APRÈS le préfixe `$HOME` reste visible
  (`<home>/sous/chemin`), et un titre à mots multiples n'est masqué que mot à mot. Les
  entrées que la CLI fournit n'y entrent pas (étiquettes et verrous uniquement) ; le
  rapport N2 repris a déjà été filtré à l'écriture puis l'est une seconde fois.
- **Chemin doublé `generations/generations`** : le rapport liste les générations via la
  construction de la cascade N1 telle quelle (`state.join("generations")` + racine du
  store) — confirmé passe 18, réservé à l'action 7 ; le rapport reflète donc ce que le
  socle voit réellement, pas un chemin « corrigé ».
- `media.rs`/`lyrics.rs` restent **NON câblés** (étiquetés, pas implémentés — LRCLIB
  interdit dans ce périmètre) ; l'île Luau continue sa propre extrapolation. La matrice
  de support ne porte pas ces capacités (indexée par compositeur) — l'étiquetage reste
  documentaire, aucune ligne fabriquée.
- Le contenu du rapport dépend de l'annuaire d'état réel : sur une machine où la cascade
  a tourné, `generations_valides`/`generation_courante` reflètent l'état réel (non
  validé sur banc avec générations réelles — les tests couvrent l'état vierge et le
  rapport N2 semé).

## Passe 21 (2026-11-13) — Feuille de route, action 4 : relier la configuration à l'île en hot-reload

**Tranchage du chemin `files:` (réponse définitive, preuves dans le pin pleamar 0.4.31)** :
le service `files` est CONFINÉ au dossier files de la scène — il ne peut viser AUCUN
chemin extérieur.
- `src/platform/files.rs:26-34` (`path_in`) : le nom doit être non vide, sans `/`
  initial (pas de chemin absolu), segments limités à alphanumériques + `_-.` et
  interdits `..`/`.` ; sinon erreur « '{name}' is not a name inside this scene's
  folder: no `..`, no full paths » (files.rs:31).
- `src/platform/files.rs:13-23` (`dir_for`) : base = `$XDG_DATA_HOME` ou
  `$HOME/.local/share`, puis `pleamar/<owner>` — le dossier files vaut donc
  `$XDG_DATA_HOME/pleamar/<stem-du-.plm>/`.
- `src/logic_luau.rs:505-514` (`owner`) : l'owner est le STEM du `.plm`
  (« Whose the files are: the scene's, by the name of its `.plm` ») — pour la scène
  réelle `island.plm` (islansia.sh:9), `island` ; pour toute sonde renommée, son
  propre stem.
- Routage : `src/platform/mod.rs:106-108` (`files:` → `files::watch(from, …)`),
  `mod.rs:164-167`/`250-254` (command/query), appel Luau `logic_luau.rs:1267,1277,1307`.
- **Conséquence** : le `$XDG_CONFIG_HOME/islansia/config.json` de l'app Paramètres
  (`crates/islansia-settings/src/main.rs:941-947`, `default_config_path`) est
  INATTEIGNABLE depuis la scène. Route honnête retenue : **projection** — l'app
  Paramètres réécrit, après chaque `save_atomic` réussi, les champs MAPPÉS dans
  `$XDG_DATA_HOME/pleamar/island/state/config.json` (nouveau module
  `crates/islansia-core/src/projection.rs`, écriture atomique `atomic::write`,
  `atomic.rs:14-53`), et `island.luau` surveille ce fichier selon le motif éprouvé
  de colors.json (`sys.watch("files:…")` + `sys.ask("files.read", …, "json")`,
  island.luau:96-110). La scène garde ses défauts déclarés tant qu'aucune projection
  n'existe (défauts identiques à ceux de `IslansiaConfig`).

**Mapping exact champ → fact** (chaque champ cité dans config.rs ; table aussi en
commentaire dans island.luau ; les champs sans consommateur ne sont PAS projetés) :

| Champ `IslansiaConfig` (config.rs) | Fact écrit par island.luau | Consommateur |
| --- | --- | --- |
| `island.opacity.resting` (config.rs:20, défaut 0.50 :27, borné 0..1 :272) | `cfg_op_resting` (×100, borné 0..100) | island.plm `let island_op = if(expanded, cfg_op_active/100, cfg_op_resting/100)` (branche repos) |
| `island.opacity.active` (config.rs:21, défaut 0.80 :28, borné :273) | `cfg_op_active` (×100) | même `let island_op` (branche ouverte) |
| `island.animation.reduced_motion` (config.rs:38, défaut false :47) | `motion.reduced` (normalisé 1/0) | island.luau `advance_scroll`/`start_title_scroll_if_needed` (arrêt/reprise du défilement titre) |
| `island.spectrum.enabled` (config.rs:56, défaut true :66) | `spectrum_on` (1/0) | island.plm `show: media.length > 0 and spectrum_on == 1` sur les 16 barres TipSpectrum |

Non mappés (aucun consommateur, volontairement absents de la projection) :
`island.enabled/attach/edge/alignment/outputs/geometry/hide_on_lock`,
`island.animation.enabled/duration_scale/stagger_ms`,
`island.spectrum.bands/max_frequency_hz/gain/monochrome` (16 barres codées en dur),
`dock.*`, `privacy.*`, `media.*`, `extensions.*`, `theme.*`, `language`.

**Modifié** : `shell/island.plm` (4 faits déclarés dont `fact motion.reduced = 0` —
le fait n'existait nulle part, mesuré conseil/DeepSeek : un écrit Luau sur un fait non
déclaré est une erreur « no fact », `logic_luau.rs:751-753` ; `let island_op` piloté
par les faits ; gating `show:` des 16 barres), `shell/island.luau` (pont config :
watcher + `apply_config` + table de mapping, normalisation bool|0/1 → 1/0 —
`SysValue::Bool` arrive en Lua `true/false`, `files.rs:41`, et `true == 1` est faux en
Lua, d'où l'acceptation des deux formes), `crates/islansia-core/src/projection.rs`
(NOUVEAU, +4 tests), `crates/islansia-core/src/lib.rs` (+1 module),
`crates/islansia-settings/src/main.rs` (projection à l'enregistrement, échec affiché
sans casser l'enregistrement), `scripts/test_config_bridge.sh` (NOUVEAU harnais).
Aucun changement de schéma config.rs/settings (aucun champ inventé, Cargo.lock
intact, `--locked` respecté).

**Preuves de sonde** (`scripts/test_config_bridge.sh`, scène copiée renommée
`sonde_config` sous /tmp, bus D-Bus privé, XDG_DATA_HOME isolé — jamais le dossier
files de l'île réelle —, écritures atomiques via `os.replace`, lectures espacées
>600 ms) : **16/16 PASS** — T0 watcher démarré ; T1 défauts (50/80/1/0) sans fichier ;
T2 projection écrite APRÈS le démarrage appliquée sans redémarrage (0.35→35, 0.9→90,
`reduced_motion` en VRAI booléen JSON `true`→1, `spectrum.enabled false`→0) ;
T3 formes numériques 0/1 acceptées (type réel bool ET 0/1) ; T4 retour aux défauts ;
aucune erreur runtime. Harnais titre `test_moteur_titre.sh` : **14/14 PASS**. L'île
réelle de l'utilisateur (PID 79388, jamais relancée) a absorbé le hot-reload des
fichiers du dépôt (inhérent à l'édition de shell/) et répond sur les nouveaux faits
(`get cfg_op_resting` → 50, `get motion.reduced` → 0) — vérification en lecture seule.

**Gate** (exact, 2026-11-13, arbre non commité passes 18-21) :
1. `cargo test --workspace --locked` → **212 verts, 0 échec** (163 core [dont 4
   projection] + 7 bin cli + 9 cli + 19 launcher + 3 rapport + 2 recuperation +
   8 secours + 8 session).
2. `cargo clippy --workspace --all-targets --locked -- -D warnings` → **0 avertissement**.
3. `cargo fmt --all -- --check` → **clean**.
4. `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` → **14 verts**.
5. `cargo +stable test --manifest-path crates/islansia-cava/Cargo.toml --locked` → **9 verts**.
6. `shellcheck` ×5 + `scripts/test_config_bridge.sh` (6e, nouveau) + `bash -n
   islansia.sh scripts/*.sh` → **clean**.
7. `python3 scripts/validate_artifacts.py` → **pass** (180 risk_ids, 11 evidence,
   16 lignes matrice — inchangé).
8. pleamar épinglé `--check shell/island.plm` (ok · 124 properties, 492 instructions,
   104 rules, 60 zones) + `shell/safe-mode.plm` (ok).
9. `cargo test -p islansia-cli --locked` ciblé : session_tests **8/8**, recuperation
   **2/2**, rapport **3/3**, secours **8/8**.

**Limites honnêtes** :
- La projection ne porte QUE les champs mappés : un futur consommateur d'un champ
  non projeté devra étendre `projection.rs` (et la table de island.luau) — c'est le
  prix du « mapping explicite » exigé ; aucune écriture de config → île ne passe par
  le Luau (le service `files` ne permet pas d'atteindre XDG_CONFIG_HOME, et il n'existe
  pas de watcher extérieur au dossier de scène dans le pin).
- Le chemin projeté cible le stem `island` en dur (`projection.rs::ISLAND_SCENE`) :
  le lanceur ne connaît qu'une scène (`islansia.sh:9` `SCENE_FILE=island.plm`) ; une
  scène renommée (sonde) a son propre dossier files et ne reçoit pas la projection —
  le harnais contourne par écriture directe dans son dossier isolé.
- La chaîne réelle « app Paramètres → île » est prouvée par la sonde (écriture dans le
  dossier files + watcher) et par les tests unitaires de projection ; elle n'a PAS été
  rejouée avec l'app iced réellement lancée (l'île de l'utilisateur n'est jamais
  relancée ni pilotée par ce passe) — le binaire settings installé devra être reconstruit.
- Un JSON de projection corrompu à la main (jamais produit par l'écriture atomique)
  lèverait une erreur dans le callback (même exposition que le pont colors.json) ;
  non couvert par le harnais, non mitigé.
- `spectrum.bands` (4/8/16) reste sans effet : les 16 barres sont codées en dur dans
  island.plm — mapping refusé faute de consommateur (déclaré non mappé, pas contourné).

## Passe 22 (2026-11-13) — Feuille de route, action 5 : fiabiliser le Color Engine CAVA

**Action 5 livrée** : perte de CAVA détectée, état silencieux publié, parité de
conversion testée. Fichiers : `crates/islansia-cava/src/main.rs` (réorganisé en
fonctions testables + heartbeat + silence + relance bornée + exit 5 + noms uniques),
`crates/islansia-cava/Cargo.toml` (dev-dependency `islansia-core` en chemin),
`crates/islansia-cava/Cargo.lock` (chaîne de la dev-dep), `docs/VALIDATION.md` +
`PROJECT_CONTEXT.md`. RIEN d'autre : shell/island.luau et island.plm INTACTS,
islansia.sh et session-manuelle.sh intacts, aucune modification du contrat JSON
existant (bandes + zones) — les nouveaux champs sont additifs.

**Constats re-vérifiés avant écriture** (file:line de l'état AVANT passe 22,
main.rs = 401 lignes) :
- (a) `write_atomic` toutes les 100 ms dès que CAVA émet, sans comparaison du
  payload précédent (main.rs:300-304) → réécriture continue en silence. NON
  corrigé ici : transport = action 6 (tmpfs/mémoire) ; la cadence de 100 ms est
  inchangée (nouveau main.rs:319-343 `lire_trames`).
- (b) `for line in reader.lines()` puis `child.wait()` puis `Ok(())`
  (main.rs:282-309) : si CAVA mourait, le pont sortait code 0 sans heartbeat,
  sans payload silence ni relance → colors.json figé pour toujours (mitigation
  #2 non implémentée, §14.8 « le pont Rust détecte la mort de CAVA (heartbeat,
  risque #2) »). CORRIGÉ (choix ci-dessous).
- (c) config CAVA à un chemin FIXE `/tmp/islansia-cava/cava.conf` (main.rs:252-254)
  → collisions multi-instances. CORRIGÉ minimal (nom unique par PID, leçon
  `cava_bridge.rs:74-92`) ; répertoire privé, création exclusive et verrou
  restent Phase 2 (« fiabiliser chemins temporaires et instances concurrentes »).
- (d) `energy_to_hex_oklch` réimplémente `islansia_core::color::token_from_energy`
  (mêmes constantes, main.rs:126-187 vs color.rs:46-79 + `to_linear_srgb`
  color.rs:19-33) sans test de parité. CORRIGÉ par un test de parité — PAS de
  fusion (choix explicite de la feuille de route : « plutôt qu'une fusion imposée »).

**Choix de design** :
- Champs ADDITIFS dans tout payload (vivant ET silence) : `cava_alive` (bool ;
  `false` = payload silence publié à la mort de CAVA, `true` = trame vivante) et
  `heartbeat_ms` (horodatage unix ms de l'écriture) (main.rs:78-96). Bool choisi
  plutôt qu'une chaîne `"bridge":"silence"` : testable directement en Luau
  (`if not payload.cava_alive`) et sémantique exacte (état du PONT). heartbeat_ms
  couvre ce que l'EOF ne voit pas : CAVA vivant mais muet (pas d'EOF) → un
  superviseur EXTÉRIEUR (avec une vraie horloge ; le Luau sandboxé n'a pas `os`)
  détecte un pont figé en comparant deux lectures espacées. Le Luau consommateur
  est inchangé : `apply_colors` (island.luau:50-94) n'indexe que
  top_left/top_right/bot_left/bot_right/bands/band_colors ; les clés inconnues
  d'une table Lua sont ignorées — vérifié par lecture, aucun `.luau`/`.plm` touché.
- Payload « silence » = 16 bandes à 0.0, 4 zones + 16 band_colors au token
  d'énergie nulle (MÊME garde-fou luminance que le vivant,
  `energy_to_hex_oklch(0.0)`), `cava_alive:false`, heartbeat courant
  (silence_payload main.rs:296-310). Publié à CHAQUE terminaison du flux AVANT
  toute relance ou sortie (boucle_lecture main.rs:345-359) : colors.json ne
  reste jamais figé sur la dernière trame vivante ; le watcher Luau le reçoit
  comme une trame normale (même canal atomique, même fichier).
- Exit codes : **5** = CAVA mort après épuisement du budget de relance
  (`EXIT_MORT_CAVA`, main.rs:56) ; **1** = lancement impossible (binaire absent —
  comportement d'origine conservé, AUCUN payload écrit : le silence n'a de sens
  qu'après une mort, test dédié) ; **0** n'est plus jamais produit (le pont ne
  s'arrête que par la mort de CAVA ou un échec de lancement). Journal technique :
  une ligne par mort + une ligne finale « relances épuisées », SANS chemin
  personnel (aucun chemin de sortie imprimé). Un futur superviseur (relance
  enfant — Phase 2 « chemin officiel launch ») lira ce code.
- Relance bornée : `PolitiqueRelance { max_tentatives: 3, backoff_initial: 500 ms }`
  (main.rs:59-62,362-376) — 3 (re)lancements, backoff doublé à chaque essai
  (500 ms puis 1 s), total borné ~1,5 s ; paramétrable pour les tests (backoff
  ZERO). Max glissant et horodatage d'écriture survivent aux relances (pas de
  resaturation à la reprise). Testable SANS vrai PipeWire : le faux enfant est
  `/bin/true`.
- Parité OKLCH, ROUTE dev-dependency (choix documenté) :
  `[dev-dependencies] islansia-core = { path = "../islansia-core" }`
  (Cargo.toml:19-24) — le binaire de production ne compile PAS islansia-core
  (`cargo +stable build --locked` vérifié), seuls les tests le font ; la crate
  cava reste hors workspace (lock séparé régénéré, `--locked` respecté aux deux
  commandes). Le test applique `linear_to_hex` du pont — l'étape hex n'existe
  QUE dans cava, aucune duplication là — aux `linear_srgb` du token CORE : ce
  qui est sous test est exactement la partie dupliquée (OKLCH→sRGB linéaire +
  garde-fou par bissection, y compris la zone où le plancher s'engage).
  Rejeté : dupliquer des vecteurs hex figés dans le test (une divergence future
  de color.rs passerait inaperçue).
- Noms uniques par PID (minime, fait) : config `cava-<pid>-<compteur>.conf`
  (ecrire_config main.rs:436-447, pattern cava_bridge.rs:74-92 — fini le
  `cava.conf` fixe) ; temporaire de sortie `.<nom>.<pid>.tmp` (write_atomic
  main.rs:465-480). Nettoyage best-effort de la config sur TOUTE sortie
  (pont_principal main.rs:501-519).

**Nouveaux tests** (7 ; total cava 16 = 9 anciens inchangés + 7 ; style des 9
existants, jamais de vrai CAVA ni PipeWire) :
- `payload_silence_bandes_zero_champ_etat_heartbeat` : 16 bandes à 0,
  `cava_alive:false`, heartbeat > 0, zones et band_colors == token d'énergie 0,
  champs présents dans la sérialisation JSON.
- `payload_vivant_comporte_heartbeat_et_cava_alive` : `cava_alive:true` +
  heartbeat dans le JSON vivant.
- `reader_interrompu_publie_silence_et_heartbeat` : FAKE READER (`Cursor`, 2
  trames valides puis EOF) → fichier écrit avec le silence complet (bands 0 ×16,
  `cava_alive:false`, heartbeat, 16 band_colors) — la mort du lecteur publie
  l'état, jamais un retour sans publication.
- `morts_repetees_epuisent_la_relance_et_sortent_en_5` : 3 morts consécutives
  avec `/bin/true` → exit `EXIT_MORT_CAVA` == 5, dernier payload = silence.
- `binaire_absent_sort_en_1_et_n_ecrit_rien` : code 1, AUCUN fichier écrit.
- `config_ecrite_nom_unique_par_pid` : deux appels → deux chemins distincts,
  PID dans le nom, contenu config intact.
- `parite_oklch_cava_core_zero_divergence` : **112 vecteurs** (balayage 0..100
  au pas de 1 — silence 0, max 100, zone du plancher luminance où la bissection
  s'engage — plus 11 points adverses : 0.1, 0.5, 4, 8, 12.5, 33.333, 41.666,
  50, 66.666, 83.333, 99.999, dont les valeurs produites par le max glissant
  41.666/83.333) → **0 divergence** entre `energy_to_hex_oklch` (cava) et
  `islansia_core::color::token_from_energy`→hex (core) ; silence et max
  assertés séparément pour un diagnostic lisible.

**Gate** (exact, 2026-11-13, arbre non commité passes 18-22) :
1. `cargo test --workspace --locked` → **219 verts, 0 échec** (163 core + 7 bin
   cli + 9 cli + 19 launcher + 3 rapport + 2 recuperation + 8 secours +
   8 session ; doc-tests 0).
2. `cargo clippy --workspace --all-targets --locked -- -D warnings` →
   **0 avertissement**.
3. `cargo fmt --all -- --check` → **clean**.
4. `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` →
   **14 verts**.
5. `cargo +stable test --manifest-path crates/islansia-cava/Cargo.toml --locked`
   → **16 verts** (9 anciens + 7 nouveaux). `cargo +stable build --locked`
   vérifié (la dev-dep ne compile pas dans le binaire de production).
6. `shellcheck` ×5 (islansia.sh, session_jetable.sh, session-manuelle.sh,
   test_moteur_titre.sh, test_zones_clic.sh) → clean ; `scripts/test_config_bridge.sh`
   → **16/16 PASS** ; `bash -n islansia.sh scripts/*.sh` → clean.
7. `python3 scripts/validate_artifacts.py` → **pass** (180 risk_ids, 11 evidence,
   16 lignes matrice, schema valid — inchangé).
8. pleamar épinglé `--check shell/island.plm` (ok · 124 properties, 492
   instructions, 104 rules, 60 zones) + `shell/safe-mode.plm` (ok).
9. `cargo test -p islansia-cli --locked` : session_tests **8/8**, recuperation
   **2/2**, rapport **3/3**, secours **8/8** (et bin 7, cli 9, launcher 19).
Note : le composant clippy n'est pas installé pour `+stable` sur cette machine —
hors gate de cette action (le gate cava = tests), non exécuté sur la crate.

**Limites honnêtes** :
- CAVA vivant mais muet (pas d'EOF) : pas de payload silence automatique — le
  lecteur bloque sur la lecture. Couvert uniquement par la comparaison extérieure
  de `heartbeat_ms` ; aucun superviseur extérieur n'existe encore (le code de
  sortie 5 est son point d'accroche).
- La relance bornée est INTERNE au pont ; le lanceur officiel (`islansia.sh
  launch`) ne lance ni ne surveille islansia-cava (Phase 2 : « démarrer et
  arrêter islansia-cava depuis le chemin officiel launch ») — en session
  manuelle, après un exit 5, le pont doit être relancé à la main.
- Le contrat JSON existant est respecté : le Luau déduit l'énergie des hex
  (`hex_to_energy`, island.luau:23-29, plancher de luminance 0.08 via le
  garde-fou du pont) — `color_avg` ne tombe donc PAS à zéro avec les hex du
  silence (elles sont éclairées par le garde-fou §5). ~~Le champ « énergie
  distincte » qui éteindrait vraiment le glow est Phase 2~~ **RÉSOLU passe 36
  (P2-4)** : le champ `energy_avg` (énergie avant plancher) est publié et
  consommé — le silence donne `color_avg == 0` exact (cf. passe 36 en fin de
  fichier) ; le repli hex des ponts anciens garde cette limite connue.
- La cadence de 100 ms et la réécriture sans comparaison du payload précédent
  restent volontairement inchangées (action 6 déplace le transport ; la
  mémoïsation appartient au même chantier).
- Parité comparée au niveau des chaînes hex (le niveau de production) ; les
  chemins f64 internes (`powi(3)` core vs multiplications cava) ne sont pas
  comparés bit à bit — un écart sub-hex éventuel serait absorbé par l'arrondi
  u8 ; 0 divergence observée sur les 112 vecteurs.
- `session_jetable.sh` et le banc de session réelle NON relancés (interdits par
  le mandat de cette action) ; l'île réelle (PID 79388) jamais touchée.

## Passe 23 (2026-11-13) — Feuille de route, action 6 : sortir colors.json du disque persistant

**Action 6 livrée** : mémoïsation du payload (silence = zéro écriture) + transport tranché
PAR SONDE (lien symbolique `state` → tmpfs `XDG_RUNTIME_DIR`). Fichiers :
`crates/islansia-cava/src/main.rs` (Editeur + empreinte), `scripts/session-manuelle.sh`
(création du dossier tmpfs 0700 + lien, repli honnête), `scripts/test_cava_tmpfs.sh`
(NOUVEAU, sonde 10/10), `docs/VALIDATION.md` + `PROJECT_CONTEXT.md`.
`shell/island.luau` et `island.plm` INTACTS — le transport est transparent (même chemin
relatif `state/colors.json` à travers le lien), le contrat JSON est inchangé.

**Mesure 1a — pleamar ne propose AUCUN déplacement du dossier files** (tranché par lecture
du pin 0.4.31) :
- `src/platform/files.rs:13-23` `dir_for(owner)` : base = `APPDATA` (Windows) /
  `HOME/Library/Application Support` (macOS) / **`XDG_DATA_HOME` ou `HOME/.local/share`**
  (Linux), puis `pleamar/<owner>` — aucune variable dédiée au dossier files, aucun
  argument CLI (`--help` relus intégralement) ; `files.rs:26-34` (`path_in`) valide
  seulement le NOM relatif (pas de `/` initial, pas de `..`, pas de `.`).
- Variables du pin : `PLEAMAR_VALIDATE` (lib.rs:321), `PLEAMAR_NO_PORTAL` (lib.rs:336),
  `PLEAMAR_CONFIG` (lib.rs:659 — dossier de CONFIGURATION `~/.config/pleamar`, PAS le
  dossier files). Rien d'autre.
- La seule « redirection » possible serait `XDG_DATA_HOME` ENTIER → tmpfs, qui
  déplacerait AUSSI les sauvegardes/tokens de toutes les scènes (perte à la
  déconnexion — le service files héberge « tokens and passwords », files.rs:101-102) :
  **rejeté**.

**Mesures 1b/1c — le watcher mtime SUIT un répertoire symbolique (sonde 10/10 PASS)** :
`scripts/test_cava_tmpfs.sh` — scène renommée `sonde_cava_tmpfs` sous /tmp, `XDG_DATA_HOME`
isolé, bus D-Bus privé (dbus-run-session), cible `$XDG_RUNTIME_DIR/islansia-cava-sonde-$$`
(tmpfs vérifié par findmnt), lien `$XDG_DATA/pleamar/$STEM/state` → cible :
- **P0a/P0b** cible sur tmpfs + `state` bien un lien symbolique ✓
- **P1a** écriture ATOMIQUE (temp + os.replace) dans la cible tmpfs → le watcher
  `files:state/colors.json` déclenche (`fact band_0 = 77`) — `files.rs:166-186` utilise
  `std::fs::metadata().modified()` puis `read_to_string`, tous deux en `stat`/`read`
  (SUIVENT les liens, jamais `lstat`) ✓
- **P2a/P2b** le JSON lu (`files.read` → `apply_colors`) est celui de la cible tmpfs :
  `#ff0000` → `color_hl_R=1.0`, `#00ff00` → `color_hr_G=1.0` ✓
- **P4** le watcher reste vivant pour une deuxième écriture (`band_0 = 33`) ✓
- **P3** le pont RÉEL (binaire reconstruit de l'arbre courant) écrit À TRAVERS le lien :
  `write_atomic` (create_dir_all + temp + rename dans le dossier parent) reste atomique —
  le temporaire ET le rename tombent tous deux DANS la cible tmpfs (même fs) ✓
- **P5a/P5b/P5c** mort de CAVA (enfants tués jusqu'à épuisement du budget de relance,
  passe 22) → payload silence publié dans le tmpfs (`cava_alive:false`, 16 bandes à 0),
  faits retombés à 0, sortie code 5 ✓
- Variantes rejetées : **colors.json LUI-MÊME en symlink** — cassé par design
  (`rename(2)` remplace le lien, pas sa cible : au premier tick write_atomic poserait un
  fichier régulier à la place du lien) ; **XDG_DATA_HOME entier** — rejeté ci-dessus.
  Aucun contournement côté pleamar n'existe ; le lien sur le DOSSIER `state` est le seul
  qui marche et il est mesuré.

**Mesure 2 — mémoïsation (correctif du constat conseil passe 22 (a))** :
- Constat corrigé : `write_atomic` toutes les 100 ms dès que CAVA émet, sans comparaison
  du payload précédent → réécriture permanente même en silence.
- Correctif : `Editeur` (main.rs) — **empreinte = payload sérialisé SANS `heartbeat_ms`**
  (métadonnée d'horodatage : la comparer équivaudrait à réécrire à chaque tick, il avance
  toujours) ; `publier()` saute l'écriture si l'empreinte est identique ; la fenêtre de
  cadence 100 ms est consommée dans tous les cas (cadence inchangée). Contrat JSON
  inchangé : chaque écriture porte un heartbeat courant ; compteur `ecrits` (log final
  « N écritures posées », aucun chemin personnel).
- Le payload silence de mort reste TOUJOURS écrit (jamais mémoïsé) : le heartbeat du
  fichier doit porter l'heure de la mort (`publier_silence` forcé dans `boucle_lecture`).
- Après une mort, la reprise réécrit (`cava_alive` false→true change l'empreinte) —
  jamais de fichier figé au silence alors que CAVA revit.
- Chiffres : en silence (CAVA vivant émettant des trames nulles à 60 Hz) AVANT = 10
  écritures/s sur le support (~36 000/h), APRÈS = **0 écriture** (première trame écrite
  une fois, puis plus rien). En musique : inchangé (10/s tant que le spectre change — la
  scène reste alimentée à 10 Hz).
- Tests nouveaux (4 ; total cava **20** = 16 + 4) :
  `memoisation_trame_identique_ne_reecrit_pas` (2 trames identiques → 1 écriture ;
  payload ne différant QUE par le heartbeat → 0 écriture ; contenu changé → réécriture ;
  le fichier porte le heartbeat RÉEL, jamais le 0 de l'empreinte) ;
  `silence_mort_toujours_ecrit_meme_si_contenu_identique` (2 morts consécutives → 2
  écritures forcées, heartbeat non-régressif) ;
  `boucle_lecture_memoise_et_le_silence_reste_publie` (2 trames identiques + EOF → 2
  écritures, pas 3 ; fichier final = silence) ;
  `reprise_apres_silence_reecrit_le_vivant` (2 vies → 4 écritures ; le vivant de la
  reprise réécrit malgré un contenu numérique identique).
- Vecteur de test choisi pour changer le contenu NORMALISÉ : une trame uniforme plus
  haute ne change rien (headroom 1.2 — 5→90 donne 83.33 dans les deux cas) ; la
  retombée à zéro change bandes ET couleurs.

**Transport appliqué (`scripts/session-manuelle.sh`)** : le lanceur de session sandboxée
crée `$XDG_RUNTIME_DIR/islansia-cava` (0700) et pose le lien `state` → cible AVANT de
lancer le pont ; repli honnête si un dossier réel existe déjà (message, écriture locale
conservée). `islansia.sh launch` ne lance pas cava (Phase 2 — hors périmètre) ;
l'île réelle en marche n'est JAMAIS manipulée par ce script (bac à sable distinct).

**Constat honnête sur l'état réel actuel** : l'île réelle du jour (PID 79388) tourne dans
le bac à sable `/tmp/islansia-manuel.JrLx4q` de session-manuelle.sh (`XDG_DATA_HOME`
relevé dans /proc/PID/environ, lecture seule) — et **/tmp est tmpfs SUR CETTE MACHINE**
(findmnt). Le « 10 Hz sur disque persistant ~/.local/share » du constat conseil décrit le
comportement PAR DÉFAUT d'un pleamar hors sandbox, pas l'état de la session actuelle ;
mais /tmp n'est pas GARANTI tmpfs (montage configurable, purge non liée à la session).
L'action 6 rend la garantie structurelle : `XDG_RUNTIME_DIR` est tmpfs par la spec XDG,
0700 utilisateur, purgé à la déconnexion — et la mémoïsation supprime les écritures de
silence quel que soit le support.

**Limites honnêtes** :
- Contrat heartbeat : en silence mémoïsé, `heartbeat_ms` ne progresse plus dans le
  fichier (aucune écriture = aucun heartbeat rafraîchi). La détection d'un pont FIGÉ par
  comparaison extérieure du heartbeat (passe 22) devient AMBIGUË : heartbeat périmé peut
  signifier « figé » OU « vivant sans changement ». Le champ devient sémantiquement
  « horodatage du dernier changement publié » ; la discrimination exige le superviseur
  extérieur (Phase 2) qui croisera l'état du processus. Documenté dans le doc-comment.
- Deux sessions manuelles simultanées partageraient la même cible
  `$XDG_RUNTIME_DIR/islansia-cava` (nom fixe pour tenir le contrat launcher↔scène) — cas
  non supporté par ailleurs (une île à la fois).
- La sonde tourne sur la session réelle (motif éprouvé des harnais) ; `session_jetable.sh`
  NON relancé (interdit par le mandat) ; l'île réelle (PID 79388, pont 79347) jamais
  touchée — son colors.json vit dans SON bac à sable, sur l'ancien binaire.
- La cible tmpfs est purgée à la déconnexion : colors.json n'y survit pas — voulu (état
  d'affichage, re-publié dès la première trame ; au démarrage suivant le watcher lit
  Null et l'île démarre neutre).

**Gate** (exact, 2026-11-13, arbre non commité passes 18-23) :
1. `cargo test --workspace --locked` → **219 verts, 0 échec** (163 core + 7 bin + 9 cli +
   19 launcher + 3 rapport + 2 recuperation + 8 secours + 8 session ; doc-tests 0).
2. `cargo clippy --workspace --all-targets --locked -- -D warnings` → **0 avertissement**.
3. `cargo fmt --all -- --check` → **clean**.
4. `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` → **14 verts**.
5. `cargo +stable test --manifest-path crates/islansia-cava/Cargo.toml --locked` →
   **20 verts** (16 anciens + 4 nouveaux). `cargo +stable build --release --locked`
   vérifié (binaire de production reconstruit, « écritures posées » présent).
6. `shellcheck` ×**6** (islansia.sh, session_jetable.sh, session-manuelle.sh,
   test_moteur_titre.sh, test_zones_clic.sh, **test_cava_tmpfs.sh**) → clean ;
   `scripts/test_config_bridge.sh` → **16/16 PASS** ; `bash -n islansia.sh scripts/*.sh`
   → clean.
7. `python3 scripts/validate_artifacts.py` → **pass** (180 risk_ids, 11 evidence,
   16 lignes matrice, schema valid).
8. pleamar épinglé `--check shell/island.plm` (ok · 124 properties, 492 instructions,
   104 rules, 60 zones) + `shell/safe-mode.plm` (ok).
9. `cargo test -p islansia-cli --locked` : session_tests **8/8**, recuperation **2/2**,
   rapport **3/3**, secours **8/8** (bin 7, cli 9, launcher 19).
Sonde transport : `scripts/test_cava_tmpfs.sh` → **10/10 PASS**.
Note : le composant clippy n'est pas installé pour `+stable` (constat passe 22 inchangé)
— hors gate de la crate cava.

## Passe 24 (2026-11-13) — Feuille de route, action 7 : durcir le store de générations

**Action 7 livrée** : racine unique (fin du double `generations/generations`), verrou
flock exclusif non bloquant, payload immuable après publication, inventaire disque
EXACT contre le manifeste, rollback cherchant la précédente génération VALIDE sans
dépendre de la validité de l'active. Fichiers : `crates/islansia-core/Cargo.toml`
(rustix feature `fs` ajoutée — **aucune dépendance nouvelle**, Cargo.lock inchangé),
`crates/islansia-core/src/generation.rs`, `crates/islansia-core/src/safe_mode.rs`
(saved_pointer), `crates/islansia-cli/src/main.rs` (safe_mode), `crates/islansia-cli/src/debug_report.rs`,
`crates/islansia-cli/tests/recuperation.rs` (+T3), `docs/VALIDATION.md` +
`PROJECT_CONTEXT.md`. Le superviseur (passe 19), `islansia.sh`, les scènes et la
matrice ne sont PAS touchés.

### Choix racine (documenté)

`GenerationStore::new(root)` désigne la RACINE RÉELLE du store = l'annuaire d'état
`$XDG_STATE_HOME/islansia` ; le store crée lui-même dessous `generations/`
(génération.rs:48-51), `staging/`, `history/`, `current.json` (génération.rs:85-87)
et `store.lock` (génération.rs:88-90). Doc-comment d'autorité : génération.rs:1-8.
Les appelants passent `state` (ou son équivalent), plus jamais
`state.join("generations")` :
- CLI safe-mode : main.rs:444 `GenerationStore::new(&state)` (était
  `state.join("generations")` — le commentaire cite désormais la racine unique) ;
- debug-report : debug_report.rs:98-100 `GenerationStore::new(state)` — le
  commentaire « même construction que la cascade N1 » est conservé et précisé
  (« racine UNIQUE = annuaire d'état »), comme demandé ;
- banc CLI : recuperation.rs:65-70 `GenerationStore::new(self.etat_islansia())`.
Le layout INTERNE du store est inchangé (`root/generations/…`) : les tests core qui
probes `root/generations/…` restent justes. Avant : `state/islansia/generations/`
recuevait le store → arborescence réelle
`state/islansia/generations/generations/g-*/…` + pointeur
`state/islansia/generations/current.json` ; tout produit CLI vivait un niveau trop
bas (constat re-confirmé à main.rs:441 et debug_report.rs:99 d'avant).

### Choix verrou (documenté)

`rustix::fs::flock` (déjà dépendance unix de core — feature `fs` ajoutée à
Cargo.toml:17, version et Cargo.lock INCHANGÉS) sur `root/store.lock`, fichier
DISTINCT du pointeur, créée sous la racine du store (génération.rs:88-90).
`try_lock` (génération.rs:96-126, publique) : ouverture + `flock(fd,
LOCK_EX|LOCK_NB)` ; `EWOULDBLOCK` → erreur typée
`IslansiaError::Conflict("store de générations occupé : une transaction est déjà en
cours")` (task : « store occupé »). Le verrou est noyau (flock(2)) : un crash du
processus le libère — ce n'est pas un fichier drapeau ; `StoreLock` le tient par RAII
(génération.rs:54-62). Acquis par : `stage` (155), `activate` (305),
`rollback_with_health_check` (370), `restore_pointer` (351), `prune_staging` (432).
`current_pointer`/`current`/`current_payload`/`valid_generations` restent des
lectures sans verrou. Hors Unix : `try_lock` ne verrouille pas (plateforme non
supportée, génération.rs:121-123) — même convention que `cava_bridge` (cfg unix).

### Immuable + inventaire exact

- `publish_immutable` (génération.rs:603-630) : après le health check et AVANT la
  bascule du pointeur, fichiers du payload → 0444, répertoires → 0555, marche
  itérative sans suivre les liens (un lien trouvé = `UnsafePath`). Ordre choisi :
  AVANT l'écriture du pointeur — une fois publiée la génération est intouchable, et
  tout échec ultérieur laisse le pointeur intact (sémantique transactionnelle plus
  forte que « après publication », respectée : jamais active-ET-modifiable).
- `activate` refuse la réactivation de la génération déjà active
  (`Conflict`, génération.rs:318-321) et lit `previous` sans validation
  (génération.rs:316-317) : l'active corrompue n'empêche plus de publier une
  génération saine.
- `stage_into` : création exclusive (génération.rs:212-218) — un répertoire
  préexistant (y compris un lien symbolique planté) n'est jamais remplacé par le
  rename, refus `Conflict` sous verrou.
- Inventaire EXACT (risque #152) : `GenerationManifest.directories`
  (génération.rs:38-42, champ additif `#[serde(default)]` — manifestes plus anciens
  encore lisibles) ; `refuse_payload_non_manifeste` (génération.rs:264-299) marche
  récursive `inventory` (571-601, jamais de suivi de lien) — tout fichier OU
  répertoire présent sous payload/ absent du manifeste est refusé
  (`InvalidState("fichier/répertoire non manifesté : …")`), donc jamais soumis au
  health check ni à l'exécution. `copy_tree` enregistre désormais les répertoires
  créés (Recolte, génération.rs:487-492) — un répertoire VIDE de la source reste
  légitime (manifesté, retrouvé à l'inventaire).

### Rollback robuste

`rollback_with_health_check` (génération.rs:370-420) ne dépend PLUS de la validité de
l'active : pointeur lu sans validation (`current_pointer`, 129-134 — l'active peut
être corrompue, même absente du disque : le candidat est cherché quand même) ;
candidat = plus récente génération VALIDE (manifeste + hash + inventaire exact, via
`valid_generations`) différente de l'active courante ; son entrée `history/` est
exigée (on ne bascule que vers une génération réellement activée — le test
`rollback_sans_historique_refuse_sans_toucher_au_pointeur` reste vert) ; health check
du candidat avant bascule ; aucune candidate valide → erreur typée claire
(`InvalidState("aucune génération valide antérieure au rollback")`), pointeur intact.
`run_n1` (passe 18) reste cohérent : le jeton de restauration est désormais lu avec
`current_pointer` (safe_mode.rs:180-184) — l'instantané survit à une active corrompue,
et `restore_pointer` (sans validation du contenu, test épinglé
`pointeur_retabli_exactement_et_sans_valider_le_contenu` vert) rétablit l'état
d'avant bascule exactement comme avant. Sémantique de recherche : « la plus récente
DIFFÉRENTE de l'active » (mandat action 7) — après un rollback, un rollback suivant
peut revenir à l'active d'avant (basculer entre les deux dernières valides), les
corrompues étant sautées.

### Tests nouveaux (generation.rs, +8 ; recuperation.rs, +1)

- `verrou_exclusif_refuse_le_second_acces_puis_se_relibere` — deux `try_lock`
  consécutifs sur le même root : second = `Conflict` (flock : deux descripteurs
  distincts se disputent le verrou, y compris intra-processus) ; après drop, troisième
  acquisition OK.
- `stage_refuse_une_generation_deja_presente_creation_exclusive` — `stage_into` direct
  sur un id préexistant → `Conflict`, répertoire préexistant jamais remplacé ni peuplé.
- `payload_publie_immuable_et_reactivation_refusee` — après activate : fichier 0444,
  payload et sous-répertoires 0555 ; écriture en échec (environnements privilégiés :
  eprintln honnête, garantie structurelle par mode) ; réactivation → `Conflict`,
  pointeur intact ; la génération publiée revalide (payload lisible).
- `inventaire_exact_refuse_fichier_et_repertoire_non_manifeste` — fichier intrus →
  validate ET activate refusés ; répertoire intrus → validate refusé ; nettoyage →
  validation + activation OK.
- `les_repertoires_manifestes_retrouves_a_l_inventaire` — arborescence imbriquée avec
  répertoire VIDE : `directories` contient shell, shell/nested, shell/nested/vide ;
  validation passe (un répertoire vide ne casse pas l'inventaire exact).
- `rollback_trouve_la_precedente_valide_malgre_une_active_corrompue` — active
  corrompue (current() en erreur) → rollback OK vers la précédente, pointeur final
  = précédente.
- `rollback_saute_les_generations_corrompues_jusqu_a_une_valide` — active ET
  précédente corrompues → candidat = la plus récente VALIDE restante.
- `rollback_sans_autre_generation_valide_refuse_et_laisse_le_pointeur` — active
  corrompue seule → erreur typée « aucune génération valide antérieure », pointeur
  inchangé (current_pointer confirme).
- `la_cli_et_le_store_partagent_la_meme_racine_sans_double_generations`
  (recuperation.rs T3) — via le BINAIRE CLI réel (`islansia safe-mode`, faux pleamar
  mort) : `current.json` et `generations/<id>/payload/` directement sous l'état
  islansia, `generations/generations` ABSENT, `store.lock` présent, pointeur physique
  == pointeur lu par le store reconstruit, rollback + rétablissement transactionnels
  sur cette racine. T1 (pleamar épinglé + KWin virtuel) a été relancé réel (aucun
  skip) : le payload 0444 est lu sans erreur par le pleamar réel.
- Adaptation minimale : `pointeur_retabli_exactement_et_sans_valider_le_contenu` — le
  payload publié est immuable, la corruption de test passe d'abord par
  `rendre_modifiable` (helper, 0644) — la propriété épinglée (restore_pointer sans
  validation) est conservée.

### Gate (exact, 2026-11-13, arbre non commité passes 18-24, rustc 1.65)

1. `cargo test --workspace --locked` → **228 verts, 0 échec** (171 core [163+8
   nouveaux] + 7 bin + 9 cli + 19 launcher + 3 rapport + **3 recuperation** [+1] +
   8 secours + 8 session ; doc-tests 0).
2. `cargo clippy --workspace --all-targets --locked -- -D warnings` → **0 avertissement**.
3. `cargo fmt --all -- --check` → **clean** (après `cargo fmt --all`).
4. `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` → **14 verts**.
5. `cargo +stable test --manifest-path crates/islansia-cava/Cargo.toml --locked` → **20 verts**.
6. `shellcheck` ×**7** (islansia.sh, session_jetable.sh, session-manuelle.sh,
   test_moteur_titre.sh, test_zones_clic.sh, test_config_bridge.sh, test_cava_tmpfs.sh)
   → clean ; `bash -n islansia.sh scripts/*.sh` → clean.
7. `python3 scripts/validate_artifacts.py` → **pass** (180 risk_ids, 11 evidence,
   16 lignes matrice, `cargo_lock_graph: closed` — le verrou reste fermé avec la
   feature rustix `fs` ajoutée : Cargo.lock NON modifié).
8. pleamar épinglé `--check shell/island.plm` (ok · 124 properties, 492 instructions,
   104 rules, 60 zones) + `shell/safe-mode.plm` (ok).
9. `cargo test -p islansia-cli --locked` : session_tests **8/8**, recuperation
   **3/3** (T1 réel non ignoré), rapport **3/3**, secours **8/8** (bin 7, cli 9,
   launcher 19).

**Limites honnêtes** :
- Le verrou couvre les transactions du store (stage/activate/rollback/
  restore_pointer/prune) MAIS PAS la fenêtre de lancement N1 (readiness 15 s par
  défaut) : entre le rollback de `run_n1` et son `restore_pointer` éventuel, un autre
  processus peut acquérir le verrou et publier un pointeur — le rétablissement
  écraserait alors sa bascule (conflit sémantique possible, jamais observé : la
  cascade N1 est unique par conception, `supervisor.pid` refuse un second
  superviseur). Tenir le verrou sur toute la fenêtre de readiness bloquerait tout
  store pendant 15 s — rejeté.
- `restore_pointer` verrouillé ne garantit pas l'ordre face à un `activate` concurrent
  (dernier écrivain du pointeur gagne) : limite structurelle d'un verrou par
  opération, documentée ci-dessus.
- Flake ONE-OFF observé PENDANT le développement (1 exécution sur 11 de
  `cargo test -p islansia-core` : `Conflict` flock sur l'activation d'une séquence
  strictement séquentielle intra-thread), NON REPRODUIT ensuite : 10 repasses
  complètes de la suite core, plus un banc de stress jetable (supprimé après mesure)
  = 5 rounds × 10 tests parallèles × 400 cycles du motif exact
  stage→activate→stage→activate, soit **320 000 acquisitions de verrou**, 0 échec ;
  un stress Python indépendant (80 000 cycles open/flock/close séquentiels) = 0
  échec. Cause non élucidée (sémantique flock vérifiée : EWOULDBLOCK intra-thread
  séquentiel impossible) ; l'erreur typée reste propre et rejouable si elle
  réapparaissait.
- L'immutabilité est faite par chmod (0444/0555) : root outrepasse (environnements
  privilégiés — test adapté en conséquence), et les modes ne sont pas fsyncés (la
  durabilité des métadonnées après crash machine n'est pas garantie — les données
  sont couvertes par le re-hash systématique de validate_generation).
- `stage` lit le parent (`current_pointer`) sans validation : une active corrompue
  reste enregistrée comme parent de la nouvelle génération (identité, pas validité).
- L'inventaire exact ajoute une marche O(payload) à chaque `validate_generation`
  (donc à chaque `current()` validante) — coût négligeable pour des payloads de
  scènes, assumé.
- Bancs de session (`session_jetable.sh`) NON relancés (interdits par le mandat) ;
  île réelle jamais touchée ; rien commité.

## Passe 25 (2026-11-13) — Feuille de route, action 8 : la matrice de support devient une porte de release exécutable

**Action 8 livrée** : « Tant qu'une cible native n'a pas passé la validation, classer
`Specified` en `implemented_unvalidated` ; faire dépendre les déclarations de support
de preuves exécutables. » Livrable : garde de release fondée sur une preuve par
cible/capacité, armée dans `scripts/validate_artifacts.py` et testée.

### 1. Niveaux réels du code (cités file:line)

- `SupportLevel` (`crates/islansia-core/src/capability.rs:37-48`, serde
  `rename_all = "snake_case"`) : `Specified` (conservé pour rétro-compatibilité de
  désérialisation, doc :40-41), **NOUVEAU** `ImplementedUnvalidated`
  (`capability.rs:42-44`, sérialise en `implemented_unvalidated`),
  `Experimental`, `ExperimentalDegraded`, `Unknown`. Aucun `match` exhaustif sur
  `SupportLevel` n'existait dans le dépôt (vérifié `grep -rn`) : l'ajout ne casse
  aucune sérialisation ; deux tests l'épingle (`capability.rs:147-165` :
  sérialisation snake_case du nouveau variant + désérialisation inchangée de
  `"specified"`).
- `CapabilityState` : `Available / Unavailable / Unknown`
  (`capability.rs:90-96`) — inchangé. `CapabilitySet` (`capability.rs:98-105`) :
  `support: SupportLevel`, `entries`, `complete: bool` — inchangé.
- Revendications runtime re-pointées de `Specified` vers
  `ImplementedUnvalidated` pour Hyprland/KdePlasma (cibles « spécifiées » sans
  validation native datée) : `adapter.rs:59-63` (`UnavailableAdapter::new`),
  `adapter.rs:125` (`MockAdapter::new`, bras par défaut), `detection.rs:79-89`
  (`from_detection`, avec commentaire de garde), `kwin.rs:42-45`
  (`KwinAdapter::with_runner`), `hyprland_adapter.rs:37-40`
  (`HyprlandAdapter::new`). `Denial`/`PleamarWm` gardent `ExperimentalDegraded`/
  `Experimental` (`denial_adapter.rs:20`, `pleamar_wm_adapter.rs:20`) — l'action ne
  porte que sur `Specified`. Le helper de test `adapter_factory.rs:62` conserve
  `Specified` (donnée de fixture ignorée par `from_detection`, qui prouve au
  passage que l'ancien variant reste désérialisable).

### 2. Dégradations de la matrice (10 lignes avant → après, jamais vers unsupported)

`docs/support-matrix.json` reste 16 lignes (contrainte `len == 16` conservée) ;
`support` avant → après :

| # | Ligne (feature/compositor) | Avant | Après | Justification |
|---|---|---|---|---|
| 1 | compositor_adapter_contract/hyprland | `specified_mocked` | `implemented_unvalidated` | contrat testé sur mocks/sondes uniquement (`mock_contract_and_factory_tests`) ; aucune session Hyprland réelle |
| 2 | compositor_adapter_contract/kde_plasma | `specified_mocked` | `implemented_unvalidated` | idem — le banc KWin ne valide pas le contrat adaptateur (sonde D-Bus jamais validée en cible native) |
| 3 | compositor_adapter_contract/denial | `specified_mocked` | `implemented_unvalidated` | idem |
| 4 | compositor_adapter_contract/pleamar_wm | `specified_mocked` | `implemented_unvalidated` | idem |
| 5 | layer_shell/hyprland | `specified_unvalidated` | `implemented_unvalidated` | aucune session Hyprland réelle (TODO #3) |
| 6 | layer_shell/kde_plasma | `specified_unvalidated` | `implemented_unvalidated` | le banc KWin jetable (2026-10-30, `native_evidence` conservée) est une validation PARTIELLE (géométrie/cycle de vie, pas DRM réel/panneaux/rendu visuel) — ne suffit pas à quitter le plafond |
| 7 | layer_shell/pleamar_wm | `experimental_unvalidated` | `implemented_unvalidated` | adaptateur existant (`pleamar_wm_adapter.rs`), jamais sondé en session réelle |
| 8 | session_lock/hyprland | `specified_unvalidated` | `implemented_unvalidated` | idem #5 |
| 9 | session_lock/kde_plasma | `specified_unvalidated` | `implemented_unvalidated` | session_lock jamais exercée sur la cible KDE |
| 10 | session_lock/pleamar_wm | `experimental_unvalidated` | `implemented_unvalidated` | idem #7 |

Lignes inchangées (6) : `layer_shell/denial` = `unavailable_at_pinned_commit`
(protocol absent du pin amont) ; `session_lock/denial` = `unknown` ; les 3
`native_settings` hyprland/denial/pleamar_wm = `not_implemented` ;
`native_settings/kde_plasma` = `external_systemsettings_link_only` (lien externe
seul, strictement sous le plafond « implémenté »). `warning` du fichier réécrit :
le plafond de TOUTE la matrice est `implemented_unvalidated` ; la limite
`native_evidence` de la ligne 6 précise que la validation partielle ne suffit pas
à quitter le plafond.

### 3. Mécanisme de la porte (`scripts/validate_artifacts.py`)

- `NIVEAUX_SANS_PREUVE_NATIVE` (`validate_artifacts.py:26-34`) = allowlist des
  niveaux qui ne prétendent AUCUNE validation native :
  `implemented_unvalidated`, `experimental_unvalidated`,
  `external_systemsettings_link_only`, `not_implemented`, `unknown`,
  `unavailable_at_pinned_commit`. **Fail-closed** : toute AUTRE valeur (niveau
  montant futur OU valeur inconnue/revenue en arrière comme `specified_mocked`)
  exige la preuve exécutable — on ne peut plus MONTER sans preuve.
- `verifie_preuve_release` (`validate_artifacts.py:46-64`) : pour une ligne
  au-dessus du plafond, exige `release_evidence` = `{test, command, date, result}` :
  `test` cité au format `chemin::nom_de_test` et **réellement présent dans la
  source** (même mécanisme `test_defined` que `risk_evidence_linked` — `.rs` :
  `fn nom(` ; `.sh` : `^nom() {`), `date` ISO `YYYY-MM-DD` parsable
  (`datetime.date.fromisoformat` refuse le 13ᵉ mois), `command`/`result` non vides.
- `verifie_ligne_matrice` (`validate_artifacts.py:69-90`) : règle par ligne —
  vérifs existantes conservées (`native_validation` ∈ {`not_run`,
  `partial_nested_session`}, `native_evidence` complet + scénarios présents dans
  le harnais pour `partial_nested_session`) **plus** : niveau au-dessus du plafond
  → preuve obligatoire ; `release_claim: true` interdite sur tout niveau sans
  preuve exigée (déclarer une release sur du non validé est refusé). L'ancien
  `assert not any(release_claim)` global devient cette règle par ligne.
- `porte_matrice_support` (`validate_artifacts.py:93-113`) : 16 lignes, clés
  (feature, compositor) uniques, boucle de règles, stats de sortie ; le résumé
  JSON du script gagne `support_matrix_proof_gated` (lignes au-dessus du plafond,
  0 aujourd'hui) et calcule `native_release_claims` au lieu de l'épingler à 0.

### 4. Procédure de remontée d'une capacité (documentée, PAS exécutée)

1. Exécuter sur la CIBLE NATIVE un test réel qui prouve la capacité (par ex. un
   scénario du banc jetable pour KWin, une session Hyprland réelle pour #5) et le
   matérialiser en test re-jouable (fonction `fn nom_test(` dans un `.rs` ou
   `nom_test() {` dans un `.sh`).
2. Ajouter à la ligne de `docs/support-matrix.json` un `release_evidence` :
   `{"test": "chemin/relatif::nom_de_test", "command": "<commande exacte>",
   "date": "YYYY-MM-DD", "result": "<résultat obtenu>"}` — la date est celle de
   l'exécution, le test DOIT exister dans la source au moment du pass.
3. Choisir le nouveau `support` (au-dessus du plafond, ex.
   `implemented_native_validated`) et, si une release est déclarée,
   `release_claim: true`.
4. `python3 scripts/validate_artifacts.py` doit rester pass : la porte vérifie
   le test cité, la date, la complétude ; sans preuve elle échoue. Un simple
   renommage de niveau sans `release_evidence` est refusé par construction.

### 5. Tests de la porte (NOUVEAU `scripts/test_validate_artifacts.py`, 11/11)

Importe `validate_artifacts` et appelle les fonctions de règle avec des fixtures
tmp : (a) ligne montante sans preuve → échec ; (b) preuve complète (test présent
dans la source, date ISO) → pass ; (c) test cité absent de la source → échec ;
(d) matrice dégradée actuelle → pass (16 lignes, `proof_gated` 0) ; en plus :
date non-ISO et impossible → échec, citation d'un test de harnais `.sh` → pass,
niveau inconnu → fail-closed, `release_claim` sur du non validé → refusée,
matrice 15 lignes / en doublon → échec.

### 6. Gate complet (2026-11-13, arbre non commité)

1. `cargo test --workspace --locked` → **230 pass, 0 échec** (173 core dont
   2 nouveaux, 7 bin, 9 cli, 19 launcher, 3 rapport, 3 recuperation, 8 secours,
   8 session — 228 de la passe 24 + 2 tests capability).
2. `cargo clippy --workspace --all-targets --locked -- -D warnings` → aucun
   avertissement. 3. `cargo fmt --all -- --check` → clean.
4. `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` →
   14/14. 5. `cargo +stable test --manifest-path crates/islansia-cava/Cargo.toml
   --locked` → 20/20.
6. `shellcheck` ×7 (islansia.sh, session_jetable, session-manuelle,
   test_moteur_titre, test_zones_clic, test_config_bridge, test_cava_tmpfs) +
   `bash -n islansia.sh scripts/*.sh` → clean.
7. `python3 scripts/validate_artifacts.py` → **pass avec la porte active** :
   `{"cargo_lock_direct_pins": "present", "cargo_lock_graph": "closed",
   "native_release_claims": 0, "output_policies": 4, "risk_evidence_linked": 11,
   "risk_ids": 180, "schema": "valid", "support_matrix_partial_nested_session": 1,
   "support_matrix_proof_gated": 0, "support_matrix_rows": 16}` ;
   `python3 scripts/test_validate_artifacts.py` → 11/11.
8. `pleamar --check shell/island.plm` → ok (124 properties, 492 instructions,
   104 rules, 60 zones) ; `shell/safe-mode.plm` → ok — via le binaire épinglé
   `Islansia-amont/pleamar` (checkout vérifié au commit `0fe8d911f…`).
9. Ciblés CLI (dans le run workspace) : session_tests 8/8, recuperation 3/3,
   rapport 3/3, secours 8/8.

### 7. Limites honnêtes

- La porte vérifie que le test cité EXISTE dans la source et que la date est
  ISO/parsable — elle ne peut pas prouver que la commande a RÉELLEMENT tourné à
  cette date ni que son résultat est véridique (même limite que
  `risk_evidence_linked` pour les 180 risques) ; l'honnêteté reste portée par la
  revue et VALIDATION.md.
- `capabilities.json` (snapshot réel de détection, daté `detected_at_unix`)
  conserve `"support": "specified"` : artifact d'une exécution passée, NON
  régénéré (aucune session réelle autorisée) ; un futur `islansia detect`
  produira `implemented_unvalidated` (mapping `detection.rs:79-89`).
- `experimental_unvalidated` et `external_systemsettings_link_only` restent des
  niveaux distincts de la matrice (vocations différentes de
  `implemented_unvalidated`) : dans l'allowlist sans preuve, toute montée
  au-dessus reste gatée.
- Le harnais de session (`session_jetable.sh`) et les autres bancs n'ont PAS été
  relancés (interdits par le mandat) ; île réelle (PID ~79388) jamais touchée ;
  rien commité ; aucun fichier de la feuille de route ni du Conseil modifié.

## Passe 26 (2026-11-13) — Feuille de route, action 9 : la confidentialité passe à l'allowlist

**Action 9 livrée** : « Passer la confidentialité à l'allowlist. Accepter uniquement des
champs déclarés et refiltrer dans `to_markdown()` à l'export. **Livrable :** rapport
autorisé par liste blanche, refiltrage systématique et tests de fuite associés. »
(§13.7 / #177 ; « Idées à retenir » n°9 — GPT-5.6 Sol, GPT-6 Astra.)

### 1. Constats du conseil re-confirmés avant écriture (file:line sur l'arbre passe 25)

- **Filtre mot à mot, pas allowlist** : `redact_text` (privacy.rs:78-123 avant passe)
  traitait chaque mot indépendamment — un titre multi-mots derrière `title=` n'était
  masqué que sur le mot porteur de la clé (`title=Ma Chanson` → `<redacted> Chanson`) ;
  testé par le banc passe 20 : `title=TitrePrive password=hunt2` sortait
  `<redacted> <redacted>` (les DEUX mots, car chacun portait sa clé — mais
  `title=Une Chanson` fuyait « Chanson »).
- **Chemins encapsulés** : un mot CONTENANT un chemin en milieu (`cwd=/home/x/x.mp3`,
  `source file:/tmp/son.mp3`) ne commençait ni par `/` ni par `file://` → passait en
  clair ; de même le résidu `<home>/sous/chemin` après remplacement de `$HOME`
  (limite citée passe 20, `VALIDATION.md:1027-1031`).
- **Pas de refiltrage à l'export** : `to_markdown()` (privacy.rs:53-73 avant passe)
  réécrivait les logs tels que stockés — le filtre ne vivait qu'à
  `DebugReport::new` ; un secret semé dans la source qui aurait échappé au premier
  filtre (ex. via une future évolution) sortait tel quel.
- **Jetons sans `key=`** : URLs à identifiants (`https://user:pass@hôte`) et
  `Authorization: Bearer …` réparti sur plusieurs mots n'étaient couverts que
  partiellement (`authorization:` mot-à-mot, jamais le `Bearer` ni l'URL).
- Consommateurs confirmés par grep (aucun changement d'appel hors signature) :
  `redact_text` ← `safe_mode.rs:232,266,281` (rapport N2) ; `DebugReport::new` +
  `to_markdown` ← `debug_report.rs:33-34` (CLI passe 20) uniquement.

### 2. Mécanisme (islansia-core/src/privacy.rs, réécrit)

- **Allowlist des journaux** (`PREFIXES_AUTORISES`, `privacy.rs:30-43` +
  `ligne_autorisee` :45-50) : huit formats DÉCLARÉS, les sept étiquettes d'état de la
  CLI (`inventaire_preexistant`, `generations_valides`, `generation_courante`,
  `enregistrement_instance`, `enregistrement_superviseur`, `drapeau_arret_superviseur`,
  `rapport_n2` — format `<étiquette> : état`, séparateur exigé « : ») et
  `tentative_n1` (format libre, reprise du rapport N2). **Fail-closed** : une ligne
  hors liste (`annonce utilisateur title=…`, séparateur faux
  `inventaire_preexistant :present`, préfixe collé `inventaire_preexistantX : …`,
  URL nue) est rédigée d'office en `<redacted>` — jamais plantée (dégradation
  honnête) — et comptée (`DebugReport.allowlist_redacted_lines`, champ pub
  sérialisé avec `#[serde(default)]`, `privacy.rs:18-21`). Le compteur est imprimé
  dans le markdown (`- lignes de journal hors liste blanche rédigées : N`) pour que
  la dégradation soit visible au lecteur. `privacy` gagne `logs_allowlisted: true`
  (privacy.rs:73). Les versions (clés ET valeurs) et les journaux autorisés passent
  tous par `redact_text` à la collecte (`privacy.rs:77-99`).
- **Refiltrage systématique à l'export** (`to_markdown(&self, home: Option<&str>)`,
  `privacy.rs:106-143` — signature étendue avec `home`, l'alternative était de
  stocker `$HOME` dans le rapport sérialisé : refusé) : chaque section produite
  repasse par `redact_text` — clés/valeurs de `## Versions`, CHAQUE ligne du JSON de
  `## Capacités`, chaque ligne de journal. Un secret semé dans la source qui aurait
  échappé au filtre de collecte est rédigé à l'export (test dédié,
  `refiltrage_a_lexport_absorbe_les_secrets_echappes_au_premier_filtre`). Appelant
  adapté : `debug_report.rs:37-39` passe `home.as_deref()` (aucun autre appelant).
- **Redaction renforcée** (`redact_text` :193-202, `redact_ligne` :205-234) — les
  deux failles PROUVÉES par le conseil, corrigées et testées :
  - (a) **Chemins encapsulés** (`mot_chemin`, :181-190) : un mot contenant
    `file:/`, `/home/`, `$HOME` (insensible à la casse) ou le résidu `<home>` en
    MILIEU devient `<path>` ENTIER (`cwd=/home/x/x.mp3` → `<path>`) — dégradation
    volontairement plus large que la seule partie chemin. Le cas sain est conservé :
    `échec /home/autre/chemin.mp3` → `échec <path>` (message N2 lisible, jamais vide).
  - (b) **Secrets multi-mots derrière une clé connue** (`CLES_SENSIBLES` :149-162,
    aval de fin de ligne dans `redact_ligne` :210-219) : un mot commençant par
    `clé=`, `clé:` ou `--clé` (12 clés : password, passwd, token, secret, api_key,
    apikey, title, lyrics, clipboard, track_title, authorization, cookie) masque le
    mot ET, si la valeur se poursuit sur la ligne, TOUTE la fin de ligne dans un
    seul `<redacted>` — **choix du conseil Fable, documenté ici** : un secret
    multi-mots ne peut pas être reconstitué mot à mot, on préfère la sur-redaction
    à la fuite. `title=Une Chanson Privée` → `<redacted>` ; valeur mono-mot : le mot
    seul (`échec token=abc` → `échec <redacted>`), la ligne reste lisible.
  - (c) **Jetons sans clé** : URL à identifiants (`://` + `@`) → `<url>` (:222-226) ;
    secret enclos dans un mot (`MOTIFS_SECRET_ENCLOSED` :166-176 :
    `password=`, `passwd=`, `token=`, `secret=`, `api_key=`, `apikey=`,
    `authorization:` en n'importe quelle position) → `<redacted>` ;
    `Authorization: Bearer sk-…` est avalé par la règle (b) clé `authorization:`.
    URL bénigne sans identifiants ni secret : conservée (lisibilité N2).
  - Garde-fous : `$HOME` vide ou `/` n'est plus remplacé (garde :194-196) ;
    `redact_text` est appliqué LIGNE par ligne (les sauts de ligne sont conservés —
    conséquence : les lignes du JSON de capacités perdent leur indentation, contenu
    intact) ; l'idempotence collecte→export→re-export est testée
    (`redaction_idempotente_pour_le_double_filtre_n2`) — c'est ce qui garantit que
    le triple filtre N2 (écriture → reprise CLI → export) reste lisible.
- **Contrat N2 inchangé** : `write_n2_report` (safe_mode.rs:248-293) appelle toujours
  `redact_text` aux mêmes points (232/266/281) — routes + erreurs filtrées lisibles ;
  le test `n2_rapport_tty_filtre_sans_snapshot` reste vert sans modification
  (`échec dans /home/alice/.config/kde token=abc` → `échec dans <path> <redacted>`,
  `alice`/`abc` absents). Les chaînes attendues du banc passe 20 : la ligne
  « configuration préexistante : échec <path> » est INCHANGÉE ; la ligne
  « dernière génération valide : <redacted> <redacted> » devient
  « … : <redacted> » — **test adapté avec justification** (rapport.rs:166-172) : le
  masquage multi-mots avale `password=hunt2` dans le même `<redacted>` que
  `title=TitrePrive` (renforcement, jamais affaiblissement : `TitrePrive` et
  `hunt2` restent interdits, l'assertion de fuite est conservée et étendue).

### 3. Tests de fuite associés (privacy.rs : 4 → 11 tests, tous verts)

- `allowlist_redige_les_lignes_hors_format_et_compte` : ligne libre, URL nue,
  séparateur faux et préfixe collé → `<redacted>` + compteur exact (4) visible dans
  le markdown ; l'étiquette autorisée passe intacte.
- `journal_autorise_recoit_la_redaction_renforcee` : `tentative_n1 … title=Une
  Chanson Privée` → `… échec <redacted>` (toute la valeur) ; étiquettes
  `generations_valides`/`generation_courante` intactes ; compteur 0.
- `refiltrage_a_lexport_absorbe_les_secrets_echappes_au_premier_filtre` : rapport
  construit SANS `new()` (struct littéral) semé de `password=hunter2fuite`,
  `token=abc123` dans une version, `/banc/home/secret.mp3` → tout absent du
  markdown final, lignes saines lisibles (`etat : ok`, `journal_semé <redacted>`,
  `son <path>`, `1.0 <redacted>`).
- `chemins_encapsules_masques_meme_en_milieu_de_mot` : `cwd=/home/x/x.mp3` (avec et
  sans `home`), `file:/tmp/son.mp3` en milieu de mot, `$HOME`, résidu
  `<home>/sous/chemin.mp3` → `<path>` ; cas sain conservé.
- `secrets_multi_mots_derriere_cle_connue_tous_masques` : `title=Une Chanson Privée`
  (unicode inclus) → `<redacted>`, `token=abc,def ghi` (clé multi-valeurs) →
  `<redacted>`, valeur mono-mot bornée au mot.
- `jetons_sans_cle_dans_urls_et_bearer_masques` : `https://user:hunter2@…` →
  `<url>`, `?token=abc123` → `<redacted>`, `Authorization: Bearer sk-test-abc`
  (deux casses) → `<redacted>`, URL bénigne conservée.
- `redaction_idempotente_pour_le_double_filtre_n2` : idempotence du double filtre.
- Banc CLI `tests/rapport.rs` (3/3, adapté cf. §2) : le rapport N2 semé gagne la 3ᵉ
  tentative adverse (`Authorization: Bearer sk-test-123 depuis
  https://user:pass@exemple.invalid/hook cwd=/home/x/x.mp3`) →
  `tentative_n1 - roue figée marea-plm : <redacted>` ; interdits étendus
  (`sk-test-123`, `user:pass`, `x.mp3`, `exemple.invalid`) ; aucun chemin du banc
  exposé (assertion conservée).

### 4. Vérification bout-en-bout hors banc (réelle, sans session)

`env -i HOME=<banc> XDG_STATE_HOME=<banc> bash islansia.sh debug-report` avec un
rapport N2 semé des cas adverses → exit 0 ; les deux tentatives adverses sortent
`<redacted>` ; zéro occurrence de `hunter2`/`sk-live-99`/`Chanson`/`admin:pw`/
`secret.invalid`/`x.mp3` dans la sortie (grep -c = 0) ; copie
`state/islansia/debug-report.md` 0600 identique au stdout (cmp muet) ; aucune
écriture hors `state` ; compteur « hors liste blanche rédigées : 0 » (8 lignes
d'état toutes autorisées). Banc temporaire sous /tmp, supprimé après vérification.

### 5. Gate complet (2026-11-13, arbre non commité passes 18+…+26)

1. `cargo test --workspace --locked` → **237 verts, 0 échec** (180 core [173 de la
   passe 25 + 7 nouveaux privacy] + 7 bin + 9 cli + 19 launcher + 3 rapport +
   3 recuperation + 8 secours + 8 session).
2. `cargo clippy --workspace --all-targets --locked -- -D warnings` → aucun
   avertissement. 3. `cargo fmt --all -- --check` → clean.
4. `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` →
   14/14. 5. `cargo +stable test --manifest-path crates/islansia-cava/Cargo.toml
   --locked` → 20/20.
6. `shellcheck` ×7 (islansia.sh, session_jetable, session-manuelle,
   test_moteur_titre, test_zones_clic, test_config_bridge, test_cava_tmpfs) +
   `bash -n islansia.sh scripts/*.sh` → clean.
7. `python3 scripts/validate_artifacts.py` → pass (180 risk_ids,
   risk_evidence_linked 11, support_matrix 16 lignes dont 1 partial,
   support_matrix_proof_gated 0) ; `python3 scripts/test_validate_artifacts.py` →
   11/11.
8. `pleamar --check shell/island.plm` → ok (124 properties, 492 instructions,
   104 rules, 60 zones) ; `shell/safe-mode.plm` → ok — binaire épinglé amont
   `Islansia-amont/pleamar/target/release/pleamar` (scènes NON modifiées :
   vérification d'absence de régression).
9. Ciblés CLI : session_tests **8/8**, recuperation **3/3**, rapport **3/3**,
   secours **8/8**.

### 6. Limites honnêtes

- **La liste blanche ne couvre que les JOURNAUX techniques** : les versions et
  capacités restent des champs de structure déclarés (aucune voie libre), mais leur
  défense est la redaction (collecte + export), pas une allowlist de clés.
- **Over-redaction assumée** : une clé sensible au milieu d'une ligne avale toute la
  fin (ex. `unknown option --title: expected value` → `unknown option <redacted>`) ;
  une URL contenant `/home/` dans son chemin devient `<path>`. Choix fail-closed :
  masquer trop reste sûr, masquer trop peu fuit.
- **Jetons opaques sans porte ni indice** (ex. segment aléatoire d'URL
  `https://hôte/hook/abc123def`) restent indétectables génériquement ; les
  `usernames hors $HOME` (`user=travis`) ne sont pas des clés sensibles déclarées.
  Ce sont les limites citées par le conseil qui restent ouvertes.
- **Le JSON de capacités perd son indentation à l'export** (redaction ligne par
  ligne, espaces normalisés) : contenu intact, lisibilité légèrement réduite,
  affirmations du banc (`"compositor": "…"` etc.) inchangées.
- **Les chaînes hors liste blanche ne sont pas plantées mais silencieusement
  rédigées** : le compteur du markdown est la seule trace du volume rédigé (une
  régression d'étiquette côté CLI se verrait par un compteur > 0, pas par une
  erreur) — les 8 étiquettes actuelles restent autorisées et le banc vérifie leur
  sortie mot à mot.
- `media.rs`/`lyrics.rs` restent NON câblés ; bancs de session non relancés
  (interdits) ; île réelle (PID 79388) vérifiée vivante et jamais touchée ; rien
  commité ; feuille de route, Conseil, passes 18-24 et `islansia.sh` non modifiés.

## Passe 27 (2026-11-14) — Feuille de route, action 10 : compléter la CI sur les angles morts

**Action 10 livrée** : « Compléter la CI sur les angles morts. Intégrer
islansia-cava au gate (clippy/fmt/tests), valider dock-maquette.plm et ajouter
les deux harnais cités. **Livrable :** couverture CI du code et scènes
jusque-là exclus. » (Les « deux harnais cités » du tableau Master —
test_moteur_titre.sh — ont été élargis aux quatre harnais runtime nés des
passes 21/23 : test_zones_clic.sh, test_config_bridge.sh, test_cava_tmpfs.sh.)

### 1. Angles morts relevés dans ci.yml de départ (3 jobs)

- **islansia-cava totalement absent** : crate exclue du workspace
  (Cargo.toml racine `exclude`) — `cargo test --workspace` ne la couvre
  JAMAIS ; ni tests, ni clippy, ni fmt en CI (le gate local item 5 tournait
  hors CI).
- **shellcheck/bash -n limités à 2 scripts** (islansia.sh +
  scripts/session_jetable.sh) : session-manuelle.sh et les quatre harnais
  (test_moteur_titre, test_zones_clic, test_config_bridge, test_cava_tmpfs)
  n'étaient jamais analysés.
- **test_validate_artifacts.py absent** : la porte de release (passe 25) était
  exécutée mais pas auto-testée (11/11 locaux uniquement).
- **dock-maquette.plm jamais --check** ; palette.plm (bibliothèque) — un
  --check direct y répond exit 1 « it is not opened, it is imported from a
  scene » (comportement attendu : elle est validée par l'import des scènes).
- **Aucun harnais runtime** en CI.

### 2. ci.yml après la passe — 5 jobs (3 modifiés, 2 ajoutés)

- **core-et-artefacts (modifié)** : `bash -n islansia.sh scripts/*.sh` +
  `shellcheck islansia.sh scripts/*.sh` — le glob couvre exactement les 7
  scripts du gate local (islansia.sh + session_jetable, session-manuelle,
  test_moteur_titre, test_zones_clic, test_config_bridge, test_cava_tmpfs ;
  les .py de scripts/ sont exclus du motif, tout futur .sh sera couvert) ;
  step ajoutée `python3 scripts/test_validate_artifacts.py` APRÈS
  validate_artifacts.py (même job, ordre du gate local item 7 ; unittest
  pur, n'a besoin que de jsonschema déjà installé). fmt / test workspace /
  clippy workspace : déjà présents, inchangés.
- **parametres (inchangé)** : check+test+clippy settings étaient déjà là.
- **islansia-cava (AJOUTÉ)** : dtolnay/rust-toolchain@stable (components
  clippy, rustfmt) puis EXACTEMENT les commandes du gate local :
  `cargo +stable fmt --manifest-path crates/islansia-cava/Cargo.toml -- --check`,
  `cargo +stable test … --locked`, `cargo +stable clippy … --all-targets
  --locked -- -D warnings`. Le `+stable` explicite est REQUIS (mot pour mot
  gate = CI) : rust-toolchain.toml du dépôt épingl 1.65.0 qui refuse
  rust-version = 1.80 du crate — sans le `+`, rustup override du dépôt
  l'emporterait même avec le stable de dtolnay par défaut.
  - **Correction rendue nécessaire** (crates/islansia-cava/src/main.rs, un
    seul hunk) : clippy stable 1.99 refuse `.err().expect(...)` (lint
    `err_expect`, main.rs:624-626, test `spawn_echoue_proprement_si_binaire_absent`)
    → `.expect_err("…")` — équivalent strict ; le test reste vert (20/20, §5).
  - **clippy stable n'était pas installé localement** (angle mort historique
    assumé) : `rustup component add clippy rustfmt --toolchain stable` a été
    exécuté POUR la pré-vérification — fmt et clippy stable verts
    LOCALEMENT AVANT d'ajouter le job (§5), la CI ne découvrira pas le lint.
- **scenes-pleamar (modifié)** : `--check shell/dock-maquette.plm` ajouté
  (scène OUVERTE : passe — pré-vérifié localement, exit 0, 25 properties /
  92 instructions / 8 rules / 4 zones) ; **palette.plm volontairement PAS en
  --check direct** (bibliothèque `library` : exit 1 « it is not opened » —
  comportement ATTENDU, documenté en commentaire dans le yml ; validée par
  transitivité via les imports island.plm:17 et dock-maquette.plm:13) ;
  step ajoutée `upload-artifact` `pleamar-bin` (le binaire du commit épinglé
  versions.lock est publié pour le job harnais ; retention-days 1,
  if-no-files-found: error).
- **harnais-pleamar (AJOUTÉ, `needs: scenes-pleamar`)** : download-artifact
  `pleamar-bin` + `--version` (la chaîne build→publish→download du pin est
  ainsi exercée à chaque run) ; libs runtime libxkbcommon0 + libpam0g et
  **dbus-x11** (dbus-run-session : paquet dbus-daemon sur noble 24.04, dont
  dbus-x11 dépend — filelist packages.ubuntu.com) ; env `RUSTUP_TOOLCHAIN:
  stable` (override du rust-toolchain.toml 1.65.0 pour que le harnais
  test_cava_tmpfs puisse compiler le pont, rust-version 1.80) ; puis test du
  socket Wayland :
  - **sans socket Wayland (CI hébergée)** → SKIP DOCUMENTÉ : annotation
    `::warning::` visible sur le run + résumé `GITHUB_STEP_SUMMARY` qui liste
    l'activation future, exit 0. Ni allow-fail qui rougirait à chaque run,
    ni vert silencieux : le skip est annoncé et compté.
  - **avec socket Wayland (runner self-hosted GPU branché à KWin)** → les
    QUATRE harnais via `dbus-run-session -- bash scripts/test_…sh`
    (test_config_bridge, test_cava_tmpfs — qui compile islansia-cava au
    besoin —, test_moteur_titre, test_zones_clic) sans AUCUNE modification
    de la CI : la présence du socket est le seul changeur ;
    ISLANSIA_TEST_SCREEN doit alors être définie au nom de la sortie.

### 3. Pourquoi skip documenté plutôt qu'exécution prétendue

weston headless est INUTILISABLE pour pleamar (pas de zwlr_layer_shell —
mesure passe 18) ; le seul banc exécutable du projet est
scripts/session_jetable.sh sur KWin virtuel + GPU (TODO #5, explicitement
hors CI). Un job qui prétendrait exécuter les harnais serait rouge à chaque
run (allow-fail bruit) ou vert mensonger. Le skip est honnête parce qu'il
est : **visible** (::warning::), **documenté** (résumé de run avec les
commandes d'activation), **auto-activant** (zéro diff le jour où un runner
KWin est branché). En CI hébergée le job ne tourne PAS les harnais — il
prouve le mécanisme de livraison du binaire épinglé et rien de plus.

### 4. Ce qui reste hors CI (littéral)

- Les quatre harnais runtime (test_moteur_titre, test_zones_clic,
  test_config_bridge, test_cava_tmpfs) : exigent un compositeur layer-shell
  réel — banc KWin virtuel + GPU, TODO #5 (dans le job harnais-pleamar, ils
  ne s'exécutent que sur un socket Wayland réel).
- Le banc de session jetable lui-même (KWin+GPU) — hors CI par décision
  projet (TODO #5).
- palette.plm en --check direct : impossible par nature (bibliothèque) ;
  couverture par transitivité des imports (island.plm, dock-maquette.plm).

### 5. Gate complet (2026-11-14, arbre non commité passes 18+…+27)

1. `cargo test --workspace --locked` → **237 verts, 0 échec** (180 core +
   7 bin + 9 cli + 19 launcher + 3 rapport + 3 recuperation + 8 secours +
   8 session). 2. `clippy --workspace --all-targets --locked -D warnings`
   → aucun avertissement ; `clippy` settings → aucun. 3. `fmt --all
   -- --check` → clean. 4. settings → **14/14**. 5. cava `+stable` →
   **20/20** ; **nouveaux** : `+stable fmt --check` et `+stable clippy
   --all-targets -D warnings` sur islansia-cava → verts (après le hunk
   `expect_err`, §2).
6. `shellcheck` ×7 (glob `islansia.sh scripts/*.sh` = les 7 scripts du
   gate) + `bash -n` → clean. 7. `validate_artifacts.py` → pass (180
   risk_ids, risk_evidence_linked 11, support_matrix 16 lignes dont
   1 partial, support_matrix_proof_gated 0) ; `test_validate_artifacts.py`
   → **11/11**. 8. `pleamar --check` island.plm (124 properties, 492
   instructions, 104 rules, 60 zones) + safe-mode.plm → ok ;
   **dock-maquette.plm → ok** (25 properties, 92 instructions, 8 rules,
   4 zones) — binaire épinglé amont. 9. Ciblés CLI : session_tests **8/8**,
   recuperation **3/3**, rapport **3/3**, secours **8/8**.

### 6. Vérification de la CI elle-même

- Statique : `yaml.safe_load` (PyYAML) → 5 jobs valides (core-et-artefacts
  10 steps, parametres 7, islansia-cava 5, scenes-pleamar 6,
  harnais-pleamar 5, needs correct).
- Chaque commande de job exécutée localement dans sa forme exacte du yml :
  glob shellcheck ×7, test_validate_artifacts.py, cava fmt/test/clippy
  stable, dock-maquette --check — tous verts (§5).
- **La CI n'a PAS été exécutée** (aucun runner GitHub local, `act`
  indisponible) : les comportements d'actions (upload/download-artifact,
  ::warning::, GITHUB_STEP_SUMMARY, apt sur runner) reposent sur la
  documentation GitHub Actions ; les commandes elles-mêmes sont toutes
  prouvées localement.

### 7. Limites honnêtes

- `dbus-run-session` noble 24.04 : source filelist packages.ubuntu.com
  (paquet dbus-daemon, dépendance de dbus-x11) — pas exécuté sur runner.
- clippy stable a été installé localement POUR cette passe
  (`rustup component add`) : avant elle, le crate n'était jamais clippé —
  l'angle mort était réel et non détectable localement jusqu'ici.
- Le job harnais-pleamar ne prouve rien sur le COMPORTEMENT runtime en CI
  hébergée (skip) : les quatre harnais restent exécutés localement
  uniquement (§6 gate passe 26) jusqu'à un runner layer-shell.
- Feuille de route, section « 🏛️ Avis », passes 18-26, scènes et
  comportement local : non modifiés (ci.yml, 2 docs, 1 hunk lint cava
  seulement). Île réelle (PID 79388) vérifiée vivante et jamais touchée ;
  rien commité.

## Passe 29 (2026-11-14) — Feuille de route, action 12 : hygiène Luau — pcall sur chaque sys.call, retrait des logs « island dbg »

**Mandat** : « Appliquer l'hygiène Luau immédiate. Mettre pcall autour des sys.call et
retirer les logs island dbg. » Discipline île réelle respectée : sonde /tmp D'ABORD
(runtime prouvé sain), SEULEMENT ENSUITE le même diff au dépôt, vérification lecture
seule de l'île réelle après hot-reload. Rien commité, île jamais relancée.

**Inventaire exhaustif des sys.call de shell/island.luau — AVANT → APRÈS**
(grep exhaustif : 6 occurrences, toutes dans des handlers d'événement, aucune dans
un timer) :

| # | Avant (ligne) | Après (ligne) | Appel | Handler | Avant → Après |
|---|---|---|---|---|---|
| 1 | 478 | 496 | `sys.call("media.previous")` | `on("media_cmd")` | non protégé → `safe_call("media.previous")` |
| 2 | 480 | 498 | `sys.call("media.toggle")` | `on("media_cmd")` | non protégé → `safe_call("media.toggle")` |
| 3 | 482 | 500 | `sys.call("media.next")` | `on("media_cmd")` | non protégé → `safe_call("media.next")` |
| 4 | 496 | 514 | `sys.call("media.seek", target)` | `on("seek_to")` | non protégé → `safe_call("media.seek", target)` — le `reanchor(target)` AVANT l'appel est inchangé : la barre ne recule pas même si le seek échoue |
| 5 | 521 | 539 | `sys.call("notifications.dismiss", n.id)` | `on("dismiss_row")` | non protégé → `safe_call("notifications.dismiss", n.id)` |
| 6 | 527 | 544 | `sys.call("notifications.clear")` | `on("clear_notes")` | pcall inline + 2 logs dbg → `safe_call("notifications.clear")` |

Mécanisme : un helper local `safe_call(...)` (island.luau:480-488,
`pcall(sys.call, ...)`) ; en échec il journalise UNE ligne technique —
`island: <commande> ignoré (service indisponible)` — le NOM de commande seul,
jamais un argument ni l'erreur brute (§20.1 r.8), et l'île survit. Le contrat
existant reste intact : dédup du restart titre, compteur notes, dédup dismiss par
valeur, ancre de progression, normalisation `motion.reduced` bool|0/1 (passe 21 —
la garde pcall ne la touche pas ; `apply_config` ne fait AUCUN sys.call ;
`sys.ask("files.read", …)` est un sys.ask, hors périmètre du mandat).

**Logs retirés** (grep « island dbg » : 2 occurrences dans island.luau, 0 dans
scripts/ avant retrait — aucune dépendance de harnais) :
- island.luau:526 `log("island dbg: clear recu")` — supprimé ;
- island.luau:528 `log("island dbg: clear pcall ok=", ok, "err=", err)` — supprimé.
Le seul log d'état attendu par les bancs, « island expanded: true »
(island.luau:225, session_jetable.sh A1f), est conservé.

**Preuves de sonde** (scène COPIÉE et RENOMMÉE `sonde_hygiene_before` /
`sonde_hygiene_after` sous /tmp, bus D-Bus PRIVÉ sans AUCUN lecteur MPRIS,
XDG_DATA_HOME isolé, `--screen HDMI-A-2`, commandes `--say` quotées —
lib.rs:117 : chaque argument après la scène est une COMMANDE distincte, la
première version unquoted de la sonde a perdu les mots de ses commandes,
corrigé) :
- AVANT (logique non protégée, dépôt d'avant passe) : `--say "emit media_cmd 1"`
  (= media.toggle sans lecteur ; mpris.rs:256 « there is no player open » →
  erreur levée logic_luau.rs:1277) → ligne BRUTE dans le journal
  `logic  · runtime error: there is no player open` ; les 2 logs « island dbg »
  présents au clear_notes ; les handlers RESTENT enregistrés après l'échec
  (mode_step −1 : mode 0→3 ; 2 press hit_haut : expanded true→false) —
  logic_luau.rs:1384-1392 (call_handler) attrape l'erreur de handler, l'imprime
  et aborte le RESTE du handler : l'île ne meurt pas d'un appel en échec DANS un
  handler, mais l'erreur est incontrôlée et le reste du handler est perdu.
- APRÈS (logique pcall-ifiée, copie /tmp identique au diff reçu par le dépôt) :
  même échec réel → AUCUNE erreur brute, EXACTEMENT 1 ligne technique
  `luau   · island: media.toggle ignoré (service indisponible)` pour 1 échec ;
  18 handlers, 2 timers enregistrés ; handlers vivants après l'échec
  (mode 0→3, expanded true→false) ; clear_notes sur le hub privé (watcher actif)
  → succès SILENCIEUX (0 log dbg, 0 erreur) ; bilan : aucune erreur runtime sur
  toute la session ; démarrage sain (`logic · … running in 4.6 ms · 18 handlers,
  2 timers`, aucune erreur au boot).

**Île réelle** (PID 79388, cwd = dépôt shell/, jamais relancée) : elle a absorbé
le hot-reload d'island.luau (inhérent à l'édition de shell/, constat passe 21) ;
vérifications en LECTURE SEULE après l'édition puis après le gate : mode=1,
expanded=false, cfg_op_resting=50, cfg_op_active=80, motion.reduced=0,
spectrum_on=1 — toutes correctes, processus inchangé (uptime > 6 h 45).

**Harnais après application au dépôt** (ils copient le island.luau du dépôt) :
`scripts/test_config_bridge.sh` **16/16**, `scripts/test_moteur_titre.sh`
**14/14**, `scripts/test_zones_clic.sh` **3/3**.

**Gate** (exact, 2026-11-14, arbre non commité passes 18-29) :
1. `cargo test --workspace --locked` → **237 verts, 0 échec** (7 bin + 9 cli +
   19 launcher + 3 rapport + 3 recuperation + 8 secours + 8 session + 180 core).
2. `cargo clippy --workspace --all-targets --locked -- -D warnings` → **0
   avertissement** ; idem settings.
3. `cargo fmt --all -- --check` → **clean**.
4. `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` → **14 verts**.
5. `cargo +stable test --manifest-path crates/islansia-cava/Cargo.toml --locked` → **20 verts**.
6. `shellcheck islansia.sh scripts/*.sh` (7 scripts) + `bash -n` → **clean**.
7. `python3 scripts/validate_artifacts.py` → **pass** (180 risk_ids,
   risk_evidence_linked 11, matrice 16 lignes dont 1 partial) ;
   `scripts/test_validate_artifacts.py` → **11/11 OK**.
8. pleamar épinglé `--check shell/island.plm` (ok · 124 properties, 492
   instructions, 104 rules, 60 zones) + `shell/safe-mode.plm` (ok).
9. `cargo test -p islansia-cli --locked` ciblé : session_tests **8/8**,
   recuperation **3/3**, rapport **3/3**, secours **8/8**.

**Limites honnêtes** :
- L'échec RÉEL de la sonde porte sur `media.toggle` (bus privé sans lecteur) ;
  `notifications.dismiss` n'a PAS été rejoué en échec réel (il faudrait un id
  vivant puis sa disparition — non automatisable sans injecter du D-Bus dans le
  bus privé de la sonde). La protection est le MÊME helper pour les 6 sites, et
  le chemin de SUCCÈS de la famille notifications est prouvé via
  notifications.clear sur le hub privé de la sonde.
- `spawn(...)` (settings_launch, monitor kdeconnect) et `sys.ask("files.read")`
  restent HORS périmètre du mandat (pas des sys.call) : spawn retourne un bool
  déjà testé aux deux sites, sys.ask répond avec une garde de type
  (apply_colors / apply_config). Un futur sys.call ajouté (notamment dans un
  timer) devra passer par safe_call.
- La ligne technique ne distingue pas la cause (service absent vs permission
  refusée) : une ligne, un nom de commande — le détail reste dans le journal du
  runtime, jamais dans nos logs.
- La sonde after a tourné sur la copie /tmp du diff, PUIS le dépôt a reçu le
  MÊME diff (sha256 island.luau.mod == shell/island.luau vérifié) ; les harnais
  ont ensuite rejoué le comportement depuis les fichiers du dépôt.

---

# Passe 30 (2026-11-14) — Feuille de route, action 13 : le mode Appel commandé par les signaux KDE Connect RÉELS

**Mandat** (action 13 exacte) : « Remplacer le timer fixe du mode Appel par les signaux
KDE Connect réels. Utiliser les signaux d'appel décroché/raccroché plutôt qu'une minuterie
fixe de quatre minutes. Livrable : entrée et fin de mode appel commandées par l'état/signal
réel. » Discipline île réelle respectée : sonde /tmp D'ABORD (T0-T6 verts, runtime sain),
SEULEMENT ENSUITE le même diff au dépôt (`diff -q` sonde↔dépôt island.luau : identiques ;
island.plm ne diffère que du renommage de scène et de l'événement de sonde), île réelle
vérifiée en LECTURE SEULE, jamais relancée. Rien commité. **Fichiers de code touchés** :
`shell/island.luau` (bloc mode appel reworké + handler mode_step), `shell/island.plm`
(texte « retour auto 4 min ») ; docs : ce rapport + PROJECT_CONTEXT.md (condensé + table).

## 1. Introspection RÉELLE (lecture seule, bus réel, verbatim)

**Machine** : kdeconnectd 26.08.1-1.fc44 (`rpm -q kdeconnectd`), nom `org.kde.kdeconnect`
possédé par PID 2651 (`busctl --user list`). UN appareil appairé dans l'arbre
(`busctl --user tree org.kde.kdeconnect`) : `/modules/kdeconnect/devices/0aa5…cf0a`
(id haché, redacté ici). **L'appareil est HORS LIGNE au jour de la passe.**

**`gdbus introspect --session --dest org.kde.kdeconnect --object-path /modules/kdeconnect/devices/<device-id>`** (extrait verbatim) :

```
node /modules/kdeconnect/devices/<device-id> {
  interface org.kde.kdeconnect.device {
    methods:
      requestPairing(); unpair(); reloadPlugins(); acceptPairing(); cancelPairing();
      pluginIconName(in  s pluginName, out s arg_0); verificationKey(out s arg_0);
      encryptionInfo(out s arg_0); pairStateAsInt(out i arg_0); isPaired(out b arg_0);
      isPairRequested(out b arg_0); isPairRequestedByPeer(out b arg_0);
      loadedPlugins(out as arg_0); hasPlugin(in  s name, out b arg_0);
      pluginsConfigFile(out s arg_0); setPluginEnabled(in  s pluginName, in  b enabled);
      isPluginEnabled(in  s pluginName, out b arg_0);
    signals:
      pluginsChanged(); linksChanged(); reachableChanged(b reachable);
      pairStateChanged(i pairState); pairingFailed(s error); nameChanged(s name);
      typeChanged(s type); statusIconNameChanged();
    properties:
      readonly s type = 'phone';
      readonly s name = 'POCO X7 Pro';
      readonly s iconName = 'smartphonedisconnected';
      readonly s verificationKey = '5BD7C319';
      readonly s statusIconName = 'smartphonetrusted';
      readonly b isReachable = false;
      readonly as reachableAddresses = [];
      readonly as activeProviderNames = [];
      readonly b isPaired = true;
      readonly b isPairRequested = false;
      readonly b isPairRequestedByPeer = false;
      readonly i pairState = 3;
      readonly as supportedPlugins = ['kdeconnect_sms', 'kdeconnect_clipboard', …,
        'kdeconnect_telephony', …, 'kdeconnect_mmtelephony', 'kdeconnect_runcommand',
        'kdeconnect_notifications'];
  };
  interface org.freedesktop.DBus.Properties { Get/Set/GetAll + PropertiesChanged };
  interface org.freedesktop.DBus.Introspectable { Introspect(out s xml_data); };
  interface org.freedesktop.DBus.Peer { Ping(); GetMachineId(out s machine_uuid); };
};
```
(Vie privée : le nom du téléphone et la clé de vérification sont reproduits ici comme
preuve d'introspection de CETTE passe uniquement ; aucun code du dépôt n'y touche —
island.luau n'extrait jamais une propriété, seulement les lignes du monitor.)

**`gdbus introspect … --object-path /modules/kdeconnect`** (signaux du daemon, verbatim) :
`deviceAdded(s id)`, `deviceRemoved(s id)`, `deviceVisibilityChanged(s id, b isVisible)`,
`deviceListChanged()`, `announcedNameChanged(s announcedName)`, `pairingRequestsChanged()`,
`linkProvidersChanged(as)`, `customDevicesChanged(as)` — aucun signal d'appel au niveau
du daemon.

**Sous-objet telephony : N'EXISTE PAS aujourd'hui** —
`gdbus introspect … --object-path /modules/kdeconnect/devices/<id>/telephony` →
`Erreur : GDBus.Error:org.freedesktop.DBus.Error.UnknownObject: No such object path`.
Explication prouvée par la source : le sous-objet est créé par le plugin telephony quand
il est CHARGÉ, c.-à-d. quand l'appareil est joignable (hors ligne du jour = plugins
déchargés). Le chemin documenté passe 15 est donc correct pour un appareil joignable, et
l'écoute SANS `--object-path` (exact-match, passe 15) reste la bonne.

## 2. L'API réelle tranchée par la source v26.08.1 + le binaire installé

- `plugins/telephony/telephonyplugin.h` (v26.08.1, invent.kde.org) — verbatim :
  `Q_CLASSINFO("D-Bus Interface", "org.kde.kdeconnect.device.telephony")` et
  `Q_SCRIPTABLE void callReceived(const QString &event, const QString &number, const QString contactName);`
- `plugins/telephony/telephonyplugin.cpp` (v26.08.1) — verbatim du cheminement :
  « talking » → fermeture de la notification puis `return;` (sortie AVANT le Q_EMIT) ;
  « ringing » → `type = "callReceived"` ; « missedCall » → `type = "missedCall"` ;
  puis `Q_EMIT callReceived(type, phoneNumber, contactName);` — **UN SEUL signal**, émis
  SEULEMENT pour ringing et missedCall. `dbusPath()` =
  `"/modules/kdeconnect/devices/%1/telephony"`.
- Binaire installé : `strings /usr/lib64/qt6/plugins/kdeconnect/kdeconnect_telephony.so`
  → `callReceived`, `missedCall`, `org.kde.kdeconnect.device.telephony` (l'installé
  correspond à la source). `kdeconnect_mmtelephony.so` (2ᵉ plugin « supportedPlugins »)
  n'émet AUCUN signal D-Bus (pas de `callReceived` dans ses chaînes ; il gère le « mute »
  et l'envoi de paquets pour un modem PC — aucun modem ici).
- **Conséquence API** : il n'existe ni signal de décroché ni signal de fin d'appel ; le
  raccroché d'un appel RÉPONDU arrive comme paquet `isCancel` → fermeture de la
  notification, aucun signal D-Bus. Le « timer fixe remplacé par les signaux réels » ne
  peut donc être tenu QUE partiellement — voir la route signée §3.

## 3. Design signé (route minuterie/polling)

- **Entrée du mode appel** : signal RÉEL `org.kde.kdeconnect.device.telephony.callReceived`
  avec 1er argument `'callReceived'` (sonnerie) — parser inchangé mécaniquement mais
  désormais VALIDÉ contre la ligne monitor réelle (§5 T3).
- **Fin réelle** : le MÊME signal avec 1er argument `'missedCall'` (appel manqué = fin
  réelle d'un appel non répondu) → sortie immédiate du mode appel, minuterie annulée.
  C'est la fin d'appel PAR SIGNAL RÉEL qui existe dans l'API.
- **Fin par raccroché (appel répondu)** : AUCUN signal D-Bus (source §2). Routes écartées :
  (a) **POLLING** — IMPOSSIBLE deux fois : aucune propriété d'état d'appel n'existe sur
  l'objet device (12 propriétés, toutes d'appairage/présence — introspection §1) et le
  Luau sandboxé n'a pas de `gdbus call` direct (permission `run: "gdbus monitor"` seule,
  10-luau-logic.md:34-40) ; la Phase 3 n°17 (« le sondage comme garde si nécessaire »)
  est donc INAPPLICABLE ici — il n'y a RIEN à interroger, jamais de faux succès ;
  (b) **NOTIFICATIONS** — rejeté : le titre/contenu des notifications KDE Connect
  contient le nom du contact (§20.1 r.8 interdit de le lire) et la corrélation
  « notification fermée = appel fini » est fragile (mute, dismiss manuel).
- **REPLI SIGNÉ** : minuterie de garde **4 min conservée**, mais (1) **ANNONCÉE dans
  l'UI** — nouveau texte mode 3 « retour auto 4 min » (island.plm, `show: mode == 3 and
  call_active`, 0.45 % sous le libellé d'état, dans les bornes `avail_w(y)`), jamais
  silencieuse ; (2) annulée par tout signal réel ultérieur (`missedCall`) et ré-armée à
  chaque nouvelle sonnerie ; (3) PAS de prolongement conditionnel : aucun signal de
  décroché n'existe pour savoir que l'appel continue — annoncé honnêtement ici même.
- **Écrasement corrigé** (constat du conseil, island.luau) : `call_ended` ne restaure le
  mode d'AVANT l'appel que si l'utilisateur n'a PAS changé de mode pendant l'appel —
  `on("mode_step")` pose `call_user_touched = true` quand `fact.call_active == true`
  (variable déclarée AVANT le handler mode_step : pas de hoisting Luau) ; le choix de
  l'utilisateur prime, jamais réécrit. Bonus robustesse : un `missedCall` isolé (sans
  sonnerie préalable) ne réécrit PLUS le mode (garde `fact.call_active == true` dans
  `call_ended`) — l'ancien code posait `fact.mode = call_last_mode or 0` à tout
  missedCall même sans appel.
- **Route de sonde documentée** : `on("call_signal", route_call_signal)` — route unique
  de l'événement sémantique, appelée par le callback du monitor (flux réel) ET par
  `--say "emit call_signal 0|1"` (le payload de `--say emit` est un NOMBRE — pin
  lib.rs:469 `ExternalSignal(…, Option<f32>)`, scene.rs:2333 ; les chaînes ne passent
  pas : 0 = sonnerie, 1 = manqué). `event call_signal ->` n'existe QUE dans la copie
  sonde (/tmp) — le dépôt n'ajoute pas d'événement fantôme.

## 4. Vie privée (§20.1 r.8) — vérifiée ligne par ligne

- Le parsing ne lit QUE le nom de membre (`telephony.callReceived`) puis le 1er argument
  (`'callReceived'`/`'missedCall'`) : le numéro (2ᵉ arg) et le nom du contact (3ᵉ arg)
  ne sont JAMAIS extraits en variable, stockés ni journalisés ; la ligne D-Bus transite
  uniquement par le paramètre du callback (imposé par `spawn`) et meurt avec lui.
- Aucun `log` ne reçoit la ligne ni un fragment d'argument (grep du bloc : 2 `log`
  uniquement — spawn refusé, monitor arrêté ; aucun contenu).
- La sonde fake-daemon n'imprime que l'événement (`EMIT callReceived ('callReceived',
  <number>, <name>)`) — même les arguments FACTICES ne sont pas journalisés.

## 5. Preuves de sonde (/tmp/sonde_appel30, bus D-Bus PRIVÉ, scène renommée, XDG_DATA_HOME isolé, --screen HDMI-A-2)

Faux daemon = programme C/GIO compilé (`fake_daemon.c`) : possède `org.kde.kdeconnect`
sur le bus privé, exporte `/modules/kdeconnect/devices/sonde/telephony` avec l'interface
`org.kde.kdeconnect.device.telephony` et SON signal `callReceived(s,s,s)` (introspecté
verbatim — même forme que l'API réelle), émet sur fichier de contrôle.

| # | Test | Résultat |
|---|------|----------|
| T0 | boot sonde | `logic · sonde_appel.luau running in 5.0 ms · 19 handlers, 2 timers` ; `commands: islansia-settings, gdbus monitor` ; **0** `runtime error`/`attempt to index` sur toute la session |
| T1 | écrasement corrigé | pré-appel mode 1 → sonnerie `emit call_signal 0` : `mode=3 active=true ringing=true` → molette utilisateur `emit mode_step 1` : `mode=0` → miss `emit call_signal 1` : **`mode=0` CONSERVÉ** (l'ancien code aurait restauré 1), `active=false` |
| T2 | restauration sans toucher | sonnerie : `mode=3` (saved 0) → miss : **`mode=0` restauré** (le mode était 3 pendant l'appel) |
| T6 | missed isolé (garde) | mode posé à 2, `emit call_signal 1` sans appel : **`mode=2 active=false ringing=false` INCHANGÉ** (l'ancien code aurait remis mode=0) |
| T3 | **chaîne RÉELLE** : fake daemon (propriétaire du nom) → `spawn gdbus monitor` de la sonde → parser → handlers | `echo ring` → **`mode=3 active=true ringing=true`** ; `echo miss` → **`mode=2` restauré**. Lignes monitor capturées verbatim (monitor filtré indépendant, même commande que le spawn de l'île) : `/modules/kdeconnect/devices/sonde/telephony: org.kde.kdeconnect.device.telephony.callReceived ('callReceived', '0600000000', 'Nom Prive Ne Jamais Journaliser')` puis `…callReceived ('missedCall', '0600000000', …)` — le parser (`telephony.callReceived` + `('callReceived'`/`('missedCall'`) match EXACTEMENT cette forme |
| T4 | filtre `--dest` (A/B du MÊME signal) | `gdbus emit` du même path/interface/signal/args par un émetteur NON-propriétaire → île **INCHANGÉE** (T3 prouve que le même signal venant du PROPRIÉTAIRE déclenche) — le filtre émetteur du match rule `--dest` est prouvé par contraste |
| T5 | introspection du faux daemon | `node /modules/kdeconnect/devices/sonde/telephony { interface org.kde.kdeconnect.device.telephony { signals: callReceived(s event, s number, s contactName); }; }` (verbatim) |

**Ce que la sonde PROUVE** : logique de modes (T1/T2/T6), chaîne spawn gdbus monitor →
match `--dest` → ligne au format réel → parser → call_ringing/call_ended (T3/T4),
introspection d'une interface conforme (T5). **Ce qu'elle ne prouve PAS** : le flux D-Bus
d'un VRAI appel (paquets envoyés par le vrai téléphone) — jamais rejoué depuis la passe
15, l'appareil étant hors ligne ; le format de ligne réel côté kdeconnectd reste inféré
de la source v26.08.1 + du binaire installé (le plugin émet via QtDBus avec l'interface
Q_CLASSINFO déclarée) — re-test manuel restant : appeler le téléphone appairé et observer
le mode 3.

## 6. Pièges outillés nouveaux

1. **`gdbus monitor` sans `--dest` est REFUSÉ** (« Erreur : la destination n'est pas
   précisée ») — impossible de capturer « tous les signaux » avec gdbus ; l'A/B T3/T4
   suffit pour prouver le filtre.
2. **Harnais SANS `dbus-run-session` = bus RÉEL** (leçon re-prouvée à mes dépens) : deux
   premiers runs de la sonde ont tourné sur le bus RÉEL — le faux daemon ne pouvait pas
   posséder `org.kde.kdeconnect` (le vrai kdeconnectd le détient → « nom perdu »), et la
   sonde a pu prendre le nom des notifications de l'utilisateur pendant ~30 s par run
   (aucun contenu lu, stocké ou journalisé ; nom rendu à la mort du processus). Corrigé
   (dbus-run-session dans la sonde) et consigné comme piège.
3. **Le fichier de service système `/usr/share/dbus-1/services/org.kde.kdeconnect.service`**
   (`Exec=/usr/bin/kdeconnectd`) est lu AUSSI par un bus privé : un match rule sur ce nom
   peut déclencher l'ACTIVATION d'un vrai kdeconnectd sur le bus privé — le faux daemon
   doit s'emparer du nom AVANT le spawn de pleamar (race apprise : acquisition × activation).
4. **Payload de `--say emit` = NOMBRE SEUL** (`ExternalSignal(…, Option<f32>)`,
   lib.rs:469/scene.rs:2333) : un événement de test ne peut pas transporter une chaîne —
   d'où la convention 0/1 de `call_signal`.
5. **Pas de hoisting Luau (rappel appliqué)** : `call_user_touched` est déclarée AVANT le
   handler `mode_step` qui la pose, le bloc mode appel restant plus bas dans le fichier.

## 7. Gate (exact, 2026-11-14, arbre non commité passes 18-30)

1. `cargo test --workspace --locked` → **237 verts, 0 échec** (7 bin + 9 cli +
   19 launcher + 3 rapport + 3 recuperation + 8 secours + 8 session + 180 core).
2. `cargo clippy --workspace --all-targets --locked -- -D warnings` → **0 avertissement** ;
   idem settings.
3. `cargo fmt --all -- --check` → **clean**.
4. `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` → **14 verts**.
5. `cargo +stable test --manifest-path crates/islansia-cava/Cargo.toml --locked` → **20 verts**.
6. `shellcheck islansia.sh scripts/*.sh` (7 scripts) + `bash -n` → **clean**.
7. `python3 scripts/validate_artifacts.py` → **pass** (180 risk_ids,
   risk_evidence_linked 11, matrice 16 lignes dont 1 partial) ;
   `scripts/test_validate_artifacts.py` → **11/11 OK**.
8. pleamar épinglé `--check shell/island.plm` (ok · 124 properties, **496 instructions**
   — +4 pour le texte « retour auto 4 min », 104 rules, 60 zones) +
   `shell/safe-mode.plm` (ok · 11 instructions, 3 rules).
9. Harnais après application au dépôt : `scripts/test_config_bridge.sh` **TOUT PASSE
   (16/16)**, `scripts/test_moteur_titre.sh` **TOUT PASSE (14/14)**,
   `scripts/test_zones_clic.sh` **3/3**.
10. **Île réelle (PID 79388) jamais relancée** : lecture seule après application —
    `get mode` → 1, `get call_active` → false, `get call_ringing` → false,
    `get expanded` → false, `get spectrum_on` → 1 (processus inchangé, hot-reload
    absorbé, aucune erreur visible).

## 8. Limites honnêtes

- Le VRAI appel téléphonique reste NON rejoué (appareil hors ligne) : l'API est prouvée
  par introspection + source v26.08.1 + binaire installé + sonde de format, pas par un
  appel réel. Test manuel restant inchangé depuis la passe 15 : appeler le téléphone
  appairé, observer mode 3 + « retour auto 4 min », observer la sortie au missedCall.
- La minuterie 4 min reste le repli pour le cas « appel répondu » — elle fait sortir
  l'île pendant un appel plus long (constat du conseil inchangé) : SANS signal de
  décroché, aucun mécanisme ne peut faire mieux depuis le Luau ; prolongement
  conditionnel impossible, annoncé dans l'UI et ici.
- « talking » : l'île affiche « Appel entrant » pendant tout l'état actif (pas de signal
  pour distinguer sonnerie/communication) — l'ancienne branche « Appel en cours »
  (`call_active and not call_ringing`) reste inatteignable dans le flux réel, conservée
  comme intent documentaire.
- L'activation D-Bus du vrai kdeconnectd sur un bus privé (piège §6.3) peut faire
  apparaître des kdeconnectd supplémentaires dans un banc mal isolé — jamais observé ici
  (comptage kd stable pendant les sondes), mais c'est un risque de banc, pas de l'île.
- 28 processus `kdeconnectd` préexistaient sur la machine au début de la passe (relevé
pgrep) — non touchés, hors périmètre ; le propriétaire du nom est PID 2651.

---

# Passe 31 (2026-11-14) — Feuille de route, action 14 : purge et réconciliation de PROJECT_CONTEXT.md

**Périmètre** : documents SEULEMENT (PROJECT_CONTEXT.md + ce rapport). Aucun fichier de code touché — les corrections sont des réécritures EN PLACE de phrases périmées, chacune re-vérifiée dans le code avant écriture.

## 1. Résidus corrigés (avant → après, preuve code)

| # | Avant (grep) | Après | Preuve code qui justifie |
|---|---|---|---|
| 1 | l.6 « NOT an MMO voxel game — that's the spec » | Description positive du shell réel (île + superviseur + rollback + settings + pont CAVA) | ls crates/ ; islansia.sh ; le produit décrit aux passes 18-30 |
| 2 | l.19 « crates/islansia-cli/main.rs » | « crates/islansia-cli/src/main.rs (+ supervise.rs, debug_report.rs) » | `ls crates/islansia-cli/src/` → main.rs, debug_report.rs, supervise.rs |
| 3 | l.29 « docs/user/spec.md — original spec » | ligne supprimée | `ls docs/user/` → inexistant ; docs/spec/architecture-pleamar.md déjà citée ligne suivante |
| 4 | l.118 « Audio MP3 + sprite rendering… not the spec's game » | supprimé de Current State (remplacé par l'état réel des passes 18-30) | aucune chaîne sprite dans crates/ ou shell/ |
| 5 | l.122 « This project has NO sprite/animation/frame-position code » | « pas de code sprite ; moteur titre = animation de TEXTE (passe 14/29) » | shell/island.plm texte media.title + title_phase (island.luau) |
| 6 | l.22 fiche island.plm : « condition EN CLAIR dans le `while` » | « 5 tranches `zone path` (passe 16) » + `press right hit_haut` island.plm:552 | grep island.plm : hit_haut/hit_milieu_1..3/hit_bas ; `on press right hit_haut` l.552 ; plus aucun `while` de clic |
| 7 | l.17 cava_bridge.rs « pont CAVA→Color Engine » | « module bibliothèque testé, PAS le pont de production (islansia-cava/main.rs) » | cava_bridge.rs:192 start_bridge→ColorBuffer ; production = islansia-cava (exit 5, passe 22) |
| 8 | l.161 bc « watchdog backoff » (outils runtime) | ligne bc supprimée | passe 19 : watchdog_loop/bc supprimés ; grep islansia.sh : plus aucun usage |
| 9 | l.162 weston « alternative for visible window testing » | « INUTILISABLE pour pleamar (sans layer-shell, mesure passe 18) » | passe 18 wayland.rs:1591 ; grep scripts/ : aucun usage |

## 2. Compteurs réconciliés (avant → après)

- Current State « 216 #[test] : 193 workspace (153 core…, 4 session) + 14 settings + 9 cava » → **237 workspace (180 core + 7 bin + 9 cli + 19 launcher + 3 rapport + 3 recuperation + 8 secours + 8 session) + 14 settings + 20 cava, daté passe 30**.
- Bench « 90 ok, 9 info, 1 ECHEC = C4 (passe 10) » → « dernier banc VÉRIFIÉ passe 17 : 91 ok / 9 info / 0 échec » (passes 18-30 : bancs interdits, arbre non commité).
- Fiches historiques DATÉES conservées telles quelles : jalon 2026-11-10 « 205 tests », Validations 2026-11-11 « 12 tests », passe 10/11 « 216 », Metrics « last verified 2026-11-12 — passe 17 : 193+14+9 ». Aucune phrase sans date ne prétend plus décrire l'état ACTUEL avec un compteur périmé.
- **Gate re-mesuré par exécution le 2026-11-14** (règle : jamais de compteur de mémoire) : `cargo test --workspace --locked` → 237 verts ; settings → 14 verts ; `cargo +stable test` cava → 20 verts ; 0 échec. Conforme aux gates passe 29/30.

## 3. Preuves grep AVANT → APRÈS (PROJECT_CONTEXT.md)

- `docs/user/spec.md` en RÉFÉRENCE VIVE (hors citations) : 1 (l.29) → **0** ; grep brut aujourd'hui = 7 lignes : 5 citations du conseil 🏛️ (l.1006/1031/1337/1677/1694, qui dénonçaient ce résidu) + 2 lignes de documentation de CETTE passe (table d'exécution + Passe 31).
- `crates/islansia-cli/main.rs` sans src/ en référence vive : 1 (l.19) → **0** ; grep brut = 2 (citation du conseil l.1337, qui notait déjà le vrai chemin, + doc Passe 31).
- « NOT an MMO » en phrase d'assertion du doc : 1 (l.6) → **0** ; grep brut 6 → 6 (5 citations du conseil 🏛️, intouchées + 1 doc Passe 31).
- « 216 » hors conseil : 4 → **3** (l.196 Metrics datée « last verified 2026-11-12 — passe 17 », l.268 passe 10, l.294 passe 11 — toutes DATÉES) ; la phrase Current State « 216 `#[test]` » (l.118, sans date) est remplacée par 237 daté passe 30.
- « 12 tests » : 1 (l.256, Validations datées 2026-11-11) → conservée (historique daté) ; « 12 settings » (l.114 jalon daté 2026-11-10) → conservé ; les autres « 12/14 » et « 12 vs 14 » du grep brut sont des citations du conseil 🏛️.
- « 205 tests » : 1 (l.114, jalon daté 2026-11-10) → conservé (historique daté).
- sprite : 2 affirmations fiction (l.6/l.118/l.122) → reformulées en vérité.

## 4. Limites honnêtes

- **Condensation NON faite** (chantier séparé, hors mandat) : aucune section retirée hormis la ligne docs/user/spec.md inexistante ; le document garde son volume.
- Le mandat mentionnait « les 5 crates » : l'arbre en contient **4** (core, cli, settings, cava — `ls crates/`) ; le contexte décrit 4 crates (la preuve code l'emporte).
- TODO #2 (187 éléments pub sans ///, mesure passe 10), #3 (adaptateurs natifs réels), #7 (dock maquette) et #8 (clic droit réel) restent inchangés : toujours vrais au 2026-11-14.
- Les compteurs du conseil 🏛️ (l.505-1737) et des sections de passes datées restent INTENTIONNELLEMENT inchangés (citations historiques, règle du dépôt).
- L'île réelle (PID 79388) jamais touchée ; rien commité.

## Passe 32 (2026-11-14) — Feuille de route, action 15 : séquencement du dock (dépendance ACTIVE)

**Action 15 livrée** : « Séquencer le dock après la capacité workspaces. Ne pas entreprendre le
dock avant la capacité workspaces de l'adaptateur, puisque son placement en dépend. » Livrable :
dépendance d'implémentation RESPECTÉE et ARMÉE par la porte de release existante (passe 25) —
pas d'écriture de dock, pas d'implémentation d'adaptateur. Passage DOCUMENTAIRE + 1 commentaire
d'en-tête `shell/dock-maquette.plm`. AUCUN `.rs` touché (gate cargo non exigé ; preuve par
`git status --porcelain` : 38 entrées avant = 38 après, mêmes fichiers — aucun `.rs` dans le
delta), `cargo` non affecté.

### Séquencement dock (action 15) — dépendance active

La chaîne mécanique, maillon par maillon (chaque maillon cité file:line) :

1. **Le placement du dock EST le workspace** — spec §7 : ws1→section 2, ws2→section 3,
   ws3+→section 4 (`docs/spec/architecture-pleamar.md:244-253`, table « Règle de placement ») ;
   côté KDE la source des données fenêtres/workspaces est « le CompositorAdapter »
   (`architecture-pleamar.md:268`). Toute scène dock fonctionnelle est donc une CONSOMMATRICE de
   la capacité `workspaces` de l'adaptateur.
2. **Aujourd'hui la capacité est plafonnée** : la matrice de support plafonne TOUTE ligne à
   `implemented_unvalidated` (`docs/support-matrix.json`, clé `warning` ; 16 entrées, aucune ne
   porte `release_evidence` — vérifié par lecture du JSON le 2026-11-14). La ligne qui couvre les
   méthodes workspaces de l'adaptateur (`workspaces()`/`focus_workspace()`) est
   `compositor_adapter_contract / kde_plasma = implemented_unvalidated`, justifiée « contrat
   testé sur mocks/sondes uniquement… sonde D-Bus jamais validée en cible native »
   (VALIDATION.md passe 25, §2 ligne 2 — l.1769 ci-haut).
3. **La porte refuse la montée sans preuve** : toute valeur de `support` hors de
   `NIVEAUX_SANS_PREUVE_NATIVE` échoue par construction (fail-closed,
   `scripts/validate_artifacts.py:26-34`) ; la remontée exige alors `release_evidence` =
   `{test, command, date, result}` avec le test cité RÉELLEMENT présent dans la source et une
   date ISO (`verifie_preuve_release`, `validate_artifacts.py:47-64`) ; `release_claim: true` sur
   du non validé est refusé (`validate_artifacts.py:70-113`).
4. **Chaîne d'enforcement, formulée** : dock fonctionnel ⟹ placement par workspace ⟹
   consommation de `workspaces` ⟹ pour être revendiquée comme valide, la capacité doit monter
   au-dessus du plafond ⟹ `release_evidence` daté (test réel sur cible native KWin) exigé par la
   porte ⟹ sans preuve, `python3 scripts/validate_artifacts.py` échoue à la PROCHAINE validation
   d'artefacts.

**Scénario concret** : quiconque écrit le dock doit D'ABORD (1) matérialiser un test
re-jouable qui prouve `workspaces` sur la cible native KWin réelle (`fn nom_test(` dans un
`.rs` ou `nom_test() {` dans un `.sh`), (2) remplir le `release_evidence` de la ligne concernée
de `docs/support-matrix.json`, (3) rester vert sur `python3 scripts/validate_artifacts.py` et
`python3 scripts/test_validate_artifacts.py` — sinon la porte échoue. Procédure de remontée déjà
documentée passe 25 §4 (l.1815-1830 ci-haut) — non modifiée, réutilisée telle quelle.

### Ce qui existe déjà côté workspaces (constat, file:line)

- Sonde D-Bus `org.kde.KWin.VirtualDesktopManager` (virtualDesktops + desktopNames +
  currentDesktop) : `crates/islansia-core/src/kwin.rs:69-85` (`probe_workspaces`).
- Parsing ad hoc PAR INDEX des réponses gdbus : `kwin.rs:113-136` (`parse_workspaces`) — le
  renforcement KWin reste Phase 2, hors périmètre de cette action (pas de changement fait).
- Capacité `Workspaces` posée `Available` au boot si la sonde réussit : `kwin.rs:48-50`.
- Accès trait avec garde de capacité (`require(Capability::Workspaces)`) : `kwin.rs:172-175`
  (`workspaces()`), mutation `focus_workspace` validée : `kwin.rs:177-202`.
- CLI : sous-commande `ListWorkspaces` (`crates/islansia-cli/src/main.rs:56`, exécution
  `main.rs:158-166`) — le contenu réel dépend de la sonde, donc du KWin réel.
- Matrice : `compositor_adapter_contract/kde_plasma = implemented_unvalidated` sans
  `release_evidence` (état exact au 2026-11-14, 0 preuve sur les 16 lignes).

### Preuve : rien ne viole le séquencement aujourd'hui

- `find . -name '*dock*'` hors `target/` → **`shell/dock-maquette.plm` SEUL** (le 2026-11-14) ;
  aucun `dock.rs`, aucun dossier `dock/`, aucun `.luau` de dock.
- `grep -rn dock` sur le code (hors artefacts `target/`) → uniquement : `DockSettings`
  (`crates/islansia-core/src/config.rs:117-126,239` — structure de CONFIG, pas une
  implémentation), filtre `windowType: "dock"` de la classification amont Hyprland
  (`crates/islansia-core/src/hyprland_adapter.rs:284-288`), toggle de réglage « Activer le dock »
  (`crates/islansia-settings/src/main.rs:565-589` — écrit la config, ne dessine rien),
  commentaire de champs config (`shell/island.luau:141`), et la maquette elle-même.
- La maquette est isolée : `islansia.sh` ne lance qu'island.plm/safe-mode.plm (TODO #7, jamais
  chargée — constat repris de passe 10 et inchangé) ; son seul comportement est maquetté par des
  facts `ws*_apps` codés en main (`dock-maquette.plm:19-21`), aucune donnée d'adaptateur.

### Garde-fou écrit sur la maquette

`shell/dock-maquette.plm:4-5` (NOUVEAU, commentaire seul) : « DOCK FONCTIONNEL INTERDIT avant
capacité workspaces validée (porte release, passe 25) — cette maquette ne préjuge rien. »
`pleamar --check shell/dock-maquette.plm` avant = après : **ok · 25 properties, 92 instructions,
8 rules, 4 zones** (exit 0 ×2, binaire épinglé `Islansia-amont/pleamar` — la CI scène
`scenes-pleamar` passe 27 exécute le même `--check`, VALIDATION.md l.2124 ci-haut).

### Ligne CI « refuse si dock/ existe » — ÉCARTÉE (évaluée, limites)

Évaluée puis rejetée : prématurée, car rien n'indique où vivrait un futur dock (`shell/dock.plm`
? module Rust dans `islansia-core` ? scène renommée ?) — TODO #7 ne fixe aucune convention
d'emplacement ; un grep CI sur un motif (`dock/`, `dock.rs`, `dock*.plm`) créerait un faux
sentiment d'enforcement (tout nom hors motif le contournerait) alors que la porte fail-closed
couvre le besoin réel : un dock SANS capacité workspaces validée est mécaniquement
INUTILISABLE à l'état « validé ». Étiquetée **limite** : l'enforcement mécanique réel = la porte
(passe 25) ; l'interdiction d'ÉCRIRE des fichiers dock reste un garde-fou HUMAIN (documentation
+ commentaire d'en-tête), à mécaniser le jour où une convention d'emplacement existera.

### Vérifications de la passe (exactes, 2026-11-14)

1. `pleamar --check shell/dock-maquette.plm` AVANT → ok · 25 properties, exit 0 ; APRÈS →
   identique (25 properties, 92 instructions, 8 rules, 4 zones, exit 0).
2. `python3 scripts/validate_artifacts.py` → pass (porte de release toujours armée sur cet
   arbre) ; `python3 scripts/test_validate_artifacts.py` → 11/11 (les tests de la porte elle-même
   — c'est l'outil d'enforcement de cette action qui est re-prouvé).
3. `git status --porcelain` : 38 entrées avant = 38 après, MÊMES fichiers (aucun nouveau
   fichier, aucun `.rs` nouveau) — cargo/clippy/fmt non affectés, gate cargo non exigé.
4. Greps avant/après sur `dock` : liste de fichiers identique (le commentaire d'en-tête ajoute
   du texte dans un fichier déjà listé, rien d'autre).

### Limites honnêtes

- La porte n'interdit pas d'ÉCRIRE une scène dock : elle rend un dock fonctionnel INUTILISABLE
  sans capacité workspaces validée (refus fail-closed de toute montée de niveau sans preuve) ;
  l'interdiction d'écriture est documentaire (VALIDATION.md + TODO #7 + axe P2 + commentaire
  d'en-tête de la maquette), pas mécanique — voir « Ligne CI écartée ».
- `parse_workspaces` reste un parsing ad hoc par index (`kwin.rs:113-136`) : le renforcement KWin
  est Phase 2 et volontairement NON fait ici (action de séquencement, pas d'implémentation).
- Le lien « dock ⟹ workspaces » est documentaire + gate : si un futur dock n'utilisait PAS la
  capacité (ex. dock sans sections par workspace), la porte ne le bloquerait pas — la spec §7
  fait du placement par workspace la définition du dock, c'est ce lien qui est armé.

## Passe 33 (2026-11-14) — Phase 2 P2-1 : fiabiliser chemins temporaires et instances concurrentes de CAVA

**Action livrée** (texte exact de la feuille de route, axe P2-1) : « CAVA : fiabiliser chemins
temporaires et instances concurrentes (noms uniques par PID, répertoire privé,
verrouillage/cleanup). Bloquant pour l'intégrité du pont lorsqu'il y a plusieurs instances.
Livrable : Éliminer les noms fixes de config et fichier temporaire, créer de manière exclusive
dans un espace privé, nettoyer tous les chemins de sortie et empêcher les doubles writers. »
La sortie colors.json/symlink tmpfs (passe 23) reste INCHANGÉE (distinct du transport, comme le
précise le texte) : `write_atomic` garde temp+rename dans le dossier parent, harnais 10/10 repassé.

### Constats AVANT (état mesuré par lecture du 2026-11-14, avant modification)

- `ecrire_config` (`crates/islansia-cava/src/main.rs:519-527`, ancien) : conf écrite dans
  `/tmp/islansia-cava` — répertoire PARTAGÉ (`create_dir_all`, mode au gré de l'umask ≈ 0755),
  fichier posé par `std::fs::write` (0644 au gré de l'umask) SANS création exclusive. Les noms
  étaient uniques par PID (passe 22, `cava-<pid>-<n>.conf`) mais l'ESPACE était public : n'importe
  quel utilisateur/processus pouvait lire, poser ou écraser la conf d'un pont en marche.
- `write_atomic` (`main.rs:548-562`, ancien) : temporaire `.colors.json.<pid>.tmp` dans le
  dossier parent de la sortie (bon point passe 22 : nommé par PID) mais AUCUN retrait ni à la
  sortie du pont ni en cas d'échec après écriture (rename qui échoue laisse le `.tmp` orphelin
  dans le dossier de transport).
- `pont_principal` (`main.rs:584-602`, ancien) : AUCUN verrou — deux ponts lancés sur la même
  `--output` écrivent TOUS LES DEUX : chaque écriture est atomique (temp+rename) mais les
  CONTENUS de deux écrivains s'interleavent sur la cible = exactement le « bloquant pour
  l'intégrité du pont lorsqu'il y a plusieurs instances » de la feuille de route. Le nettoyage
  de la conf n'était posé qu'après le RETOUR de `boucle_de_vie` : une PANIQUE (aucun garde), un
  SIGINT/SIGTERM/SIGHUP (aucun gestionnaire de signal dans tout le crate — grep
  sigaction/signal_hook vide) ou un SIGKILL laissaient la conf résiduelle.
- Fossile mesuré sur la machine au 2026-11-14 : `/tmp/islansia-cava/cava.conf` — nom FIXE
  d'avant la passe 22, jamais réclamé (le code actuel ne visite plus ce répertoire ; voir
  limites #7).

### Choix et implémentation (après, file:line du 2026-11-14)

1. **RÉPERTOIRE PRIVÉ 0700** — `repertoire_prive_base`
   (`crates/islansia-cava/src/main.rs:635-652`) : `$XDG_RUNTIME_DIR/islansia-cava` (sous-dossier
   dédié `pont`, hors `$XDG_DATA_HOME`, tmpfs garanti par la spec XDG sur le déploiement réel) ;
   repli Linux sans `XDG_RUNTIME_DIR` : `$TMPDIR/islansia-cava-runtime-<uid>` (uid réel lu sur
   `/proc/self`, MetadataExt). `repertoire_prive_sous` (`main.rs:655-668`) : `create_dir_all`
   puis chmod EXPLICITE 0700 sur la base ET le sous-dossier (le mode d'un `mkdir` dépend de
   l'umask — le chmod est la garantie réelle ; test
   `repertoire_prive_sous_est_idempotent_et_0700_meme_si_preexistant`, qui simule la création
   umask-0755 de session-manuelle.sh:87-89).
2. **CONF EXCLUSIVE 0600** — `nom_config_unique` (`main.rs:580-586`, passe 22 conservée :
   `cava-<pid>-<n>.conf`) + `ecrire_config_au` (`main.rs:592-609`) : `create_new(true)` en mode
   0600 (`OpenOptionsExt`, miroir de `islansia-core/src/atomic.rs:38-44`) + `sync_all` ; un nom
   déjà pris ne peut être qu'un résidu de PID recyclé (réclamation sûre : répertoire privé,
   deux processus vivants ne partagent pas un pid) — test
   `config_residu_de_pid_recycle_est_reclame`.
3. **VERROU EXCLUSIF DE PONT PAR CIBLE** — `mod verrou` (`main.rs:824-923`, cfg(unix)) :
   flock(2) noyau NON bloquant via rustix (`FlockOperation::NonBlockingLockExclusive`), MÊME
   approche que `islansia-core/src/generation.rs:102-118` (`try_lock`, `Conflict` → refus) sur
   `pont-<empreinte>.lock` du répertoire privé. Empreinte = FNV-1a 64 (`empreinte_fnv1a64`,
   `main.rs:740-749`, déterministe et indépendante de la version de std) de la CIBLE
   CANONIQUE (`cible_canonique`, `main.rs:770-789` : `canonicalize`, sinon canonicalisation du
   parent — fichier encore inexistant — sinon absolu nettoyé) : `state/colors.json` via le lien
   passe 23 et sa cible tmpfs directe visent le MÊME verrou (test
   `verrou_partage_entre_le_lien_et_sa_cible_reelle`). Second pont → erreur TYPOÉE
   `ErreurPont::DejaActif` (pid titulaire cité si lisible et vivant) ou `VerrouIllisible`
   (refus conservateur sur état ambigu) → `EXIT_PONT_DEJA_ACTIF = 6` (`main.rs:117`) SANS
   aucune écriture : ni conf (créée APRÈS le verrou, `pont_principal:1110-1176`), ni
   temporaire, ni payload, et AUCUN balayage du dossier de sortie (balayage déplacé APRÈS la
   victoire du verrou, `main.rs:1148-1150`). Le fd du verrou est un `std::fs::File` = O_CLOEXEC
   par défaut de std → les enfants (CAVA) ne l'héritent JAMAIS, la mort du pont libère le flock
   quelle que soit la mort (kill -9 inclus).
4. **ANALYSE DE COURSE : le fichier verrou n'est JAMAIS délié** (ni en sortie douce, ni dans le
   gestionnaire de signaux, ni au balayage) : l'unlink d'un verrou — flocké ou balayé — ouvre la
   course classique de double-writer (un opener en cours peut flocker l'ANCIEN inode pendant
   qu'un tiers recrée le même nom et flocke le NOUVEAU → deux écrivains qui se croient tous
   deux titulaires). La réclamation se fait IN-PLACE : le flock noyau est exact (libéré à la
   mort), le contenu du fichier (pid titulaire) est réécrit à chaque acquisition — prouvé par
   le test d'intégration kill-9 (même fichier, contenu = pid du second pont) et par le harnais
   réel (verrou `pont-1564cf1744f4cfff.lock` resté avec le pid 274548 du pont mort). Les
   artefacts PAR-PID (conf `cava-<pid>-<n>.conf`, tmp `.colors.json.<pid>.tmp`) sont les seuls
   jamais déliés : personne d'autre ne peut en dépendre.
5. **CLEANUP TOTAL PAR CHEMIN DE SORTIE** — inventaire exhaustif :
   - retour 1 (répertoire indisponible / conf impossible) et retour 5 (`EXIT_MORT_CAVA`) :
     garde RAII `Nettoyeur` (`main.rs:1056-1072`) retire conf puis tmp, puis relâche le verrou
     par fermeture ;
   - retour 6 (refus) : RIEN n'a été créé (le refus précède toute écriture) ;
   - PANIQUE : déroulement → `Drop` du `Nettoyeur` → conf/tmp retirés (test
     `nettoyeur_sauve_la_sortie_sur_panique` via `catch_unwind`) ;
   - SIGINT (ctrl-c) / SIGTERM / SIGHUP / SIGQUIT : `mod signaux` (`main.rs:966-1038`) —
     gestionnaire ASYNC-SIGNAL-SAFE (unlink(2) sur chemins CString figés AVANT la création de
     chaque fichier — statics `OnceLock` remplis avant l'installation ; puis `sigaction`
     SIG_DFL + `kill(getpid, sig)`) : mort « tué par le signal » (statut honnête pour un futur
     superviseur) APRÈS nettoyage. Armé EN PREMIER dans `main` (`main.rs:1200-1206`) — un
     signal pendant la mise en place ne laisse rien derrière. Tests d'intégration
     `sigterm_et_sigint_nettoient_conf_et_tmp` : exit par signal + 0 conf + 0 tmp ;
   - SIGKILL : AUCUN code ne peut courir — résidus (conf, et tmp seulement si tué entre
     l'écriture du temp et le rename, fenêtre microscopique) réclamés au DÉMARRAGE SUIVANT :
     `balayer_confs_mortes` (`main.rs:679-706`, pids morts dans /proc, motif strict
     `cava-<pid>-*.conf`) et `balayer_tmp_sortie` (`main.rs:708-738`, motif exact
     `.{nom}.{pid}.tmp`, JAMAIS le fichier de sortie ni un pid vivant) — prouvé par le test
     d'intégration `kill_9_libere_le_verrou_et_la_relance_reclame_les_residus`.
6. **write_atomic inchangé de l'extérieur** (`main.rs:1074-1085`) : le nom du temporaire passe
   par l'UNIQUE constructeur `nom_tmp_sortie` (`main.rs:791-801`) partagé par l'écriture, le
   garde, les signaux et le balayage — le transport passe 23 (temp+rename dans le dossier
   parent, tmpfs derrière le lien) ne change pas.
7. **`ISLANSIA_CAVA_PROGRAM`** (`pont_principal:1112-1118`) : surcharge EXPLICITE du programme
   CAVA pour sondes et tests (jamais définie en production), même statut que
   `ISLANSIA_CAVA_OUTPUT`.

### Sondes préalables (discipline passes 22-23 : sonde AVANT application au dépôt)

- Sonde flock bash (scratch `/tmp`, hors dépôt) : P1 second flock refusé tant que le titulaire
  vit ✓ ; P2 ÉCHEC RÉVÉLATEUR — l'enfant forké par `flock -c` hérite le fd et RETIENT le verrou
  après kill -9 du parent → leçon appliquée (fd CLOEXEC du pont) ; P3 unlink+recréation =
  nouvel inode acquérable ✓ ; P4 contenu réécrit pendant la tenue ✓.
- Sonde CLOEXEC python : fd O_CLOEXEC absent de `/proc/<enfant>/fd` après fork+exec ✓ ; scénario
  du pont (CLOEXEC) : verrou refusé pendant la vie, LIBRE après mort du pont malgré un enfant
  fork+exec vivant ✓ (l'arm B sans CLOEXEC est non concluante côté python — close_fds du
  subprocess ferme tout — limite de sonde documentée).
- Sonde finale (binaire RELEASE réel de la passe 33, chemins connus) : verrou
  `pont-ec8c59070ce8ddc3.lock` == FNV-1a de la cible canonique ✓ ; privé 700/700 + conf 600 ✓ ;
  SIGTERM → exit 143 (tué par signal) + 0 fichier hors verrou ✓ + colors.json jamais écrit ✓.
- Harnais réel post-modification : `/run/user/1000/islansia-cava` et `.../pont` = 700 ; après
  sortie 5 du pont réel : 0 conf orpheline, 1 verrou fixture (pid mort du pont dedans).

### Gate complet (exact, 2026-11-14)

1. `cargo test --workspace --locked` → **237 verts, 0 échec** (180 core + 7 bin + 9 cli +
   19 launcher + 3 rapport + 3 recuperation + 8 secours + 8 session) — INCHANGÉ (cava hors
   workspace, `Cargo.toml:8` exclusions).
2. `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` → **14 verts**.
3. `cargo +stable build --locked` + `cargo +stable test --manifest-path
   crates/islansia-cava/Cargo.toml --locked` → **34 verts** : 30 unitaires (les 20 passe 22
   conservés — `config_ecrite_nom_unique_par_pid` adapté au répertoire privé, invariants passe
   22 intacts : unicités PID+compteur, contenu `bars = 16`/`data_format = ascii`, exit 5,
   parité OKLCH 112 vecteurs — + 10 nouveaux passe 33) + 4 intégration
   (`crates/islansia-cava/tests/concurrence.rs`, binaire réel en enfant de sonde :
   XDG_RUNTIME_DIR/ISLANSIA_CAVA_OUTPUT redirigés vers le bac à sable, faux cava sh — jamais
   de vrai CAVA ni PipeWire).
4. `cargo clippy --workspace --all-targets --locked -- -D warnings` → **clean** ;
   `cargo clippy --all-targets --locked -- -D warnings` (settings) → **clean** (×2).
5. `cargo fmt --all -- --check` → **clean** ; `cargo +stable fmt -- --check` (cava) → **clean**.
6. `shellcheck` ×7 (islansia.sh + scripts/*.sh) et `bash -n islansia.sh scripts/*.sh` → **clean**.
7. `python3 scripts/validate_artifacts.py` → **pass** (180 risk_ids, 11 evidence) ;
   `python3 scripts/test_validate_artifacts.py` → **11/11**.
8. pleamar épinglé `--check` ×3 → ok : island.plm (124 properties, 496 instructions, 104 rules,
   60 zones), safe-mode.plm, dock-maquette.plm (25 properties).
9. `scripts/test_cava_tmpfs.sh` → **10/10** (P0a-P5c) — repassé sur le binaire release RECONSTRUIT
   (constat : le harnais visait `$ROOT/target/release/islansia-cava` du 13 nov, pré-passe 33 ;
   reconstruit par `cargo +stable build --release --manifest-path crates/islansia-cava/Cargo.toml
   --target-dir target --locked`, puis 10/10 — le pont passe 33 écrit à travers le lien et sort
   en 5 exactement comme avant).
10. `scripts/test_config_bridge.sh` → **16/16** (PASS comptés).
11. Aucun fichier `shell/*` ni `islansia.sh` touché (`git status --porcelain` : delta limité à
    `crates/islansia-cava/*` + docs) ; l'île réelle jamais lancée ni tuée (les ponts de sonde
    tournent avec `XDG_RUNTIME_DIR` redirigé ou leur tmpfs `islansia-cava-sonde-$$` propre).

### Limites honnêtes

1. **SIGKILL** : rien ne peut courir — conf et (microscopique) tmp restent jusqu'au démarrage
   suivant d'un pont (réclamation prouvée) ; le fichier VERROU reste aussi — fixture
   persistante réclamée in-place, jamais déliée (analyse de course §4, écartée par sécurité :
   l'intégrité prime sur l'hygiène).
2. **PID recyclé** entre la mort du titulaire et le démarrage suivant : le balayage CONSERVE sa
   conf (le pid paraît vivant dans /proc) — résidu de plus long cours, sans danger d'intégrité
   (le flock noyau est exact) ; un nom de conf déjà pris par ce résidu est réclamé
   exclusivement par la vie qui le régénère (`ecrire_config_au`).
3. Le pid cité dans le message de refus est un DIAGNOSTIC (contenu du fichier verrou), jamais
   l'autorité — le flock seul décide ; une lecture concurrente peut donner un pid partiel →
   « inconnu ».
4. `cible_canonique` : canonicalisation par le PARENT quand le fichier n'existe pas — deux
   chemins vers le même fichier via un LIEN SUR LE FICHIER (pas sur le parent) avant première
   écriture ne sont pas unifiés (cas inexistant dans le déploiement réel : le lien porte sur le
   dossier `state`, testé).
5. Refus conservateur (`VerrouIllisible`) : un pont qui pourrait démarrer est refusé — sécurité
   (un seul écrivain) > disponibilité.
6. Fragilité préexistante du harnais (documentée, hors périmètre shell) :
   `test_cava_tmpfs.sh` teste `$ROOT/target/release/islansia-cava` SANS le reconstruire — il
   faut le rafraîchir après toute modification du crate (fait à cette passe).
7. Fossile `/tmp/islansia-cava/cava.conf` (nom fixe pré-passe 22) : subsiste sur la machine,
   jamais recréé par le code actuel, non retiré (fichier tiers hors périmètre).
8. Non-Unix : verrou, signaux, modes 0700/0600 et balayages sont cfg(unix) (miroir de core) ;
   hors Unix ni verrou ni exclusivité ni balayage — plateforme non supportée, documenté.
9. `panic = "abort"` (non actif pour cava : profils par défaut = unwind) supprimerait le
   nettoyage par panique — aucune garde ne peut courir sur abort.

---

# Passe 34 (2026-11-14) — Phase 2 P2-2 : l'API workspaces KWin RÉELLE tranchée, parsing D-Bus durci

**Mandat** (P2-2 exact) : « Vérifier l'API réelle KWin pour les workspaces et durcir le
parsing D-Bus. Important. Livrable : Introspecter l'API sur KWin réel ; utiliser les
propriétés/méthodes confirmées et éviter l'association par index ou le découpage fragile
de chaînes ; test de noms contenant `', '`. » Discipline passe 30 réappliquée :
introspection LECTURE SEULE du bus réel, croisement source amont, sonde bus privé AVANT
d'éditer le dépôt, fixtures verbatim, gate complet. Matrice INCHANGÉE
(kde_plasma/virtual_desktops = `implemented_unvalidated` — la preuve native exigera un
banc réel, interdit sur arbre non commité). **Fichier de code touché** :
`crates/islansia-core/src/kwin.rs` (réécrit) ; docs : ce rapport + PROJECT_CONTEXT.md
(condensé + table). Rien commité. Le bureau de l'utilisateur n'a subi QUE des lectures
(`introspect`, `Properties.Get`, `Properties.GetAll`, `Peer.Ping` sur bus privé) — jamais
une méthode d'état, jamais un `Set`, jamais un pleamar relancé.

## 1. Introspection RÉELLE (lecture seule, bus de session de l'utilisateur, verbatim)

**Machine** : kwin_wayland **6.7.5** (`kwin_wayland --version` → « kwin 6.7.5 » ;
Fedora 44), PID 2190, propriétaire du nom `org.kde.KWin` (`busctl --user status
org.kde.KWin` → PID=2190). Deux bureaux réels sur la session.

**`gdbus introspect --session --dest org.kde.KWin --object-path /VirtualDesktopManager`**
(extrait verbatim — interfaces métier seulement) :

```
interface org.kde.KWin.VirtualDesktopManager {
  methods:
    createDesktop(in  u position,
                  in  s name);
    setDesktopName(in  s id,
                   in  s name);
    removeDesktop(in  s id);
  signals:
    countChanged(u count); rowsChanged(u rows); currentChanged(s id);
    navigationWrappingAroundChanged(b navigationWrappingAround);
    desktopDataChanged(s id, (iss) desktopData);
    desktopCreated(s id, (iss) desktopData); desktopRemoved(s id);
  properties:
    readonly u count = 2;
    readwrite s current = '4f318153-66bf-4777-9845-82d1a058aeda';
    readwrite u rows = 1;
    readwrite b navigationWrappingAround = false;
    @org.qtproject.QtDBus.QtTypeName("KWin::DBusDesktopDataVector")
    readonly a(iss) desktops = [(0, '4f318153-66bf-4777-9845-82d1a058aeda', 'Bureau 1'),
                                (1, 'ae3484b4-64e8-49ec-98f9-4a1dda3d3989', 'Bureau 2')];
};
```

**`Properties.Get` verbatim** (repr `g_variant_print(…, annotate=true)` — CE que le
parser doit lire) :

```
Get desktops → (<[(uint32 0, '4f318153-66bf-4777-9845-82d1a058aeda', 'Bureau 1'), (1, 'ae3484b4-64e8-49ec-98f9-4a1dda3d3989', 'Bureau 2')]>,)
Get current  → (<'4f318153-66bf-4777-9845-82d1a058aeda'>,)
Get count    → (<uint32 2>,)
```

**Les trois cibles de l'ANCIEN code n'existent PAS dans cette version** (verbatim) :

```
Get virtualDesktops → Erreur : GDBus.Error:org.freedesktop.DBus.Error.UnknownProperty: Property org.kde.KWin.VirtualDesktopManager.virtualDesktops was not found in object /VirtualDesktopManager
Get desktopNames    → Erreur : GDBus.Error:org.freedesktop.DBus.Error.UnknownProperty: Property org.kde.KWin.VirtualDesktopManager.desktopNames was not found in object /VirtualDesktopManager
Get currentDesktop  → Erreur : GDBus.Error:org.freedesktop.DBus.Error.UnknownProperty: Property org.kde.KWin.VirtualDesktopManager.currentDesktop was not found in object /VirtualDesktopManager
introspect /VirtualDesktopManager/Desktops/0 → Erreur : GDBus.Error:org.freedesktop.DBus.Error.UnknownObject: No such object path '/VirtualDesktopManager/Desktops/0'
```

**Quirk amont documenté** : le type DÉCLARÉ est `a(iss)` (position signé) mais la VALEUR
réellement retournée porte une position NON signé (`uint32 0` imprimé) — QtDBus amont
marshall `DBusDesktopDataStruct.position` (uint) contre la déclaration a(iss). Le parser
du dépôt lit la VALEUR imprimée et tolère `uint32 `/`int32 ` — jamais le type déclaré.

**Preuve bout-en-bout LECTURE SEULE sur le daemon réel** (2026-11-14) :
`XDG_CURRENT_DESKTOP=KDE target/debug/islansia list-workspaces` → **exit 0** avec le
JSON des deux bureaux RÉELS de l'utilisateur — uuids `4f318153-66bf-4777-9845-
82d1a058aeda` / `ae3484b4-64e8-49ec-98f9-4a1dda3d3989` (identiques verbatim à
l'introspection), noms « Bureau 1 »/« Bureau 2 », `active: true` sur le courant.
(Variables d'environnement du PROCESSUS de sonde uniquement — aucun réglage système ;
la CLI n'émet que des `Properties.Get`.) Le code ancien, à cette même sonde, échouait
(3 propriétés inexistantes → capacité Unknown).

## 2. Croisement source amont v6.7.5 (invent.kde.org/plasma/kwin, tag v6.7.5)

- `src/dbusinterface.h` — verbatim : `Q_CLASSINFO("D-Bus Interface",
  "org.kde.KWin.VirtualDesktopManager")` ; `Q_PROPERTY(QString current READ current
  WRITE setCurrent NOTIFY currentChanged)` (readwrite s) ;
  `Q_PROPERTY(KWin::DBusDesktopDataVector desktops READ desktops NOTIFY desktopsChanged)`
  ; slots `createDesktop(uint position, const QString &name)`,
  `setDesktopName(const QString &id, …)`, `removeDesktop(const QString &id)` —
  **AUCUNE méthode `SetCurrentDesktop`** (celle-ci n'existe que sur l'ancien objet
  `/KWin` : `DBusInterface::setCurrentDesktop(int)` — interface `org.kde.KWin`,
  1-indexée, hors périmètre du manager).
- `src/dbusinterface.cpp` — verbatim : `DBusDesktopDataStruct{.position =
  vd->x11DesktopNumber() - 1, .id = vd->id(), .name = vd->name()}` ; le setter
  `VirtualDesktopManagerDBusInterface::setCurrent(const QString &id)` ignore
  silencieusement un id inconnu (`if (vd) { m_manager->setCurrent(vd); }`).
- `src/virtualdesktopsdbustypes.h` — `struct DBusDesktopDataStruct { uint position;
  QString id; QString name; }` ; `generateDesktopId()` = `QUuid::createUuid()` —
  les ids sont des uuid (aucun objectpath).

## 3. Avant/après du code (file:line mesurés)

| Point | AVANT (arbre passe 33) | API réelle 6.7.5 | APRÈS (cette passe) |
|---|---|---|---|
| Sonde | `Get virtualDesktops` + `desktopNames` + `currentDesktop` (kwin.rs:70-84) — **3 propriétés inexistantes** | `desktops` a(iss) + `current` s | `probe_workspaces` **kwin.rs:88-115** (2 appels) |
| Association | **PAR INDEX** `names.get(index)` (kwin.rs:125-127) sur deux réponses distinctes | nom et id dans le MÊME struct | mort STRUCTURELLEMENT : `DesktopEntry` kwin.rs:222-228 — le nom voyage avec l'uuid |
| Parsing | `parse_string_list` — `split("', '")` + trims (kwin.rs:208-229) | repr GVariant déterministe | scanner strict `Repr` kwin.rs:345-543 ; `parse_desktops_list` :257 ; `parse_current` :323 |
| current | trims `(<objectpath '…'>,)` (kwin.rs:118-123) | `(<'uuid'>,)` | `parse_current` :323-343 (strict) |
| active | `id == current` (objectpaths) | uuid == uuid | kwin.rs:110-113 |
| focus | **méthode `SetCurrentDesktop` inexistante** (kwin.rs:184-194) | `Properties.Set current` (readwrite) | kwin.rs:183-219 — arg GVariant `<"uuid">` |
| Validation id | non vide / pas de \n / ≤256 | ids = uuid | + charset `[A-Za-z0-9-]` (`est_identifiant_bureau_valide` :232) — rien d'injectable dans la forme `<"…">` |

**Analyse du défaut ancien sur `', '`** : le repr réel d'un nom contenant `'` est
imprimé ENTRE GUILLEMETS DOUBLES (`"a', b"`) — le `split("', '")` ancien ne trouvait
alors PAS la séquence et produisait UN SEUL item avec un `\` résiduel ; deux bureaux
nommés `A'`/`'B` produisaient pareillement un item fusionné faux. L'association par
index ids×names, de son côté, n'a jamais eu de garantie d'ordre contractuelle — et les
ids eux-mêmes (objectpaths `/VirtualDesktopManager/Desktops/<n>`) n'existent plus.

## 4. Sonde bus privé — formes d'appel tranchées AVANT d'éditer le dépôt

Faux daemon GLib C (scratch `/home/a2er7y/.hermes/cache/scratch/p2-2-kwin/`, HORS dépôt)
sur `dbus-run-session`, possédant `org.kde.KWin` (leçon passe 30 : prendre le nom AVANT
tout), exportant `/VirtualDesktopManager` avec l'interface RÉELLE introspectée et 5
noms adverses (`Bureau 1`, `a', b`, `x', 'y`, `Bureau é ☃`, vide), en mimant le quirk
déclaré a(iss) / réel uint32 :

1. **GetAll/Get desktops/Get current** capturés verbatim → les fixtures de tests sont
   des copies byte-à-byte (égalité vérifiée programmatiquement, capture vs const
   kwin.rs:567).
2. **`Properties.Set current`** — TRANCHÉ : l'uuid brut → « Erreur d'analyse du
   paramètre 3 de type « v » : expected value » ; `'uuid'` (quotes simples) → «
   invalid character in number » (le parser GVariant lit un littéral caractère) ;
   `string 'uuid'` / `@s 'uuid'` → refus ; **SEULE la forme variante explicite
   `<"uuid">` atteint le daemon** — enregistrement du daemon : `'c1ffee00-dead-beef-
   4711-0123456789ab'` reçu tel quel, `Get current` a reflété la valeur. Le
   focus_workspace (:183-219) émet exactement cette forme.
3. **Échappements `g_variant_print`** vérifiés par le MÊME code glib (micro-programme
   C, `g_variant_print(v, TRUE)`) : nom contenant `'` → guillemets DOUBLES
   (`"a', b"`) ; contenant `"` → guillemets simples (`'d"q'`) ; `\` → `\\` ; `\t`,
   `\n` échappés ; unicode brut (é☃) ; liste vide annotée `@a(iss) []` ; annotation
   `uint32 ` sur le premier élément SEUL.

## 5. Tests (kwin.rs : 11 → 21 tests ; workspace 237 → 247)

- **Fixtures verbatim** : `FIXTURE_REELLE_DESKTOPS`/`FIXTURE_REELLE_CURRENT`
  (kwin.rs:558-561 — capture du BUS RÉEL de l'utilisateur) ;
  `FIXTURE_ADVERSARIALE_DESKTOPS`/`CURRENT` (:567-570 — capture du faux daemon,
  byte-identique vérifiée) ; `FIXTURE_QUOTE_BACKSLASH_DESKTOPS` (:574 — `d"q` et
  `b'\c`, échappements du printer).
- **La séquence `', '` exigée par la feuille de route** :
  `sonde_adversariale_renvoi_cinq_bureaux_noms_exacts` :701 — cinq bureaux aux noms
  `Bureau 1` / `a', b` / `x', 'y` / `Bureau é ☃` / `` exacts, active sur le bon uuid.
- **Fail-closed** : `parse_garbage_est_refuse` :915 (17 cas : troncatures, arity ≠ 3,
  échappement inconnu, `\u` tronqué, quote non fermée, ordure finale) ;
  `parse_formats_anciens_rejetes` :948 (listes `as` et `ao` d'objectpaths de l'ancien
  code irrécupérables) ; `parse_current_garbage_et_objectpath_rejetes` :965 ;
  `current_garbage_fait_echouer_la_sonde` :764 (réponse présente mais malformée →
  erreur, capacité Unknown) ; `identifiants_de_bureau_valides` :980.
- **Tolérances mesurées** : `parse_liste_vide_formes_reelles` :898 (`(<[]>,)` et
  `(<@a(iss) []>,)`) ; `parse_multi_ligne_et_annotations` :906 (printer plie les
  lignes ; `int32` toléré) ; `parse_noms_avec_double_quote_et_backslash` :889.
- **Focus** : `focus_workspace_valide_envoie_properties_set_current` :787 — assert
  `Properties.Set` + `current` + forme `<"uuid">` et l'ABSENCE de tout
  `SetCurrentDesktop` ; `focus_workspace_id_invalide_retourne_erreur` :828 (quotes,
  backslash, blancs, objectpath refusés AVANT construction de argv).
- **Tolérance d'absence** : `current_absent_aucun_bureau_actif` :750 (échec d'appel
  `current` → sonde valable, aucun actif — sémantique ancienne conservée).
- **Mock runner rework** : dispatch PAR PROPRIÉTÉ demandée (`MockDbusRunner`
  :583-620) — plus de curseur positionnel dont l'ordre dépendait du script de test.

## 6. Gate complet (exact, 2026-11-14)

1. `cargo test --workspace --locked` → **247 verts, 0 échec** (190 core + 7 bin + 9 cli
   + 19 launcher + 3 rapport + 3 recuperation + 8 secours + 8 session) = 237 + 10
   nouveaux de cette passe.
2. `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` → **14 verts**.
3. `cargo +stable test --manifest-path crates/islansia-cava/Cargo.toml --locked` →
   **34 verts** (30 unitaires + 4 intégration) ; `cargo +stable fmt -- --check` → clean.
4. `cargo clippy --workspace --all-targets --locked -- -D warnings` → **clean** ;
   settings → **clean** (×2). `cargo fmt --all -- --check` → **clean**.
5. `shellcheck islansia.sh scripts/*.sh` (×7) et `bash -n` → **clean**.
6. `python3 scripts/validate_artifacts.py` → **pass** (180 risk_ids, 11 evidence,
   support_matrix 16 lignes dont 1 partial, **native_release_claims 0** — la ligne
   kde_plasma/virtual_desktops reste `implemented_unvalidated` SANS release_evidence) ;
   `python3 scripts/test_validate_artifacts.py` → **11/11**.
7. pleamar épinglé `--check` ×3 → ok : island.plm (124 properties, 496 instructions,
   104 rules, 60 zones), safe-mode.plm, dock-maquette.plm (25 properties).
8. `scripts/test_config_bridge.sh` → **16/16 PASS, 0 FAIL**.
9. `git status --porcelain` = 40 entrées (état préexistant des passes 18-33 + docs de
   CETTE passe) ; aucun fichier `shell/*` ni `islansia.sh` modifié par cette passe ;
   l'île réelle jamais relancée ni tuée.

## 7. Limites honnêtes

1. **La preuve NATIVE (montée de matrice) reste à faire** : bancs de session interdits
   sur arbre non commité (règle établie) — le durcissement est prouvé par introspection
   réelle + sonde bus privé + tests sur fixtures verbatim, PAS par un test sur KWin
   natif réel ; `kde_plasma/virtual_desktops` reste `implemented_unvalidated`, la porte
   passe 25 est inchangée et refuse toute montée sans `release_evidence` daté d'un banc.
2. **focus_workspace jamais exécuté sur le bureau réel** (méthode d'état interdite) :
   la forme `<"uuid">` est prouvée par le faux daemon (valeur reçue enregistrée) — le
   VRAI basculement reste à valider lors d'un futur banc.
3. **No-op amont** : `setCurrent(id)` ignore silencieusement un uuid inconnu
   (dbusinterface.cpp:383-393) — islansia ne peut pas distinguer succès et no-op ;
   l'erreur n'est levée que sur échec gdbus.
4. **Le scanner ne lit que la sortie humaine de `gdbus call`** (`g_variant_print`,
   annotate=true) : une autre source (busctl, qdbus) ou un changement de format amont
   serait REFUSÉ (fail-closed → capacité Unknown) — les fixtures se mettent alors à
   jour délibérément, avec une passe de mesure.
5. Position accepté signé ou non signé (quirk a(iss)/uint32 amont) ; charset d'id pour
   le focus = `[A-Za-z0-9-]` : un amont qui changerait la forme des ids FAILLERAIT
   FERMÉ (refus), jamais d'injection dans la forme `<"…">`.
6. Le code consomme `Get` par propriété (structure inchangée) — la sortie `GetAll`
   (dict a{sv}) n'est pas parsée ; rien ne l'interdit au besoin futur.

---

# Passe 35 (2026-11-14) — Feuille de route, Phase 2 P2-3 : contrat `start_bridge`

## 1. Constat (bug RÉEL, prouvé par exécution AVANT correction)

`crates/islansia-core/src/cava_bridge.rs` (état passe 34) : `start_bridge()` (alors
l.192) spawnait un thread dont la closure construisait SON PROPRE `ColorBuffer` privé
(l.206), le passait à `read_loop` (l.219) — et la fonction rendait à l'appelant un
SECOND `Arc<Mutex<Vec<ColorToken>>>` distinct créé APRÈS le `spawn` (l.234). Le TODO
l.214-216 l'admettait : « l'appelant voudra récupérer CE buffer … ». Un consommateur
de l'API publique lisait donc 16 tokens de silence pour toujours (luminance 0.08 =
plancher). Portée du défaut : le module est déclaré par `lib.rs:14` seul point
d'entrée (grep du dépôt : AUCUN usage interne de `start_bridge`/`ColorBuffer`/
`read_buffer*` ; la matrice de support ne cite pas cava_bridge) ; le pont de
production reste `islansia-cava/src/main.rs` — d'où l'invisibilité du bug en
production. Trois avis du conseil (Kimi K3, Claude Fable 5.1, GPT-6 Astra) avaient
repéré le défaut ; le mandat P2-3 le porte.

**Preuve avant correction (RED)** : test de contrat
`contrat_start_bridge_le_handle_rendu_voit_le_buffer_du_thread` (cava_bridge.rs:593)
écrit une trame SONORE (16 bandes à i16::MAX) depuis LE thread spawné par
`start_bridge` — le chemin interne réel `read_loop` — et sonde le handle rendu ; le
« cava » du thread est un FACTICE injecté par la surcharge `cfg(test)` du lanceur
(`FabriqueCava`/`SURCHARGE_SPAWN`, cava_bridge.rs:99-118, garde RAII :578-589 —
processus `printf` POSIX, aucune dépendance au binaire cava réel ni à pipewire).
Sur le code NON corrigé : **FAILED après 5,01 s** — « le ColorBuffer rendu par
start_bridge n'a jamais vu la trame écrite par le thread : buffer non partagé ».

## 2. Tranchage : option A (bug réel → contrat corrigé par délégation)

- `start_bridge` (cava_bridge.rs:215) construit le buffer partagé AVANT le spawn et
  DÉLÈGUE à `start_bridge_with_buffer` (:238 — désormais cœur du spawn partagé, plus
  une variante redondante) qui clone exactement CET `Arc` dans le thread : « le
  handle rendu voit ce que le thread écrit » est tenu PAR CONSTRUCTION. Le TODO et
  la closure dupliquée (buffer privé + `let _ = buffer;`) sont supprimés.
- Doc du contrat réécrite honnêtement : `Err` = écriture de config ou création de
  thread impossible ; l'échec de lancement de cava reste ASYNCHRONE et silencieux
  par conception (pont best-effort : le thread se termine sans toucher au buffer,
  qui reste au silence). L'ancien « Retourne `Err` si cava est introuvable » était
  FAUX (constat du conseil l.1247 de la feuille de route, corrigé au passage).
- **Preuve après correction (GREEN)** : le MÊME test de contrat passe en 0,01 s — la
  trame écrite par le thread est lue par le handle rendu ; 15/15 tests cava_bridge.

## 3. Gate complet (exact, 2026-11-14)

1. `cargo test --workspace --locked` → **248 verts, 0 échec** (191 core = 180 + 1
   contrat de cette passe + 7 bin + 9 cli + 19 launcher + 3 rapport + 3 recuperation
   + 8 secours + 8 session) = 247 + 1 nouveau.
2. settings → **14 verts** ; `cargo +stable test` islansia-cava → **34 verts**
   (30 unitaires + 4 intégration).
3. `cargo clippy --workspace --all-targets --locked -- -D warnings` → **clean** ;
   settings → **clean** (×2). `cargo fmt --all -- --check` → clean ; settings →
   clean ; `cargo +stable fmt` cava → clean. (Un lint `type_complexity` introduit
   par la statique de surcharge du test a été corrigé par alias `FabriqueCava`
   AVANT le gate final.)
4. `shellcheck islansia.sh scripts/*.sh` (×7) + `bash -n` → **clean**.
5. `python3 scripts/validate_artifacts.py` → **pass** (180 risk_ids, 11 evidence,
   support_matrix 16 lignes dont 1 partial, native_release_claims 0) ;
   `python3 scripts/test_validate_artifacts.py` → **11/11**.
6. pleamar épinglé `--check` ×3 → ok : island.plm (124 properties, 496 instructions,
   104 rules, 60 zones), safe-mode.plm, dock-maquette.plm (25 properties) — chiffres
   identiques à la passe 34.
7. `scripts/test_config_bridge.sh` → **TOUT PASSE (16/16)**.
8. `git status --porcelain` = **41 entrées** (les 40 de l'état passe 34 +
   cava_bridge.rs de CETTE passe — diff vs HEAD : 116+/48− entièrement de cette
   passe) ; `rustfmt` vérifié par mtime : SEUL cava_bridge.rs réécrit par le fmt ;
   aucun `shell/*` ni `islansia.sh` modifié ; l'île réelle (1 instance) jamais
   relancée ni tuée. Rien commité.

## 4. Limites honnêtes

1. **Clippy `islansia-cava` +stable : 3 lints PRÉEXISTANTS** (`ecrire_config` never
   used, champ `fichier` never read, cast direct de fonction en entier — main.rs
   mtime 05:03, jamais touché par cette passe) : le gate P2-3 exige « clippy ×2 »
   (workspace + settings) comme les passes 29-34 ; le clippy de la crate cava
   (job CI passe 27) n'avait pas été rejoué localement depuis la passe 33. HORS
   PÉRIMÈTRE de P2-3 — signalé au Master pour une action dédiée.
2. `cava_bridge` reste une API de BIBLIOTHÈQUE sans consommateur interne (le pont de
   production reste `islansia-cava/src/main.rs`) — décision passe 22 INTACTE : parité
   OKLCH testée séparément, binaire de production sans dev-dependency ; PAS de
   fusion, PAS de retrait du module (le contrat a été corrigé, option A du mandat).
3. Le test de contrat prouve thread→handle via un cava FACTICE (printf POSIX) : le
   chemin réel (binaire cava + pipewire) n'est pas couvert par un test automatisé —
   même limite documentée pour le pont de production (harnais test_cava_tmpfs).
4. La surcharge `SURCHARGE_SPAWN` est `cfg(test)` : zéro code de test dans le
   binaire de production (le build `cargo +stable` de islansia-cava reste sans
   islansia-core).

**Correctif Master (2026-11-14, vérification P2-3)** : le clippy `+stable`
d'islansia-cava (`--all-targets -D warnings`, exigence du job CI passe 27) était
ROUGE sur 3 lints restés du refacteur P2-33 (l'agent P2-3 les signalait hors
périmètre) — corrigés à la racine : `ecrire_config` → `#[cfg(test)]` (helper de
tests ; la production appelle `nom_config_unique` + `ecrire_config_au`
séparément, main.rs:1182-1184, car le gestionnaire de signaux exige le chemin
AVANT la création) ; `VerrouPont.fichier` → `#[expect(dead_code)]` justifié (le
fd vivant EST le verrou flock, jamais lu) ; `sa_sigaction = sur_signal as
*const () as usize` (lint `function_casts_as_integer`). Rejoué : clippy cava
VERT, tests 30+4, fmt, workspace 248 verts inchangé.


# Passe 36 (2026-11-14) — Feuille de route, Phase 2 P2-4 : énergie distincte des couleurs

## 1. Constat avant (file:line, mesuré)

- **Où s'applique le plancher** : `islansia-cava/src/main.rs:103`
  (`MINIMUM_LUMINANCE = 0.08`) dans `energy_to_hex_oklch` (main.rs:263-302) :
  après OKLCH→sRGB linéaire, si `lum < 0.08` une bissection sur L remonte la
  couleur ; autorité miroir `islansia-core/src/color.rs:46-79`
  (`token_from_energy`, parité 112 vecteurs passe 22 — INTACTE).
- **Quel hex publie le silence** : `silence_payload()` (main.rs:357-369,
  devenu :378-393) publie `energy_to_hex_oklch(0.0)` = **#584973** (token
  planché, PAS du noir) sur les 4 zones et les 16 `band_colors`.
- **Dérivation Luau (formule exacte)** : `shell/island.luau:23-29`
  `hex_to_energy(hex) = (0.2126·r + 0.7152·g + 0.0722·b) / 255 · 100`
  (luminance Rec.709 gamma 0..100) ; `apply_colors` (island.luau:68-71)
  `raw = (hex_to_energy(tl)+hex_to_energy(tr)+hex_to_energy(bl)+hex_to_energy(br))/4`
  puis `fact.color_avg = smooth_avg(raw)` (EMA 0.35 montée / 0.12 descente,
  island.luau:37-43). **Mesuré sur le hex du silence** : hex_to_energy(#584973)
  = **31.07** → `color_avg ≈ 31` au silence → glow `opacity: color_avg * 0.04%`
  = 1.24 % (island.plm:335), pastilles `idx_dim = 30% + color_avg * 0.2%`
  (island.plm:561), barrette `bar_glow = 50% + color_avg * 0.5%` (island.plm:583)
  — jamais éteints (limite passe 22, audit conseil PROJECT_CONTEXT.md:1013).
- **Piège supplémentaire tranché** : le payload silence n'est écrit qu'UNE fois
  (mémoïsation passe 23) — une décroissance EMA (0.12/écriture) resterait figée
  à ~88 % de la valeur précédente : l'extinction au silence doit être un SNAP,
  pas un lissage.

## 2. Champ additif (contrat étendu, RESTE additif)

- `ColorsPayload.energy_avg: f64` (main.rs:153-160) : énergie moyenne 0..100
  AVANT le plancher — **moyenne des 4 énergies de zone** (`bands_to_colors`),
  les valeurs EXACTES qui entrent dans `energy_to_hex_oklch`, même normalisation
  que `bands` (max glissant + headroom). Les hex en sortent planchées, le champ
  garde l'entrée. `payload_vivant` : `energy_avg: avg(&energies)` (main.rs:374) ;
  `silence_payload` : `energy_avg: 0.0` (main.rs:386) — silence de MORT et
  silence de TRAMES NULLES publient 0 (trames nulles vivantes → bandes 0 →
  énergies 0, test dédié). L'empreinte de mémoïsation couvre le champ (test).
- **Parité OKLCH 112 vecteurs INCHANGÉE** : ni `energy_to_hex_oklch` ni
  `token_from_energy` ne sont touchés ; `parite_oklch_cava_core_zero_divergence`
  (main.rs:2016+) vert.
- **island.plm : AUCUN changement** (vérifié) : il consomme `fact.color_avg`
  déjà existant (glow :335, idx_dim :561, bar_glow :583) ; l'interface fact ne
  bouge pas, seul le PRODUCTEUR de color_avg change dans island.luau.

## 3. Consommation Luau (shell/island.luau:64-94)

`apply_colors` : `energy_avg` numérique présent → `ea > 0` : lissage EMA
inchangé (`smooth_avg(ea)`) ; `ea == 0` : **SNAP** — `avg_smooth = 0 ;
fact.color_avg = 0` (extinction immédiate, cf. piège mémoïsation) ; champ
ABSENT (pont ancien) → repli dérivation par hex INTACT (compat montante,
limite passe 22 conservée sur ce chemin). Affichage par bande : AUCUN
changement (bandes et `band_colors` consommés comme avant).

## 4. Sonde AVANT application ( Discipline : /tmp, scène renommée, bus privé )

`/tmp/sonde_p2_4/` — `sonde_p2_4.plm` (scene SondeP24) + luau copie MODIFIÉE
(≡ dépôt après application, `diff -q` identique) + palette.plm ;
XDG_DATA_HOME isolé (`$T/xdg-data`), bus D-Bus PRIVÉ (dbus-run-session),
socket propre, écran HDMI-A-2, payloads écrits atomiquement au contrat exact.
**TOUT PASSE (11/11)** : T0 boot sain (19 handlers, service files actif,
0 erreur runtime) ; T1 champ consommé (energy_avg=50 → color_avg 36.27 = EMA
0.35×3 exactement) ; T1b affichage par bande inchangé (band_0=77) ; T2 repli
hex actif (payload SANS energy_avg, #ffffff → color_avg 88.62) ; **T3 silence
(energy_avg=0, cava_alive=false) → color_avg == 0 EXACT** ; T4 re-vivance
après snap (23.1) ; T5a silence final == 0 EXACT ; T5b bandes retombées à 0 ;
T5c journal sain. PUIS application au dépôt, `--check` ×3 (island 124
properties/496 instructions inchangé, safe-mode, dock-maquette).

## 5. Gate complet (exact, 2026-11-14)

1. `cargo test --workspace --locked` → **248 verts** (191 core + 7 bin + 9 cli
   + 19 launcher + 3 rapport + 3 recuperation + 8 secours + 8 session).
2. settings → **14 verts** ; cava +stable → **38 verts** (34 unitaires = 30
   passe 33 conservés + 4 nouveaux passe 36 ; 4 intégration).
3. clippy ×3 → **clean** : workspace --all-targets -D warnings, settings,
   cava +stable --all-targets -D warnings (exigence passe 35).
4. fmt ×3 → **clean** (workspace, settings, cava +stable).
5. shellcheck ×7 + bash -n → **clean** ; validate_artifacts → **pass** (180
   risk_ids, 11 evidence) ; porte `test_validate_artifacts.py` → **11/11**.
6. `--check` ×3 → ok (island.plm 124 properties / 496 instructions / 104 rules
   / 60 zones — chiffres passe 35 inchangés ; safe-mode ; dock-maquette).
7. Harnais : test_config_bridge **TOUT PASSE (16/16)** ; test_cava_tmpfs
   **10/10** (P1/P2 écrivent des payloads SANS energy_avg → le repli hex est
   exercé par le harnais réel lui-même) ; test_moteur_titre **14/14** ;
   test_zones_clic **3/3**.
8. Binaire cava release reconstruit (+stable) et copié target/release.
   Île réelle (PID 79388) JAMAIS relancée ni tuée, lecture seule :
   `get color_avg` = 31.07, `get band_0` = 0, `get mode` = 1 — elle a
   hot-reloadé le Luau et répond ; **31.07 = valeur de repli hex exacte**
   (pont réel du bureau encore sur le binaire pré-36, sans energy_avg —
   compat montante démontrée en direct ; le snap 0 prendra le relais dès la
   relance du pont par le Master/l'utilisateur). Rien commité.

## 6. Limites honnêtes

1. **Le pont réel du bureau tourne encore sur le binaire pré-36** (PID 79347,
   lancé par session-manuelle hors de ce mandat) : tant qu'il n'est pas relancé,
   l'île réelle reste sur le repli hex (color_avg ~31 au silence). Le binaire
   target/release/islansia-cava EST à jour (release rebuild passe 36).
2. **Échelle de color_avg changée** (conséquence assumée du mandat « consommer
   ce champ plutôt que déduire l'énergie des hex ») : color_avg vaut maintenant
   l'énergie normalisée (0..100, max glissant) au lieu de la luminance gamma
   des hex — les coefficients .plm (0.04 % / 0.2 % / 0.5 %) sont INCHANGÉS :
   à pleine énergie le glow monte plus haut (~4 % au lieu de ~3 %) et les
   énergies faibles éclairent moins les pastilles ; calibration visuelle à
   réévaluer à l'usage, jamais par un coefficient caché.
3. **Quantification u8** : la luminance décodée d'un hex planché peut descendre
   à ~0.0792 (< plancher 0.08) — le plancher s'applique AVANT l'arrondi en
   octet de `linear_to_hex` ; comportement existant documenté par le test
   (tolérance 0.002), aucun changement du garde-fou.
4. Le chemin réel cava+pipewire reste couvert par le harnais test_cava_tmpfs
   (pont réel + mort + exit 5), pas par un unitaire — limite passe 22 inchangée.

# Passe 37 (2026-11-14) — Feuille de route, Phase 2 P2-5 : parcours serpent bandes/zones

Mandat (texte exact de la feuille de route) : « CAVA : vérifier et corriger les
bandes/zones du parcours serpent. Important. Livrable : Donner des tranches
distinctes aux zones conformément au parcours spécifié ; ajouter test
d'asymétrie/rampe et validation visuelle. Le Master couvre CI et le transport,
pas cette correction fonctionnelle précise. »

## 1. Constat — spec vs code, ligne par ligne (mesuré)

- **Parcours SPÉCIFIÉ** : `docs/spec/architecture-pleamar.md:141` — « Zones
  fixes à l'écran **(parcours périphérique, serpent de la bande 1 vers la
  16)** » avec la carte :144-148 — haut `[1][2][3][4][5]`, flancs
  `[6]/[8]/[10]` à GAUCHE et `[7]/[9]/[11]` à DROITE (de haut en bas),
  bas `[12][13][14][15][16]` ; et :151 — « L'île vit dans les bandes 2–4
  (haut-centre = la bulle), panels latéraux 6–11, dock/bas 12–16 ». Le
  serpent §5 répartit donc : bandes 1–5 en balayage haut gauche→droite,
  flancs alternés, bandes 12–16 en balayage bas gauche→droite.
- **Code ACTUEL** : `islansia-cava/src/main.rs:234-249` (`bands_to_colors`)
  — `top_left = avg(&bands[1..=3])` et `top_right = avg(&bands[1..=3])` :
  **la MÊME tranche haut** pour les deux zones hautes ; idem bas
  (`bands[11..=15]` pour BL **et** BR) ; les tranches latérales se
  contaminaient entre elles : `left = avg(&bands[5..=9])` incluait les
  bandes droites 7,9 et `right = avg(&bands[6..=10])` les gauches 8,10.
  Conséquence mesurée (test RED) : bande 0 (n° 1, coin du serpent) allume
  `[0,0,0,0]` — **morte** ; bande 4 (n° 5, coin) idem ; bandes 11/15
  indiscernables (BL == BR) ; rampe montante 10..80 sur les bandes 1..8 →
  zones `[33.6, 30.0, 12.6, 9.0]` : **TL > TR, sens d'asymétrie INVERSÉ** vs
  le serpent.
- **Câblage aval, SAIN et inchangé** : JSON → `island.luau:63-66`
  (`top_left→color_hl_*`, `top_right→color_hr_*`, `bot_left→color_bl_*`,
  `bot_right→color_br_*`) → facts plm (island.plm:58-74). **Verdict
  conseil confirmé** : audit Feuille_de_route:170/643/704 (« Les 4 zones du
  Color Engine sont de facto 2 », « copier-coller probable, contraire à §5,
  aucun test ne pin la distinction ») — NON CONFORME, correction prescrite
  (:667 « zones = vraies tranches du serpent (1–5, 6/8/10, 7/9/11, 12–16) »,
  :728 « test pin top_left ≠ top_right sur rampe d'énergie »).
- **TipSpectrum : CONFORME, inchangé** : spec 6.3 « 8 bandes CAVA dans la
  pointe gauche + 8 dans la droite » = plm:373-398 (band_0..7, pointe
  gauche, ancrées sur `edge_l(y)`) et :402-423 (band_8..15, pointe droite) ;
  `island.luau:100-115` publie `band_0..15` depuis `bands[1..16]`.

## 2. Correction (RED→GREEN documenté)

- `bands_to_colors` (islansia-cava/src/main.rs:234-272, doc du serpent
  intégrée) — tranches DISTINCTES conformes au parcours :
  `top_left = 0.7×avg(bandes 1–3) + 0.3×flanc gauche(6,8,10)` ;
  `top_right = 0.7×avg(3–5) + 0.3×flanc droit(7,9,11)` ;
  `bot_left = 0.7×avg(12–14) + 0.3×flanc gauche` ;
  `bot_right = 0.7×avg(14–16) + 0.3×flanc droit`. Les bandes de coin
  **1, 5, 12, 16 sont EXCLUSIVES** à leur zone ; les centres **3 et 14**
  (bulle/dock, :151) sont les frontières de dégradé partagées entre zones
  adjacentes (l'interpolation §5:152 reste du ressort du rendu) ; les 16
  bandes allument au moins une zone (aucune bande morte). Blend 0.7/0.3
  haut|bas ⊕ flanc CONSERVÉ (sémantique coin = tranche haut/bas + tranche
  de flanc, héritée du code) ; `energy_avg` = moyenne des 4 énergies de
  zone (passe 36) : définition inchangée, valeur suivie automatiquement.
- **RED** (avant correction, 4/5 nouveaux tests échouent exactement comme
  prédit) : `bande 0 … doit allumer la zone 0 : [0.0, 0.0, 0.0, 0.0]` ;
  `flanc droit ne fuit pas à gauche : [6.0, 6.0, 6.0, 6.0]` ;
  `zones [33.6, 30.0, 12.6, 9.0] ≠ attendu [28.0, 35.0, 14.0, 7.0]` ;
  `bande 0 (idx 0-based) n'allume aucune zone`.
- **GREEN** : `cargo +stable test cava` → **39 unitaires (34 + 5 nouveaux)
  + 4 intégration = 43 verts**, 0 échec.

## 3. Tests d'asymétrie/rampe et d'épinglage (5 nouveaux, main.rs tests)

1. `zones_serpent_quatre_coins_exclusifs` — bande 0→TL, 4→TR, 11→BL,
   15→BR (chacune : sa zone > 0, les trois autres == 0 EXACT).
2. `zones_serpent_flancs_exclusifs_gauche_droite` — bande 7 (droite) →
   TR/BR > 0, TL/BL == 0 ; bande 6 (gauche) → TL/BL > 0, TR/BR == 0
   (aucune contamination croisée).
3. `zones_serpent_rampe_montante_valeurs_exactes` — rampe 10..80 sur les
   bandes 1..8 : attendu `[28, 35, 14, 7]` recalculé À LA MAIN, `TR > TL`
   (le serpent traverse le haut L→R, la rampe montante culmine à droite) ;
   valeurs exactes à 1e-9.
4. `zones_serpent_rampe_descendante_asymetrie_inversee` — rampe 80..10 :
   `TL > TR` et `TL > BL > BR` (l'ordre des tranches suit le parcours dans
   les deux sens).
5. `zones_serpent_symetrie_et_aucune_bande_morte` — audio uniforme →
   `TL == TR` et `BL == BR` (la distinction est portée par les TRANCHES,
   pas un biais) ; chacune des 16 bandes allume au moins une zone.

## 4. Sonde AVANT/PENDANT (Discipline : /tmp, scène renommée, bus privé)

`/tmp/sonde_p2_5/run.sh` — `sonde_p25.plm` (scene SondeP25Serpent) + luau +
palette copiés sous /tmp, bus D-Bus PRIVÉ (dbus-run-session), XDG_DATA_HOME
isolé, écran HDMI-A-2, payloads écrits ATOMIQUEMENT au contrat exact ; île
réelle (PID 79388) et pont réel (PID 79347) JAMAIS touchés. **TOUT PASSE
(20/20)** : T1 rampe montante 10..80 → les 8 barres de la POINTE GAUCHE
s'allument dans l'ordre des tranches (`band_0=10 … band_7=80`), pointe
droite éteinte (`band_8=0`, `band_15=0`) — l'ordre 6.3 est le bon ;
T2 câblage zones JSON→facts (RGB normalisé 0..1 : `#ff2020`→`color_hl_R=1`
et `color_hl_G=0.1255`, `#20ff20`→`color_hr_G=1`, `#2020ff`→`color_bl_B=1`,
`#ffffff`→`color_br_R=1`) ; T3 rampe descendante → `band_0=80`, `band_7=10`
(ordre inversé) ; T4 pont RÉEL (binaire NOUVEAU, `ISLANSIA_CAVA_PROGRAM` =
faux cava trame constante `10;20;…;80;0…0`) : JSON au contrat (cava_alive,
16 bandes normalisées croissantes 10.42…83.33, bandes 8..15 nulles) ;
**T6 : les 4 hex de zone du pont réel == attendues recalculées
INDÉPENDAMMENT** (port python exact de `energy_to_hex_oklch`, clamp inclus)
depuis les énergies serpent [29.17, 36.46, 14.58, 7.29] →
`TL=#004ab0 TR=#0067b8 BL=#3247a6 BR=#4d478e` — EXACT. L'ancien mapping
aurait donné TL≈27.7 > TR≈23.96 (hexes différentes). Note de méthode : la
première tentative T6 comparait la luminance gamma Rec.709 des hex — NON
monotone en énergie à travers les teintes OKLCH ; le pin correct est
l'égalité des hex attendues (métrique autoritaire = le pipeline OKLCH lui-même).

## 5. Gate complet (exact, 2026-11-14)

1. `cargo test --workspace --locked` → **248 verts** (191 core + 7 bin + 9 cli
   + 19 launcher + 3 rapport + 3 recuperation + 8 secours + 8 session). Un
   1ᵉʳ passage a eu 1 échec core transitoire sous charge (tests superviseur
   132 s en parallèle) : re-passes ×2 **248/248 verts** — flaky de charge,
   aucun échec isolé reproductible.
2. settings → **14 verts** ; cava +stable → **43 verts** (39 unitaires
   = 34 conservés + 5 nouveaux passe 37 ; 4 intégration).
3. clippy ×3 → **clean** : workspace --all-targets -D warnings, settings,
   cava +stable --all-targets -D warnings (1 lint `useless_vec` du nouveau
   test corrigé à la racine).
4. fmt ×3 → **clean** (workspace, settings, cava +stable).
5. shellcheck ×7 + bash -n → **clean** ; validate_artifacts → **pass**
   (180 risk_ids, 11 evidence) ; porte `test_validate_artifacts.py` → **11/11**.
6. `--check` ×3 → ok (island.plm **124 properties / 496 instructions / 104
   rules / 60 zones — chiffres passe 35 inchangés, aucune scène touchée** ;
   safe-mode ; dock-maquette).
7. Harnais : test_config_bridge **TOUT PASSE (16/16)** ; test_cava_tmpfs
   **10/10** (pont réel = NOUVEAU binaire : transport tmpfs, silence,
   exit 5 tous verts sur le mapping corrigé) ; test_moteur_titre **14/14** ;
   test_zones_clic **3/3**.
8. Binaire cava release reconstruit (+stable) et copié target/release.
   Île réelle (PID 79388) et pont réel (PID 79347) JAMAIS relancés ni tués,
   lecture seule : `get color_avg` = 31.067 (repli hex, pont réel encore sur
   le binaire pré-36), `get band_0` = 0, `get mode` = 1, `get color_hl_R` =
   0.345 (hex silence #584973 — vieux mapping au repos). Rien commité.

## 6. Limites honnêtes

1. **Le pont réel du bureau tourne encore sur le binaire pré-37** (PID 79347,
   lancé par session-manuelle hors de ce mandat) : tant qu'il n'est pas
   relancé, l'île réelle affiche les zones de l'ANCIEN mapping. Le binaire
   `target/release/islansia-cava` EST à jour (release rebuild passe 37, prouvé
   par la sonde T4-T6).
2. **Les 4 zones ne sont pas encore peintes** : `color_hl/hr/bl/br_*` sont
   écrits (luau:63-66) mais AUCUN élément du `.plm` ne les consomme encore
   (seuls `color_avg` et `band_*` sont visibles) — le trapèze est peint
   `coal` + glow `accent`. La correction porte sur le CONTRAT (JSON + facts),
   conformément au mandat (« le Master couvre CI et le transport, pas cette
   correction fonctionnelle ») ; le rendu dégradé 4 zones (§5:152) est un
   écart visuel signé séparé (pas de shaders WGSL en pleamar 0.4.31).
3. **Bandes 3 et 14 partagées** entre zones adjacentes (frontières de
   dégradé) : choix assumé pour ne pas rendre muettes la bulle et le centre
   du dock ; les coins 1/5/12/16 restent exclusifs (épinglé). Une répartition
   alternative (centres à 0.5/0.5) changerait les valeurs exactes des tests 3
   sans changer les invariants (exclusivité, flancs, ordre de rampe).
4. **Flancs entiers par côté** (6,8,10 → gauche ; 7,9,11 → droite) au sein
   du blend 0.3 : le sous-équilibrage haut/bas D'UN flanc (6,8 vers TL vs 10
   vers BL) n'est pas modélisé — l'énergie de flanc est répartie
   uniformément entre la zone haute et la zone basse du même côté (héritage
   du blend d'origine, épinglé tel quel par les tests 2).


# Passe 38 (2026-11-14) — Feuille de route, Phase 2 P2-6 : MPRIS extrapolation/ré-ancrages

## 1. Constat chemin réel (mesuré, pas supposé)

- **L'extrapolation vit côté scène** : pleamar (amont épinglé 0.4.31, NON
  modifié) publie les faits `media.*` depuis MPRIS et ne relit `Position`
  que sur un rapport (PropertiesChanged/Seeked/NameOwnerChanged,
  `src/platform/mpris.rs:186,198-230`) ; le contrat amont est explicite
  (`mpris.rs:10-12`, « the scene carries it on with its own clock ») :
  l'extrapolation est le travail de la scène — `shell/island.luau`, ancre
  (`media.position` + `os.clock()·rate`) publiée 4×/s dans
  `fact.media_progress`, consommée par la barre `island.plm:750-754`.
- **`media.rs` toujours NON câblé** : grep passe 38 — zéro usage de
  `PositionEstimator` (media.rs:189), `SkipRule` (:100), `validate_seek`
  (:171), `ActivePlayerSelector` (:253) hors du module lui-même
  (`lib.rs:27` le déclare, aucun consommateur). Étiquette passes 20/31
  confirmée par mesure.
- **DÉCOUVERTE MAJEURE — les champs du service media n'émettent AUCUN
  événement vers la logique** : `logic_luau.rs:spread_service` (:595-672)
  met à jour le cache des faits/textes (`c.facts.insert`,
  `c.texts.insert`) et n'envoie que `ToRender::Fact` au rendu — JAMAIS
  `Event::Fact` (réservé aux faits écrits par une règle de scène et à
  `--say fact`, `render.rs:1229-1230`). Conséquence mesurée (sonde, §4) :
  les handlers `on("fact:media.position|length|playing|rate|title")` de
  island.luau n'ont JAMAIS tiré en production — l'ancre restait figée aux
  valeurs du boot (hors seeks via l'événement de scène `seek_to`, vivant
  lui) : **cause commune des quatre symptômes** du conseil (positions
  erronées, pause sur position non figée, longueur qui varie, reprise
  après suspend). La lecture est devenue un POLL-DIFF dans le tick 250 ms.
- **`os.clock()` saute avec le mur** (sonde dédiée : scène /tmp, SIGSTOP
  4 s du pleamar SONDE — jamais l'île réelle) : delta `os.clock` 5.150 s
  pour 5.205 s murales (dont 4 s STOP) → l'horloge Luau avance pendant une
  veille : la garde de reprise par ÂGE est valable (mesuré, pas supposé).

## 2. Gardes (`shell/island.luau` — le seul chemin réel, `island.plm` INTACT)

1. **Position aberrante REFUSÉE** (`plausible()` + `apply_position`) :
   non numérique, NaN, négative, > durée + marge (`POSITION_MARGIN_S = 5`)
   → refus, l'ancre courante est conservée, la barre ne saute pas.
   (Négatif : impossible via MPRIS — plafonné à 0 par pleamar,
   `seconds()` mpris.rs:120-121 — garde maintenue par défense.)
2. **Pause fige sur l'EXTRAPOLÉ affiché** (`apply_playing` branche pause) :
   l'ancre reprend la valeur extrapolée du moment (capped à la durée),
   jamais un re-ancrage qui ferait sauter la barre au passage en pause.
3. **Longueur seule ≠ réinitialisation** (`apply_length`) : un changement
   de longueur avec piste déjà chargée met à jour la borne SANS reset —
   la fraction se recale au tick (clamp01). La piste NOUVELLE est détectée
   par le TITRE (`text["media.title"]`, lu du même cache) via
   `new_track_progress()` : re-ancrage 0 + `restart_title()` (le handler
   dédupliqué de la passe 13 était mort lui aussi — la déduplication vit
   dans le diff du tick). `media.trackid` n'existe pas dans le vocabulaire
   pleamar 0.4.31 (`vocabulary.rs:138`).
4. **Reprise ré-invalide un ancrage préhistorique** (`apply_playing`
   branche reprise) : âge d'ancre > `CLOCK_JUMP_S = 30` → re-ancrage sur
   la dernière vérité MPRIS (fraîche au réveil : le rapport de statut
   re-lit Position, `mpris.rs:186`), jamais d'extrapolation depuis
   l'avant-veille.
5. **`apply_rate`** : re-ancrage sur la position AFFICHÉE avec l'ANCIEN
   débit (le nouveau s'applique à partir de maintenant — la barre ne
   saute pas ; l'ancien code re-ançait sur `media.position`, en arrière).
6. **Poll-diff** : le tick 250 ms compare `media.title/length/playing/
   rate/position` aux valeurs vues (`seen_*`) et passe chaque changement
   par la MÊME garde ; `now()`, `mpris_position()`, `media_title()` sont
   des locaux ré-assignables (le harnais déforme l'horloge et simule une
   vérité fraîche — production inchangée). Le log « piste chargée » ne
   dit jamais le titre (§20.1 r.8).

## 3. `crates/islansia-core/src/media.rs` (module non câblé — correct POUR le futur câblage)

`is_plausible` (fonction libre, miroir de `plausible()`,
`POSITION_TOLERANCE_MS = 5 000`), `resync_checked` (observation aberrante
refusée → `false`, estimation conservée), `set_duration` (borne seule,
base non réinitialisée), `resume_from_suspend` → `bool` (garde active sur
la reprise). 4 tests nouveaux, miroirs des scénarios du harnais
(refus/ancre conservée, longueur seule, plafond à la durée + immobilité en
pause, reprise aberrante refusée puis fraîche acceptée). Toujours NON
câblé — aucun consommateur (limite §7.5).

## 4. Harnais `scripts/test_mpris_gardes.sh` (NOUVEAU, 19 assertions)

**FAUX daemon MPRIS C/GIO** (`fake_mpris.c` compilé par le harnais,
propriétaire de `org.mpris.MediaPlayer2.sonde` sur le bus PRIVÉ
`dbus-run-session` — même mécanisme que le faux daemon KDE Connect de la
passe 30) : la chaîne réelle daemon→pleamar(facts)→poll-diff→gardes est
exercée BOUT-EN-BOUT, sans aucun vrai lecteur. Scénarios (résultats
staging PUIS dépôt identiques) :
- **B0** chaîne réelle : `media.player=sonde`, `media.playing=false`,
  `media.length=0` (le faux daemon est vu et lu) ;
- **G1** extrapolation en lecture (0.2087) ; positions 999 999 s et 210 s
  (> durée 200 + marge 5) REFUSÉES, ancre conservée (0.2137/0.2187 — le
  progrès continue doucement), 45 s acceptée (0.2275) ;
- **G3** longueur seule 200→201 : barre NON réinitialisée (0.2313 —
  l'ancien code donnait 0) ;
- **G2** pause : fige sur l'EXTRAPOLÉ (0.2338 > vérité fact 45/201 =
  0.2239) puis immobilité EXACTE (Δ = 0 sur 1.5 s) ;
- **G5** reprise : pos fraîche 75 s re-ancrée (0.3731), lecture repart
  depuis 75 sans reset (0.3818) ;
- **G4** nouvelle piste : pos 100 affichée (0.5012) puis titre B → barre
  repartie de ~0 (0.0037) — la position ne change PAS (fact inchangé,
  cas adverse) : seul le TITRE déclenche le reset ;
- **G6** reprise après veille : horloge déformée +3600 s (local
  ré-assignable `now()`), vérité fraîche simulée 90 s (`mpris_position()`),
  reprise RÉELLE (PlaybackStatus daemon) → re-ancré sur 90 (0.4627),
  âge ré-jeune (2.31 s vs 3600+) ;
- **santé** : 0 `runtime error` / `attempt to index` sur toute la session.

## 5. Discipline

Staging d'abord : `patcher.py` applique les gardes à une COPIE /tmp
(scène renommée `SondeMpris38`, `XDG_DATA_HOME` isolé, `--screen
HDMI-A-2`, bus privé) — **19/19 sur le staging AVANT application au
dépôt** ; puis le dépôt appliqué (diff staging↔dépôt prouvé identique) et
**19/19 sur les fichiers du dépôt**. Île réelle (PID 79388) et pont réel
(79347) JAMAIS relancés ni tués, lecture seule : après hot-reload,
`get media_progress` = 0, `get media.playing` = false, `get mode` = 1.
Rien commité.

## 6. Gate (vert, chiffré)

- `cargo test --workspace --locked` : **252 verts** (248 attendus + 4
  media.rs : 195 core + 7 bin + 9 cli + 19 launcher + 3 rapport +
  3 recuperation + 8 secours + 8 session)
- `cargo clippy --workspace --all-targets --locked -- -D warnings` : 0
- `cargo fmt --all -- --check` : clean
- settings : **14 verts** ; cava `+stable` : **43 verts** (39+4) +
  clippy stable vert
- shellcheck 0.11.0 ×**8** scripts (islansia.sh + 7, dont le NOUVEAU
  test_mpris_gardes.sh) + `bash -n` : clean
- `validate_artifacts.py` pass (180 risk_ids, evidence 11) + porte
  **11/11** (`test_validate_artifacts.py`)
- `--check` ×3 : island.plm **124 properties / 104 rules / 60 zones**
  (inchangé — le `.plm` n'est PAS touché par cette passe), safe-mode,
  dock-maquette : ok
- harnais : config_bridge **16/16**, cava_tmpfs **10/10**,
  moteur_titre **14/14** (pont adapté : la déduplication du titre vit
  dans le diff du tick — `last_title` n'existe plus), zones_clic **3/3**,
  mpris_gardes **19/19**

## 7. Limites honnêtes

1. **pleamar amont NON modifié** (épinglé) : ni la re-lecture de Position
   sur rapport (`mpris.rs:186`) ni l'absence d'événement service→logique
   (`logic_luau.rs:595-672`) ne sont corrigés amont — le poll-diff est le
   contournement côté dépôt ; si l'amont émet un jour `Event::Fact` pour
   les champs de service, les gardes `apply_*` restent le chemin unique
   (le diff devient redondant, jamais contradictoire).
2. **La veille RÉELLE (ACPI) n'est pas rejouée** (interdite sur la
   machine) : G6 déforme l'horloge via `now()` et simule la vérité
   fraîche ; la mesure SIGSTOP (§1) prouve que `os.clock` avance comme le
   mur, donc l'ÂGE détecterait une vraie veille — ce qui n'est pas prouvé,
   c'est le comportement du lecteur réel au réveil (publication d'état) ;
   un lecteur muet au réveil laisserait la barre extrapoler depuis la
   vérité d'avant la veille jusqu'au prochain rapport.
3. **Régression instantanée non expliquée par un seek** : non
   distinguable d'un vrai retour arrière (seek du lecteur) côté île —
   `media.trackid` n'existe pas dans le vocabulaire 0.4.31 ; une position
   0 spontanée est acceptée (garde 1 ne couvre que négatif/NaN/au-delà de
   durée+marge). Limite documentée, aucune heuristique inventée.
4. **`has_art`** : le handler `on("fact:media.art")` est mort pour la
   MÊME raison (champ de service texte) — hors périmètre P2-6, laissé en
   l'état, à traiter par le même motif poll-diff dans une passe dédiée.
5. **`media.rs` reste non câblé** : gardes correctes et testées, aucun
   consommateur réel (pleamar, binaire amont, reste le seul pont MPRIS de
   production).

# Passe 39 (2026-11-14) — Phase 2 P2-7 : multi-écran (évaluation « une instance par sortie »)

Mandat : évaluer l'isolation d'état par sortie (une instance pleamar par
sortie, facts/PID isolés) contre le store de facts GLOBAL amont entre les
copies de `screens: each` (mesuré passe 13, PROJECT_CONTEXT.md règle
accumulée). Livrable = évaluation fondée par sonde avec décision signée ;
l'implémentation pleine était optionnelle. **Passage SANS AUCUN
changement de code** : seuls les deux documents sont écrits ; l'île
réelle (PID 79388) et le pont réel (79347) n'ont JAMAIS été relancés ni
tués (lecture seule : `pgrep`).

## 1. Constats (file:line)

**Chemin réel actuel — UNE instance sur toutes les sorties :**
- `islansia.sh:8-10` : `SCENE_FILE=island.plm` unique ; `islansia.sh:215`
  : `exec pleamar --scene island.plm --no-hud` **sans `--screen`** — la
  scène demande `screens: each` (`shell/island.plm:25`) et pleamar pose
  une copie par sortie branchée ; `islansia.sh:12` : UN enregistrement
  `$STATE_HOME/pleamar.pid` (« pid start ») ; `islansia.sh:63-71` :
  `instance_alive` reconnaît UNE scène (grep `-Fqx island.plm` sur
  cmdline) ; `islansia.sh:148-164` : `check_no_shell_conflict` refuse
  tout `pleamar` de la même session (bus/affichage) — y compris la 2ᵉ
  instance que l'on lancerait soi-même ; `islansia.sh:167-179` :
  `wait_ready` interroge le stème unique `island` ; `islansia.sh:351` :
  `ISLANSIA_WATCHDOG=1` → `exec islansia supervise --scene-dir S
  --scene island.plm`.
- `crates/islansia-cli/src/supervise.rs:48-58,84` : le superviseur est
  MONO-scène (`ProcessCommand::new("pleamar", ["--scene", nom,
  "--no-hud"])`, une machine N0/N1/N2 pour un fichier).
- `scripts/session-manuelle.sh:84-103` : UN pont CAVA,
  `--output "$XDG_DATA_HOME/pleamar/island/state/colors.json"` (stème
  `island`).
- L'île réelle tourne en UN processus (pgrep 79388,
  `pleamar --scene island.plm --no-hud`) sur un bureau BI-écran
  (`kscreen-doctor -o` session réelle, lecture seule : DP-3 2560×1440
  géométrie 0,0 + HDMI-A-2 1920×1080 — même topologie que les mesures
  passe 13). **Le store de facts partagé est donc ACTIF aujourd'hui**
  (vitesse/fenêtre du titre = dernier écrivain, passe 13).

**Ce que fait `screens: each` (amont épinglé 0.4.31) :**
- `compiler.rs:4813-4830` : la déclaration compile N copies
  `Surface { screens: Screens::Number(k), instance: k }` (île : 4
  entrées — constaté par le warning amont de la sonde) ; à l'exécution,
  chaque `Screens::Number(k)` se matérialise sur la k-ième sortie
  disponible (« whatever the scene asks for »). Les facts sont UN store
  par PROCESSUS partagé par les copies (passe 13 : dernier écrivain
  gagnant ; `let`/`pointer.*` restent par copie à l'évaluation ;
  `shell/island.plm:244-246` porte le commentaire de la mesure).
- `lib.rs:74` : `--screen NAMES` — « all », ou sorties séparées par des
  virgules ; `lib.rs:291-308` : avec `screens: each`, la liste est
  distribuée copie k → nom k (« It is how two monitors are rehearsed »)
  ; « More copies than monitors asked for: that one does not appear » ;
  un seul nom → une seule copie affichée, les autres `Named([])`.

**Points de collision multi-instances (amont, cités) :**
- Socket `--say` : `$XDG_RUNTIME_DIR/pleamar/<stem>.sock`
  (`platform/mod.rs:620-630`) ; même stème → le nouveau NE meurt pas :
  « orders · another 'SondeP27' is already listening: this one answers
  to 'SondeP27-<pid>' » (`platform/mod.rs:493-515`, repli
  `<stem>-<pid>`).
- Dossier `files:` PAR STÈME : `platform/files.rs:9-23`
  (`dir_for(owner)` = `$XDG_DATA_HOME/pleamar/<owner>/`, owner = stème
  ; confiné sans `/` ni `..`, pin passe 21) → des stèmes distincts
  isolent colors.json ET state/config.json ; un stème partagé = UN
  état couleur/config pour toutes les îles.
- Notifications : `org.freedesktop.Notifications` est UN NOM par bus
  (`platform/notifications.rs:27-28`) pris avec
  `AllowReplacement | ReplaceExisting` (`:277-287`) : « The newest one
  takes the name … Whoever had it waits in the queue and gets it back
  when this one goes » → N îles sur un même bus = UNE seule reçoit les
  notifications (la plus récente), les autres affichent un hub vide.
- Mort d'une sortie : `wayland.rs:2238-2241` (`output_destroyed` →
  `outputs_changed` + `remove_from`) ; `remove_from`
  (`wayland.rs:981-997`) = `SheetGone` + retrait des couches posées —
  la surface de la copie meurt, le PROCESSUS vit ; `outputs_changed`
  (`wayland.rs:422-430`) ne fait qu'un repaint retardé (re-création
  observée empiriquement à la ré-apparition d'une sortie, §3).
- Pont CAVA : verrou PAR CIBLE canonique (passe 33) —
  `crates/islansia-cava/src/main.rs:814-820` (`cible_canonique` =
  canonicalize du `--output`, realpath du lien passe 23) + empreinte
  FNV-1a (`:780-794`) → `pont-<FNV>.lock` ; deux îles de stèmes
  distincts = deux cibles = deux ponts autorisés ; même stème = même
  colors.json = UN seul pont (second → erreur typée, exit 6) et UN
  état couleur partagé.

## 2. Méthode de la sonde 2 sorties (jamais le bureau réel)

Session PRIVÉE : `dbus-run-session -- kwin_wayland --virtual --socket
p27s --width 1920 --height 1080 --output-count 2 --no-lockscreen
--no-global-shortcuts --no-kactivities --exit-with-session <script>`
(méthode du banc `session_jetable.sh:576-578` + `--output-count 2`,
même logging Qt que le banc). `XDG_RUNTIME_DIR`, `HOME`, `XDG_*`
redirigés vers `~/.hermes/cache/scratch/sonde-p27/` — rien d'autre
n'est touché. Scène : COPIE renommée de l'île (`SondeP27.plm` +
`SondeP27.luau` même stème + `palette.plm`, aucune édition du
contenu) ; deuxième stème `SondeP27B` pour l'architecture « une
instance par sortie ». Sorties virtuelles confirmées par `kscreen-doctor
-o` DANS la session : `Virtual-0` (0,0) et `Virtual-1` (1920,0), deux
modes 1920x1080@60. Surfaces observées par le script KWin
(`workspace.windowList()`, méthode `kwin_fenetres` du banc) + logs
runtime pleamar. 4 runs (les 2 premiers : noms de sorties non capturés
— piège : le rapport de `kscreen-doctor` sort sur STDERR) ; le run 4
est complet. `kscreen-doctor output.X.disable/enable` FONCTIONNE dans
la session virtuelle (réponse « Disabling/Enabling output N ») —
c'est l'analogue mécanique du hotplug (`output_destroyed`, même chemin
wl_output).

## 3. Résultats de sonde (verbatim)

1. **État actuel (1 instance, `screens: each`) — 2 copies, une par
   sortie** : `A.log` : « render · surface 0 on Virtual-0 · 1920×128 ·
   scale 1 · 60 Hz » + « render · surface 1 on Virtual-1 · 1920×128 ·
   scale 1 · 60 Hz · copy 1 » ; KWin : 2 surfaces pleamar (une par
   sortie). Conforme au banc S1 (passe 17).
2. **Store de facts PARTAGÉ intra-processus (recalé passe 13)** :
   `--say SondeP27 "press hit_haut"` → réponse runtime « fact
   expanded: false → true / fact title_clip_px: 120.000 → 440.311 /
   fact title_fade_px: 15.360 → 19.968 » (un press = les règles d'UNE
   copie écrivent le store GLOBAL) ; `get expanded` = true puis false
   au 2ᵉ press (parité = livraison simple) ; `get title_clip_px` =
   120.00016. Les deux sorties virtuelles étant identiques (1920), le
   dernier écrivain n'est pas discernable PAR VALEUR ici — la preuve du
   mélange à largeurs différentes reste la mesure passe 13 sur le
   bureau réel (tl 864 vs 1152).
3. **Stores DISTINCTS entre processus** : instance B (stème distinct)
   : `--say SondeP27B "fact mode 2"` → `get mode` dans B = **2**,
   `get mode` dans A = **0**. L'isolation d'état « une instance par
   sortie » existe GRATUITEMENT au niveau processus.
4. **Primitive de lanceur par sortie VALIDÉE** : B lancée
   `--screen Virtual-1` → `B.log` : « render · surface 0 on Virtual-1
   » ; KWin : exactement 1 surface de B à (1920,0) sur Virtual-1 (3
   surfaces au total : A×2 + B×1).
5. **Piège amont documenté** : mauvais/absent nom de sortie
   (`--screen ""`, runs 1-3) → « warning: none of the monitors asked
   for ([Named([""]), …]) is plugged in; waiting for one to appear » :
   instance VIVANTE, ZÉRO surface, aucun échec au lancement. Un futur
   lanceur DOIT valider les noms avant de considérer l'île prête
   (`wait_ready` actuel ne voit aucune différence — mais il ne
   répondrait jamais au check `panel`).
6. **Même stème** : instance C (`SondeP27`) → log « orders · another
   'SondeP27' is already listening: this one answers to
   'SondeP27-382532' » (`mod.rs:504-508`) ; le propriétaire de
   org.freedesktop.Notifications devient C, puis REVIENT à B à la mort
   de C (arbitrage amont vérifié par GetNameOwner/GetConnectionUnixProcessID :
   382007 → 382349 → 382532 → 382349).
7. **Notifications entre deux instances de stèmes distincts** : owner
   = A au boot ; au lancement de B, owner = B (dernier preneur) —
   UNE seule île reçoit les notifications à la fois (file d'attente
   amont, `notifications.rs:277-287`).
8. **HOTPLUG (disable/enable kscreen-doctor, session virtuelle)** :
   - A (screens: each) : disable Virtual-0 → « render · surface 0
     gone; 1 left » PUIS « render · surface 2 on Virtual-1 » — la
     copie privée de sortie se re-matérialise sur la sortie restante ;
     enable Virtual-0 → « render · surface 3 on Virtual-0 · copy 1 » ;
     disable Virtual-1 → « surface 1 gone; 2 left » puis « surface 2
     gone; 1 left » ; enable Virtual-1 → « surface 4 on Virtual-1 ·
     copy 1 ». Le processus A répond `hello` à CHAQUE étape (jamais
     mort).
   - B (instance mono-sortie) : disable Virtual-1 → « surface 0 gone;
     0 left » (processus vivant, zéro surface) ; enable Virtual-1 →
     « surface 1 on Virtual-1 » — récupération AUTOMATIQUE sans
     redémarrage.
9. **Indépendance de panne** : kill -9 de A → `--say SondeP27` =
   « Connection refused » (A morte) ; `--say SondeP27B "get mode"` = 2
   (B vivante, état intact) ; KWin garde EXACTEMENT 1 surface (B sur
   Virtual-1). Symétriquement, en architecture ACTUELLE (1 processus),
   tuer le processus tue les DEUX îles ensemble (run 1 : windowList
   vide après kill de l'unique processus).

## 4. Décision signée

**DÉCISION : B — « une instance par sortie » DIFFÉRÉE (assumée,
2026-11-14, agent passe 39 P2-7).** Raisons :

1. **Le coût du statu quo est borné et le filet amont est BON.** Le
   store partagé ne corrompt que les facts de GÉOMÉTRIE écrits par les
   copies (titre : vitesse/fenêtre = dernier écrivain, passe 13) — pas
   l'état produit (mode, notifications, couleurs : écrits par la
   logique/le pont, uniques par processus). Le hotplug amont observé
   (§3.8) est robuste : copie migrante, récupération sans redémarrage,
   processus toujours vivant. Le vrai correctif amont (store par
   copie) est impossible sans fork de pleamar épinglé.
2. **« Le lanceur suffit » est FAUX.** Il faut : N enregistrements pid
   (`islansia.sh:12`, un seul), un `instance_alive` par cible
   (`islansia.sh:63-71`), l'exclusion des pids propres de
   `check_no_shell_conflict` (`islansia.sh:148-164` — sinon la 2ᵉ
   instance se fait refuser), N readiness (`islansia.sh:167-179`),
   l'énumération de sorties fiable (kscreen-doctor sort sur STDERR —
   piège réel de la sonde ; alternative D-Bus org.kde.KWin), et un
   superviseur multi-scènes (`supervise.rs:48-84` est mono-scène).
   Chaque point exige son test au standard gate de ce dépôt.
3. **Arbitrages PRODUIT à trancher avant d'écrire du code** (§5) :
   notifications (un nom par bus — quelle île parle ?), CAVA/config
   (un stème par sortie = N états couleur/config isolés mais N ponts
   et N projections ; un stème partagé = UN état partout mais des
   sockets `<stem>-<pid>` amont pour `--say`, donc `islansia.sh stop`
   ne saurait plus QUI arrêter).
4. **Risque de régression sur le chemin RÉEL** (l'utilisateur a un
   bureau bi-écran avec l'île en marche) disproportionné pour une
   passe d'évaluation ; la sonde prouve que la migration est
   faisable, pas qu'elle est triviale.

## 5. Préconditions listées pour la future implémentation (schéma proposé)

1. Énumération de sorties : `kscreen-doctor -o` (capture STDERR) ou
   D-Bus KWin ; VALIDATION des noms AVANT lancement (piège §3.5 :
   instance invisible sans erreur) ; readiness PAR instance sur le
   stème dérivé.
2. Stèmes dérivés par sortie (`island-<SORTIE>.plm/.luau` posés en
   staging au lancement) → isolation gratuite files/IPC/CAVA (§1) ;
   OU stème unique assumé (un état couleur/config partagé, arbitrage
   `--say` amont) — décision produit à signer en premier.
3. Notifications : une seule île propriétaire (constat §3.7) — soit
   accepté, soit un variant du Luau sans `sys.watch("notifications")`
   pour les sorties secondaires.
4. Lanceur : N records pid (format actuel conservé par cible),
   exclusion des pids propres du conflit-shell, stop/status N-cibles,
   hotplug = re-orchestration supervisée (le runtime couvre déjà
   survie + récupération, §3.8 ; le superviseur doit seulement
   RESPAWNER l'instance d'une sortie revenue).
5. Gate étendu : tests launcher/superviseur N-instances + banc jetable
   (S1 couvre déjà 2 sorties) ; la porte de release (passe 25) n'est
   pas concernée (aucune capacité compositeur revendiquée).

## 6. Gate (réduit — AUCUN code changé, déclaré explicitement)

Passage DOCUMENTAIRE + sonde : `git status` ne montre aucun fichier de
code modifié par la passe 39 (les modifications listées sont celles
des passes 18-38, non commitées — ne JAMAIS committer). Gate réduit
exigé et exécuté :
- `python3 scripts/validate_artifacts.py` : pass
- `pleamar --check shell/island.plm` + `shell/safe-mode.plm` +
  `shell/dock-maquette.plm` : ×3 ok
- Les 5 harnais rapides : config_bridge **16/16**, cava_tmpfs
  **10/10**, moteur_titre **14/14**, zones_clic **3/3**,
  mpris_gardes **19/19**
(chiffres détaillés en fin de passe). Aucun cargo/clippy/fmt requis :
aucun `.rs`/`.toml` touché.

## 7. Limites honnêtes

1. Sorties virtuelles IDENTIQUES (1920×1080 ×2, `--output-count 2`) :
   le dernier écrivain du store partagé n'est pas discernable par
   valeur dans cette sonde ; la preuve du mélange à largeurs
   différentes reste la mesure passe 13 (bureau réel, DP-3 vs HDMI).
2. Le hotplug PHYSIQUE (brancher/débrancher un moniteur) n'est pas
   rejoué : `kscreen-doctor disable/enable` emprunte le même chemin
   wl_output (`output_destroyed`, `wayland.rs:2238`) mais le contexte
   DRM réel peut différer (non mesuré).
3. Le pont CAVA n'a pas tourné dans la session virtuelle (pas de
   audio) : le verrou par cible canonique est cité du code
   (`main.rs:814-820`) + tests d'intégration passe 33, non re-probé
   ici.
4. L'isolation `files:` par stème est un constat de code
   (`files.rs:9-23`) sans empreinte disque dans la sonde (les îles
   ne font que LIRE colors.json — aucun dossier créé).
5. Le rendu pixel n'a pas été capturé : les preuves sont les logs
   runtime amont (surfaces/sorties/gone/left, verbatim), la windowList
   KWin et les réponses `--say` — suffisantes pour l'état et la
   survie, pas pour une vérification visuelle.
6. Le stderr du dbus-daemon de la session virtuelle porte « Cannot
   initialize inotify: Too many open files » (warn inoffensif constaté,
   aucun effet observé sur les sondes).

# Passe 40 (2026-11-14) — Phase 2 P2-8 : `doctor` vérifie réellement la version pleamar

## 1. Constat (file:line)

- `islansia.sh` (avant passe : lignes 375-381, aujourd'hui 437-443) : le cas
  `doctor)` exécutait `cli doctor`, puis `pleamar --check "$SCENE_FILE"`
  (syntaxe seule), puis imprime INCONDITIONNELLEMENT
  `{"scene_syntax":"accepted_only_after_version_verification"}` — aucune
  comparaison de version nulle part dans la commande.
- La CLI ne vérifie rien non plus : `crates/islansia-cli/src/main.rs:126-140`
  (`Command::Doctor`) ne produit que détection/snapshot/workspaces.
- `versions.lock` lu EN ENTIER (79 lignes) : `[pleamar]` porte
  `runtime_version = "0.4.31"`, `commit = "0fe8d911f3c06542022bc9ccdbe60a7204e11eb6"`,
  `language_version = "0.4"`, `runtime_version_basis = "Cargo.toml_au_commit_epingle"` ;
  autres pins : marea_plm `d0cad02814f761531cd3a365ac48e549df03f8b0`,
  pleamar_wm `c7776d4323dfc006cb19aef54c375ef63c293eca`,
  denial `c96375a190a200b6343868afc42d4492b6badb9d`, kde_plasma `6.7.5`,
  hyprland, quickshell (désactivé), toolchains rust (1.63/1.65).
- Sortie réelle du binaire épinglé (mesurée) :
  `~/Téléchargements/Islansia-amont/pleamar/target/release/pleamar --version`
  → `pleamar 0.4.31 · language 0.4`, exit 0 — **sans commit**.
- `debug_report.rs:26` (`include_str!("../../../versions.lock")`) et :55-61
  (`champ_section` runtime_version/commit) : le CLI ANNONCE les pins avec
  lesquels il a été compilé, il ne compare jamais un binaire.
- Le seul comparateur réel du dépôt était le banc :
  `session_jetable.sh:609-611` (`version=$(…)`, `sed -n … runtime_version …`,
  `[[ $version == "pleamar $attendue · "* ]] || fail`).
- **Preuve du mensonge reproductible** : faux pleamar (`--version` →
  `pleamar 0.4.99 · language 0.4`) résolu par PATH + CLI stub → l'ancien
  doctor répond `{"scene_syntax":"accepted_only_after_version_verification"}`
  **exit 0**. La promesse dépassait le code (contraire à §20.1 r.4).

## 2. Choix : A (vérification réelle), B écarté

- **A retenu** : la commande de version existe, est instantanée et lecture
  seule — la reformuler (B) aurait détruit l'information au lieu de la
  produire. `doctor` exécute maintenant `pleamar --version` (timeout 5 s)
  sur le binaire résolu par `command -v pleamar` (même résolution que
  `launch:347`), lit `[pleamar] runtime_version` (+ `language_version`)
  dans `versions.lock` et n'annonce l'acceptation que si la comparaison a
  EU lieu et réussi — fail-closed : tout échec de comparaison est un refus,
  jamais « vérifié » sans comparaison.
- **Sémantique d'exit (décision documentée)** : match → exit 0 ; mismatch →
  `refused_version_mismatch` exit 2 (famille `fail`, refus aligné sur le
  comportement EXISTANT : un `--check` refusé sortait déjà non-zéro sans
  « accepted », via set -e) ; indéterminé (lock absent/illisible, sortie
  `--version` non conforme ou muet > 5 s) →
  `version_verification_indeterminate` + raison, exit 2 ; binaire absent →
  `not_validated_pleamar_absent` exit 0 (comportement inchangé : constat,
  pas une prétention). `cli doctor` et le gate `--check` restent inchangés.

## 3. Avant/Après (verbatim)

- AVANT (faux pleamar 0.4.99, ancien code) :
  `{"scene_syntax":"accepted_only_after_version_verification"}` exit 0.
- APRÈS (match réel — binaire épinglé, doctor réel du bureau, lecture seule,
  workspaces Get) :
  `{"scene_syntax":"accepted_only_after_version_verification","version_found":"0.4.31","version_expected":"0.4.31","language_found":"0.4","language_expected":"0.4"}`
  exit 0.
- APRÈS (mismatch 0.4.32) :
  `{"scene_syntax":"refused_version_mismatch","version_found":"0.4.32","version_expected":"0.4.31","language_found":"0.4","language_expected":"0.4"}`
  exit 2.
- APRÈS (versions.lock absent) :
  `{"scene_syntax":"version_verification_indeterminate","reason":"versions.lock absent ou runtime_version illisible"}`
  exit 2.
- APRÈS (binaire absent, branche inchangée) :
  `{"scene_syntax":"not_validated_pleamar_absent"}` exit 0.

## 4. Harnais `scripts/test_doctor_version.sh` (NOUVEAU, 7 scénarios)

- Faux pleamar injectés par PATH (aucun binaire amont requis : tourne
  partout, CI sans Wayland incluse), CLI stub via `ISLANSIA_CLI` (la phase
  `cli doctor` réussit sans Rust ni compositeur), dépôt COPIÉ sous /tmp
  (le dépôt n'est jamais modifié). Invariant transversal : JAMAIS
  d'« accepted » sur un exit non nul.
- T1 match (0.4.31/0.4.31 → accepted + valeurs verbatim, exit 0) ; T2
  mismatch runtime (0.4.32 → refused verbatim, exit 2) ; T3 garbage (sortie
  non conforme → indeterminate, exit 2) ; T4 délai (`exec sleep 30` → le
  `timeout 5` du doctor coupe, → indeterminate, exit 2) ; T5 absent
  (not_validated_pleamar_absent, exit 0 — skip honnête si un pleamar réel
  traîne dans /usr/bin sur la machine du gate) ; T6 versions.lock absent
  (indeterminate, exit 2) ; T7 language (runtime OK, language 0.5 vs 0.4 →
  refused, exit 2).
- Résultat : **7 pass / 0 échec**.

## 5. Gate (vert, chiffré)

- `shellcheck` + `bash -n` : `islansia.sh scripts/*.sh` — **9 fichiers**
  (le 9ᵉ est le NOUVEAU `test_doctor_version.sh`), 0 avertissement.
- `python3 scripts/validate_artifacts.py` OK (risk_evidence_linked 11 =
  porte 11/11) + `python3 scripts/test_validate_artifacts.py` OK (la porte
  se teste elle-même).
- `--check` island/safe-mode/dock-maquette (binaire épinglé) : ×3 ok.
- Les 5 harnais rapides : config_bridge **TOUT PASSE** (16), cava_tmpfs
  **TOUT PASSE** (10), moteur_titre **TOUT PASSE** (14), zones_clic **3/3**,
  mpris_gardes **TOUT PASSE** (0 échec ; 18 lignes `^PASS` + la ligne finale
  « TOUT PASSE » = les 19 comptées passe 38 — mesuré, pas de mémoire).
- Doctor réel de bureau exécuté en LECTURE SEULE (détection + Get
  workspaces, jamais une méthode d'état) : match verbatim, exit 0 ; île
  réelle jamais relancée (PID 79388 vivant, `--say island "get mode"` → 1).
- Aucun `.rs`/`.toml` touché : **AUCUN cargo/clippy/fmt requis**.

## 6. Limites honnêtes

1. Le COMMIT épinglé n'est pas comparable depuis `doctor` : la sortie réelle
   de `--version` (« pleamar 0.4.31 · language 0.4 ») ne déclare pas le
   commit — la provenance reste vérifiée par le banc (checkout du pin) et
   par CI (`test "$(git rev-parse HEAD)" = "$commit"`, ci.yml:103).
2. `language_version` n'est comparée que si les DEUX sources la déclarent ;
   sinon le JSON porte `"language_version_compared":false` — honnêteté
   partielle assumée, `runtime_version` reste la clé du pin.
3. Le T5 du harnais se SAUTE honnêtement si un pleamar réel traîne dans
   /usr/bin (le gate ne doit jamais dépendre d'un état machine).
4. Le `timeout 5` de `--version` est une garde anti-blocage du diagnostic,
   pas une mesure de performance.
5. Le harnais doctor est gate-local (comme mpris_gardes) : non ajouté à la
   CI (le glob `ci.yml:37-38` le couvre pour shellcheck/bash -n) ; l'ajouter
   au job `core-et-artefacts` est une suite possible.
6. La vérification porte sur le binaire que la résolution PATH choisit —
   la même que `launch` utilisera : un lock à jour et un binaire ailleurs
   dans le PATH ne sont pas détectés comme différents… ils SONT détectés
   comme différents si leur `--version` diverge, c'est exactement le but.

# Passe 41 (2026-11-14) — Feuille de route, Phase 2 P2-9 : CAVA par le chemin officiel launch/stop

## 1. Constats (avant, file:line)

- `islansia.sh` ne lançait PAS `islansia-cava` : `launch_shell` (islansia.sh:193-234
  avant la passe) ne spawnait que pleamar + record `pleamar.pid`. Le SEUL pont réel
  du bureau était lancé par `scripts/session-manuelle.sh:84-103` (tmpfs
  `$XDG_RUNTIME_DIR/islansia-cava` + lien symbolique `state`→tmpfs + lancement en
  arrière-plan + `trap 'kill $CAVA_PID' EXIT`).
- Ce trap était déjà INOPÉRANT : l'`exec "$ROOT/islansia.sh" launch` final
  (session-manuelle.sh:139) remplace le shell sans exécuter les traps, et le trap
  cava (ligne 102) était de toute façon ÉCRASÉ par les traps des lignes 128/135 —
  le pont réel (79347) vivait donc en orphelin sans propriétaire.
- `stop` (`stop_islansia`, islansia.sh:284-311) ne visait que pleamar (drapeau
  `supervisor.stop` + record pid) ; `status`/`doctor` n'annonçaient rien du pont ;
  `islansia supervise` (supervise.rs, passe 19) ne connaît pas cava non plus.
- Contrat du pont (lues, non supposées) : `--output CHEMIN` / `--output=` /
  `ISLANSIA_CAVA_OUTPUT` (islansia-cava/src/main.rs:844-861) ; verrou exclusif PAR
  CIBLE canonique (main.rs:863-1216) ; second pont → exit 6 `EXIT_PONT_DEJA_ACTIF`
  AVANT toute écriture (main.rs:1214, message stderr « déjà actif ») ; exit 5
  `EXIT_MORT_CAVA` (relances épuisées, main.rs:604-607) ; exit 1 (config
  impossible) ; cava spawné `<programme> -p <conf>` stdout pipé (main.rs:1138-1151)
  ; trames ascii 16 valeurs « ; » (main.rs:175-184) — un cava MUET n'écrit JAMAIS
  colors.json (preuve C1 passe 33, tests/concurrence.rs:249-251).
- Contrainte de contrat du banc : `session_jetable.sh` vérifie les sorties de
  launch/status/stop AU MOT PRÈS (`verifier` = `[[ $3 == "$4" ]]`, :58-61 ;
  A1b/A1h/A1k/A3c/A4c/A5b/A5e) et copie `islansia.sh` SEUL dans son arbre factice
  (`copier_arbre`, :157) — d'où trois règles de conception : constats du pont sur
  STDERR, stdout de launch/status/stop EXACT, mécanique tmpfs INLINE dans
  islansia.sh (une lib sourcée manquerait dans l'arbre copié et casserait A9).

## 2. Choix : le lanceur normal (A retenu), pas le superviseur Rust (B écarté)

- **A** : `launch` (voie non-watchdog) démarre le pont APRÈS la readiness
  (`demarrer_pont`), le garde comme ENFANT D'ARRIÈRE-PLAN du lanceur à sortie
  détachée (`>/dev/null 2>&1` — règle passe 18), écrit un record `pont.pid` 0600
  « pid instant cible » (même genre que `pleamar.pid`), le nettoie à CHAQUE sortie
  du lanceur (`stop_child` des traps → `arreter_pont` D'ABORD ; mort naturelle de
  l'île → `arreter_pont` après reap) et `stop` l'arrête EN PREMIER (ordre
  pont→pleamar ; délai court 2000 ms via le 4ᵉ paramètre de `terminate` — le pont
  meurt par signal dès son TERM, passe 33 ; le délai ne s'applique qu'à un pont
  figé). `status`/`doctor` montrent l'état du pont si le record existe.
- **B écarté** : `ISLANSIA_WATCHDOG=1` → `exec islansia supervise` — la readiness y
  est gérée côté Rust APRÈS l'exec, jamais côté bash, et le mandat exige le pont
  APRÈS readiness → la voie supervisée ne démarre PAS le pont (documenté dans
  `launch_watchdog` + aide) ; tout record laissé par un launch précédent reste
  réconcilié par stop/status/doctor. **Aucun changement Rust requis** (mandat
  point 5 : le couple launch/stop suffit).
- **session-manuelle.sh** : son bloc cava est supprimé et délègue à `launch` (elle
  fait déjà `exec islansia.sh launch`) — la mécanique tmpfs+symlink vit dans
  `islansia.sh::preparer_cible_cava`, EN UN SEUL ENDROIT : l'option « fonction
  commune sourcée par les deux scripts » du mandat a été écartée parce que
  `copier_arbre` du banc copie islansia.sh SEUL (une source manquante ferait
  échouer tout launch d'arbre copié). Ce n'est NI duplication NI extraction : un
  seul propriétaire.
- **Tolérance « pont déjà actif »** : exit 6 dans la fenêtre de 500 ms = constat
  stderr « détenu hors de ce lanceur », PAS un échec (launch continue, l'île
  tourne, les couleurs continuent) ; un pont vivant identifié PAR LE RECORD
  (launch précédent dont le lanceur est mort) est ADOPTÉ : constat « enregistré
  ici : pid N », démarrage inutile, record conservé, stop le nettoiera.
- **Absence du binaire** : constat stderr, launch continue (mandat : constat, pas
  de crash) ; `ISLANSIA_CAVA` explicite est honoré MÊME cassé (code 2 → constat
  dédié, jamais de repli silencieux derrière une surcharge), sinon
  `$ROOT/target/release/islansia-cava` puis PATH.
- **status/doctor** : stdout de `status` reste EXACT (contrat banc) — l'état du
  pont va sur STDERR ; `doctor` gagne une dernière ligne JSON `{"pont":{…}}`
  additive avec codes de sortie PRÉSERVÉS (0 match / 2 refus, `exit` explicite —
  harnais passe 40 repassé 7/7).
- **Survie prouvée** (mandat point 5) : un enfant d'arrière-plan d'un shell bash
  NON interactif ne reçoit aucun SIGHUP à la mort du lanceur — S4 du harnais :
  SIGKILL du lanceur → pont et île SURVIVENT (orphelins), record intact ; S5 : le
  launch suivant ADOpte le pont par son record. Mécanisme minimal retenu : `&` +
  redirection — ni nohup, ni setsid, ni disown (rien de plus à prouver, rien de
  plus à maintenir).

## 3. Harnais `scripts/test_launch_cava.sh` (NOUVEAU, 51 assertions)

- Banc hermétique /tmp PAR SCÉNARIO : dépôt COPIÉ (islansia.sh + versions.lock),
  HOME/XDG/XDG_RUNTIME_DIR isolés, WAYLAND_DISPLAY et DBUS_SESSION_BUS_ADDRESS
  DISTINCTS de la session réelle (check_no_shell_conflict voit une autre session —
  l'île réelle n'est ni un conflit ni une cible) ; faux pleamar par PATH
  (readiness « pid N panel 1920×128 », cmdline PRÉSERVÉE — jamais `exec sleep`,
  règle passe 19 — traîne 3 s après son TERM pour rendre l'ordre observable) ;
  VRAI binaire islansia-cava release du dépôt ; faux cava à TRAMES RÉELLES
  (16 valeurs « ; », borné ~15 s, pid signalé) → le Color Engine tourne pour de
  vrai DEPUIS CE CHEMIN ; CLI stub (doctor sans Rust ni compositeur).
- **S1 nominal (22)** : launch → record `pont.pid` 0600 + format pid+instant+cible
  + pont vivant dont la cmdline porte exactement `--output <state>/colors.json` +
  symlink `state`→cible + cible 0700 + colors.json dans le tmpfs (cava_alive:true,
  16 bandes, energy_avg>0, heartbeat) + stdout `{"ready":true,"readiness_ms":N}`
  exact + status exact + ligne pont sur stderr + doctor (exit 0, scene_syntax
  inchangé, pont vivant+cible) ; stop → ORDRE PROUVÉ (pont mort pendant que
  l'île traîne 3 s après son TERM) + stdout `{"stopped":true}` exact + pont mort +
  île morte + records retirés.
- **S2 déjà actif (8)** : pont titulaire lancé HORS du lanceur → launch prêt,
  constat exit 6, AUCUN record, titulaire intact, couleurs continues ; stop
  `{"stopped":true}` sans toucher le titulaire.
- **S3 cava absent (7)** : ISLANSIA_CAVA cassé → launch prêt, constat affiché,
  aucun record ; status sans ligne pont ; doctor `{"recorded":false}` ; stop
  no-op propre.
- **S4/S5 survie + adoption (12)** : SIGKILL du lanceur (pid disparu/récolté
  confirmé) → pont + île SURVIVENT, record intact ; île tuée → le launch suivant
  ADOpte le MÊME pont (constat, record inchangé) puis stop nettoie pont puis île.
- **S6 (2)** : stop sans aucun enregistrement = exit 2 inchangé.
- Discipline : staging /tmp d'abord (51/51), PUIS application au dépôt, diff
  prouvé identique (3 fichiers), re-run DEPUIS le dépôt 51/51.

## 4. Gate (vert, chiffré)

- `shellcheck` + `bash -n` : `islansia.sh scripts/*.sh` — **10 fichiers** (le 10ᵉ
  est le NOUVEAU `test_launch_cava.sh`), 0 avertissement.
- `validate_artifacts.py` pass (risk_evidence_linked 11) +
  `test_validate_artifacts.py` 11/11 (la porte se teste elle-même).
- `--check` ×3 (binaire épinglé) : island 124 properties / 496 instructions
  (inchangé — aucune scène touchée), safe-mode, dock-maquette.
- Les 6 harnais rapides : config_bridge **TOUT PASSE**, cava_tmpfs **TOUT PASSE**
  (10), moteur_titre **TOUT PASSE** (14), zones_clic **3/3**, mpris_gardes
  **TOUT PASSE**, doctor_version **7/7** (exécuté via `bash` — mode 644
  préexistant de la passe 40, non touché).
- `test_launch_cava` : **51/51** (staging ET dépôt).
- Aucun `.rs`/`.toml`/`.plm`/`.luau` touché — preuve par mtime : les fichiers de
  la passe 41 sont `islansia.sh` + `scripts/session-manuelle.sh` +
  `scripts/test_launch_cava.sh` (10:30-10:31) ; les `.rs`/`.toml` listés par git
  status datent des passes antérieures (04:59-08:21) → **AUCUN cargo/clippy/fmt
  requis**.
- Île réelle (79388), son pont réel (79347) et son lanceur (79337) JAMAIS lancés,
  tués ni relancés — vérifiés vivants en LECTURE SEULE après gate (`get mode` → 1,
  `get expanded` → false).

## 5. Limites honnêtes

1. La voie supervisée (`ISLANSIA_WATCHDOG=1`) ne démarre pas le pont : avec la
   supervision Rust active, l'île tourne sans pont tant qu'aucun launch non
   supervisé n'a posé de record — cohérent avec le mandat (readiness côté Rust) ;
   stop/status/doctor réconcilient tout record.
2. **Le test RÉEL sur le bureau n'a PAS été fait** — `islansia.sh launch` contre
   wayland-0 toucherait la session réelle (interdit) ; la preuve bout-en-bout vit
   dans le harnais (faux pleamar + VRAI pont + VRAI Color Engine). À la première
   relance réelle de l'île par launch, le pont réel actuel (79347, détenu hors du
   lanceur, même cible canonique /run/user/1000/islansia-cava) provoquera le
   constat « déjà actif » prévu — comportement conçu et testé en S2 ; il restera
   propriétaire jusqu'à son arrêt manuel.
3. La fenêtre de 500 ms n'attrape que les refus immédiats (exit 6/1) ; un pont qui
   meurt PLUS TARD (exit 5, relances épuisées) laisse un record périmé jusqu'au
   prochain stop/launch — réconciliation assumée, JAMAIS de polling bash (décision
   passe 19 : pas de boucle dans le lanceur).
4. Le message « Processus arrêté » que bash imprime pour les jobs d'arrière-plan
   du harnais est cosmétique (sonde dédiée : les jobs sont en état S ; le rapport
   apparaît même pour un simple `sleep 30 &` dans cet environnement) — les
   assertions vérifient /proc directement.
5. Pont et lanceur partagent le sort sur les voies douces (traps, stop, mort de
   l'île) ; un SIGKILL du lanceur laisse pont+île orphelins jusqu'au stop (S4/S5
   le prouvent, le nettoyage suit le record) — un pont jamais réclamé continue
   d'écrire dans le tmpfs et de lire l'audio : `stop` reste LA sortie propre.
6. `test_doctor_version.sh` reste en 0644 (état préexistant de la passe 40,
   exécuté via `bash`) — non touché par la passe 41.

# Passe 42 (2026-11-14) — Phase 3 P3-1 : mesure du format brut CAVA (i16 vs u16)

## 1. Constat (file:line)

- L'hypothèse du conseil (PROJECT_CONTEXT.md:1347, section datée — conservée
  comme citation) cible un « décodage en `i16` ». **Le chemin de production
  n'en contient AUCUN** : `crates/islansia-cava/src/main.rs` — CONFIG_CAVA
  (`data_format = ascii`, `channels = mono` — :131-143 avant passe,
  :143-155 aujourd'hui ; doc-comment mesure :130-142) et `parse_cava_line`
  (:173-190 avant passe, :185 aujourd'hui) parse du TEXTE en `f64` ; aucun
  `i16`/`u16` dans tout le crate. L'UNIQUE décodage 16 bits du dépôt vit
  dans `crates/islansia-core/src/cava_bridge.rs` (`decode_frame` :175
  aujourd'hui : `i16::from_le_bytes` + `unsigned_abs()` + normalisation
  /32767).
- **Chemin NON vivant** : `pub mod cava_bridge` (`islansia-core/src/lib.rs:14`)
  mais AUCUN appelant de `start_bridge`/`ColorBuffer` hors du module (grep
  `crates/` tout compris = zéro) ; le pont réel du bureau (pid 79347) est
  `target/release/islansia-cava` (cmdline vérifiée lecture seule).
  Corroboration : audit PROJECT_CONTEXT.md:1074 — « le runtime réel utilise
  le binaire JSON ». Le commentaire de `CAVA_CONFIG` (core) affirmait
  « sortie brute **signée** » : c'était l'hypothèse à mesurer, pas un fait.
- La config de core demande `bit_format = 16bit` SANS `data_format` (→
  binaire, doc embarquée :165-166) et SANS `channels` (→ stéréo par défaut).

## 2. MESURE (méthode, résultats verbatim, degré de preuve)

**Méthode SÛRE** : cava 0.10.2-7.fc44 (`cava -v`, `rpm -q`) lancé avec
l'entrée `method = fifo` (`source` = fifo du banc, écrivain sinus) — AUCUNE
connexion PipeWire, aucun sink créé, aucun son joué, aucun état audio de
session touché ; banc entier dans le scratch auto-purgé, cava tué au timeout.
Le mécanisme est celui du CI amont (`example_files/test_configs/non_zero_test` :
fifo + `/dev/urandom` → trames non nulles, exit 0 — rejoué verbatim sur cette
install, exit 0). Signal connu : sinus pleine échelle 440+4400 Hz s16le
stéréo écrit au rythme réel ; `draw_and_quit = 120` borne le dessin.

- **ascii (chemin de production)** — 16 entiers NON NÉGATIFS par trame,
  « ; » séparés, « \n » terminés ; sensibilité ×10 → max = **1000 exactement**
  (= `ascii_max_range`, doc :171-172 « range will run from 0 to value »).
  Config production VERBATIM (channels=mono) + sinus : 1515 trames, **0/60
  miroir** (ordre ascendant graves→aigus), pics aux bandes ~6 et ~13 (440 et
  4400 Hz), **0 négatif**.
- **binaire 16bit (format du décodage i16 de core)** — 16 × u16 LE (32
  octets/trame) NON SIGNÉS : sinus pleine échelle → max **42942**, **10,5 %
  des valeurs ≥ 32768** ; bruit saturé (sens ×10, autosens) → max **65535**,
  **36,9-37,1 % ≥ 32768** ; relues comme i16 : **710/1924 valeurs
  négatives** sur la capture saturée.
- **Pièges mesurés en plus** : défaut `channels` = STÉRÉO → barres EN MIROIR
  graves au centre (**60/60 trames miroir** sans `channels = mono` ; doc
  embarquée :153-154 « 'stereo' mirrors both channels with low frequencies
  in center ») ; un échappement final « `\x1b]0;cava\x07` » (9 octets) peut
  terminer le flux quand cava est tué (les lignes non numériques du parseur
  ascii l'ignorent déjà).
- **Source de la version installée exacte** (SRPM fc44 téléchargé, extrait) :
  `output/raw.c:8-19` — `int16_t buf_16` mais `f_limited` borné à `2^16-1`
  AVANT écriture de 2 octets → le motif d'octets est celui du u16 non signé
  (jamais de négatif sémantique). La doc embarquée « '16bit' (0-65530) »
  (:168-169) est approchée — 65535 mesuré.

**Degré de preuve : TRIPLE** — (1) comportemental sur signal connu (fifo
isolé), (2) source de la version exacte installée, (3) doc embarquée de la
version. Les trois concordent : **hauteurs de barres non signées u16 LE
0..65535 en binaire ; entiers non négatifs 0..`ascii_max_range` en ascii**.

## 3. Verdict signé

- L'hypothèse du conseil est **CONFIRMÉE PAR MESURE** — et plus grave que
  prévu : non seulement les hauteurs > 32767 se replient (42942 = 0xA7BE →
  i16 −22594 → abs → 0.6895 au lieu de 42942/65535 = 0.6553), mais
  l'**ÉCHELLE est fausse PARTOUT** (×2 : 6/32767 publié au lieu de 6/65535 —
  le « facteur 2 » de PROJECT_CONTEXT.md:1347 est présent dès les faibles
  hauteurs, pas seulement « sur la moitié de la dynamique »).
- **MAIS le décodage i16 vit sur un chemin NON VIVANT** (bibliothèque sans
  appelant) → **AUCUN changement fonctionnel** (règle : corriger RED→GREEN
  seulement sur un chemin vivant et mesuré). Le chemin de production ascii
  n'a AUCUNE ambiguïté de signe.
- Donc : commentaires réfutés corrigés EN PLACE (core : module doc,
  CAVA_CONFIG, FRAME_BYTES, decode_frame — « signée » → non signée mesurée),
  tests qui distinguent les deux interprétations, règle écrite de
  réintroduction (u16/65535 + `channels = mono` + échappement final).

## 4. Tests (tous verts)

- **core** `trame_reelle_mesuree_distingue_i16_de_u16` : trame réelle
  capturée verbatim (contient 42942 > i16::MAX) ; affirme (1) l'interprétation
  u16 du format mesuré (42942/65535 = 0.6553), (2) le comportement ACTUEL
  replié épinglé (22594/32767 = 0.6895, toutes les bandes), (3) que les DEUX
  interprétations sont distinguables + l'échelle ×2 dès les faibles hauteurs.
  Quiconque change le décodage sans re-mesure, ou prétend i16 ≡ u16, casse
  le test — la décision sera alors consciente.
- **cava (production)** : `parse_trame_reelle_mesuree_ascii` (trame verbatim
  de la mesure), `parse_garde_hauteurs_sans_repli_signe` (65535 / 32768
  restent positifs), `parse_refuse_sequences_adverses` (champ vide au milieu,
  séparateurs seuls, 15 valeurs, 17 valeurs, non numérique),
  `parse_negatives_ascii_comportement_documente` (le parseur f64 accepte un
  négatif TEL QUEL — jamais émis par cava réel, aucune garde sans trame
  réelle négative mesurée pour justifier un changement).
- **TODO du futur chemin binaire écrit** dans CONFIG_CAVA (islansia-cava) et
  decode_frame/CAVA_CONFIG (core) : décoder u16/65535, imposer
  `channels = mono`, tolérer l'échappement final.

## 5. Gate (vert, chiffré)

- `cargo test --workspace --locked` : **253 verts** (252 + 1 : test core de
  distinction ; 9 binaires de test).
- `cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked` :
  **14 verts**.
- `cargo +stable test --manifest-path crates/islansia-cava/Cargo.toml
  --locked` : **47 verts** (43 unitaires + 4 concurrence ; 39+4=43 avant
  passe, +4 tests parseur).
- `cargo clippy --workspace --all-targets --locked -- -D warnings` : vert ;
  idem settings ; idem `cargo +stable clippy` dans islansia-cava (inclut la
  recompilation de core par la dev-dependency) — **0 avertissement ×3**.
- `cargo fmt --all -- --check` + settings + cava +stable : **vert ×3**.

## 6. Limites honnêtes

1. La mesure porte sur cava **0.10.2-7.fc44 installé** (source SRPM lue) ;
   toute montée de version devra RE-MESURER avant d'utiliser le format
   (règle écrite dans CONFIG_CAVA/decode_frame).
2. L'entrée mesurée est fifo, pas `method = pipewire` (interdit sur la
   session réelle) — sans importance pour la question posée : le FORMAT DE
   SORTIE est produit par `print_raw_out` (raw.c:6) indépendamment de la
   source d'entrée ; c'est le format qui intéresse tout décodeur.
3. Le décodage i16 de core reste EN PLACE (comportement épinglé par le test
   de distinction) : sa correction est subordonnée à une réintroduction
   réelle du chemin (re-mesure + câblage réel + RED→GREEN documenté).
4. `draw_and_quit` n'arrête pas le processus sans les flags zero_test —
   cava tué au timeout (aucun effet sur le format mesuré ; les trames
   capturées sont complètes).
5. Le banc de mesure (driver Python + configs) vit dans le scratch
   auto-purgé ; le pattern complet (fifo, écrivain rythmé, analyse u16/i16)
   est décrit ici pour une re-mesure éventuelle — rien de personnel ni de
   persistant n'y transitait.
6. Île réelle (79388), pont réel (79347), lanceur (79337) : JAMAIS lancés,
   tués ni relancés ; vérifiés vivants en LECTURE SEULE après gate.

# Passe 43 (2026-11-14) — Phase 3 P3-2 : préconditions de seek (CanSeek + identité de piste)

## 1. Constat (file:line)

- Chemin RÉEL du seek : `shell/island.plm:862-863` (`on press seekbar while
  mode == 1 and expanded and media.can_seek { emit seek_to(...) }` — la scène
  gate déjà l'ÉMISSION sur le fait vivant) → `shell/island.luau:725-733`
  (`on("seek_to")`). AVANT la passe : l'ancien handler vérifiait seulement
  `type(f) == "number"` et `length > 0`, puis faisait `reanchor(target)`
  AVANT `safe_call("media.seek", target)` — un seek que le lecteur allait
  refuser (CanSeek false) ou obsolète (piste changée) re-ancrait QUAND MÊME
  la barre vers une position fausse ; seule trace, la ligne technique de
  `safe_call`. Une seule occurrence de `media.seek` dans le projet (grep —
  `media.step` non utilisé).
- **CanSeek EST publié** par pleamar 0.4.31 : champ `can_seek` du service
  media (`vocabulary.rs:138`, SERVICES["media"]), lu de la propriété D-Bus
  `CanSeek` (`mpris.rs:132-133`, défaut false quand le lecteur ne la fournit
  pas), re-publié à chaque rapport (`mpris.rs:189`), et le service refuse
  d'ailleurs déjà `media.seek` côté natif quand CanSeek est false
  (`mpris.rs:265-266`). La scène déclare déjà le champ (`island.plm:46`,
  service media `can_seek: bool = false`) : le garde Lua lit
  `fact["media.can_seek"]` — AUCUN fait inventé (consigne 4 respectée).
- **`media.trackid` N'EXISTE PAS** dans le vocabulaire 0.4.31
  (`vocabulary.rs:138` — la liste des champs media ne contient aucun
  trackid ; `mpris:trackid` est lu EN INTERNE pour SetPosition,
  `mpris.rs:273`, jamais exposé en champ). L'identité de piste disponible
  côté Luau = le TITRE traité par le poll-diff de la passe 38 (`seen_title`,
  island.luau:467-595).
- Les gardes Rust #146 (`validate_seek`, `crates/islansia-core/src/media.rs:171-186` ;
  `PlayerCapabilities` :155-160 ; `SkipRule` :100) restent **non câblées**
  (aucun consommateur) — `media.rs` INTACT dans cette passe : la feuille de
  route demande l'ÉQUIVALENT Lua sur le chemin vivant, c'est livré.

## 2. Sémantique de refus (exacte, choisie et documentée)

`validate_seek(f)` (island.luau:699-721, PURE — aucun re-ancrage, aucun
sys.call) retourne `(true, target, SEEK_OK)` ou `(false, 0, code)` :

1. **SEEKABLE** (code 2) : `fact["media.can_seek"]` doit valoir `true` ou
   `1` (normalisation bool/numérique, convention passes 21/36) — toute
   autre valeur (false, 0, nil = champ absent) REFUSE : fail-closed, même
   politique que `mpris.rs:265-266` côté service.
2. **IDENTITÉ DE PISTE** (code 3) : le seek est refusé quand
   `media_title() ~= seen_title` — le titre VU par le service n'a pas
   encore été absorbé par le poll-diff (tick 250 ms) : la piste a changé
   (ou change) et `new_track_progress` est sur le point de retoucher
   l'ancre ; le target (fraction de l'ANCIENNE barre × ancienne durée)
   serait obsolète. Une fois le changement absorbé (`seen_title` à jour),
   le seek redevient valable : c'est la même fenêtre « lecteur ou piste
   modifié pendant le scrub » que ferme `validate_seek` côté modèle
   (media.rs:178-184). Avant le PREMIER tick (`seen_title` nil), tout seek
   est refusé (identité pas encore établie — fail-closed).
3. **BORNES** (code 4) : payload non numérique ou NaN refusé (`f ~= f`) ;
   durée absente/NaN/négative refusée ; cible FINIE exigée dans
   [0, length] (défense : clamp01 garantit déjà [0, len] pour une fraction
   finie — la garde refuse ce que le clamp ne répare pas).

**Retour choisi : le log doux VISIBLE** (l'option « une ligne technique
§20.1 r.8 » était l'alternative) — une ligne par refus, le MOTIF seul,
jamais d'argument, de titre ni de valeur : `island: seek refusé (non
seekable)` / `(piste changée)` / `(bornes)`. L'île survit (simple return)
et la barre NE BOUGE PAS : le `reanchor(target)` n'a lieu qu'APRÈS la
validation — un seek refusé ne re-ancre plus, contrairement à l'ancien
ordre (island.luau:660-667 d'avant la passe).

## 3. Sonde + harnais étendu (scripts/test_mpris_gardes.sh)

- Discipline : staging /tmp D'ABORD (scène renommée `sonde_mpris38`,
  XDG_DATA_HOME isolé, bus PRIVÉ dbus-run-session, faux daemon MPRIS C/GIO
  propriétaire du nom — mécanique passe 38) : **TOUT PASSE** ; puis
  application au dépôt avec preuve d'identité OCTET PAR OCTET (le dépôt
  patché == la copie sonde, sha256) et re-run dépôt vert.
- Faux daemon étendu : `cseek 0|1` (flip CanSeek + PropertiesChanged —
  propagé jusqu'au fact, prouvé par W2a) et **SetPosition/Seek ACCEPTÉS**
  (vtable method_call). Piège mesuré : sans déclaration `<method>` dans le
  NODE_XML, GDBus rejette `UnknownMethod: No such method "SetPosition"`
  AVANT d'invoquer la vtable (A/B gdbus) — l'ancien vtable sans
  method_call ne pouvait qu'échouer : le seek accepté est désormais prouvé
  BOUT-EN-BOUT (le SetPosition réel du service atterrit dans le faux
  lecteur, Seeked → fact position → poll-diff).
- Scénarios W (chemin RÉEL `--say emit seek_to → handler → media.seek →
  SetPosition` pour W1/W2/W4d ; le pont pour W3/W4a-c — la course titre
  <250 ms n'est pas pilotable de l'extérieur : rupture d'identité
  ATOMIQUE de `seen_title` dans le même poll, restaurée avant tout tick,
  mécanique assumée G6) :
  - **W1 seek normal accepté** : barre sautée à la fraction (0.504),
    SetPosition RÉELLE acceptée par le faux lecteur (media.position=150),
    0 ligne de refus (W1a-c).
  - **W2 non seekable → refusé** : CanSeek=false propagé au fact (W2a),
    barre immobile au millième en pause (W2b), log doux présent (W2c).
  - **W3 piste changée → refusé** : le pont accepte à identité cohérente
    (W3a-c, cible 150 s) puis REFUSE à identité rompue (W3d-f, cible -1) ;
    barre immobile (W3g) — validate_seek est pure, même l'acceptation du
    pont ne bouge rien.
  - **W4 seek aberrant (NaN) → refusé** : NaN côté pont (W4a-c) ET par le
    chemin réel (`--say emit seek_to nan` — le parseur des payloads
    Option<f32> accepte « nan », lib.rs:469) : log doux « (bornes) »
    (W4d), barre immobile (W4e).
- Total : **36 PASS** = 17 gardes P2-6 INCHANGÉES + 18 préconditions seek
  + santé « 0 erreur runtime Luau » (le journal montre les 3 motifs de
  refus verbatim et AUCUNE erreur).

## 4. Gate (vert, chiffré)

- Delta de la passe : `shell/island.luau` + `scripts/test_mpris_gardes.sh`
  + docs. AUCUN `.rs`/`.toml`/`.plm` touché → cargo gate NON APPLICABLE
  (git status : les .rs modifiés datent des passes précédentes, non
  commités).
- `--check` ×3 : island.plm **124 properties / 496 instructions**
  (INCHANGÉ — aucune modification de scène), safe-mode.plm,
  dock-maquette.plm : ok ×3.
- Harnais ×7 verts : test_mpris_gardes **36/36** (étendu), test_moteur_titre
  TOUT PASSE, test_zones_clic 3/3, test_config_bridge TOUT PASSE,
  test_cava_tmpfs TOUT PASSE, test_doctor_version 7/7, test_launch_cava
  51/51.
- shellcheck ×10 + bash -n ×10 verts ; validate_artifacts pass
  (risk_evidence_linked: 11) + test_validate_artifacts **11/11** (la porte
  se teste elle-même).
- Île réelle (PID 79388) : JAMAIS relancée — elle s'est rechargée à chaud
  elle-même (constat passe 21) ; lecture seule après gate : `get mode` → 1,
  `get media.can_seek` → false (aucun lecteur au moment du test — la garde
  fail-closed est VIVANTE en production : un seek serait refusé avec le log
  doux), `get media_progress` → 0.

## 5. Limites honnêtes

1. **Identité par TITRE** : le TrackId D-Bus n'est pas publié par pleamar
   0.4.31 — deux pistes successives de MÊME titre ne sont pas distinguées,
   et un changement de titre SANS changement de piste (ré-écriture de
   métadonnées, stream) est traité comme nouvelle piste (décision passe 38,
   inchangée). Le futur amont exposerait `mpris:trackid` en champ du
   service media (ou un compteur de piste) — la garde passerait alors au
   TrackId sans changer sa structure.
2. **CanControl** : le modèle Rust `PlayerCapabilities` (media.rs:155-160)
   porte `can_control` ET `can_seek` ; le service pleamar 0.4.31 ne publie
   QUE `can_seek` (vocabulary.rs:138) — l'équivalent Lua ne peut pas lire
   CanControl (le service refuse déjà les commandes d'un lecteur non
   contrôlable côté natif). Documenté, non contournable côté Luau.
3. **Fenêtre résiduelle** : entre le press de la seekbar (calcul de la
   fraction côté scène) et le traitement du handler, un changement de
   piste absorbé ENTRE LES DEUX (même cycle de rendu) ne peut pas être
   distingué — la fenêtre de course fermée est celle que le poll-diff peut
   voir (titre changé non absorbé). validate_seek Rust ferme la même
   course côté modèle (media.rs:169-170 : « l'appel D-Bus doit revérifier
   l'identité juste avant SetPosition »).
4. **La course titre <250 ms est simulée par le pont** (override atomique
   de `seen_title`) : l'état rompu est exactement celui que produit la
   course réelle, mais le cheminement press→tick→handler pour CE cas
   précis n'est pas pilotable de l'extérieur sans déformer l'état — même
   mécanique assumée que la vérité fraîche simulée de G6.
5. **Le seek refusé n'est PAS rejoué automatiquement** : l'utilisateur
   reclique quand la barre est à jour (≤ 250 ms après le changement de
   piste). C'est le fail-closed voulu — mieux vaut un refus bref qu'un
   seek obsolète qui déplacerait la barre vers une position fausse.

# Passe 44 (2026-11-14) — Phase 3 P3-4 : TOCTOU de l'inventaire préexistant

## 1. Constats (file:line)

- **La course check-then-write existe réellement.** `PreexistingRecord::write`
  (crates/islansia-core/src/safe_mode.rs:86-99 AVANT la passe) vérifie
  `symlink_metadata` puis appelle `crate::atomic::write` — dont le renommage
  final ÉCRASE la cible (atomic.rs:48). Deux `inventory confirm-empty`
  concurrents passent tous deux la vérification et le dernier rename gagne ;
  pire, deux `record_present` de jetons DISTINCTS peuvent perdre le jeton du
  premier processus — le jeton de restauration est la seule copie vivante de
  l'instantané des surfaces natives de l'utilisateur. Le `Conflict` existant
  ne couvrait que le cas séquentiel ; la fenêtre est étroite mais l'écrasement
  est silencieux (audit conseil : Feuille_de_route l.1088/1365, confirmé dans
  le code AVANT modification).
- **Aucune revalidation au lancement.** `main.rs::safe_mode` (AVANT la passe)
  chargeait l'inventaire une fois (main.rs:436), construisait l'adaptateur
  depuis `DetectionReport::detect()` (:440) puis `run_n1` pouvait lancer bien
  plus tard : rollback + health check `pleamar --check` + readiness (≤ 15 s
  par tentative) — entre la confirmation et le spawn, l'environnement peut
  avoir changé (socket disparu, compositeur différent, inventaire muté par un
  autre processus). PROJECT_CONTEXT.md:1213 cite l'exigence : « conserver un
  instantané d'environnement et refuser le lancement si l'état courant ne
  correspond plus à l'état confirmé ».
- **Ce que le contexte confirmé peut porter.** `DetectionReport`
  (detection.rs:8-18) : `compositor`, `session_type`, `bedrock`,
  `evidence["wayland_display"]` (présence du socket — la VALEUR du socket
  n'est jamais recopiée dans le rapport, règle de confidentialité
  detection.rs:41-42) et `evidence["compositor_version"]`. Aucun champ n'était
  relu au lancement ; le store de générations a son flock (passe 24,
  generation.rs:102-118) mais rien ne reliait l'inventaire ni la détection à
  l'instant du spawn.

## 2. Choix mécanique (et alternatives écartées)

1. **Création exclusive par `create_new` (retenu)** — nouveau
   `atomic::write_exclusive` (atomic.rs:65-92) : le fichier cible est créé par
   le noyau (`OpenOptions::create_new`, 0600, `fsync` fichier + répertoire),
   sans temporaire ni renommage — la vérification et la création sont UNE
   opération atomique, l'écrasement est structurellement impossible.
   `PreexistingRecord::write` (safe_mode.rs:89-109) l'utilise et traduit
   `AlreadyExists` en `IslansiaError::Conflict` (message inchangé : «
   inventaire préexistant déjà enregistré ») ; la vérification
   `symlink_metadata` disparaît. Alternatives ÉCARTÉES : (a) placer le record
   sous le flock du store — il faudrait acquérir `store.lock` pour une
   écriture qui n'est pas une transaction de génération, ce qui duplique
   l'autorité de la passe 24 et sérialise inutilement ; (b) dériver un
   snapshot immuable en fichier séparé — un second artefact à protéger,
   exactement le même problème. `create_new` est le mécanisme le plus petit,
   au noyau, cohérent avec l'écriture exclusive du temporaire déjà utilisée
   par `atomic::write_with` (atomic.rs:39).
2. **Revalidation avant chaque lancement (retenu)** — nouvelle API dans
   safe_mode.rs : `ConfirmedContext` (:171, inventaire + détection capturés au
   même instant), `LaunchGuard` (:179, l'instantané + le reluteur en UNE
   entité — un seul paramètre, clippy too_many_arguments corrigé à la racine),
   `revalidate_context` (:208) qui compare les champs déterministes, et
   `run_n1` (:281) qui revalide JUSTE AVANT chaque spawn : route « dernière
   génération valide » (:318, avant la bascule du pointeur — en cas de
   divergence, le pointeur n'a JAMAIS bougé) et route « roue figée » (:346,
   dans le bras `Absent` seulement, avant `start_pair`). La relecture
   recharge l'inventaire DU DISQUE et re-parse la détection
   (main.rs:433-452 : le reluteur `record.load()` + `DetectionReport::detect()`).
3. **Champs comparés exactement** (documentés dans la doc de
   `revalidate_context`) : inventaire = `PreexistingState` ENTIER (Absent/
   Unknown exacts, Present avec le MÊME jeton — un autre instantané de
   surfaces est une autre session) ; `compositor` ; `session_type` (égalité
   exacte des Option) ; `bedrock` ; `evidence["wayland_display"]` (présence
   du socket) ; `evidence["compositor_version"]` (règle asymétrique : Some
   confirmé ⇒ Some ÉGAL relu, None confirmé n'a rien confirmé). NON comparés
   (et pourquoi) : `format`/`detected_at_unix` (horodatages), `capabilities`
   et `evidence["wayland_protocols"]`/`["wayland_outputs"]` (sondes
   wayland-info à la disponibilité variable — une sonde absente à la relecture
   ne doit pas refuser un lancement dont l'identité n'a pas changé),
   `evidence["hyprland_instance"]`/`["desktop_match"]` (dérivés de
   `compositor`). Refus = `IslansiaError::Conflict` typé, messages sans
   chemin ni secret, redirigés par `record()` vers les tentatives N1 et le
   rapport N2.

## 3. Tests (tous verts)

- **TOCTOU inventaire** (`inventaire_mute_entre_confirmation_et_lancement_
  refuse_avant_toute_bascule`, safe_mode.rs:965) : confirmé Absent, relutché
  Present(token) — les DEUX routes de lancement refusent avec « inventaire
  préexistant modifié », les closures de lancement/health-check sont des
  `panic!` jamais atteints, le pointeur reste sur la génération active
  (la bascule est postérieure à la revalidation), roue jamais lancée.
- **TOCTOU environnement** (`environnement_mute_entre_confirmation_et_
  lancement_refuse_avant_tout_spawn`, safe_mode.rs:1020) : trois mutations de
  la détection re-parsée — compositeur (KdePlasma→Hyprland), socket
  (present→absent), version (kwin 6.7.5→6.8.0) — chacune refuse la route 2
  avec le message exact (« compositeur modifié » / « socket Wayland modifié »
  / « version du compositeur modifiée »), route 3 refusée à son tour, pointeur
  intact, aucun spawn.
- **Créations concurrentes** (`creations_concurrentes_une_seule_gagne_l_
  autre_est_refusee`, safe_mode.rs:1092) : deux threads synchronisés par une
  barrière, l'un `record_present(jeton)` l'autre `record_absent_confirmed()`
  — exactement un Ok et un `IslansiaError::Conflict`, le contenu relu est
  cohérent avec le gagnant (jamais un mélange, jamais un écrasement du jeton).
  Même mécanisme épinglé au plus près du noyau par
  `creation_exclusive_refuse_le_second_ecrivain_et_ne_remplace_jamais`
  (atomic.rs:168) : le second `write_exclusive` est refusé, le premier
  contenu intact, mode 0600.
- **Revalidation OK** (`revalidation_correspondante_autorise_le_lancement_
  nominal`, safe_mode.rs:924) : le reluteur reconstruit un contexte ÉGAL mais
  DISTINCT (mêmes valeurs, objets différents) — le lancement nominal part
  (route restaurée, un seul lancement, pointeur sur la génération attendue).
- **Compat passes 18/19/24** : les 13 tests unitaires safe_mode existants
  passent par l'helper `contexte()` (relecteur figé = valeurs identiques) —
  aucun changement de comportement nominal ; les 3 tests recuperation.rs
  (T1 réel pleamar épinglé + KWin virtuel RELU SANS SKIP : 3/3, le binaire
  réel `islansia safe-mode` exécute la revalidation dans l'environnement figé
  du banc et ne diverge jamais), les 8 session_tests.rs, les 8 secours.rs,
  les 19 launcher.rs et les 3 rapport.rs restent verts (258 workspace au
  total, delta +5).

## 4. Gate (vert, chiffré)

- Delta de la passe : `crates/islansia-core/src/atomic.rs`,
  `crates/islansia-core/src/safe_mode.rs`, `crates/islansia-cli/src/main.rs`
  + docs. AUCUN shell/, .plm, .luau, .toml touché ; île réelle et pont réels
  LECTURE SEULE ; rien commité.
- `cargo test --workspace --locked` : **258 verts** (201 core [196+5], 7 bin,
  9 cli, 19 launcher, 3 rapport, 3 recuperation [T1 réel relu sans skip],
  8 secours, 8 session) ; settings **14** ; cava **47** (+stable, 43+4).
- clippy `-D warnings` ×3 : workspace, settings, cava (+stable) — dont le
  refacteur `LaunchGuard` (too_many_arguments corrigé à la racine, pas
  d'attribut) et 3 clones redondants supprimés ; fmt --check ×3 : workspace,
  settings, cava.
- shellcheck + `bash -n` ×10 verts ; `validate_artifacts.py` OK (180
  risk_ids, risk_evidence_linked 11) + `test_validate_artifacts.py` **11/11**.
- `pleamar --check` ×3 : island.plm **124 properties / 496 instructions**
  (INCHANGÉ), safe-mode.plm, dock-maquette.plm : ok.
- Harnais ×7 verts (moteur_titre, zones_clic, config_bridge, cava_tmpfs,
  mpris_gardes, doctor_version 7/7, launch_cava 51/51).

## 5. Limites honnêtes

1. **Fenêtre résiduelle entre la revalidation et le spawn** : la course fermée
   est celle entre la CONFIRMATION et le LANCEMENT ; entre la revalidation
   (millisecondes avant le spawn) et le spawn lui-même, une mutation
   ultra-tardive de l'environnement n'est pas vue — la fenêtre est réduite
   d'un ordre de grandeur (rollback + readiness 15 s → quelques ms), pas
   annihilée. Une garde post-spawn n'aurait aucun sens (le shell serait déjà
   lancé) ; seule une re-validation DANS le processus lancé pourrait la
   fermer davantage.
2. **Crash entre `create_new` et l'écriture complète** : un enregistrement
   partiel (0 octet ou tronqué) reste sur disque — `load()` le lit comme
   `Unknown` (comportement conservateur : roue figée refusée, jeton
   introuvable) et seule la voie de restauration (`clear()`) permet de
   réécrire. L'ancien chemin (temp+rename) laissait dans ce cas AUCUN fichier
   — même conclusion conservatrice, mais l'artefact orphelin est nouveau ;
   assumé car illisible ⇒ sans autorité.
3. **Identité limitée aux champs du rapport** : la valeur du socket Wayland
   n'est jamais enregistrée (confidentialité, detection.rs:41-42) — deux
   sessions du MÊME compositeur avec des sockets DIFFÉRENTS mais la même
   présence ne sont pas distinguées ; de même un changement d'instance
   Hyprland (signature différente, présence identique) est invisible. La
   comparaison porte sur ce que `DetectionReport` confirme réellement — ni
   plus, ni moins.
4. **Route 1 (restauration de la configuration préexistante) non gardée** :
   elle ne lance aucun processus (restauration de surfaces via l'adaptateur,
   qui échoue typée de son côté) — le livrable « refus de lancement » porte
   sur les deux routes qui spawn (génération, roue figée). Si un jour cette
   route suspend/lance, elle devra passer par la même garde.
5. **Coût de la re-parsé** : jusqu'à trois `DetectionReport::detect()` par
   run safe-mode (capture + garde route 2 + garde route 3) — chaque appel
   peut lancer `wayland-info` et la sonde de version (sous-processus ~10-100
   ms) ; acceptable sur un chemin de récupération, jamais sur un chemin
   chaud. Les bancs (`env_clear`) montrent des environnements constants :
   aucune divergence parasite n'a été observée sur les 8+3+19 tests d'
   intégration qui exécutent le binaire réel.

# Passe 45 (2026-11-14) — Phase 3 P3-5 : propriétaire de org.freedesktop.Notifications

## 1. Constats (file:line, vérifiés)

- **Le preneur du nom est l'amont épinglé, non modifiable** :
  `src/platform/notifications.rs:27` (`const NAME`), prise du nom dans
  `serve()` à `:277-278` — `RequestNameFlags::AllowReplacement |
  RequestNameFlags::ReplaceExisting` — et la file d'attente annoncée à
  `:285` (`InQueue` → « notifications · another program has them and will
  not let them go: they come here once it leaves », message capturé VERBATIM
  dans le banc S3 de cette passe). `serve()` est appelé quand la logique
  inscrit le service (`src/platform/mod.rs:131` — « notifications » =>
  `notifications::service`) ; l'île réelle le fait via `shell/island.luau:743`
  (`sys.watch("notifications", …)` — le slot LISTENER est unique, passe 15,
  la scène ne déclare PAS `service notifications`). Le dépôt n'AJOUTE donc
  que la visibilité et l'orchestration — jamais la prise du nom.
- **Arbitrage amont** (mesuré passe 39, re-confirmé dans le banc S3b de
  cette passe) : le DERNIER preneur gagne, le précédent attend en file et
  REGAGNE le nom à la mort du titulaire — sans aucune relance.
- **Le pont islansia-cava ne prend AUCUN nom D-Bus** (il ne parle pas au
  bus) : la comparaison prescrite avec `pont.pid` est vide par construction.
  L'identification « nous » porte sur le record `pleamar.pid` (prescrit) et
  sur le PROFIL d'île (cwd = dossier de scènes du dépôt + `island.plm` en
  cmdline — le profil d'`instance_alive` sans l'instant de démarrage).
- **Requête de lecture** : `GetConnectionUnixProcessID` demandé au
  CONDUCTEUR (`org.freedesktop.DBus`) — JAMAIS d'appel à l'interface
  notifications, jamais de signal à un tiers, jamais de kill. Sorties
  mesurées : dbus-broker (bus réel) « u 79388 » ; nom libre → erreur rc≠0
  (« The connection does not exist ») ; dbus-daemon (bus privé) → « Could
  not get PID of name '…': no such name ». Les libellés d'erreur DIFFÈRENT
  selon le courtier : une SENTINELLE (`GetNameOwner` sur le nom du
  conducteur, qui réussit sur les deux) distingue « nom libre » de « bus
  injoignable » sans dépendre d'aucun libellé.

## 2. Mécanique (où, quelles commandes)

- **`islansia.sh` SEUL fichier de code touché — AUCUN Rust requis** (choix
  documenté : la vérification est de l'orchestration et de la visibilité au
  niveau lanceur ; la prise du nom reste amont épinglé — un composant Rust
  n'ajouterait qu'une seconde lecture du même bus ; aucun cargo requis).
- `notifications_proprietaire()` — LECTURE SEULE :
  `busctl --user call org.freedesktop.DBus /org/freedesktop/DBus
  org.freedesktop.DBus GetConnectionUnixProcessID s
  org.freedesktop.Notifications` (délai 5 s pour borner un bus bloqué ;
  `gdbus call … GetConnectionUnixProcessID` en repli ; outils absents →
  indéterminé honnête). `NOTIF_ETAT` ∈ detenu | libre | indetermine.
- `notifications_classe()` — libre | notre_ile (pid = record de ce lanceur)
  | ile_pleamar (profil dépôt) | tiers.
- **launch** (`launch_shell` et `launch_watchdog`) : `NOTIF_OUR_PID` capturé
  au retrait du record périmé, puis `notifications_constat_avant_island`
  AVANT le spawn — constat stderr dans TOUS les états, le lancement poursuit
  toujours, stdout `{"ready":…}` inchangé. Nom LIBRE → proceed ; NOTRE île →
  proceed normal ; TIERS → PROCEED quand même (l'île doit tourner) avec
  comportement DÉGRADÉ EXPLICITE : « île en file », aucune action contre le
  tiers.
- **status** : `notifications_constat_etat` sur STDERR (stdout EXACT
  préservé — contrat banc). **doctor** : `notifications_etat_json` — ligne
  JSON additive `{"notifications":…}` après `{"pont":…}` (patron P2-9), codes
  de sortie préservés.
- **stop** (`stop_islansia`, `stop_child`, et mort spontanée de l'île dans
  `launch_shell`) : `notifications_constat_avant_arret` AVANT `terminate`
  (l'île détenait-elle le nom, ou était-elle en file ?) puis
  `notifications_constat_apres_arret` APRÈS — restitution vérifiée en
  lecture seule : libre, ou repassé au détenteur suivant (file amont), ou le
  tiers garde (ce n'est pas notre fuite) ; un nom encore détenu par le pid
  arrêté (2 relectures à 0,3 s) est annoncé comme anomalie. Mort spontanée :
  constat après coup (l'état avant l'arrêt n'est pas mesurable).
- **Harnais NOUVEAU `scripts/test_notifications_owner.sh`** — 51 assertions
  (détail §3).

## 3. Scénarios libre / nous / tiers (harnais, verbatim)

Bus PRIVÉ obligatoire (`dbus-run-session` + `kwin_wayland --virtual` +
VRAI pleamar épinglé sur une scène sonde minimale surface+watcher — le code
qui prend le nom est l'amont `serve()`, identique à celui de l'île réelle) ;
XDG_*, WAYLAND_DISPLAY et bus isolés ; le bureau réel n'est jamais contacté ;
lectures indépendantes du banc (`busctl` du banc, distinct du code sous
test).

- **S1 libre → nous → restitué** : launch (constat « notifications : nom
  libre sur le bus — l'île prendra org.freedesktop.Notifications. ») → l'île
  devient PROPRIÉTAIRE (lecture indépendante : pid de l'île) → status «
  notifications détenues par l'île enregistrée (pid N). » + doctor
  `{"notifications":{"etat":"detenu_par_ile","pid":N}}` (exit 0 préservé) →
  stop : « notifications détenues par l'île (pid N) — restitution attendue à
  l'arrêt. » puis « notifications restituées : nom libre sur le bus. » → nom
  LIBRE vérifié par lecture. stdout de launch/status/stop EXACTS.
- **S2 nous-nous (relaunch sans stop)** : refus bookkeeping exit 2 («
  Islansia est déjà lancé par ce lanceur ») — le nom RESTE à l'île vivante
  (aucune seconde île, lecture) ; « déjà propriétaire » visible en
  status/doctor ; **S2e** : sonde de classification (fonctions EXTRAITES du
  dépôt copié) épinnant la branche « nous » du pre-take (« nom déjà détenu
  par l'île enregistrée (pid N) — reprise normale. ») — DEFENSIVE : launch
  n'y arrive jamais (§5.1). Puis stop de l'île #2 → « restituées : nom
  libre ».
- **S3 TIERS** : faux daemon C/GIO (mécanique passes 30/38/43,
  `G_BUS_NAME_OWNER_FLAGS_NONE` — ne lâche PAS) prend le nom AVANT le launch
  → launch PROCEED (île prête) + constat dégradé verbatim « notifications
  détenues par un tiers (pid N) — île en file : … aucune action ne sera
  entreprise contre lui. » + le message upstream de la file capturé verbatim
  (« another program has them and will not let them go ») → l'île n'a PAS le
  nom (lecture) → status/doctor marquent le tiers → stop : « l'île était en
  file » puis « le nom est détenu par un tiers (pid N) — l'île n'a jamais
  détenu les notifications ; rien n'a fui. » → le tiers SURVIT et garde le
  nom (jamais d'action contre lui).
- **S3b arbitrage amont** : même session, relaunch dégradée (tiers encore
  détenteur) → mort du tiers → l'île REGAGNE le nom SANS relance (file
  amont, passe 39, lecture : pid de l'île) → status « détenu par l'île
  enregistrée » → stop → « restituées : nom libre sur le bus. ».
- **S4 indéterminé** (banc SANS bus — faux pleamar, mécanique passe 41) :
  launch prêt + « notifications : propriétaire non vérifiable (bus de
  session injoignable) » ; status « état indéterminé » ; doctor
  `{"notifications":{"etat":"indetermine","raison":"bus de session
  injoignable"}}` (exit préservé) ; stop : « état avant arrêt non
  vérifiable » + « restitution non vérifiable » ; stdout exacts.
- **S5 sondes de classification** : bus privé sans détenteur → « libre » ;
  bus mort → indéterminé (raison bus) ; PATH sans busctl/gdbus →
  indéterminé (raison « outil de lecture du bus absent (busctl et gdbus) »).

## 4. Gate (vert, chiffré)

- Delta : `islansia.sh` + NOUVEAU `scripts/test_notifications_owner.sh` +
  rustine de MESURE dans `scripts/test_launch_cava.sh` (3 captures de stop
  `2>&1` → flux séparés : le stop émet des constats stderr depuis cette
  passe, le contrat stdout A1h reste exact — vérifié). AUCUN `.rs`/`.plm`/
  `.luau`/`.toml` touché → **aucun cargo requis**.
- `shellcheck` + `bash -n` ×**11** verts (islansia.sh + 10 scripts — le 10ᵉ
  est le nouveau harnais) ; `validate_artifacts.py` pass (180 risk_ids,
  risk_evidence_linked 11) + `test_validate_artifacts.py` **11/11** ;
  `pleamar --check` ×3 (island.plm INCHANGÉE **124 properties / 496
  instructions**, safe-mode, dock-maquette).
- Harnais ×**8** verts : **notifications 51/51** (NOUVEAU), launch_cava
  **51/51**, doctor_version **7/7** (la ligne `{"notifications":…}` est
  visible et additive dans ses sorties), mpris_gardes **36/36**,
  moteur_titre **14/14**, config_bridge **16/16**, cava_tmpfs **10/10**,
  zones_clic **3/3**.
- Île réelle (79388) + pont réel (79347) **LECTURE SEULE** : pgrep vivants,
  `--say island "get mode"` → 1, nom sur le bus RÉEL lu (« u 79388 ») ;
  `islansia.sh status` réel : `{"recorded_running":false}` + « notifications
  détenues par une île pleamar de ce dépôt (pid 79388). » (classification
  `ile_pleamar` — l'île réelle tourne dans son bac à sable session-manuelle,
  sans record dans le STATE_HOME de ce lanceur). Rien commité.

## 5. Limites honnêtes

1. **La branche « nous → proceed normal » du pre-take launch est
   DEFENSIVE** : launch n'y arrive JAMAIS — le refus du record vivant («
   déjà lancé par ce lanceur ») et le conflit de shell (même bus ⇒ même
   session) frappent AVANT la vérification. Le scénario S2e l'épine au
   niveau unitaire (fonctions extraites du dépôt) et S2 montre le
   comportement réel (refus + nom conservé + constats status/doctor). La
   comparaison au record reste prescrite et utile pour status/doctor.
2. **Fenêtre TOCTOU** entre la vérification (millisecondes avant le spawn)
   et la prise effective du nom par l'île (quelques centaines de ms après) :
   un tiers qui prend le nom DANS cette fenêtre n'est pas constaté au
   launch ; l'amont le gère (file) et status/doctor reflètent l'état courant
   à chaque invocation. La voie supervisée (ISLANSIA_WATCHDOG=1) a une
   fenêtre plus large (constat bash puis `exec` + spawn Rust) — documenté en
   commentaire.
3. **PID réutilisés** : la comparaison au record périmé (`NOTIF_OUR_PID`) et
   le constat « le nom apparaît encore détenu par l'île arrêtée » reposent
   sur le pid seul — un pid réutilisé par un AUTRE détenteur du nom donnerait
   un constat légèrement erroné (constat seulement, jamais d'action) ;
   statistiquement négligeable dans la fenêtre d'un stop, documenté.
4. **busctl/gdbus requis** : sans ces outils, ou bus injoignable/bloqué
   (délai 5 s borné), l'état est INDETERMINÉ et les constats le disent —
   aucun lancement n'est jamais bloqué ni ralenti de façon notable (une
   requête au conducteur par invocation, ~10-30 ms sur un bus sain).
5. **Restitution constatée après la mort** : la libération par le courtier
   suit la déconnexion (2 relectures à 0,3 s en cas de détention résiduelle
   par le pid arrêté) — sous ce délai, un constat « anomalie » possible
   reste honnête.
6. **Les bancs doctor_version et launch_cava interrogent le bus RÉEL** pour
   leur ligne `{"notifications":…}` — LECTURE SEULE (une requête au
   conducteur par invocation) ; sur une machine sans bus la ligne est
   indéterminée et leurs assertions (sous-chaînes scene_syntax/pont) restent
   valides.
7. **Scène sonde minimale** : le harnais prouve la mécanique de propriété
   avec le code amont réel (`serve()`) — les scénarios de notifications
   BOUT-EN-BOUT de l'île réelle (affichage, dismiss/clear) restent couverts
   par les passes 15/29, hors périmètre P3-5.


# Passe 46 (2026-11-14) — Phase 3 P3-6 : manifeste d'instance RuntimeInstance

## 1. Constats (file:line, vérifiés)

- **État d'instance FRAGMENTÉ en records indépendants** avant cette passe :
  `pleamar.pid` « pid start » (écrit par le lanceur bash, islansia.sh:602-605,
  et par la relance N1 Rust, main.rs:284-294 `write_pid_record` ; retiré au
  stop par `remove_record_if` :84-88) ; `supervisor.pid` « pid start »
  (écrit par la voie supervisée, supervise.rs:79-82, retiré à sa sortie
  :96) ; `pont.pid` « pid instant cible » 0600 (islansia.sh:209-212,
  retiré conditionnellement :147-148) ; `current.json` + `store.lock`
  (pointeur du store de générations, generation.rs:84-90, verrou flock
  passe 24). Chaque lecteur réassemble l'état à la main (stop lit trois
  records + /proc, doctor assemble trois lignes JSON).
- **L'identité /proc est le fondement anti-réemploi** : « pid start » =
  champ 22 de /proc/PID/stat (`proc_start_time` islansia.sh:44-52 côté bash,
  `pid_start_time` supervisor.rs côté Rust) — un PID réutilisé n'est jamais
  visé (`instance_alive` islansia.sh:67-75). Le manifeste DOIT porter ce
  MÊME instant pour rendre sa réconciliation sûre.
- **Le champ mandataire demandé « instants de démarrage (unix ms) » est
  distinct** de l'instant /proc (ticks depuis le boot) : les deux sont
  portés (miroir du record + instant mural capturé à la naissance).
- **Choix Rust pour le schéma, bash pour l'orchestration** (tranché et
  documenté) : UN seul schéma JSON porté par `islansia-core`
  (runtime_instance.rs, serde + `deny_unknown_fields`) — l'écrire à la main
  en bash pour ~15 champs créerait une deuxième implémentation qui
  divergerait ; `atomic::write` (temporaires 0600 + renommage,
  atomic.rs:14-54) est déjà l'autorité d'écriture d'état des passes
  18/24/44 ; deux écrivains sur trois sont déjà Rust (superviseur, relance
  N1) et deux consommateurs aussi (debug-report, rapport N2). Le bash
  n'écrit ni ne parse JAMAIS le JSON : il collecte ses valeurs (il les a
  déjà : CHILD_PID/CHILD_START/PONT_*) et les passe au CLI
  (`islansia instance write`) ; il lit la vue brute `islansia instance
  pids` (lignes « pid start » au format des records) et vérifie lui-même
  /proc. **Les records restent l'AUTORITÉ des pid** — le manifeste est une
  vue groupée + un filet de réconciliation au stop, jamais une autorité
  nouvelle au lancement (launch ne consulte PAS le manifeste pour refuser
  un double lancement ; il nettoie seulement un manifeste d'île MORTE).

## 2. Schéma du manifeste ($XDG_STATE_HOME/islansia/instance.json, 0600)

- `format:1` ; `launcher` ∈ launch | supervise | recuperation (fermé) ;
  `scene`/`stem` ; `pleamar{pid, start_ticks, started_at_unix_ms, binary}`
  ; `pont` optionnel `{pid, start_ticks, started_at_unix_ms, binary,
  cible}` (absent : voie supervisée qui ne démarre pas le pont — passes
  19/41 — ou pont non lancé) ; `socket_ipc` optionnel
  (`$XDG_RUNTIME_DIR/pleamar/<stem>.sock`, convention amont, socket
  PRIMAIRE du stème — une seconde instance du même stème répond sous
  `<stem>-<pid>.sock`, passe 39) ; `generation_pointer:"current.json"`
  (RÉFÉRENCE au pointeur — jamais une copie : un pointeur copié deviendrait
  périmé à la première bascule ; les consommateurs relisent le pointeur en
  direct) ; `environment` = liste FERMÉE (§20.1 r.8) :
  WAYLAND_DISPLAY, XDG_RUNTIME_DIR, DBUS_SESSION_BUS_ADDRESS — coordonnées
  de session non secrètes uniquement, valeurs vides ignorées, tout autre
  nom refusé à la capture (`CHAMPS_ENVIRONNEMENT`, runtime_instance.rs:33-37).
- Écriture : `atomic::write` (mise à jour légitime — PAS write_exclusive,
  réservé à l'inventaire écrit une seule fois, passe 44) ; 0600 garanti
  par le temporaire du noyau ; un seul écrivain à la fois (le lanceur ou
  le superviseur de l'instance courante), dernière écriture = état courant.
- Lecture conservatrice (`ManifestState` : Absent | Unreadable | Present)
  : un manifeste tronqué, d'un format futur ou à champ inconnu est
  `Unreadable` — jamais partiellement cru, jamais une erreur fatale.
- `binary` = vérité vivante `/proc/<pid>/exe` quand lisible, sinon le
  programme du lancement (le faux pleamar du banc est un script bash : son
  exe est l'interpréteur — mesuré au banc).

## 3. Consommateurs (tous vérifiés)

- **launch** (`launch_shell`) : captures à la naissance (CHILD_AT unix ms,
  CHILD_BIN /proc/exe, TARGET_SOCKET), nettoyage conservateur du manifeste
  d'île morte AVANT le spawn (`nettoyer_manifeste_perime` — un manifeste
  d'île VIVANTE n'est jamais touché), écriture APRÈS readiness + pont
  (`manifester_instance` → CLI `instance write`, best-effort : un CLI
  absent ou en échec est un constat stderr, jamais un échec de launch ;
  stdout `{"ready":…}` inchangé). Le pont ADOPTÉ (« déjà actif » passe 41)
  est porté par le manifeste de cette instance. `launch_watchdog` nettoie
  aussi avant `exec` ; la voie supervisée écrit le sien en Rust après
  chaque relance (`apres_lancement` supervise.rs, échec non fatal).
- **relance N1** (`launch_recovery_shell`) : mise à jour du manifeste
  marquée `recuperation` après `write_pid_record` — « chaque relance met à
  jour » (best-effort, un échec n'annule pas la récupération).
- **stop** (`stop_islansia`) : réconciliation — le record manquant mais le
  manifeste désignant une île dont l'identité /proc COMPLÈTE correspond
  (pid + start_ticks + profil `instance_alive` cwd/cmdline) est arrêtée
  (mêmes constats notifications P3-5 avant/après, même `terminate`,
  stdout `{"stopped":true}`) puis manifeste retiré ; retraits
  CONDITIONNELS par identité (`retirer_manifeste_si_identite`, même
  sémantique que `remove_record_if`) aux trois sites (instance arrêtée,
  record périmé, réconciliation) ; un manifeste absent, illisible,
  périmé ou décrivant un processus étranger laisse le comportement des
  records seuls EXACTEMENT inchangé (fail « aucune instance enregistrée »).
  `stop_child` (traps + mort spontanée) retire le manifeste de sa tentative.
- **pont** (`arreter_pont`) : record absent → le manifeste peut désigner le
  pont vivant (identité /proc vérifiée avant tout signal, constat stderr) ;
  le manifeste n'est pas réécrit (la vue du pont reste celle de son
  écrivain).
- **status** : constat manifeste sur STDERR (vivacité vérifiée contre
  /proc — le manifeste n'est jamais cru sur parole), stdout
  `{"recorded_running":…}` EXACT (contrat banc). **doctor** : ligne JSON
  additive `{"instance":{"recorded":…,"ile":{pid,running},"pont":…}}`
  (patron `{"pont":…}` P2-9), insérée AVANT la ligne notifications de la
  passe 45 qui reste DERNIÈRE ; aucune valeur privée (ni socket, ni
  environnement, ni chemin — même règle que la détection, detection.rs).
- **debug-report** (Rust) : journaux d'étiquettes allowlistés
  (`PREFIXES_AUTORISES` privacy.rs — instance_manifest/lanceur/pleamar/
  pont/environnement) : présence, lanceur (valeur fermée) et NOMS des clés
  d'environnement filtrés par la liste fermée — JAMAIS une valeur ni un
  pid ; le refiltrage `to_markdown` s'applique (défense en profondeur
  passe 26). **Rapport N2** (`write_n2_report` +1 paramètre) : section
  « Instance au moment de la cascade » — étiquettes (lanceur, scène, pid,
  pont présent/absent), jamais les chemins ni l'environnement ; lecture
  LECTURE SEULE, le manifeste ne devient jamais une autorité de la
  cascade.
- **Test piège** (mandat) : un manifeste ALTÉRÉ mais conforme au schéma —
  `WAYLAND_DISPLAY:"/home/alice-banc/secret-chemin wayland"` +
  clés hostiles `PASSWORD`/`TOKEN` — ne fuit RIEN au rapport (unitaire
  debug_report.rs + bout-en-bout au banc launcher.rs, valeurs et noms
  hostiles absents du markdown).

## 4. Tests (delta +20 → 278 workspace verts)

- Noyau (runtime_instance.rs, 6) : écriture 0600 + aller-retour champs
  exacts ; mise à jour qui écrase (contraire de write_exclusive) ;
  suppression idempotente ; lecture conservatrice (garbage/tronqué/format
  futur/champ inconnu → Unreadable) ; capture d'environnement bornée à la
  liste fermée (injectable, jamais de mutation d'env de test) ; `saisir`
  (miroir /proc du record, socket attendu, référence du pointeur, pid
  mort refusé). CLI (cli.rs, +2) : write 0600 + champs exacts + env
  capturée + vue `pids` (« pleamar 4242 999\npont 4243 1000\n ») ;
  absent exit 1 sans écriture, pont partiel et lanceur inconnu refusés,
  illisible exit 2 sans chemin dans le message. Banc bash RÉEL
  (launcher.rs, +7) : écrit au lancement 0600 + champs exacts + constat
  status + retrait au stop ; relance qui met à jour ; réconciliation du
  stop par le manifeste (record rm, île vivante → arrêtée + manifeste
  retiré) ; stop sans record ni manifeste inchangé (exit 2) ; manifeste
  périmé ou étranger (sleep vivant, profil non-île) → aucune autorité,
  jamais signalé ; manifeste corrompu traité comme absent et JAMAIS
  effacé par le stop ; piège debug-report (ci-dessus). Superviseur
  (supervise.rs, +1) : manifeste écrit (launcher supervise, sans pont) +
  retrait conditionnel par pid. session_tests.rs T7 étendu : manifeste de
  la voie supervisée présent puis retiré au stop. privacy.rs (+1) :
  nouveaux préfixes allowlistés, variantes piégées refusées. safe_mode.rs
  (+1) : rapport N2 porte les étiquettes sans valeurs privées (socket,
  env, binaire absents).

## 5. Gate (vert, chiffré)

- Delta : `crates/islansia-core/src/runtime_instance.rs` (NOUVEAU) +
  `lib.rs` + `safe_mode.rs` + `privacy.rs` + `crates/islansia-cli/src/
  main.rs` + `supervise.rs` + `debug_report.rs` + tests (cli.rs,
  launcher.rs, session_tests.rs) + `islansia.sh`. AUCUN shell/ ni
  .plm/.luau/.toml touché (island.plm INCHANGÉE 124 properties / 496
  instructions).
- `cargo test --workspace --locked` : **278 verts** (209 core [201+8],
  10 bin [7+3], 11 cli [9+2], 26 launcher [19+7], 3 rapport, 3
  recuperation, 8 secours, 8 session) — baseline re-mesurée AVANT
  modification : 258. settings **14** ; cava **47** (+stable).
- clippy `-D warnings` ×3 verts (workspace — boxing clippy
  `large_enum_variant` corrigé à la racine : `Instance(Box<InstanceCommand>)`
  + `InstanceWrite` dérivé `Args` ; settings ; cava) ; fmt --check ×3.
- shellcheck + `bash -n` ×11 verts ; `validate_artifacts.py` pass (180
  risk_ids, risk_evidence_linked 11) + porte `test_validate_artifacts.py`
  **11/11** ; `pleamar --check` ×3 (island.plm, safe-mode.plm,
  dock-maquette.plm) — pleamar épinglé 0.4.31.
- Harnais : **6/8 verts** — doctor_version **7/7**, config_bridge
  **TOUT PASSE**, cava_tmpfs **TOUT PASSE**, mpris_gardes **TOUT PASSE**,
  launch_cava **51/51**, notifications_owner **51/51 (0 skip)**.
  **zones_clic et moteur_titre : INJOIGNABLES sur le bureau actuel** —
  préexistence PROUVÉE par A/B (git stash → baseline passe 45 : mêmes
  échecs verbatim L2/L3 et T4a/T4b/T6/T7) : ils sont épinglés à la sortie
  HDMI-A-2 1920 (points mesurés passe 16 ; fenêtre titre calculée pour
  1920) qui a DISPARU du bureau réel (kscreen-doctor : une seule sortie
  DP-3 2560×1440) — sur 2560 la fenêtre dépasse le titre sonde (plus de
  défilement : vitesse 0, 0 wrap) et les points de clic fixes sortent de
  la forme. AUCUN rapport avec le delta P3-6 (ces harnais ne touchent ni
  islansia.sh, ni la CLI, ni le noyau — preuve par code + A/B).
  À re-épingler en géométrie dynamique dans une passe dédiée (hors
  périmètre P3-6, pas de modification d'un artefact de test validé en
  cours de passe).
- Île réelle (pid 79388) + pont réel (79347) **LECTURE SEULE, jamais
  relancés ni tués** : `get mode` → 1, `get color_avg` → 31.07 en fin de
  passe. Rien commité.

## 6. Limites honnêtes

1. **Dernier écrivain gagnant** : deux lanceurs d'utilisateurs différents
   partagent le même STATE_HOME (par utilisateur, pas par dépôt) — le
   manifeste reflète la DERNIÈRE instance lancée ; les records ont déjà
   exactement cette sémantique (le second launch refuse « déjà lancé » sur
   l'île vivante du premier via le record) — aucun pouvoir nouveau n'est
   donné au manifeste.
2. **Réconciliation plafonnée au profil d'île** : elle n'arrête qu'un
   processus dont l'identité /proc complète correspond (instant + profil
   cwd/cmdline) — une île d'AUTRE dépôt copie (autre SCENE_DIR) n'est
   jamais réconciliée depuis ce manifeste ; le pont réconcilié est
   identifié par instant seul (comme le record pont.pid).
3. **launch n'adopte PAS un pont par le manifeste** : l'adoption reste
   record-seule (passe 41) ; record de pont perdu + pont vivant manifesté →
   launch tente un second pont (constat « déjà actif sur la cible » exit 6,
   île lancée sans pont propre) — comportement inchangé, documenté.
4. **Le manifeste du stop « à vide » est conservé** : un manifeste périmé
   ou d'une autre identité n'est jamais effacé par un stop qui n'arrête
   rien (conservateur — il reste un diagnostic étiqueté « périmé » par
   status/doctor/debug-report) ; le nettoyage n'a lieu qu'à l'arrêt de
   l'identité décrite ou au prochain launch (île morte).
5. **Écriture best-effort** : CLI absente (bancs à stub) ou en échec →
   constat stderr, records inchangés, aucun blocage ; le manifeste absent
   dégrade TOUTES les consommations vers le comportement des records seuls
   (pré-P3-6 exact).
6. **Harnais zones_clic/moteur_titre** : à re-épingler en géométrie
   dynamique (sortie réelle quelconque) — échecs préexistants au
   changement d'écran du bureau (A/B baseline), non traités dans cette
   passe pour ne pas modifier des artefacts de test validés hors mandat.

---

# Passe 47 (2026-11-14) — Phase 3 P3-7 : pannes bout-en-bout + harnais titre réparé

Fichiers touchés : `scripts/test_moteur_titre.sh` (réparation géométrie
dynamique), NOUVEAU `scripts/test_pannes.sh`, `docs/VALIDATION.md`,
`PROJECT_CONTEXT.md`. **AUCUN fichier de code produit touché** (aucun `.rs`,
aucun `shell/` ni `.plm/.luau`) — le cargo gate re-certifie la baseline. Rien
commité. L'île réelle (79388) et son pont (79347) sont restés LECTURE SEULE
(`get mode` lu avant/après ; jamais relancés).

## 1. Diagnostic et réparation du harnais moteur du titre (post-hotplug réel)

**État d'entrée (RED verbatim, ×2 exécutions identiques)** :

```
FAIL T4a: tp_done=0
FAIL T4b phase == ((t−t0)·v/span + 0.5) % 1 aux 4 instants (err max): obtenu=1 attendu=0
FAIL T6 vitesse moyenne (px/s): obtenu=0 attendu=90
FAIL T7: aucun wrap
```

**Diagnostic (4 sondes sous /tmp, dépôt jamais modifié)** :

1. **L'attachement est correct** : la sonde du harnais se place exactement sur
   la sortie demandée — journal « render · surface 0 on DP-3 · 2560×128 » (et
   « on HDMI-A-2 · 1920×128 » quand HDMI-A-2 est demandée). La sonde pure (sans
   pont) lit `screen.width=1920`, `title_clip_px=120.00004` sur HDMI-A-2 : le
   piégeage par `--screen` fonctionne après le hotplug. Hypothèse « sonde
   détachée / attachée à la copie 1 » RÉFUTÉE par la mesure.
2. **L'environnement de session porte `ISLANSIA_TEST_SCREEN=DP-3`** (export du
   banc de la passe 46 pendant la disparition de HDMI-A-2, resté dans la
   session) : le harnais demandait donc DP-3 (2560) — volontairement, pas par
   dérive.
3. **Le moteur ET le pont de test sont sains sur 2560** (diag 3 : sonde harnais
   exacte — patch + pont verbatim — lectures à t+22 s puis t+28 s) : à t+22 s
   `tp_done=0, tp_err=1, tp_speed=0, tp_wraps=0` (LES 4 échecs verbatim), à
   t+28 s `tp_done=4, tp_err=0.00079, tp_speed=90.0013, tp_wraps=2,
   tp_span=888.642`. Le titre défile à 90 px/s, la formule de phase est exacte
   à 0.0008 près, le wrap boucle.
4. **Cause exacte** : la fenêtre d'observation du harnais est un `sleep 22`
   codé en dur, calibré pour le cycle 1920 : span 828,2 px (646,7 texte +
   120,0 fenêtre + 4×15,36 fondu) → T = 9,20 s → publication du pont à
   2.3·T + 0.4 = **21,57 s** (marge 0,43 s seulement). Sur 2560 : fenêtre
   160,0, fondu 20,48 → span **888,6 px** → T = 9,87 s → publication à
   **23,11 s > 22 s**. Le harnais lisait donc des facts INITIAUX (0/1/0/0)
   pendant que le pont travaillait juste. L'hotplug HDMI-A-2 est un
   **RÉVÉLATEUR** (il a forcé le harnais sur un autre écran via l'environnement),
   pas une panne de la sonde ni du moteur.

**Pièges outillés au passage** :

- `kscreen-doctor -o` **colore** sa sortie (`\033[01;32mOutput:
  \033[0;0m1 DP-3 …`) : tout grep de validation doit STRIPPER les séquences
  ANSI d'abord, sinon « Output: [0-9]+ » ne matche jamais (l'échappement se
  trouve AVANT le chiffre) ;
- `kscreen-doctor` est **parfois muet** (une invocation sans aucune sortie
  constatée pendant la passe) : le refus du harnais n'est prononcé que s'il
  RÉPOND sans la sortie demandée (une reprise est tentée) — le juge de paix
  reste le journal pleamar après lancement ;
- `bash ulimit -f` compte en **Kio** (voir §3, P4).

**Réparation (géométrie dynamique — aucune valeur codée en dur nouvelle)**,
dans `scripts/test_moteur_titre.sh` :

- **T0 pré-lancement** : si kscreen-doctor et une session Wayland existent, la
  sortie demandée (`${ISLANSIA_TEST_SCREEN:-HDMI-A-2}`) doit y figurer ;
  absente → `ECHEC: sortie '…' absente du bureau réel (kscreen-doctor -o) —
  harnais refusé (fail-fast, piège passe 39 : instance vivante 0 surface)`,
  exit 1 ;
- **T0 post-lancement** : la ligne de journal « render · surface 0 on
  <sortie> · W×128 » est attendue sous 6 s — sans surface (instance vivante
  0 surface) ou attachée ailleurs → fail-fast avec la ligne verbatim ; la
  largeur du journal et `get screen.width` doivent concorder (T0b) ;
- **T0c fenêtre d'observation DÉRIVÉE** : `title_w_px` lu par `--say`, span =
  texte mesuré + fenêtre + 4×fondu, attente = `2.3·span/90 + 2,5 s` → **25 s
  sur 2560, 20 s sur 1920** (l'ancien 22 s codait 1920 implicitement) ; le
  harnais refuse une géométrie illisible au lieu d'inventer une fenêtre.

**RED→GREEN (documenté)** :

| vérification | résultat |
|---|---|
| DP-3 (env telle quelle) | **TOUT PASSE, 17/17** — T4a=4, T4b err=0.00079871796, T6=90.00159 px/s, T7=2 wraps (span=888.642), T5 bornes 0.00077..0.99917 |
| HDMI-A-2 (override explicite) | **TOUT PASSE, 17/17** — T2a=120.00004 (valeur compact 1920 documentée), T3a=15.36, T4b err=0.0007906433, T6=90.002914 px/s, T7=2 wraps (span=666.4816), T2b=440.31766 (valeur « étendu 1920 » documentée passe 13) |
| fail-fast | `ISLANSIA_TEST_SCREEN=HDMI-A-99` → `ECHEC: sortie 'HDMI-A-99' absente du bureau réel`, exit 1, AUCUNE sonde lancée |

La limite 6 de la passe 46 (« à re-épingler en géométrie dynamique ») est
close. Les mêmes mécanismes servent au nouveau `test_pannes.sh` (§3).

## 2. P3-7 — inventaire des scénarios de panne (mandat GPT-5.6 Luna)

| scénario demandé | couvert où (constaté) | verdict passe 47 |
|---|---|---|
| processus tué | `test_launch_cava.sh` S4 (SIGKILL lanceur → orphelins) / S5 (adoption) ; `session_tests.rs` 8/8 (crashs → N1→N2, backoffs, instance jamais prête, stop) ; `recuperation.rs` T1/T2 (relances RÉELLES pleamar + KWin virtuel) ; `secours.rs` 8/8 | couvert — cité, non dupliqué |
| sockets disparu/périmé (ECONNREFUSED) | mesure passe 18 seulement (leçon de harnais, jamais un test) | **AJOUTÉ — P1** |
| scène sans composition | `safe_mode.rs` `health_check_refuse…` / `shell_jamais_pret…` (unitaires, passe 18) + `recuperation.rs` T2 RÉEL (jamais prête → pointeur rétabli + rapport N2) | couvert — cité, non dupliqué |
| config tronquée | limite passe 21 documentée (« lèverait dans le callback »), JAMAIS testée | **AJOUTÉ — P2** |
| permissions | rien trouvé (grep read_only/0o500 : vide) | **AJOUTÉ — P3** |
| disque plein | `atomic.rs:133` `disque_plein_simule…` (io::Error 28 injecté, unitaire) | complété **bout-en-bout — P4** |
| suspend/reprise | veille ACPI réelle INTERDITE (changement d'état de session) ; `os.clock` suit l'horloge murale prouvé passe 38 (SIGSTOP 5,15/5,21 s) | **AJOUTÉ — P5 (simulation SIGSTOP)** |
| perte CAVA | `islansia-cava` main.rs (`reader_interrompu_publie_silence`, `silence_mort_toujours_ecrit`, mémoïsation) + `test_cava_tmpfs.sh` (tmpfs, verrou, relance bornée, exit 5) | couvert — cité, non dupliqué |

## 3. Scénarios livrés — `scripts/test_pannes.sh` (31 assertions, TOUT PASSE ×2 exécutions)

Banc hermétique : sondes sous /tmp (stems `sonde_pannes1..5`), bus D-Bus PRIVÉ
(`dbus-run-session`), `XDG_DATA_HOME` isolé par sonde, pleamar RÉEL épinglé,
l'île réelle et son pont jamais touchés ; nettoyage par pid + sweep comm=pleamar
limité aux stems du banc (la confusion wrapper/pleamar de pgrep -f est
traitée par le filtre /proc/comm — piège constaté et outillé).

- **P1 socket périmé** : SIGKILL du pleamar RÉEL d'une sonde (par comm, pas du
  wrapper dbus-run-session — le wrapper laisse l'île orpheline, piège constaté
  diag4/5) → le socket IPC RESTE (fichier présent) ; `--say` sur le socket
  périmé répond **« Connection refused (os error 111) », code 1** — refus
  explicite, jamais un hang (piège passe 18 rejoué en test) ; la RELANCE du
  même stem **GUÉRIT** : pleamar rebind le socket périmé, `--say` répond, la
  journalisation ne contient PAS « already listening ». Aucun bug produit : le
  chemin de relance s'auto-répare.
- **P2 config tronquée** : `state/config.json` tronqué (« {"island":
  {"opacity": {"resting ») POSÉ AVANT le boot d'une sonde île réelle
  (island.luau) → l'île SURVIT ; le journal porte UNE ligne explicite
  « runtime error: 'state/config.json' is not valid JSON: EOF while parsing a
  string at line 1 column 32 » (files.rs:72 — sys.ask lève) ; les défauts
  tiennent (`cfg_op_resting=50`, island.plm:158) ; puis une config VALIDE
  (resting 0.8) est **appliquée (→ 80)** : le WATCHER SURVIT au callback en
  erreur — la limite « lèverait dans le callback » de la passe 21 est mesurée
  et levée par la constatation (le mécanisme pleamar isole l'erreur au
  callback sans tuer l'abonnement). Aucun bug produit : comportement
  exactement celui qu'on veut (échec explicite, récupération).
- **P3 permissions** : parent de `XDG_STATE_HOME` non inscriptible (chmod 555
  — NOTA mesuré : `install -d -m 700` remettrait un dossier EXISTANT à 700,
  l'injection porte donc sur le parent) → launch par le chemin officiel :
  **exit 1** (`set -euo pipefail` — l'échec noyau de `install -d` avorte),
  **stdout VIDE** (jamais de `{"ready":…}` mensonger), stderr explicite
  (« Permission denied »), **AUCUNE île orpheline** (le faux pleamar à cmdline
  préservée n'est jamais spawné), manifeste absent ; stop refuse de même
  (exit 1, stderr explicite). Refus franc > demi-lancement : comportement
  conservé tel quel et épinglé.
- **P4 disque plein simulé** : pont islansia-cava RÉEL (release) sous
  **RLIMIT_FSIZE 520 o** (injection octet-précise par
  `resource.setrlimit` — bash `ulimit -f` compte en Kio : `ulimit -f 1` =
  1024 o et le payload de 639 o passait dessous, mesure diag10) avec faux
  cava à trames réelles → **payloads vivants (639 o) : « File too large
  (os error 27) » explicite ×3** ; **payload silence (403 o) PASSE** — la
  cible colors.json reçoit `cava_alive:false` (l'île reçoit le silence) ;
  **sortie PROPRE 5** (relances épuisées, contrat passes 22/33 — le journal
  porte « relances épuisées (3 tentatives, 3 écritures posées), sortie 5 ») ;
  **colors.json JAMAIS partiel** (atomicité temp+rename vérifiée : tout JSON
  présent dans le banc parse). ARTEFACT DOCUMENTÉ (non un bug) : à 400 o, le
  journal stderr du pont sature LUI-MÊME (400/400 mesuré) et le `eprintln!`
  final panique (exit 101) — l'injection d'un disque plein doit laisser la
  place au canal de diagnostic ; l'injection à 520 o laisse ~230 o aux ~290 o
  de diagnostics.
- **P5 suspend/reprise simulé** : la veille ACPI réelle est INTERDITE
  (changement d'état de session) → simulation par SIGSTOP 6 s / SIGCONT de la
  sonde (mécanique G6/horloge passe 38) : l'île SURVIT ; la cadence est
  MESURÉE avant gel (0.1044 phase/s) et le Δ de phase après réveil vaut
  **RATE × temps mural** (Δ=0.793 pour ~7,6 s de mur, tolérance 0.12) —
  `os.clock()` suit l'horloge murale à travers le gel, aucun retour arrière,
  aucune erreur runtime, le moteur continue (phase 0.5722 → 0.5806 après).

## 4. Gate (chiffré)

- `cargo test --workspace --locked` : **278 verts** (209 core + 10 bin + 11
  cli + 26 launcher + 3 rapport + 3 recuperation + 8 secours + 8 session) —
  re-mesuré cette passe (aucun `.rs` touché) ;
- settings **14 verts** ; islansia-cava (+stable) **47 verts** (43 + 4) ;
- clippy `-D warnings` ×3 (workspace, settings, cava — un hoquet transitoire
  « 3 errors islansia-core » au premier appel cava s'est avéré non
  reproductible : 2 passages consécutifs + re-check forcé verts) ; fmt ×3 ;
- shellcheck + bash -n **×12** (`test_pannes.sh` entre dans le glob
  `scripts/*.sh`) ;
- `validate_artifacts.py` **pass** + `test_validate_artifacts.py` **11/11** ;
- `pleamar --check` ×3 : island.plm **INCHANGÉE** (ok · 124 properties, 496
  instructions, 104 rules, 60 zones), safe-mode.plm ok, dock-maquette.plm ok ;
- harnais **×9 verts** : moteur_titre **17/17 sur DP-3 ET HDMI-A-2** + fail-fast
  démontré, zones_clic, config_bridge TOUT PASSE, doctor_version **7/7**,
  cava_tmpfs TOUT PASSE, mpris_gardes TOUT PASSE, launch_cava **51/51**,
  notifications_owner **51/51 (0 skip)**, **test_pannes 31/31 ×2** ;
- île réelle (79388) + pont (79347) LECTURE SEULE, vivants en fin de passe ;
  zéro processus sonde orphelin (vérifié par sweep comm) ; rien commité.

## 5. Limites honnêtes

1. **Veille ACPI réelle** impossible (interdite : changement d'état de
   session) — P5 est une simulation SIGSTOP documentée ; le garde d'ancrage
   « reprise ré-invalide un ancrage > 30 s » du poll-diff n'est pas rejoué ici
   (il exige un faux daemon MPRIS et 30 s de gel — couvert côté code par la
   passe 38 et media.rs).
2. **Disque plein RÉEL** (quota/ENOSPC noyau sur un fs dédié) non rejoué —
   RLIMIT_FSIZE est le mécanisme de simulation retenu (même syscall `write`,
   même EFBIG) ; l'artefact du §3-P4 (panique 101 quand le JOURNAL lui-même
   sature) est une limite de l'injection, pas du produit, et délimite le
   protocole (520 o).
3. **Le harnais moteur_titre reste épinglé par `ISLANSIA_TEST_SCREEN`** (le
   défaut HDMI-A-2 et la convention CI passe 27 sont conservés) — il VÉRIFIE
   maintenant ce choix au lieu de le supposer : sortie absente → refus ; sonde
   attachée ailleurs → refus ; fenêtre d'observation toujours dérivée.
4. **kscreen-doctor muet** → pas de conclusion anticipée (une reprise, puis la
   preuve d'attachement reste le journal pleamar) ; le check pré-lancement est
   un service, pas l'autorité.
5. `scripts/test_doctor_version.sh` est 0644 dans l'arbre (préexistant,
   inchangé) — les repasses le lancent via `bash` ; les autres harnais sont
   exécutables.
6. P1/P2/P4/P5 tirent des sondes pleamar RÉELLES sur le bureau réel (sortie
   `ISLANSIA_TEST_SCREEN`, convention des harnais runtime) — lectures seules
   du bureau, jamais d'action sur l'île réelle ; en CI sans Wayland le harnais
   n'est pas invoqué (skip documenté passe 27, inchangé).


## Passe 48 (2026-11-14) — Phase 3 P3-8 : settings_btn interactif

Conseil (DeepSeek V4 Flash) : la déclaration `box settings_btn`
(island.plm:983-989) « peut ne pas être une zone cliquable » — la règle
`on press settings_btn while expanded { emit settings_launch }`
(island.plm:998) serait morte et il faudrait convertir en `zone box`.
MANDAT : mesurer avant de trancher, livrer un test d'interaction RÉEL
(clic injecté → settings_launch observé), jamais un `--say` seul.

### 1. Mesure avant (le press existe-t-il ?)

Sonde /tmp (scène renommée `SondeSettings`, stem `sonde_settings`, bus
D-Bus privé `dbus-run-session`, XDG_DATA_HOME implicite du banc, stub
`islansia-settings` au PATH du banc écrivant un marqueur de spawn, sortie
réelle DP-3 2560×1440 — HDMI-A-2 disparue de nouveau). Dépôt JAMAIS touché
avant le tranchage ; l'île réelle (79388) lue en LECTURE SEULE
(mode=0, expanded=false) avant et après.

- **Lecture source** : pleamar `materialize_zones` (compiler.rs:7284-7335) —
  « Of the named shapes, the zones are those some rule names, those declared
  with `zone` and those that carry `active` » ; le filtre :7315 est
  `k.forced || k.active.is_some() || named.contains(&k.name)` où `named`
  rassemble les Id de TÊTE de chaque règle (:7295-7309). `on press
  settings_btn …` nomme le box → le box ENTRE dans `self.zones`. Au runtime,
  l'input region = union des AABB des zones actives ±3 px
  (render.rs:4146-4156, filtre `scene.zones` + `z.active.is_true(c)`), et le
  dispatch presse la zone la plus HAUTE sous le pointeur
  (`pressed = hovered`, render.rs:2246 ; `Trigger::Press(z) => pressed ==
  Some(z.0)`, :2743). La lecture source prédit donc VIVANT.
- **Preuve runtime 1 (zone + input region)** — journal verbatim de la sonde
  avec `PLEAMAR_REGIONS=settings_btn` :

  ```
  regions · zone settings_btn#screen0 · active true · Some([1415.936, 7.936001, 1447.936, 39.936]) · under a closed surface false
  regions · surface 0 (): [[1153, -3, 1407, 12], [1159, 5, 1401, 21], [1169, 14, 1391, 30], [1179, 23, 1381, 39], [1187, 30, 1373, 47], [1412, 4, 1451, 43]]
  ```

  La zone existe (candidate nommé-par-règle matérialisée), elle est ACTIVE
  et son AABB ±3 px ([1412,4,1451,43] = [1415.9−3 … 1447.9+3]) est la
  DERNIÈRE boîte de la région livrée au compositeur : un VRAI clic bureau à
  cette adresse serait LIVRÉ à la surface. Les copies #screen1..3 (sans
  sortie) sont `None` — aucune région fantôme.
- **Preuve runtime 2 (describe json)** : la sonde répond
  `{"active": true, "agent": "yes", "box": [1416, 8, 32, 32], "label":
  "Paramètres", "name": "settings_btn", "role": "button"}` (compact) et
  `[1646, 8, 32, 32]` (étendu, après `--say fact expanded true` + 2,8 s de
  ressort) — la géométrie du bouton est LISIBLE pour dériver les clics.

### 2. Tranchage : le press est VIVANT (conseil infirmé)

Première sonde d'interaction (M1) : clic injecté `--mouse` (mécanique
zones_clic passe 16 — injection interne pleamar, jamais le bureau réel) à
l'ouverture puis au centre du bouton étendu. Première instrumentation
(fact compteur NON déclaré dans la copie .plm) : le handler a TIRÉ mais a
planté sur l'écriture du fact — preuve incidente verbatim :
`logic · runtime error: the scene has no fact called 'settings_fired'. Did
you mean 'settings_open'?` — l'EVENT settings_launch est bien ARRIVÉ au
Luau (la chaîne clic→zone→règle→emit fonctionne). Après déclaration du
compteur à côté de `fact settings_open = false` (island.plm:146) :

```
=== T1 : compact, clic à l'adresse du bouton ===
expanded=false  settings_fired=0
=== T2 : interaction RÉELLE — clic ouverture puis clic bouton étendu ===
expanded=true  settings_fired=1
luau   · sonde: settings_launch recu
SPAWN-SETTINGS pid=1107719 args=
=== T3 : négatif — clic 40 px à DROITE du bouton étendu ===
expanded=true  settings_fired=0
```

TROIS preuves d'émission dans T2 : le fact compteur (`settings_fired=1`),
le log Luau verbatim (`sonde: settings_launch recu`) et le SPAWN RÉEL du
stub (`SPAWN-SETTINGS pid=…`, le `spawn("islansia-settings", {}, …)`
d'island.luau:768 exécuté de bout en bout). **La conversion en `zone box`
N'EST PAS APPLIQUÉE** — elle aurait retiré le peinture du bouton
(`zone` = « a shape that is not painted », compiler.rs:2739-2744) ou dupliqué
l'élément ; le box nommé-par-règle fait déjà le travail, avec l'affichage
identique (aucun octet de shell/ modifié : `--check` island.plm INCHANGÉ
124 properties, 496 instructions, 104 rules, 60 zones = baseline passe 47).

Règle accumulée (complète la passe 16) : l'union AABB des ZONES est
complétée par le fait qu'un box NOMMÉ PAR UNE RÈGLE **devient** une zone
(compiler.rs:7284-7335). Nuance mesurée : l'OPACITÉ 0 (compact :
`35% * index_opacity`) ne désactive PAS la zone — seul `show: false` ou
`active:` bascule `z.active` (shape(), compiler.rs:1904-1930 : « Pressing
what cannot be seen is worse than not being able to press it », mais la
visibilité ici passe par l'opacité, pas par `show:`) → en compact, le clic
à l'adresse du bouton invisible est AVALÉ par la zone (T1 : ni toggle, ni
émission — le garde `while expanded` fait le travail) et ne descend PAS aux
fenêtres en dessous. Comportement préexistant (pas une régression de cette
passe), documenté comme limite.

### 3. Livrable : harnais d'interaction réel scripts/test_settings_btn.sh

NOUVEAU harnais (structure zones_clic : /tmp, scène renommée
`SondeSettingsBtn`, bus privé, PATH stub, trap de nettoyage + kill par
chemin de scène unique) :

- T0a : la sortie demandée (`ISLANSIA_TEST_SCREEN`, défaut HDMI-A-2) est
  vérifiée sur kscreen-doctor (strip ANSI ; muet → service seulement, pas
  l'autorité — limite passe 47).
- T0b : l'attachement est jugé au JOURNAL (« render · surface 0 on DP-3 ·
  2560×128 ») + `get screen.width` > 0 (fail-fast piège passe 39).
- Phase G (géométrie 100 % LUE, aucun pixel épinglé) : `describe json` de
  SA propre sonde compact puis étendu (`--say fact expanded true`, 2,8 s de
  ressort) → point d'ouverture = centre de `hit_milieu_2` compact
  (1280,22), bouton compact (1432,24), bouton étendu (1662,24), négatif =
  centre + 40 px (1702,24).
- T1 compact : clic à l'adresse du bouton invisible → `expanded=false` ET
  `settings_fired=0` (garde `while expanded`).
- T2 interaction RÉELLE : clic d'ouverture (400 ms), clic bouton étendu
  (3600 ms) → `settings_fired=1` + log Luau verbatim ×1 + spawn stub ×1.
- T3 négatif : 40 px à droite (hors zone) → `expanded=true`,
  `settings_fired=0` (aucun faux départ).
- R : le journal `PLEAMAR_REGIONS=settings_btn` contient
  `regions · zone settings_btn#screen0 · active true · Some(…)` — la
  livraison compositor est prouvée dans le même harnais.

Résultat (DP-3) : **3/3 + regions PASS, exit 0** — rejoué ×3 (runs
consécutifs identiques). Vertbatim d'un run :

```
ok    T0a sortie DP-3 vue par kscreen-doctor
ok    T0b journal « surface 0 on DP-3 » (attachement prouvé)
info  géométrie lue : ouverture=(1280,22) bouton compact=(1432,24) bouton étendu=(1662,24) négatif=(1702,24)
PASS  T1 compact garde          -> expanded=false settings_fired=0
PASS  T2 interaction réelle     -> expanded=true settings_fired=1 log Luau ×1 spawn ×1
PASS  T3 négatif hors zone      -> expanded=true settings_fired=0 (aucun faux départ)
PASS  R  input region           -> zone settings_btn active + bounds (PLEAMAR_REGIONS verbatim)
3/3 + regions PASS — le press de settings_btn est VIVANT : box nommé par une règle = zone runtime (passe 48, P3-8)
```

Instrumentation du banc (copies /tmp seulement) : `fact settings_fired = 0`
inséré dans la copie .plm ; handler settings_launch de la copie .luau
incrémenté + log avant le `spawn` (spawn inchangé). Le dépôt n'est jamais
écrit par le harnais.

### 4. zones_clic re-épinglé dynamique (piège passe 45 fermé pour de bon)

`scripts/test_zones_clic.sh` est devenu ROUGE sur l'environnement courant
(L2/L3) : points épinglés HDMI-A-2/1920 (680,40 / 906,42), sortie unique
DP-3/2560 → la forme compacte s'étend [1152..1408] et 906 est tombé hors
forme. Scène INCHANGÉE (compteurs `--check` identiques à la baseline 47) —
échec environnemental, même piège que la passe 45 (HDMI-A-2 disparue) et
moteur_titre avant sa réparation 47. Réparation par GÉOMÉTRIE DYNAMIQUE
(aucune coordonnée codée en dur nouvelle) : phase G lit `describe json` de
SA sonde — P_in = centre de `hit_milieu_2` compact (dans la forme par
construction), P_out = (min_x des zones hit ÉTENDUES − 30, 20) (hors forme
aux DEUX états par construction, marge 30 px > résidu AABB 3 px) — les
trois assertions L1/L2/L3 restent identiques. **RED→GREEN : 3/3 PASS sur
DP-3** (P_in=(1280,22), P_out=(895,20)).

### 5. Gate (chiffré)

- `cargo test --workspace --locked` : **278 verts** (209 core + 10 bin +
  11 cli + 26 launcher + 3 rapport + 3 recuperation + 8 secours + 8
  session) ; settings **14 verts** ; islansia-cava (+stable) **47 verts**
  (43 + 4) — aucun `.rs` touché, baseline re-certifiée ;
- clippy `-D warnings` ×3 (workspace, settings, cava) + fmt ×3 verts ;
- shellcheck + bash -n **×12** verts (test_settings_btn.sh entre dans le
  glob `scripts/*.sh`) ;
- `validate_artifacts.py` pass (180 risk_ids, risk_evidence_linked 11,
  support_matrix 16 lignes) + `test_validate_artifacts.py` **11/11** ;
- `pleamar --check` ×3 verts : island.plm INCHANGÉE (124/496/104/60),
  safe-mode.plm ok, dock-maquette.plm ok ;
- harnais **×10 verts** : moteur_titre TOUT PASSE (DP-3), zones_clic **3/3**
  (re-épinglé dynamique), config_bridge TOUT PASSE, cava_tmpfs TOUT PASSE,
  mpris_gardes TOUT PASSE, doctor_version 7/7, launch_cava 51/51,
  notifications_owner 51/51, pannes 31/31, **settings_btn 4/4 ×3** ;
- île réelle (79388) + pont (79347) LECTURE SEULE en fin de passe
  (mode=0, expanded=false) ; zéro sonde orpheline (sweep pgrep) ; rien
  commité.

### 6. Limites honnêtes

1. **Le VRAI clic compositor→wl_pointer n'est pas rejoué** (interdit : jamais
   de clic réel sur le bureau) — les deux niveaux sont prouvés séparément :
   livraison (AABB du bouton DANS la région du surface 0, journal
   `PLEAMAR_REGIONS` verbatim) puis dispatch scène (clic injecté → règle →
   emit → Luau → spawn). Le maillon manquant (livraison compositor réelle
   d'un évènement wayland authentique) reste couvert par le code amont
   (wayland.rs:633-642 `set_input_region`) et le TODO #8 (clic droit réel).
2. **En compact, l'adresse du bouton invisible AVALe les clics** (zone
   active sous opacité 0) : le clic ne descend pas aux fenêtres en dessous.
   Préexistant (le box est nommé par la règle depuis la passe 15/V2), mesuré
   et documenté, NON corrigé ici (aucun changement de scène au mandat ;
   un correctif — `show: expanded` sur le box — changerait l'affichage et
   la règle `while expanded`, hors périmètre P3-8).
3. **HDMI-A-2 absente de nouveau** : le défaut du harnais reste HDMI-A-2
   (convention passe 16/27) — il FAIL-FAST proprement (T0a/T0b) et tourne
   vert sur la sortie réellement présente via `ISLANSIA_TEST_SCREEN=DP-3`.
4. La sonde M1 initiale a planté sur un fact non déclaré (preuve incidente
   conservée §2) — rappel : un fact écrit par le Luau doit être DÉCLARÉ
   dans le .plm (le runtime refuse l'inconnu), le harnais l'épingle de son
   côté par l'assertion compteur.

# Passe 49 (2026-11-14) — Phase 3 P3-9 : source canonique du span de titre

Ordre : « Unifier la source de vérité du span de titre… une source canonique
et test de non-désynchronisation ». Discipline respectée : sondes /tmp à
scènes renommées AVANT application, île réelle (79388) + pont (79347) LECTURE
SEULE, rien commité.

## 1. Constat mesuré (deux sources — le conseil était exact)

- `shell/island.plm:667` (avant passe) : `let title_span = title_w.width +
  title_win_w + title_fade * 4` — formule de la scène, nourrie par la mesure
  EXACTE du rendu `title_w` (passe 12 : 546.62 mesuré vs 545 px rendus) ;
- `shell/island.luau:294-296` (avant passe) : `current_span() = (fact.title_w_px
  or 0) + (fact.title_clip_px or 0) + 4 * (fact.title_fade_px or 0)` — la
  MÊME addition recalculée par le Luau depuis les trois largeurs pontées.

ÉGALITÉ NUMÉRIQUE VIVANTE aujourd'hui (sonde P1, copie renommée sous /tmp, bus
privé, DP-3) : span publié par une règle de la scène = 888.642, somme des
composantes pontées = 888.642, écart 0.0001 — la désynchronisation est
STRUCTURELLE (deux formules à maintenir d'accord), pas numérique. Conséquence
RENDUE MESURABLE par simulation (sonde P2, copie avec la scène perturbée
`title_fade * 6`, Luau copie inchangée `* 4`) : dp/dt mesuré 0.101279/s
(= 90/888.642 — le Luau est auto-cohérent) × span scène publié 929.602 =
**94.15 px/s rendus au lieu de 90** (+4.6 %). Et le harnais d'alors ne
pouvait PAS le voir : son `tp_span` reconstruisait le span avec la FORMULE DU
LUAU (texte+fenêtre+4×fondu) — auto-cohérent avec le défaut qu'il devait
détecter (l'audit le notait déjà : « le harnais ne couvre que l'état actuel,
pas les évolutions »).

## 2. Verdict et choix (tranché par la mesurabilité)

**La scène (island.plm) est canonique ; le Luau LIT.** Arguments mesurables :
la mesure `title_w.width` est la valeur exacte du rendu (passe 12) et les
lets `title_win_w`/`title_fade` sont évalués vivement à chaque trame côté
scène, sans latence IPC ; les copies Luau arrivent par le pont `on change`
(latence documentée 1.5-11 s après un changement de titre, piège de
première-évaluation). Le chemin inverse (Luau canonique, scène lisant un
fact) aurait fait rendre le titre avec un span périmé pendant cette fenêtre
de latence — les extrêmes de wrap sortiraient de la zone éteinte (saut
visible). Le `.plm` publie donc `fact.title_span_px` et le Luau ne recalcule
plus rien.

## 3. Changement (2 fichiers scène/logique + 2 harnais, aucun .rs)

- `shell/island.plm` : `fact title_span_px = 0` + `fact title_span_req = 0`
  déclarés ; publication du span par les DEUX règles de pont existantes (le
  span est chaîne directe des deux déclencheurs — mesure OU fenêtre) + règle
  de REQUÊTE `on change title_span_req { title_span_px = title_span }` ;
- `shell/island.luau` : `current_span()` = `fact.title_span_px or 0` (plus
  AUCUNE arithmétique de span) ; garde `span <= 1` avant démarrage — ferme
  une division par 0 latente (l'ancien calcul par composantes ne pouvait pas
  valoir 0 avec un titre débordant, le fact le PEUT avant publication) ;
  `poke_title_span()` bascule `title_span_req` quand le span manque alors
  que le titre déborde — la règle de la scène republie. MOTIF : au
  chargement à chaud, aucune règle `on change` ne tire (mesuré passe 14) et
  un fact NOUVEAU resterait à 0 jusqu'au prochain changement de
  texte/fenêtre — le titre serait resté figé au centre sur l'île réelle
  jusqu'à la prochaine piste/molette ; le poke répare en ≤ 1 tour de poll
  (500 ms), idempotent, borné.
- `scripts/test_moteur_titre.sh` : harnais étendu 17 → **22 assertions** (§4).
- `scripts/test_pannes.sh` : correction P5d (§5, hors mandat mais bloquante
  pour le gate).

## 4. Test de non-désynchronisation (permanent, harnais moteur_titre)

- **T9a/T9b** (compact ET étendu) : `title_span_px == title_w_px +
  title_clip_px + 4*title_fade_px` (±0.5) au même instant — le span que
  consomme le Luau est exactement celui de la scène ; toute dérive de la
  formule de la scène (ou un pont incomplet) le rend faux.
- **T9c** (structure) : `island.luau` lit `fact.title_span_px` et ne contient
  PLUS AUCUNE formule de span (grep du motif de l'ancienne recopie) ;
  `island.plm` déclare et publie le fact. La RÉINTRODUCTION d'une double
  source est détectée même si elle reste numériquement égale.
- **T10a/T10b** (auto-réparation) : `--say fact title_span_px 0` (état exact
  d'un premier chargement à chaud) → le Luau bascule `title_span_req` → la
  règle de la scène republie → le cycle repart. Le pont scène→Luau ne peut
  pas rester cassé silencieusement.
- **T4/T6 épinglés au span CANONIQUE** : le pont de test du harnais utilise
  désormais `tp_span = fact.title_span_px` (plus la reconstruction) — si le
  Luau utilisait un span différent de celui de la scène, l'erreur de phase
  T4b explose (≈ 0.106 à 2.3·T pour le cas *6/*4 de la sonde P2, tolérance
  0.02) et la vitesse T6 s'écarte de 90.
- **T0c** : la fenêtre d'observation est dérivée du span canonique publié
  (fail-fast si absent — jamais de fenêtre sur des valeurs initiales).

**RED (capacité de détection, démontrée sur les mesures de la sonde P2)** :
écart T9 = 40.960 px (tolérance 0.5) → ROUGE ; err T4b équivalente = 0.1060
(tolérance 0.02) → ROUGE ; grep T9c sur une copie portant l'ancienne formule
→ ROUGE. **GREEN : 22/22 PASS ×2 écrans réels** — HDMI-A-2 (1920×128 : span
compact 666.4816 / étendu 1063.6022, vitesse 90.00162 px/s, err T4b 0.00076,
T10a républication = 1063.6022, T10b phase 0.6277→0.7296) et DP-3 (2560×128 :
span 888.642 / 1420.9762, vitesse 90.00049 px/s, err 0.00075, T10b
0.5936→0.6698). La sonde P3 (copie SANS perturbation, publication par les
règles RÉELLES du dépôt) confirme avant harnais : égalité 888.642/1420.989
(écart 0.0001), vitesse rendue 90.00 px/s, auto-réparation mesurée (fact
effacé → republié 888.642 → Δphase 0.122), 0 erreur runtime.

## 5. Gate (chiffré) — et une réparation harnais hors mandat mais bloquante

- `cargo test --workspace --locked` : **278 verts** (209 core + 10 bin + 11
  cli + 26 launcher + 3 rapport + 3 recuperation + 8 secours + 8 session) ;
  settings **14** ; islansia-cava (+stable) **47** (43+4) — AUCUN `.rs`
  touché, baseline re-certifiée ;
- clippy `-D warnings` ×3 (workspace, settings, cava) + fmt ×3 verts ;
- shellcheck + bash -n **×13** verts (`islansia.sh` + 12 scripts) ;
- `validate_artifacts.py` pass (180 risk_ids, risk_evidence_linked 11,
  support_matrix 16 lignes) + `test_validate_artifacts.py` **11/11** ;
- `pleamar --check` ×3 verts : island.plm **124 properties / 496 instructions
  / 108 rules / 60 zones** (les facts ne comptent pas dans properties ;
  l'écart au « 104 rules » noté passe 48 = la publication du span sur les 2
  déclencheurs + la règle de requête, comptées par le compteur rules),
  safe-mode ok, dock-maquette ok ;
- harnais **×10 verts** : moteur_titre **22/22 ×2 écrans** (HDMI-A-2 ET
  DP-3 — HDMI-A-2 est REVENUE sur le bureau, la réparation dynamique passe 47
  tient sur les deux sans re-épinglage), zones_clic 3/3, config_bridge,
  cava_tmpfs, mpris_gardes, doctor_version 7/7, launch_cava 51/51,
  notifications_owner 51/51 (0 skip), **pannes 31/31 ×2**, settings_btn 3/3
  + regions ;
- île réelle (79388) + pont (79347) LECTURE SEULE avant/après : état
  identique (mode 0, expanded false, phase 0.5, clip 159.992, fade 20.48,
  color_avg 31.067215) + les deux facts nouveaux à leur défaut
  (title_span_px=0, title_span_req=0 — sans piste, aucune règle ne tire, le
  poke ne s'arme que si un titre long déborde) ; hot-reload absorbé sans
  redémarrage ; zéro sonde orpheline ; rien commité.

**Réparation harnais P5d (`test_pannes.sh`, hors mandat mais bloquante pour
le gate)** : l'assertion suspend/reprise comparait un delta de phase MESURÉ
modulo 1 à un attendu RATE×mur NON modulé. Échec verbatim : « FAIL P5d phase
avancée du montant mural: Δ=[0.058] vs rate×mur (rate=0.1371, pb=0.8762367
pa=0.93447614) » — ces nombres prouvent par eux-mêmes que le MOTEUR est
exact : fenêtre murale ≈ 7.72 s = **1.0582 cycles avancés = rate×mur à
0.0004 cycle près (0.04 %)** — os.clock suit parfaitement l'horloge murale à
travers le SIGSTOP ; l'assertion cassait dès que la fenêtre (6 s de stop + 2
gels --say ≈ 7.4-7.8 s) franchit un cycle (90/span ≈ 7.4 s sur 1920) — flaky
latent au rasoir depuis la passe 47. Correctif : distance CIRCULAIRE (attendu
mod 1, min(d, 1−d)), tolérance 0.12 inchangée. **RED→GREEN : 31/31 ×2.**

## 6. Limites honnêtes

1. **Le store de facts reste GLOBAL entre les copies `screens: each`**
   (passe 13) : le span publié est celui de la dernière copie écrivaine —
   inchangé par cette passe (mouvement cohérent via la fraction ; vitesse
   px/s exacte seulement sur la copie correspondante). La désynchronisation
   INTER-formules est supprimée, pas la mise en commun multi-copies.
2. **La latence de mesure reste visible côté phase** (1.5-11 s après un
   changement de titre, passes 12-13) : pendant la latence le span fact peut
   être périmé d'un cycle — le ré-ancrage conservant la phase rendue (passe
   14) absorbe le changement sans saut ; inchangé.
3. **Le poke tourne tant que le span manque** (poll 500 ms) si les versions
   scène/Luau divergent (Luau neuf, scène ancienne sans la règle de requête)
   — dégradation honnête : titre recentré immobile, aucune erreur,
   réparation au prochain rechargement complet des deux fichiers.
4. **Le vrai titre long de l'utilisateur n'a pas servi de banc** (île réelle
   lecture seule, sans piste au moment de la passe) — le comportement réel
   est couvert par les sondes et les harnais (scènes renommées, bus privé) ;
   la seule « écriture » à l'île réelle a été son hot-reload automatique des
   fichiers du dépôt, vérifié lecture seule avant/après.
5. `scripts/test_doctor_version.sh` n'est pas exécutable (bit +x absent,
   préexistant — les 11 autres test_*.sh le sont) : exécuté via `bash
   scripts/…` (7/7 verts) ; bit non modifié dans cette passe (hors mandat).

# Passe 50 (2026-11-14) — Phase 3 P3-10 : lecture initiale de colors.json (constat INFIRMÉ par la mesure)

Ordre : « Lire initialement `state/colors.json` au démarrage… Livrable :
couleurs initialisées au lancement, test sans écriture nouvelle » (feuille de
route P3-10, proposition DeepSeek V4 Flash). Discipline respectée : sonde /tmp
AVANT application (scène renommée `SondeP310`, bus privé dbus-run-session,
XDG_DATA_HOME isolé, pont réel avec `ISLANSIA_CAVA_PROGRAM` — surcharge
documentée main.rs:80-82), île réelle (79388) + pont (79347) LECTURE SEULE,
**shell/ jamais modifié**, rien commité.

## 1. Constat AVANT (l'hypothèse testée)

L'ordre suppose que la première lecture de colors.json n'arrive qu'à la
PREMIÈRE modification post-boot (mtime) — island.luau:123-147 : `sys.watch` +
`sys.ask("files.read")` DANS le callback, aucun appel au boot. Scénario
redouté : relance N1/hot-reload sur un colors.json EXISTANT inchangé +
silence mémoïsé du pont (passe 23, zéro réécriture) → faits couleur
permanents nuls malgré un fichier contenant un état réel.

## 2. Mesure — la réfutation

1. **Sonde « mesure » (pont déjà vivant, zéro écriture)** : le pont RÉEL
   (binaire dépôt) est alimenté par un faux cava (`ISLANSIA_CAVA_PROGRAM`)
   écrivant des trames ascii réelles **espacées ≥ 100 ms** — piège mesuré en
   route : le pont THROTTLÉ (main.rs:508) SAUTE toute trame arrivée < 100 ms
   après le spawn (fenêtre consommée), puis ne reçoit plus rien — sans
   espacement, AUCUNE écriture ne se produit jamais ; trois trames espacées
   identiques = UNE écriture (mémoïsation), puis le faux cava dort stdout
   ouvert → lecture du pont bloquée, pas d'EOF, **ni payload vivant ni
   payload silence**. colors.json contient un état réel, mtime gelé. L'île
   démarre ALORS : **faits REMPLIS au boot** — band_0=55.555557,
   color_avg=17.256945 (= smooth_avg(energy_avg 49.3056) × 0.35, chemin
   passe 36), mtime inchangé avant/après lectures (S1/S2). BUG NON REPRODUIT.
2. **Source amont** (files.rs:166-186) : le thread watcher initialise
   `last = None` ; au premier poll `modified()` = `Some(mtime)` ≠ `None` →
   **dispatch IMMÉDIAT** quand le fichier existe (et à l'apparition du
   fichier sinon). « L'état initial nul jusqu'au premier changement » est
   faux dans ce build épinglé : le tir initial couvre fichier-présent AU BOOT
   ET fichier-apparu-en-cours.
3. **Île RÉELLE lecture seule** : `--say island "get color_avg"` = **31.067215
   ≠ 0** avec le pont 79347 en silence mémoïsé (valeur exacte du constat
   passe 49) — le scénario « silence mémoïsé → couleur permanente nulle »
   n'existe pas en production.
4. **Scénarios B1-B3** (copie sonde, fichiers pré-écrits, sonde relancée) :
   colors.json (band_0=77, energy_avg 62) ET config.json (0.35/0.9/true/false)
   pré-écrits → **band_0=77, color_hl_R=1, color_avg=21.7, cfg_op_resting=35,
   cfg_op_active=90, spectrum_on=0 AU BOOT**, mtimes prouvés inchangés
   (B1h/B1i) ; fichiers ABSENTS au boot → défauts exacts (B3a-f :
   0/0/50/80/0/1).
5. **JSON invalide au boot** : déjà couvert et épinglé par la passe 47 P2
   (test_pannes 31/31) — « is not valid JSON » tracée une fois (le tir
   initial), défauts conservés, watcher SURVIT (config valide suivante
   appliquée). Re-mesuré (B4) : deux lignes `logic · runtime error: … is not
   valid JSON`, aucune autre conséquence — comportement amont identique.

## 3. MÊME QUESTION config.json — OUI (même mécanique) + DÉCOUVERTE motion.reduced

1. **La projection posée avant le boot est appliquée** — même tir initial
   amont : T5a-c (35/90/0 AU BOOT), mtime inchangé (T5d).
2. **DÉCOUVERTE (hors mandat, finding documenté)** : `motion.reduced` ne
   peut PAS tenir au boot — instrumentation de copie : `apply_config` écrit 1
   à t+4 ms (relu 1 IN SITU), puis **Event::Fact(motion.reduced, 0) du RENDU à
   t+111 ms** l'écrase (attrapé en flagrant délit par un log dans le handler
   `on("fact:motion.reduced")`, qui ne tire que sur Event::Fact) ; répété sur
   une scène MINIMALE (surface + 2 faits). CAUSE : `motion.reduced` (comme
   `color.scheme`) est un fait **NATIF pleamar** publié par le portail
   d'apparence (appearance.rs:10-13 : « at the start, and each time the
   portal says one changed » ; :29-31 ; org.freedesktop.portal.Settings —
   xdg-desktop-portal est ACTIVABLE même sur un bus privé dbus-run-session,
   services système consultés) ; le rendu l'utilise pour figer les ressorts
   (render.rs:2135-2142). La projection passe 21 (island.plm:164
   `fact motion.reduced = 0` + island.luau:197-200) SHADOW un fait natif :
   elle perd la course AU BOOT, et toute écriture est écrasée au prochain
   SettingChanged (l'utilisateur qui bascule les animations système écrase la
   projection). Le harnais T2c (écriture POST-boot, bool true → 1) reste vert
   parce que le portail se tait après son tir initial.
3. **PAS corrigé ici** (hors mandat P3-10) : une correction exige une
   décision — renommer le fait projeté (ex. `cfg_motion_reduced`) et
   re-câbler lecteur (island.luau advance_scroll/start_title_scroll lit
   `motion.reduced`)+table de mapping+harnais, ou accepter que le portail
   gagne (le fait natif fige déjà les ressorts amont). **Décision Master
   requise.** En attendant, T5 n'assert pas motion.reduced au boot
   (commenté dans le harnais).

## 4. Livrable — « test sans écriture nouvelle » (exigence de la feuille de route)

island.luau **INCHANGÉ** : le livrable conditionnel (« si bug confirmé » —
lire_couleurs()/lire_config() + appel au boot) ne déclenche pas, le
comportement demandé existe déjà amont. Les harnais épinglent le contrat :
- `scripts/test_cava_tmpfs.sh` : `lancer()` factorisé + **P6** (fichier
  pré-écrit AU BOOT : band_0=77, color_hl_R=1, color_avg=21.7 — chemin
  energy_avg — et **mtime inchangé P6d = la preuve « sans écriture
  nouvelle »**) + **P7** (repli hex AU BOOT sans energy_avg : 17.5 — compat
  passe 36) + **P8** (absent → défauts). **19/19**.
- `scripts/test_config_bridge.sh` : **T5** (projection pré-écrite : 35/90/0
  AU BOOT + mtime inchangé T5d ; motion.reduced volontairement non asserté —
  §3). T1 reste le scénario complémentaire « absent au boot → défauts ».
  TOUT PASSE.
- Si un amont futur supprime le tir initial (files.rs:172-181), ces tests
  rougissent et la lecture explicite au boot devient le correctif — c'est le
  rôle du pin.

## 5. Gate chiffré

workspace **278/278** + settings **14** + cava **47** (+stable) ; clippy -D
warnings ×3 + fmt ×3 verts ; shellcheck/bash -n **×13** ; validate_artifacts
pass (risk_evidence_linked **11/11**, support_matrix 16 lignes) +
test_validate_artifacts OK ; `--check` ×3 (island 124/496/**108**/60 =
baseline passe 49 — shell/ inchangé) ; harnais **×10 verts** (moteur_titre
TOUT PASSE, zones_clic 3/3, config_bridge T1-T5, cava_tmpfs 19, mpris_gardes
TOUT PASSE, doctor_version 7/7, launch_cava 51, notifications_owner 51,
pannes 31, settings_btn 3/3 + regions) ; île réelle (79388) + pont (79347)
LECTURE SEULE vivants avant/après (color_avg 31.067215 identique) ; zéro
sonde orpheline ; rien commité.

## 6. Incident de gate transitoire (non reproduit) + limites honnêtes

**Incident** : un premier `cargo test --workspace` a montré 1 échec
`session_tests::stop_arrete_l_instance_et_le_superviseur_sans_relance`
(verbatim : `sortie du stop : {"stopped":false,"stale_record_removed":true}`
— l'arrêt juge le record périmé alors que l'instance factice était vivante à
l'assertion précédente). Échec déterministe ×6 pendant ~30 min (y compris
isolé en 1.27 s), puis **vert ×6 sans AUCUN changement de code** ; un
repro manuel du banc (mêmes env/mode/timing ±1.6 s) n'a JAMAIS reproduit ;
la passe ne touche AUCUN .rs workspace (le cargo re-certifie la baseline).
Diagnostic arrêté faute de reproductibilité — suspect : interaction
transitoire d'environnement (processus résiduels de sondes tournant en
parallèle du premier gate complet). À surveiller si réapparaît.

1. **Le tir initial du watcher est un détail amont** (files.rs:172-181) :
   épinglé par harnais, mais comportement non contractuel — si amont le
   change, P6/T5 rougissent et la lecture explicite au boot devient le
   correctif (mécanique déjà spécifiée dans le harnais).
2. **motion.reduced reste écrasé par le portail au boot** (finding §3) — NON
   corrigé, décision de nommage requise avant tout correctif.
3. `color.scheme` est aussi un fait natif portail — aucune projection ne le
   vise aujourd'hui ; même piège si un jour on projette un thème.
4. Le pont réel de la sonde a été alimenté par un faux cava
   (`ISLANSIA_CAVA_PROGRAM`) ; aucune lecture du vrai PipeWire, aucun
   changement d'état de session, jamais de clic bureau.


---

# Passe 51 (2026-11-14) — Phase 3 P3-11 : moniteur KDE Connect repris + étanchéité

**Mandat** (texte exact) : « Vérifier le redémarrage du moniteur KDE Connect et l'étanchéité de ses événements. Claude Fable 5.1 signale l'absence de relance de `gdbus monitor` si le service démarre/redémarre après l'île ; Claude Opus 5 relève l'exposition inutile des lignes complètes de signaux. Livrable : reprise bornée du moniteur et transmission d'un événement minimisé, sans identité de contact. Le changement de minuterie vers les signaux réels reste Phase 1 n°13. » Discipline : sonde /tmp AVANT application (scène renommée, bus privé, faux daemon GIO — mécanique passes 30/38) ; île réelle (79388) + pont (79347) LECTURE SEULE ; kdeconnectd réel jamais tué ni relancé ; JAMAIS le bus réel kdeconnect.

**Fichiers touchés** : `shell/island.luau` (bloc moniteur reworké, +86/-14 lignes), `scripts/test_kdeconnect_moniteur.sh` (NOUVEAU harnais, 37 assertions), ce rapport, PROJECT_CONTEXT.md (condensé + table). **Aucun .rs/.toml** → cargo NON exigé (attendu : non, confirmé par `git diff --stat`).

## 1. Constats (file:line, vérifiés)

1. **AVANT** : `spawn("gdbus", {"monitor", "--session", "--dest", "org.kde.kdeconnect"}, ligne, sortie)` était lancé UNE fois au chargement (island.luau:893-905) et JAMAIS relancé — le callback de sortie ne faisait qu'un log (« kdeconnect absent ou arrêté — mode appel hors service »). Le constat Fable 5.1 est CONFIRMÉ pour la mort du monitor.
2. **Mécanisme amont de mort (épinglé)** : `Event::Process(id, "", code)` (logic_luau.rs:1626-1633) retire l'enfant de `running`/`processes` puis appelle la 4ᵉ fonction du spawn avec (out, code) — c'est LE signal de mort réel. `kill(id)` amont retire d'abord `processes[id]` (:1236-1241) : une mort demandée par nous ne relancerait pas (aucune boucle possible). Au rechargement à chaud, l'ancien monitor est tué par l'amont (logic_luau.rs:497-502 `c.running.drain()` + kill) → la relance au chargement n'accumule JAMAIS de processus (prouvé vivant : l'île réelle 79388, hot-reload absorbé, 1 enfant gdbus frais).
3. **RÉFUTATION du scénario « kdeconnectd meurt en plein flux »** (sonde M, bus privé dbus-run-session, verbatim dans le rapport de sonde) : le monitor SURVIT à la mort du daemon (M3 : kill -9 du propriétaire → monitor VIVANT 1,5 s après, il imprime « The name … does not have an owner ») et le MÊME monitor reçoit les signaux du daemon réapparu (M4 : signaux 1→2). M1 : monitor lancé SANS propriétaire → VIVANT. M2 : daemon démarré PLUS TARD → le signal arrive au monitor D'ORIGINE. **Le cas « le service démarre après l'île » du conseil est couvert SANS relance** ; sur le bus réel, la souscription déclenche même l'activation D-Bus de kdeconnectd par son .service (constat bonus, vérifié sur bus privé). La relance bornée ne sert donc qu'à la mort RÉELLE du monitor : kill externe, crash gdbus, bus de session mort.
4. **Étanchéité (constat Opus 5) — vérifiée ligne à ligne** : le parser ne lit QUE le nom de membre (`telephony.callReceived`) puis le 1ᵉʳ argument (`('callReceived'`/`('missedCall'`) ; le numéro (2ᵉ arg) et le contact (3ᵉ) ne sont jamais extraits, stockés ni journalisés — la ligne D-Bus ne transite que par le paramètre du callback imposé par spawn (§20.1 r.8). pleamar ne journalise PAS les lignes enfants (logic_luau.rs:1606-1612 : Event::Line → call_handler seul point d'entrée) et le stderr du monitor est nulé (spawn sans `{ errors = true }` → Stdio::null, logic_luau.rs:1128). **L'exposition visée n'existe ni dans notre code ni dans l'amont** — épinglé par commentaires (island.luau bloc moniteur) et par le harnais S5 (numéro/nom bidons RÉALISTES semés dans les signaux du faux daemon : grep négatif sur tous les journaux).
5. **Permission `run: "gdbus monitor"`** (command_allowed, logic_luau.rs:280-289) : autorise le binaire `gdbus` avec le préfixe d'arguments `[monitor]` — le reste des arguments est libre ; tout autre usage de `gdbus` est refusé. La relance bornée reste DANS cette permission (même commande, mêmes arguments).

## 2. Mécanique de reprise (island.luau, bloc « MONITEUR KDE CONNECT — reprise BORNÉE »)

- `call_monitor_start()` : spawn sous `pcall` (un spawn impossible lève — logic_luau.rs:1146 — compté comme un échec comme les autres, jamais d'erreur brute au journal, hygiène safe_call passe 29) ; `call_monitor_alive_since = os.clock()`.
- `call_monitor_exit()` (callback on_exit) → `call_monitor_fail()` : compteur d'échecs CONSÉCUTIFS ; si le monitor a tenu ≥ `CALL_MONITOR_STABLE_S` (10 s) le compteur est remis à zéro (la borne sanctionne des échecs consécutifs, pas trois morts espacées de jours) ; à 3 (`CALL_MONITOR_MAX_FAILS`) → décroché permanent : **une seule ligne technique « island: moniteur kdeconnect indisponible »** (style safe_call passe 29), plus AUCUNE relance ; sinon relance après backoff doublé (`CALL_MONITOR_RESTART_MS`=500 → 1000) avec log « island: moniteur kdeconnect relancé (essai N/3) ».
- Aucune boucle infinie : le compteur ne redescend que par un spawn resté vivant, jamais dans la boucle d'échec ; `call_monitor_gone` ferme tout chemin.
- Événement interne inchangé et MINIMISÉ (épinglé) : `route_call_signal("callReceived"|"missedCall")` — le mode appel reçoit un événement sans identité de contact ; le flux réel ne produit que ces deux chaînes (le payload `--say emit` numérique 0/1 reste la route de sonde, passe 30).

## 3. Scénarios (harnais `scripts/test_kdeconnect_moniteur.sh` — 37 assertions, TOUT PASSE ×2 exécutions + sonde ad-hoc 38/38 ×2)

Banc : bus PRIVÉ à CONFIG CUSTOM (dbus-daemon --config-file, servicedir VIDE — pas dbus-run-session), kwin --virtual, île sonde RENOMMÉE copiée du dépôt (`sonde_kdc.plm`/`.luau`), faux daemon C/GIO (mécanique passe 30) avec numéro/nom bidons RÉALISTES (`0612345678` / `Contact Prive Test`) dans les signaux.

| # | Scénario | Résultat |
|---|----------|----------|
| S0 | hygiène de départ | 0 kdeconnectd orphelin (purge préalable par filtre environ) |
| S1a-e | daemon présent → ring traité (mode 3, call_active true) → miss (retour mode 0) | PASS — re-joue la chaîne prouvée passe 30 (T3) sur le code reworké |
| S2a-e | monitor kill -9 → « essai 2/3 » loggé → NOUVEAU pid enfant → ring APRÈS relance traité (mode 3) → miss (0) | PASS |
| S3a-f | daemon ABSENT au boot → monitor vivant, AUCUN décroché → daemon apparaissant PLUS TARD (sentinelle, DANS la session) → ring traité (mode 3) → miss (0) → mort du daemon → monitor SURVIT | PASS — le cas « démarre après l'île » du conseil |
| S4a-g | 3 morts consécutives → « essai 2/3 », « essai 3/3 » → décroché permanent loggé UNE fois (verbatim) → 0 enfant gdbus → toujours 0 trois secondes plus tard (pas de boucle infinie) → un ring n'atteint plus la logique | PASS |
| S5 | étanchéité : numéro bidon, contact bidon, fragment `0612345` — ABSENTS de tous les journaux (île + fake + bus) ; 0 `runtime error` ; 0 `attempt to index` ×3 sessions | PASS |
| S6 | hygiène : DELTA kdeconnectd orphelins nul (fin − début) | PASS |

## 4. Gate (exact, 2026-11-14, arbre non commité passes 18-51)

1. `pleamar --check` ×3 : island.plm ok · 124 properties, 496 instructions, 108 rules, 60 zones (baseline 49 inchangée — island.plm NON touché) ; safe-mode.plm ok ; dock-maquette.plm ok.
2. **11 harnais verts** : les 10 existants re-passés (config_bridge TOUT PASSE, cava_tmpfs TOUT PASSE, doctor_version 7/0, moteur_titre TOUT PASSE, zones_clic 3/3, mpris_gardes TOUT PASSE, launch_cava 51 assertions, notifications_owner 51 assertions, pannes 31 assertions, settings_btn 3/3 + regions) + le NOUVEAU test_kdeconnect_moniteur (37 assertions).
3. `shellcheck islansia.sh scripts/*.sh` + `bash -n` → **clean sur 14 fichiers** (le 14ᵉ est le nouveau harnais).
4. `python3 scripts/validate_artifacts.py` → **pass** (180 risk_ids, risk_evidence_linked 11/11 — porte OK, matrice 16 lignes, 0 native_release_claims) ; `scripts/test_validate_artifacts.py` → **11/11 OK**.
5. **Cargo NON exigé** : aucun .rs/.toml modifié (git diff --stat : shell/island.luau + scripts/test_kdeconnect_moniteur.sh + docs seulement).
6. **Île réelle (PID 79388) LECTURE SEULE, jamais relancée** : vivante, hot-reload du bloc absorbé, **1 enfant gdbus FRAIS** (l'ancien monitor drainé par l'amont, logic_luau.rs:497-502 — preuve vivante de la non-accumulation), `get mode`=0, `get call_active`=false. Le vrai kdeconnectd (PID 2651, bus réel) jamais tué ni relancé (purges filtrées par environ DBUS_SESSION_BUS_ADDRESS).

## 5. Limites honnêtes

1. **La mort réelle du monitor par crash de gdbus/bus n'est pas rejouée en production** — le harnais la simule par kill -9 (le chemin on_exit est le même) ; un crash amont de pleamar tue le monitor avec PDEATHSIG et le superviseur relance l'île entière (hors périmètre du moniteur).
2. **Bruit de fin de course documenté** : à l'arrêt de pleamar, le monitor meurt et l'on_exit peut logger une relance (« essai N/3 ») pendant que la logique se ferme — cosmétique (le after() ne tire jamais), observé dans les journaux de banc à chaque stop propre.
3. **Le backoff n'est pas persistant** : un décroché permanent ne se rétablit qu'au rechargement de la logique (hot-reload/reboot de l'île) — assumé : après 3 échecs consécutifs, un état de l'environnement (dbus absent) appelle une intervention, pas une boucle.
4. **POLLUTION DE BANC MESURÉE (hors mandat, préexistante)** : les harnais qui tournent sous **dbus-run-session** incluent les .service SYSTÈMES — chaque sonde d'île y active le VRAI kdeconnectd et laisse un kdeconnectd ORPHELIN vivant (**373 comptés sur la machine le 2026-11-14**, environ DBUS_STARTER_ADDRESS=unix:path=/tmp/dbus-*, accumulés depuis la passe 30 qui en notait 28 ; +21 créés par la simple série de harnais de CE gate). Les orphelins ont été purgés par filtre environ (le VRAI daemon 2651 conservé, vérifié vivant). Le harnais P3-11 évite le problème à la source (bus custom sans servicedir, S6 en delta) — les AUTRES harnais restent à migrer si on veut une hygiène globale (déjà tracé ici, décision hors P3-11).
5. **Le faux daemon du harnais utilise un chemin de contrôle consommé-avant-émission** : une écriture du banc pendant une émission serait sinon écrasée (piège mesuré — flakes S1b/S2d/S3d de la sonde ad-hoc, fermés structurellement).


---

# Passe 52 (2026-11-14) — Phase 3 P3-13/14 : bornes config + versions

**Mandat** (texte exact P3-14) : « Faire respecter des bornes cohérentes par la configuration et les migrations. Claude Fable 5.1 relève le champ miniature accepté à une seule valeur et un cast qui peut transformer une version de schéma trop grande en v0 ; GPT-6 Astra signale aussi la version mal typée traitée comme v0 et des seuils trop permissifs. Livrable : champs réellement réglables ou retirés, rejet explicite des versions invalides/futures, tests de bornes. Le mapping des réglages consommés reste Phase 1 n°4. » **P3-13** (« valider le type de motion.reduced et son comportement effectif ») = REPORTÉ par décision Master enregistrée passe 50 (fait NATIF du portail d'apparence qui écrase la projection au boot — passe dédiée après la Phase 3) ; NON traité ici (voir limites).

**Fichiers touchés** : `crates/islansia-core/src/config.rs` (constantes + rejets typés migrate() + bornes validate() + 6 tests), `crates/islansia-core/src/projection.rs` (doc-comment invariant SEUL, zéro code), `scripts/test_config_bridge.sh` (T6 + écrire_proj_brut), ce rapport, PROJECT_CONTEXT.md (condensé + table). Settings crate NON touché (14 tests inchangés).

## 1. Constats (file:line, vérifiés)

1. **CAST DE VERSION CONFIRMÉ** (config.rs:346-349 avant correctif) : `object.get("schema_version").and_then(|v| v.as_u64()).unwrap_or(0) as u32` — toute forme non représentable en u64 tombait dans `unwrap_or(0)` donc dans la branche v0 → migration silencieuse vers v1. **Sonde /tmp (crate path-dep, baseline AVANT correctif) : 10 formes ACCEPTÉES à tort** — `"99"` et `"1"` (chaîne), `-1` (négatif), `1.5` (flottant), `1e30` (flottant énorme), `99999999999999999999` (entier > u64::MAX, parsé f64 1e20), `true`, `null` explicite, `[1]`, `{"v":1}` — toutes devenues `schema_version=1` (la 11ᵉ forme `0.5` est couverte par le test unitaire). Seules 99/2 (u64 futur) étaient déjà refusées (« schéma futur 99 refusé ») et 1/0/absent légitimes. Les deux constats du conseil (Fable 5.1 « cast qui transforme une version trop grande en v0 », Astra « version mal typée traitée comme v0 ») tiennent EXACTEMENT.
2. **CHAMP MINIATURE À VALEUR UNIQUE CONFIRMÉ** : `DockSettings.thumbnail_width/height` (config.rs:122-123, défauts 320/180 :133-134) — `validate()` (config.rs:311-315) refuse tout le reste (« miniatures limitées à 320×180 dans cette version ») et le schéma l'épingle en `const` (schemas/config-v1.schema.json:276-281). **Le GUI ne l'expose PAS** (vérifié : aucun Message/row thumbnail dans islansia-settings/src/main.rs — seuls `dock.enabled` (:347, :587-591) ; les champs du GUI sont tous bornés par validate() au Save :365-366, :529-539). Décision : **ASSUMÉ comme constante documentée** `DOCK_THUMBNAIL_WIDTH/HEIGHT` (config.rs:12-20) — le champ RESTE sérialisé (le retirer ferait refuser par `deny_unknown_fields` tout config.json existant qui le porte) ; défauts et validate() lisent les constantes.
3. **SEUILS TROP PERMISSIFS CONFIRMÉS** : trois champs entiers SANS AUCUNE borne dans validate() et sans consommateur câblé (grep) — `dock.auto_hide_delay_ms` (config.rs:120, u32 entier), `privacy.clipboard_ttl_seconds` (:144, u64 entier), `media.lyrics_failure_ttl_seconds` (:173, u64 entier) : 4 294 967 295 ms / 1,8×10¹⁹ s acceptés. TOUS les autres seuils sont déjà bornés en refus typé (opacités 0..1 finies :270-278 ; animation :279-286 ; spectre 4/8/16 bandes + 60 Hz + gain 4 :287-295 ; cache/recal paroles :296-303 ; thème :304-310 ; géométrie geometry.rs:85-137 avec exclusive_zone ≤ 4096).
4. **cfg_op_* HORS BORNES : l'hypothèse « clamp manquant » est RÉFUTÉE aux deux bouts** — côté config, `validate()` refuse un opacity hors 0..1 non finie (refus typé, :270-278) ; côté consommation, `island.luau:172-176` `clamp_pct` re-borne les faits sur [0,100] et les gardes de type (:184-190) ignorent les non-nombres. La projection passe 21 (projection.rs:43-59) projette tel quel MAIS son invariant est double : la seule appelle réelle valide AVANT de projeter (settings main.rs:365-382 : `validate()` puis `save_atomic()` qui re-valide) et la scène re-borne. Défense en profondeur épinglée par config_bridge T6 (nouveau) — un `state/config.json` édité à la main (JSON valide, valeurs 5.0/-0.2) est clampé 100/0 et les types non numériques (chaîne/null) laissent le fait inchangé.
5. **JSON corrompu (comportement passe 47 P2) : inchangé** — le chemin tronqué est une erreur de PARSE serde (avant migrate), que le correctif ne traverse pas ; test_pannes P2 re-passé vert (config tronquée au boot : tracée une fois, défauts, watcher survit) et cli.rs `configurations_invalides_refusees` (tronque.json) vert.

## 2. Mécanique livrée (config.rs)

- **migrate() réécrit** (config.rs:342-401) : match explicite sur le type JSON — absent = hérité v0 → migration (contrat `migrations/v0-to-v1.json` « from: 0 ») ; `Number` non-u64 (négatif/flottant/dépassement) → refus typé « version de schéma {n} invalide : entier entre 0 et 1 attendu » ; tout autre type → « version de schéma invalide : {type} trouvé, entier attendu » (json_value_type — **la valeur arbitraire d'une chaîne ne transite JAMAIS au journal**, §20.1) ; entier > CURRENT → « **version de schéma X non supportée (attendu ≤ Y)** » (libellé exigé par le mandat) ; `u64::from(CURRENT)` comparé en u64 — PLUS AUCUN cast tronquant. **Décisions de tranche** : `schema_version: 0` explicite reste le chemin hérité v0 (documenté au doc-comment) ; `null` explicite = refus (non entier — le champ absent seul signifie « fichier hérité »).
- **Bornes validate() en REFUS TYPÉ** (choix tranché : le style config.rs est 100 % refus — un clamp au chargement masquerait un fichier mauvais dans `islansia check-config`) : `DOCK_AUTO_HIDE_DELAY_MS_MAX=10_000`, `PRIVACY_CLIPBOARD_TTL_SECONDS_MAX=86_400`, `MEDIA_LYRICS_FAILURE_TTL_SECONDS_MAX=604_800` (config.rs:22-28) — défauts 500/3600/86 400 inclus ; messages par champ (« délai d'auto-masquage du dock hors bornes », « durée de conservation du presse-papiers hors bornes », « durée de cache d'échec des paroles hors bornes »). Un futur consommateur élargit la borne avec la version de schéma qui va avec.
- **projection.rs : doc-comment INVARIANT DE BORNES** (projection.rs:24-39) — zéro code changé ; la projection hérite de valeurs validées et la scène re-borne (double protection documentée, épinglée par T6).

## 3. Tests de bornes

**6 tests core nouveaux** (config.rs:495-620) : `versions_mal_typees_refusees_jamais_converties_en_v0` (les 11 formes, message typé exigé, et la valeur de chaîne absente du message) ; `version_future_refusee_avec_message_type_exact` (libellé verbatim + 4294967297 > u32 aussi refusé) ; `version_1_exacte_intacte_et_version_0_explicite_migree` ; `chargement_refuse_les_versions_mal_typees_et_futures` (load réel : 99/"1"/-1/0.5 refusés, v1 charge) ; `miniatures_constante_unique_documentee` (constantes == 320/180, 640 et 641 refusés avec le message) ; `seuils_sans_consommateur_bornes_par_refus_type` (borne inclusive OK, borne+1 refusé par champ). **Harnais config_bridge étendu T0-T6 → 24 checks** : T6a opacité 5.0 → clamp 100, T6b -0.2 → clamp 0, T6c chaîne "0.5" ignorée → fait inchangé, T6d null ignoré → fait inchangé (`ecrire_proj_brut` JSON valide hors bornes — scénario « édité à la main » que l'app ne peut pas produire). Sonde /tmp : baseline 11 ACCEPTÉES → après correctif TOUTES REFUSÉES (messages verbatim consignés).

## 4. Gate (exact, 2026-11-14, arbre non commité passes 18-52)

1. `cargo test --workspace --locked` → **284 verts, 0 échec** (278 baseline passe 46 + 6 : suites 10+11+26+3+3+8+8 cli/launcher/recuperation/secours/session + 215 core).
2. settings **14** verts (crate non touché) ; cava **43+4=47** verts `cargo +stable --locked`.
3. **clippy ×3** `-D warnings` verts (workspace, settings, cava stable) ; **fmt ×3** verts (un tour rustfmt sur config.rs après rédaction).
4. `shellcheck islansia.sh scripts/*.sh` + `bash -n` → **clean sur 14 fichiers** (test_config_bridge modifié re-passé).
5. `python3 scripts/validate_artifacts.py` → **pass** (180 risk_ids, risk_evidence_linked **11/11** — porte OK, matrice 16 lignes, 0 native_release_claims) ; `scripts/test_validate_artifacts.py` → **11/11 OK**.
6. `pleamar --check` ×3 : island.plm (non touché), safe-mode.plm, dock-maquette.plm → ok.
7. **11 harnais verts** : config_bridge **TOUT PASSE (24 checks, T6 nouveau)**, cava_tmpfs TOUT PASSE, doctor_version 7/0, moteur_titre TOUT PASSE, zones_clic 3/3, mpris_gardes TOUT PASSE, launch_cava 51 assertions, notifications_owner 51 assertions, pannes **31 assertions (P2 config tronquée re-vérifiée inchangé)**, settings_btn 3/3 + regions, kdeconnect_moniteur 37 assertions.
8. Binaires release reconstruits avant les harnais (`cargo build --release --locked` workspace + cava stable, copie target/release).
9. **Île réelle (79388) LECTURE SEULE, jamais relancée** : vivante, `get mode`=1, `get call_active`=false. Vrai kdeconnectd 2651 vivant. Hygiène : **20 kdeconnectd orphelins créés par les harnais dbus-run-session de CE gate purgés** (garde cgroup `hermes-gateway.service`, l'autostart KDE jamais touché) — problème structurel déjà tracé passe 51, reste ouvert pour les autres harnais.

## 5. Limites honnêtes

1. **P3-13/motion.reduced NON traité** (décision Master passe 50) : le type réellement livré par le portail au boot est NUMÉRIQUE (Event::Fact 0, sonde chrono passe 50) mais une assertion au harnais config_bridge dépendrait de la présence du portail dans le banc (variable) — le harnais exclut volontairement motion.reduced du boot (commentaire T5) et la passe dédiée re-câblera `cfg_motion_reduced` + lecteur/table/harnais.
2. **Bornes = décision de tranche** : les trois champs n'ont AUCUN consommateur câblé ; les valeurs (10 000 ms / 1 j / 7 j) sont généreuses et incluent les défauts — leur élargissement exige la version de schéma qui va avec (jamais en place).
3. **Le clamp Luau reste silencieux** (pas de « clamp tracé » côté consommation) : toucher island.luau pour un log n'était pas justifié — le chemin de production ne peut PAS produire une valeur hors bornes (refus typé amont) et le scénario hors-borne (édition manuelle) est épinglé par T6 sans bruit de log en silence normal.
4. **`check-config` ne montre que le verdict** : le CLI imprime valid/schema_version — le message typé détaillé passe par stderr d'erreur (code 2), inchangé en forme, contenu plus précis.
5. La sonde de mesure vit dans le scratch auto-purgé (crate path-dep sur islansia-core), pas dans le dépôt — reproductible en recréant les 3 fichiers (Cargo.toml, rust-toolchain.toml copié, main.rs de 40 lignes).
# Passe 53 (2026-11-14) — Phase 3 P3-15/16/19/20/21 : trois lots parallèles (micro-lots), consolidation Master

Mandat utilisateur : petits lots indépendants, diff minimal, tests ciblés, gate complet en fin de groupe ; 3 sous-agents en PARALLÈLE sur des fichiers disjoints, docs partagés consolidés par le Master. Sections lots A/B/C rédigées par les agents, vérifiées et collées ci-dessous.

## Lot A — P3-15/16 (config.rs SEUL)

Schéma SANS aucun mot-clé `default` (0 occurrence) : ses valeurs imposées = 4 `const` (schema_version=1, miniatures 320/180, auto_update="none") toutes conformes à l'autorité config.rs ; la GUI n'est pas une source de valeurs (charge disque ou `IslansiaConfig::default()`, islansia-settings main.rs:299-313) → **AUCUNE divergence réelle, zéro correctif fonctionnel**.

- **P3-15** : test `schema_et_defauts_config_coherents` (config.rs:602) — parse schemas/config-v1.schema.json et compare à `serde_json::to_value(IslansiaConfig::default())` : parité structurelle BIDIRECTIONNELLE (59 champs, additionalProperties:false citée), tout const/default du schéma ≠ défaut = échec NOMMANT le champ et les deux valeurs, défaut hors enum = échec, écart de type = échec. Dents prouvées : `const 320→321` → RED verbatim « dock.thumbnail_width : const du schéma 321 ≠ défaut config.rs 320 », schéma restauré octet-exact (sha256 a519e2…), GREEN.
- **P3-16** : doc table « Statuts des réglages » (config.rs:1-16) — câblé 9 (projection.rs:58-65 → island.luau + privacy.rs:271-299), sans consommateur-réservé 3 (seuils passe 52), constant 4, non câblé 43 (statut nouveau — les classer « réservé » aurait été faux), retiré=aucun explicite ; miroir machine `STATUTS_REGLAGES` + test exhaustivité bidirectionnelle `statuts_reglages_couvrant_tout_le_schema` (:718 — champ nouveau non classé OU statut obsolète → RED nommant le champ ; dents prouvées radius_px). AUCUN retrait/renommage.
- **Décision Master (consolidation)** : dock.enabled classé « non câblé » ACCEPTÉ (consommateur GUI seul vérifié main.rs:347/:589, aucun lecteur runtime) ; finding island.luau:159-163 périmé (« privacy.* aucun consommateur » alors que 5 champs consommés en Rust) — **corrigé par le Master en consolidation** (commentaire, shell/ hot-reloadé sans incident) ; finding `MINIMUM_LUMINANCE=0.08` dupliquée (islansia-cava main.rs:108 vs theme.minimum_luminance) hors portée du test de cohérence (crate hors workspace) — consigné, concordantes aujourd'hui.
- Gate ciblé : `cargo test -p islansia-core config::` 14 verts ; clippy/fmt -p islansia-core verts ; config_bridge TOUT PASSE.

## Lot B — P3-19 (island.luau + harnais titre)

Timer 60 Hz du titre = `every(16, advance_scroll)` (island.luau:395) ; annulation amont EXISTE (`every()→id` + `cancel(id)`, logic_luau.rs:985-1001) → option (a) appliquée : helper `title_visible()` (miroir exact de `show: mode == 1 and media.length > 0`, island.plm:748) gate `advance_scroll` ET `start_title_scroll_if_needed` → `stop_title_scroll()` (cancel) dès que le titre n'est pas rendu ; reprise par les relances existantes (poll 500 ms, diff du tick passe 38), anti double-départ `if scroll_timer then return end` (épinglé T4b). `.plm` INTOUCHÉ (--check baseline).

- Sonde /tmp (scène renommée, bus privé, files isolé) : RED — phase avançait à vide (0.7406→0.9184 hors piste ; 0.1482→0.3239 hors mode lecteur) → GREEN figée au centre (0.5→0.5), cycle reparti à l'injection (0.673→0.849), 0 erreur runtime. Diff sonde↔dépôt vide prouvé.
- Harnais moteur_titre 22→**26** : T11a hors piste immobile+centré, T11b piste réinjectée → repart, T11c hors mode lecteur immobile.
- Île réelle (79388) : hot-reload absorbé, lecture seule — title_phase 0.5→0.5 hors piste (comportement nouveau actif en production).
- Findings : coût CPU delta non mesurable (vsync 165 Hz domine) ; en compact mode 1 le titre est rendu → timer légitimement actif ; **flake** : un passage du harnais a montré 4 échecs transitoires lors de deux exécutions rapprochées par le Master (même sonde, même stem — contention), 4 exécutions suivantes TOUT PASSE ; re-run espacé recommandé (leçon déjà connue passe 50).

## Lot C — P3-20/21 (test_kdeconnect_moniteur.sh SEUL)

- **P3-20** : harnais 37→**55 assertions TOUT PASSE ×2** (session D + sonde ADDITIVE à la copie /tmp — dépôt et île réelle intacts) :
  - S7a/S7d : spawn DÉVIÉ `gdbus call` via run:"gdbus monitor" **REFUSÉ par pleamar AVANT tout fork** (verbatim `'gdbus' is allowed only as \`gdbus monitor…\`, not with [...]` — command_allowed logic_luau.rs:280-289 + :300 ; exactement 1 enfant gdbus = le monitor conforme).
  - S7c : `monitor` sans `--dest` PASSE la permission (préfixe [monitor], args libres) puis **meurt à l'amorçage** (on_exit exit=1 mesuré, aucun flux) — mort de processus, pas un refus de permission.
  - S7e : parser **SURVIT au garbage** — membre inconnu / interface inconnue / arité fausse / 1ᵉʳ arg inconnu ignorés SILENCIEUSEMENT (0 octet au journal île, mode inchangé) — fail-closed par construction des 2 filtres (island.luau:936-941), pas une tracée unique.
  - S7f/g : forme TOLÉRÉE (contact apostrophe/parenthèses/accents → quoting des args SUIVANTS changé, jamais le 1ᵉʳ) → ring routé ; ring réel après rafale routé (survie).
  - Doc du format : ligne réelle `<chemin>: org.kde.kdeconnect.device.telephony.callReceived ('callReceived'|'missedCall', '<numéro>', '<contact>')` (kdeconnect-kde v26.08.1) ; « does not have an owner » ignorée ; le numéro/contact ne transite que par le paramètre du callback (§20.1 r.8, épinglé passe 51).
- **P3-21** : inventaire des **9 contournements amont-épinglés** avec test-détecteur et statut (table intégrale dans le rapport agent, synthèse) : détecteurs automatisés sur (3) tir initial watcher [50] via P6-P8/T5/P2, (4) monitor sans daemon [51] via S3a-f, (5) PLEAMAR_REGIONS [48] via assertion R, (8) tmpfs symlink [23] via cava_tmpfs P1-P8, (9) permission préfixe [51] via S1a + refus S7b ; épinglage comportemental île sur (1) poll-diff [38] — SANS détecteur d'inversion (routes idempotentes) et (2) poke span [49] via T10a/b ; limites assumées sans détecteur sur (6) timers ids non gardés et (7) motion.reduced portail [50] (passe dédiée décidée). AUCUN contournement présenté comme garantie.
- Findings : préfixe mlua `runtime error:` d'un refus capturé sonnait l'hygiène → sonde logge sans préfixe (S5 = erreurs NON capturées) ; S6 delta global bruité par bancs parallèles → rescoped ZÉRO ABSOLU sur les bus du banc ; piège bash `$(helper | wc -l)` = 1 pour « 0 ».
- Gate ciblé : 55/55 ×2 ; bash -n + shellcheck verts ; cargo non exigé (aucun .rs/.toml).

## Gate de fin de groupe (Master, consolidation)

Résultats en fin de section (rejoué après consolidation : gate complet + les 11 harnais + le --check ×3) ; delta git = passes 18-53 cumulées, rien commité ; île réelle (79388) + pont (79347) + kdeconnectd réel (2651) vivants en lecture seule bout-en-bout.

**Correctif Master en consolidation (gate de fin de groupe)** : le gate a attrapé une interaction réelle lot B ↔ test existant — `test_pannes.sh` P5b/P5e rouge (2/31) car le scénario P5 posait `fact mode 1` + titre SANS `media.length` : depuis P3-19 (`title_visible()` = mode 1 ∧ piste), le titre était invisible → timer gelé → plus de défilement à mesurer. Le comportement PRODUIT est correct (le lot B fait exactement son mandat) ; le scénario de test a été ALIGNÉ : injection `fact media.length 180` (mécanique moteur_titre T11b, commentaire en place) → 31/31 ×2 verts (shellcheck vert). Leçon : un micro-lot sur island.luau peut changer les prérequis des bancs qui mesurent le moteur — le gate de fin de groupe reste nécessaire.

## Lot 1 — tranche Vitreus : panneau notifications (2026-11-15)

- **Fichiers** : `shell/panel-notifs.plm` + `shell/panel-notifs.luau` — scène AUTONOME de démonstration, copie conforme de la sonde validée (série replay 84/84 assertions A+B) ; **NON branchée au chemin de lancement** (le raccordement à island.plm est le lot 2, décision Master) ; `scripts/test_panel_notifs.sh` (harnais dédié). `blur.wgsl` NON copié : la variante intégrée est A (verre sobre, aucun asset) ; la variante B (lens image + passes WGSL) reste validée en banc au dossier durable `~/Téléchargements/islansia-sonde-tranche1` (lot 3).
- **Commande** : `pleamar --check shell/panel-notifs.plm` → « ok · 31 properties, 208 instructions, 0 layers, 32 rules, 32 zones », exit 0.
- **Harnais** : `scripts/test_panel_notifs.sh` — 30 assertions (T0 `--check` franc ; vide 8 ; rempli 5 ; dismiss 3 ; molette 3 ; cycles 8 ; regions 2) → **30/30 ×2 verts** + régions isolé 3/3 ; `bash -n` + `shellcheck` verts (SC2015 info pattern des harnais, SC2016 eval voulu — disable documenté SC2329). cargo non exigé (aucun .rs/.toml).
- **Environnement** : banc hermétique — bus privé à config custom (servicedir vide, mécanique passe 51), `kwin_wayland --virtual` 1920×1080 dédié, XDG_*/HOME sandboxés ; scène et logique **COPIÉES du dépôt** dans le banc (le harnais teste bien les fichiers intégrés) ; île réelle jamais contactée (WAYLAND_DISPLAY/bus distincts), vitalité re-vérifiée en lecture seule après intégration (`--say island "get mode"` → 1).
- **Attendu/obtenu** : replié = île SEULE dans l'input region (`regions · surface 0 (): [[861, -3, 1059, 47]]`) ; déployé = île + panneau (`[[669, 41, 1251, 303]]`) ; propriétaire de org.freedesktop.Notifications = la scène du banc ; dismiss ligne + tout-effacer réels ; pagination molette bornée (3 crans + 1 arrière → off 2) ; 20 cycles ouverture/fermeture avec injection (cycle 5) et dismissal (cycle 8) — même PID, aucun processus en plus, journal <120 lignes, 0 « runtime error ».
- **Statut** : testé isolément (banc) et intégré (fichiers du dépôt) — **NON validé sur cible native**, jamais lancé hors banc. Hors périmètre du harnais, déjà outillés : tiers détenteur/perte du bus (test_notifications_owner.sh S3/S3b/S5 — passe 45, test_pannes.sh — passe 47) ; coût par frame = mesure de banc dédiée (PLEAMAR_TIMING, non déterministe en gate ; dossier durable).
- **Pièges épinglés en banc (à consigner en skill sur accord Master)** : la substitution `$k` de `repeat` ne porte que les segments après un POINT (`dismiss.$k`, jamais `dismiss_$k` — describe au pin) ; `at:` d'un `box` est le CENTRE (`from:` le coin — sémantique référence, vérifiée au pixel après capture tronquée) ; un `event` sans `->` ne fait jamais arriver l'émission au Luau (le P1 du conseil, reproduit) ; un banc qui lit après `timeout 5000` valide l'EXPIRATION du runtime, pas le dismiss (timeout 0 = jamais) ; dbus-daemon refuse une adresse `unix:path` portant des octets accentués (sandbox banc sous /tmp).

## Lot 2 — câblage à l'île réelle : surface panel_notifications (2026-11-15)

- **Route** : le patron natif « surface nommée » (référence:281-283 — « a bar and its panel talk through a fact », `open: tuck > 0.01` ferme la fenêtre une fois le repli fini). La scène island.plm porte DEUX surfaces : l'île (128 px, inchangée géométriquement) et `panel_notifications` (360 px, `open: panel_tuck > 0.01`, `panel_tuck` = spring suivi de `if(mode == 2 and expanded, 1, 0)`). Le fond du panneau démarre SOUS le bas de l'île (y = 44) : aucune peinture sous l'île, le z-order des deux surfaces devient sans conséquence (mesuré banc-route : régions `[]` fermée / `[[669, 41, 1251, 303]]` ouverte).
- **Fichiers** : `shell/island.plm` (facts `notif_off`/`notif_count` + prop `panel_tuck` + event `panel_page ->` + surface en fin de scène ; RETRAIT du bloc mode 2 étendu du trapèze : 4 lignes, 8 croix, 4 zones dismiss_$i, « Tout effacer » + clear_btn — le trapèze garde le total `"{notes.count} notifications"` compact/étendu et les icônes mode 0) ; `shell/island.luau` (`fact.notif_count` miroir dans le watcher, `dismiss_row` indexé `notif_off + k`, handler `panel_page` pagination bornée) ; `scripts/test_panel_island.sh` (harnais du câblage). `shell/panel-notifs.plm/luau` RESTENT la référence de banc standalone (harnais lot 1 inchangé).
- **Commande** : `pleamar --check shell/island.plm` → « ok · 136 properties, 540 instructions, 0 layers, 132 rules, 68 zones », exit 0 (--check ×4 verts avec safe-mode/dock-maquette/panel-notifs).
- **Harnais** : `scripts/test_panel_island.sh` — 19 assertions (T0 --check ; T1 fermé au boot ; T2 ouvert mode 2 étendu / fermé mode 2 compact [reset expanded] / ré-ouverture ; T3 3 notifications réelles ; T4 dismiss réel via la surface ; T5 pagination molette réelle injectée [clamp : 6 notifs → maxoff 1 → off 1] ; T6 fermé à mode 0 ; T7 10 cycles sans fuite) → **19/0/0 ×2, rc=0 capturés sans pipeline**, registre pids 4 entrées, 0 vivants ; `bash -n` + `shellcheck` verts.
- **Environnement** : banc hermétique (mécanique lot 1) sur copie du dépôt ; **application au dépôt puis rechargement à chaud de l'île réelle** — vitalité re-vérifiée en lecture seule (`--say island "get mode"/"get notif_off"/"get notif_count"` répondent, les nouveaux facts inclus) ; --check ×4 verts.
- **Pièges épinglés lot 2 (à consigner en skill sur accord Master)** : (1) les `let` de la scène racine sont **INVISIBLES depuis une surface nommée** (`--check` « there is nothing called 'iw' » — contrairement aux `part` qui les lisent ; la surface redéclare ses bases) ; (2) **le wheel injecté ne délivre PAS sur une surface nommée secondaire** ni au-delà de ~3 s (banc-scroll : 3 crans à (960,150) dans `hit_panneau` → 0 incrément ; fenêtre : 2,2/2,4 s = 2/2 délivrés, 3,0 s = 1/3, ≥3,4 s = 0) → la pagination roule sur les TRANCHES de l'ÎLE (surface principale) avec **exclusion mutuelle** : les 5 `mode_step` portent `while not (mode == 2 and expanded)` — sinon chaque cran ferait quitter le panneau ouvert ; la molette sur le CORPS du panneau ne roule donc pas (limite du pin, documentée en commentaire dans la scène) ; (3) `--say "emit event(arg)"` ne porte PAS l'argument au handler (pagination testée par `--mouse` réel, jamais par emit injecté) ; (4) une redirection `>` de `scene.err` au second lancement d'un banc ÉCRASE le journal du premier (T2a passait avant l'écrasement, la lecture post-hoc du journal ne voyait que le run T5).
- **Attendu/obtenu** : boot compact → surface fermée (`[]`) ; mode 2 étendu → ouverte ; mode 2 compact → fermée (reset `expanded`) ; model partagé île↔panneau (`notif_count` 3 → dismiss 2, le compteur du trapèze suit) ; clamp pagination ; 10 cycles mode 2/0 sans fuite (journal <200 lignes, 0 « runtime error », même PID) ; surface fermée au repos (dernière ligne régions `[]`).
- **Statut** : banc + intégré + **rechargé à chaud sur la session réelle** (lecture seule) — NON validé sur cible native. Hors périmètre : le câblage reste dans la scène island.plm — le `session_jetable` complet n'est PAS rejoué à ce lot (réservé au gate de fin de groupe).
- **Lot 3 en parallèle** : le côté Rust/config (`panel_variant` a|b + `panel_lens_path`, schéma, projection, settings, statuts, config_bridge) est délégué à un sous-agent (fichiers disjoints) ; le branchement scène (`lens = image … while panel_variant == "b"`) suivra à sa vérification.

## Lot 3 — réglages matériau du panneau : config, projection, settings (2026-11-15)

- **Fichiers** : `crates/islansia-core/src/config.rs` (`PANEL_VARIANTS: ["a","b"]` l.51, `PANEL_LENS_PATH_MAX_LEN` 4096 l.61, refus typé `validate()` l.402-407, migration héritant les champs absents jamais refusés) ; `crates/islansia-core/src/projection.rs` (`panel_variant`/`panel_lens_path` écrits à la RACINE de la projection state/config.json) ; `schemas/config-v1.schema.json` (2 clés, parité enum/borne) ; `crates/islansia-settings/src/main.rs` (sélecteur `PanelVariantSelected` + options l.272/516/835) ; `config/default.json` (+`"panel_variant": "a"`, `"panel_lens_path": ""` — **déviation documentée** : hors liste autorisée initiale mais exigé par le test épinglé `default_config_identique_a_la_configuration_livree` (cli.rs:87) contre `IslansiaConfig::default()` ; validé Draft 2020-12 par le vrai validateur, gate 5) ; `scripts/test_config_bridge.sh` (T7 fichier-lu clés ignorées + T8 cas hostiles étendus).
- **Vérification Master PAR EXÉCUTION** : `cargo test -p islansia-core --lib --locked panneau` → **4 passed** (`projection_panneau_ecrit_variant_et_lentille`, `variante_panneau_bornee_par_refus_type`, `migration_champs_panneau_absents_herites_jamais_refuses`, `schema_panneau_parite_enum_et_borne_sans_default`) ; `… chemin_lentille_borne` → **1 passed** (221 filtered) ; `bash scripts/test_config_bridge.sh` → **RC=0, 29 ok, « TOUT PASSE »**. Gate workspace complet (`cargo test --workspace --locked`) vert ×2 par le sous-agent ; un flake `cava_bridge::tests::contrat_start_bridge…` (spawn réel de processus CAVA) re-vérifié **vert isolé ×2** — floppeté sous charge des bancs Wayland parallèles, documenté, non lié aux changements.
- **Statut réel** : le réglage est RÉEL côté config/projection/settings (refus typé, projection racine, GUI) mais **SANS EFFET sur la scène tant que le branchement lens/blur n'est pas fait** — statut « partiel » explicite : aucune simulation, aucun bouton factice (la valeur a/b est lue et projetée, la scène ne la consomme pas encore). NON validé sur cible native (GUI non capturé).
- **Reste à faire (lot 4 proposé)** : branchement scène — `island.luau` lit `state/config.json` (mécanique cfg_op_* éprouvée, CONFIG_FILE) → facts `panel_variant`/`panel_lens_path` ; déclaration verre conditionnelle (variante B `lens = image` + `blur = file` avec licence MIT + provenance Vitreus copiées au dépôt) ; sonde de syntaxe `lens = image <let/fact>` au pin AVANT application ; banc A/B + capture, jamais de capture live avant mesure.
- **Correctifs de revue (post-paquet, 2026-11-15)** : **E2** — filet de sortie du banc (`nettoyer_banc` + `trap EXIT/INT/TERM`, installé AVANT le premier lancement de processus) : une passe idempotente sur le registre `BANC_PIDS` (TERM → attente bornée 4 s → KILL, PIDs du banc SEULEMENT — jamais pkill/motif, jamais un processus réel, aucun rm -rf), code de sortie initial préservé (`exit "$code"`, 97 inclus), registre écrit dans `$T/pids` au cleanup. **E3** — en-tête du `.luau` aligné produit (3 premières lignes seulement, logique inchangée). **Preuves E1 (nouvelles exécutions SANS pipeline, `$?` capturé immédiatement)** : run complet 1 → **rc=0, 30/0/0** (10 PIDs au registre, 0 vivants) ; run complet 2 → **rc=0, 30/0/0** (10 PIDs, 0 vivants) ; régions isolé → **rc=0, 3/0/0** (4 PIDs, 0 vivants) ; `bash -n` OK, `shellcheck` = SC2015/SC2016 info voulues (SC2329 disabled documenté ×2). **Chemins 97 déclenchés contrôlée­ment par doubles de banc éphémères sous /tmp (aucune mécanique de production, rien dans le dépôt)** : 97A (shim `dbus-daemon` échouant, en tête de PATH) → **rc=97 conservé**, « adresse du bus privé absente », 1 PID au registre, 0 vivant ; 97B (shim `kwin_wayland` dormant sans créer le socket, dbus réel) → **rc=97 conservé**, « socket kwin absent en 15 s », 2 PIDs au registre (dbus réel + shim), **0 vivant — le filet a tué le shim dormant**. `PROJECT_CONTEXT.md` et `shell/panel-notifs.plm` inchangés par ces correctifs.
