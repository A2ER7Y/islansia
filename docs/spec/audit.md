# Audit Islansia — vérification et sources

> Vérification documentaire effectuée les **29 et 30 octobre 2026**. Le document pleamar original sert de base ; le document Quickshell en est la copie adaptée. Cette révision distingue les faits sourcés, les cas contextuels, les mesures préventives et les affirmations encore non confirmées.

## 1. Verdict

- **Oui, les deux documents décrivent le même produit fonctionnel sous deux moteurs différents** : pleamar/Luau pour le chemin principal, Quickshell/QML/JavaScript pour le plan B.
- L’équivalence porte sur les fonctions et les règles communes. Elle **ne promet ni identité pixel-perfect, ni même modèle de sécurité, ni mêmes performances**.
- Les obligations de support sont limitées à **Hyprland, KDE Plasma/KWin, denial et pleamar-wm**. Les autres compositeurs restent des inspirations ou des cibles communautaires.
- **denial demeure expérimental/dégradé pour le shell externe** tant que layer-shell n’y est pas disponible. **pleamar-wm doit être épinglé par version/commit** et testé avant release.
- La structure, les sections et le registre historique du pleamar original ont été conservés. Aucune section 12 ni description rétroactive des entrées absentes n’a été inventée.

## 2. Méthode et seconde passe

1. Reprise du document pleamar original, avec corrections ciblées plutôt qu’une réécriture commune.
2. Vérification des affirmations par documentation officielle, protocoles, dépôts, issues et changelogs lorsque des sources utilisables existaient.
3. Conservation du registre détaillé, avec un statut et une source par entrée.
4. Dérivation du plan B Quickshell en ne modifiant que les blocs dépendant du moteur, du secours ou du modèle de confiance.
5. Seconde comparaison section par section, recherche des termes du mauvais moteur et contrôle des règles de restauration, de confidentialité et de sécurité.
6. Inventaire des KCM KDE dans les dépôts officiels étiquetés `v6.8.2`, des pages et valeurs denial dans le SDK, et des paramètres pleamar-wm dans `config.example`/`src/config.rs`.
7. Ajout des alternatives, limitations, anti-choix, inspirations, paramètres Islansia et du plan IA commun, puis adaptation limitée aux blocs moteur.
8. Contrôle structurel final : IDs, tables Markdown, blocs de code, liens et identité textuelle des sections communes ajoutées.

### Résultat du registre

| Groupe | Nombre | Signification |
| --- | ---: | --- |
| Confirmés | 63 | Une source soutient l’entrée dans le contexte indiqué ; cela ne la rend pas universelle. |
| Partiellement confirmés | 47 | Le cas, la cause, la version ou la généralisation reste seulement partiellement établi. |
| Prévention / conception | 50 | Risque d’architecture ou garde-fou, pas bug observé à présenter comme un fait. |
| Non confirmés | 12 | Source primaire précise manquante ou affirmation trop générale. |
| Obsolètes / corrigés | 5 | Formulation historique, comportement corrigé ou recommandation devenue contextuelle. |
| Absents / non décrits | 3 | #9 et #76 absents ; #101 sans description de bug. |
| **Total** | **180** | Les 180 lignes ne représentent donc pas 180 bugs avérés. |

Les ajouts **#127–#135** couvrent les limites pleamar récemment vérifiées, denial, Cartridges, le benchmark amont et un cas Quickshell/Qt downstream.

Les ajouts **#136–#180** couvrent la géométrie de la bulle, les nouvelles routes de rendu et de configuration, les caches, la sécurité des plugins/mods, les autorités natives, KDE 6.8.2, denial, pleamar-wm et le plan d’implémentation. Ils ajoutent **13 entrées confirmées** et **32 préventions** ; les risques non reproduits ne sont pas présentés comme des bugs observés.

## 3. Corrections techniques majeures

| Domaine | Correction appliquée | Entrées principales |
| --- | --- | --- |
| Hyprland | Crate Rust corrigé en `hyprland` ; limitation de `hyprctl keyword` au fournisseur Lua ; lecture de stderr ; syntaxe layer-rule située autour de 0.53 ; dispatch `hl.dsp.*` via `hl.dispatch()` dans une fonction ; chemins des deux sockets et fermeture rapide du socket de requête. | #1, #22, #53, #56 |
| hypredging | Le pin Islansia `23118f9` n’est plus présenté comme compatible avec le couple legacy documenté : choisir un triplet version/commit/plugin supporté ou ne pas installer le plugin. | #113 |
| Quickshell | Baseline stable 0.3.2 ; anciens crashs distingués des corrections récentes ; cohérence Qt build/runtime ; `positionChanged()` appelé explicitement pendant l’observation MPRIS. | #5, #6, #25–#29, #42–#52, #135 |
| MPRIS | `Position`, `Seeked`, `CanSeek`, `CanControl` et `SetPosition` avec `TrackId` ne sont plus remplacés par des hypothèses sur un lecteur particulier. Flatpak et Spotify sont traités selon le client réel. | #11–#17 |
| Audio | Pas de seuil « 80 % » présenté comme un crash PipeWire avéré ; volumes par application non déclarés généralement non persistants ; courbes linéaire/cubique selon l’API ; aucun correctif audio automatique non sourcé. | #18–#21, #63–#72 |
| Wayland | `ext-workspace-v1`, capture et data-control sont activés après détection ; `wlr-screencopy` reste un fallback conditionnel, pas un socle universel. | #23, #31, #83–#86, #106, #132 |
| pleamar | Session lock et miniatures utilisent les fonctions natives disponibles ; JSON-only, polling des timestamps, permissions grossières, absence de `Loader` natif et limites de paths sont explicités. | #106–#112, #127–#131 |
| KDE | Les panneaux sont restaurés dans leur état sauvegardé — visibilité, autohide, géométrie et configuration — au lieu d’être forcés dans un état arbitraire. | #87–#92 |
| Safe Mode | Restauration de l’environnement utilisateur prioritaire ; roue de secours seulement sans configuration préexistante ; N0 avec backoff ; N2 commence par un TTY et ne propose un compositeur nu que s’il peut être relancé. | #97–#105 |
| Plan B | end-4 minimale est réservée à Hyprland ; ailleurs, une configuration Quickshell minimale Islansia figée sert de secours. Le watchdog ne suppose plus deux PID lorsque QML et runtime partagent le même processus. | #5, #101 |
| Plugins | pleamar conserve sa frontière Luau, sans promettre des budgets inexistants ; Quickshell utilise des plugins QML/JS **de confiance**, sans sandbox équivalente. Mods = code de confiance dans les deux chemins. | #40, #109, #110, #130 |
| Confidentialité | `Super+B` exclut chemins personnels et titres musicaux ; médias/paroles masqués au verrouillage ; aucun mot de passe stocké ; opérations privilégiées via Polkit avec confirmation, journalisation et rollback si possible. | #40, #83–#86, #103 |
| Dépendances | `Cartridges` corrigé et état de maintenance indiqué ; cas AUR/NixOS/Fedora datés ou contextualisés ; mesures « 81 Mo / 175 ms » limitées au benchmark amont. | #116, #119–#126, #133, #134 |
| Produit | Le launcher unifié reste le chemin pour les applications Distrobox ; Rofi/Wofi ne sont que des fallbacks. La CI ne repose pas uniquement sur une appréciation visuelle de l’IA. | §3, §7.2, §16 |
| Paramètres natifs | Catalogue KDE basé sur les KCM `v6.8.2` ; denial couvre toutes les pages de l’app native, valeurs par défaut et Glass ; pleamar-wm couvre centre de contrôle et fichiers de configuration. Islansia ne duplique pas les autorités natives. | §15.10–15.13, #158–169, #180 |
| Nouvelles routes | Les paramètres Islansia sont marqués comme spécification proposée ; bulle collée/détachée, marges, sorties, safe-area, animations et confidentialité ont des bornes et des comportements dégradés. | §15.14, #136–153 |
| Arbitrages | Chaque alternative possède avantages, défauts et risques ; les limitations et anti-choix sont explicites. Les inspirations ne deviennent ni dépendances ni forks automatiques. | §17–19, #154–180 |
| Plan IA | Étapes avec portes de sortie, preuves, fault injection, sécurité, seconde passe et définition de terminé ; seul le bloc moteur diffère. | §20 |

## 4. Comparaison pleamar ↔ Quickshell

### Blocs fonctionnels conservés

- Identité, inspirations et objectifs.
- Installation, lancement, détection des conflits et désinstallation.
- Color Engine Rust, domaines rapide/lent et tokens.
- Dock, panels, widgets, launcher unifié et galerie de thèmes.
- Modes du lecteur, paroles LRCLIB, cache et cache d’échec avec TTL.
- Générations atomiques, health check, rollback et restauration.
- Compositeurs principaux, `CompositorAdapter` et détection des capacités.
- Paramètres, accessibilité, confidentialité, Polkit et interdiction des installations communautaires silencieuses.
- Catalogues KDE/denial/pleamar-wm, schéma de réglages Islansia, alternatives, limitations, anti-choix et inspirations.
- Plan IA commun, à l’exception du bloc qui décrit réellement le moteur et son secours.

Les sections **§1, §3, §5 et §7.2** sont textuellement identiques. Les autres différences ont été relues et correspondent aux adaptations ci-dessous ou à une mention explicite du chemin principal/plan B dans le registre.

### Différences intentionnelles

| Fonction | pleamar | Plan B Quickshell |
| --- | --- | --- |
| Shell et widgets | `.plm` + logique Luau | QML + JavaScript |
| Paramètres | Application Rust/iced séparée | Application QML/JavaScript séparée |
| Forme et animations | SDF, springs natifs, WGSL | `Shape`, `SpringAnimation`, shaders QML |
| Services média/audio/notifications | Services natifs pleamar | Services Quickshell, avec pont Rust si nécessaire |
| Verrouillage | `kind: lock` pleamar | `WlSessionLock` si le protocole est disponible |
| Miniatures | Service `thumbnails` pleamar | Modules/adapters Quickshell de capture |
| Plugins | VM/frontière Luau, permissions encore grossières | Code QML/JS de confiance, sans sandbox équivalente |
| Secours sans configuration préexistante | marea-plm figée | end-4 minimale sur Hyprland ; configuration Quickshell minimale ailleurs |
| Registre moteur | Risques pleamar actifs ; Quickshell conservé comme checklist du plan B | Risques Quickshell/Qt actifs ; pleamar conservé comme checklist du chemin principal |

**Conclusion comparative :** aucune divergence fonctionnelle accidentelle n’a été trouvée lors de la seconde passe. Les différences de sécurité et de rendu sont volontairement documentées plutôt que masquées.

## 5. Sources encore manquantes ou affirmations non confirmées

Ces entrées restent dans le registre pour traçabilité. **Elles ne doivent pas être traitées comme des bugs éliminés ni comme des faits vérifiés.**

| # | Point à sourcer ou à reproduire | Action requise |
| ---: | --- | --- |
| 4 | Correctif officiel des binds multi-modificateurs annoncé pour 0.57 non retrouvé. | Contrôler une release officielle et tester le pin réel. |
| 7 | Ralentissement universel des springs sous charge CPU. | Profiler une scène et ne parler que du cas mesuré. |
| 48 | Mort du watcher SNI déduite du seul log `NoReply`. | Obtenir un rapport reproductible et l’état D-Bus associé. |
| 54 | Race systématique de `hyprland.start`. | Corriger d’abord le dispatcher ; mesurer la readiness avant d’ajouter un retry. |
| 60 | Artefacts XWayland/fullscreen présentés comme universels. | Conserver le contexte matériel/compositeur de chaque rapport. |
| 66 | Crash PipeWire au-dessus de 80 % de volume. | Ne rien appliquer automatiquement sans rapport et version reproductibles. |
| 75 | Incompatibilité générale de `qt6ct` avec QML. | Identifier le platformtheme/plugin et la configuration fautifs. |
| 77 | Mismatch HarfBuzz/fontconfig dans la forme originale. | Fournir versions, logs et scénario de mise à jour partielle. |
| 91 | Différence précise de `panels()` entre Plasma 5 et 6. | Détecter l’API disponible et tester sur les versions cibles. |
| 96 | Seuil unique « drivers NVIDIA <535 ». | Décrire les capacités par driver, protocole et compositeur. |
| 119 | Cas COPR/NEVR inchangé/F44/Qt 6.11. | Retrouver la source primaire avant de le citer comme fait. |
| 124 | Bugs iced de centrage et de `dlopen libwayland`. | Fournir issues, versions iced/winit et reproduction. |

## 6. Anomalies du document original conservées explicitement

- **#9 et #76** : absents ; aucun bug ne leur a été attribué rétroactivement.
- **#101** : aucune description de bug ; seule la stratégie de secours est conservée.
- **#30/#92** : doublon de suivi KDE conservé pour ne pas renuméroter l’historique, mais signalé comme tel.
- **Section 12 absente** : la numérotation d’origine est conservée plutôt que de déplacer toutes les références.
- Les mentions visuelles **« image 2 », « image 5 » et « image 6 »** ne sont pas vérifiables sans les images correspondantes.

## 7. Points à revérifier avant implémentation ou release

- **#113 — hypredging :** choisir un couple compatible avec le Hyprland réellement épinglé, ou laisser la fonction désactivée.
- **#116 — tacit :** revérifier dépôt et licence avant toute réutilisation de code.
- **#119/#120 — Fedora/COPR :** dater la disponibilité et les conflits au moment de l’installation ; ne pas figer une recommandation COPR permanente.
- **#133 — Cartridges :** tenir compte de l’absence de maintenance active et de la branche `rewrite` incomplète.
- **NyarchAssistant :** « mode swarm de Kimi » et « Kimi K2.6 » restent à confirmer dans le projet ; ils ne sont pas des capacités présumées.
- **pleamar-wm :** fixer version/commit et vérifier les protocoles effectivement exposés.
- **denial :** ne pas annoncer l’île externe complète tant que layer-shell est absent ; épingler le commit et résoudre la différence de schéma 10/28 à partir du code réellement utilisé.
- **KDE :** inventorier les KCM de la machine cible ; ne pas présenter le catalogue 6.8.2 comme identique sur toute distribution, et ne jamais appliquer le layout d’un Global Theme par défaut.
- **Paramètres Islansia :** les options de §15.14 sont une spécification proposée ; elles doivent être implémentées et testées avant d’être annoncées comme disponibles.
- **Cas downstream :** ne pas transformer les rapports Omarchy, end-4, skwd-wall ou NyarchAssistant en comportements universels de Quickshell, Hyprland ou QML.

## 8. Contrôle des liens et limites de la vérification

- Après cette extension, le document pleamar contient **330 occurrences de liens**, le plan B **329**, couvrant **238 URLs distinctes**. Les nombres précédents étaient respectivement 184, 183 et 118.
- Lors du contrôle automatisé, **77 URLs ont répondu HTTP 200**. La page IPC Hyprland, qui avait répondu 404 lors de cette passe, a été rouverte indépendamment et son contenu a été confirmé.
- **Trois réponses 403 et une 418** correspondent à des restrictions d’accès automatisé ; elles ne prouvent pas que les sources sont absentes.
- **36 requêtes ont expiré ou échoué au niveau réseau/DNS** ; leur résultat est donc **inconclusif**, pas une preuve de lien mort. Plusieurs de ces sources avaient déjà été consultées pendant la recherche documentaire.
- Sur les **124 URLs nouvellement ajoutées**, **75 ont répondu HTTP 200** lors du dernier contrôle ; **49 ont expiré au niveau réseau**, sans réponse 4xx constatée dans cette passe. Les sources KDE avaient par ailleurs été lues via les arbres et fichiers des tags `v6.8.2`, et denial/pleamar-wm via les fichiers amont téléchargés.
- Un statut HTTP 200 ne valide pas à lui seul l’interprétation technique. C’est pourquoi les statuts « partiellement confirmé », « non confirmé » et « prévention » sont conservés entrée par entrée.

## 9. Priorités restantes

1. **P0 — compatibilité :** verrouiller les versions/commits, le couple Qt/Quickshell, les capacités Wayland et le triplet hypredging avant toute release.
2. **P0 — récupération :** tester réellement N0/N1/N2, la restauration KDE et les deux types de secours Quickshell sur leurs cibles respectives.
3. **P0 — sécurité :** tester le masquage au verrouillage, le filtrage `Super+B`, Polkit et l’absence d’installation communautaire sans confirmation.
4. **P1 — preuves :** reproduire ou retirer les 12 affirmations non confirmées lorsque des sources primaires deviennent disponibles.
5. **P1 — références :** joindre les images 2/5/6 et revérifier licences, Fedora/COPR et dépendances optionnelles à la date d’intégration.

Cette révision réduit les incohérences et rend les limites explicites ; elle ne prétend pas qu’un risque non reproduit ou une source inaccessible a été vérifié de manière absolue.

## 10. Couverture de la demande d’extension

| Demande | Emplacement et résultat |
| --- | --- |
| Alternatives avec avantages/défauts | §17 des deux architectures : 22 sujets, choix de référence, alternatives, coûts et IDs de risques. |
| Toutes les limitations du projet | §18.1 : 25 limites techniques, amont, matériel, sécurité, performance, accessibilité et validation. |
| Choix pires à éviter | §18.2 : 20 anti-choix avec raison et route correcte. |
| Projets d’inspiration | §19 : références moteur, shell, dynamic island, Rust/iced, KDE, thème, notifications, launcher, presse-papiers et rollback ; aucune installation automatique. |
| Bugs des routes retenues/alternatives | §13.17 : #136–#180, statuts et sources. |
| Tous les paramètres KDE/denial/pleamar-wm | §15.11–15.13 : pages et contrôles versionnés, éléments dynamiques et pages conditionnelles explicités. |
| Paramètres Islansia logiques | §15.14 : bulle collée/détachée, bord, marges, dimensions, sorties, recul, animations, dock, panels, widgets, sécurité et secours. |
| Plan pour IA dans les deux architectures | §20 : règles, artefacts, 17 étapes, bloc moteur, tests, arrêts et définition de terminé. |

## 11. Résultat de la seconde validation structurelle

| Contrôle | pleamar | Plan B Quickshell |
| --- | ---: | ---: |
| Lignes | 1443 | 1444 |
| Entrées de registre | 180 IDs uniques, #1–#180 | 180 IDs uniques, #1–#180 |
| Tables Markdown | 44, colonnes cohérentes | 44, colonnes cohérentes |
| Blocs de code | 14 délimiteurs, équilibrés | 14 délimiteurs, équilibrés |
| Occurrences de liens | 330 | 329 |
| Sections ajoutées communes | Identiques pour §13.17, §15.10–15.14 et §17–19 | Identiques pour §13.17, §15.10–15.14 et §17–19 |

La différence de ligne et de liens s’explique par le bloc moteur §20.4 et les adaptations existantes. Aucun placeholder de génération ne subsiste. Cette validation prouve la cohérence documentaire et structurelle ; elle ne remplace pas les tests de l’implémentation sur les quatre compositeurs.
