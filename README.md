# Islansia — socle vérifiable

Islansia est un environnement post-installation pour Linux, pensé pour Bedrock Linux avec des stratas Arch/Fedora, sans exclure une installation classique. Ce dépôt contient **un socle de développement**, pas une release ni un environnement complet prêt à remplacer le shell de l’utilisateur.

Le chemin principal est **pleamar (`.plm`) + Luau (`.luau`)**. Les contrats, la configuration, les générations et la logique de services sont en Rust. L’application Paramètres séparée utilise Rust/iced. Quickshell/QML/JS reste un plan B désactivé et n’est pas implémenté ici.

## État réel

Le dépôt fournit :

- un contrat `CompositorAdapter` et des mocks pour Hyprland, KDE Plasma/KWin, denial et pleamar-wm ;
- des capacités `Available`, `Unavailable` et `Unknown`, sans succès fictif pour une capacité non sondée ;
- 116 tests dans le workspace Rust principal (92 du noyau, 7 de la CLI, 17 du lanceur avec un faux pleamar) et 6 tests d’arguments de l’application Paramètres ;
- une configuration JSON v1, une migration v0 → v1, des valeurs par défaut confidentielles et une sauvegarde transactionnelle fichier temporaire + `fsync` + renommage ;
- des générations candidates avec manifeste, inventaire SHA-256, contrôle de santé avant bascule et retour arrière logique ;
- des primitives de supervision, géométrie, médias/MPRIS, paroles/LRCLIB, launcher, plugins/mods et filtrage de confidentialité ;
- une scène pleamar minimale et un script Luau sans appel de service implicite ;
- une CLI de diagnostic et une application Paramètres iced en cours de validation ;
- les artefacts §20 : verrous, capacités, schéma, migration, matrice, registre des 180 risques, décisions et rapport de validation.

Les intégrations natives réelles, le dock/panels complet, l’installation, la désinstallation, les mises à jour, les thèmes de galerie et le Safe Mode de session complet ne sont **pas livrés comme terminés**. Aucune cible matérielle n’est certifiée. Les 180 IDs du registre sont des risques documentaires, pas 180 bugs avérés ni 180 correctifs.

## Commandes non destructives

```bash
# Validation du workspace principal lorsque Rust est disponible
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings

# Contrôles des artefacts
python3 scripts/validate_artifacts.py
bash -n islansia.sh
shellcheck islansia.sh scripts/session_jetable.sh

# Diagnostics, sans réécriture de configuration
./islansia.sh status
./islansia.sh detect
./islansia.sh check-config config/default.json
./islansia.sh doctor

# Tests réels dans une session Wayland jetable : KWin imbriqué sans fenêtre,
# bus D-Bus privé, aucune écriture hors d’un dossier temporaire
ISLANSIA_PLEAMAR=/chemin/vers/pleamar scripts/session_jetable.sh
```

`launch` exige un binaire pleamar déjà installé, valide la scène avec `pleamar --check`, puis la lance depuis `shell/` avec `pleamar --scene island.plm --no-hud`. Il n’annonce `{"ready":true,"readiness_ms":N}` qu’une fois que la scène répond par IPC avec son PID et a composé une image ; sinon il l’arrête et sort avec le code 3. Il refuse avec le code 2 une instance déjà lancée et tout autre shell actif dans la même session : même affichage Wayland, même bus D-Bus, ou session impossible à établir. Un shell d’une autre session n’est pas un conflit. Il n’installe rien.

`stop` ne vise que l’instance enregistrée, identifiée par son PID, son instant de démarrage, son dossier et sa scène : SIGTERM, puis SIGKILL après le délai de grâce. Un enregistrement périmé, après un plantage par exemple, est retiré sans envoyer de signal.

Les commandes `install`, `update`, `plugins`, `mods` et `uninstall` refusent explicitement toute action tant que leurs parcours ne sont pas implémentés et testés.

## Paramètres

L’application séparée se compile depuis `crates/islansia-settings` avec Rust 1.65 et son propre verrou `crates/islansia-settings/Cargo.lock`. La construction requiert pkg-config et les en-têtes de fontconfig, freetype et expat (sur Fedora : `fontconfig-devel`, `freetype-devel`, `expat-devel`) :

```bash
cargo check --manifest-path crates/islansia-settings/Cargo.toml --locked
cargo test --manifest-path crates/islansia-settings/Cargo.toml --locked
cargo run --manifest-path crates/islansia-settings/Cargo.toml --locked -- --config /chemin/vers/config.json --page general
```

Seuls `--config FICHIER` et `--page general|privacy|compositor|advanced` sont acceptés ; un argument manquant, inconnu ou répété est refusé avec le code 2. Aucun fichier n’est créé avant le bouton **Enregistrer**. Si une configuration existante est invalide, l’écriture est bloquée afin de préserver l’original. Les réglages natifs ne sont jamais écrits directement ; sur KDE détecté, l’interface propose seulement d’ouvrir System Settings.

Limite connue : sur une machine à deux cartes graphiques, l’application peut choisir une autre carte que le compositeur ; elle s’arrête alors sans fenêtre et avec le code 0. Voir `COMPATIBILITY.md`.

## Limites et sécurité

- Aucune configuration utilisateur, Global Theme, restauration système ou installation de paquet/plugin/mod n’est déclenchée automatiquement.
- Les tests doivent utiliser des répertoires temporaires isolés, jamais les configurations réelles.
- Les plugins et mods sont désactivés par défaut ; aucune mise à jour automatique n’est prévue.
- Les journaux et rapports ne doivent contenir ni secret, mot de passe, titre, parole, chemin personnel ou contenu de presse-papiers.
- L’agent, l’accessibilité privilégiée, RDP, l’injection et la capture ne sont pas activés pour tester.
- `Unknown` signifie « non sondé », jamais « disponible ».

Voir `COMPATIBILITY.md`, `RESTORE.md`, `docs/DECISIONS.md` et surtout `docs/VALIDATION.md` pour le périmètre réellement vérifié. Pour une reprise par Cursor ou un autre agent, suivre `CURSOR.md`.

## Licence et spécifications

Le code de ce socle est sous MIT. Les sources amont étudiées conservent leurs licences propres ; les commits et empreintes documentaires figurent dans `versions.lock`. Les documents normatifs sont `docs/spec/architecture-pleamar.md` et `docs/spec/audit.md`.
