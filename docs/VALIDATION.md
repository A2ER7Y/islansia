# Rapport de validation

Date du contrôle : 2026-10-30. Périmètre : arbre de livraison du socle Islansia. Ce rapport ne constitue pas une release candidate et ne certifie aucune cible native.

## Environnement

- Linux, environnement de construction sans session Wayland détectée.
- Compositeur : `unknown` ; Bedrock : non détecté.
- Python et `jsonschema` disponibles.
- `cargo`, `rustc`, `rustfmt`, `clippy-driver`, `shellcheck` et `pleamar` absents au moment du contrôle.
- Aucun paquet ou outil manquant n’a été installé, conformément à la règle de consentement explicite.
- Aucune configuration utilisateur réelle n’a été lue ou modifiée par les tests.

## Contrôles exécutés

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

## Tests Rust présents mais non exécutés ici

Le workspace principal contient **57 fonctions `#[test]`**. Leur présence ne prouve pas leur réussite sur cet arbre. Les commandes suivantes n’ont pas pu être exécutées après la reprise faute de toolchain :

```bash
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

En conséquence, cette livraison ne revendique pas « 57 tests réussis », ni un formatage Rust vérifié, ni un Clippy propre. Le `Cargo.lock` a subi des contrôles TOML, de pins, de sommes et de fermeture du graphe, mais doit encore être accepté par `cargo test --locked`.

## CLI

Les routes Rust `detect`, `check-config` et `default-config` sont présentes dans les sources. Leur exécution n’a pas été possible sans binaire compilé. Le fichier `capabilities.json` a été généré par une sonde équivalente limitée à l’environnement, sans valeurs d’identifiants privés ; il n’est pas présenté comme la sortie d’une CLI exécutée.

Le test de `check-config config/default.json` reste donc à effectuer. La validation JSON Schema du même fichier a, elle, réellement réussi.

## ShellCheck

`bash -n` a réussi. ShellCheck étant absent, aucun résultat ShellCheck n’est revendiqué pour cet arbre. La CI prévoit `shellcheck islansia.sh`, mais une exécution CI future ne doit pas être anticipée comme un résultat acquis.

## Application Paramètres iced

La source de l’application est restaurée avec les pages Général, Confidentialité, Compositeur et Avancé. L’enregistrement est explicite ; une configuration existante invalide bloque l’écriture. Aucun contrôle natif n’est créé pour une capacité `Unknown`, et KDE expose seulement un lien vers System Settings.

Non validés : compilation et résolution iced, apparence, clavier, focus, texte agrandi, contraste, lancement réel de System Settings, sauvegarde depuis l’UI et parcours sur session graphique. Le manifeste épingle iced 0.7.0 et `smithay-clipboard` 0.7.0, mais ces pins ne sont pas une preuve de compilation.

## pleamar et Luau

Les fichiers de scène sont présents et leurs contraintes statiques ciblées passent. `pleamar --check shell/island.plm` n’a pas été exécuté car le binaire est absent. La syntaxe, les permissions réelles, le rendu, les animations, les événements et le comportement Luau restent donc non validés par le moteur au commit épinglé.

## Intégrations natives et qualité non exécutées

Aucun test réel n’a été effectué sur Hyprland, KDE Plasma/KWin, denial ou pleamar-wm. Aucun test visuel, GPU, multi-écran réel, hotplug réel, veille/reprise, réseau LRCLIB/MPRIS réel, accessibilité assistée, endurance ou performance n’a été réalisé.

Les mocks et la matrice ne doivent pas être convertis en affirmation de support. `denial` reste sans layer-shell au commit retenu. Aucune capacité `Unknown` n’a été transformée en succès.

## Critère de livraison retenu

L’archive livre un **socle partiel et inspectable**, avec ses limites visibles. Elle ne déclare ni produit complet, ni installation propre, ni Safe Mode de session validé, ni rollback natif certifié, ni release. Les portes §20 restant ouvertes doivent être franchies avec des preuves reproduites sur cet arbre exact avant toute revendication supplémentaire.
