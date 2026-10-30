# Islansia — guide de reprise pour Cursor

Date de l’état des lieux : 2026-10-30.

Ce document est destiné à Cursor ou à tout agent de développement qui reprend ce dépôt. Il décrit l’état réel du socle, le travail restant et les preuves exigées. Il ne transforme pas le socle en produit terminé.

## 1. Consigne initiale à donner à Cursor

> Tu reprends Islansia, un environnement Linux dont le chemin principal est pleamar `.plm` + Luau `.luau`, avec les services et l’application Paramètres en Rust. Lis intégralement `docs/spec/architecture-pleamar.md`, `docs/spec/audit.md`, `versions.lock`, `README.md`, `docs/DECISIONS.md`, `docs/VALIDATION.md` et ce fichier avant toute modification. Le document d’architecture reste la source fonctionnelle ; ne réécris pas le projet à partir de ce résumé.
>
> Commence par reproduire la base et exécuter les validations existantes dans un environnement isolé. Ne crée aucune release et ne déclare aucune cible supportée avant preuve. Travaille par petites étapes, avec tests et mise à jour des artefacts §20. N’écris jamais les configurations utilisateur réelles et n’installe aucun paquet, plugin ou mod sans consentement explicite. Réutilise les mêmes sous-agents par spécialité si Cursor en propose, au lieu d’en recréer à chaque tâche.
>
> Première porte de sortie : `cargo test --workspace --locked`, Clippy, rustfmt, ShellCheck, le validateur d’artefacts et les tests CLI doivent produire des résultats réels et consignés. Si le verrou Cargo est refusé, conserve-le, analyse le diff de résolution et documente la réparation ; ne supprime pas les pins pour faciliter la compilation.

## 2. Ce qui peut encore être fait à distance

L’absence de validation dans l’environnement précédent ne signifie pas que le développement distant est terminé. Cursor peut encore faire la majorité du travail logiciel :

- compiler et exécuter les tests si une toolchain Rust est disponible ;
- corriger le noyau, la CLI, l’application iced et le lanceur ;
- construire pleamar depuis le commit épinglé et valider la syntaxe des scènes ;
- ajouter les adaptateurs natifs derrière des interfaces testables et des mocks ;
- écrire les tests d’intégration, de fault injection, de confidentialité et de contrat ;
- utiliser des sessions Wayland jetables ou des VM lorsque l’utilisateur les fournit ;
- compléter le dock, les panels, le launcher, les thèmes, les médias et les extensions ;
- automatiser la CI et produire des rapports reproductibles.

Les validations suivantes exigent en revanche une cible réelle ou une reproduction équivalente explicitement documentée : versions exactes des compositeurs, protocoles Wayland publiés, GPU et pilotes, écrans et échelles, hotplug, veille/reprise, MPRIS, réseau, clavier/accessibilité, endurance et performances. Une CI sans session graphique ne peut pas certifier ces points.

## 3. Sources de vérité et ordre de priorité

Lire dans cet ordre :

1. `docs/spec/architecture-pleamar.md` — architecture et procédure §20 obligatoire ;
2. `docs/spec/audit.md` — vérifications et limites des sources ;
3. `versions.lock` — dépôts, commits et versions retenus ;
4. `docs/DECISIONS.md` — choix déjà effectués et alternatives écartées ;
5. `docs/VALIDATION.md` — preuves réellement obtenues et validations absentes ;
6. `README.md`, `COMPATIBILITY.md`, `RESTORE.md` — périmètre utilisateur et secours ;
7. le code et les tests.

Ne pas modifier les documents de spécification pour les aligner sur une implémentation plus facile. Si le code contredit le document, arrêter la route concernée et documenter la contradiction. Ne changer la spécification que pour une erreur démontrée, un terme obsolète ou une simplification qui ne modifie pas le produit.

Empreintes attendues à l’état livré :

- architecture : `eea6464ebf770b9804f328b0f1bab2b1136797685b0d8345b505ef3872d5a041` ;
- audit : `5670a9e8a35c6bf0ba9bc03c57069ae0488417b0c684556b9f6cecf391eb935e`.

Si une spécification est légitimement modifiée, mettre à jour son empreinte dans `versions.lock`, régénérer les artefacts dérivés et expliquer le changement dans `docs/DECISIONS.md`.

## 4. Règles non négociables

Ces règles priment sur la vitesse de développement :

- Ne jamais écraser une configuration utilisateur, appliquer un Global Theme avec layout, restaurer un snapshot système ou installer un paquet/plugin/mod sans consentement explicite.
- Ne jamais utiliser les configurations KDE, denial, Hyprland ou pleamar réelles pour les tests. Employer des répertoires temporaires, une VM ou une session jetable.
- Aucun secret, mot de passe, titre, parole, chemin personnel ou contenu de presse-papiers dans les logs, diagnostics, commits et rapports.
- Ne pas activer agent, accessibilité privilégiée, RDP, injection ou capture pour « tester » sans autorisation séparée.
- Ne jamais écrire directement les configurations KDE/denial/compositeur depuis l’UI ou un thème. Passer par l’autorité native ou un adaptateur documenté.
- Aucun plugin ou mod activé automatiquement après installation ; aucune mise à jour automatique par défaut.
- Ne pas présenter une VM Luau ou des permissions déclaratives comme une sandbox si les mécanismes réels n’ont pas été testés.
- `Unknown` signifie « non sondé ». Il ne devient jamais `Available` par déduction à partir du nom du compositeur.
- Une capacité indisponible produit une fonctionnalité masquée/dégradée ou une erreur typée, jamais un faux succès.
- Ne pas écrire « corrigé », « supporté », « sécurisé », « atomique » ou « performant » sans test et preuve associés.
- Ne pas restaurer automatiquement de snapshot BTRFS/snapper. Une génération Islansia n’est pas un snapshot système.
- Ne pas créer de branche/release `projet`, ne pas pousser et ne pas publier sans demande explicite de l’utilisateur.

## 5. État exact du socle

### 5.1 Composants présents

| Zone | Fichiers principaux | État à la reprise |
| --- | --- | --- |
| Contrat compositeur | `crates/islansia-core/src/adapter.rs`, `capability.rs` | Trait commun, `UnavailableAdapter`, `MockAdapter` ; aucun adaptateur natif réel terminé |
| Détection | `detection.rs`, `capabilities.json` | Détection d’environnement limitée ; protocoles, versions, GPU et outputs non sondés |
| Configuration | `config.rs`, `config/default.json`, `schemas/config-v1.schema.json` | Schéma v1, migration v0 → v1, validation et sauvegarde explicite |
| Générations | `generation.rs` | Staging, manifeste, SHA-256, health check, pointeur courant et rollback logique |
| Supervision | `supervisor.rs` | Machine N0/N1/N2, backoff et contrôle de processus abstrait ; watchdog réel absent |
| Géométrie | `geometry.rs` | Pourcentages, safe-area, sorties, échelles et arrondi au rendu ; tests réels manquants |
| Couleurs | `color.rs` | Primitives de domaine rapide ; pipeline CAVA/rendu complet non intégré |
| Médias/paroles | `media.rs`, `lyrics.rs` | Normalisation et logique testable ; services MPRIS/LRCLIB réels non intégrés |
| Launcher | `launcher.rs` | Parsing et logique de base ; UI complète et parcours clavier non validés |
| Extensions | `plugin.rs` | Manifestes, états et dépendances ; installation/activation natives et sandbox non validées |
| Confidentialité | `privacy.rs` | Filtrage de rapports ; audits de fuite sur toutes les routes encore nécessaires |
| CLI | `crates/islansia-cli` | `detect`, `check-config`, `default-config` ; compilation et exécution à rejouer |
| Paramètres | `crates/islansia-settings` | Quatre pages iced ; compilation et tests UI à établir |
| Scènes | `shell/*.plm`, `shell/island.luau` | Socle minimal ; aucune validation par le binaire pleamar dans le rapport actuel |
| Lanceur | `islansia.sh` | Routes non destructives et refus explicites ; installation/désinstallation non implémentées |
| CI | `.github/workflows/ci.yml` | Workspace principal et artefacts ; iced et tests natifs à ajouter progressivement |

Le workspace principal contient 57 fonctions `#[test]` à la date de l’état des lieux. Ce nombre est un repère, pas un objectif à conserver : toute nouvelle fonctionnalité doit ajouter ses propres tests.

### 5.2 Preuves déjà obtenues

Les contrôles suivants ont réellement réussi sur l’arbre livré :

- `python3 scripts/validate_artifacts.py` ;
- syntaxe du validateur Python ;
- `bash -n islansia.sh` ;
- `./islansia.sh status`, avec `{"recorded_running":false}` ;
- `./islansia.sh install all`, refus attendu avec code 2 et aucune modification ;
- validation JSON Schema des valeurs par défaut et des quatre politiques de sortie ;
- 180 IDs uniques dans `docs/risks.json` et 16 lignes dans `docs/support-matrix.json` ;
- cohérence statique des pins et fermeture du graphe `Cargo.lock` ;
- extraction de l’archive puis nouvelle exécution du validateur et de `bash -n`.

Ces preuves ne couvrent pas la compilation Rust.

### 5.3 Validations absentes

Ne pas supposer les réussites suivantes :

- `cargo fmt`, `cargo test`, Clippy et acceptation du `Cargo.lock` par Cargo ;
- exécution de la CLI Rust ;
- ShellCheck sur l’arbre final ;
- compilation et exécution d’iced ;
- `pleamar --check` ou rendu des scènes ;
- tests réels Hyprland, KDE Plasma/KWin, denial et pleamar-wm ;
- Safe Mode complet sur session graphique ;
- tests visuels, GPU, multi-écrans réels, hotplug, veille, réseau, accessibilité, endurance et performances.

Le rapport actuel se trouve dans `docs/VALIDATION.md`. Le mettre à jour avec les commandes et résultats obtenus, sans effacer l’historique des limites tant qu’elles ne sont pas levées.

## 6. Préparer l’environnement sans modifier la machine réelle

Avant toute installation, demander le consentement et préciser les paquets/outils concernés. Aucune commande d’installation n’est à exécuter silencieusement.

Outils nécessaires progressivement :

- Rust avec Cargo, rustfmt et Clippy pour le workspace principal ;
- une toolchain compatible avec iced 0.7 et ses dépendances natives ;
- une toolchain compatible avec l’édition Rust 2024 de pleamar au commit retenu — ne pas supposer que Rust 1.65 compile pleamar ;
- Python 3 et `jsonschema` pour les artefacts ;
- Bash et ShellCheck ;
- le binaire pleamar construit depuis le commit épinglé ;
- pour les tests natifs seulement : compositeur cible, session Wayland jetable, pilotes et bibliothèques système nécessaires.

Le workspace principal déclare Rust 1.63 comme minimum et la CI utilise 1.65.0. L’application Paramètres déclare 1.65. Le moteur pleamar amont utilise l’édition 2024 : conserver ces besoins distincts et enregistrer dans `docs/VALIDATION.md` les toolchains réellement utilisées.

Utiliser des variables d’environnement isolées pour tous les tests d’écriture. Exemple de principe, à adapter sans journaliser le chemin :

```bash
TEST_ROOT=$(mktemp -d)
export HOME="$TEST_ROOT/home"
export XDG_CONFIG_HOME="$TEST_ROOT/config"
export XDG_STATE_HOME="$TEST_ROOT/state"
export XDG_CACHE_HOME="$TEST_ROOT/cache"
mkdir -p "$HOME" "$XDG_CONFIG_HOME" "$XDG_STATE_HOME" "$XDG_CACHE_HOME"
# Exécuter uniquement les tests ou binaires nécessaires ici.
```

Ne pas lancer `islansia.sh launch`, `safe-mode`, `config` ou un adaptateur natif contre la session quotidienne de l’utilisateur.

## 7. Première étape : établir une base compilable et reproductible

### 7.1 Contrôles sans Rust

```bash
python3 scripts/validate_artifacts.py
python3 -m py_compile scripts/validate_artifacts.py
bash -n islansia.sh
shellcheck islansia.sh
```

Si ShellCheck est absent, le signaler au lieu de marquer le contrôle comme réussi.

### 7.2 Workspace Rust principal

```bash
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Le `Cargo.lock` livré a été restauré et contrôlé statiquement, mais pas encore accepté par Cargo. Si `--locked` échoue :

1. conserver une copie du manifeste et du verrou ;
2. relever l’erreur exacte et le paquet concerné ;
3. vérifier les contraintes des manifestes, la version de Cargo et les sommes ;
4. produire une résolution candidate séparément ;
5. comparer les versions et expliquer chaque changement ;
6. ne jamais « réparer » en supprimant toutes les versions épinglées ;
7. rejouer ensuite les trois commandes ci-dessus et enregistrer le résultat.

### 7.3 CLI et artefacts générés

```bash
cargo run -p islansia-cli -- check-config config/default.json
cargo run -p islansia-cli -- detect
cargo run -p islansia-cli -- default-config
```

Comparer `default-config` avec `config/default.json` avant tout remplacement. Régénérer `capabilities.json` depuis la CLI sur la machine de test, sans exporter les valeurs sensibles des variables d’environnement. Vérifier ensuite :

```bash
python3 scripts/validate_artifacts.py
```

### 7.4 Application Paramètres

`crates/islansia-settings` est actuellement exclue du workspace principal. Elle doit donc être vérifiée séparément :

```bash
cargo check --manifest-path crates/islansia-settings/Cargo.toml
```

Créer et committer un verrou reproductible pour cette application après résolution contrôlée. Ne l’ajouter au workspace principal que si la CI et la toolchain commune peuvent réellement compiler l’ensemble. Tester l’UI uniquement avec `--config` pointant vers le répertoire temporaire.

### Porte de sortie de la première étape

Ne passer aux fonctionnalités qu’après avoir consigné : résultats Rust, Clippy, rustfmt, ShellCheck, CLI, validateur d’artefacts et compilation iced. Si une porte reste bloquée par l’environnement, documenter le blocage et limiter les modifications à du code testable ailleurs ; ne pas multiplier les fonctionnalités non compilées.

## 8. Plan de continuation jusqu’au produit complet

Les phases suivantes suivent les portes §20. Une phase n’est terminée que lorsque ses preuves sont enregistrées. Ne pas développer toutes les couches en parallèle sans intégration.

### Phase A — Valider pleamar et le démarrage minimal

Travail :

1. Charger les sources amont uniquement après accord, aux commits de `versions.lock`.
2. Vérifier la licence et le `Cargo.toml` de pleamar au commit `0fe8d911f3c06542022bc9ccdbe60a7204e11eb6`. Le crate est 0.4.31 ; l’exemple documentaire 0.4.13 n’est pas la version du runtime.
3. Lire l’aide réelle du binaire avant de supposer la syntaxe de `--check` ou du lancement.
4. Valider `shell/palette.plm`, `shell/island.plm` et `shell/safe-mode.plm` avec ce binaire exact.
5. Exécuter le script Luau dans le moteur prévu, sans secrets dans les logs.
6. Tester démarrage, arrêt, double lancement, PID réutilisé, processus absent et scène invalide dans une session jetable.
7. Vérifier qu’un autre shell détecté provoque un refus et non son remplacement.

Preuves : versions et hashes du binaire, commandes réelles, résultats, tests de cycle de vie, logs filtrés. Le lanceur ne doit annoncer le shell prêt qu’après une readiness mesurée.

### Phase B — Terminer les filets de sécurité avant l’enrichissement visuel

Travail :

- implémenter le contrôle réel des processus derrière `ProcessControl` ;
- respecter le délai renvoyé par `reconcile_pair` avant `start_pair` ;
- garantir une seule paire runtime/scène et attendre le survivant à chaque réconciliation ;
- tester trois crashs en 30 secondes, le backoff, N1 puis N2 ;
- implémenter la cascade N1 : configuration préexistante, dernière génération valide, puis marea-plm figée seulement dans le vide initial ;
- ne jamais remplacer une configuration préexistante par marea-plm ;
- tester la sortie TTY N2 sans snapshot automatique ;
- ajouter fault injection sur staging, manifeste, hash, health check, pointeur courant et rollback ;
- simuler disque plein, permission refusée, fichier tronqué, lien symbolique, chemin traversant, crash avant/après renommage et nettoyage de staging ;
- vérifier que les logs de crash restent filtrés.

Preuves : tests de processus réels dans un environnement jetable, état du pointeur après chaque crash, restauration exacte et absence de modifications hors du répertoire de test.

### Phase C — Géométrie et scène compacte réelle

Travail :

- conserver les tailles en proportions logiques et l’arrondi unique au rendu ;
- tester attach/detach/auto, quatre bords, alignements, offsets et safe-area ;
- tester sorties primaire, nommée, sélectionnée et toutes, avec repli explicite ;
- tester 1, 2 et 4 écrans simulés, 100–200 %, échelles fractionnaires, hotplug et veille/reprise ;
- tester plein écran, zone exclusive, sortie disparue et dimensions invalides ;
- séparer les tests de géométrie des captures de pixels ;
- fournir une réinitialisation de géométrie qui n’altère pas les autres réglages.

Preuves : résultats unitaires, scénarios d’intégration, captures par état si autorisées, noms de sorties non privés ou pseudonymisés dans les rapports publics.

### Phase D — Finaliser l’application Paramètres

Travail :

- compiler iced et établir son verrou de dépendances ;
- vérifier chaque contrôle : modification du modèle, validation, enregistrement explicite et relecture ;
- préserver une configuration invalide existante et bloquer son écrasement ;
- tester fichier absent, valide, inconnu, futur, hostile, tronqué et en lecture seule ;
- tester `--page general|privacy|compositor|advanced` et `--config` ;
- ne générer aucun réglage natif pour `Unknown` ou `Unavailable` ;
- conserver System Settings comme autorité native KDE ; ne pas écrire ses fichiers ;
- compléter les états normal, vide, erreur et indisponible ;
- tester clavier complet, focus visible, texte agrandi, contraste, réduction des animations et absence de survol obligatoire ;
- ajouter les tests d’intégration iced à la CI lorsqu’un environnement graphique jetable est disponible.

Preuves : compilation, tests de persistance, matrice des contrôles et parcours d’accessibilité. Une capture seule ne prouve pas le clavier ni la persistance.

### Phase E — Implémenter les adaptateurs natifs un par un

Choisir d’abord le compositeur effectivement disponible sur la machine de test. Ne pas mélanger les états des quatre cibles.

Pour chaque adaptateur :

1. détecter version, IPC, protocoles et capacités réelles ;
2. remplir `CapabilitySet` à partir de sondes, jamais d’un tableau universel ;
3. conserver les erreurs typées et les timeouts ;
4. implémenter snapshot, suspension, restauration, workspaces et focus seulement lorsque la cible le permet ;
5. tester la restauration exacte de visibilité, autohide, géométrie et configuration opaque ;
6. tester socket fermée, réponse invalide, réponse lente, compositeur absent et version incompatible ;
7. mettre à jour `docs/support-matrix.json` avec le test et la version précise.

Spécificités :

- **Hyprland** : respecter la configuration Lua et les dispatchers de la version épinglée ; lire stderr même avec code 0 ; ouvrir/écrire/fermer rapidement le socket de commande et ne garder que le socket d’événements ouvert ; résoudre l’IPC via les variables prévues sans journaliser leur valeur privée.
- **KDE Plasma/KWin** : utiliser les API/autorités natives documentées ; ne pas appliquer de Global Theme avec layout ; tester les KCM/pages disponibles au lieu de supposer leur existence.
- **denial** : au commit retenu, `layer_shell` est indisponible. Ne pas faire apparaître l’île externe ni un réglage associé ; résoudre séparément le schéma de configuration au lieu de deviner entre 10 et 28.
- **pleamar-wm** : rester expérimental jusqu’aux tests de protocoles et de surfaces externes ; ne pas copier les capacités de Hyprland ou KWin.

Preuves : un rapport par cible, avec version, protocoles, tests réussis/refusés et fonctions explicitement impossibles.

### Phase F — Construire le shell fonctionnel sur le socle sain

Ordre recommandé :

1. île compacte et modes prévus ;
2. dock avec ses cinq sections, ordre, auto-hide, focus et restauration ;
3. panels gauche/droit et widgets, sans widgets invisibles actifs lorsque leur minuteur doit être arrêté ;
4. launcher unifié applications/jeux avec parser `.desktop` sans shell, disposition circulaire et clavier ;
5. notifications, tray et services seulement derrière capacités réelles ;
6. états vide/erreur/indisponible pour chaque composant.

Chaque composant doit avoir : tests de logique, tests de contrat, scénario Safe Mode, confidentialité, parcours clavier et intégration pleamar. Ne pas implémenter une version Quickshell différente en douce : le plan B reste désactivé tant qu’une décision explicite ne l’ouvre pas.

### Phase G — Thèmes et Color Engine

Travail :

- séparer le domaine lent persistant du domaine rapide en mémoire ;
- valider les thèmes déclaratifs sans champs exécutables ;
- implémenter import/export, diff, génération commune et rollback ;
- appliquer par cible uniquement via l’autorité prévue ;
- produire les couleurs OKLCH et les tokens mémoire à 60 Hz maximum ;
- supporter CAVA en 4/8/16 bandes avec arrêt quand le spectre est invisible ;
- tester qu’aucune frame rapide n’écrit le disque et ne provoque de reload ;
- tester contraste, luminance, thème hostile, crash à chaque étape et état partiel visible.

Preuves : traces d’appels fichiers, compteurs de fréquence, fault injection et mesures de performance avec matériel décrit. Ne pas utiliser « performant » sans protocole et comparaison à une base.

### Phase H — Médias, MPRIS et paroles

Travail :

- identifier une piste par identité bus + `TrackId`, pas par titre ou position ;
- respecter `CanSeek` et `CanControl` ;
- invalider un scrub lorsque la piste change et ne jamais seeker l’ancienne position sur la nouvelle piste ;
- recaler après veille/reprise et disparition du lecteur ;
- gérer lecteurs non conformes, métadonnées absentes et événements désordonnés ;
- conserver le cache LRCLIB borné, le quota, le cache d’échec TTL et `Retry-After` ;
- détecter `[instrumental]` avant le filtrage des métadonnées ;
- masquer médias, paroles et notifications au verrouillage ;
- tester offline, 429, réponses lentes/invalides et fuite de titres/paroles dans les logs.

Preuves : mocks temporels, fault injection et tests réels avec lecteurs choisis, sans exposer de contenu privé dans le rapport.

### Phase I — Plugins et mods

Travail :

- conserver les états `Disabled`, `ReadyToEnable`, `Enabled`, `IncompatibleApi` selon le cycle réel ;
- exiger empreinte, approbation et activation explicite ;
- versionner l’API et refuser les incompatibilités ;
- résoudre les mods par tri topologique, avec dépendances, conflits et cycles ;
- tester plugin malveillant/bloquant dans un environnement jetable ;
- mesurer les permissions et timeouts réellement disponibles ;
- ne jamais promettre des budgets VM ou une isolation de chemins/arguments sans API amont démontrée ;
- tester démarrage sans plugins/mods et contournement par Safe Mode ;
- ne pas ajouter de mise à jour automatique par défaut.

Preuves : manifestes hostiles, cycles, conflits, source remplacée, blocage, retrait et confidentialité. Décrire précisément la frontière de sécurité réelle.

### Phase J — Installation, désinstallation et release candidate

Cette phase reste tardive. Elle exige auparavant les preuves natives et de récupération.

Travail :

- définir les transactions et l’inventaire complet des fichiers ;
- tester installation propre et sur configuration existante dans des VM jetables ;
- tester Bedrock avec stratas Arch/Fedora et une installation Linux classique séparément ;
- refuser toute cible non reconnue plutôt que modifier au hasard ;
- fournir désinstallation et restauration du périmètre Islansia sans supprimer les données utilisateur ;
- tester interruption à chaque étape, espace disque insuffisant et permissions ;
- vérifier que `install`, `update`, `plugins`, `mods` et `uninstall` ne restent refusés que tant que leur transaction n’est pas démontrée ;
- produire une release candidate seulement après second passage §20, matrice complète des cibles revendiquées et limites visibles.

Ne pas créer de release stable du seul fait que les tests unitaires passent.

## 9. Invariants techniques à ne pas régresser

### Configuration

- Les champs inconnus sont refusés et les versions futures ne sont pas devinées.
- La migration v0 → v1 renomme `bubble` en `island` seulement si la cible est absente.
- L’écriture utilise un temporaire en mode 0600, `fsync`, renommage puis `fsync` du répertoire.
- Une configuration existante invalide ne doit pas être remplacée par les valeurs par défaut de l’UI.
- Les plugins/mods et l’historique du presse-papiers restent désactivés par défaut.
- Les médias, paroles et notifications sont masqués au verrouillage par défaut.
- Le domaine rapide est plafonné à 60 Hz.

`OutputPolicy` utilise exactement ces formes JSON :

```json
{"mode":"primary"}
{"mode":"all"}
{"mode":"named","outputs":"DP-1"}
{"mode":"selected","outputs":["DP-1","HDMI-A-1"]}
```

Toute modification du schéma exige simultanément : nouvelle version ou justification de compatibilité, migration, valeurs par défaut, schéma JSON, tests Rust, validateur, UI et documentation.

### Générations

- `current_payload()` doit viser `generations/<id>/payload`.
- Les IDs combinent nanosecondes, PID et compteur atomique ; ne pas revenir à une précision d’une seconde.
- Les fichiers de l’inventaire sont triés par chemin.
- Les liens symboliques et chemins traversants sont refusés.
- Les limites actuelles sont 4096 fichiers et 512 Mio.
- Le health check reçoit le payload candidat avant la bascule du pointeur.
- Lors de la récursion de copie, conserver la destination racine et le chemin source racine ; ne pas dupliquer les répertoires relatifs.

### Supervision

- `reconcile_pair` arrête et attend le survivant, puis retourne l’action.
- L’appelant respecte le backoff avant `start_pair`.
- Si le lancement de la scène échoue, le runtime déjà lancé est arrêté et attendu.
- marea-plm ne meuble que le vide initial.

### Capacités et UI

- `UnavailableAdapter` refuse les mutations non sondées.
- Les mocks ne doivent jamais être sélectionnés par la détection de production.
- Aucun contrôle natif actif pour `Unknown`.
- Aucune écriture native directe depuis iced ou un thème.

### pleamar et scripts

- Lua est réservé à `hyprland.lua` ; la logique principale des scènes utilise Luau.
- La scène minimale ne déclare actuellement que le service `clock`.
- Ne pas ajouter de services natifs implicites, plugins ou mods au démarrage minimal.
- Vérifier la syntaxe amont réelle au lieu de déduire des API pleamar depuis un autre moteur.

## 10. Organisation du travail par spécialité

Si Cursor permet des sous-agents, utiliser une équipe stable et réutiliser les mêmes rôles. Ne pas créer des agents en boucle. Un intégrateur unique relit et fusionne les changements.

| Rôle | Responsabilité | Ne doit pas faire seul |
| --- | --- | --- |
| Rust core | Configuration, générations, supervision, géométrie, médias, CLI | Déclarer les protocoles natifs supportés |
| pleamar/Luau | Scènes, événements, permissions, intégration moteur | Inventer des API ou valider sans le binaire épinglé |
| Rust/iced | Paramètres, états UI, persistance, accessibilité | Écrire directement les configurations natives |
| Adaptateurs | Hyprland, KDE, denial, pleamar-wm, sondes et IPC | Mutualiser des capacités non démontrées |
| Sécurité/confidentialité | Menaces, extensions, filtrage, permissions, fichiers | Présenter des permissions comme une sandbox prouvée |
| QA | Tests, fault injection, sessions jetables, matrice et rapports | Convertir des mocks en preuves matérielles |
| Documentation/CI | Artefacts §20, décisions, automatisation | Modifier les statuts sans preuve QA associée |

Règles de collaboration :

- attribuer des fichiers ou modules distincts à chaque rôle ;
- partager d’abord les contrats et les tests attendus ;
- éviter les modifications concurrentes de `Cargo.lock`, `config.rs`, `capabilities.json` et `docs/support-matrix.json` ;
- relire chaque intégration avec les exigences de confidentialité et Safe Mode ;
- lancer les tests après chaque fusion, pas seulement à la fin ;
- conserver les sous-agents existants pour les reprises ultérieures de leur catégorie.

## 11. Artefacts à maintenir à chaque changement

### `versions.lock`

Enregistrer le dépôt, le commit, la version du crate et la cible réellement testée. Un commit présent n’est pas une certification. Conserver la distinction pleamar 0.4.31 / exemple documentaire 0.4.13.

### `capabilities.json`

Le générer par machine et par compositeur depuis la CLI ou une sonde équivalente documentée. Ne pas en faire un cache universel. Ne pas inclure les valeurs des identifiants d’instance, chemins personnels ou contenus privés.

### Schéma, migration et défauts

Toute évolution de configuration met à jour ensemble :

- `crates/islansia-core/src/config.rs` et éventuellement `geometry.rs` ;
- `schemas/config-v1.schema.json` ou un nouveau schéma versionné ;
- `migrations/` ;
- `config/default.json` ;
- tests de migration et de validation ;
- application iced ;
- `scripts/validate_artifacts.py` et documentation.

### `docs/support-matrix.json`

Ajouter les associations fonctionnalité × compositeur × moteur × niveau × test. Ne passer `native_validation` à un état réussi qu’avec commande, version, date et preuve. Ne pas utiliser `release_claim: true` pour une fonctionnalité partiellement testée.

### `docs/risks.json`

Conserver les IDs 1 à 180 et leur historique. Ne pas les renuméroter. Les statuts documentaires ne correspondent pas automatiquement à l’état de l’implémentation. `implementation_evidence` ne change que lorsqu’un test reproductible est lié. Les 180 entrées ne sont pas 180 bugs avérés.

### `docs/DECISIONS.md`

Pour chaque décision nouvelle, écrire : choix, alternative écartée, raison, conséquences, risques associés et impact sur le plan B éventuel.

### `docs/VALIDATION.md`

Pour chaque contrôle, enregistrer :

- commande exacte ;
- environnement et versions ;
- résultat attendu ;
- résultat obtenu et code de sortie ;
- date ;
- limites et tests non exécutés.

Ne jamais copier un ancien succès sur un nouvel arbre sans l’avoir rejoué.

## 12. Stratégie de tests obligatoire

### Unitaires

Parsing, migration, bornes, clés de cache, géométrie, MPRIS/LRCLIB, confidentialité, dépendances de mods, templates et erreurs. Chaque bug corrigé reçoit un test de régression.

### Contrats

Exécuter les mêmes scénarios pour chaque `CompositorAdapter` ou obtenir une incapacité typée. Vérifier qu’aucune capacité non sondée ne réussit.

### Intégration isolée

Utiliser une session jetable, des sockets simulées ou réelles selon le test, et des répertoires temporaires. Aucun test ne doit dépendre de la configuration personnelle de celui qui le lance.

### Fault injection

Couvrir au minimum :

- processus tué et socket fermée ;
- réponse lente, invalide ou vide ;
- disque plein et permission refusée ;
- configuration tronquée ou hostile ;
- crash avant/après bascule d’une génération ;
- hotplug, veille/reprise et sortie disparue ;
- piste changée pendant un scrub ;
- 429, offline et instrumental ;
- plugin non approuvé, source remplacée et cycle de mods.

### Visuels et accessibilité

Capturer les états compact/étendu/erreur/indisponible seulement si la capture est autorisée. Tester la géométrie séparément du pixel exact. Exiger clavier complet, focus visible, contraste, texte agrandi, réduction des animations et absence de survol obligatoire.

### Confidentialité et sécurité

Introduire des marqueurs secrets factices dans les tests et vérifier leur absence des logs/rapports. Tester les données privées au verrouillage, les templates hostiles, les chemins traversants, les liens symboliques et les permissions refusées.

### Endurance et performance

Sur plusieurs heures : changements de piste, veille/reprise, hotplug et ouvertures répétées. Surveiller minuteurs, mémoire, caches et processus. Publier matériel, protocole, base de comparaison et résultats avant toute affirmation de performance.

## 13. CI à faire évoluer

La CI actuelle couvre le workspace principal, le script et les artefacts. Elle ne prouve ni iced ni les sessions graphiques.

Ajouter progressivement :

1. le verrou et la compilation de `islansia-settings` ;
2. les tests CLI avec répertoires temporaires ;
3. la validation pleamar avec un binaire au commit épinglé et une toolchain distincte si nécessaire ;
4. des jobs par cible native dans des environnements jetables, sans les présenter comme identiques au matériel utilisateur ;
5. des contrôles de confidentialité sur les artefacts publiés ;
6. des rapports de tests conservés comme résultats de CI, sans secrets ni chemins personnels.

Épingler les actions et dépendances de CI selon une politique de supply chain explicite. Une CI réussie ne remplace pas la matrice matérielle.

## 14. Informations à demander à l’utilisateur avant les tests natifs

Ne pas interrompre le travail pour des questions auxquelles le dépôt répond déjà. Avant une session réelle, demander seulement ce qui est nécessaire :

- distribution et utilisation effective de Bedrock ;
- stratas et versions concernées ;
- premier compositeur cible et version exacte ;
- GPU, pilote et nombre d’écrans ;
- possibilité d’utiliser une VM ou une session jetable ;
- consentement précis pour les paquets de construction manquants ;
- autorisations séparées si une capture ou une accessibilité privilégiée devenait indispensable.

Ne pas demander de secret, mot de passe, AppID, clé privée ou contenu de presse-papiers.

## 15. Définition de « terminé »

Une fonctionnalité est terminée seulement si :

- son paramètre est documenté, validé et migré ;
- ses états normal, vide, erreur et indisponible existent ;
- ses risques sont reliés au registre ;
- les tests correspondants passent sur chaque cible revendiquée ;
- le Safe Mode la contourne ou la restaure sans toucher à l’existant ;
- les données privées sont couvertes par des tests ;
- le comportement du plan B est identique ou sa limitation moteur est explicite, si le plan B est activé ;
- les artefacts §20 sont à jour ;
- la documentation ne promet rien au-delà des preuves.

Le produit complet exige en plus : installation propre et existante, désinstallation, rollback, Safe Mode réel, matrice native des cibles revendiquées, accessibilité, confidentialité, endurance et seconde passe documentaire.

## 16. Ordre d’exécution recommandé pour Cursor

Cocher ces actions dans l’ordre :

- [x] Lire toutes les sources et consigner les versions locales.
- [x] Créer une zone de travail isolée sans toucher aux configurations réelles.
- [x] Rejouer le validateur d’artefacts, Bash et ShellCheck.
- [x] Faire accepter `Cargo.lock` par Cargo sans casser les pins.
- [x] Exécuter rustfmt, les tests du workspace et Clippy.
- [x] Tester la CLI et régénérer les artefacts sur la machine de test.
- [ ] Compiler iced, créer son verrou et tester la persistance en répertoire temporaire. — Compilation et verrou faits le 2026-10-30 ; persistance par l’interface à tester en session jetable.
- [x] Construire pleamar au commit épinglé et valider les scènes. — Fait le 2026-10-30 par `--check` ; la logique Luau se valide au lancement, avec l’étape suivante.
- [ ] Tester le démarrage/arrêt minimal en session jetable.
- [ ] Terminer les filets de sécurité et leurs fault injections. — En cours : écritures atomiques, fault injection des générations, contrôle réel des processus, cascade N1 et rapport N2 faits dans le noyau le 2026-10-30 ; raccordement au lanceur, inventaire au premier lancement, watchdog permanent et journaux de crash restent à faire.
- [ ] Valider la géométrie réelle et l’accessibilité des Paramètres.
- [ ] Implémenter un seul adaptateur natif et établir sa matrice de preuves.
- [ ] Continuer avec les autres adaptateurs, un par un.
- [ ] Ajouter dock, panels, launcher et widgets par petites portes testées.
- [ ] Ajouter thèmes/Color Engine, médias/paroles puis extensions.
- [ ] Exécuter endurance, performances et seconde passe §20.
- [ ] Implémenter installation/désinstallation seulement après les preuves de récupération.
- [ ] Préparer une release candidate sans la confondre avec une release stable.

## 17. Format de rapport d’avancement

À la fin de chaque étape, Cursor doit fournir un rapport court et vérifiable :

```text
Étape :
Fichiers modifiés :
Décision et risques associés :
Commandes exécutées :
Résultats obtenus (avec codes de sortie) :
Tests ajoutés :
Artefacts §20 mis à jour :
Validations encore impossibles :
Prochaine porte de sortie :
```

Ne pas écrire seulement « ça marche », « tout est corrigé » ou « support ajouté ». Toujours associer l’affirmation à une preuve et à une version.

## 18. Priorité absolue

La priorité n’est pas d’ajouter immédiatement davantage de scènes ou de widgets. Elle est de transformer le socle existant en base **compilée, testée et récupérable**, puis de valider un chemin natif complet sur une seule cible. Une petite chaîne de bout en bout démontrée vaut mieux que quatre intégrations fictives.

Tant que cette chaîne n’est pas établie, conserver les mentions « socle partiel », « non validé nativement » et « aucune release ».
