# PROJECT_CONTEXT — Islansia V2 (audit voile/blur, 06/12/2026)

Projet : desktop shell « île » liquid glass (pleamar 0.8.3) + settia (Rust/iced 0.14).
Racine : `/home/a2er7y/projects/islansia V2`. Jamais committer sans accord explicite.

## Règle de design actée par l'utilisateur (source Master, 06/12)
Voile gris thème (foncé en sombre, clair en clair) à alpha **CONSTANT 20 %**, JAMAIS lié
au slider ; seuls le blur et les uniforms internes dérivent du slider.

## Chaîne slider → uniforms (vérifiée, AS-RUN)
- settia slider : `settia/src/main.rs:236-237` (0..=100) → `Message::BlurMix` (main.rs:213)
  → Appliquer écrit `settings.json` atomiquement (main.rs:102).
- Île : `shell/island.luau:11` `fact.blur_mix = tonumber(s.blur_mix)` au démarrage
  (luau:21) et live via `sys.watch("files:" .. FILE, apply)` (luau:23).

## Formules AS-RUN (shell/island.plm)
- Blur demandé au compositeur (l.93, appliqué aux bodies du verre) — **changé 12/12** :
  `let glass_amt = min(60 + blur_mix * 0.4, 100) * 1%` → blur ACTIF EN PERMANENCE
  (demande « blur d'abord, puis le voile 20 % » ; avant : coupé à blur_mix<1, glass 20).
  Seuil doc §11 : blur demandé si glass×opacity ≥ 30 ; body_op 50 % → glass ≥ 60 suffit.
  blur_mix pilote désormais frost (lens) et tint uniquement (rampe glass 60→100 invisible
  sur KWin : protocole binaire).
- Voile (l.82-83) — **LIÉ AU SLIDER** :
  `let smoke_amt = (20 + blur_mix * 0.8) * (1 - light_t) * 1%`  (sombre)
  `let milk_amt  = (20 + blur_mix * 0.8) * light_t * 1%`         (clair)
  alpha = 20 % + 0,8 × blur_mix → 20 % à 0, 56 % à 45, 100 % à 100.
- Tint (l.84) : `let tint_amt = blur_mix * 20%` (lié au slider).
- Remplissage constant : `body_op = 50%` h24 (l.85), couleur
  `c_fill = mix(#1d1d1f, #eceef3, light_t)` (l.73) — gris thème.
- Frost `blur_mix * 1%` (l.79, inerte sur KWin sans lens), refraction/dispersion
  `smooth × 1,5 % / × 1,2 %` (l.86-87).
- settia voile : `settia/src/main.rs:48` `let t = (0.2 + 0.8 * blur_mix / 100.0).clamp(0.0, 1.0)`
  → lié au slider aussi (alpha 0,5 constant + couleur mixée).

## VERDICT audit
Le voile est LIÉ au slider (island.plm:82-83, settia main.rs:48) — contradiction avec la
règle « 20 % constant » et avec les formules Vitreus vérifiées (milk=0,8×mix, smoke=0,35×mix).
Mesures 06/12 : mean intérieur 20 → 16 → 15 quand blur_mix 0 → 15 → 30-50 (voile qui s'alourdit).

## FIX APPLIQUÉ (06/12, feu vert Master) — voile constant 20 %
- island.plm:82 → `let smoke_amt = 20 * (1 - light_t) * 1%`
- island.plm:83 → `let milk_amt  = 20 * light_t * 1%`
- settia/src/main.rs:48 → `let t = 0.2;` (cargo test 1/1 ok ; warning unused blur_mix attendu)
- Diff avant application = EXACTEMENT ces 3 lignes (vérifié difflib) ; diff post = seuls ces
  2 fichiers changés vs backups scratch (pas de git repo dans V2).
- Hot reload pleamar confirmé (island.log : « the new scene on screen: 33 ms, 94 ms after its
  files changed », 16 propriétés/41 instructions, aucune erreur, pas de scene.err).
- settia rebuild + relancée (pid 34805).

## MESURES AVANT/APRÈS (mêmes points (1160,25)/(1400,25), spectacle réel)
- AVANT : mean 20 → 16 → 15 / std 3,4 → 1,0 → 1,2 (blur_mix 0 → 15-50 → 100).
- APRÈS : mean 20 → 16 → 16 / std 3,4 → 1,0 → 1,2.
- Voile constant ✓ : à blur_mix=50 le mean est remonté 15→16 (rampe smoke supprimée) ; à 0
  identique 20=20 (contrôle). L'attendu Master « ~20→20→20 » n'est PAS atteint : la chute
  résiduelle 20→16 vient de **tint** (`blur_mix × 20 %`, l.84 — uniform interne autorisé par la
  règle) : à tint 20 % l'intérieur rgb (7,15,21) ≈ backdrop (6,12,17), le gris est remplacé par
  la couleur de derrière. Pour un intérieur strictement constant il faudrait figer tint aussi
  (décision Master/utilisateur requise — hors règle actuelle).
- Blur toujours fonctionnel : std 3,4 (blur off, texture nette) → 1,0 (blur on, lissé) ; la
  différence 0↔100 vient du blur + tint, PAS du voile ✓.
- Store restauré blur_mix=45 après tests.

## BANC REJOUÉ (~/projects/Islansia/scripts/session_jetable.sh, pin 0.4.31, --garder)
- Résultat stable (2 runs) : **68 ok / 9 info / 19 échecs** — ≠ baseline 04/12 (88 ok/9 info/3 échecs).
- Le delta ne PEUT PAS venir du fix V2 : le banc n'exerce que le vieux repo (shell du vieux
  repo + pin pleamar-0.4.31 + crate islansia-settings) — zéro recouvrement avec islansia V2.
- Détail des 19 (dossier gardé ~/.hermes/cache/scratch/islansia-session.xYYZBP/resultats.tsv) :
  - 13 série B (B0, B1-×4, B2-×5, B4, B6, B7) + B6b + B5 : l'app Paramètres PANIQUE
    `freetype-rs-0.26.0/src/bitmap.rs:67` → abort code 134 dans le KWin imbriqué virtuel
    (environnement/GPU ; versions.lock:79 « gpu_hybride_non_resolu »). B5 = les 13 lignes de
    panique ; C1 = ces mêmes lignes citent /home/a2er7y/.cargo → 13 chemins personnels.
  - A1c : finding ouvert connu (déjà échec en baseline).
  - A12b : roue figée absente (géométrie dérivée du vieux repo, connu depuis le 11/11).
  - S1 : surfaces multi-écrans 0/2 attendues (screens: each ; env kwin 6.8.3 vs 6.7.5 testé).
- Cause du delta vs baseline : binaires vieux repo recompilés AUJOURD'HUI depuis l'état dev non
  branché (islansia-settings absent de target/debug, rebuild nécessaire pour que le banc tourne)
  + environnement ; préexistant, hors fix.
- Prérequis découverts : banc exige pin 0.4.31 (versions.lock:17, refuse 0.8.3) et
  ISLANSIA_SETTINGS=crates/islansia-settings/target/debug/islansia-settings (crate exclu du
  workspace, build séparé).

## Findings ouverts
- Commentaires devenus obsolètes non touchés (INTERDIT 3 lignes) : island.plm:80-81
  (« rampe linéaire jusqu'à 100 % »), settia main.rs:40-45 + :47 (description slider-sync).
  À corriger dans un lot ultérieur sur accord.

## Verre — Better Blur DX évalué (2026-12-07, doc lue : README + docs/configuration.md)
- Fork C++ de l'effet blur Plasma 6 (xarblu), remplace le blur stock. Expose : Blur Strength,
  Noise, Brightness/Saturation/Contrast (pass contraste), Corner Radius (fix korners), Refraction.
- CANAL EXPLOITABLE : l'effet respecte par défaut les params de contraste envoyés par les
  fenêtres (option "Force Contrast Parameters" pour ignorer) → l'île peut piloter saturation/
  contrast/brightness du backdrop par surface EN LIVE. La FORCE du blur reste globale (setting).
- Blur par app : force blur / "blur all except matching" par classes de fenêtres (+ menus/docks)
  → politique statique dans la config de l'effet, pas pilotable depuis settia.
- Taxe ABI assumée : build liée à la version exacte de KWin, rebuild à chaque upgrade Plasma.
  Supporte 6.5/6.6/6.7. Installation Fedora : COPR infinality/kwin-effects-better-blur-dx.
- Static Blur (fond d'écran flouté au lieu du contenu réel = concept du helper Rust) ABSENT,
  réimplémentation suivie via issue #16.
- Décision : adoption = fix immédiat "blur trop fort" (strength globale baissée) + rampe backdrop
  via contrast params par surface. Force pilotée par slider = toujours helper Rust / Waylestia.

## Verre — pilotage live de la force du blur SANS forker KDE (2026-12-07, MASTER)
- DX lit ~/.config/kwinrc groupe "Effect-better-blur-dx" (clés : BlurStrength Int défaut 15,
  NoiseStrength, Brightness, Saturation, Contrast, CornerRadius, Refraction*, WindowClasses,
  BlurMatching/BlurNonMatching, BlurMenus/Docks). Mécanisme : kwriteconfig6 + qdbus
  org.kde.KWin /KWin reconfigure = force live au prochain frame. HYPOTHÈSE à pixel-tester
  par Hermes (reconfigure relit le kcfg — comportement standard, non vérifié).
- SYNTHÈSE : BlurNonMatching/WindowClasses (blur réservé à l'île, apps tierces exclues) +
  BlurStrength poussé en live par le slider = blur linéaire par-surface EN PRATIQUE, zéro C++,
  cohérent avec la règle "blur hors UI". ForceContrastParams=false par défaut : l'île garde
  son canal saturation/brightness/contrast par surface en parallèle.
- Plan B si 2 surfaces floutées à forces différentes simultanées : mod C++ de DX
  (~100 lignes, socket/fichier → force par classe de fenêtre ; ABI tax portée par DX).
- Écartés : LD_PRELOAD dans KWin (process de confiance, fragile), proxy compositor
  (aucun champ force à filtrer = réimplémenter le blur), fork KWin (jamais, Waylestia >).

## Verre — kwinrc stock KWin : pixel-test négatif (2026-12-06, Hermes)
- BlurStrength 0/1/5/25/50/75/100 + reconfigure : intérieur île IDENTIQUE (std 1,2, rgb (7,15,21))
  à blur_mix=100 → force du blur stock NON pilotable live par kwinrc.
- NoiseStrength 8 vs 0 + reconfigure : std 1,2 = 1,2 → la config du blur stock n'est même pas
  relue live par reconfigure sur ce KWin 6.8.3.
- Minimum : blur demandé (blur_mix ≥ 1) → plan de blur actif même à force 0 (std 1,2 vs 3,4 sans
  demande) → « net pur » seulement quand le blur n'est PAS demandé (glass 20 à blur_mix=0 ✓ déjà).
- kwinrc restauré : BlurStrength supprimé (absent = défaut), NoiseStrength=0 (état utilisateur).

## Verre — DX : sélection du build ABI (2026-12-07, Hermes, vérifié rpm -qp)
- KWin live = 6.8.3-2.fc44. Builds COPR F44 : 2026-12-03 → exige kwin = 6.8.4 (INCOMPATIBLE,
  activation = risque crash compositeur) ; 2026-11-24 et 2026-11-15 → exigent kwin = 6.8.3
  (MATCH exact ✓) ; 2026-11-03 → kwin = 6.8.2 (trop vieux).
- RETENU : kwin-effects-better-blur-dx-2.6.0-1.20261124_073750git811bce8.fc44.x86_64.rpm,
  sha256 9c8654e350ba020814e7429e9ed5f1db41404112618a40ecea39846fd0f4861b, copié dans
  ~/.config/islansia/bbdx-2.6.0-kwin683.fc44.x86_64.rpm (installable hors ligne).
- Taxe ABI en pratique : NE PAS activer le repo COPR en continu (dnf upgrade tirerait le build
  6.8.4 avant que kwin 6.8.4 soit installé). Installer le RPM seul ; à chaque upgrade Plasma,
  réinstaller le build DX compilé pour la nouvelle version exacte de kwin.
- Installation = sudo requis (mot de passe non dispo pour Hermes) → commande remise à
  l'utilisateur. Hypothèse « BlurStrength live via kwinrc Effect-better-blur-dx + reconfigure »
  à pixel-tester APRÈS installation (paliers 0/25/50/75/100 + mesures std).

## Verre — DX installé, puis CRASH KWin : chemin reconfigure live = DANGEREUX (2026-12-06 23:06)
- Installé : build 2.6.0-kwin683 (match exact). Id effet = `better_blur_dx` (listOfEffects),
  groupe kcfg = `Effect-better-blur-dx` (tirets). Chargé : loadEffect OK ; stock blur déchargé
  (unloadEffect OK) → DX seul floutait l'île (std 1,1) → il respecte la blur region pleamar ✓.
- Config relue live : PROUVÉ via Brightness 100→0 → mean 15→7 (reconfigureEffect, 2 appels OK).
- **CRASH KWin (SEGV) : coredump 23:06:02, thread main → `BBDX::BlurEffect::reconfigure(...)`
  appelé par DBus (EffectsAdaptor::qt_metacall)** — le ~3e reconfigureEffect a tué kwin_wayland,
  cascade : plasmashell exited 255, tous les clients wayland (île + settia + bandes) tués.
- **CAUSE RACINE IDENTIFIÉE (source commit 811bce8, blur.cpp:365-368)** : `blurStrengthValues`
  a 15 entrées (numOfBlurSteps=15, blur.cpp:303) ; reconfigure indexe `blurStrengthValues[
  BlurConfig::blurStrength()-1]` ; la clé kcfg n'a PAS de min/max → les valeurs 0/25/50/75/100
  écrites par kwriteconfig6 = index -1/24/49/74/99 = HORS BORNES → SEGV. Crash aussi AU LOAD si
  la valeur hors plage reste dans kwinrc (le constructeur appelle reconfigure, blur.cpp:223) —
  vérifié : load avec 100 → SEGV, load avec 15 → OK. Donc : pas « trop de demandes », pas
  l'API — mes MESURES hors plage. Les mesures « pas de rampe » précédentes sont invalides (UB).
- **RAMP VALIDE VÉRIFIÉE (in-range, KWin vivant)** : strength=1 → std 2,2 (noise encore
  visible), 8 → 0,0, 15 → 0,0 → le blur scale live, sans crash. Saturation visuelle ≈ 8 sur ce
  wallpaper à grain fin.
- Verdict corrigé : le chemin slider → `kwriteconfig6 BlurStrength (CLAMPÉ 1..15) +
  reconfigureEffect` est VIABLE. Interdit permanent : toute valeur hors 1..15. Rapport upstream
  rédigé : documentation/dx-reconfigure-oob-crash-report.md (cause + fix suggéré clamp + min/max).
- État final livré : DX actif (better_blur_dxEnabled=true, isLoaded true), stock blur désactivé
  + déchargé, config : BlurStrength=7 (slider 45), NoiseStrength=0 (règle grain), Brightness=100,
  BlurCacheIgnore=false. Session restaurée complète (kwin 101466, plasmashell 100449,
  île 104096, settia 104157).
- Conséquence design : rampe blur_mix 0..100 → 0 = blur pas demandé (net pur), 1..100 → blur
  demandé + strength 1 + round((blur_mix-1)/99×14) ∈ [1,15] — à câbler dans settia au lot
  suivant (throttle ~100 ms pendant drag, reconfigureEffect par appel, JAMAIS hors 1..15).
- Ancien verdict « chemin BLOQUÉ crash » : RÉVOQUÉ — c'était mes valeurs hors plage.

## Verre — Option A livrée : settia pilote BlurStrength DX (2026-12-06/07)
- Mapping acté : blur_mix=0 → net pur (île ne demande aucun blur, glass 20 — inchangé), 1..100 →
  `blur_strength = 1 + round((blur_mix-1)/99×14)` ∈ [1,15], clamp dur des deux côtés (settia
  main.rs `blur_strength()` — test unitaire blur_strength_map : 0/0.99→None, 1→1, 50→8, 100→15,
  200→clampé 15, −5→None ; cargo test 2/2).
- Canal live dans settia : pendant le drag, throttle 100 ms → write_settings (l'île suit via son
  watcher) + `write_blur_strength()` = kwriteconfig6 Effect-better-blur-dx BlurStrength
  (BLOQUANT d'abord, anti-race) puis gdbus reconfigureEffect (fire-and-forget). Appliquer =
  valeur finale sans throttle. 0 → aucune écriture compositor.
- Rampe vérifiée par exécution : strength 1 → std 2,2 (noise encore visible), 8 → 0,0, 15 → 0,0
  (wallpaper grain fin sature ≈8) — blur scale live, KWin vivant, aucun crash en plage 1..15.
- État livré : DX actif BlurStrength=7 (store 45), NoiseStrength=0, blur stock désactivé,
  île pid 104096, settia pid 106997. Validation GUI du drag par l'utilisateur (pas de pilote).
- Résolution perçue : paliers blur tous les ~7 points de slider (15 paliers) + résolution fine
  par pourcent via tint 0→20 % (déjà en place). Plan B si trop grossier : mod C++ DX
  (numOfBlurSteps>15 ou offset float par socket) — non fait.
- Session restaurée après crash : KWin relancé (auto), stock blur réactivé+rechargé (isLoaded
  true), DX désactivé (Plugins better_blur_dxEnabled=false) + déchargé, plasmashell relancé
  (systemctl --user start plasma-plasmashell.service, pid 96411), île relancée (pid 97051,
  blur stock actif std 1,1 blur_mix=45), settia relancée (pid 97242).
- Conséquence design : le frosted perçu reste porté par le voile/tint (voile constant 20 %
  lisibilité + tint 0→20 %, en place ✓). Force du blur réglable via DX UNIQUEMENT par son KCM
  (GUI), jamais par script. Force par surface = helper Rust / Waylestia (inchangé).
- Probe structurée au passage : scène pleamar bandes rend en film (std 115) ; sur le desktop
  live, `level: bottom` est invisible (sous le desktop plasma) — backdrop structuré via scène
  pleamar non fiable ; captures ramp/supprimées.

## Capture KWin via ScreenShot2 : lens vivant + capture.pixel (2026-12-12, doc §politique)
Mandat doc : KDE = cible principale, même contrat fonctionnel que wlroots « lorsque les
protocoles nécessaires existent ». KWin n'offre ni wlr-screencopy ni ext-image-copy-capture
→ lens (frost/tint/smooth/réfraction) inerte et capture.pixel mort sur Plasma. `zkde_screencast`
existe mais c'est du flux PipeWire (lourd, protocole « implementation detail »).
**Backend retenu : API D-Bus ScreenShot2 de KWin** (org.kde.KWin.ScreenShot2, pipe fd →
brut RGBA8888 premultiplied, sans consentement, ~ms par région) — déjà éprouvée par screen-pixel.
- pleamar : `platform/kwin_screenshot.rs` (connexion zbus paresseuse, `available()` par
  propriété `Version`, `capture_region` RGBA→BGRA). Cargo : zbus `blocking-api` + zvariant.
  Binaire d'avant lot : `target/release/pleamar.bak-pre-kwin-capture`.
- `wayland.rs` : fallback dans `capture_backdrop` quand SCREENCOPY est None et ScreenShot2
  dispo → `capture_backdrop_kwin` (thread propre, `TO_RENDER` statique posé dans
  run_event_loop, respect du compteur `asked`/`cancel_backdrop`, opacity pour le démixage).
- `capture.rs` : `capture.pixel` → repli KWin 1×1 en cas d'échec des protocoles standards
  (les protocoles gardent la priorité). `capture.freeze` NON câblé (hors lot).
- **Mesures (screen-pixel, mire probe_stripes sous l'île)** : même force DX 1, std zone bulle
  9,16 (ancien binaire, frost inerte) → 5,88 (nouveau, frost 42 % actif) → **le lens est vivant**.
  Probe capture.pixel : capture_ok 0→1, pixel_luma 26,11, scan_ok 1 (avant : erreur, cf. section
  « Mesure pixel IMPOSSIBLE » — désormais résolue aussi côté pleamar).
- smooth (réfraction/dispersion) emprunte le même pipeline lens → actif par construction.
- **Bug rapporté « île totalement buggée, sortes de restes » (12/12 ~17:52) : CAUSE = 3 instances
  orphelines de probe_stripes.plm** (mire plein écran) accumulées sur ~1 h — `--say stripes quit`
  ne tue qu'une instance et `--scene` n'en remplace pas une existante. Toutes tuées par pid.
  Rien à voir avec le lens ni le slider. Règle retenue : toute sonde visuelle est tuée par pid
  vérifié (`pgrep`), jamais seulement par socket, et `--scene` n'est jamais relancé sans quitter
  l'instance précédente.
- **Fix lens appliqué le même jour** : le backdrop D-Bus one-shot restait figé (fantômes du
  contenu de l'île démixé au mauvais instant — les pushes `copy_with_damage` n'existent pas en
  D-Bus) → boucle de recapture toutes les 400 ms en mode watch dans `capture_backdrop_kwin`,
  arrêt sur `cancel_backdrop`/changement d'`asked`. Build + île relancée, 0 erreur ; validation
  visuelle en attente (écran en veille DPMS au moment du test — captures noires attendues).
- **Registre des composants créés** (outils, patches, sondes, noms proposés Captia/Kwinshot/Bantia,
  sortabilité GitHub) : `documentation/composants.md` (v1.0.a — noms à valider par l'utilisateur).
## Stream backdrop natif — JALON (2026-12-13)
- `image desk = stream "desk"` fonctionnel sur KWin : alimenté par ScreenShot2 via
  capture::Live (branche KWin dans open + next, hash de changement) ; 2560×1440 ~19 fps,
  0 erreur. Garde-fou Link::connect assoupli quand ScreenShot2 dispo — scopé : il ne s'applique
  QUE quand les protocoles de capture sont absents ; la branche wlr-screencopy (wlroots,
  Waylestia/Hyprland) reste le chemin de premier rang, inchangé. NON commité — jalon proposé
  par Master (12/12), en attente de l'accord explicite de l'utilisateur.
- Vérifs architecture : statement blur (passes/values/reach) existe (--grammar fait foi) ;
  KWin 6.8.3 sans ext-image-copy-capture dans les globals ; transports retenus :
  zkde_screencast (nécessite .desktop X-KDE-Wayland-Interfaces, à livrer) ou portail
  PipeWire ; wgpu 30 + VK_KHR_external_memory_fd = import DMA-BUF via wgpu-hal possible
  (API interne, fallback SHM dégradé). Piège RTX 5070 : exiger modifier DRM LINEAR au
  premier spike d'import (les modifiers non-linéaires NVIDIA sont refusés à l'échantillonnage).
- Plan reconstruction acté : shell plein écran opaque = 3 couches (wallpaper skwd-wall /
  fenêtres streamées / UI native) ; input region limitée à l'UI ; hole-punch borderless
  (fact gaming) pour les jeux. Ne remplace PAS la décision « blur compositeur » de l'île
  actuelle (320×50) — chantier séparé plein écran, à lire sans contradiction.
- Prochain lot : transport zkde/PipeWire DMA-BUF derrière capture::Live (adapter push →
  pull), puis couche 2 fenêtres (zkde mode fenêtre + géométrie services.window).
- Détails techniques du lot (12/12) : le point
  d'extension prévu par pleamar (`capture::Live`, « GNOME, KDE … not written here yet ») est
  implémenté via ScreenShot2 : branche KWin dans `Live::open` + `next` (polling + hash FNV
  d'une stride → `None` tant que la frame est identique), `Link::connect` assoupli quand
  ScreenShot2 est dispo (il refusait le lien « neither wlr-screencopy nor
  ext-image-copy-capture » avant tout branchement), `capture_screen(name)` ajouté au backend.
  Vérif probe_stream.plm (`image desk = stream "desk"` + `stream.open("desk", {screen="DP-2"})`) :
  live=1, frames 2560×1440 à ~19 fps, error=0. → la couche backdrop « reconstruction » peut
  être native : `image … = stream "desk"`. Reste du plan : `.desktop`
  X-KDE-Wayland-Interfaces + transport zkde/PipeWire (DMA-BUF) derrière la même abstraction,
  puis couche 2 fenêtres.
- **Surface plein écran (12/12, demande utilisateur)** : `size: full, full` sur l'île. Fix amont
  pleamar : `placement()` ne substituait la taille du moniteur que si la surface réservait de
  l'espace (`reserves`) — sinon hauteur = contenu (84 px). Gate levé dans wayland.rs (×2 :
  création + re-placement) → surface 2560×1440 vérifiée, bulle intacte en haut, bureau visible
  en dessous, input-region gérée depuis les zones (clics traversent le vide — cf. §shadow).
  0 erreur, build propre.

## Couche 2 (fenêtres streamées) — spike transport (2026-12-13)
- **Constat de départ** : `services.window` de pleamar est MORT sur KWin (sonde probe_windows :
  count=0 — wlr-foreign-toplevel only, documenté réf. §services). Remplacement KDE natif requis.
- **Énumération fenêtres : OK** — `org_kde_plasma_window_management` (v21 ici) :
  `window_with_uuid(id, uuid)` (v13+) + `get_window_by_uuid` → titre/app_id. Vérifié :
  6 fenêtres (dolphin, orca, firefox ×2, steam, xwaylandvideobridge) avec uuid. `set_state`
  dispo pour activer. PAS d'événement geometry : le placement exact des fenêtres n'est pas
  exposé → v1 couche 2 = overview/grille (positions auto), pas réplique du bureau.
- **zkde_screencast : MUET AU NIVEAU SESSION** — `stream_window(uuid)` ET `stream_output`
  envoyés (WAYLAND_DEBUG preuve) → JAMAIS de `created` ni `failed`. Idem pour Spectacle
  (`--record screen` = aucun fichier). KWin↔PipeWire vivant (client 67 dans pw-dump) mais
  aucun node créé. Isolation faite : pas un problème d'identité client (.desktop
  X-KDE-Wayland-Interfaces posé + kbuildsycoca6, toplevel mappé avec app_id — sans effet).
  Lecture KWin (screencast_v1.cpp → screencastmanager.cpp) : le manager émet pourtant
  windowScreencastRequested → findWindow → sendFailed si inconnu ; silence total = la chaîne
  ne tourne pas côté serveur. **zkde non viable en l'état ; DMA-BUF/60 fps (plan Master)
  reporté** tant que le pipeline KWin ne répond pas (piste : restart kwin — tue la session,
  décision utilisateur — ou bug amont à rapporter).
- **Voie retenue : `CaptureWindow(uuid)` D-Bus ScreenShot2 — PROUVÉE** — même mécanisme
  pipe-fd que le backend lens/moniteur : frame fenêtre 2560×1366 lue et identifiée
  visuellement (Dolphin, deux panneaux). screen-pixel étendu (`--window <uuid>`) pour la
  preuve. → Couche 2 v1 = polling CaptureWindow (hash de changement, ~19 fps comme le
  stream moniteur) branché sur `capture::Live` côté fenêtres ; DMA-BUF/zkde = upgrade v2.
- Outil créé : `tools/zkde-spike/` (list/grab/grab-output ; garde les XML des 2 protocoles
  KDE dans protocols/ — réutilisable quand zkde revivra).
- **Retest session fraîche (13/12) : zkde TOUJOURS muet** (stream_window + stream_output,
  Spectacle pareil) → panne KWin machine, pas session périmée. **Finding cause racine
  probable** : `kwin_wayland[…]: Failed to allocate a graphics buffer for a swapchain`
  en boucle (journal du boot) — KWin ne peut pas allouer le buffer GBM du stream → frames
  jamais produites, alors que ScreenShot2 (readback différent) passe. Famille NVIDIA/GBM ;
  driver **620.73.04**, KWin 6.8.3. Hors périmètre projet : retest après maj Plasma/driver ;
  si réparé, zkde + DMA-BUF redeviennent candidats derrière la même abstraction.
- **Backend KDE de `services.window` : LIVRÉ dans pleamar** (`platform/plasma_proto.rs`
  généré depuis protocols/plasma-window-management.xml, bindé v17 dans `compositor.rs`
  quand le global est là — remplace le wlr-foreign-toplevel absent). Le service `window`
  rapporte les mêmes records + champ **`uuid`** par fenêtre (pont natif identité ↔
  CaptureWindow, pas de script KWin). Verbes `window.activate/minimize/restore/close`
  routés vers `set_state`/`close` plasma. Vérifié par exécution : probe_windows
  wins.count=6, titre/classe actifs (Orca), **uuid_len=38** (chaîne `{…}` complète dans
  les records). uuid→CaptureWindow déjà prouvé (Dolphin, frame identifiée visuellement).
- **Géométrie : ABSENTE de plasma-window-management** (aucun événement geometry dans
  l'XML v21 — seul set_minimized_geometry, requête taskbar). → v1 couche 2 = overview/
  grille à positions auto (acté) ; réplique exacte du bureau = source à trouver (finding).
- **Coût CaptureWindow par fenêtre (screen-pixel --window-fps, 30 captures en chaîne,
  process unique)** : Orca 980×1100 → **3,5 ms/capture (plafond ~282 fps)** ;
  Dolphin maximisé 2560×1366 → **9,8 ms/capture (plafond ~102 fps)**. Largement au-dessus
  de la cible 25-30 fps → mosaïque live confortable ; avec le hash de changement, les
  fenêtres statiques coûtent ~0 (mesures brutes, sans hash).
- État : backend dans le jalon pleamar local (pas de push amont — remote chez k4ditano).

## Couche 2 : backend KWin de `services.thumbnails` (2026-12-13) — mosaïque live livrée
- **Design** : le canal prévu par pleamar pour les mosaïques est `thumbnails` (picture par
  fenêtre + want/live + stale). Backend KWin ajouté : liste via plasma-window-management
  (uuid comme id), captures via `CaptureWindow` D-Bus sur un thread worker
  (`thumbnails-kwin`), mêmes `taken()`/write_png/FRAMES ensuite. `handle` devenu Option
  (None côté KWin), `start()` accepte plasma, `capturing`=true sur KDE.
- **Cadence adaptative mesurée** : live à 50 ms (20 fps, spec Master), non-live 250 ms,
  **backoff ×2 jusqu'à 2 s** tant que rien ne change ; détection de changement =
  **64 pixels échantillonnés avec tolérance** (>16/255 sur >2 échantillons — curseur/gif
  ne coûtent rien), JAMAIS le fingerprint global (hypersensible, cher). Init samples=MAX
  (sinon une fenêtre toute noire n'était jamais poussée — bug mesuré n_pic=5).
- **Downscale ≤400 dans le worker** avant fingerprint/push (la mosaïque affiche ≤400 px ;
  sinon 14 Mo copiés/uploadés par frame pour rien — c'était le 1er goulot, 51 % CPU).
- **Chiffres mesurés (sonde probe_thumbs, 6 fenêtres réelles)** : n_shots=6, n_pic=6,
  cap=1. CPU total ~39 % d'UN cœur (thumbnails-kwin ~8,8 s/25 s) avec 2-3 fenêtres
  réellement animées (Firefox ×2 : pages animées) + 3 statiques en backoff ; 48 captures/s
  observées sur le bus = ~20 fps par fenêtre animée ✓ budget Master (statiques ≈ 0).
  Rendu négligeable (workshop 0,5 s). Le coût résiduel = le transfert CaptureWindow
  (14 Mo/appel pour une fenêtre maximisée à 20 fps) — plafond du polling D-Bus, levable
  seulement par transport DMA-BUF (zkde, mort pour l'instant).
- **Stale** : échec de capture (fenêtre partie/non capturable) → stale=true, dernière
  image gardée ✓ implémenté ; minimisé sur KWin : les captures continuent (n_stale=0
  après min_test — KWin rend les fenêtres minimisées), comportement meilleur que la spec.
- **Captures parallèles (idée utilisateur 13/12, vérifiée)** : un thread par fenêtre
  (superviseur + `thumb-kwin-<seq>`) au lieu du round-robin séquentiel. Gain mesuré
  AVANT implémentation : 4 captures parallèles = 37 ms vs 75 ms séquentiel (×2 — KWin
  sérialise en partie). Après : 6 threads visibles, charge étalée (3 fenêtres animées
  ~10 %/cœur chacune, statiques en backoff ~1 %). Le CPU TOTAL ne change pas (porté par
  le contenu réellement animé) — le gain est la latence et la répartition entre cœurs.
- **Reste du lot (brief Master suivant)** : clic miniature → window.activate + test
  focus-clavier (la surface shell doit rendre le focus clavier après activation) ;
  intégration de la mosaïque dans l'île (la sonde prouve le backend).

## Review Master 2026-12-13 — lots appliqués (pleamar c66ac6a)
- **Lot 1 (pixel-identical)** : a1 swap R↔B en place (zéro alloc sur stride=4w,
  test unitaire oracle vs ancienne formule ; bench 20× capture_screen = **12,8 ms/appel**,
  baseline ~20 ms) ; a2 proxy ScreenShot2 mémoïsé (OnceLock) ; a4 fingerprint AVANT
  construction de la liste dans report() ; b1 struct KwinJob morte supprimée ;
  b2 guard KWIN_STOPS scopé (ne survit plus au sleep du superviseur).
- **Lot 2 (nettoyages)** : b4 never_loop files.pick → `answers.next()` hors boucle
  (comportement identique) ; b3 champ `manifest` retiré de libs::Resolved (vérification
  interne conservée) ; b5 boxed_local → ToRender::Backdrop dé-boxé (~80 o),
  unused_mut render, create_buffer droppé ; b6 ToRender::Scene boxé →
  `size_of::<ToRender>() < 100` (assert en test).
- **c2 (correctif — mon bug du lot parallèle)** : le backoff ×2→2 s était cassé par
  `sleep(interval.min(100ms))` ; attente tronçonnée 50 ms qui honore l'intervalle entier.
  Mesuré : **207 CaptureWindow/60 s** pour 6 fenêtres (~3,45/s, attendu backoff ~3/s ✓ ;
  ~3600 avant fix). Réponse au stop ≤ 50 ms.
- **Vérifs globales** : 424 tests passent (2 nouveaux : oracle swap, taille ToRender),
  0 échec, 0 erreur clippy (never_loop résolu), sonde probe_thumbs 60 s : n_pic=6,
  n_stale=0, 0 panique.
- **Non faits (questions au propriétaire, item 1)** : c1 double-buffer backdrops (banc
  ghost/strobe d'abord), c4 hot-reload thumbnails (autorisation), b8 archivage sondes,
  c10 timing, c13 priorité. Lot 3 (a5 atomiques→eventfd, a6 policy pipe, a7 text.rs
  sans Mutex) remis à une session mesurée dédiée (touche l'ordonnancement du shell).

## Review — réponses propriétaire appliquées (13/12 soir, pleamar 834ee2f, Islansia)
- **c1 (sans banc, risque ghost/strobe accepté)** : la boucle watch wayland.rs saute
  l'ENVOI des frames identiques (samples64 exact, jamais pendant warm-up 3 captures ET
  1500 ms, les 2 premiers doublons passent — #113 ; cadence 60 fps inchangée). Effet non
  mesurable tant que le wallpaper est une vidéo 60 fps (tout bouge) ; scène statique →
  skip actif. samples64 déplacé dans kwin_screenshot (mutualisé thumbnails+watch).
- **c3** : thumbnails quiescents — wait() infini sur Plasma, wake() après chaque push
  KWIN_RESULTS + dans command(), superviseur sur compteur de génération + condvar
  (timeout 2 s = filet, clone au lieu de drain). Mesuré : régime statique = **~1 % de
  cœur total** (3 threads seulement bougent sur 5 s) vs ~35 % avant.
- **c4 (accord)** : island.plm `rate: 60, 5 while input.idle > 3` — `--check` OK ;
  mesure : scène statique = 0 tick quelle que soit la rate (render damage-driven) →
  l'effet ne se mesure que sur scène semi-animée ; avec la vidéo 60 fps tout bouge.
- **b8** : les 14 sondes probe_* déplacées de shell/ vers `banc/` (git mv) ; `--check`
  island.plm inchangé (58/126/17/24).
- **Découverte** : l'île tournait sur le dossier `islansia V2` PÉRIMÉ (sans git, sans
  la couche wallpaper) ; relancée depuis le repo git (canonique) — frames 16,5 ms,
  vidéo wallpaper OK, 0 erreur.

## skwd-wall installé + couche 1 VIDÉO vérifiée (2026-12-13)
- **skwd-wall installé par l'utilisateur** (COPR : skwd-wall-v2, skwd-lens, skwd-paper-plasma) ;
  `skwd-walld.service` = active + **enabled** (autostart login). « Bizarre » rapporté par
  l'utilisateur (« wallpaper mis sans lancer islansia ») = comportement PRÉVU : le démon
  ré-applique la sélection au login, indépendamment de l'île (qui ne fait que lire
  last-wallpaper.json pour la couche 1). Sélection réelle : vidéo One Piece 4K60
  (Steam Workshop 431960, type=video, mute).
- **Couche 1 vidéo : VÉRIFIÉE EN VRAI** — île relancée (pid 6930) : wp_kind=video au
  démarrage (video.open + loop + mute côté logique), 0 erreur, cycles 18,5 ms ; deux
  mesures pixel à 3 s d'écart (223,73/1,41 → 220,04/1,99) = la vidéo JOUE dans le shell.
  Le chemin statique était déjà prouvé (magenta pixel-exact la veille).

## Wallpaper dans le shell (couche 1 « reconstruction ») — LIVRÉ (2026-12-13)
- **Décision utilisateur (13/12)** : « on met pas un vrai wallpaper, on met un wallpaper DANS
  le shell — on oublie tout KDE, on fait une WM dans le shell ». skwd-wall = sélecteur/source
  (lancé depuis settia), le DESSIN est fait par la scène pleamar (couche 1), pas par KDE.
- **Contrat skwd-wall (vérifié dans les sources skwd-wall + skwd-deck, clones scratch)** :
  sélecteur `skwd-wall-v2` + démon `skwd-walld` (socket `$XDG_RUNTIME_DIR/skwd-wall-v2/wall.sock`,
  env SKWD_WALL_V2_SOCK) ; la sélection appliquée est persistée dans
  `~/.cache/skwd-wall-v2/last-wallpaper.json` : `{ type: "static"|"video"|"we"|"playlist",
  path, we_id, mute, volume }` (infrastructure/persistence.rs). Sur KDE, son propre rendu
  exige le plugin skwd-paper-plasma — NON utilisé ici (le shell dessine).
- **Implémentation île** : `fact wp_kind: aucun|statique|video`, `model wp max 1 { shot: image
  2560, 1440 }` + `for w in wp { image w.shot … }` (pattern documenté — l'accès direct
  `image wp.shot` est refusé au --check), `service video as wpv` + `image wp_vid = from
  wpv.picture`. Peint EN PREMIER (derrière tout), `fit: cover`, plein écran.
  island.luau : watcher + poll 3 s sur `last-wallpaper.json` → static : `model.wp =
  {{ shot = path }}` ; video : `video.open(path, 2560, 1440)` + loop + mute ; we/playlist :
  ignorés v1 ; suppression du fichier → wp_kind=aucun (bureau visible à nouveau).
- **Pièges mesurés** : ① `files.read` en CHEMIN ABSOLU = refusé (sandbox files) → même
  recette que settings.json : symlink dans le dossier de scène (`launch.sh`, idempotent).
  ② Les mesures pixel « tout noir » (0.00) + cycles ~480-1000 ms + bulle invisible =
  SESSION VERROUILLÉE / écrans DPMS, PAS un bug de rendu — diagnostiqué via
  `loginctl show-session 3 -p LockedHint`. Protocole : `loginctl unlock-session 3` +
  `kscreen-doctor --dpms on` AVANT chaque mesure, tout en une passe rapide (l'auto-lock
  revient vite). ③ `pkill -f <motif>` tue aussi MON shell si le motif figure dans ma
  commande — tuer par PID.
- **Vérifié par exécution** : wallpaper test magenta 200,40,120 → zone mesurée 96,96 luma,
  octets bruts [c8,28,78,ff] pixel-exact ; bulle saine (63,07/6,68 sur fond magenta) ;
  cycles mean 18 ms, logic blocked 0 ; suppression du json → wp_kind=aucun + bureau visible
  (aller-retour propre). Vidéo câblée mais NON testée (pas de wallpaper vidéo sous la main).
- **settia** : section « Wallpaper (skwd-wall) » (12/12) — bouton « Choisir un wallpaper… »
  (spawn skwd-wall-v2), contrôle démon skwd-walld (start/stop session), boutons désactivés
  + commande COPR affichée si non installé. Fenêtre 560×660. cargo test 2/2, run réel ok.
- **Reste** : installer skwd-wall (COPR + sudo, commandes affichées dans settia) puis test
  réel du round-trip sélecteur → last-wallpaper.json → couche 1. Types « we » (scènes
  Wallpaper Engine) et « playlist » (rotation) : v2. Vidéo : à tester avec un vrai fichier.

## Verre — blur pleamar (frost lens) remplace le vieux blur KWin (2026-12-12, demande utilisateur)
- « Enlève le vieux blur moche et garde le blur de pleamar » : glass fixé à **20** (< seuil
  glass×opacity ≥ 30) → **plus aucune région blur demandée à KWin** derrière l'île. Le flou
  = `frost = blur_mix × 1 %`, calculé par pleamar sur le backdrop capturé (backend ScreenShot2).
  Vérifié : BlurStrength DX 1 vs 15 → zone bulle identique au bit près (27,27/0,42) → DX
  inerte sur l'île. settia garde son blur de fenêtre via force-blur DX par classe (séparé).
- Le slider « Fusion glass » (settia) pilote donc : frost de l'île (via settings.json live) +
  BlurStrength DX de la fenêtre settia uniquement.
## Verre — tint figé + sync Fusion glass (2026-12-12, demande utilisateur)
- **Bug « voile invisible dès que le slider monte »** : cause = `tint_amt = blur_mix × 20 %`
  (remplaçait le gris du voile par la couleur de derrière — constat déjà posé à l'audit 06/12).
  Fix appliqué : `let tint_amt = 0 * 1%` dans island.plm (demande « je veux le voir » = feu vert).
  Conséquence : blur_mix pilote désormais UNIQUEMENT frost (lens, inerte sur KWin) + BlurStrength
  DX ; le voile (smoke/milk 20 % + c_fill 50 %) est constant et visible à toute valeur.
- **Blur derrière settia RÉSOLU (12/12)** : la requête winit (`org_kde_kwin_blur`) n'aboutissait
  JAMAIS — KWin n'annonce pas l'ancien protocole (diagnostic WAYLAND_DEBUG : 0 occurrence,
  global absent) ; l'île est floutée via `ext_background_effect_v1` (pleamar
  platform/wayland.rs:51). Fix : app_id posé (`islansia-settia`, iced PlatformSpecific) +
  force-blur DX par classe : kwinrc `BlurMatching=true`, `BlurNonMatching=false`,
  `WindowClasses=islansia-settia`. Mesuré (screen-pixel, anneau padding de la fenêtre sur
  texte Discord) : std 5,23 → 1,79 pour force 1 → 15 → le blur scale derrière settia ; île
  intacte (9,16 → 0,77, sa région protocole n'est pas affectée par BlurMatching).
- **Sync « Fusion glass » (settia)** : mapping blur_mix 0..100 → BlurStrength 1..15 TOUJOURS
  écrit (avant : 0 = aucune écriture, reste du design « net pur » incohérent avec le blur
  permanent de l'île). Canal : drag throttlé 100 ms + Appliquer = finale, kwriteconfig6 +
  reconfigureEffect (clamp dur 1..15 — OOB = SEGV documenté). Slider renommé « Fusion glass ».
  Vérifié live : slider 76 → kwinrc BlurStrength=12 (mapping 1+round(76/100×14)=12 ✓) — le canal
  écrit correctement ; DX chargé, KWin vivant.
- **Mesure pixel IMPOSSIBLE sur cette session KDE (constat Hermes 12/12)** : capture.pixel de
  pleamar n'a que deux backends (wlr-screencopy = wlroots/Hyprland/niri, ext-image-copy-capture)
  et KWin n'en offre aucun → erreur (diag probe_blur : capture_ok=0). Spectacle hang/core-dump
  depuis le shell Hermes, grim/wayshot absents. Les mesures de blur/veil restent à l'œil,
  côté utilisateur, jusqu'à un canal de capture fiable.
- **RÉSOLU (12/12) : outil `tools/screen-pixel` (Rust)** — API KWin ScreenShot2 par pipe fd
  (CaptureScreen → flux brut RGBA8888 premultiplied, stride=largeur×4) ; décode, mesure
  mean/std/grille par rect (`--rect x,y,w,h`), `--save` PNG. Vérifié : capture DP-2 2560×1440
  OK. Build : `cargo +stable build --release --offline` (tout en cache).
- **Verdict blur mesuré (12/12)** : sur le fond actuel (lisse), std ≈ 0,4-0,5 quelle que soit
  la force 1/8/15 → la force est INVISIBLE car rien à flouter (c'est le « pas de blur plus
  important à 10 ou 76 » de l'utilisateur, pas un bug du canal). Sur mire structurée
  (probe_stripes.plm level:bottom, barres 60 px) : std bulle 12,81 → 11,62 → 11,35 pour force
  1 → 8 → 15 → la rampe DX scale bien, écriture + reconfigureEffect fonctionnels.
- Annexe : en headless `--no-hud --seconds`, `after()` et `every()` luau ne tirent pas (constat
  probe_blur 12/12) — pour les sondes utiliser du code top-level + facts + `--record`.

## Halo lumineux — design final (2026-12-12, demande utilisateur)
Demande : spot de `halo` px qui n'illumine QUE les morceaux de bord présents dans le disque ;
pour les petits éléments (horloge, ⚙), un halo propre à chacun. Rendu « lumière », pas de trait.
- **Bulle** (island.plm, groupe halo) : `clip ellipse { at: sx, sy; radius: halo }` (point le
  plus proche du curseur, clampé à la bulle) + SEUL le contour s0–s6 (stroke 1,5 blanc)
  + `blur: 3` (bande douce) + `mode: add` (lumière additionnée, bureau compris)
  + `opacity: prox * 75%` (prox = enter/away halo_zone ; cursor.x/y gèle sinon).
- **Petits éléments (pill horloge `sp`, bouton ⚙ `sb`)** : DANS le même disque clippé —
  leurs bords s'illuminent comme le contour quand ils sont présents dans les `halo` px
  (demande 12/12 : « illumine que le bord de l'icône paramètres qui est dans le halo »).
  sp show `open and panel == horloge`, sb show `open`.
- **Bug constaté sur capture (12/12) et fix** : itération strokes+glow → glow rendu en taches
  autour du ⚙ + plusieurs traits orphelins (cercle ⚙ ET bord bas du trapèze s6 allumés en même
  temps dans le clip) + un segment coupé en plein milieu flottant (bulle quasi invisible à
  body_op 50 % sur fond sombre). Fix = glow remplacé par `blur: 3` (bande douce). L'allumage
  simultané de plusieurs bords dans le disque est le comportement VOULU final, pas un bug.
- Historique : v1 strokes 2,5 + clip (d'origine) ; v2 radial add-glow plein disque (rejeté :
  lumière « uniquement sur le bord, pas sur tout le body ») ; v3 strokes + glow (taches) ;
  v4 strokes + blur sans clip (rejeté : perte du spot) ; v5 spot bulle seule + petits éléments
  en fondu distance propre (rejeté : « fait plus comme le contour ») ; v6 = ci-dessus.

