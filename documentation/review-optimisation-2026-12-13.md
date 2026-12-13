# Review complète + optimisation — Islansia V2 + moteur pleamar (2026-12-13, v1.0.a)

> Mode proposition uniquement : **aucune modification de code appliquée, aucun commit**.
> Méthode : 5 sous-agents modules (capture, rendu, langage, services, scène) + revue
> croisée 3 sous-agents (verdicts CONFIRMÉ / NUANCÉ / INFIRMÉ contre le code, pas contre
> la plausibilité). Chemins `src/…` = moteur `/home/a2er7y/Téléchargements/Islansia-amont/pleamar`
> (0.8.3 + 4 commits locaux KWin, arbre propre, jamais push). Chemins sans préfixe = dépôt V2.

## Lectures déclarées

| Lu en entier (Master) | Lu par sous-agents (rapports vérifiés en croisé) |
|---|---|
| PROJECT_CONTEXT.md (331 l.) | capture.rs, kwin_screenshot.rs, thumbnails.rs, compositor.rs, stream.rs, screen.rs, lens.rs |
| capture.rs (1159 l.) | render.rs (boucle complète + extraits ciblés), gpu.rs, soften.rs, text.rs, shapes.rs, shaders.rs |
| kwin_screenshot.rs (118 l.) | compiler.rs (extraits + grammar), scene.rs, from_file.rs, logic_luau.rs, stamp.rs, vocabulary.rs, libs.rs |
| wayland.rs:975-1114 (fallback KWin) | mpris.rs, notifications.rs, pulse.rs, sound.rs, networkmanager.rs, bluez.rs, iwd.rs, appearance.rs, clock.rs, system.rs, tray.rs, plasma_proto.rs, mod.rs, files.rs |
| shell/island.plm + island.luau | settia/src/main.rs, launch.sh, tools/screen-pixel/src/main.rs |
| settia/src/main.rs, launch.sh, screen-pixel/src/main.rs, files.rs, documentation/composants.md | — |

**Non lu** : les 3 000 dernières lignes de `logic_luau.rs` et la majeure partie de `render.rs`
en lecture directe Master (couverts par sous-agents + revue croisée) ; `shape.wgsl` (protégé) ;
`dmabuf.rs`, `agent.rs`, `terminal.rs`, `video.rs`, `camera.rs` (hors chemins vivants de l'île).
Skill `islansia-context-first` chargé ; serena activé sur pleamar (session bb1d9c3b).

## Baseline mesurée (13/12, réel)

| Mesure | Résultat |
|---|---|
| `cargo +stable build --release --locked` (pleamar) | OK, **3 warnings** (`libs.rs:139 manifest`, `thumbnails.rs:481 KwinJob`, `thumbnails.rs:585 drop(&ref)`) |
| `cargo +stable test --locked` (pleamar) | **421 pass / 28 ignored** (16 suites, 8,6 s) |
| `cargo +stable clippy --all-targets --locked` | **255 warnings + 1 erreur** `never_loop` (`files.rs:160`) |
| `cargo +stable test --locked` (settia) | 2/2 |
| ScreenShot2 DP-2 2560×1440 | 14 745 600 o (stride 10240), **~20 ms/appel (~13 ms CPU)** |
| ScreenShot2 région 1×1 | ~17 ms (~9 ms CPU) |
| Île réelle au repos (pid 31028) | ~1 % CPU total (render ≈ 0,7 % cœur) |
| Threads services vivants | files watcher 4 réveils/s ; media 8 threads ; audio 2 connexions PipeWire ; clock 1/min ; aucun net/bt/tray/apps |

Tout seuil de régression sur ces chiffres est **bloquant** pour la proposition concernée.

## Orphelins de la consigne — verdict par grep exhaustif (3 arbres : V2, amont, ancien Islansia)

- `media.rs`, `lyrics.rs`, `cava_bridge.rs`, `fallback_route()`, `GenerationStore` : **inexistants**
  dans les trois arbres. Ne pas les traiter ici (ils appartiennent à une autre consigne/projet).
- « 43 réglages non câblés » : **0 sur 8 dans settia V2** — chaque chaîne Message → store →
  fact → scène prouvée ligne à ligne (blur_mix, halo, smooth, shape_rest/dev, attached_rest/dev,
  notif_backend). Le chiffre 43 vient vraisemblablement de l'ancien `islansia-settings`.
- Dead code réel confirmé : `libs.rs:139` (`Resolved.manifest`, lu seulement en test),
  `thumbnails.rs:481` (`KwinJob`), `thumbnails.rs:585` (`drop` sur référence),
  `shapes.rs:282` (`Shape::distance`, `#[allow(dead_code)]`).

---

# (a) Gains perf sans risque (pixel-identique par construction)

## a1 — kwin_screenshot.rs:99-117 : swap RGBA→BGRA en place, suppression du 2ᵉ Vec
- **Problème** : chaque capture produit 2 Vec plein cadre (`bytes` puis `out`) et **14,75 M `push`
  par frame 2560×1440** (3 686 400 px × 4). Les deux Vec coexistent (~29,5 Mo).
- **Cause racine** : permutation pure R↔B par groupe de 4 octets, sans changement de taille ;
  faisable en place (`chunks_exact_mut(4).for_each(|p| p.swap(0,2))` — idiomatique déjà utilisé
  dans le même moteur, capture.rs:418-422). Équivalence octet pour octet prouvée en revue croisée
  (alpha et G inchangés ; premultiplied = valeurs, pas positions).
- **Gain** : −14,06 Mio alloués+copiés par frame ; sur le watch backdrop ~60 captures/s =
  −885 M push/s. Mesuré à l'exécution : ~20 ms/appel dont ~13 ms CPU → une partie est cette conversion.
- **Risque** : faible. ⚠️ Point trouvé en croisé : la boucle actuelle **ignore le padding de stride**
  (alloue `height*stride` mais compacte `width*4`/ligne — si KWin livre stride > width×4, `out`
  contient des zéros en fin). La version en place doit gérer stride ≠ width×4 explicitement.
- **Acceptation** : `tools/screen-pixel --save` AVANT/APRÈS → PNG bit-identiques (plein écran +
  région 1×1) ; micro-banc `Instant` ×20 sur `capture_screen("DP-2")`, médiane ; tests capture.rs verts.

## a2 — kwin_screenshot.rs:73-79 : proxy zbus recréé à chaque appel
- **Problème** : `Proxy::new` par capture (60/s backdrop + 40/s stream + 10/s/fenêtre vignettes) ;
  seule la `Connection` est mémoïsée (`OnceLock`:17).
- **Gain** : ~10-50 µs/appel + allocations évitées ; trivial (`OnceLock` comme `available()`).
- **Risque** : quasi nul. **Acceptation** : banc 1000 `capture_region(…,1,1)` ; captures identiques.

## a3 — capture.rs:572-594 : ne convertir que si le hash brut change (next_kwin)
- **Problème** : le hash de changement est calculé **après** la conversion → bureau statique =
  ~40 × (D-Bus + pipe 14,7 Mo + 14,75 M push)/s pour zéro frame émise (~0,59 Go/s de pipe + conversion).
- **Proposition** : variante `capture_screen_raw` (RGBA brut + stride) ; hasher le brut **en incluant
  (width, height, stride)** (croisé : sinon faux négatif si géométrie change) ; convertir seulement
  si changé. Hash brut/converti équivalents (bijection).
- **Gain** : suppression de 100 % de la conversion sur frames jetées (~0,2-0,6 cœur au repos sur
  le stream desk — chemin du jalon 13/12, pas l'île actuelle).
- **Risque** : faible. **Acceptation** : probe_stream.plm fps/live inchangés ; `getrusage` thread
  stream 10 s statique avant/après ; test unitaire 2 frames identiques → `None`.

## a4 — thumbnails.rs:653-683 : fingerprint AVANT construction de la liste (report)
- **Problème** : liste SysValue complète (clones id/title/app/picture par fenêtre) construite puis
  jetée quand le fingerprint `format!("{:?}")` est identique (cas dominant).
- **Gain** : micro-allocations par tick (~10 Hz) ; fix gratuit (inverser l'ordre). **Risque** : nul.
- **Acceptation** : probe 6 fenêtres du lot 31f10c3 : séquences de changements identiques.

## a5 — mpris.rs:173-193 + 74-110 : double énumération des lecteurs
- **Problème (confirmé croisé)** : chaque rapport = `active_player()` puis `all_players()` →
  **2 ListNames + 2N PlaybackStatus + N Identity** ; au minimum 3N+6 appels D-Bus/rapport.
- **Proposition** : un seul snapshot `{nom, proxy, playing, identity}` réutilisé pour la sélection
  et la liste. **Gain** : N=1 : 9 → 7 appels (−22 %) ; N=2 : 12 → 9 (−25 %).
- **Risque** : très faible (ordre de sélection conservé). **Acceptation** : bus privé + 2 faux
  lecteurs MPRIS : `ListNames=1`, `PlaybackStatus≤N` par rapport ; `json_encode(media)` identique.

## a6 — notifications.rs:301-320 : report()/history() construits sans consommateur
- **Problème (confirmé croisé)** : `dispatch` calcule `(hub.report(), hub.history())` + fingerprints
  Debug **avant** de tester `LISTENER`/`HISTORY_LISTENER` ; l'argument de dispatch est un 3ᵉ
  `hub.report()` jeté. **Gain** : 3 constructions de liste → 1 par changement (−67 %).
- **Risque** : très faible. **Acceptation** : test instrumenté : listener liste seul = 1 report,
  0 history ; avec historique abonné : comportement identique.

## a7 — sound.rs:476-480 : Vec de mixage alloué par paquet
- **Problème** : `vec![(0.0,0.0); out.len()/4]` par `mix()` (~25-100/s) ; scratch réutilisable
  (pattern `window.clear()` déjà présent). **Gain** : 1 alloc/paquet supprimée, sortie bit-identique.
- **Acceptation** : banc 10 000 buffers : sortie identique, 0 alloc en régime permanent ; tests sound.

## a8 — gpu.rs:6831-6835 : `special` alloué par span même sans marqueur
- **Problème (confirmé croisé)** : 4 `collect`/`extend` + tri par span par passe, même quand les
  4 listes (particles/blends/pictures/veils) sont vides. **Gain** : 1 alloc/span/passe évitée
  (early-exit + scratch réutilisé). **Risque** : très faible (ordre de tri conservé).
- **Acceptation** : `PLEAMAR_CHECK_SHORTCUTS=1` 60 s sans ligne `check ·` ; frames filmées identiques.

## a9 — text.rs:1975 : HashSet<LiveKey> reconstruit avec String clonés par compose
- **Problème** : 1 `String` alloué par image live par frame. **Portée île : nulle aujourd'hui**
  (aucune image live dans island.plm ; devient pertinent avec le stream desk). **Risque** : très faible.
- **Acceptation** : tests text.rs (purge `UNSEEN_FRAMES`) verts.

## a10 — settia/src/main.rs:172-175 : `blur_strength()` retourne `Option` toujours `Some`
- **Problème** : branches mortes aux 2 call-sites (:264, :331), héritées du design « 0 = pas d'écriture ».
- **Gain** : lisibilité (−6 lignes) ; signature `-> i32`. **Risque** : nul.
- **Acceptation** : `cargo +stable test` 2/2 (adapter `Some(x)` → `x`) ; clippy propre.

## a11 — shell/island.luau:9-25 : `apply()` n'assigner que les facts qui changent
- **Problème** : pendant un drag (~4 Hz watcher), 8 assignations dont 7 inchangées ; le setter Luau
  envoie **toujours** `ToRender::Fact` sans test d'égalité (logic_luau.rs:1248-1249 — asymétrie
  avec les facts services, filtrés :1103-1105).
- **Nuance croisée** : aucun re-layout effectif quand les valeurs sont identiques (Follows compare
  par `to_bits`, ComposeMemo par valeur) → coût réel = rounds de réveil, pas de repaint. Gain faible
  mais fix trivial. **Acceptation** : drag 3 s : seul blur_mix change au `--record` ; store respecté.

---

# (b) Nettoyage / dead code

| # | Fichier:ligne | Problème | Action proposée | Critère |
|---|---|---|---|---|
| b1 | thumbnails.rs:481-493 | `KwinJob` jamais construit (warning) — sa doc de backoff décrit le comportement **voulu** que c1 annule | Supprimer 13 lignes | clippy sans ce warning ; 421 tests |
| b2 | thumbnails.rs:564-586 | `drop(stops)` sur `&mut HashMap` = no-op ; le guard shadowé reste vivant → **KWIN_STOPS verrouillé pendant sleep(100 ms)** (bug latent, zéro contention aujourd'hui : seul preneur) | Renommer le guard / scope explicite avant le sleep | warning disparu ; superviseur inchangé |
| b3 | libs.rs:139 | `Resolved.manifest` lu seulement en test ; 1 Clone de Manifest par `resolve()` | Retirer le champ (adapter le test) | warning disparu ; tests language::libs |
| b4 | files.rs:160-171 | `never_loop` = **style, pas bug** (retourne dans tous les cas utiles ; zéro réponse → `Null`:172) — seule **erreur** clippy du projet | `answers.next().transpose()?` puis traitement hors boucle | clippy sans erreur ; comportement files.pick identique |
| b5 | render.rs:7519, 9841 ; gpu.rs:7950 | `boxed_local`, `unused_mut`, retour `create_buffer` ignoré (tests) | Corrections mécaniques | clippy ; 421 tests |
| b6 | scene.rs:3472 | `ToRender` ≥ 1408 o (variante `Scene`) ; les files `incoming`/`held_back` déplacent ~1,4 Ko/message même pour un Fact de 40 o | Boxer `Scene` (~88-96 o) ; ajuster les patterns (:1150 etc.) | `size_of::<ToRender>() < 100` en test ; 421 tests |
| b7 | shapes.rs:282-287 | `Shape::distance` `#[allow(dead_code)]`, inutilisé (la version `FlatShape` sert) | Supprimer ou justifier | 421 tests |
| b8 | shell/probe_*.{plm,luau} (8 fichiers) | Sondes jetables dans shell/ (risque connu : instances orphelines plein écran, PROJECT_CONTEXT:217-222) | Archiver hors shell/ (ex. `banc/`) — décision utilisateur | `--check` island.plm inchangé |
| b9 | screen-pixel/src/main.rs:32-38 | `Vec<String>` + `into_iter().next().unwrap()` pour une seule valeur | `let v = it.next().ok_or(…)?` | build ; sortie identique |
| b10 | Commentaires obsolètes NOUVEAUX | settia/main.rs:166-168,330,371-372 (« glass ≥ 60, blur permanent » — contredit par plm:94) ; plm:37 (tint 0→20 %, figé :99) ; plm:1-4 (80 % actif → 50 % ; « jamais milk » → milk :98) ; skill settia-app.md:25 | Micro-lot commentaires séparé (les findings plm:80-81 / main.rs:40-47 sont DÉJÀ consignés, non re-proposés) | relecture ; aucun changement de code |

---

# (c) Refactors à valider humainement (preuve pixel AVANT/APRÈS obligatoire)

## c1 — wayland.rs:1007-1032 : watch KWin ~60 fps sans détection de changement
**C'est le premier poste de coût permanent de l'île.**
- **Problème (confirmé croisé)** : dès qu'un watch est demandé, le thread capture en boucle
  `sleep(16 ms)` **sans consulter `lens_every`** : D-Bus + pipe + conversion + envoi `ToRender::Backdrop`
  ~60×/s, même sur île parfaitement statique. Le skip lens (lens.rs:426-431) n'évite que le coût
  rendu, pas la capture. Le commentaire :989-993 documente que 60 fps est un **correctif de
  ghosting/strobe** (12/12), pas un besoin mesuré.
- **Proposition** : hash FNV (ou mosaïque `kwin_samples`) dans la boucle, ne pas envoyer les frames
  identiques **avec trois gardes** : (1) jamais pendant le warm-up (WARM_UP=3 captures ET 1500 ms,
  lens.rs:160-161) ; (2) laisser passer au moins le 2ᵉ doublon (#113 `confirmed`, lens.rs:390-396) ;
  (3) ne pas réduire la cadence sans mesure écran (le backdrop contient nos propres surfaces animées).
- **Gain** : île statique = 60 appels D-Bus/s → ~0 (CPU thread backdrop proche de 0 au repos).
- **Risque** : **élevé** — régression ghosts/strobe possible. Conception séparée, ne JAMAIS bundler
  avec a1/a2. **Acceptation** : test pixel du 12/12 rejoué (mire probe_stripes déplacée sous l'île,
  std suit en <100 ms) ; scénario #113 ; `PLEAMAR_LENS_LOG=1` : `arrived` ≈ 0 au repos ;
  captures spectacle+magick AVANT/APRÈS = 0 sur la zone bulle.

## c2 — thumbnails.rs:597 : `interval.min(100ms)` neutralise le backoff ×2→2 s
- **Problème (confirmé croisé)** : capture **inconditionnelle** :601 à chaque tour ; le sommeil est
  plafonné à 100 ms → une fenêtre statique est capturée toutes 100 ms **à vie** ; non-live démarre
  à EVERY=300 ms → clampé à 100 ms dès la 1ʳᵉ itération (3× la cadence nominale). La variable
  `interval` est écrite, jamais lue avec effet : le backoff ne sert à rien.
- **Proposition** : attente interruptible (`Condvar::wait_timeout` sur stop, ou park/unpark),
  durée = `interval` réel. **Gain** : fenêtre statique 10 cap/s → 0,5 cap/s (−95 %) ; cumulé avec
  a1/a2 sur chaque fenêtre (chemin le plus coûteux du lot si >2-3 fenêtres suivies).
- **Risque** : latence de détection ≤2 s (déjà le design déclaré). **Acceptation** : compteur de
  captures sur 60 s, 6 fenêtres statiques ≤ ~0,5/s/fenêtre en régime ; reprise au premier changement ;
  arrêt du thread réactif.

## c3 — thumbnails.rs:732-744 + 1130 : thread thumbnails 10 réveils/s à vie (×2 sur Plasma)
- **Problème** : `fold(100, i32::min)` = plancher 100 ms même wanted vide ; le worker kwin a son
  propre sleep 100 ms (avec b2 en prime). L'eventfd `WAKE`:189 existe déjà mais `kwin_job` ne
  l'appelle pas, et `command()`:1130 ne réveille pas non plus.
- **Proposition** : `wake()` après chaque push `KWIN_RESULTS` + dans `command()` → poll infini
  quand rien n'est dû. **Gain** : thread quiescent (veille laptop) + meilleure latence vignettes.
- **Risque** : wake manquant sur transition wanted vide↔non vide (à couvrir). **Acceptation** :
  `strace -c -e poll` 30 s ≈ 0 réveil inutilisé ; première vignette ≤100 ms après `thumbnails.want`.

## c4 — shell/island.plm : `rate: 60` → `rate: 60, 5 while input.idle > 3`
- **Preuves (croisé, exécution)** : syntaxe au grammar (compiler.rs:6748-6777, `input.idle`:405) ;
  `--check` OK sur scène jetable ; reprise instantanée au premier contact (IdlePaced
  render.rs:10227-10251, touches = Pointer/Button/Wheel/Key — **pas** les captures).
- **Gain** : ticks de pacing 60/s → 5/s au repos ; CPU render ~0,7 % → ~0,1-0,2 % cœur (à confirmer).
- **Risque** : horloge à vérifier (poussée par le service clock, pas par rate) ; hot reload live.
- **Acceptation** : ticks render `/proc/…/task/render/stat` ≤ 6/10 s au repos ; halo < 100 ms à
  l'entrée curseur ; horloge à l'heure ; banc + accord (shell/ = hot reload sur l'île réelle).

## c5 — shell/island.luau:64-70 : tick 500 ms avance pos_even quand la progression est invisible
- **Nuance croisée** : coût réel **conditionnel** — île fermée + `panel == horloge` : aucun paint
  (mdone non vu) ; île sur panneau audio : paint 2×/s même fermée (les expressions des éléments
  cachés sont évaluées, gpu.rs:2891-2892 → `alive = true`).
- **Proposition** : n'avancer pos_disp que si `open and panel == audio` (recalé par
  `on change mp.position` de toute façon) ; rattrapage à la réactivation.
- **Acceptation** : lecture + île fermée panneau audio 10 s → pos_disp quasi stable ; ouverture →
  position exacte ≤ 0,6 s ; pause/reprise/seek exacts.

## c6 — lens.rs:369-403 : échantillonnage 1/13 avec 2 Vec + 3 parcours par capture SHM
- **Problème** : `sample` (~1,13 Mo sur plein écran) + `behind` (Vec<bool>) + 3 parcours zip par
  capture, sur le thread de rendu. **Proposition** : une seule passe fusionnée, capacité réutilisée ;
  mêmes comparaisons, même tolérance 3 niveaux.
- **Risque** : chemin qui décide `same` → pixels → preuve pixel. **Acceptation** : tests lens OK ;
  scénario fantôme du 12/12 : std screen-pixel identique ; magick compare = 0.

## c7 — lens.rs:1042-1056 + soften.rs:250-258 : bind groups wgpu recréés par passe
- **Frost::run** : 1 bind group par step × scissor × capture acceptée (île : 1 scissor).
  **Soften::run** : 2 passes pour le `blur: 3` du halo ; les `Levels` sont réutilisés mais réinitialisés
  si taille différente et libérés après 2 s sans blur → **le cache doit être invalidé dans ces cas**.
- **Gain** : coût driver/CPU wgpu évité (~0,1-0,5 ms/frame sur scène à plusieurs blurs).
- **Risque** : moyen (mauvaise combinaison = texture d'un autre niveau → pixels faux).
- **Acceptation** : rampe frost blur_mix 0→100, magick AE = 0 ; tests lens ; cache invalidé avec textures.

## c8 — gpu.rs:2333-2337 : clone des strips du glass_cache par frame
- **Confirmé mais INATTEIGNABLE dans la configuration réelle de l'île** : glass 20 % × opacity 50 %
  < seuil 30 → aucune région blur compositeur demandée. À garder pour les scènes qui demandent le
  blur KWin ; **gain nul pour Islansia aujourd'hui**. (Proposition : emprunts disjoints plutôt que clone.)

## c9 — gpu.rs:6897-6911 : cuts == Some([]) → acquire + present quand même
- **Nuance croisée** : `erase=true` conserve une passe GPU même à scissor nul ; `was_painted` pilote
  pacing FIFO + captures lens (render.rs:6827-6878) — le short-circuit doit conserver ces effets.
  Visible surtout avec `OwnFrames` (absent du chemin KWin/ScreenShot2). **Risque moyen-élevé** ;
  acceptation = suite pacing complète + films `--record` identiques + multi-moniteur.

## c10 — mod.rs:67-70 : clé hub `(scene, service, tag)` → backends dupliqués par service
- **Problème (confirmé + mesuré live)** : `service audio as snd` + `sys.watch("audio")` = 2 backends
  Pulse complets (2 sockets `/run/user/1000/pulse/native` mesurés sur le pleamar réel). **Nuance** :
  island.luau n'a pas de watch audio (duplication inactive) ; mais `service media` + `sys.watch("media")`
  (luau:51) **est** présent → 2 threads MPRIS actifs par ce mécanisme.
- **Proposition** : backend clé `(scene, service)` + listeners taggés ; nouveau listener reçoit `last`.
- **Risque** : moyen (listener lent/panique ne doit pas bloquer les autres ; tags = permissions/reload).
- **Acceptation** : scène test déclaration + watch : 1 backend, 2 callbacks ; `ss -xap`/`ps -T` comptes.

## c11 — mpris.rs:216-222 + 255/263 : threads wrapper D-Bus + connexion par commande
- **Problème** : 3 threads OS permanents juste pour `MessageIterator → mpsc` (MPRIS ; NM/BlueZ/iwd : 1
  chacun) ; `command()`/`seek()` ouvrent une **nouvelle connexion de session à chaque clic** ⏮/⏵/⏭.
- **Proposition** : récepteurs async zbus (ou match large multiplexé) ; connexion partagée
  `OnceLock<Connection>` pour les commandes (pattern `bluez::commands()`).
- **Gain** : −3 stacks OS MPRIS ; −1 handshake D-Bus + proxy par clic. **Risque** : faible-moyen
  (drain de rafale et ordre de livraison). **Acceptation** : burst → 1 rapport après 40 ms ;
  20 toggles = même unique-name, pas de nouvelle socket.

## c12 — render.rs:5581-5582 : same_scene compare tous les textes en profondeur par frame vivante
- **Problème** : `m.texts == texts` (Vec<String>, octet par octet) + `window_tex` (Vec imbriqués)
  à chaque frame animée. **Réserve croisée forte** : le versionnement doit couvrir TOUTES les
  écritures (IME :2688,2917 ; règles :4620 ; mentions :3094 ; écrans :1520 ; nest :416 ; reload
  :1285-1286), pas seulement `ToRender::Text` — sinon stale render.
- **Risque** : moyen. **Acceptation** : `PLEAMAR_CHECK_SHORTCUTS=1` 60 s ; 421 tests ; timing en baisse.

## c13 — Hot-reload : cache de compilation .plm quand seul le .luau change
- **Constats** : watch 120 ms (from_file.rs:542) ; recompilation complète à chaque changement ;
  `stale_in_a_row < 3` recompile 3× sur multi-save ; cache KEPT seulement sur retour-arrière exact.
- **Proposition** : court-circuiter `compile()` si les (mtime,len) des .plm sont identiques et que
  seul le .luau a changé (cas fréquent de l'édition logique) ; invalider par dépendance (`files_read`).
- **Gain** : édition .luau seule = 0 recompilation .plm (33 ms sur la petite île ; secondes sur grosse
  scène). **Risque** : moyen (désynchroniser `Event::NewScene` attendu par la logique).
- **Acceptation** : édition island.luau seule → aucune ligne `reload · … read` ; tests from_file.

---

# (d) Constats sans action

1. **Hash FNV stride 4096 (capture.rs:581)** : 1 octet/16 ko échantillonné — un curseur texte
   clignotant seul peut ne jamais être détecté par le stream desk. Compromis délibéré (« Cheap
   change check ») ; ne pas densifier sans demande (coûterait le CPU qu'a3 économise).
2. **`capture_backdrop_kwin` ne respecte pas `OUTPUTS_SETTLE`** (trouvé en croisé) : la voie wlr
   attend 1500 ms quand les moniteurs changent (wayland.rs:1122-1126) ; la voie KWin n'a aucune
   garde équivalente ni `output.is_alive()` → spam d'échecs D-Bus sur moniteur disparu. Non fatal.
3. **Threads backdrop non joints** (wayland.rs:1007) : un thread détaché par watch ; meurt au
   `cancel_backdrop` ; churn extrême de surfaces = threads courts empilés. Non mesuré.
4. **Chemins non-KWin** : `packed/upright/flip_rows` = jusqu'à 3 Vec plein cadre sur moniteur
   transformé (capture.rs:415-428) ; comparaison pleine frame `taken` (thumbnails.rs:1030-1032,
   compromis documenté) ; `write_png` pleine taille avant downscale (:1096-1113). Hors backend
   KWin — à chiffrer seulement si wlroots/Hyprland redevient une cible.
5. **Double binding plasma-window-management** (compositor.rs:505-555 + thumbnails.rs:1151-1228) :
   design déclaré « each on its own connection » (isolation des pannes) ; coût négligeable.
6. **Rest au repos sain** : render.rs:926-990 dort sur `recv_timeout`, libère layers/canvas/soft
   après 2-5 s d'idle. Ne pas y toucher. Mémos `ComposeMemo`/`Kept`/`ShapeMemo`/`ZoneMemo` déjà
   en place ; `PLEAMAR_CHECK_SHORTCUTS=1` = harnais de preuve existant pour toute optimisation.
7. **Duplication scène** : 13 bodies × 6 lignes d'uniforms ; f3-f6 = s3-s6 à l'identique ; 7
   `on press fK` ; ~20 `mix(…)` — **pas de macro/include dans pleamar** → dédup = générateur de
   scène (décision d'architecture, pas un patch local). `let ink` impossible (lets = nombres).
8. **`let sh = 1440` (plm:52)** : shortcut documenté (screen.height = hauteur surface). En plein
   écran réel, re-tester `screen.height` : si 1440 remonté, généraliser. Non probé dans cette review.
9. **Boutons média cachés restent pressables** (plm:198-224) : `show: false` ne retire pas le press
   → clic en mode compact aux positions btn_prev/play/next émet des commandes invisibles. **Bug
   fonctionnel potentiel, pas perf** — à vérifier au harness avant proposition de gate.
10. **`lens every` (plm absent)** : syntaxe confirmée (`--check` OK ; compiler.rs:4031-4046 ;
    vocabulary.rs:82 ; bornes 16 ms–60 s). **Le gain −80 % annoncé est INFIRMÉ sur KWin** : le
    pacing des *demandes* est borné, mais la boucle watch 16 ms de `capture_backdrop_kwin` ne
    consulte jamais `lens_every` — seul c1 (patch amont) réduit les captures KWin. `lens every`
    reste utile sur wlroots. Ne pas le proposer comme optimisation pour l'île actuelle.
11. **Zombie pleamar pid 30254** (24 s CPU consommées) : pas une charge ; init le récoltera.
12. **findings plm:80-81 / settia main.rs:40-47** : déjà consignés, non re-proposés. Zones
    protégées (voile 20 %, glass/tint/frost, halo v6, fix voile lié au slider, shape.wgsl,
    A1c/B6/B6b/zkde/CaptureWindow v1) : **aucune proposition**.

---

# Ordre de lots suggéré (micro-lots, chacun avec son critère d'exécution)

| Lot | Contenu | Risque | Preuve |
|---|---|---|---|
| **1** | a1 + a2 (kwin_screenshot.rs) + b1 + b2 + a4 (thumbnails.rs) | Minimal | PNG bit-identiques + banc Instant + 421 tests + clippy (b1/b2) |
| **2** | b4 (never_loop, seule erreur clippy) + b3 + b5 + b6 | Faible | clippy sans erreur ; 421 tests |
| **3** | a5 + a6 + a7 (services) | Faible | faux daemons bus privé ; comptes d'appels D-Bus |
| **4** | c2 (backoff réel vignettes) | Moyen | compteur captures 60 s ; réactivité stop |
| **5** | c4 + c5 + a11 (scène/Luau — hot reload live !) | Moyen | banc KWin virtuel + `--check` + mesures `/proc` ; accord explicite |
| **6** | c1 + a3 (watch KWin + hash stream) | **Élevé** | protocole pixel complet (ghosts/strobe/warm-up/#113) — jamais sans mesure écran |
| **7** | c6-c13 au cas par cas | Variable | preuves listées par item |

# Questions pour l'utilisateur (aucune décision silencieuse)

1. **c1 (watch 60 fps)** : le fix ghosting du 12/12 impose la preuve écran. Veux-tu qu'on construise
   d'abord le **banc de mesure ghosts/strobe** (PLEAMAR_LENS_LOG + mire + magick) avant toute
   proposition de patch, ou laisser c1 de côté pour l'instant ?
2. **c4 (`rate: 60, 5 while input.idle > 3`)** : touche shell/ = hot reload sur ton île réelle.
   Autorises-tu un banc sur copie puis application, ou préfères-tu garder 60 Hz fixe ?
3. **Sondes (b8)** : archiver les 8 `shell/probe_*` dans un dossier `banc/` ?
4. **Orphelins de la consigne** : media.rs/lyrics.rs/cava_bridge.rs/fallback_route()/GenerationStore/
   « 43 réglages » n'existent dans aucun des 3 arbres. Venaient-ils d'une consigne pour **l'ancien
   dépôt Islansia** (à router vers ce projet) ou peut-on les rayer définitivement ?
5. **c13 (cache .plm au reload .luau)** : optimisation utile surtout pour tes sessions d'édition —
   prioritaire ou pas ?
6. **c10 (backends dupliqués media)** : actif aujourd'hui (service media + watch media). Le refactor
   touche le hub de tous les services — à traiter maintenant ou à documenter comme dette acceptée ?
7. **Lot 1** : feu vert pour le préparer en diff (sans l'appliquer) ?
