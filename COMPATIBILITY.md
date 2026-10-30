# Compatibilité et niveaux de preuve

## Règle de lecture

- **Spécifié** : comportement prévu par l’architecture, sans validation native dans ce dépôt.
- **Expérimental** : cible secondaire dont les protocoles et comportements restent à établir.
- **Dégradé** : certaines fonctions sont explicitement absentes ou doivent être masquées.
- **Unknown** : capacité non sondée ; elle ne peut produire ni contrôle actif ni succès.
- **Mocks uniquement** : le contrat logiciel est exercé, pas le compositeur réel.
- **Session imbriquée partielle** : vérifié dans un compositeur réel lancé en session jetable imbriquée (`scripts/session_jetable.sh`), pas dans la session DRM de l’utilisateur.

La matrice exhaustive de ce socle est `docs/support-matrix.json`. Elle contient 16 associations fonctionnalité × compositeur, dont une seule en session imbriquée partielle, et aucune revendication de release.

## Compositeurs

| Cible | Niveau documentaire | État de ce socle | Limites principales |
| --- | --- | --- | --- |
| Hyprland | Spécifié | Contrat commun et mocks ; parseur de réponses IPC limité | Aucun test réel de version, IPC, Lua, GPU, outputs ou layer-shell |
| KDE Plasma / KWin | Spécifié | Contrat commun et mocks ; lien externe vers System Settings dans l’UI ; scène pleamar et application Paramètres lancées dans KWin 6.7.5 imbriqué (backend virtual, une puis deux sorties) | Session DRM réelle, Plasma, System Settings, panneaux et écriture native non validés ; catalogue de référence 6.8.2 contre 6.7.5 installé ; Paramètres sans fenêtre sur la machine hybride testée tant qu’aucune carte n’est imposée |
| denial | Expérimental dégradé | `layer_shell` déclaré indisponible au commit retenu | Île externe bloquée ; autres protocoles non sondés |
| pleamar-wm | Expérimental | Contrat commun et mocks uniquement | Protocoles, surfaces externes et centre de contrôle non validés |
| Inconnu | Inconnu | Adaptateur indisponible et mutations refusées | Aucune capacité déduite du nom de session |

## Moteurs et applications

| Composant | État | Preuve disponible |
| --- | --- | --- |
| pleamar `.plm` + Luau | Chemin principal, scène minimale | `--check` par le binaire 0.4.31 épinglé ; lancement réel en session imbriquée : surface 1920×128 par écran, logique Luau exécutée, rechargement invalide refusé sans perdre la scène |
| Lanceur `islansia.sh` | `launch`, `stop`, `status` | 17 tests avec un faux pleamar ; cycle de vie réel en session imbriquée : état prêt mesuré, double lancement, PID réutilisé, processus absent, scène invalide, autre shell |
| Rust core + CLI | Workspace principal | 116 tests réussis (92 du noyau, 7 de la CLI, 17 du lanceur) ; résultats consignés dans `docs/VALIDATION.md` |
| Rust/iced Paramètres | Application séparée, iced 0.7.0, wgpu 0.14.2, winit 0.27.5 | Compilée avec Rust 1.65.0 ; 6 tests d’arguments ; en session imbriquée, aucune écriture sans **Enregistrer** et fichiers invalides ou en lecture seule intacts ; sur machine hybride, fenêtre absente et code 0 sans carte imposée |
| Quickshell/QML/JS | Plan B désactivé | Non implémenté ; aucune équivalence revendiquée |

## Détection locale

`capabilities.json` est la sortie de `islansia detect` sur la machine de test, dans sa session KDE Plasma sous Wayland. Bedrock n’y est pas détecté, l’inventaire est incomplet et les 12 capacités restent `Unknown` : la CLI ne sonde encore ni protocoles, ni versions, ni GPU, ni sorties.

Ce fichier n’est ni un cache universel ni une preuve de compatibilité pour une autre machine. Il ne contient pas les valeurs des identifiants d’instance ou des chemins personnels. Les protocoles observés dans KWin imbriqué sont consignés dans `docs/VALIDATION.md` et ne remplacent pas une sonde de la session réelle.

## Cartes graphiques hybrides

Sur la machine de test (NVIDIA GeForce RTX 5070 et AMD Raphael intégrée), l’application Paramètres choisit la carte intégrée alors que KWin imbriqué compose sur la carte NVIDIA : KWin refuse ses tampons et l’application s’arrête avec le code 0 sans fenêtre. pleamar choisit, lui, la carte du compositeur. Le comportement dans la session réelle et sur une machine à carte unique n’a pas été testé.

## Bedrock Linux

Le modèle de déploiement vise Bedrock avec stratas Arch/Fedora, tout en permettant une installation Linux classique. Ce dépôt ne fournit pas encore d’installateur et ne valide aucun partage de paquets, de services ou de configuration entre stratas.
