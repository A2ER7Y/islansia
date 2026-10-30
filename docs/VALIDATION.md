# Rapport de validation

Rapport cumulatif du socle Islansia. Il ne constitue pas une release candidate et ne certifie aucune cible native. Chaque passe est datée ; une passe ultérieure ne lève une limite d’une passe précédente qu’avec une preuve rejouée sur l’arbre concerné.

## Passe 6 — 2026-10-30 — session Wayland jetable : lanceur, scène et application Paramètres

Choix de l’utilisateur : tests réels dans une session jetable ; dépôt laissé en local, rien n’est envoyé.

### Session jetable

- `scripts/session_jetable.sh` lance KWin 6.7.5 (paquets Ultramarine 44, Plasma 6.7.5) en compositeur imbriqué sans fenêtre : `kwin_wayland --virtual`, 1920×1080, `--no-lockscreen --no-global-shortcuts --no-kactivities`, avec une sortie puis deux.
- Bus D-Bus privé (`dbus-run-session`) sans répertoire de services : aucun service n’est activé automatiquement. L’environnement est vidé (`env -i`), puis `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME`, `XDG_RUNTIME_DIR` et `TMPDIR` désignent un dossier temporaire supprimé à la fin. KWin imbriqué ne joint pas le PipeWire de la session réelle (« Failed to connect PipeWire context »).
- Fenêtres et surfaces lues par des scripts KWin en lecture seule, sur ce bus privé. Aucune capture d’écran ni injection d’entrée.
- Matériel : NVIDIA GeForce RTX 5070 (01:00.0) et AMD Raphael intégrée (0c:00.0). KWin imbriqué compose sur la carte NVIDIA, d’après pleamar.
- pleamar 0.4.31 · language 0.4, SHA-256 `1e76b838eb43e7040f2b4214a4490406a593a6364b33a6055552cf7d44407b90` (binaire de la passe 3).
- Protocoles publiés par ce KWin imbriqué (`wayland-info`), entre autres : `zwlr_layer_shell_v1`, `zwp_linux_dmabuf_v1`, `ext_data_control_manager_v1`, `ext_idle_notifier_v1`, `wp_fractional_scale_manager_v1`, `org_kde_plasma_shell`. Absents : `ext_session_lock_manager_v1` (verrouillage désactivé par `--no-lockscreen`), `ext_image_copy_capture` et `ext_workspace`. Ces constats décrivent ce KWin imbriqué, pas la session DRM réelle ; `capabilities.json` n’est pas modifié.
- Commande : `ISLANSIA_PLEAMAR=…/pleamar ISLANSIA_SETTINGS_ENV="VK_DRIVER_FILES=/usr/share/vulkan/icd.d/nvidia_icd.x86_64.json" scripts/session_jetable.sh`

### Défauts trouvés et corrigés

| Défaut | Effet observé | Correction | Preuves |
| --- | --- | --- | --- |
| `launch` appelait `pleamar FICHIER` | pleamar 0.4.31 n’accepte la scène que par `--scene` : aide affichée, code 2, aucun lancement possible ; `safe-mode` avait le même défaut | `pleamar --scene island.plm --no-hud`, lancé depuis `shell/` | A1 ; `lancement_pret_puis_arret_propre` |
| Graphe de frames (HUD) affiché par défaut | Surface agrandie de la hauteur du HUD | `--no-hud` | A1c : 1920×128 |
| Conflit cherché sur toute la machine | Le Quickshell de la session réelle faisait refuser tout lancement, même dans une session séparée | Conflit seulement si même affichage Wayland ou même bus de session ; tout cas indéterminé compte comme un conflit (#26, #102) | A1a, A7, A7e ; cinq tests de banc |
| Aucun état « prêt » | Le lanceur n’annonçait rien | `hello` avec le PID lancé et `describe` sur un panneau non vide ; sinon arrêt et code 3 | A1, A8 ; `etat_pret_jamais_atteint_arrete_l_instance`, `plantage_avant_l_etat_pret` |
| Enregistrement périmé bloquant | Après la mort du lanceur puis de la scène, `launch` refusait et `stop` échouait sans nettoyer | Enregistrement « PID instant » ; un enregistrement périmé est retiré sans signal | A4 ; `enregistrement_perime_retire_sans_signal` |
| PID réutilisé | `status` se fiait à `kill -0` | Identité : PID, instant de démarrage, dossier courant et scène | A5 ; `pid_reutilise_par_un_autre_programme_jamais_signale`, `meme_scene_mais_autre_demarrage_jamais_signale` |
| `stop` sans attente | Enregistrement retiré avant la fin réelle de la scène | SIGTERM, attente, puis SIGKILL après le délai de grâce | `sigterm_ignore_puis_sigkill_apres_le_delai_de_grace` |
| Lanceur interrompu | Scène laissée orpheline | Le lanceur arrête sa scène, puis sort avec le code 143 | A10 ; `lanceur_interrompu_arrete_sa_scene` |
| Chemin personnel dans les journaux | pleamar recevait un chemin absolu ; bash écrivait « …/islansia.sh: line N: PID Killed … » quand la scène était tuée | Chemins relatifs depuis `shell/` ; message de `wait` supprimé | C1 ; `scene_tuee_sans_chemin_dans_les_messages` |
| Paramètres : `--config` sans fichier, page inconnue | Retour silencieux à la configuration réelle ; page Général affichée sans le dire | Arguments stricts, code 2, messages qui ne recopient pas l’argument | B3, B3b ; six tests unitaires |

Démonstration sur l’ancien lanceur, dans un worktree git jetable : les 16 premiers tests du banc y échouent tous. Sur cette machine, la première cause est le refus déclenché par le Quickshell de la session réelle, avant même l’appel `pleamar FICHIER`. Le 17ᵉ test (chemin dans les messages) échoue sur le lanceur corrigé privé de la seule redirection de `wait`.

### Résultats en session jetable

Dernier passage, sur l’arbre final : 77 contrôles réussis, 8 constats, 1 échec (B0).

| Scénarios | Attendu | Obtenu |
| --- | --- | --- |
| A1 — lancement nominal | Prêt mesuré, surface layer-shell, logique Luau exécutée, arrêt propre | `{"ready":true,"readiness_ms":426}` ; pleamar : « first frame 423 ms » ; KWin : surface `pleamar` en 0,0, 1920×128, sur `Virtual-0` ; « island.luau running », puis « island expanded: true » après `emit toggle`, et `get expanded` = `true` ; `stop` → `{"stopped":true}`, lanceur en code 0, processus et surface disparus, enregistrement retiré |
| A1a — shell d’une autre session | Pas de refus | Un processus Quickshell de la session réelle actif ; A1 prêt |
| A2 — double lancement | Refus, première instance intacte | Code 2 « déjà lancé » ; la première instance répond toujours |
| A3 — scène tuée par SIGKILL | Lanceur en code 137, enregistrement retiré | 137 ; retiré |
| A4 — lanceur tué, puis scène tuée | Enregistrement périmé nettoyé, relance possible | `status` actif puis inactif ; `stop` → `{"stopped":false,"stale_record_removed":true}` ; socket IPC orphelin présent ; relance prête en 211 ms, pleamar remplaçant le socket mort |
| A5 — PID réutilisé | Aucun signal | Programme étranger et instance non enregistrée de la même scène épargnés ; enregistrements retirés |
| A6 — scène invalide | Refus avant lancement | Code 2 « scène refusée par le vérificateur pleamar » ; aucune scène, aucun enregistrement |
| A7 — autre shell dans la session | Refus, shell existant intact | `waybar` : code 2, toujours actif ; shell sans affichage établi : code 2 |
| A8 — état prêt non atteint (délai de 1 ms) | Code 3, instance arrêtée | Code 3 ; aucune scène ; aucun enregistrement |
| A9 — scène rendue invalide pendant l’exécution | Ancienne scène conservée (§4.3) | pleamar : « reload · the scene stays as it was », avec ligne et colonne ; `describe` toujours servi ; arrêt en code 0 |
| A10 — SIGTERM au lanceur | Scène arrêtée avec lui | Code 143 ; scène terminée ; enregistrement retiré |
| S1 — deux sorties | Une surface par écran (`screens: each`) | `Virtual-0` en 0,0 et `Virtual-1` en 1920,0, en 1920×128 chacune ; deux panneaux composés selon pleamar |
| B0 — Paramètres sans choix de carte | Fenêtre visible | **Échec** : aucune fenêtre, code 0 ; « error 7: importing the supplied dmabufs failed » |
| B1 à B4 — Paramètres, carte du compositeur imposée | Fenêtre, fermeture en code 0, aucune écriture | Fenêtre `islansia-settings` « Islansia — Paramètres » en 1024×814 pour les quatre pages et pour chaque fichier ; configuration absente jamais créée ; fichiers valide, tronqué, à champ inconnu, de schéma futur et en lecture seule identiques (empreinte et mode) ; `--config` sans fichier et `--page inconnue` : code 2 ; aucune panique |
| C1 à C4 — isolement | Aucun chemin personnel, rien de modifié hors du dossier temporaire | Aucun chemin personnel dans les journaux ; emplacements réels inchangés (skills pleamar des agents, `~/.config/pleamar`, configuration et état Islansia, sockets pleamar réels) ; aucun processus restant ; aucun fichier écrit dans `shell/` |

Autres constats : la scène affiche l’heure du service `clock`. Après le rechargement refusé (A9), pleamar signale une fois qu’une ombre dépasse la surface de 10 px de chaque côté ; ce message n’apparaît pas en fonctionnement normal.

### Défaut ouvert : application Paramètres sur machine hybride (B0)

iced 0.7.0 (iced_wgpu 0.8.0, wgpu 0.14.2, winit 0.27.5) demande un adaptateur `LowPower` quand l’anticrénelage est désactivé : wgpu choisit la carte intégrée AMD, alors que KWin imbriqué compose sur la carte NVIDIA. KWin refuse d’importer ses tampons (`zwp_linux_dmabuf_v1`, erreur 7) et coupe le client (« error in client communication »). L’application se termine alors **avec le code 0 sans avoir affiché de fenêtre** : vu de l’appelant, c’est un faux succès.

Essais exploratoires dans la même session : avec `VK_DRIVER_FILES` limité au pilote NVIDIA, la fenêtre s’affiche ; avec `WGPU_BACKEND=gl`, l’application s’arrête avec le code 1. Avec `MESA_VK_DEVICE_SELECT_FORCE_DEFAULT_DEVICE=1`, la fenêtre s’affiche aussi, sans erreur : la couche Vulkan de sélection de périphérique de Mesa, installée sur cette machine, n’expose que la carte du compositeur, sans qu’il faille désigner un pilote. pleamar choisit, lui, la carte indiquée par le compositeur.

Non vérifié : session réelle (interdite par `CURSOR.md` §6) et machines à carte unique. Ce défaut documente précisément le risque #124 (versions iced et winit consignées) sans le corriger : une décision est nécessaire.

### Registre, matrice et validateur

- `docs/risks.json` : #58 et #102 sont reliés pour la première fois ; #153 et #177 reçoivent les tests du lanceur et du banc. Statut `partiellement_testee_en_session_jetable` ; 8 entrées liées au total.
- `docs/support-matrix.json` : `layer_shell` × `kde_plasma` passe à `partial_nested_session`, avec versions, commande, scénarios (A1c, A1m, S1, S1c) et limites. `release_claim` reste `false` partout.
- `scripts/validate_artifacts.py` accepte comme référence de test une fonction du banc shell. Il n’admet ce nouvel état de matrice qu’avec une preuve complète dont chaque scénario existe dans le banc. Contrôle sur une copie jetable : scénario absent, statut natif « valide », limites vides, preuve sans état partiel, fonction de banc inexistante et statut de risque « valide_nativement » sont chacun refusés (code 1).
- Journal système : les deux essais exploratoires, faits avant `QT_FORCE_STDERR_LOGGING=1`, ont laissé six lignes du KWin imbriqué dans journald (nom du socket, PipeWire injoignable, une ligne de sonde, un avertissement de rendu), sans donnée personnelle.

### Non fait dans cette passe

- Session DRM réelle, Hyprland, denial et pleamar-wm ; échelles fractionnaires, hotplug, veille/reprise, plein écran, zone exclusive et panneaux Plasma.
- Apparence et contenu des pages des Paramètres (aucune capture autorisée), clavier, focus et accessibilité, enregistrement depuis l’interface (aucune injection d’entrée autorisée), ouverture de System Settings.
- Correction du choix de carte graphique des Paramètres et du code 0 en cas d’échec : décision attendue.
- Raccordement de la cascade N1/N2 au lanceur et watchdog permanent (voir la passe 5).
- Le banc de session n’est pas exécuté en CI : il exige KWin, une carte graphique et le binaire pleamar.

### Rejeu final de la passe 6

| Commande | Code |
| --- | ---: |
| `python3 scripts/validate_artifacts.py` (`risk_evidence_linked: 8`, `support_matrix_partial_nested_session: 1`) | 0 |
| `python3 -m py_compile scripts/validate_artifacts.py` | 0 |
| `bash -n` et `shellcheck` (0.11.0) sur `islansia.sh` et `scripts/session_jetable.sh` | 0 |
| `cargo fmt --all -- --check` | 0 |
| `cargo test --workspace --locked` (116 réussis : 92 du noyau, 7 de la CLI, 17 du lanceur) | 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 |
| rustfmt, `cargo check`, Clippy et `cargo test` (6 réussis) de l’application Paramètres, `--locked` | 0 |
| `pleamar --check island.plm` et `safe-mode.plm`, depuis `shell/` | 0 |
| `scripts/session_jetable.sh` (77 réussis, 8 constats, 1 échec : B0) | 1 |

Aucun fichier n’a été écrit dans les répertoires `HOME`/`XDG_*` isolés des commandes Cargo.

## Passe 5 — 2026-10-30 — étape B : cascade N1 et sortie N2

Même machine, mêmes toolchains et même isolation. Aucune session graphique, aucun adaptateur natif réel, aucun pleamar lancé.

### Ce qui a été implémenté dans le noyau

- `safe_mode::PreexistingRecord` : inventaire de l’état préexistant, à enregistrer avant la première suspension des surfaces natives. Trois états : `Unknown` (fichier absent, tronqué, de format futur, à champ inconnu ou incohérent ; rien n’est déduit), `Absent` (absence confirmée explicitement) et `Present` (jeton de restauration des surfaces natives). L’inventaire est écrit une seule fois, en 0600 par le module atomique : un second enregistrement est refusé pour ne jamais perdre le jeton ; `clear` sert après la restauration au stop ou à la désinstallation.
- `safe_mode::run_n1` : ordre de `RESTORE.md` et `CURSOR.md`. D’abord la restauration de la configuration préexistante par l’adaptateur ; sinon la génération précédente, après health check ; sinon la roue figée marea-plm, seulement si le vide initial est confirmé. Chaque échec passe à l’étape suivante et est consigné avec un message filtré. La roue figée est refusée lorsqu’une configuration préexistante existe ou que le vide n’est pas confirmé.
- `safe_mode::write_n2_report` : rapport Markdown filtré, écrit en 0600 et lisible depuis un TTY. Il liste les tentatives N1 et les générations valides, indique qu’aucun snapshot n’a été restauré et renvoie à `RESTORE.md`.
- `GenerationStore::rollback_with_health_check` : la génération précédente passe le health check avant la bascule. Lacune comblée : le retour arrière basculait sans contrôler le payload. `rollback()` garde son contrat.
- `GenerationStore::valid_generations` : générations au manifeste et à l’inventaire valides, de la plus récente à la plus ancienne.

### Tests ajoutés (12)

| Scénario | Résultat vérifié |
| --- | --- |
| Inventaire absent, tronqué, de format futur, à champ inconnu ou incohérent | `Unknown` |
| Second enregistrement de l’inventaire | Refusé (`Conflict`), jeton conservé ; fichier en 0600 |
| Configuration préexistante restaurable | Restaurée en premier et à l’identique ; pointeur de génération et roue figée intacts |
| Restauration native impossible (adaptateur non sondé) | Échec consigné, puis génération précédente après health check |
| Configuration préexistante sans génération valide | N1 épuisé ; roue figée jamais lancée |
| Vide initial non confirmé sans génération | N1 épuisé ; roue figée jamais lancée |
| Vide confirmé, sans puis avec génération précédente | marea-plm lancée ; puis génération précédente préférée à marea-plm |
| Health check refusé et roue figée en échec | Pointeur inchangé, N1 épuisé, aucun processus restant |
| Rapport N2 | Seul fichier écrit, en 0600 ; absence de snapshot et `RESTORE.md` mentionnées ; chemin personnel et jeton factices filtrés |
| Chaîne complète | Trois crashs en 30 s, N1 épuisé, N2, plus aucune relance, rapport écrit |
| `rollback_with_health_check` | Le health check reçoit le payload précédent ; un refus laisse le pointeur |
| `valid_generations` | Génération corrompue exclue ; ordre du plus récent au plus ancien |

Registre des risques : #101 et #151 sont reliés à ces tests (statut partiel) et #27 reçoit le test de chaîne. Six entrées sont désormais liées ; le validateur l’indique (`risk_evidence_linked: 6`).

### Non fait dans cette passe

- Raccordement de la cascade à `islansia.sh safe-mode` et à un watchdog : le lanceur n’exécute toujours que la roue figée fournie explicitement.
- Enregistrement réel de l’inventaire au premier lancement, avec détection des shells existants.
- Restauration native réelle : les adaptateurs réels refusent encore `config_suspend_restore`.
- Lancement réel de pleamar figé avec marea-plm, basculement effectif vers un TTY, popup d’avertissement.

### Rejeu final de la passe 5

| Commande | Code |
| --- | ---: |
| `python3 scripts/validate_artifacts.py` (`risk_evidence_linked: 6`) | 0 |
| `bash -n islansia.sh` et `shellcheck islansia.sh` | 0 |
| `cargo fmt --all -- --check` | 0 |
| `cargo test --workspace --locked` (99 réussis : 92 du noyau, 7 de la CLI) | 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 |
| rustfmt, `cargo check` et Clippy de l’application Paramètres, `--locked` | 0 |
| `pleamar --check shell/island.plm` et `shell/safe-mode.plm` | 0 |

Aucun fichier n’a été écrit dans les répertoires `HOME`/`XDG_*` isolés.

## Passe 4 — 2026-10-30 — étape B : filets de sécurité hors session graphique

Même machine, mêmes toolchains et même isolation que les passes 2 et 3. Aucune session graphique, aucun pleamar lancé, aucune configuration réelle touchée.

### Défauts trouvés et corrigés

Chaque défaut a reçu un test de régression. Les quatre premiers tests ont d’abord été exécutés sur le code d’avant correction, dans un worktree git jetable : ils y échouent tous, ce qui démontre le défaut.

| Défaut | Effet observé sur l’ancien code | Correction | Tests |
| --- | --- | --- | --- |
| Temporaire de configuration nommé par le seul PID et ouvert en `create_new` | Après un crash puis réutilisation du PID, chaque enregistrement échoue : `File exists (os error 17)` | Module `atomic` commun : nom unique (PID, compteur, nanosecondes) | `config::temporaire_orphelin_d_un_crash_ne_bloque_pas_l_enregistrement`, `atomic::temporaire_orphelin_d_un_ancien_processus_ne_bloque_pas` |
| Même défaut pour `current.json` et l’historique des générations | Bascule de génération impossible : `os error 17` | Même module | `generation::temporaire_orphelin_avant_renommage_ne_bloque_pas_la_bascule` |
| Chemin source absolu dans `UnsafePath` | Message `chemin refusé: /tmp/…/shell/secret` | Chemin relatif à la source ; l’affichage de `UnsafePath` masque tout chemin absolu | `generation::lien_symbolique_refuse_sans_chemin_absolu_dans_le_message`, `error::chemin_absolu_jamais_affiche` |
| Staging partiel conservé après un échec | Un dossier restait dans `staging/` | `stage()` supprime son dossier partiel | `generation::echec_de_staging_nettoie_le_dossier_partiel` |
| Temporaire conservé quand l’écriture ou `fsync` échoue | L’écriture suivante échouait aussi, même après libération d’espace (lecture du code ; pas de point d’injection dans l’ancien code) | Retrait du temporaire sur toute erreur | `atomic::disque_plein_simule_preserve_la_cible_et_retire_le_temporaire` |

Le module `atomic` conserve les invariants de `CURSOR.md` §9 : temporaire en mode 0600, `fsync`, renommage, puis `fsync` du répertoire. Les temporaires orphelins d’autres processus ne sont jamais supprimés automatiquement.

### Fault injection sur les générations

Sans correction nécessaire, ces scénarios ont reçu des tests :

- pointeur `current.json` tronqué : `current`, `activate`, `stage` et `rollback` renvoient une erreur typée et le pointeur reste octet pour octet identique ;
- manifeste tronqué : activation refusée avant même l’appel du health check ;
- lien symbolique introduit dans le payload après staging, et chemin traversant écrit dans le manifeste : refusés ;
- permission refusée sur `generations/` : pointeur et staging intacts. Ce test n’a pas d’effet quand il est exécuté en root ;
- staging interrompu par un crash : nettoyé par `prune_staging`, génération active intacte ;
- rollback sans fichier d’historique : refusé, pointeur inchangé.

Disque plein : simulé en injectant une erreur `ENOSPC` après une écriture partielle, pas sur un vrai système de fichiers plein. Coupure de courant : non simulée.

Comportement à retenir : un pointeur corrompu bloque toute bascule. C’est un refus conservateur, sans faux succès ; la cascade N1 devra savoir retrouver la dernière génération valide sans s’appuyer sur ce pointeur.

### Contrôle réel des processus

- `ChildProcesses` implémente `ProcessControl` : une seule paire runtime/scène, programmes lancés sans shell, SIGTERM puis SIGKILL après un délai de grâce, enfants toujours récoltés. Seuls des enfants non encore récoltés reçoivent un signal, si bien qu’aucun PID réutilisé ne peut être visé. La destruction de l’objet arrête la paire.
- `Supervisor` : aucun `start_pair` avant l’échéance du backoff, un lancement raté compte comme un crash, plus aucune relance après N1 ou N2.
- SIGTERM sans code `unsafe` (le crate interdit `unsafe`) grâce à `rustix` 0.38 (fonctionnalité `process`). La dépendance est déclarée `0.38.21` au sens de Cargo (0.38.21 ou une 0.38 plus récente) : le verrou du workspace garde 0.38.21 avec `libc` 0.2.155, le verrou Paramètres utilise 0.38.44 qu’il contenait déjà. Un pin exact `=0.38.44` aurait imposé `libc` 0.2.191, qui exige Rust 1.65, au noyau qui déclare Rust 1.63 ; un pin exact `=0.38.21` était incompatible avec le graphe Paramètres.

Tests : trois avec un simulateur à horloge déterministe, quatre avec de vrais processus (`sleep`, `sh`) exécutés en série. Après chaque scénario réel, la lecture de `/proc` confirme qu’il ne reste aucun enfant direct, ni vivant ni zombie :

- scène morte : runtime arrêté et récolté, attente du backoff, relance à l’échéance ;
- échec de lancement de la scène : runtime arrêté et récolté, message d’erreur sans chemin ;
- SIGTERM ignoré : SIGKILL après le délai de grâce de 300 ms ;
- deuxième lancement du même rôle refusé, aucun orphelin à la fin.

`cargo test -p islansia-core --locked supervisor`, exécuté 20 fois de suite : 20 réussites, aucun processus `sleep` restant.

Une régression introduite pendant cette passe a été détectée par le rejeu complet : la première déclaration de `rustix` rendait le verrou Paramètres incomplet (`cargo check --locked`, code 101). Elle est corrigée par la déclaration décrite ci-dessus.

### Registre des risques

Les entrées #27, #152, #153 et #177 de `docs/risks.json` sont désormais reliées à des tests, avec un statut `logique_testee_hors_session` (#152) ou `partiellement_testee_hors_session` (#27, #153, #177), une date et leurs limites. Les 176 autres entrées restent `not_revalidated_by_this_repository`.

`scripts/validate_artifacts.py` vérifie qu’une preuve liée a un statut autorisé, des limites non vides, une date, et que chaque test cité existe dans le fichier indiqué. Contrôle sur une copie jetable : un test inexistant, un statut `valide_nativement` et des limites vides sont chacun refusés (code 1).

### Non fait dans cette passe

- Exécution de la cascade N1 (restauration de la configuration préexistante, dernière génération valide, puis marea-plm) : seul le choix de route (`fallback_route`) existe et est testé.
- Sortie TTY N2 : seule l’action renvoyée est testée ; aucun snapshot n’existe ni n’est déclenché.
- Watchdog permanent, budget de relances et journal d’état ; filtrage des journaux de crash au-delà des tests existants du rapport filtré.
- Prise en compte de la relance automatique de pleamar quand son binaire change (`PLEAMAR_NO_RELAUNCH`).
- Tests avec pleamar et en session graphique jetable.

### Rejeu final de la passe 4

| Commande | Code |
| --- | ---: |
| `python3 scripts/validate_artifacts.py` (`risk_evidence_linked: 4`) | 0 |
| `bash -n islansia.sh` et `shellcheck islansia.sh` | 0 |
| `cargo fmt --all -- --check` | 0 |
| `cargo test --workspace --locked` (87 réussis : 80 du noyau, 7 de la CLI) | 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 |
| rustfmt, `cargo check` et Clippy de l’application Paramètres, `--locked` | 0 |
| `pleamar --check shell/island.plm` et `shell/safe-mode.plm` | 0 |

Aucun fichier n’a été écrit dans les répertoires `HOME`/`XDG_*` isolés.

## Passe 3 — 2026-10-30 — étape A (pleamar), tests CLI automatiques et CI

Même machine et même isolation que la passe 2. Accord explicite de l’utilisateur pour charger les sources amont de pleamar.

### pleamar au commit épinglé

- Source : `https://github.com/k4ditano/pleamar.git`, récupérée par `git fetch --depth 1` du commit `0fe8d911f3c06542022bc9ccdbe60a7204e11eb6` ; `git rev-parse HEAD` confirme ce commit. Copie conservée hors du dépôt Islansia, dans un dossier voisin, pour que `rust-toolchain.toml` (1.65.0) ne s’y applique pas.
- Licence : `LICENSE` BSD 3-Clause (« Copyright (c) 2026, Abel »), conforme à `versions.lock`.
- `Cargo.toml` : crate `pleamar` 0.4.31, édition 2024, `Cargo.lock` amont présent, aucun fichier `rust-toolchain`. L’exemple documentaire 0.4.13 n’est pas la version du runtime.
- Construction : `cargo +stable build --release --locked` (Rust 1.99.1) → code 0 en 1 min 06 s, sans avertissement affiché.
- Bibliothèques liées à la construction : Luau compilé depuis ses sources C++ (bibliothèques statiques et `libstdc++`), `xkbcommon` via `smithay-client-toolkit`, PAM déclaré par `src/platform/auth.rs` pour l’écran de verrouillage. Wayland est chargé à l’exécution (`wayland-sys` sans lien ni pkg-config). Aucun paquet supplémentaire n’a été nécessaire sur cette machine : `pam-devel`, `libxkbcommon-devel` et `gcc-c++` étaient déjà installés.
- Binaire : `pleamar --version` → `pleamar 0.4.31 · language 0.4` (code 0) ; SHA-256 `1e76b838eb43e7040f2b4214a4490406a593a6364b33a6055552cf7d44407b90` ; 32 722 880 octets. Cette empreinte dépend de la toolchain et de la machine ; aucune reproductibilité au bit près n’est revendiquée.

### Aide réelle et portée de `--check`

- L’aide réelle a été lue avant tout usage : `pleamar --help` l’affiche (code 2, option inconnue) et décrit `--check FILE` comme « reads a scene, says whether it is fine, and exits ».
- Lecture du code au commit épinglé : `--check` est traité dans l’analyse des arguments, avant le démarrage du moteur ; il n’ouvre aucune fenêtre et n’atteint pas le rafraîchissement des fichiers d’agents. Les écritures de fichiers du lecteur de scènes, des shaders, de Luau et du texte se trouvent toutes dans des modules `#[cfg(test)]`.
- `HOME` et `XDG_*` isolés : aucun fichier écrit par les commandes `pleamar` ci-dessous.

| Commande | Attendu | Obtenu | Code |
| --- | --- | --- | ---: |
| `pleamar --check shell/island.plm` | Scène acceptée | `ok · 2 properties, 24 instructions, 0 layers, 16 rules, 4 zones, 0 gestures` | 0 |
| `pleamar --check shell/safe-mode.plm` | Scène acceptée | `ok · 0 properties, 3 instructions, 0 layers, 0 rules, 0 zones, 0 gestures` | 0 |
| `pleamar --check shell/palette.plm` | Bibliothèque validée | Refus explicite : « this is a library: it is not opened, it is imported from a scene » | 1 |
| Copie temporaire : `palette.plm` sans `ink`, puis `--check island.plm` | Refus | Refus aux lignes qui utilisent `ink` | 1 |
| Copie temporaire : erreur de syntaxe dans `island.plm` | Refus | Refus avec ligne et colonne | 1 |
| Copie temporaire : `text media.title` sans service `media` déclaré | Refus | « there is no text called 'media.title' » | 1 |

`palette.plm` est une bibliothèque : le binaire refuse par conception de l’ouvrir seule, et elle est validée à travers `island.plm`, comme le montre le premier test négatif. La scène minimale ne peut pas utiliser un service non déclaré.

Non validé par le moteur dans cette passe : la logique `shell/island.luau`. pleamar la charge par convention à côté de `island.plm`, uniquement au lancement réel de la scène ; `--check` ne la compile pas. Les points 5 à 7 de l’étape A (exécution Luau, démarrage, arrêt, double lancement, PID réutilisé, processus absent, scène invalide au lancement, refus face à un autre shell) exigent une session Wayland jetable et n’ont pas été exécutés.

Observations pour les étapes suivantes :

- Une scène lancée (pas `--check`) appelle `skill::refresh_quietly()`, qui réécrit les fichiers `SKILL.md` d’agents uniquement si un skill pleamar d’une autre version y est déjà installé. À contrôler avant tout `launch`, au titre de l’absence d’écriture hors du périmètre Islansia.
- pleamar se relance lui-même (`exec`) quand son binaire change sur disque, sauf avec `PLEAMAR_NO_RELAUNCH=1`. Le superviseur et le runtime figé de secours devront en tenir compte.
- Dans `crates/islansia-core/src/generation.rs`, `IslansiaError::UnsafePath` reçoit le chemin source absolu d’un lien symbolique refusé, alors que `error.rs` affirme qu’aucune donnée privée n’apparaît dans les messages. Contradiction à traiter avec un test de régression lors de l’étape des filets de sécurité — traitée en passe 4.

### Tests CLI automatiques

`crates/islansia-cli/tests/cli.rs` ajoute sept tests d’intégration qui exécutent le binaire `islansia` avec un environnement vidé (`env_clear`) et des `HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME` et `TMPDIR` temporaires, puis vérifient qu’aucun fichier n’y a été écrit :

- `check-config` accepte `config/default.json` ;
- `default-config` est identique à `config/default.json` ;
- JSON tronqué, champ inconnu, schéma futur, spectre à 120 Hz et fichier absent sont refusés avec le code 2, sans chemin dans le message ;
- une configuration v0 est migrée en mémoire sans réécriture du fichier ;
- `detect` n’exporte aucun des marqueurs secrets placés dans `HYPRLAND_INSTANCE_SIGNATURE`, `WAYLAND_DISPLAY` et `XDG_CURRENT_DESKTOP`, et laisse toutes les capacités `unknown` ;
- hors session, `detect` ne suppose aucune capacité (`layer_shell` et `session_lock` indisponibles, aucune `available`) ;
- une sous-commande non implémentée est refusée par la CLI (code 2).

`tempfile` =3.8.1 devient une dépendance de développement de la CLI ; dans `Cargo.lock`, seule l’arête `islansia-cli` → `tempfile` est ajoutée, sans nouveau paquet.

### CI

Deux jobs ajoutés à `.github/workflows/ci.yml` :

- `parametres` : Rust 1.65.0, paquets `pkg-config`, `libfontconfig-dev`, `libfreetype-dev`, `libexpat1-dev`, puis rustfmt, `cargo check --locked` et Clippy `-D warnings` de l’application Paramètres. La liste de paquets correspond aux seules bibliothèques liées par les scripts de construction (fontconfig, freetype, expat).
- `scenes-pleamar` : Rust stable, paquets `pkg-config`, `g++`, `libxkbcommon-dev`, `libpam0g-dev`, construction de pleamar au dépôt et au commit lus dans `versions.lock` (commit vérifié par `git rev-parse`), puis `--version` et `--check` des deux scènes.

Contrôles locaux du workflow : YAML lu par PyYAML (trois jobs) ; chaque bloc `run` passe `shellcheck -s bash` ; la lecture de `versions.lock` par la commande du job donne le dépôt et le commit attendus. Les jobs n’ont pas été exécutés (aucun dépôt distant) et les actions restent épinglées par étiquette, pas par empreinte de commit.

### Rejeu final de la passe 3

Rejoué après les commits de cette passe, avec `cargo` sans `+toolchain` (1.65.0 par `rust-toolchain.toml`) et l’isolation décrite plus haut.

| Commande | Code |
| --- | ---: |
| `python3 scripts/validate_artifacts.py` | 0 |
| `bash -n islansia.sh` et `shellcheck islansia.sh` | 0 |
| `cargo fmt --all -- --check` | 0 |
| `cargo test --workspace --locked` (64 réussis : 57 du noyau, 7 de la CLI) | 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 |
| `cargo check` et Clippy de l’application Paramètres, `--locked` | 0 |
| `pleamar --check shell/island.plm` et `shell/safe-mode.plm` | 0 |

## Passe 2 — 2026-10-30 — reprise sur machine de test

Périmètre : première porte de sortie de `CURSOR.md` §7 (contrôles sans Rust, workspace principal, CLI, artefacts et compilation iced). Arbre de départ : contenu exact de `Islansia-socle(1).zip` (identique à `Islansia-socle.zip`, plus `CURSOR.md` et un renvoi dans `README.md`), suivi dans un dépôt git local, branche `dev`, sans dépôt distant.

### Environnement

- Distribution : Ultramarine Linux 44 (Plasma Edition), base Fedora 44 ; noyau 7.2.5 (fc44) ; x86_64.
- Session : KDE Plasma sous Wayland selon `islansia detect` ; Bedrock non détecté.
- Outils ajoutés avec le consentement explicite de l’utilisateur, par le gestionnaire de paquets de la distribution : `ShellCheck` 0.11.0-4.fc44, `python3-jsonschema` 4.23.0-7.fc44, `rustup` 1.29.0-8.fc44, `expat-devel` 2.9.0-1.fc44.
- Toolchains Rust installées par rustup dans le dossier utilisateur, sans modification des fichiers du shell :
  - 1.65.0, toolchain par défaut, identique à la CI et épinglée par `rust-toolchain.toml` : rustc 1.65.0 (897e37553 2022-11-02), cargo 1.65.0 (4bc8f24d3 2022-10-20), rustfmt 1.5.1, clippy 0.1.65 ;
  - stable 1.99.1 (rustc 58cf8f9c3 2026-10-13), utilisée uniquement pour la résolution du verrou de l’application Paramètres.
- Autres outils présents : Python 3.14.7, GCC 16.2.1, CMake 4.3.0, pkgconf 2.5.1, fontconfig-devel 2.17.0, freetype-devel 2.14.3.
- La CI installe `jsonschema` 4.18.6 via pip ; la version locale 4.23.0 fournit la même API `Draft202012Validator` utilisée par le validateur. Cet écart de version est assumé pour cette passe.
- Cargo 1.65 utilise l’index git de crates.io ; le répertoire de compilation était hors dépôt (variable `CARGO_TARGET_DIR` fournie par l’environnement de l’agent).
- Isolation : tests et CLI exécutés avec `HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME` et `TMPDIR` dirigés vers un répertoire temporaire ; seules `CARGO_HOME` et `RUSTUP_HOME` désignaient la toolchain. Aucune configuration utilisateur réelle n’a été lue ou écrite. Aucune commande `launch`, `safe-mode` ou `config` ni aucun adaptateur natif n’a été exécuté.

### Contrôles sans Rust

| Commande | Attendu | Obtenu | Code |
| --- | --- | --- | ---: |
| `python3 scripts/validate_artifacts.py` | Réussite | Réussite, sortie ci-dessous | 0 |
| `python3 -m py_compile scripts/validate_artifacts.py` | Réussite | Réussite | 0 |
| `bash -n islansia.sh` | Réussite | Réussite | 0 |
| `shellcheck islansia.sh` (0.11.0) | Aucun avertissement | Aucun avertissement | 0 |

Sortie du validateur sur l’arbre final de cette passe (verrou réparé, `capabilities.json` régénéré) :

```json
{"cargo_lock_direct_pins": "present", "cargo_lock_graph": "closed", "native_release_claims": 0, "output_policies": 4, "risk_ids": 180, "schema": "valid", "support_matrix_rows": 16}
```

### Workspace Rust principal (Rust 1.65.0)

| Commande | Attendu | Obtenu | Code |
| --- | --- | --- | ---: |
| `cargo fetch --locked`, verrou livré | Verrou accepté | Refus : « the lock file … needs to be updated but --locked was passed » | 101 |
| `cargo fetch --locked`, verrou réparé | Verrou accepté | Accepté | 0 |
| `cargo fmt --all -- --check`, arbre livré | Aucun écart | Écarts de mise en forme dans 14 fichiers | 1 |
| `cargo fmt --all -- --check`, après `cargo fmt --all` | Aucun écart | Aucun écart | 0 |
| `cargo test --workspace --locked` | Tests réussis | 57 réussis, 0 échec, avant et après formatage | 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Aucun avertissement | Aucun avertissement | 0 |

Réparation du verrou selon `CURSOR.md` §7.2. Le verrou livré est conservé dans l’historique git. Une résolution candidate a été produite par Cargo 1.65.0 dans une copie isolée, avec le verrou livré comme préférence, puis comparée paquet par paquet :

- `serde_derive` 1.0.152 était relié à `syn` 2.0.29 alors que son manifeste publié exige `syn` ^1.0.104 ; il est désormais relié à `syn` 1.0.109, déjà présent dans le verrou.
- Dix paquets Windows n’étaient référencés par aucune dépendance et ont été retirés : `windows-sys` 0.59.0, `windows-targets` 0.52.6 et les huit crates `windows_*` 0.52.6.
- Aucune version conservée ne change, aucune somme SHA-256 ne change, les sept pins directs des manifestes sont intacts. Le verrou passe de 74 à 64 paquets.

Le formatage rustfmt ne modifie que des retours à la ligne et des indentations ; les 57 tests ont été rejoués après formatage.

### CLI (binaire `islansia` compilé par Cargo 1.65.0)

| Commande | Attendu | Obtenu | Code |
| --- | --- | --- | ---: |
| `islansia check-config config/default.json` | Configuration valide | `{"schema_version":1,"valid":true}` | 0 |
| `islansia default-config` comparé à `config/default.json` | Identique | Identique en JSON et au caractère près | 0 |
| `check-config` : JSON tronqué, champ inconnu, `schema_version` 2, spectre à 120 Hz, fichier absent | Refus typé | Cinq refus, messages sans chemin | 2 |
| `check-config` : configuration v0 contenant `bubble` | Migration v0 → v1 en mémoire | `{"schema_version":1,"valid":true}`, fichier non réécrit | 0 |
| `islansia detect` | Rapport sans valeur privée | KDE Plasma, session Wayland, 12 capacités `unknown`, `complete: false` | 0 |

Le rapport de `detect` a été vérifié : il ne contient ni valeur de variable d’environnement, ni nom d’utilisateur, ni nom d’hôte, ni chemin personnel. Aucun fichier n’a été écrit dans les répertoires isolés.

`capabilities.json` est désormais la sortie de `islansia detect` sur cette machine. Il décrit cette machine et ce compositeur sans sonde de protocole : ce n’est pas un cache universel, et aucune capacité `Unknown` n’y devient `Available`.

### Lanceur `islansia.sh`

CLI fournie par `ISLANSIA_CLI` ; `XDG_STATE_HOME` dans un répertoire temporaire.

| Commande | Attendu | Obtenu | Code |
| --- | --- | --- | ---: |
| `status` | Aucune instance | `{"recorded_running":false}` | 0 |
| `detect`, `check-config config/default.json`, `default-config`, `debug-report`, `help` | Sorties de diagnostic | Sorties attendues | 0 |
| `doctor` | Rapport de détection, scène non validée sans pleamar | `{"scene_syntax":"not_validated_pleamar_absent"}` | 0 |
| `install all`, `update all`, `plugins all`, `mods all`, `uninstall all` | Refus sans modification | Refus « non implémentée : aucune modification » | 2 |
| Commande inconnue, `check-config` sans fichier, `stop` sans instance | Refus | Refus | 2 |

Aucun fichier d’état n’a été créé.

### Application Paramètres (iced 0.7.0)

L’application reste hors du workspace principal et possède désormais son propre `crates/islansia-settings/Cargo.lock` (format v3, 347 paquets).

Résolution contrôlée :

1. Résolution brute par Cargo 1.65.0, non retenue : 343 paquets, dont 39 paquets compilés pour Linux qui déclarent un `rust-version` supérieur à 1.65, et au moins une crate en édition 2024 que Cargo 1.65 refuse de lire.
2. Résolution retenue par Cargo 1.99.1 avec `CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback`, à partir du `rust-version = "1.65"` du manifeste ; il restait `syn` 3.0.9 (Rust 1.71) et `twox-hash` 2.1.5 (Rust 1.81), exigés par des crates qui ne déclarent pas leur version minimale.
3. Trois versions ciblées, chacune justifiée par l’index de crates.io ou par la compilation avec Rust 1.65.0 :

| Crate | Version | Raison |
| --- | --- | --- |
| `foreign-types-macros` | 0.2.4 → 0.2.3 | 0.2.4 exige `syn` ^3, qui demande Rust 1.71 |
| `unicode-width` | 0.1.14 → 0.1.13 | 0.1.14 appelle `wrapping_add_signed`, stabilisé en Rust 1.66, sans le déclarer |
| `glyph_brush` | 0.7.12 → 0.7.8 | 0.7.11 et suivantes exigent `twox-hash` ^2 (Rust 1.81) ; 0.7.9 et 0.7.10 appellent `BuildHasher::hash_one`, stabilisé en Rust 1.71 |

Versions principales retenues : iced 0.7.0, iced_winit 0.7.0, iced_wgpu 0.8.0, winit 0.27.5, wgpu 0.14.2, tokio 1.38.2, `smithay-clipboard` 0.7.0 avec `calloop` 0.12.4 (et `calloop` 0.10.6 pour winit).

Bibliothèque expat : `servo-fontconfig-sys`, tiré par winit → `sctk-adwaita` → `crossfont`, dépend de `expat-sys` 2.1.6. Celui-ci utilise l’expat du système lorsque pkg-config le trouve ; sinon il compile une copie embarquée d’expat 2.1 que CMake 4.3 refuse (`cmake_minimum_required` antérieur à 3.5). La route retenue est l’expat du système via `expat-devel`, plutôt que cette copie ancienne.

| Commande | Attendu | Obtenu | Code |
| --- | --- | --- | ---: |
| `cargo +1.65.0 check --manifest-path crates/islansia-settings/Cargo.toml --locked`, exploratoire avec `CMAKE_POLICY_VERSION_MINIMUM=3.5` et la copie embarquée d’expat | Compilation | Réussie ; artefacts supprimés ensuite par `cargo clean -p expat-sys`, résultat non retenu | 0 |
| `cargo +1.65.0 build --manifest-path crates/islansia-settings/Cargo.toml --locked`, expat du système | Compilation et édition de liens | Réussie ; le script de `expat-sys` trouve expat 2.9.0 par pkg-config (`rustc-link-lib=expat`) sans appeler CMake ; aucun symbole expat embarqué dans le binaire, fontconfig et freetype du système liés | 0 |
| `cargo +1.65.0 check --manifest-path crates/islansia-settings/Cargo.toml --locked` | Compilation | Réussie | 0 |
| `cargo +1.65.0 clippy --manifest-path crates/islansia-settings/Cargo.toml --locked --all-targets -- -D warnings` | Aucun avertissement | Aucun avertissement | 0 |
| `rustfmt +1.65.0 --edition 2021 --check crates/islansia-settings/src/main.rs`, après formatage de 7 lignes | Aucun écart | Aucun écart | 0 |

Non validés : exécution de l’interface (une session Wayland jetable est nécessaire, `CURSOR.md` §6 interdisant de lancer `config` contre la session quotidienne), apparence, clavier, focus, texte agrandi, contraste, persistance depuis l’UI et lancement de System Settings. La dépendance directe `smithay-clipboard = "=0.7.0"` n’est pas utilisée par le code ; elle impose `calloop` 0.12 comme l’annonce son commentaire, mais la « résolution historique » citée n’a pas pu être retrouvée. Elle est conservée en attendant une décision.

### Rejeu final sur l’arbre de fin de passe

Toutes les commandes ci-dessous ont été rejouées après les commits de cette passe, avec `cargo` sans `+toolchain` : `rust-toolchain.toml` sélectionne 1.65.0. Tests et compilation dans l’environnement isolé décrit plus haut.

| Commande | Code |
| --- | ---: |
| `python3 scripts/validate_artifacts.py` | 0 |
| `python3 -m py_compile scripts/validate_artifacts.py` | 0 |
| `bash -n islansia.sh` | 0 |
| `shellcheck islansia.sh` | 0 |
| `cargo fmt --all -- --check` | 0 |
| `cargo test --workspace --locked` (57 réussis) | 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 |
| `rustfmt --edition 2021 --check crates/islansia-settings/src/main.rs` | 0 |
| `cargo check --manifest-path crates/islansia-settings/Cargo.toml --locked` | 0 |
| `cargo clippy --manifest-path crates/islansia-settings/Cargo.toml --locked --all-targets -- -D warnings` | 0 |

Aucun fichier n’a été écrit dans les répertoires `HOME`/`XDG_*` isolés. La première porte de `CURSOR.md` §7 est franchie pour le workspace, la CLI, les artefacts et la compilation iced ; la persistance par l’interface reste à tester en session jetable.

### Non exécuté dans cette passe

- pleamar : sources amont non chargées (accord séparé requis), binaire non construit, `pleamar --check` non exécuté ; syntaxe des scènes et comportement Luau non validés.
- Aucun test natif (Hyprland, KDE Plasma/KWin, denial, pleamar-wm), visuel, GPU, multi-écran réel, hotplug, veille/reprise, réseau LRCLIB/MPRIS réel, accessibilité, endurance ou performance.
- CI non exécutée (aucun dépôt distant) ; le workflow ne couvre pas encore l’application Paramètres.

## Passe 1 — 2026-10-30 — arbre livré (historique conservé)

Limites de cette passe levées par la passe 2 : toolchain Rust, rustfmt, tests, Clippy, acceptation du `Cargo.lock`, ShellCheck, exécution de la CLI et compilation iced. Limites maintenues : pleamar, exécution de l’interface Paramètres, intégrations natives et qualité.

### Environnement

- Linux, environnement de construction sans session Wayland détectée.
- Compositeur : `unknown` ; Bedrock : non détecté.
- Python et `jsonschema` disponibles.
- `cargo`, `rustc`, `rustfmt`, `clippy-driver`, `shellcheck` et `pleamar` absents au moment du contrôle.
- Aucun paquet ou outil manquant n’a été installé, conformément à la règle de consentement explicite.
- Aucune configuration utilisateur réelle n’a été lue ou modifiée par les tests.

### Contrôles exécutés

| Commande ou contrôle | Résultat obtenu | Preuve et limite |
| --- | --- | --- |
| `python3 scripts/validate_artifacts.py` | Réussi | Schéma v1 valide ; quatre politiques de sortie acceptées ; mutations hostiles refusées ; 180 IDs ; 16 lignes ; pins et fermeture du graphe Cargo vérifiés |
| `python3 -m py_compile scripts/validate_artifacts.py` | Réussi | Syntaxe du validateur vérifiée |
| `bash -n islansia.sh` | Réussi | Syntaxe Bash vérifiée, sans exécution des routes natives |
| `./islansia.sh status` | Réussi | Sortie : `{"recorded_running":false}` |
| `./islansia.sh install all` | Refus attendu, code 2 | Aucune modification ; message indiquant que la commande n’est pas implémentée |
| Contraintes statiques `.plm`/Luau | Réussies | Scène principale limitée au service `clock`, aucun plugin/mod ou appel exécutable détecté par le contrôle ciblé |
| Empreintes des deux spécifications | Réussies | Correspondance avec `versions.lock` |
| Verrous directs Cargo | Cohérence statique réussie | Versions et sommes SHA-256 présentes ; ce contrôle ne remplace pas la résolution par Cargo |

Sortie agrégée du validateur après ajout du contrôle de fermeture :

```json
{"cargo_lock_direct_pins": "present", "cargo_lock_graph": "closed", "native_release_claims": 0, "output_policies": 4, "risk_ids": 180, "schema": "valid", "support_matrix_rows": 16}
```

### Tests Rust présents mais non exécutés ici

Le workspace principal contient **57 fonctions `#[test]`**. Leur présence ne prouve pas leur réussite sur cet arbre. Les commandes suivantes n’ont pas pu être exécutées après la reprise faute de toolchain :

```bash
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

En conséquence, cette livraison ne revendique pas « 57 tests réussis », ni un formatage Rust vérifié, ni un Clippy propre. Le `Cargo.lock` a subi des contrôles TOML, de pins, de sommes et de fermeture du graphe, mais doit encore être accepté par `cargo test --locked`.

### CLI

Les routes Rust `detect`, `check-config` et `default-config` sont présentes dans les sources. Leur exécution n’a pas été possible sans binaire compilé. Le fichier `capabilities.json` a été généré par une sonde équivalente limitée à l’environnement, sans valeurs d’identifiants privés ; il n’est pas présenté comme la sortie d’une CLI exécutée.

Le test de `check-config config/default.json` reste donc à effectuer. La validation JSON Schema du même fichier a, elle, réellement réussi.

### ShellCheck

`bash -n` a réussi. ShellCheck étant absent, aucun résultat ShellCheck n’est revendiqué pour cet arbre. La CI prévoit `shellcheck islansia.sh`, mais une exécution CI future ne doit pas être anticipée comme un résultat acquis.

### Application Paramètres iced

La source de l’application est restaurée avec les pages Général, Confidentialité, Compositeur et Avancé. L’enregistrement est explicite ; une configuration existante invalide bloque l’écriture. Aucun contrôle natif n’est créé pour une capacité `Unknown`, et KDE expose seulement un lien vers System Settings.

Non validés : compilation et résolution iced, apparence, clavier, focus, texte agrandi, contraste, lancement réel de System Settings, sauvegarde depuis l’UI et parcours sur session graphique. Le manifeste épingle iced 0.7.0 et `smithay-clipboard` 0.7.0, mais ces pins ne sont pas une preuve de compilation.

### pleamar et Luau

Les fichiers de scène sont présents et leurs contraintes statiques ciblées passent. `pleamar --check shell/island.plm` n’a pas été exécuté car le binaire est absent. La syntaxe, les permissions réelles, le rendu, les animations, les événements et le comportement Luau restent donc non validés par le moteur au commit épinglé.

### Intégrations natives et qualité non exécutées

Aucun test réel n’a été effectué sur Hyprland, KDE Plasma/KWin, denial ou pleamar-wm. Aucun test visuel, GPU, multi-écran réel, hotplug réel, veille/reprise, réseau LRCLIB/MPRIS réel, accessibilité assistée, endurance ou performance n’a été réalisé.

Les mocks et la matrice ne doivent pas être convertis en affirmation de support. `denial` reste sans layer-shell au commit retenu. Aucune capacité `Unknown` n’a été transformée en succès.

### Critère de livraison retenu

L’archive livre un **socle partiel et inspectable**, avec ses limites visibles. Elle ne déclare ni produit complet, ni installation propre, ni Safe Mode de session validé, ni rollback natif certifié, ni release. Les portes §20 restant ouvertes doivent être franchies avec des preuves reproduites sur cet arbre exact avant toute revendication supplémentaire.
