# Compatibilité et niveaux de preuve

## Règle de lecture

- **Spécifié** : comportement prévu par l’architecture, sans validation native dans ce dépôt.
- **Expérimental** : cible secondaire dont les protocoles et comportements restent à établir.
- **Dégradé** : certaines fonctions sont explicitement absentes ou doivent être masquées.
- **Unknown** : capacité non sondée ; elle ne peut produire ni contrôle actif ni succès.
- **Mocks uniquement** : le contrat logiciel est exercé, pas le compositeur réel.

La matrice exhaustive de ce socle est `docs/support-matrix.json`. Elle contient 16 associations fonctionnalité × compositeur et aucune revendication de release.

## Compositeurs

| Cible | Niveau documentaire | État de ce socle | Limites principales |
| --- | --- | --- | --- |
| Hyprland | Spécifié | Contrat commun et mocks ; parseur de réponses IPC limité | Aucun test réel de version, IPC, Lua, GPU, outputs ou layer-shell |
| KDE Plasma / KWin | Spécifié | Contrat commun et mocks ; lien externe vers System Settings dans l’UI | Aucune écriture native ni validation KWin/Plasma/System Settings |
| denial | Expérimental dégradé | `layer_shell` déclaré indisponible au commit retenu | Île externe bloquée ; autres protocoles non sondés |
| pleamar-wm | Expérimental | Contrat commun et mocks uniquement | Protocoles, surfaces externes et centre de contrôle non validés |
| Inconnu | Inconnu | Adaptateur indisponible et mutations refusées | Aucune capacité déduite du nom de session |

## Moteurs et applications

| Composant | État | Preuve disponible |
| --- | --- | --- |
| pleamar `.plm` + Luau | Chemin principal, scène minimale | Fichiers présents ; validation par le binaire pleamar épinglé encore requise |
| Rust core + CLI | Workspace principal | 57 fonctions de test présentes ; résultat d’exécution consigné dans `docs/VALIDATION.md` |
| Rust/iced Paramètres | Application séparée | Source restaurée ; compilation et parcours UI non certifiés |
| Quickshell/QML/JS | Plan B désactivé | Non implémenté ; aucune équivalence revendiquée |

## Détection locale

`capabilities.json` décrit uniquement l’environnement de construction au moment de sa génération. Dans cet environnement, le compositeur est inconnu, Bedrock n’est pas détecté, l’inventaire est incomplet et, hors session Wayland, `layer_shell` et `session_lock` sont indisponibles. Les autres protocoles restent `Unknown`.

Ce fichier n’est ni un cache universel ni une preuve de compatibilité pour une autre machine. Il ne contient pas les valeurs des identifiants d’instance ou des chemins personnels.

## Bedrock Linux

Le modèle de déploiement vise Bedrock avec stratas Arch/Fedora, tout en permettant une installation Linux classique. Ce dépôt ne fournit pas encore d’installateur et ne valide aucun partage de paquets, de services ou de configuration entre stratas.
