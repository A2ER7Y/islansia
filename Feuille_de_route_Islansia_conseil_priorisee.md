# Feuille de route Islansia — conseil priorisé

**Source unique :** `PROJECT_CONTEXT.md`, section « 🏛️ Avis et Idées du Conseil des 10 IA » (lignes 500–1731 dans le fichier lu). Aucun constat externe ni estimation technique nouvelle n’est ajouté. Les formulations ci-dessous condensent les recommandations et failles rapportées par le conseil; les éléments spéculatifs de la source sont signalés comme à vérifier.

## Règle de priorité appliquée

1. **Priorité absolue :** les 15 actions du tableau « Meilleures idées » du Master, dans son ordre exact. Les précisions de « Idées à retenir » sont intégrées aux actions correspondantes sans créer de classement par modèle.
2. **Puis :** les idées IA non déjà couvertes par ces actions, les dix modèles étant traités à égalité. Les groupes convergents sont rangés d’abord par nombre de modèles distincts qui les ont explicitement soulevés, puis par urgence (**bloquant > important > finition**). Le nombre est un compte de modèles, pas un vote ni une mesure de gravité.
3. **Enfin :** les idées restantes, uniques après consolidation, par urgence. Une idée couverte par le Master n’est pas répétée comme tâche : elle est marquée « doublon — voir Phase 1 ».

**Échelle d’urgence éditoriale :** *bloquant* = récupération/sécurité/intégrité ou défaillance de chaîne de production que les avis décrivent comme critique/P0; *important* = fonction spécifiée absente ou fiabilité/intégration; *finition* = hygiène, ergonomie ou amélioration secondaire. Cette échelle ne remplace pas un statut du projet et ne constitue pas une priorité par IA.

## Phase 1 — actions du Master (priorité absolue, ordre imposé)

Les titres et l’ordre suivent le tableau « 2. Tableau des meilleures idées » du récapitulatif. Chaque action résume le livrable explicitement préconisé dans la source.

1. **Rendre N1 transactionnel (cascade de secours).** Injecter l’adaptateur réel, restaurer l’état natif, lancer le shell de récupération et sonder sa readiness; revenir à l’ancien pointeur si l’essai échoue. Rendre N1 réellement appelable au lieu de conclure sur un test isolé. **Livrable :** route N1 de bout en bout, vérifiée, avec rollback en cas d’échec. *(Master, « Meilleures idées » §4.1; « Idées à retenir » n°2.)*
2. **Unifier le watchdog sur un seul superviseur.** Déléguer `watchdog_loop` Bash à la CLI Rust / `Supervisor`; y assurer horloge monotone, contrôle de readiness après relance et arrêt explicite. **Livrable :** une autorité de supervision, sans deux machines N0/N1/N2 divergentes. *(§4.1 Watchdog; « Idées à retenir » n°1.)*
3. **Câbler Super+B et les modules testés mais non raccordés.** Remplacer l’alias `debug-report → detect` par `privacy::DebugReport` et son markdown filtré. Dans l’effort de raccordement, traiter les modules morts cités par le Master (`media.rs`, `lyrics.rs`, `DebugReport`) : les brancher aux chemins de production prévus ou les étiqueter explicitement comme non câblés dans la matrice. **Livrable :** commande de rapport réellement reliée au rapport filtré, et statut d’intégration honnête des modules. *(§4.1 Super+B; « Idées à retenir » n°3.)*
4. **Relier la configuration à l’île en hot-reload.** Ajouter le watcher de `config.json` dans `island.luau`, selon le motif éprouvé de `colors.json`; projeter les réglages et notamment `motion.reduced`, opacités et spectre sur les facts consommés. **Livrable :** changement de réglage visible sans redémarrage, avec mapping explicite. *(§4.3 Hot-reload; « Idées à retenir » n°4.)*
5. **Fiabiliser le Color Engine CAVA.** Ajouter heartbeat et publication d’un payload « silence » à la mort du pont, ainsi que le test de parité OKLCH CAVA↔core plutôt qu’une fusion imposée. **Livrable :** perte de CAVA détectée, état silencieux publié, parité de conversion testée. *(§5 Color Engine; « Idées à retenir » n°5.)*
6. **Sortir le fichier des couleurs du disque persistant.** Utiliser tmpfs ou canal mémoire pour `colors.json`, conformément à la recommandation de sortie du domaine rapide du stockage persistant. **Livrable :** transport sans écritures rapides sur le disque persistant (le Master cite tmpfs ou mémoire). *(§15.2 / #144.)*
7. **Durcir le store de générations.** Corriger la racine unique, utiliser `flock`, rendre le payload immuable, vérifier l’inventaire disque exact contre le manifeste et permettre au rollback de chercher une génération antérieure valide sans dépendre de la validité de l’active. **Livrable :** transactions de génération protégées et rollback robuste aux corruptions. *(§4.2 Générations; « Idées à retenir » n°8.)*
8. **Faire de la matrice de support une porte de release exécutable.** Tant qu’une cible native n’a pas passé la validation, classer `Specified` en `implemented_unvalidated`; faire dépendre les déclarations de support de preuves exécutables. **Livrable :** garde de release fondée sur une preuve par cible/capacité. *(§20.3 / §20.7 Matrice; « Idées à retenir » n°7.)*
9. **Passer la confidentialité à l’allowlist.** Accepter uniquement des champs déclarés et refiltrer dans `to_markdown()` à l’export. **Livrable :** rapport autorisé par liste blanche, refiltrage systématique et tests de fuite associés. *(§13.7 / #177; « Idées à retenir » n°9.)*
10. **Compléter la CI sur les angles morts.** Intégrer `islansia-cava` au gate (clippy/fmt/tests), valider `dock-maquette.plm` et ajouter les deux harnais cités. **Livrable :** couverture CI du code et scènes jusque-là exclus. *(§16 CI.)*
11. **Signer les écarts visuels dans VALIDATION.md.** Y consigner TipSpectrum tous modes et l’absence de pointes SDF comme écarts signés, selon la proposition du Master. **Livrable :** écarts explicitement documentés plutôt que présentés comme conformes. *(§6.3 / écarts visuels.)*
12. **Appliquer l’hygiène Luau immédiate.** Mettre `pcall` autour des `sys.call` et retirer les logs `island dbg`. **Livrable :** appels protégés contre les erreurs signalées et absence des traces debug nommées dans la proposition. *(Robustesse Luau.)*
13. **Remplacer le timer fixe du mode Appel par les signaux KDE Connect réels.** Utiliser les signaux d’appel décroché/raccroché plutôt qu’une minuterie fixe de quatre minutes. **Livrable :** entrée et fin de mode appel commandées par l’état/signal réel. *(Mode Appel §6.4.)*
14. **Purger et réconcilier `PROJECT_CONTEXT.md`.** Retirer les résidus de fiction cités par le Master et réconcilier les compteurs contradictoires (12/14 settings; 205/216 tests). **Livrable :** contexte d’autorité cohérent avec le projet décrit. *(PROJECT_CONTEXT.)*
15. **Séquençer le dock après la capacité `workspaces`.** Ne pas entreprendre le dock avant la capacité workspaces de l’adaptateur, puisque son placement en dépend. **Livrable :** dépendance d’implémentation respectée; capacité workspaces établie avant l’écriture du dock. *(Séquençage dock.)*

## Phase 2 — idées IA convergentes non déjà couvertes par le Master

Tri : nombre de modèles distincts, puis urgence. Les tâches explicitement prises en charge en Phase 1 (supervision, N1/KDE, hot-reload, rapport, confidentialité, CI, CAVA silence/parité et énergie disque, documentation, etc.) n’y sont pas reprises comme nouvelles tâches.

| Idée consolidée | IA l’ayant explicitement soulevée | Recoupements | Urgence | Exécution / livrable |
|---|---|---:|---|---|
| **CAVA : fiabiliser chemins temporaires et instances concurrentes** (noms uniques par PID, répertoire privé, verrouillage/cleanup) | GLM 5.3; Kimi K3; Claude Fable 5.1; Claude Opus 5; GPT-6 Astra | 5 | **Bloquant** pour l’intégrité du pont lorsqu’il y a plusieurs instances | Éliminer les noms fixes de config et fichier temporaire, créer de manière exclusive dans un espace privé, nettoyer tous les chemins de sortie et empêcher les doubles writers. Distinct de la sortie de `colors.json` du disque persistant en Phase 1. |
| **Vérifier l’API réelle KWin pour les workspaces et durcir le parsing D-Bus** | GLM 5.3 Flash; GLM 5.3; Kimi K3; Claude Fable 5.1; GPT-6 Astra | 5 | **Important** | Introspecter l’API sur KWin réel; utiliser les propriétés/méthodes confirmées et éviter l’association par index ou le découpage fragile de chaînes; test de noms contenant `', '`. L’implémentation de restauration des panneaux en Phase 1 n’équivaut pas à cette validation de l’API workspaces. |
| **CAVA : corriger le contrat de `start_bridge()`**, dont le buffer rendu ne serait pas le buffer alimenté par le thread | Kimi K3; Claude Opus 5; GPT-6 Astra | 3 | **Bloquant** pour les consommateurs de cette API | Faire retourner/partager le même `ColorBuffer` (ou retirer l’API morte); test de contrat qui lit une valeur écrite par le thread. Le Master traite le pont CAVA, mais ne cite pas ce bug de buffer. |
| **CAVA : publier l’énergie indépendante des couleurs gardées en luminance**, afin que le silence puisse donner `energy_avg=0` et éteindre le glow | Claude Fable 5.1; Claude Opus 5; GPT-6 Astra | 3 | **Important** | Calculer/transmettre l’énergie avant le plancher de luminance; consommer ce champ plutôt que déduire l’énergie des hex. Le Master traite heartbeat/silence après mort, pas la distinction énergie/couleur. |
| **CAVA : vérifier et corriger les bandes/zones du parcours serpent** | GLM 5.3 Flash; Claude Fable 5.1; Kimi K3 | 3 | **Important** | Donner des tranches distinctes aux zones conformément au parcours spécifié; ajouter test d’asymétrie/rampe et validation visuelle. Le Master couvre CI et le transport, pas cette correction fonctionnelle précise. |
| **Stabiliser l’extrapolation et les ré-ancrages MPRIS** (positions erronées, pause sur position figée, longueur qui varie, reprise après suspend) | GLM 5.3; DeepSeek V4 Flash; Claude Opus 5 | 3 | **Important** | Ajouter des gardes contre positions aberrantes, figer la barre sur l’extrapolation au passage en pause, ne pas réinitialiser au seul changement de longueur sans nouvelle piste, et invalider/réaligner après reprise. Ajouter des scénarios au harnais. |
| **Isoler l’état par sortie en multi-écran**, au lieu du store de facts partagé | Claude Fable 5.1; Claude Opus 5; GPT-6 Astra | 3 | **Important** | Évaluer une instance par sortie avec facts/PID isolés; valider hotplug et indépendance de panne par sortie. |
| **Ne pas annoncer une vérification de version non effectuée dans `doctor`** | GLM 5.3; Claude Fable 5.1; Kimi K3 | 3 | **Important** | Comparer effectivement la version Pleamar à `versions.lock`, ou modifier la sortie pour qu’elle n’affirme pas que la vérification a eu lieu. Distinct du nettoyage des compteurs et résidus de contexte en Phase 1. |
| **Démarrer et arrêter `islansia-cava` depuis le chemin officiel `launch`** | GLM 5.3; Claude Opus 5 | 2 | **Important** | Lancer le pont comme enfant supervisé du lanceur normal et le nettoyer au `stop`; vérifier le Color Engine depuis ce chemin, pas seulement depuis le script de session manuelle. Non inclus comme tel dans les 15 actions du Master. |

### Renvois — idées IA déjà couvertes par la Phase 1 (pas de nouvelle tâche)

Ces recoupements sont explicitement renvoyés aux actions prioritaires du Master afin de ne pas dupliquer les items dans le tableau de Phase 2. Les modèles cités ci-dessous sont ceux qui proposent ou réitèrent clairement l’idée correspondante dans leur sous-section; le compte n’affecte pas la priorité Master.

| Idée IA en doublon / renvoi | Modèles qui l’ont formulée | Action Master |
|---|---|---:|
| N1 réel/transactionnel, adaptateur réel, rollback après échec et résultat de récupération | GPT-5.6 Sol; GPT-5.6 Luna; Kimi K3; Claude Fable 5.1; GPT-6 Astra | 1 |
| Supervision unifiée, suppression du watchdog Bash parallèle, readiness et arrêt propre | GPT-6 Astra; Gemini 3.8 Flash; Claude Fable 5.1; GPT-5.6 Luna; GLM 5.3 | 2 |
| `debug-report` branché sur `DebugReport` et modules morts branchés ou étiquetés | GLM 5.3 Flash; Claude Fable 5.1; Kimi K3; Claude Opus 5; GPT-6 Astra | 3 |
| Watcher de configuration et raccordement Settings→île (`motion.reduced`, opacité, spectre) | DeepSeek V4 Flash; Gemini 3.8 Flash; Kimi K3; GPT-5.6 Luna; GPT-5.6 Sol; Claude Fable 5.1; GPT-6 Astra | 4 |
| Heartbeat CAVA, mode silence à la mort, relance bornée et test de parité OKLCH | GLM 5.3 Flash; GLM 5.3; Claude Fable 5.1; Kimi K3; GPT-6 Astra | 5 |
| Sortie du transport CAVA du disque persistant / domaine rapide sans écritures persistantes | Claude Opus 5; GPT-6 Astra | 6 |
| Durcissement du store de générations (racine, verrou, manifeste, immutabilité, rollback) | GPT-5.6 Sol; GPT-6 Astra; Claude Fable 5.1; GPT-5.6 Luna | 7 |
| Matrice de support comme porte de release avec preuves natives | GPT-5.6 Sol; Kimi K3; GPT-5.6 Luna; Claude Opus 5; GPT-6 Astra; Claude Fable 5.1 | 8 |
| Rapport confidentialité à allowlist et refiltrage à l’export | GPT-5.6 Sol; GPT-6 Astra; GPT-5.6 Luna; Claude Opus 5 | 9 |
| Intégrer CAVA, maquette dock et harnais/scripts omis au gate CI | Claude Opus 5; Kimi K3; GPT-5.6 Sol; GPT-6 Astra; GLM 5.3 Flash; Claude Fable 5.1 | 10 |
| Inscrire les écarts visuels TipSpectrum/pointes SDF dans VALIDATION | Claude Opus 5; GPT-5.6 Sol; GLM 5.3 Flash | 11 |
| Protéger les `sys.call` par `pcall` et supprimer les logs `dbg` | DeepSeek V4 Flash; Claude Fable 5.1; Gemini 3.8 Flash; Kimi K3 | 12 |
| Remplacer le timer fixe du mode Appel par l’état/signal KDE Connect réel | Gemini 3.8 Flash; Claude Opus 5 | 13 |
| Purger les résidus fictionnels et réconcilier les compteurs de PROJECT_CONTEXT | Claude Opus 5; Claude Fable 5.1; GPT-6 Astra | 14 |
| Attendre la capacité workspaces avant d’écrire le dock | Gemini 3.8 Flash | 15 |


## Phase 3 — idées IA uniques restantes, classées par urgence

Sont regroupées ici les recommandations restantes qui n’ont pas été reprises dans les actions du Master ni agrégées dans un groupe convergent ci-dessus. Les éléments présentés par le Master comme déjà couverts sont renvoyés à la Phase 1 plutôt que réintroduits.

### Bloquant

1. **Mesurer le format brut CAVA avant de corriger son décodage 16 bits.** Claude Opus 5 signale que le décodage en `i16` pourrait interpréter une hauteur non signée comme signée, et recommande une mesure sur signal connu, puis un test réécrit selon le résultat. **Livrable :** mesure documentée et tests qui distinguent les interprétations; ne pas traiter l’hypothèse comme fait avant la mesure.
2. **Corriger la précondition de `seek_to` : `CanSeek` et identité `TrackId`.** Kimi K3 recommande d’appliquer les gardes #146 de `media.rs` ou leur équivalent Lua afin de refuser une recherche si la piste a changé ou ne peut pas être seekée. **Livrable :** validation avant l’appel de recherche et test piste changée/non seekable.
3. **Doublon / renvoi :** N1 réellement transactionnel, avec lancement/readiness après rollback — voir Phase 1 n°1. Le cas de génération active corrompue est détaillé en Phase 3 n°4.
4. **Défendre l’inventaire préexistant contre TOCTOU et revalider avant lancement.** GPT-5.6 Luna recommande un instantané transactionnel du contexte et une comparaison lors du lancement; Claude Opus 5/Kimi K3 signalent la course check-then-write sur `PreexistingRecord`. **Livrable :** création exclusive et refus de lancement si l’environnement n’est plus celui confirmé.
5. **Vérifier le propriétaire de `org.freedesktop.Notifications` avant de prendre le nom.** Claude Opus 5 recommande une vérification sur le bus concerné, un comportement dégradé explicite si un tiers détient le nom, et la vérification de sa restitution à l’arrêt. **Livrable :** test libre/nous/tiers et arrêt propre.

### Important

6. **Regrouper l’état d’instance dans un manifeste privé `RuntimeInstance`.** GPT-5.6 Luna propose PID, instant de démarrage, binaire, scène, socket, environnement minimal, génération et sortie, avec permissions `0600`. **Livrable :** manifeste consommable par arrêt, diagnostic et récupération.
7. **Ajouter des tests d’injection de pannes bout-en-bout.** GPT-5.6 Luna recommande les scénarios processus tué, sockets disparu/périmé, scène sans composition, config tronquée, permissions, disque plein, suspend/reprise et perte CAVA. **Livrable :** scénarios isolés et résultats explicites; ne remplace pas les portes CI de Phase 1.
8. **Tester le `settings_btn` comme cible réellement interactive.** DeepSeek V4 Flash signale que la déclaration `box` peut ne pas être une zone cliquable; vérifier le runtime et convertir en `zone box` si nécessaire, avec injection de clic au harnais. **Livrable :** test d’interaction réel, pas seulement `--say`.
9. **Unifier la source de vérité du span de titre.** DeepSeek V4 Flash recommande que scène ou Luau calcule le span, et que l’autre lise un fact unique. **Livrable :** une source canonique et test de non-désynchronisation.
10. **Lire initialement `state/colors.json` au démarrage.** DeepSeek V4 Flash propose une lecture immédiate après le watcher afin d’éviter l’état initial nul jusqu’au premier changement. **Livrable :** couleurs initialisées au lancement, test sans écriture nouvelle.
11. **Vérifier le redémarrage du moniteur KDE Connect et l’étanchéité de ses événements.** Claude Fable 5.1 signale l’absence de relance de `gdbus monitor` si le service démarre/redémarre après l’île; Claude Opus 5 relève l’exposition inutile des lignes complètes de signaux. **Livrable :** reprise bornée du moniteur et transmission d’un événement minimisé, sans identité de contact. Le changement de minuterie vers les signaux réels reste Phase 1 n°13.
12. **Doublon / renvoi :** brancher ou marquer explicitement les modules `media.rs`/`lyrics.rs` — voir Phase 1 n°3; la garde `CanSeek`/`TrackId` est Phase 3 n°2.
13. **Valider le type de `motion.reduced` et son comportement effectif.** Claude Fable 5.1 et DeepSeek V4 Flash signalent l’ambiguïté booléen/nombre; tester le type réellement livré et que l’option gèle bien le défilement. **Doublon de câblage :** le pont de configuration est Phase 1 n°4; cette ligne précise son test de type.
14. **Faire respecter des bornes cohérentes par la configuration et les migrations.** Claude Fable 5.1 relève le champ miniature accepté à une seule valeur et un cast qui peut transformer une version de schéma trop grande en v0; GPT-6 Astra signale aussi la version mal typée traitée comme v0 et des seuils trop permissifs. **Livrable :** champs réellement réglables ou retirés, rejet explicite des versions invalides/futures, tests de bornes. Le mapping des réglages consommés reste Phase 1 n°4.
15. **Réconcilier les valeurs par défaut de config, schéma et code.** Claude Opus 5 relève trois sources de valeurs par défaut indépendantes. **Livrable :** générer/valider les valeurs depuis une autorité unique ou ajouter une vérification qui échoue en cas de divergence.
16. **Résoudre l’ambiguïté de portée et de statut de chaque réglage.** GPT-5.6 Luna recommande que chaque réglage précise portée, redémarrage requis et dégradation; Claude Fable 5.1 demande de retirer les réglages sans consommateur. **Livrable :** métadonnées et choix explicite « câblé / restart-required / retiré ». Le hot-reload général est Phase 1 n°4.
17. **Ajouter une lecture de l’état d’appel KDE Connect bidirectionnelle si les signaux disponibles ne ferment pas le cycle.** Gemini 3.8 Flash propose un sondage périodique de garde; le Master demande d’abord les signaux réels (Phase 1 n°13). **Livrable :** fermer le mode Appel sur état réel plutôt qu’une minuterie, avec le sondage comme garde si nécessaire.
18. **Doublon / renvoi :** restauration KDE native, vérifiée en session réelle — voir Phase 1 n°1 et les preuves de la porte de release (n°8).

### Finition

19. **Arrêter le timer de titre quand le titre n’est pas rendu.** Claude Fable 5.1 signale un timer de 60 Hz persistant même hors mode lecteur/compact. **Livrable :** démarrer/annuler selon visibilité, avec assertion de cycle de vie. Distinct de la protection `pcall`/retrait des logs en Phase 1 n°12.
20. **Documenter/tester les permissions et le format de sortie de `gdbus monitor`.** DeepSeek V4 Flash signale un risque de permission `run: "gdbus monitor"` et un parsing dépendant du format/flux. **Livrable :** test sur runtime réel et permission conforme au mode d’appel retenu.
21. **Clarifier les limites des adaptations Pleamar 0.4.31 et éviter de transformer un contournement en garantie.** DeepSeek V4 Flash mentionne le risque structurel des comportements mesurés sur cette version. **Renvoi partiel :** versions et preuves natives doivent être visibles dans les portes de release Master Phase 1 n°8; conserver le reste comme limite documentée.
22. **Vérifier le calcul des dimensions de miniature plutôt que de présenter une valeur fixe comme réglage.** Claude Fable 5.1 indique que `thumbnail_width/height` n’acceptent que 320×180; GPT-5.6 Luna relève que les capacités dock/fenêtres manquent en amont. **Livrable :** supprimer le réglage ou l’assumer comme constante tant que les miniatures n’existent pas. Renvoi lié à la gestion des champs sans consommateur ci-dessus.

## Comment exécuter

1. **Garder l’ordre Phase 1**, sans laisser le tri de Phase 2 le renverser. Commencer par la récupération réelle N1 et l’autorité de supervision; faire dépendre les conclusions de readiness et de rollback de résultats de processus, pas seulement de tests mockés.
2. **Valider sur session KDE réelle les opérations natives** avant de considérer la restauration ou les workspaces comme disponibles. Le fichier indique explicitement que les mocks/bancs actuels ne prouvent pas ces capacités.
3. **Fermer le chemin CAVA de production** : intégrité/concurrence et contrat de buffer, énergie distincte des couleurs, zones, état silence/heartbeat, puis lancement/arrêt par le chemin utilisateur; déplacer le transport rapide hors stockage persistant conformément au Master.
4. **Relier les interfaces de bout en bout** : config Settings → projection runtime → facts scène; rapport Super+B → filtrage allowlist; lecteur → gardes MPRIS/seek. Tester les scénarios de changement d’état, pas uniquement la compilation.
5. **N’ouvrir le dock qu’après `workspaces`**, comme l’exige l’action Master n°15. Faire des portes CI/matrice Master n°8 et n°10 les critères de validation des étapes précédentes.
6. **Enfin, traiter les finitions et écarts uniques**, sans les présenter comme des fonctions existantes. À chaque livraison, conserver la distinction « implémenté », « testé isolément » et « validé sur cible native » mentionnée par le conseil.

## Comptage et traçabilité de l’extraction

- **Actions Master prioritaires : 15**, reprises dans leur ordre de tableau.
- **Idées IA convergentes non déjà couvertes par ces actions : 8 groupes**, allant de 2 à 6 modèles par groupe. La Phase 2 indique les modèles et le nombre pour chaque groupe.
- **Phase 3 : 22 points listés**, dont 3 sont explicitement des renvois/doublons vers la Phase 1 ou une entrée précédente; les autres sont des actions distinctes ou des compléments non couverts par le Master. Les idées apparentées ont été regroupées, sans compter deux fois une même recommandation comme tâche.
- **Modèles examinés : 10/10** — GLM 5.3 Flash, GLM 5.3, DeepSeek V4 Flash, Gemini 3.8 Flash, Claude Fable 5.1, Kimi K3, GPT-5.6 Luna, Claude Opus 5, GPT-5.6 Sol, GPT-6 Astra.
- **Extraction :** les avis, failles et propositions ont servi à établir et tracer les actions; les notes de raisonnement et auto-évaluations qui ne décrivent aucune action n’ont pas été recopiées comme tâches. Les hypothèses de modèle sont signalées comme telles et ne sont pas converties en faits établis.
- **Vérification de hiérarchie :** aucune recommandation d’un modèle n’est classée au-dessus ou en-dessous d’une autre à raison de son auteur; les actions Master précèdent toutes les idées IA, dans l’ordre du Master.


---

## Annexe — extraction intégrale de la section source

Pour assurer la traçabilité exhaustive demandée, la section de conseil du fichier source est reproduite ci-dessous sans omission ni réécriture. Elle comprend les notes de raisonnement, constats/failles, propositions et auto-évaluations de chaque modèle, puis le récapitulatif du Master. Le texte brut source n’est pas une liste de tâches supplémentaire : la feuille de route priorisée est dans les Phases 1 à 3.

## 🏛️ Avis et Idées du Conseil des 10 IA

> Conseil des 10 IA exécuté le 2026-11-13 03:24 en **mode aveugle** : chaque modèle a travaillé en isolation stricte (documents de référence + arborescence fournis, fichiers du dépôt lus à la demande via `DEMANDE_FICHIER`), **sans jamais voir ce que les autres IA écrivaient** ; seul le Master a lu l'ensemble des réponses à la fin. Documents passés : `PROJECT_CONTEXT.md`, `docs/spec/audit.md`, `docs/spec/architecture-pleamar.md` (autorité ex-« Architecture Islansia — pleamar vérifié.md »). Rapport brut complet : `/home/a2er7y/.hermes/cache/scratch/conseil-IA-audit-islansia-v2.md`.

> Réponses re-collectées en passes successives (incidents amont documentés : contenu visible vide — raisonnement interne consommant le budget `max_tokens` —, filtres `content_filter` fournisseurs, puis troncatures) : `anthropic/claude-fable-5.1`, `anthropic/claude-opus-5`, `openai/gpt-5.6-sol`, `openai/gpt-6-astra`, `z-ai/glm-5.3-flash`, `z-ai/glm-5.3`, `kimi/kimi-k3`. Seules les réponses complètes (auto-note incluse) ont été retenues.

### 🏷️ GLM 5.3 Flash (`z-ai/glm-5.3-flash`)

#### 🏷️ Identité
Z.ai GLM 5.3 Flash — `z-ai/glm-5.3-flash`

#### 🧠 Pensée / raisonnement

**Contraintes identifiées.** L'audit demande trois choses difficilement compatibles : juger la cohérence spec (202 Ko) ↔ audit 180 risques ↔ état réel, vérifier le code sans tout lire (90 fichiers, ~3 Mo), et proposer sans jamais transformer une hypothèse en fait (§20.1 r.1/r.4). J'ai donc arbitré : lire en priorité les fichiers où la spec fixe des obligations *vérifiables dans le code* (sécurité §4, confidentialité §13.7/§20.1 r.8, Color Engine §5, CI §16), en laissant de côté `island.plm` (52 Ko, déjà abondamment documenté passe par passe dans PROJECT_CONTEXT) et l'app iced.

**Ce que la lecture révèle comme signature du projet.** Le socle Rust est d'une qualité rare pour un projet de cette maturité : `generation.rs` refuse les symlinks et les chemins traversants *et* teste chaque refus ; `supervisor.rs` distingue PID réutilisé via `/proc/PID/stat` champ 22 ; `privacy.rs` structure le rapport pour que les données sensibles n'y entrent jamais (plutôt que de les filtrer après coup) ; `validate_artifacts.py` vérifie que chaque risque lié pointe vers un test *réellement présent dans la source* (recherche regex du nom de fonction). C'est l'implémentation littérale de §20.1 r.4 (« ne jamais déclarer corrigé sans test »). Le `ci.yml` construit même pleamar au commit épinglé de `versions.lock` — rare.

**Compromis que je dois arbitrager dans mon jugement.** D'un côté le cahier des charges §3/§7/§8/§9 décrit un produit complet (installateur, dock 5 sections, widgets-fichiers, plugins/mods, paroles LRCLIB) ; de l'autre le code livre (a) un socle sécurité quasi complet mais non câblé à l'utilisateur (`install/update/plugins/mods` refusés dans islansia.sh, donc `GenerationStore` est inatteignable), et (b) une île `island.plm/luau` monolithique très polie mais qui viole l'architecture §8/§9 (widgets codés en dur, pas de slots plugins). PROJECT_CONTEXT assume ces écarts — sauf un : les **pointes diagonales** de §6.1 (forme SDF continue bulle+pointes vers les bords) n'existent pas (trapèze 28 %), et cet écart visuel majeur n'est pas listé dans les « Écarts documentés » de VALIDATION.md, qui n'cite que WGSL/TipSpectrum/OKLCH-shader.

**Pistes écartées et pourquoi.** Accuser l'opacité 94 % vs 50/80 comme bug : PROJECT_CONTEXT se contredit entre l'historique 2026-11-08 et la passe 15 qui marque « [x] codé » — sans `island.plm` je ne tranche pas, je le signale comme incohérence documentaire. Demander la suppression de la duplication OKLCH (`islansia-cava` réimplémente `color.rs`) : la crate est volontairement hors workspace/compilée en stable, la duplication est un choix — la bonne demande est un test de parité croisée, pas une fusion. Critiquer le `parse_string_list` de kwin.rs comme fragile : oui, mais il est testé et le domaine est borné ; je le garde comme faille mineure argumentée.

**Verdict de cohérence qui se dégage.** Les trois documents sont *anormalement* alignés sur le socle : mitigation #146 → `validate_seek` avec TrackId ; #41 → `resume_from_suspend` ; #34/#147 → `FailureCache` + `RetryPolicy` avec `Retry-After` ; #105 → LRU borné ; #177 → `DebugReport` sans champs média ; #176 → `ThemeDefinition` qui refuse un champ `command`. Là où le projet pèche, c'est sur les *bouts de chaîne* : le rapport filtré existe en Rust mais `islansia.sh debug-report` appelle `cli detect` ; le watchdog bash contient du code mort après un `exec` ; le pont CAVA écrit sur disque à 10 Hz en silence, contredit l'esprit de #144/§15.2, et meurt silencieusement avec CAVA (mitigation #2 non implémentée).

#### 🔎 Avis franc

**Points forts réels.** (1) La discipline de preuve est exemplaire : chaque bug corrigé a son test, chaque artefact est validé par un script qui refuse les fausses déclarations (180 risques, matrice 16 lignes, `release_claim` tous faux). (2) Le modèle de sécurité du socle est correct et testé : refus des symlinks/traversals dans les générations, inventaire préexistant écrit *une seule fois* (le réécrire perdrait le jeton de restauration — subtil et juste), roue figée marea refusée si l'état est `Unknown` et non seulement `Present`. (3) L'honnêteté de PROJECT_CONTEXT est réelle : les limites sont dites (« NON testé », « Limites honnêtes », clic droit réel jamais rejoué). (4) Le CI construit l'amont épinglé au commit — la chaîne de confiance est fermée.

**Points faibles réels.** (1) **Le produit n'est pas encore un produit** : les commandes §3 (`install/update/plugins/mods/uninstall`) refusent toutes ; les générations atomiques — le cœur du contrat §4.2 — existent en bibliothèque mais n'ont aucun chemin utilisateur. (2) **Le filet KDE central manque** : `kwin.rs` renvoie `Unsupported` typé pour `config_suspend_restore` — si l'île masque les panneaux Plasma et crashe, l'utilisateur peut rester sans barre (#87-91). C'est assumé (P1 du contexte) mais c'est LA dette critique. (3) **L'île contredit l'architecture d'extensibilité** qu'elle est censée illustrer : §8 « 1 widget = 1 fichier », §9 plugins/mods — tout est codé en dur dans un `island.plm` de 52 Ko et un Luau de 20 Ko. (4) **PROJECT_CONTEXT.md est en train de pourrir** : 281 Ko, des fiches « REMPLACÉ le… » empilées, et au moins une contradiction vive (opacité coal 94 % dans l'historique vs « opacité 50/80 codée » passe 15). (5) Le pont CAVA est le maillon faible technique : écriture disque 10 Hz permanente même en silence, mort silencieuse avec CAVA, duplication non testée du pipeline OKLCH, et 4 zones de la spec §5 de facto identiques deux à deux.

**Ce qui est surestimé.** La spec §6.1 vend « une seule forme continue SDF, pointes diagonales vers les bords, morphing goutte de mercure » — le réel est un trapèze statique à coins Bézier. Rien de honteux pour une V1, mais cet écart n'est pas dans la liste officielle des écarts, ce qui est exactement le type d'omission que §20.1 r.4 interdit. **Ce qui est sous-estimé** : la qualité du sous-système confidentialité (`privacy.rs` + redaction + lock_visibility + clipboard_decision) — c'est la partie la plus fidèle à la spec de tout le dépôt.

#### 🐛 Failles observées

- **Code mort dans le watchdog bash** : `islansia.sh`, `watchdog_loop` — `safe_mode || true` appelle une fonction qui termine par `exec "$executable" safe-mode` : si l'exec réussit, le processus bash est *remplacé* et ne revient jamais ; les lignes `level=N2`, le message « N1 épuisé, passage en N2 » et `return 1` sont inaccessibles (et si l'exec échoue, `fail` sort en 2). Le `|| true` ne protège rien. Le comportement final reste correct (la CLI gère N1→N2) mais le code ment sur son flux.
- **`debug-report` n'est pas le rapport Super+B** : `islansia.sh` ligne `debug-report) cli detect ;;` — or `privacy.rs::DebugReport::to_markdown()` (rapport filtré, chemins/secrets/titres redacted, testé) n'est exposé nulle part. La spec §3 (`debug-report`) et §4.1 (Super+B « vie privée filtrée ») ne sont pas câblées bout-en-bout ; #177 est couvert en bibliothèque mais pas en surface.
- **Écriture disque à 10 Hz même en silence** : `crates/islansia-cava/src/main.rs` — `write_atomic` est appelé toutes les 100 ms dès que CAVA émet des trames, sans comparaison du payload précédent ; en silence le JSON identique est réécrit en continu. Contredit l'esprit du risque #144 et de §15.2 (domaine rapide « 0 écriture disque ») — 10 Hz ≠ 60 Hz, mais c'est une écriture permanente tant que CAVA tourne.
- **Mort silencieuse du pont avec CAVA** : même fichier, `for line in reader.lines()` puis `child.wait()` → si CAVA meurt (déconnexion PipeWire, risque #2), le pont se termine avec code 0, sans heartbeat, sans relance bornée, sans passage en mode silence — la mitigation documentée de #2 (« Heartbeat CAVA dans le pont ; relance bornée ; mode silence si absent ») n'est pas implémentée.
- **Duplication non testée du pipeline OKLCH** : `energy_to_hex_oklch` dans islansia-cava réimplémente `islansia-core::color::token_from_energy` (mêmes constantes copiées à la main) ; aucun test de parité croisée entre les deux implémentations — une divergence future passera inaperçue.
- **Les 4 zones du Color Engine sont de facto 2** : `bands_to_colors` calcule `top_left = top_right = avg(bands[1..=3])` et `bot_left = bot_right = avg(bands[11..=15])`, avec `left = avg(bands[5..=9])` vs `right = avg(bands[6..=10])` (chevauchement 6..9) — le parcours « serpent » §5 (16 zones distinctes) est réduit à des couleurs quasi uniformes. Écart fonctionnel vs spec non documenté.
- **Restauration des panneaux Plasma absente** : `crates/islansia-core/src/kwin.rs` — `suspend_native_surfaces`/`restore_native_surfaces` renvoient `Unsupported("config_suspend_restore")` ; §4.1 (« en cas de crash il doit toujours les restaurer », #87-91) n'est pas satisfait sur la cible « pleinement spécifiée » KDE. Assumé dans PROJECT_CONTEXT (axe P1) mais c'est la faille n°1 du cahier des charges.
- **Appariement par index dans kwin.rs** : `parse_workspaces` associe `virtualDesktops` (objectpaths) et `desktopNames` par index de tableau — l'ordre relatif des deux propriétés D-Bus n'est pas contractuellement garanti ; et `parse_string_list` (split sur `"', '"`) casserait sur un nom de bureau contenant cette séquence.
- **CI plus étroite que le banc** : `.github/workflows/ci.yml` — `shellcheck islansia.sh scripts/session_jetable.sh` seulement (session-manuelle.sh, test_moteur_titre.sh, test_zones_clic.sh exclus) ; `--check` limité à island+safe-mode (dock-maquette.plm absent) ; aucun test de `islansia-cava` (crate hors workspace). Écarts déjà listés P2 dans PROJECT_CONTEXT et **confirmés par lecture** du yml.
- **Écart visuel majeur non documenté** : spec §6.1 « pointes diagonales vers les bords de l'écran, une seule forme continue SDF, morphing » vs réel « trapèze 2 path, 28 % de largeur » — absent de la liste « Écarts documentés à l'architecture » de PROJECT_CONTEXT/VALIDATION.md.
- **`call_ended` écrase le choix de l'utilisateur** : `shell/island.luau` — à la fin d'un appel (minuteur 4 min ou missedCall), `fact.mode = call_last_mode or 0` restaure le mode d'*avant l'appel*, perdant tout changement de mode fait par l'utilisateur pendant l'appel.
- **Contradiction interne de PROJECT_CONTEXT sur l'opacité** : l'historique 2026-11-08 et la fiche Key Files décrivent `coal` à 94 %, tandis que la passe 15 marque « [x] Opacité 50/80 + glass — codé » (spec §6.1 : 50/80). L'une des deux fiches est périmée et non marquée comme telle — violation de la règle de session « ajouter sans dupliquer ».
- **Générations inatteignables** : `islansia.sh` refuse `install|update|plugins|mods|uninstall` — `GenerationStore` (stage/activate/rollback, testé) n'a aucun chemin utilisateur ; §4.2 et §3 sont donc spécifiés, implémentés en bibliothèque, mais morts pour l'utilisateur final.

#### 💡 Propositions

1. **Câbler le rapport Super+B réel** — Sert : §3 `debug-report`, §4.1, #177. Ajouter une sous-commande CLI `debug-report` qui construit `DebugReport::new(versions, capabilities, logs, home)` et imprime le markdown filtré ; remplacer `debug-report) cli detect ;;` par cet appel. Réalisable telle quelle (tout existe, testé). Coût : une journée, zéro risque, ferme la chaîne confidentialité bout-en-bout.
2. **Garde-fous du pont CAVA** — Sert : #2, #144, §15.2. Dans `islansia-cava/src/main.rs` : (a) mémoïser le dernier payload sérialisé et sauter `write_atomic` si identique (silence = zéro écriture) ; (b) à la mort de CAVA, relancer avec backoff borné (réutiliser la logique `RecoveryMachine` de supervisor.rs comme inspiration) et écrire un payload « silence » avant de quitter. Coût : ~80 lignes + 3 tests, améliore usure disque et robustesse.
3. **Test de parité OKLCH croisé** — Sert : §20.5 (unitaires), maintenance. Générer 32 vecteurs d'énergie dans un fichier partagé (ou test commun), vérifier que `energy_to_hex_oklch` (cava) et `token_from_energy`→hex (core) produisent les mêmes `#rrggbb` ; échouer si divergence. Coût : une demi-journée, fige les deux copies.
4. **Restauration des panneaux KDE par `evaluateScript`** — Sert : §4.1, #87-91, axe P1 du contexte. Étendre `kwin.rs` (le canal `DbusRunner` existe) : snapshot `panels()` avant masquage, réconciliation **par sortie** (jamais par index, #167), validation de l'état après restauration, incapacité typée si l'API manque. À tester sur session KDE réelle (banc jetable couvre la géométrie, pas le rendu). Coût : moyen (1-2 semaines), dépend d'une session Plasma réelle — mais c'est le filet de sécurité de la cible principale.
5. **Réparer le watchdog bash** — Sert : §4.1 cascade. Remplacer `safe_mode || true` par un appel non-exec (`"$executable" safe-mode || true`) qui laisse le bash gérer `level=N2`/`return 1`, ou supprimer le code mort et documenter que la CLI possède la cascade. Ajouter un test shellcheck-compatible du flux. Coût : 15 minutes.
6. **Compléter la CI sur les angles morts** — Sert : §16 CI/CD, P2 du contexte. Dans `ci.yml` : job `cargo +stable test` sur `crates/islansia-cava`, `--check shell/dock-maquette.plm` dans `scenes-pleamar`, shellcheck des 3 scripts manquants. Coût : ~20 lignes de yml, élimine les angles morts confirmés.
7. **Documenter l'écart « pointes diagonales »** — Sert : §20.1 r.4 (ne rien promettre sans preuve). Ajouter une entrée dans « Écarts documentés à l'architecture » (PROJECT_CONTEXT + docs/VALIDATION.md) : forme §6.1 non implémentée (trapèze sans pointes, pas de morphing SDF), avec la décision V1 assumée. Coût : nul, rétablit l'honnêteté documentaire.
8. **Exposer `islansia.sh update` sur GenerationStore** — Sert : §3, §4.2. Sous-commande CLI `update` : `stage(shell/)` → health check (`pleamar --check` sur le payload + `--say hello`) → `activate` → rollback auto en cas d'échec. Le pipeline existe intégralement et est testé ; il ne manque que le câblage et le health check réel. Coût : moyen ; c'est ce qui transformerait le socle en produit.
9. **Fiabiliser l'appariement des bureaux KWin** — Sert : #8 (jamais d'index comme identifiants), robustesse. Dans `kwin.rs`, dériver le nom du bureau de l'objectpath ou requérir une propriété structurée unique ; ajouter un test avec un nom contenant `', '`. Coût : faible.
10. **Assainir PROJECT_CONTEXT.md** — Sert : la règle de session du projet lui-même. Réécrire en place les fiches périmées (opacité 94 % → marquer « REMPLACÉ passe 15 : 50/80 » après vérification dans island.plm), trancher la contradiction, et viser une condensat< des historiques passes 9-14 en une table. Coût : nul en code, évite que le prochain agent (humain ou IA) code contre une fiche fausse.

#### 📊 Auto-évaluation /10

- **Respect du cahier des charges : 8/10** — Trois tours de lecture ciblés sur le socle critique (superviseur, générations, safe-mode, confidentialité, pont CAVA, CI, lanceur) avec failles vérifiées fichier:ligne ; `island.plm` et l'app iced non inspectés directement, ce qui limite la vérification de l'opacité et de la géométrie à la documentation croisée.
- **Faisabilité technique : 9/10** — Toutes les propositions s'appuient sur du code existant et testé (DebugReport, GenerationStore, RecoveryMachine, DbusRunner) ; seule la restauration KDE (P4) exige une session réelle et un effort de une à deux semaines, assumé comme tel.
- **Originalité / synergie : 8/10** — Apport distinctif : relier les « bouts de chaîne » manquants (rapport filtré écrit mais non exposé, générations testées mais inatteignables, code mort du watchdog) que ni PROJECT_CONTEXT ni l'audit ne listent comme tels, et nommer l'écart visuel §6.1 jamais documenté ; les axes P0-P3 du contexte sont confirmés par lecture indépendante plutôt que dupliqués.

### 🏷️ GLM 5.3 (`z-ai/glm-5.3`)

Je dois maintenant rédiger mon rapport final en tant que Z.ai GLM 5.3, membre du conseil d'IA, en français, en respectant exactement la structure imposée.

Analysons ce que j'ai vu :

**Documents fournis :**
1. PROJECT_CONTEXT.md (très détaillé) — l'état réel du projet
2. docs/spec/audit.md — l'audit des 180 risques
3. docs/spec/architecture-pleamar.md — la spec de référence (202 Ko, fournie en grande partie)

**Fichiers inspectés :**
- Cargo.toml (workspace) — members core+cli, exclude settings+cava, rust-version 1.63 (mais PROJECT_CONTEXT dit Rust 1.65...)
- crates/islansia-core/src/lib.rs — module defs + forbid(unsafe_code)
- islansia.sh — le script principal (launch/stop/status/safe-mode/watchdog)
- versions.lock — pins
- config/default.json — schéma v1 de config
- crates/islansia-core/src/supervisor.rs — machine de récupération N0/N1/N2, backoff, ChildProcesses/SingleProcess
- crates/islansia-core/src/kwin.rs — adaptateur KWin (workspaces seulement, suspend/restore = Unsupported)
- shell/island.luau — logique de scène (couleurs, titre, progression, notifications, mode appel, paramètres)
- crates/islansia-cava/src/main.rs — pont CAVA→Color Engine

**Points clés à noter pour l'analyse :**

1. **Incohérence Rust version** : Cargo.toml workspace dit `rust-version = "1.63"`, mais versions.lock dit `minimum_core = "1.63"` et `minimum_settings = "1.65"`, `ci_toolchain = "1.65.0"`. PROJECT_CONTEXT.md dit "Rust 1.65". Hmm, en fait c'est cohérent : core = 1.63, settings = 1.65. Mais le toolchain file... je n'ai pas vu rust-toolchain.toml. Pas une faille majeure.

2. **Cahier des charges vs réalité** : La spec (architecture-pleamar.md) décrit un énorme produit : installateur interactif Bedrock Linux, dynamic island, dock 5 sections, launcher unifié, panels latéraux avec widgets (NyarchAssistant, temps d'écran, Pokémon, Todo), Color Engine avec 16 zones écran, paroles LRCLIB, règles de skip, thèmes, profils de performance, safe mode complet N0-N1-N2 avec roue figée marea-plm, etc.

   Le code réel : un launcher Wayland avec 3 crates + 1 crate cava, une scène d'île (island.plm/luau), une scène safe-mode, une maquette de dock, l'app Paramètres iced 5 pages. Pas d'installateur (islansia.sh refuse install/update/plugins/mods/uninstall explicitement — bonne honnêteté), pas de dock fonctionnel, pas de launcher, pas de paroles LRCLIB implémentées (lyrics.rs existe dans core mais je ne l'ai pas lu), pas de règles de skip, pas de widgets, pas de Color Engine multi-zones écran (seulement 4 zones de l'île + 16 bandes), pas de panels latéraux.

   PROJECT_CONTEXT.md est honnête là-dessus : "NOT an MMO voxel game — that's the spec" et "Main focus is launcher/shell infra".

3. **Failles concrètes repérées dans le code que j'ai lu :**

   a. **islansia.sh `watchdog_loop`** : le `now_ms` est capturé AVANT le lancement de pleamar, puis le crash est enregistré avec ce `now_ms` — c'est-à-dire l'heure du DÉBUT du cycle, pas l'heure du crash. Si pleamar tourne 20 secondes avant de crasher, le timestamp du crash est faussé de 20 s en arrière. La fenêtre de 30 s est donc faussée : trois crashs espacés de ~29 s réels peuvent paraître comme >30 s ou l'inverse. Bug réel : `crash_ts+=("$now_ms")` utilise le now_ms du début de l'itération. En fait regardons : `now_ms=$(now_ms)` en début de boucle, puis pleamar tourne (potentiellement longtemps), puis `crash_ts+=("$now_ms")`. Oui, le timestamp du crash est l'heure de début du cycle. Si pleamar tourne 25 s puis crash, le crash est daté 25 s trop tôt. Trois crashs espacés de 25 s chacun (75 s réels) seraient datés à t0, t0, t0+... hmm non : chaque itération relit now_ms en début de boucle. Donc crash 1 daté à T1 (début du cycle 1), crash 2 daté à T2 = T1 + durée_cycle1 + backoff... En fait ça sous-estime systématiquement l'âge des crashs → la fenêtre de 30 s peut garder des crashs plus vieux que 30 s. L'effet : passage à N1 potentiellement trop tardif (des crashs espacés de 35 s réels peuvent être comptés dans la fenêtre si chaque cycle dure... non attends. Si le timestamp est antérieur au crash réel, alors now - ts > âge réel, donc les crashs sont EXPULSÉS trop tôt de la fenêtre → N1 atteint trop tard. Correction mineure mais réelle : il faut relire now_ms après le wait.

   b. **islansia.sh `watchdog_loop`** : `rm -f -- "$PID_FILE"` après le wait — mais si un autre lanceur (launch_shell) a démarré entre-temps et écrit son propre PID... Non, launch_watchdog vérifie au départ. Mais pendant que le watchdog tourne, `launch` refusera ("déjà lancé"). OK. Par contre : le watchdog écrit le PID_FILE puis `mv -f` avec `2>/dev/null || true` — si le mv échoue, silencieux. Mineur.

   c. **islansia.sh watchdog vs supervisor.rs duplication** : il existe DEUX implémentations de la même machine N0/N1/N2 : le bash (watchdog_loop) et le Rust (RecoveryMachine/Supervisor). Elles ne partagent aucun code. Le bash utilise bc pour la division, le Rust a ses propres backoffs (250 * 2^n min 4 → max 4000 ms ; le bash : 250 * 2^n min 5 → max 5000 ms). Incohérence de constante : `WATCHDOG_MAX_BACKOFF_MS=5000` en bash vs `min(5_000)` en Rust — cohérent à 5000. Mais l'exposant : bash `exponent = restart_count > 5 ? 5 : restart_count` → max 250*32=8000 > 5000 donc cap 5000. Rust : `restart_count.min(4)` → 250*16=4000. Donc backoff max différent : 4000 ms (Rust) vs 5000 ms (bash). Incohérence mineure mais réelle entre deux implémentations dupliquées de la même spec. Et surtout : la duplication elle-même est une dette — deux sources de vérité pour la cascade de secours, contraire à l'esprit §20.1 r.10 (une seule autorité).

   d. **watchdog bash : N1 → appelle safe_mode → level=N2 immédiatement** : dans watchdog_loop, dès que 3 crashs sont atteints, il fait `safe_mode || true; level=N2; return 1`. C'est-à-dire que N1 (lancement de la roue de secours / restauration) est exécuté UNE fois via la CLI safe-mode, et quoi qu'il arrive on passe à N2. La spec §4.1 dit que N1 est un état de repli fonctionnel (l'utilisateur garde un environnement), et N2 seulement si "tout le graphique est mort". Ici, N1 est réduit à un appel unique puis abandon immédiat. En fait c'est cohérent avec "la roue figée reste interdite tant que le vide n'est pas confirmé" — mais le watchdog ne vérifie pas si safe_mode a réussi ; il passe à N2 sans condition. La cascade "on ne monte d'un étage que si le précédent a échoué" n'est pas respectée : on monte TOUJOURS après un seul essai N1, sans vérifier si N1 a réussi. Le supervisor.rs Rust, lui, a `fallback_failed()` explicite — le bash n'a pas d'équivalent. Faille de spec.

   e. **kwin.rs : suspend_native_surfaces/restore = Unsupported** — c'est le constat déjà documenté dans PROJECT_CONTEXT (P1 "Restaurer les panneaux KDE"). Le filet KDE §4.1 n'existe pas. C'est LA faille majeure vs le cahier des charges : sur la cible principale KDE, si l'île remplace les panneaux et crash, l'utilisateur peut rester sans barre. Le code retourne honnêtement Unsupported (pas de faux succès — bien), mais la fonctionnalité spec §4.1/#87-92 est absente.

   f. **kwin.rs parse_string_list** : parsing ad hoc de la sortie gdbus avec `split("', '")` — si un nom de bureau contient `', '` littéralement (ex: "Desktop 1', 'Desktop 2" comme nom d'un seul bureau), le parsing casse. Cas edge rare mais réel. Aussi `trim_start_matches("objectpath '")` puis `trim_start_matches('\'')` — un item comme `[objectpath '/a', 'b']` mixte... Le mock ne teste que des cas propres. Risque faible mais parsing fragile de sortie d'outil CLI plutôt que d'utiliser un binding D-Bus typé. La spec §14.11 dit "Parsing sockets bash → crate hyprland | Typé, sûr" — ici on retombe dans du parsing texte de gdbus, précisément le pattern que la spec veut éviter (risque #64 analogique : "parsing texte ad hoc"). C'est documenté comme choix (gdbus subprocess dans PROJECT_CONTEXT), mais ça reste un écart d'esprit avec "zéro parsing".

   g. **kwin.rs focus_workspace** : passe l'id D-Bus tel quel en argument CLI — l'id est validé (pas de \n, ≤256 chars) mais un id contenant des quotes/guillemets pourrait poser problème au parsing de gdbus ? gdbus prend les args en argv direct (pas de shell), donc pas d'injection shell. Mais la validation n'interdit pas les espaces ou quotes qui pourraient casser le parsing D-Bus côté gdbus (gdbus parse les arguments comme des valeurs GVariant). Un id avec des caractères bizarres → erreur gdbus propre. Acceptable.

   h. **island.luau : `on("fact:media.length")` publie `fact.media_progress = 0`** — dans le handler `on("fact:media.length", function(len) ... fact.media_progress = 0 end)`. Si le lecteur republie length pendant la lecture (Firefox le fait — documenté passe 13 "un lecteur qui renvoie ses métadonnées"), la barre de progression SAUTE à 0 à chaque republication de length ! Attendons : `on("fact:media.length")` se déclenche à chaque changement de la valeur ? Les events fact:X se déclenchent sur changement de valeur. Si Firefox renvoie les mêmes métadonnées, media.length ne change pas de valeur → pas d'event. Mais si length est republié identique, pas d'event. OK. Mais si un lecteur publie length avec de légères variations (certains lecteurs ajustent la durée estimée en cours de lecture — cas documenté : "media.length est publié par ce lecteur (4971 s)" et la passe 14 note "media_progress resté à 0 avec le lecteur réel du jour (longueur non publiée)"). Le reset à 0 sur changement de length est intentionnel (nouvelle piste), mais un lecteur qui affine la durée en cours de lecture ferait resetter la barre. Risque #12/MPRIS réel. Faille potentielle : il faudrait vérifier un changement de trackId plutôt que de length. Le code ne lit pas trackid (media.player ? pas de trackid exposé dans les champs listés : playing, title, artist, album, length, position, rate, can_seek, art, player, players — pas de trackid). Donc la détection de "nouvelle piste" repose sur title/length. `on("fact:media.title")` a la déduplication (last_title), mais pas length. Une variation de length sans changement de titre → barre reset à 0. Faille réelle, faible probabilité mais documentable.

   i. **island.luau : `on("fact:media.position")` reanchor inconditionnel** — "Toute valeur reçue est une vérité ponctuelle". Mais MPRIS Position est notoirement peu fiable (risque #11 : Spotify Position=0 historique). Si un lecteur envoie des positions erronées (ex: 0 sporadique), l'ancre saute à 0 et la barre recule. La spec dit "extrapolation bornée + recalage" et le risque #11 mitigation : "Extrapolation bornée + recalage". Ici il n'y a PAS de borne : toute position reçue est acceptée telle quelle. Un lecteur buggé qui envoie Position=0 en boucle ferait trembler la barre. Écart avec la mitigation #11. Faille réelle : reanchor sans sanity check (ex: ignorer |nouvelle - extrapolée| > 2×rate si pas de seek signalé... mais pas de signal Seeked exposé non plus). Au minimum un garde "si playing et |pos - extrapolé| < 1s → ignorer le petit step arrière" serait plus robuste. À noter : la passe 14/15 a mesuré que media.position est figé entre signaux, donc le reanchor arrive surtout sur vrais signaux. Mais risque #11 reste non mitigé dans le code.

   j. **island.luau : progression après suspend** — risque #41 : "Une extrapolation MPRIS fondée sur l'horloge doit être invalidée après suspend/reprise". Le code utilise os.clock() et reanchor sur media.position. Après un suspend, os.clock() (monotonic) inclut-il le temps de veille ? En général CLOCK_MONOTONIC n'inclut PAS le temps de suspend sur Linux (CLOCK_BOOTTIME oui). Si os.clock() = monotonic, après réveil l'extrapolation aura avancé de moins que le temps réel... mais anchor_pos lui est resté figé, donc la barre est en retard par rapport au lecteur → le prochain signal MPRIS réaligne. Si os.clock() = boottime ou realtime, la barre aura avancé de toute la durée de veille → barre fausse jusqu'au prochain signal. La spec demande un "resync forcé au signal de réveil système" — aucun code n'écoute un signal de réveil dans island.luau. Mitigation #41 absente. Faille de spec (le contexte ne mentionne pas non plus de test de veille).

   k. **island.luau : mode appel — minuterie 4 min** : `call_timer = after(240000, call_ended)` — 240000 ms = 240 s = 4 min. OK cohérent avec "minuterie 4 min" documenté. Mais si l'appel sonne puis l'utilisateur décroche (pas de signal D-Bus), l'île reste en mode appel 4 min puis revient — documenté comme repli honnête. OK. Par contre `call_missed` → `call_ended` remet `fact.mode = call_last_mode` — mais si l'utilisateur avait changé de mode pendant l'appel, on écrase son choix. Mineur. Aussi : `call_ringing()` relit `fact.mode` dans call_last_mode seulement si `not fact.call_ringing` — si un deuxième callReceived arrive, call_last_mode n'est pas écrasé. Bien pensé.

   l. **island.luau : `spawn("gdbus", ...)` au chargement de la scène** — le spawn est tenté à chaque chargement de la logique. Si kdeconnect est absent → message une fois. Mais chaque hot-reload relance un gdbus monitor → processus potentiellement accumulés si le spawn précédent n'est pas tué au reload ? La découverte passe 15 dit que les changements de services exigent un restart complet. Le spawn gdbus monitor reste-t-il vivant après la mort du Luau ? spawn avec callbacks — au rechargement de la logique, l'ancien processus gdbus est-il tué par pleamar ? Non documenté. Risque d'accumulation de processus gdbus monitor orphelins à chaque reload. Pas prouvé, mais le pattern "orphan islansia-cava ×4" constaté dans PROJECT_CONTEXT (état système passe 15 : 4 islansia-cava orphelins) montre que ce genre d'accumulation arrive DÉJÀ dans ce projet. Faille systémique : les processus annexes spawnés par la logique ne sont pas nettoyés de façon fiable (prouvé pour cava, probable pour gdbus).

   m. **islansia-cava main.rs : `write_atomic` temp file fixe** — `.colors.json.tmp` dans le même dossier : si DEUX islansia-cava tournent avec le même output (cas constaté : doublons d'île + 4 cava orphelins), ils se marchent dessus sur le même tmp → corruption possible (un écrit son tmp, l'autre rename le sien par-dessus... en fait rename atomique donc dernier gagnant, mais deux writers → couleurs qui alternent). Le contexte documente cava_bridge.rs (core) qui utilise un nom unique par PID+compteur — mais islansia-cava (le binaire standalone) utilise un tmp FIXE. Incohérence entre les deux implémentations : cava_bridge.rs a appris la leçon (nom unique anti-flaky), islansia-cava main.rs ne l'a pas appliquée. Faille réelle de duplication/divergence : deux ponts CAVA existent (cava_bridge.rs dans core ET islansia-cava crate) — double source de vérité encore une fois.

   n. **islansia-cava : pas de heartbeat/suivi de default sink** — la spec §14.8 : "Le pont Rust détecte la mort de CAVA (heartbeat, risque #2), suit le default sink (#18)". Le main.rs : si CAVA meurt, la boucle for se termine, le process exit 0, et le fichier colors.json reste figé à sa dernière valeur → l'île garde les dernières couleurs pour toujours (pas de mode silence automatique). Personne ne détecte la mort du pont. session-manuelle.sh le lance en arrière-plan sans supervision. Risque #2 mitigation absente. Faille de spec : ni heartbeat ni relance bornée ni mode silence sur mort du pont. Le .luau pourrait détecter la péremption (mtime qui n'avance plus) mais ne le fait pas.

   o. **islansia-cava : config CAVA écrite à un chemin fixe /tmp/islansia-cava/cava.conf** — collision multi-utilisateurs/multi-instances (deux instances → même fichier config, écrasement mutuel ; /tmp est world-readable pour le contenu mais c'est une config sans secret — OK sécurité, mais collision réelle si deux utilisateurs ou deux instances). Mineur.

   p. **islansia-cava : `bands_to_colors`** — top_left et top_right utilisent les MÊMES bandes (1..=3), bot_left/bot_right idem (11..=15) : les 4 zones sont en fait 2 couleurs distinctes (haut = bas-gauche identiques deux à deux), left/right diffèrent légèrement (5..=9 vs 6..=10). La spec §5 prévoit 16 zones écran avec parcours périphérique — l'implémentation réduit à ~3 couleurs effectives. Écart documenté (l'île n'occupe qu'une petite zone écran), mais le JSON prétend 4 zones distinctes. Honnêteté du format : acceptable pour l'île seule, mais le champ "zones" de la spec n'est pas implémenté. Écart spec assumé mais pas listé dans VALIDATION (peut-être ; je n'ai pas lu VALIDATION en entier).

   q. **Cargo.toml : `rust-version = "1.63"` vs versions.lock `ci_toolchain = "1.65.0"`** et PROJECT_CONTEXT "Rust 1.65". Le workspace claim MSRV 1.63 mais les tests passent en 1.65. Si quelqu'un build avec 1.63, des deps peuvent exiger plus. Pas vérifiable directement. Mineur.

   r. **islansia.sh : `check_no_shell_conflict` inclut "pleamar" dans la liste des shells en conflit** — mais l'île Islansia EST un pleamar. Quand islansia.sh launch vérifie les conflits, il pgrep "pleamar" — l'instance enregistrée a déjà été vérifiée avant (read_record → instance_alive → fail "déjà lancé"). Donc au moment de check_no_shell_conflict, aucun pleamar Islansia enregistré ne tourne. MAIS : la vérification se fait AVANT le lancement du nôtre, donc si un pleamar d'AUTRE origine tourne (ex: marea, une sonde oubliée, le banc), le lancement est refusé. C'est le comportement voulu (risque #26/conflit de nom de scène). OK. Par contre `pgrep -x pleamar` attrape aussi les sondes de test de l'utilisateur sous /tmp — refus de lancement tant qu'une sonde vit. C'est conservateur, documenté (leçons des passes : tuer par PID). Acceptable.

   s. **islansia.sh : `wait_ready` utilise `pleamar --say "$SCENE_NAME" hello describe`** — SCENE_NAME = "island". Deux instances avec le même stem se volent le socket (documenté) — mais ici on contrôle l'unicité via check_no_shell_conflict. OK. Par contre : le pattern `panel [1-9][0-9]*×[1-9][0-9]*` — le × est un caractère multi-octets UTF-8 dans une regex bash =~ — bash gère l'UTF-8 dans les patterns si la locale est UTF-8. En locale C, `×` ne matchera pas → wait_ready échouerait toujours → not_ready systématique ! Le script ne force pas LC_ALL. Si l'environnement a une locale C/POSIX (systemd service, cron), le readiness check casse. Faille potentielle d'environnement : dépendance à la locale non forcée. Hmm, en fait bash =~ avec des chaînes littérales : le pattern est comparé octet par octet si la chaîne testée contient les mêmes octets UTF-8 — en locale C, la comparaison d'octets fonctionne quand même pour une sous-chaîne littérale (pas de classe de caractères impliquée autour). `*" pid $pid "*` est un glob, pas regex. Le `$answer =~ $pattern` : pattern contient `[1-9][0-9]*×[1-9][0-9]*` — les classes sont ASCII, le × est littéral multi-octets. En locale C, bash compare les octets : la sous-chaîne "960×44" en UTF-8 contient les octets c3 97 pour ×. Le pattern littéral × dans le script est aussi c3 97 (si le fichier est UTF-8). Le matching d'octets devrait fonctionner. Risque faible, mais la dépendance à l'encodage du fichier vs l'encodage de sortie de pleamar mérite d'être notée comme fragilité (si pleamar sort un × différent ou un x ASCII selon la version). Très mineur, je peux le mentionner en passant ou pas.

   t. **supervisor.rs : `reconcile_pair` tue le survivant même si la paire est SingleProcess** — pour SingleProcess, is_running(Scene) et is_running(Runtime) renvoient la même chose ; si le process tourne, scene=true runtime=true → Healthy. S'il est mort, les deux false → on_crash. Cohérent. Mais `if scene { terminate scene }` : pour ChildProcesses, si le runtime est mort mais la scène vit (cas impossible si la scène est enfant du runtime ? dans pleamar, scène et runtime sont un seul process — SingleProcess). Pour ChildProcesses générique, tuer la scène si le runtime est mort : OK. Bien testé.

   u. **supervisor.rs `stop_child`** : SIGTERM puis boucle 10 ms, deadline grace, puis SIGKILL. `child.kill()` sur un process déjà zombie → kill sur zombie réussit (signal au zombie est no-op OK) puis wait. OK. `try_wait` Err → kill+wait : si try_wait échoue (ex: ECHILD), le kill échouera aussi probablement. Edge acceptable.

   v. **supervisor.rs : pas de gestion des signaux de l'enfant (exit status vs signal)** — last_exit capture le statut ; SingleProcess::last_exit testé. OK.

   w. **Le cahier des charges §4.1 : "watchdog micro-daemon permanent, seul processus toujours actif"** — réalité : watchdog opt-in via ISLANSIA_WATCHDOG=1, et c'est une boucle bash dans le process de lancement, pas un daemon permanent systemd. Le contexte le documente ("watchdog_loop opt-in"). Écart spec : pas de daemon permanent, pas de service systemd. Le spec §15.5 parle de services systemd dans l'app Paramètres — rien de tout cela n'existe. Écart majeur mais documenté.

   x. **§4.1 restauration "au stop/uninstall"** : islansia.sh stop termine pleamar mais ne restaure RIEN (pas de panneaux à restaurer puisque suspend est Unsupported — cohérent : on ne suspend jamais, donc rien à restaurer. Mais alors l'île ne "prend la place" des panneaux que visuellement). En fait tant que suspend/restore est Unsupported, le filet KDE est inutile car on ne masque jamais les panneaux. La chaîne est cohérente dans son état inachevé : suspend refusé → rien à restaurer. Le vrai trou spec : Islansia ne masque pas les panneaux KDE du tout (l'île coexiste avec eux), donc §4.1 KDE n'est pas applicable aujourd'hui. Mais la spec veut que l'île prenne la place des panneaux. Donc la fonctionnalité "masquer les panneaux" elle-même n'existe pas. Écart fondamental avec la vision, documenté dans TODO #3 et axes P1.

   y. **config/default.json vs implémentation** : le schéma v1 contient des dizaines de réglages (dock, privacy, media lyrics quota, theme, spectrum max_frequency_hz=60...) — mais island.luau ne lit JAMAIS ce fichier (constat P1 "Paramètres → île vivante" : l'île ne watch que colors.json et notifications). Donc config/default.json est une coquille spec non câblée à la scène. Le pont settings→scène est le chaînon manquant, déjà identifié P1. Faille : le schéma promet (ex: opacity.resting 0.5/active 0.8) mais la scène a ses valeurs en dur (island_op = if(expanded, 80%, 50%) dans le .plm — codé en dur). Double source de vérité potentielle : config dit 0.5/0.8, scène code 50%/80% en dur — si l'utilisateur change dans Paramètres, rien ne bouge. C'est LE chaînon manquant, déjà dans les axes P1. Je le confirme par lecture du code : island.luau ne référence jamais un fichier de config Islansia.

   z. **privacy : mask_media_on_lock etc. dans default.json — pas implémenté dans la scène** : island.luau ne réagit à aucun événement de verrouillage. La spec §4.1/§13.7/#103/#150 exige le masquage au verrouillage. Rien dans le code lu. Le .plm pourrait avoir un show: masqué — je n'ai pas lu island.plm. Le contexte ne mentionne pas de masquage au lock. Faille spec probable (à nuancer : je n'ai pas lu island.plm).

   aa. **island.luau : log("island dbg: clear recu")** — un log de debug laissé dans le code ("dbg") + log de l'erreur pcall. Les règles §20.1 r.8 : pas de contenu privé dans les logs — ici on log ok/err de pcall, pas de contenu. Mais "dbg" en production = dette. Mineur.

   bb. **island.luau : `on("fact:media.art")` → has_art basé sur "/" initial** — les chemins sont-ils journalisés ? Non. OK privacy. Bien.

   cc. **island.luau : `every(250, ...)` progression publie text.media_time** — text.media_time écrit en continu même si pas de lecteur : anchor_len <= 0 → text.media_time = "". OK.

   dd. **island.luau : `on("fact:media.playing")` reanchor(fact["media.position"])** — à l'arrêt de lecture, media.position peut être figé (pas de signal) → reanchor avec la valeur actuelle de fact. OK.

   ee. **Le harnais/titre : `after(500, function() every(500, start_title_scroll_if_needed) end)`** — un every imbriqué dans un after : le every n'est jamais annulé (pas de handle gardé) → tourne pour toujours même après stop_title_scroll. C'est voulu (poll qui ne fait que démarrer). OK mais : si la scène est rechargée à chaud, les timers déjà enregistrés capturent les anciennes fonctions (leçon passe 14 : "les timers déjà enregistrés capturent la VALEUR des fonctions locales"). Donc après hot-reload, l'ANCIEN every(500) continue de tourner avec l'ANCIEN start_title_scroll_if_needed qui référence l'ANCIEN état (scroll_timer local de l'ancienne closure). Deux boucles concurrentes peuvent coexister après reload → deux timers every(16) écrivant fact.title_phase avec des ancres différentes → titre qui saute. La leçon documentée dit "gel par occupation du créneau scroll_timer à la place" — le code utilise bien scroll_timer comme créneau. Mais le every(500) de poll n'est PAS gelé par un créneau : à chaque reload, un NOUVEAU every(500) s'ajoute, appelant le NOUVEAU start_title_scroll_if_needed. L'ancien every(500) appelle l'ANCIENNE fonction → l'ancienne closure a son propre scroll_timer=nil → elle peut démarrer un NOUVEAU every(16) avec l'ancienne logique → deux moteurs de titre concurrents après un hot-reload. Est-ce réel ? La leçon passe 14 dit précisément que les timers déjà enregistrés capturent la valeur des fonctions locales au moment de l'enregistrement. Le every(500) initial capture start_title_scroll_if_needed (la valeur au chargement). Après reload, pleamar recrée la logique : est-ce que les anciens timers survivent au reload ? La leçon dit "les timers déjà enregistrés capturent la VALEUR des fonctions locales (réassigner le local ne les change pas — gel par occupation du créneau scroll_timer à la place)". Ça décrit le cas SANS reload (réassignation dans la même session). Pour le hot-reload : "les facts persistent lors d'un rechargement à chaud" — mais les timers ? Si le reload détruit la VM Luau, tous les timers meurent avec. Probable que le reload recrée tout. La leçon sur les timers concerne le même run. Je ne peux pas prouver la faille reload ; je note le risque de double moteur comme question ouverte plutôt que faille affirmée. Hmm — mais il y a un cas PROUVABLE dans le même run : `restart_title` fait `after(200, start_title_scroll_if_needed)` et `resize_title` fait `after(300, ...)`. Si deux changements rapides (title change + resize), deux after pending → deux appels à start_title_scroll_if_needed — mais la fonction est idempotente (if scroll_timer then return). Le créneau protège. OK, bien conçu. Je retire ce point ou le formule comme risque faible.

   ff. **`on("fact:panel_w_pct", resize_title)`** — panel_w_pct est une prop animée (~calm) qui change CONTINUEMENT pendant l'animation d'expansion (des dizaines de valeurs par transition) ! Chaque frame de l'animation déclenche resize_title → stop_title_scroll + after(300, start). Pendant l'expansion (200-300 ms), on reçoit ~12-20 événements fact:panel_w_pct → 12-20 after(300) pending → 12-20 start_title_scroll_if_needed à 300 ms d'intervalle... non, tous déclenchent ~au même moment (t0+300), le premier démarre, les suivants voient scroll_timer non-nil → return. OK idempotent. Mais le titre se STOPPE pendant TOUTE l'expansion (chaque frame re-stop) et ne redémarre que 300 ms après la DERNIÈRE valeur de l'animation. Comportement acceptable (recentrage pendant resize). Pas une faille, un choix. Mais : stop_title_scroll pose fact.title_phase = 0.5 → pendant l'expansion le titre saute au CENTRE puis redémarre à 0.5... c'est le comportement "tout arrêt recentre". Cohérent. OK.

   gg. **island.luau : `on("fact:media.length")` → `fact.media_progress = 0` en PLUS de reanchor** — si un lecteur publie length AVANT position au chargement d'une piste : progress=0, anchor_len=len, ancre pos = media.position (peut être l'ancienne piste !) → pendant ≤250 ms la barre extrapole depuis l'ancienne position avec la nouvelle longueur → fraction fausse (ex: 280/308) puis corrigée au premier signal position. Transitoire ≤250 ms. Mineur.

   hh. **cava : `for line in reader.lines()`** — si CAVA écrit des lignes partielles ou très longues, BufRead::lines gère. Si CAVA crashe, lines renvoie Err → main retourne Err → exit code non-zero. session-manuelle.sh le lance en arrière-plan sans vérifier sa mort. OK déjà couvert en (n).

   ii. **cava : framerate 60 dans la config mais lecture bloquante ligne par ligne** — CAVA raw ascii à 60 Hz pousse 60 lignes/s ; le pont écrit au max 10/s (100 ms). Le CPU parse 60 lignes/s — trivial. OK.

   jj. **cava : `energy_to_hex_oklch` duplique la logique de color.rs** — le main.rs réimplémente OKLCH→sRGB (commentaire : "même formule que islansia-core::color") au lieu d'appeler islansia-core. Mais islansia-cava est EXCLU du workspace — peut-il dépendre d'islansia-core ? S'il dépendait, il devrait être dans le workspace ou avoir un path dep. L'exclusion du workspace force la duplication du code de conversion. C'est une dette réelle : deux implémentations de la même mathématique couleur (color.rs et main.rs) qui peuvent diverger (déjà : cava_bridge.rs dans core fait la même chose aussi ? cava_bridge = pont pour les tests core ?). Donc la conversion OKLCH existe en 2-3 exemplaires. Risque de divergence silencieuse. Faille structurelle.

   kk. **Le cahier des charges demande "1. donne ton avis franc sur la cohérence entre spec, audit 180 risques et PROJECT_CONTEXT"** :
   - La spec est un document de vision énorme (202 Ko) décrivant un produit complet.
   - L'audit est solide méthodologiquement (distinction confirmé/partiel/prévention/non confirmé, 180 entrées, sources).
   - PROJECT_CONTEXT est d'une honnêteté remarquable : il documente l'écart spec/réalité frontalement ("NOT an MMO voxel game — that's the spec", "install refuse", etc.).
   - Cohérence globale : les trois documents se citent mutuellement et les statuts correspondent (ex: #91 "Non implémenté — pas de restauration de panneaux" dans VALIDATION, kwin.rs retourne Unsupported — cohérent). Les mitigations de l'audit sont partiellement implémentées : certaines OUI (socket Hyprland via XDG_RUNTIME_DIR documenté, jamais de -Sy, pas d'install auto, permissions explicites, pas de logs privés — vérifié dans island.luau), certaines NON (heartbeat CAVA #2, restauration KDE #87-91, masquage lock #103/#150, resync suspend #41, bornes reanchor #11).
   - Le plus impressionnant : la discipline de mesure (passes 10-17 avec file:line du pin pleamar, A/B pixel, harnais). Le plus faible : la duplication (2 watchdogs, 2-3 conversions couleur, 2 ponts CAVA), le schéma config non câblé, les mitigations MPRIS/CAVA absentes, et l'écart quantitatif énorme spec vs produit (l'île existe et est soignée ; dock/launcher/panels/paroles/skip/themes/perf = absents ou maquettes).

   ll. **versions.lock : architecture_sha256 / audit_sha256** — hash des docs spec ; la spec fournie fait 202373 octets annoncés vs 208649 dans l'arborescence (docs/spec/architecture-pleamar.md = 208649 o). Le DOCUMENT 3 fourni dit 202373 octets. L'arbre dit 208649. Donc le fichier a changé depuis le hash ? Le hash dans versions.lock date du 2026-10-30. La taille annoncée dans le cahier des charges (202373) ≠ taille réelle (208649). Hmm, le cahier des charges annonce "DOCUMENT 3 : docs/spec/architecture-pleamar.md (202373 octets)" mais l'arborescence liste 208649 o. Le document fourni est peut-être tronqué ou la taille annoncée est celle d'une version antérieure. Quoi qu'il en soit : versions.lock contient un sha256 de la spec daté 2026-10-30, et PROJECT_CONTEXT dit que les copies racine ont été supprimées le 2026-11-12 après vérification sha256 byte-identiques. Si la spec a évolué depuis le 2026-10-30 (taille différente), le hash de versions.lock est PÉRIMÉ par rapport au fichier actuel → l'artefact "documentation_sha256" ne correspond plus au document d'autorité. Faille d'incohérence d'artefact (§20.2 exige versions.lock cohérent). Je ne peux pas calculer le sha256, mais la différence de taille entre l'annoncé (202373) et l'arborescence (208649) suggère une évolution. Attention : le "202373 octets" du cahier des charges est peut-être la taille du DOCUMENT FOURNI (extrait), pas du fichier. L'arborescence dit 208649. Les deux peuvent coexister (document tronqué pour le conseil). Mais audit.md : cahier des charges dit 18310 octets, arborescence dit 18976. Même écart. Donc les documents fournis au conseil sont des versions légèrement différentes des fichiers réels (peut-être normalisés). Je ne peux PAS affirmer que le sha256 est périmé. Je vais le formuler prudemment : à re-vérifier, l'écart de taille entre les documents fournis et l'arborescence suggère que le sha256 de versions.lock (daté 2026-10-30) doit être recalculé sur le fichier actuel. C'est une action concrète : resynchroniser versions.lock.

   mm. **CI (ci.yml)** — je ne l'ai pas lu. Les axes P2 documentent les trous CI (pas de cava, pas de dock-maquette --check, shellcheck partiel). Je m'appuie sur le contexte.

   nn. **Le point 2 du cahier des charges** : "vérifier l'état réel du code et débusquer les failles, bugs ou oublis du cahier des charges". J'ai lu 9 fichiers sur ~40 fichiers de code. Je n'ai pas lu island.plm (52 Ko !), safe_mode.rs, generation.rs, launcher.rs, media.rs, lyrics.rs, privacy.rs, detection.rs, etc. Mes failles sont limitées à ce que j'ai lu. Je dois être honnête sur la couverture de l'audit : ~9 fichiers sur 90. Le rapport doit le dire.

   oo. **Oubli spec : §14.4 sélection du player actif** — "dernier PlaybackStatus=Playing gagne" : pleamar gère le service media ; island.luau utilise le player actif de pleamar sans logique de priorité multi-players visible. media.players existe dans le vocabulaire. Pas de code de sélection → comportement = celui de pleamar. Acceptable (natif), mais la spec demande une logique déterministe documentée. Non vérifiable sans lire pleamar. Je passe.

   pp. **Oubli : islansia.sh `debug-report` → `cli detect`** — la spec §4.1 veut Super+B = rapport markdown complet avec versions, génération, mods, logs récents, filtrage vie privée, copié en presse-papier. Réalité : debug-report = detect (rapport capacités). Écart majeur documenté ? Le contexte ne le liste pas explicitement dans les TODO. C'est un oubli du cahier des charges non tracé : Super+B n'existe pas (pas de bind, pas de presse-papier, pas de rapport). privacy.rs existe dans core (je ne l'ai pas lu) — peut-être la redaction y est. Mais le chemin CLI debug-report → detect montre que le rapport complet n'est pas câblé. Faille spec non tracée dans les TODO du contexte (les TODO 1-8 ne mentionnent pas Super+B). BON POINT pour mon audit : un oubli du cahier des charges que PROJECT_CONTEXT ne liste pas.

   qq. **Oubli : paroles LRCLIB** — lyrics.rs existe (8 Ko) dans core, mais island.luau n'affiche aucune parole (pas de fetch, pas d'affichage). Le mode lecteur spec §6.5 exige paroles ligne par ligne. TODO du contexte ne le mentionne pas non plus explicitement (TODO 6/7 parlent de notifications et dock). Le contexte passe 15 dit "lecteur complet" sans paroles. Oubli spec majeur non tracé dans les TODO : les paroles. (lyrics.rs a peut-être la logique cache/normalisation mais rien côté scène.) Je peux l'affirmer côté scène : island.luau ne contient aucun code de paroles.

   rr. **Oubli : règles de skip** — spec §6.5 : macros de skip (from/to, bouton + bind). Rien dans island.luau, rien dans les TODO du contexte. Oubli non tracé.

   ss. **Oubli : garde-fou contraste AA** — config default.json a minimum_contrast 4.5, theme.minimum_luminance 0.08. Le cava applique le plancher luminance (0.08) ✓. Le contraste 4.5 du fond 50% sur wallpaper clair : passe 15 note "Translucidité invérifiable sur le wallpaper sombre du jour — à confirmer sur fond clair". Le garde-fou contraste du TEXTE sur fond translucide n'est pas garanti. Spec §15.4 : "aucun thème ne peut passer sous les ratios AA" — pas de code de mesure de contraste (MCU contrast §14.6 non intégré). Oubli partiel.

   tt. **Sécurité island.luau : `spawn("islansia-settings", ...)`** — permission run: "islansia-settings" déclarée. Le spawn résout via PATH — si un binaire malveillant islansia-settings est plus tôt dans le PATH d'utilisateur, il tourne avec les droits de la scène. Permissions grossières pleamar (#130) documentées. C'est le modèle amont, assumé. Pas une faille Islansia, une limite amont documentée.

   uu. **islansia.sh : `session-manuelle` et le lancement de cava** — session-manuelle.sh lance islansia-cava avec --output "$XDG_DATA_HOME/pleamar/island/state/colors.json" (documenté). Mais islansia.sh launch (le lanceur principal) NE LANCE PAS islansia-cava ! Donc via le lanceur officiel, l'île tourne SANS Color Engine (pas de couleurs, color_avg=0, glow à 0). Seule la session manuelle branche le pont. Vérifions islansia.sh : launch_shell ne lance que pleamar. Pas de trace de cava. Donc `islansia.sh launch` = île sans réactivité audio. Faille d'intégration réelle : le pont CAVA n'est câblé que dans le script de session manuelle de dev, pas dans le lanceur. Le contexte dit "session-manuelle.sh lance islansia-cava avec --output..." — cohérent avec ma lecture. Donc le produit lancé officiellement n'a pas de Color Engine. C'est une faille d'intégration majeure non documentée dans les TODO ! (Ou documentée quelque part ? TODO 1-8 ne la mentionnent pas.) Le banc session_jetable lance peut-être cava (je ne l'ai pas lu). Mais islansia.sh launch → pas de cava. À vérifier : peut-être que le .luau tolère l'absence (log "pont couleur inactif"). Oui : start_color_watch → sys.watch files:state/colors.json — si le fichier n'existe jamais, pas de callback, avg=0, île statique. Pas de crash, mais la feature phare (Color Engine) est absente du chemin de lancement officiel. FAILLE MAJEURE.

   vv. **Le safe-mode : islansia.sh safe-mode → exec CLI safe-mode** — la CLI fait N1 (rapport) puis N2 (rapport 0600) mais ne lance PAS de scène de secours (TODO 4 : "le superviseur/CLI ne pousse pas encore enter_n1/enter_n2 vers une scène safe-mode LOCALE en marche"). Donc la "roue de secours" marea-plm n'est JAMAIS lancée par le code actuel — fallback_route() dans supervisor.rs est une fonction pure testée mais non câblée à un vrai lancement. Le spec §4.1 roue figée : absente du runtime. Documenté dans TODO 4. Faille connue, je la confirme.

   ww. **`inventory confirm-empty`** : la roue figée exige ISLANSIA_FROZEN_PLEAMAR et ISLANSIA_FROZEN_MAREA (help text) — variables d'environnement pour les binaires figés. Pas de vérification que ces chemins existent dans islansia.sh (c'est la CLI qui gère, je ne l'ai pas lue). OK.

   xx. **Un point fort à saluer** : islansia.sh refuser install/update/plugins/mods/uninstall ("aucune modification n'a été effectuée") — alignement parfait avec §20.1 r.7 (jamais d'installation sans consentement) et l'anti-choix "supporter tous les WM". L'honnêteté des Unsupported typés (kwin.rs) suit §20.3 étape 11 "refus explicite des fonctions impossibles". La qualité des tests supervisor.rs (mocks + vrais processus /proc, vérification zombies) est excellente. Le privacy dans island.luau (jamais de titre/chemin loggé, numéro de téléphone jamais parsé) suit §20.1 r.8. La discipline de mesure est exceptionnelle pour un projet personnel.

   yy. **Auto-évaluation** : je dois me noter. Mon audit : lecture de 9 fichiers, failles concrètes trouvées (cava non lancé par islansia.sh launch, reanchor non borné #11, pas de resync suspend #41, watchdog bash timestamp crash faussé + N1→N2 inconditionnel, duplication watchdogs, duplication conversion couleur, tmp fixe cava, pas de heartbeat #2, config non câblée, debug-report minimal vs Super+B spec, paroles/skip absents non tracés, sha256 versions.lock à resynchroniser). Propositions concrètes. Je n'ai pas tout lu (island.plm 52 Ko non lu, settings 43 Ko non lu, generation.rs, safe_mode.rs, media.rs, privacy.rs non lus) — couverture partielle à assumer dans l'auto-note. Respect du cahier des charges : j'ai fait les 3 points demandés (avis, inspection, propositions+auto-note). 8/10 raisonnable. Faisabilité : mes propositions sont concrètes et réutilisent des patterns prouvés du projet. 8/10. Originalité : les failles que je trouve (cava non câblé au lanceur, watchdog bash bug timestamp, duplication) sont au-delà de ce que PROJECT_CONTEXT liste déjà — bonne valeur ajoutée. 7/10.

**Structure des propositions (numérotées, chacune : point du cahier des charges servi, réalisable, coût) :**

1. **Câbler islansia-cava dans islansia.sh launch** (spec §5 Color Engine + §14.8) : lancer le pont en enfant supervisé du lanceur (pas juste session-manuelle), avec cleanup au stop (trap). Coût : ~20 lignes bash, risque faible. C'est LA faille n°1 : la feature phare absente du chemin officiel.

2. **Réparer le timestamp de crash du watchdog bash** (§4.1 N0 "3 crashs en 30 s") : relire now_ms après le wait, avant crash_ts+=. + ne passer à N2 que si safe_mode échoue réellement (vérifier exit code / état). Coût : 5 lignes. Alternative plus propre : remplacer la boucle bash par le supervisor.rs déjà testé (CLI subcommand `supervise`) — supprime la duplication des deux machines N0/N1/N2 (backoff 4000 vs 5000 divergent déjà). Coût moyen : câbler la CLI, gros gain de cohérence.

3. **Bornes de reanchor MPRIS** (audit #11, #41) : dans island.luau, ignorer une position reçue si |pos - extrapolé| < seuil ET sens arrière pendant lecture (micro-reculs de lecteurs buggés) ; cap l'extrapolation à anchor_len (déjà fait) ; ajouter un resync : si os.clock() - anchor_time > 5 s sans signal → re-demander... pas de pull MPRIS possible → à défaut, détecter la péremption : si la fraction extrapolée atteint 1.0 depuis >2 s alors que playing, figer à 1 et attendre signal (évite barre fantôme après veille). Coût : ~15 lignes Luau + tests harnais.

4. **Heartbeat CAVA côté Luau** (audit #2) : le watcher files:state/colors.json peut détecter la péremption — un every(3000) qui compare la mtime perçue (ou un compteur d'invocations du callback) : si aucun callback depuis 5 s ET un précédent a eu lieu → écrire color_avg=0, band_*=0 (mode silence) + log une ligne. Coût : ~10 lignes, zéro primitive nouvelle.

5. **Câbler la config Islansia à l'île** (P1 déjà identifié, §4.3, §15.14) : sys.watch("files:" .. chemin config) + sys.ask json dans island.luau, mapper opacity.resting/active → un fact island_op_pct lu par le .plm, animations.reduced → motion.reduced, spectrum.enabled → gate des barres. Préalable : settings et scène doivent pointer le même chemin XDG. Coût : moyen (1 passe + harnais), levier maximal (rend l'app Paramètres réellement utile).

6. **Unifier la conversion couleur** (§14.11 "zéro parsing"/une seule autorité) : islansia-cava dépend d'islansia-core via path dependency (l'exclusion du workspace n'empêche pas un path dep ; ou le réintégrer au workspace avec un profile stable) et supprime la copie locale d'OKLCH→sRGB ; idem pour le tmp file : réutiliser le pattern cava_bridge (nom unique pid+compteur). Coût : petit refactoring, supprime une divergence future.

7. **Resynchroniser versions.lock avec la spec** (§20.2 artefacts) : recalculer architecture_sha256/audit_sha256 sur les fichiers actuels de docs/spec/ (la taille a évolué depuis le 2026-10-30) et ajouter une vérification dans validate_artifacts.py (comparer sha256 calculé vs lock). Coût : trivial, referme §20.1 r.10.

8. **Tracer les écarts spec non listés** : ajouter aux TODO du contexte : paroles LRCLIB (§6.5) absentes de la scène, règles de skip (§6.5) absentes, Super+B/debug-report complet (§4.1) réduit à detect, masquage au verrouillage (#103/#150) absent. Chacun : une ligne de TODO + statut honest dans VALIDATION. Coût : documentation pure, évite le "spec silencieusement ignorée".

9. **Restauration des panneaux KDE** (P1 identifié, §4.1/#87-92) : implémenter suspend/restore dans kwin.rs via Plasma Desktop Scripting evaluateScript (le canal gdbus existe) : snapshot panels() avant masquage (id, sortie, hiding, géométrie), restauration réconciliée par sortie. C'est le filet central de la cible principale. Coût : le plus gros des propositions (adaptateur réel + session KDE de test), mais LA dette spec la plus dangereuse.

10. **Test de double writer cava / unicité d'instance** : islansia.sh launch pourrait vérifier qu'aucun islansia-cava orphelin ne tourne (pgrep + vérif /proc cmdline output) et refuser/nettoyer — l'état système constaté (4 orphelins) montre que le problème est réel. Coût : ~10 lignes.

Peut-être trop de propositions — 8-10 c'est bien. Je vais en garder ~9-10 bien formulées.

**Avis franc** — les points forts réels :
- Discipline de vérification exceptionnelle (passes avec mesures pixel, harnais, file:line du pin)
- Honnêteté radicale (Unsupported typés, refus install, PROJECT_CONTEXT documente les écarts)
- Tests supervisor de qualité (zombies, PID reuse, vrais processus)
- Privacy appliquée dans les logs (vérifié dans island.luau)
- Conformité aux règles §20.1 mesurable

Points faibles réels :
- Écart quantitatif spec/produit énorme : la spec décrit ~15 sous-systèmes, le code en livre ~3 (île, socle lancement, settings partiel) — le contexte le dit mais le cahier des charges "à 100%" est inatteignable avec ce périmètre
- Duplication : 2 watchdogs (bash+rust, constantes divergentes), 2-3 conversions OKLCH, 2 ponts CAVA (cava_bridge.rs + islansia-cava)
- Le schéma config est une coquille non câblée
- Mitigations d'audit connues mais non codées (#2 heartbeat, #11 bornes, #41 suspend, #87-91 panneaux)
- Color Engine absent du lanceur officiel (le plus surprenant)
- Le safe-mode ne lance aucune roue de secours réelle

**Failles observées** — je vais lister les plus solides avec références :
1. islansia.sh launch ne lance pas islansia-cava → Color Engine absent du chemin officiel (islansia.sh launch_shell ; seul session-manuelle.sh le câble, documenté dans PROJECT_CONTEXT section Color Engine)
2. watchdog bash : crash daté du début du cycle (islansia.sh watchdog_loop : now_ms lu avant le lancement, crash_ts+=("$now_ms") après le wait) → fenêtre 30 s faussée, N1 trop tardif possible
3. watchdog bash : passage N1→N2 inconditionnel (`safe_mode || true; level=N2`) sans vérifier la réussite de N1 — viole §4.1 "on ne monte d'un étage que si le précédent a échoué"
4. Duplication des machines de secours : islansia.sh watchdog_loop vs supervisor.rs RecoveryMachine — backoff max divergent (5000 vs 4000 ms : `restart_count.min(4)` vs exponent ≤ 5 cap 5000)
5. kwin.rs : suspend/restore Unsupported → filet KDE §4.1/#87-92 absent (confirmé par code, pas seulement par doc)
6. island.luau reanchor inconditionnel de media.position → mitigation #11 (extrapolation bornée) non codée ; un lecteur envoyant Position=0 sporadique fait reculer la barre
7. island.luau : pas de resync après suspend/réveil (#41) — os.clock() et ancre non invalidées au réveil
8. island.luau : on("fact:media.length") reset media_progress=0 — un lecteur qui affine la durée en cours de lecture (variation de length sans changement de piste) remet la barre à zéro
9. islansia-cava main.rs : write_atomic tmp à nom FIXE (".colors.json.tmp") — deux instances concurrentes (état constaté passe 15 : doublons) se corrompent mutuellement ; cava_bridge.rs a le correctif (nom unique pid+compteur) mais pas le binaire standalone — divergence entre deux implémentations du même pont
10. islansia-cava : ni heartbeat ni relance ni mode silence à sa mort (#2) — reader.lines() se termine, exit silencieux, colors.json figé pour toujours, l'île garde les dernières couleurs
11. islansia-cava : conversion OKLCH dupliquée de color.rs (main.rs réimplémente les matrices) — 2-3 exemplaires de la même mathématique, divergence silencieuse possible
12. config/default.json : schéma complet (opacity 50/80, spectrum, privacy, lyrics quota) mais AUCUN consommateur côté scène — island.luau ne watch que colors.json + notifications ; valeurs codées en dur dans le .plm (double source de vérité potentielle)
13. debug-report → cli detect : Super+B spec §4.1 (rapport markdown complet, presse-papier, filtrage) réduit à un rapport de capacités — écart non tracé dans les TODO
14. Paroles LRCLIB et règles de skip (§6.5) : absentes de la scène (island.luau n'en contient aucune trace) et absentes des TODO — oublis non tracés
15. versions.lock : sha256 des docs datés 2026-10-30 ; l'arborescence actuelle (architecture-pleamar.md 208649 o vs document fourni 202373) suggère une évolution → resynchroniser + vérifier dans validate_artifacts
16. islansia-cava : config écrite à chemin fixe /tmp/islansia-cava/cava.conf — collision multi-instances/multi-users
17. island.luau : log de debug résiduel ("island dbg: clear recu") — dette mineure
18. kwin.rs parse_string_list : parsing texte ad hoc de gdbus (split "', '") — exactement le pattern que la spec §14.11 veut éliminer ; un nom de bureau contenant "', '" casse le parsing (edge)

C'est beaucoup — je vais peut-être condenser à ~12-14 puces solides. La structure demande "une puce par faille". Je peux en mettre 13-15.

Attention à la faille 15 : je dois être prudent. Le document fourni annonce "202373 octets" et l'arborescence dit 208649. L'explication la plus probable : le document fourni au conseil a été légèrement édité/tronqué (les "=== FIN ===" etc.), OU la taille annoncée correspond à une version antérieure. audit.md : 18310 annoncé vs 18976 réel. Les deux écarts ~3.5%. Si les fichiers ont évolué depuis le 2026-10-30 (date des hashes), le sha256 est périmé. Mais PROJECT_CONTEXT passe 17 (2026-11-12) dit avoir vérifié les copies racine "byte-identiques" via diff -q + sha256 — ça vérifiait copie racine = docs/spec/, pas docs/spec/ = hash du versions.lock. Donc mon point tient : le sha256 du versions.lock n'a pas été re-vérifié après les évolutions de la spec. Je le formule comme "à resynchroniser / vérification à ajouter", pas comme "périmé" catégorique.

Pour la faille 2, vérifions précisément le code :

```
watchdog_loop() {
    local crash_ts=() restart_count=0 now_ms delay_ms level=N0
    while true; do
        now_ms=$(now_ms)          # <-- début du cycle
        ...
        (cd ... && exec pleamar ...) &   # lancement
        CHILD_PID=$!
        ...
        { wait "$CHILD_PID"; } 2>/dev/null || status=$?   # attente, potentiellement longue
        rm -f -- "$PID_FILE"
        ...
        crash_ts+=("$now_ms")     # <-- timestamp du DÉBUT, pas du crash
```

Oui confirmé. Si pleamar vit 25 s : crash réel à T+25, enregistré à T. Au prochain cycle, now=T+25+backoff, filtrage : now - ts = 25+backoff+... vs âge réel. Les crashs sont datés trop jeunes → restent DANS la fenêtre plus longtemps que 30 s réels → N1 déclenché alors que les crashs réels sont espacés de >30 s. Donc N1 trop TÔT (faux positif), pas trop tardif. Correction de mon analyse : timestamps antérieurs → âge apparent = now - ts > âge réel → expulsés trop tôt ? Non : âge apparent PLUS GRAND → expulsés PLUS TÔT de la fenêtre → N1 trop tardif. Attendons. ts enregistré = T_début < T_crash. Âge apparent au prochain now : now - T_début > now - T_crash = âge réel. Âge apparent plus grand → le crash paraît plus vieux → expulsé de la fenêtre de 30 s plus tôt → il faut des crashs plus RAPPROCHÉS en apparence pour atteindre 3 → N1 plus difficile à atteindre → N1 trop tardif. Hmm mais l'effet net dépend : des crashs espacés réellement de 29 s avec des cycles de 20 s : ts1=T1, crash1 réel T1+20 ; ts2=T1+20+backoff... compliqué. L'essentiel : la fenêtre est mesurée depuis le début du cycle et non le crash, donc la sémantique "3 crashs en 30 s" est faussée d'autant que pleamar vit longtemps. Un crash après 29 s de vie est daté 29 s trop tôt : un crash toutes les 29 s de vie réelle + backoff court → âge apparent entre crashs ≈ 29+backoff+... bref les deux sens sont possibles selon les durées de vie. La faille : la mesure est sémantiquement fausse. Direction : crashs datés trop tôt → paraissent plus vieux → la fenêtre glissante les OUBLIE trop vite → trois crashs lents (ex: vie 20 s chacun, crashs réels espacés de ~20 s, âge apparent ~20 s aussi... hmm si ts = début du cycle et le cycle dure vie+backoff, le prochain ts est après le backoff : âge apparent entre deux ts = vie + backoff ≈ âge réel entre crashs + backoff... en fait âge apparent entre crashs ≈ âge réel + backoff. Donc légèrement plus espacés en apparence → N1 légèrement plus tardif. Peu importe la direction exacte : la constante sémantique est faussée par la durée de vie + backoff. Je formule : "le timestamp du crash est l'heure de début du cycle, pas l'heure du crash ; l'espacement apparent entre crashs est gonflé de la durée de vie + backoff → la fenêtre de 30 s est systématiquement trop lâche, N1 arrive trop tard ; dans le cas limite inverse (crash immédiat après un long cycle), un trio de crashs réels espacés de 35 s peut être compté dans 30 s". Hmm non — gonflé = paraissent plus vieux = plus espacés = moins souvent 3 dans la fenêtre = N1 trop tard. Le cas "compté à tort" n'existe pas dans cette direction. Simplifions : la fenêtre effective devient ~30 s + durée de vie moyenne → des crashs en boucle rapide (vie courte) restent corrects, des crashs lents (vie ~25 s) ne déclenchent JAMAIS N1 (3 crashs espacés de ~25 s de vie = âge apparent ~25 s... attends, vie 25 s : ts espacés de 25+backoff. 3 crashs espacés de 25 s réels → âge apparent 25 s → DANS la fenêtre 30 s → N1 OK). Bon, pour des vies < ~28 s ça marche quand même. Pour des vies longues (>30 s), jamais N1 — mais c'est correct car ce ne sont pas des crashs rapides. En fait... la sémantique "3 crashs en 30 s" veut dire 3 crashs RAPIDES. Avec ts=début : 3 crashs avec vie 10 s chacun : crashs réels espacés de ~10 s, âge apparent aussi ~10 s → N1 ✓. Vie 20 s : espacés 20 s → ✓. Le biais n'apparaît que... espacement apparent = espacement réel + rien (les deux décalés pareillement). En fait si ts_i = crash_i - vie_i, l'espacement apparent ts_{i+1} - ts_i = (crash_{i+1} - crash_i) - (vie_{i+1} - vie_i). Si les vies sont similaires, l'espacement apparent ≈ l'espacement réel ! Le biais n'affecte que l'ÂGE ABSOLU (now - ts), pas relatif entre crashs. L'âge apparent de chaque crash au moment du test = now - (crash - vie) = âge réel + vie. Donc chaque crash paraît plus VIEUX de sa durée de vie → expulsé plus tôt → la fenêtre effective = 30 s - vie moyenne. Pour vie 10 s : fenêtre effective ~20 s → N1 trop TÔT possible (3 crashs espacés de 25 s réels comptés à tort : âge apparent du plus vieux = 25+10=35 > 30 expulsé... non expulsé = pas compté → trop tard). Argh. Âge apparent PLUS GRAND → expulsé PLUS TÔT → moins de crashs dans la fenêtre → N1 PLUS DIFFICILE → TROP TARD. OK final : N1 trop tardif, fenêtre effective rétrécie de la durée de vie moyenne des cycles. C'est le sens. Et la frontière : des crashs répétitifs avec vie ≥ ~28 s ne déclencheront jamais N1 alors que la spec veut "3 crashs en 30 s" — avec vie 28 s, crashs réels espacés de 28 s : âge apparent 56 s → jamais 3 dans 30 s apparents → boucle infinie de relances sans N1 alors que le shell crashe toutes les 28 s ! ÇA c'est le vrai bug : un crash-loop avec période ~15-30 s (typique : démarrage OK, puis crash après un timeout) ne passe JAMAIS en N1 → relance infinie pour toujours, exactement ce que la spec interdit ("relancer ne sert plus à rien → abandon"). Le supervisor.rs Rust n'a pas ce bug (on_crash(now_ms) appelé avec le now du tick, au moment de la détection). Donc le bug est spécifique à l'implémentation bash. Solide. Je formule ça.

Aussi pour la faille 3 : `safe_mode || true; level=N2` — safe_mode fait `exec` ! Attends : safe_mode() fait `exec "$executable" safe-mode` — exec REMPLACE le processus bash ! Donc `safe_mode || true` → le process est remplacé par la CLI, `level=N2` et le return ne sont JAMAIS atteints ! Le watchdog meurt avec le exec. Donc le code après safe_mode est du code mort, ET le comportement réel : watchdog → exec CLI safe-mode → la CLI fait N1 puis N2 (rapport) puis exit. Le "level=N2" bash n'existe jamais. Le `|| true` ne peut pas s'exécuter (exec réussi = processus remplacé ; exec échoué = bash exit avec erreur 127 ? exec échoué → la commande échoue, bash continue ? Non : exec échoué → bash affiche erreur et CONTINUE si non set -e... avec set -e, exec échoué → exit. En fait `exec` qui échoue fait échouer la commande courante ; avec set -e le script sort). Donc : soit exec réussit (processus remplacé, la suite morte), soit exec échoue (script sort). Dans TOUS les cas, `level=N2; return 1` est inatteignable. C'est un bug réel de code mort + le N2 "bash" n'existe pas. MAIS en pratique le comportement est peut-être acceptable (la CLI safe-mode fait N1+N2 elle-même, documenté : "CLI safe-mode → run_n1 → rapport N2 0600"). Le bug : le code mort trompe le lecteur, et le `|| true` suggère une reprise impossible. Je fusionne dans la faille 3 : N1→N2 inconditionnel ET code mort après exec.

Vérifions : dans watchdog_loop, l'appel est `safe_mode || true`. safe_mode() : `exec "$executable" safe-mode`. Si find_cli réussit et exec réussit → processus remplacé. La fonction ne retourne jamais. Donc oui, code mort confirmé. Bonne faille.

Autre vérification islansia.sh : `launch()` fait `shift 2>/dev/null || true` puis launch_watchdog "$@" — shift sur $#=1 (juste "launch") → shift échoue (pas d'args) → || true → OK, "$@" est vide. launch_watchdog "$@" sans args. OK. Mais si quelqu'un fait `islansia.sh launch --foo`, shift retire "launch", launch_watchdog reçoit "--foo" et l'ignore (pas de validation d'args dans launch_watchdog contrairement à launch_shell via le case : `launch) [[ $# -eq 1 ]] || fail` — la validation a lieu AVANT launch "$@". Donc launch --foo est rejeté par le case. OK propre.

`stop` : `[[ $# -eq 1 ]] || fail` — non, le case dit `stop) [[ $# -eq 1 ]] || fail "usage..."; stop_shell` — attends je relis : `stop) [[ $# -eq 1 ]] || fail "usage : islansia.sh stop"; stop_shell ;;` — oui. OK.

Une chose de plus : `wait_ready` appelle `pleamar --say` SANS vérifier que le pleamar binaire est celui du pin — doctor dit "accepted_only_after_version_verification". OK documenté.

**Faille supplémentaire : islansia.sh `launch` avec WATCHDOG : le PID_FILE est écrit par le watchdog mais `stop` pendant le watchdog** — le watchdog écrit PID_FILE à chaque cycle puis `rm -f` après le wait. Si l'utilisateur fait `islansia.sh stop` pendant que le watchdog tourne : stop lit le record, termine le pleamar (TERM) → le wait du watchdog retourne → watchdog rm le PID_FILE (déjà supprimé par stop, remove_record_if conditionnel dans stop... stop fait remove_record_if "$RECORD" → rm si le contenu correspond) → le watchdog RELANCE pleamar (boucle continue !) et réécrit un PID_FILE. Donc `stop` ne peut pas arrêter le watchdog : il tue l'instance courante, le watchdog en relance une autre immédiatement. Il n'y a AUCUN mécanisme d'arrêt du watchdog (pas de PID du watchdog enregistré, pas de fichier d'arrêt). Le seul arrêt = tuer le process bash du watchdog à la main. Faille réelle de conception : `stop` est inopérant en mode watchdog, et rien ne le documente dans le help ("launch | stop | status" sans mention que stop ne stoppe pas le watchdog). Solide aussi. Je l'ajoute.

Bon, j'ai largement de quoi faire. Sélection finale des failles (~14) :

1. Color Engine absent du lanceur officiel (islansia.sh launch ne lance pas islansia-cava)
2. Watchdog bash : crash daté du début de cycle → fenêtre 30 s faussée ; crash-loop période 15-30 s → N1 jamais atteint, relance infinie (contredit §4.1)
3. Watchdog bash : `safe_mode || true; level=N2` = code mort (safe_mode fait exec) → la gestion N2 du watchdog n'existe pas, et N1→N2 inconditionnel non vérifié
4. `stop` inopérant en mode watchdog (aucun mécanisme d'arrêt du watchdog ; il relance après le stop) — non documenté
5. Duplication des machines de secours bash/Rust avec constantes divergentes (backoff max 5000 vs 4000 ms)
6. kwin.rs suspend/restore Unsupported → filet KDE §4.1/#87-91 absent (confirmé au code)
7. island.luau : reanchor inconditionnel de media.position → mitigation #11 (positions erronées) non codée
8. island.luau : pas d'invalidation après suspend/réveil (#41) — spec demande resync forcé
9. island.luau : reset media_progress=0 sur tout changement de length → lecteur qui affine la durée reset la barre
10. islansia-cava : tmp à nom fixe (divergence avec cava_bridge.rs qui a le correctif nom unique) + config à chemin fixe /tmp
11. islansia-cava : pas de heartbeat/relance/mode silence à sa mort (#2) → colors.json figé, île figée
12. islansia-cava : conversion OKLCH dupliquée de color.rs (3 exemplaires de la même math avec cava_bridge)
13. config/default.json : coquille non câblée (island.luau ne lit aucun fichier de config ; valeurs en dur dans .plm)
14. debug-report = detect : Super+B §4.1 (rapport complet + presse-papier + filtrage) réduit à un rapport de capacités, écart non tracé
15. Paroles LRCLIB + règles de skip (§6.5) absents de la scène ET absents des TODO — oublis non tracés
16. versions.lock : sha256 des specs datés 2026-10-30, spec évolutive depuis (tailles ≠) → artefact §20.2 à resynchroniser + contrôle automatique absent
17. kwin.rs : parsing texte ad hoc de gdbus (split "', '") — pattern que §14.11/risque #64 veulent éliminer ; nom de bureau contenant "', '" casse le parse
18. island.luau : log de debug résiduel

18 c'est trop peut-être, mais "une puce par faille" — je peux en mettre 15-16 en fusionnant. Les instructions ne limitent pas le nombre. Je vais en mettre ~16 bien référencées. Peut-être fusionner 10+11+12 (cava) en 2-3 puces distinctes quand même car ce sont des failles distinctes.

Aussi je devrais mentionner la couverture : je n'ai pas lu island.plm (52 Ko), settings main.rs (43 Ko), generation.rs, safe_mode.rs, media.rs, lyrics.rs, privacy.rs, detection.rs, les scripts de banc... Mes conclusions sur ces fichiers sont limitées aux documents fournis. Honnêteté dans la pensée.

**Pensée / raisonnement** : je dois exposer mon cheminement — contraintes identifiées, compromis arbitrés, pistes écartées. Points :
- Contrainte : lecture seule, 6 tours max, ~90 fichiers dont docs énormes ; j'ai arbitré : lire le cœur exécutable (lanceur, superviseur, adaptateur principal, logique de scène, pont audio, config, locks) plutôt que la scène .plm 52 Ko ou l'app settings 43 Ko, car les failles d'intégration vivent aux FRONTIÈRES (lancement, IPC, config) — le .plm a par ailleurs été passé au peigne fin par 17 passes documentées.
- Contrainte : distinguer "faille prouvée par le code lu" vs "écart spec documenté par l'équipe" vs "suspicion non vérifiable" — j'écarte les affirmations non prouvables (ex: comportement des timers au hot-reload, sha256 périmé sans calcul possible).
- Piste écartée : reprocher l'écart quantitatif spec/produit comme "faille" — non, c'est un état documenté honnêtement ; je le traite dans l'avis, pas dans les failles (sauf les oublis NON tracés : paroles, skip, Super+B — ceux-là sont des oublis du cahier des charges au sens strict).
- Compromis : proposer de supprimer le watchdog bash au profit du Rust (plus propre) vs le réparer en 3 lignes (moins risqué) — je propose les deux en cascade.
- J'écarte l'idée de suggérer des binding D-Bus natifs (zbus) pour remplacer gdbus : gros coût, MSRV 1.63/1.65 incompatible avec zbus moderne, et la spec §2 accepte le subprocess KWin. Je note seulement la fragilité du parsing.
- J'écarte "implémenter tout le spec restant" — irréaliste ; je cible les failles qui cassent des promesses existantes (chemin officiel sans Color Engine, stop inopérant, crash-loop infini).

**Avis franc** :
- Points forts : honnêteté exceptionnelle (Unsupported typés, refus d'install, contexte qui documente ses propres bugs), discipline de mesure rare (17 passes, preuves file:line, A/B pixel), tests superviseur de vraie qualité (PID reuse, zombies, vrais enfants), privacy réellement appliquée dans le code lu, conformité §20.1 vérifiable.
- Points faibles : la spec est un manifeste de ~15 sous-systèmes pour un produit qui en livre 3 ; le "respecter à 100%" est hors d'atteinte du périmètre actuel — le vrai risque n'est pas l'écart mais les écarts NON TRACÉS (paroles, skip, Super+B, masquage lock) ; duplication réelle (2 watchdogs divergents, 3 conversions couleur, 2 ponts CAVA) qui contredit la règle "une seule autorité" que le projet applique si bien ailleurs ; mitigations d'audit connues mais non codées (heartbeat #2, bornes #11, suspend #41, panneaux KDE #87-91) — l'audit est excellent sur le papier, moins appliqué dans le code.
- Le paradoxe : le projet a la discipline d'une équipe de 10 et le périmètre réalisé d'une équipe de 1. La spec devrait être versionnée en "MVP spec" vs "vision spec" pour que "100% du cahier des charges" redevienne une cible mesurable.
- Surestimé : rien de majeur — le contexte ne survend rien ; au contraire il sous-vend parfois. Le banc 91 ok/9 info est crédible vu la granularité des passes. Peut-être le "216 tests" : beaucoup portent sur des mocks (kwin mock runner) — la couverture réelle matériel reste faible (TODO #3 assumé).

**Propositions** (numérotées, avec point du cahier des charges, réalisabilité, coût) :
1. Câbler islansia-cava dans islansia.sh launch (spec §5, §14.8) — lancer le pont en enfant, cleanup au stop ; ~20 lignes bash ; coût faible ; FAILLE n°1.
2. Réparer/remplacer le watchdog bash : (a) minimal : dater le crash après le wait + vérifier le résultat de N1 avant N2 + enregistrer le PID du watchdog pour que stop l'arrête ; (b) propre : déléguer à supervisor.rs (déjà testé) via une subcommand CLI `islansia supervise` et supprimer watchdog_loop — supprime la duplication divergente. Coût : (a) 10 lignes, (b) une passe.
3. Bornes MPRIS (audit #11) : reanchor conditionnel dans island.luau — ignorer un recul < 1 s pendant lecture sans seek ; figer la barre à 1.0 + attente de signal si l'extrapolation dépasse la durée depuis > 2 s (couvre aussi #41 suspend). ~15 lignes + harnais.
4. Heartbeat CAVA côté Luau (audit #2) : every(3000) qui, si aucun callback couleur depuis 5 s alors qu'il y en a eu, force le silence (color_avg=0, band_*=0) + log unique. ~10 lignes.
5. Unifier le pont CAVA : tmp à nom unique (pid+compteur, pattern cava_bridge.rs), config sous tmpdir par instance, et dépendre d'islansia-core::color plutôt que dupliquer OKLCH (path dependency possible même exclu du workspace). Coût : petit refacto + re-run tests.
6. Câbler la config (§4.3, §15.14, P1 du contexte) : watcher files: de la config + mapping facts (opacités, motion.reduced, spectrum.enabled) ; préalable : même chemin XDG que settings. Coût moyen, levier max.
7. Restauration des panneaux KDE (§4.1, #87-92) : suspend/restore via evaluateScript dans kwin.rs, snapshot par sortie, réconciliation par identité (jamais index, #8/#167). Coût : le plus gros — adaptateur réel + session KDE de test.
8. Resynchroniser versions.lock + contrôle automatique (§20.2) : recalculer les sha256 des specs actuelles et ajouter la vérification à validate_artifacts.py. Trivial.
9. Tracer les écarts non listés : ajouter aux TODO/VALIDATION — paroles (§6.5), règles de skip (§6.5), Super+B complet (§4.1), masquage au verrouillage (#103/#150). Documentation pure.
10. Renommer le log dbg + pcall de island.luau (clear_notes) en log stable sans "dbg". Trivial.

10 propositions, bien. Peut-être ajouter : test de collision de nom de bureau dans kwin.rs (fix parsing) — je peux l'intégrer à une proposition ou laisser. La proposition 7 est déjà grosse. Je peux mettre le parsing gdbus en proposition 11 rapide : borner le parse (rejeter les items contenant "', '") ou parser via un vrai format. ~5 lignes. Allez, 11 propositions c'est bien. Hmm, ou je peux fusionner. Je vais faire 10-11.

**Auto-évaluation** :
- Respect du cahier des charges : 8/10 — j'ai livré les 3 volets (avis, inspection ciblée, propositions+auto-note), mais ma couverture de code est partielle (9 fichiers sur ~40 de code, island.plm et settings non lus directement).
- Faisabilité technique : 8/10 — chaque proposition réutilise des patterns déjà prouvés dans le dépôt (watcher files, cava_bridge, supervisor.rs), aucune primitive inexistante.
- Originalité / synergie : 7/10 — plusieurs failles trouvées sont au-delà de la self-documentation du projet (cava non câblé au lanceur, crash daté du watchdog, stop inopérant en watchdog, code mort après exec, divergence backoff), mais une partie de mon audit recoupe les axes P1/P2 déjà identifiés par l'équipe.

Le format : je dois écrire EN FRANÇAIS, structure exacte, rien en dehors. Signature : "Z.ai GLM 5.3 — `z-ai/glm-5.3`" dans l'identité. La consigne dit "en signant obligatoirement avec ton Nom et ID exact de modèle" — la structure a déjà la section Identité ; je peux aussi rappeler la signature à la fin de l'auto-évaluation ou pas — la structure dit "N'écris RIEN en dehors de cette structure". La section Identité EST la signature. Je vais peut-être ajouter la signature dans la section auto-évaluation finale ou juste laisser l'identité. Pour être sûr, je mets la signature aussi à la fin de la dernière section (ligne "— Z.ai GLM 5.3 — `z-ai/glm-5.3`"). Hmm, "N'écris RIEN en dehors de cette structure" — une ligne de signature à la fin de la section auto-évaluation reste DANS la structure. Je vais l'ajouter discrètement à la fin de la section 📊 pour garantir la signature obligatoire.

Rédigeons maintenant. Longueur : substantielle mais pas interminable. Les failles avec références précises. La pensée : cheminement complet avec pistes écartées.

Vérification finale de quelques affirmations avant d'écrire :

- Faille 1 (cava non lancé) : islansia.sh launch_shell ne contient aucune référence à cava. CONFIRMÉ par lecture. PROJECT_CONTEXT dit "

### 🏷️ DeepSeek V4 Flash (`deepseek/deepseek-v4-flash`)

#### 🏷️ Identité
DeepSeek V4 Flash — `deepseek/deepseek-v4-flash`

#### 🧠 Pensée / raisonnement

J'ai lu les trois documents de référence, puis inspecté `shell/island.plm`, `shell/island.luau`, `crates/islansia-core/src/lib.rs`, `adapter.rs`, `geometry.rs` et `Cargo.toml`. Mon cheminement :

1. **Constat de divergence majeur spec ↔ réel** : la spec `architecture-pleamar.md` décrit une « bulle SDF avec pointes diagonales, morphing, shaders WGSL, TipSpectrum en pointes » (§6.1, §6.3, §11). Le code réel dessine un **trapèze à 4 coins arrondis** (2 `path` superposés, pas de SDF, pas de pointes, pas de cubiques). L'écart est documenté dans `docs/VALIDATION.md` et explicitement assumé comme conséquence des limites de pleamar 0.4.31 — c'est un compromis pragmatique, mais il faut être lucide : **le produit livré n'est pas la spécification**, c'est un shell trapézoïdal approximant la vision.

2. **Audit 180 risques ↔ code** : l'audit est un registre majoritairement « prévention » / « non confirmé » (63 confirmés sur 180). Le code reflète bien cette humilité : `UnavailableAdapter` refuse toute mutation tant que la sonde n'est pas implémentée, `capabilities.json`/`support-matrix.json` existent, les tests de contrat mockent les quatre cibles. Mais je constate que beaucoup de mitigations listées ne sont **pas implémentées** : restauration des panneaux KDE (#87–91), hot-reload config (§4.3), safe-mode N1/N2 poussé par le superviseur (TODO #4), etc.

3. **Examen du code `island.plm` / `island.luau`** : la qualité d'ingénierie est remarquable sur la forme (unités en %, règles des `let`/`prop`, mesures au pixel, pièges documentés en commentaires). Mais je repère des fragilités structurelles : double source de vérité pour le span du titre, `sys.call` non protégé par `pcall` dans `dismiss_row` alors que `clear_notes` l'est, `fact.motion.reduced` jamais initialisé ni ponté, `settings_btn` déclaré en `box` et non en `zone box` (contradictoire avec la passe 15 qui prétend le clic fonctionnel), et un saut potentiel de la barre de progression à la pause (ancre MPRIS figée + `reanchor` sur `media.position`).

4. **Compromis arbitrés** : je n'ai pas demandé les 90 fichiers (temps de revue, redondance des modules Rust annexes). J'ai priorisé les trois documents + les fichiers qui portent le cœur du produit (scène, logique, contrat adaptateur, géométrie). Les scripts et l'app iced sont secondaires pour juger la cohérence d'ensemble : la spec décrit un système, l'état réel est un prototype shell.

#### 🔎 Avis franc

**Points forts réels** :
- Traçabilité exceptionnelle : passes numérotées, mesures au pixel reproduites, pièges outillés documentés (`--say`, `--record`, store de facts global, slot LISTENER unique, `right_click_quits`). C'est le meilleur niveau de documentation de bugs que j'aie vu sur un projet de cette taille.
- Le contrat `CompositorAdapter` (snapshot/suspend/restore/workspaces, `UnavailableAdapter` refusant les mutations non sondées) est sain et conforme à l'esprit de l'audit : aucune capacité fantôme n'est déclarée.
- La géométrie (unités %, un seul arrondi à la frontière de rendu, bornes de validation, repli par nom puis primaire) est bien pensée et testée.
- Des décisions de robustesse sont excellentes : extrapolation MPRIS par `os.clock()` (le `Position` MPRIS figé entre signaux est un vrai piège), lissage de `color_avg` pour ne pas animer des géométries/opacités à 10 Hz, `pcall` sur `notifications.clear`.

**Points faibles réels** :
- L'écart fonctionnel avec la spec est **massif** : pas de pointes SDF, pas de dock réel (§7 est une maquette jamais chargée), pas de launcher unifié circulaire (§7.2), pas de paroles LRCLIB branchées sur l'île (le module Rust existe, la scène non), pas de règles de skip, pas de mode performance, pas de restauration panneaux KDE. Le projet est un **socle shell + lecteur + notifications**, pas « l'environnement post-install Bedrock Linux » de la spec.
- L'app Paramètres (iced) est **déconnectée de l'île vivante** : elle écrit la config, mais `island.luau` ne watch que `files:state/colors.json` et `notifications`. Le P1 « brancher les Paramètres sur l'île » est resté au statut d'axe, donc une bonne partie de §4.3/§15.14 est cosmétique.
- Le safe-mode est semi-câblé : la cascade N1/N2 existe dans la scène `safe-mode.plm`, mais le superviseur/CLI ne pousse jamais `enter_n1`/`enter_n2` (TODO #4). Le filet central de la spec (§4.1) n'est donc pas démontré.
- La dépendance à pleamar 0.4.31, jeune et à l'API mouvante, est documentée mais reste un risque structurel : les nombreux « mesuré sur 0.4.31 » (ex. `right_click_quits`, `zone path` press+scroll, slot LISTENER) sont des contournements de runtime qui peuvent casser à chaque mise à jour.

**Ce qui me semble bancal/surestimé** :
- La fiche « Current State: V1 Dev » vend un produit « builds clean, 216 tests, banc 91 ok » — exact, mais ce périmètre est étroit par rapport aux ambitions de la spec. Le risque est de donner l'impression d'un projet quasi terminé alors que le cœur (dock, launcher, paroles, intégrations natives réelles, restauration KDE, Paramètres vivants) reste à écrire.
- Le hack `on press right hit_haut { }` pour neutraliser `right_click_quits` est ingénieux mais fragile : il repose sur une règle vide dont la seule présence change un booléen à la compilation. Un `--check` ne prévient pas si quelqu'un supprime la règle un jour par « nettoyage ».

#### 🐛 Failles observées

- **Non-protection de `sys.call("notifications.dismiss", …)`** (`shell/island.luau`, handler `dismiss_row`) : contrairement à `clear_notes`, pas de `pcall`. Or la passe 15 a prouvé que `sys.call` en échec **lève une erreur Luau** (`logic_luau.rs:1277`). Si le hub notifications tombe entre deux clics, le handler peut planter/muter la logique.
- **`fact["motion.reduced"]` n'est défini nulle part** (ni déclaré dans `island.plm`, ni écrit par un pont config) : la condition `fact["motion.reduced"] == 1` du défilement est donc toujours fausse → l'option « réduire les animations » (§15.14, #141) est **inerte** tant que l'axe P1 (watcher config) n'est pas implémenté.
- **`box settings_btn` n'est pas une `zone`** (`shell/island.plm`) : les règles `on press settings_btn while expanded` supposent que la box est une zone interactive. Or toutes les autres cibles de press de la scène sont des `zone path`/`zone box`. Soit `box` nommée + `cursor` crée bien une zone (à vérifier dans la doc pleamar), soit le clic Paramètres ne fonctionne que par `--say` et la passe 15 n'a pas été rejouée sur la forme actuelle.
- **Saut de barre de progression possible à la pause** (`shell/island.luau`, `on("fact:media.playing")`) : le `reanchor(fact["media.position"])` utilise la position MPRIS **figée** (piège documenté : `mpris.rs:186,198-230` ne relit `Position` que sur signal). Si le lecteur publie playing=false sans signal `Seeked`/position, la barre peut reculer à une position périmée au lieu de se figer sur la position extrapolée.
- **Double source de vérité du span de titre** : `island.plm` calcule `title_span` dans la scène, `island.luau` recalcule `current_span()` avec ses facts pontés. Toute modification de l'un (changement de marge, de fondu) sans l'autre désynchronise la boucle — le harnais `test_moteur_titre.sh` 14/14 ne couvre que l'état actuel, pas les évolutions.
- **`spawn("gdbus", {"monitor", …})` : parsing de sortie fragile** (`shell/island.luau`) : `string.find(line, "telephony.callReceived")` et `('callReceived'` dépendent du format exact de `gdbus monitor` (stdout vs stderr, guillemets). Le mode Appel n'a jamais été rejoué avec un vrai appel (TODO #8) : la chaîne est théorique.
- **Le tick 250 ms publie `text.media_time` même quand `anchor_time == nil`** : la branche `if anchor_time == nil` initialise puis **retourne**, donc `media_time` n'est pas mis à jour au premier passage ; la durée affichée reste `""` jusqu'au second tick. Mineur, mais visible (250 ms de vide au boot).
- **`Cargo.toml` racine : `repository = "https://example.invalid/islansia"`** : placeholder qui ne devrait pas figurer dans une release ; `rust-version = "1.63"` alors que les mesures sont faites en 1.65 (à clarifier dans `rust-toolchain.toml`).
- **Écart documenté assumé non re-testé** : `shell/island.plm` déclare `permissions { run: "gdbus monitor" }` (avec espace) ; si pleamar ne split que sur le premier mot (passe 15 : « premiers mots du process »), la permission pourrait être refusée. À vérifier au runtime, pas au `--check`.

#### 💡 Propositions

1. **Câbler le watcher de configuration Islansia dans `island.luau`** (sert §4.3 hot-reload, §15.14, #141) : réutiliser le pattern exact de `colors.json` (`sys.watch("files:"..CONFIG)` + `sys.ask(..., "json")`) et mapper `motion.reduced`, `spectrum.enabled/bands`, opacités 50/80, ordre des modes, `settings_open`. Coût : faible (copie d'un pont déjà prouvé), ~30 lignes de Luau + 1 déclaration de permission.
2. **Protéger tous les `sys.call` du hub notifications par `pcall`** (sert la robustesse §13.30 et la passe 15 piège 3) : `on("dismiss_row")` doit être symétrique de `clear_notes`. Coût : 2 lignes, aucun risque de régression.
3. **Déclarer explicitement `fact motion.reduced` dans `island.plm`** (ou le dériver d'un service/config) pour que la condition `== 1` soit signifiante, et ajouter un harnais qui vérifie qu'un `--say fact motion.reduced 1` gèle bien le titre (sert §15.14, accessibilité). Coût : 1 déclaration + 1 assertion au harnais.
4. **Ajouter une lecture initiale du fichier `state/colors.json` au démarrage** (sert §5 Color Engine) : `sys.ask` immédiat après `sys.watch` pour éviter l'état 0 au boot. Coût : 3 lignes.
5. **Unifier la source de vérité du span du titre** : faire publier par le `.plm` un fact unique `title_span_px` calculé dans la scène, et faire lire ce fact par le Luau au lieu de `current_span()` ; ou inversement (span calculé uniquement en Luau, ponté vers la scène). Sert le moteur du titre (passe 14) et la maintenabilité. Coût : refactor léger du pont `on change` + mise à jour du harnais.
6. **Vérifier puis corriger la zone `settings_btn`** : si `box` n'est pas une zone cliqueable, passer en `zone box` avec `show: expanded` + `cursor: pointer`, et ajouter un test d'injection dans `test_zones_clic.sh`. Sert §7.1 (boutons-panneaux) et évite un contrôle mort. Coût : 1 ligne + 1 assertion.
7. **Ré-anchorer la progression sur la position extrapolée au moment du passage en pause** (sert §6 Lecteur) : dans `on("fact:media.playing")`, si `playing==false`, utiliser `anchor_pos + (os.clock()-anchor_time)*rate` comme ancre au lieu de `media.position` figé. Coût : 2 lignes, élimine le saut en arrière.
8. **Implémenter la restauration KDE des panneaux (P1)** : snapshot `panels()` via `evaluateScript` (canal gdbus existant dans `kwin.rs`), restauration par sortie au stop/crash/uninstall, incapacité typée si l'API manque. Sert §4.1, #87–#91 — c'est le filet central de la cible KDE, aujourd'hui absent. Coût : adaptateur réel (effort moyen, TODO #3).
9. **Rejouer le mode Appel bout-en-bout** avec un vrai appel (ou `wlrctl` une fois installé avec accord) et **normaliser le parsing `gdbus monitor`** (stderr + variantes de quoting). Sert §6.4 priorité appel et retire la chaîne théorique. Coût : test manuel/script, pas de code.
10. **Étendre `test_moteur_titre.sh` en harnais générique Luau** (sert §20.5 unitaires) : assertions sur `dismiss_row` (avec hub absent → pas de crash), `media_cmd` (appel réel sur bus privé), et le futur watcher config. Coût : réutilisation du pattern sonde + bus privé déjà écrit.

#### 📊 Auto-évaluation /10

- Respect du cahier des charges : 8/10 — j'ai lu les 3 documents, audité 6 fichiers clés (scène, logique, contrat, géométrie), produit avis, failles référencées et propositions actionnables ; je n'ai pas tout lu (90 fichiers), mais le cœur produit est couvert.
- Faisabilité technique : 7/10 — les propositions 1–7 sont immédiates et à faible risque ; 8–10 exigent du runtime réel (KWin, appel KDE Connect) non automatisable aujourd'hui.
- Originalité / synergie : 7/10 — la redécouverte des failles s'appuie sur les pièges déjà documentés (bonne synergie), et la proposition 7 (ancre extrapolée à la pause) est un correctif original que le projet n'avait pas envisagé.

### 🏷️ Gemini 3.8 Flash (`google/gemini-3.8-flash`)

#### 🏷️ Identité
Google Gemini 3.8 Flash — `google/gemini-3.8-flash`

#### 🧠 Pensée / raisonnement
L'analyse de l'état d'Islansia requiert de confronter trois couches distinctes :
1. **La spécification théorique** (`architecture-pleamar.md`, l'audit des 180 risques `audit.md` et les déclarations de `spec.md` historique).
2. **Le contexte de développement réel** documenté dans `PROJECT_CONTEXT.md` (qui a clarifié qu'Islansia n'est pas le MMO de la spec user originale, mais un environnement shell Wayland post-install centré sur pleamar, avec une application de réglages en iced et un pont CAVA).
3. **Le code effectif** (`islansia.sh`, `kwin.rs`, `supervisor.rs`, `island.luau`, `islansia-settings`, etc.).

Dans ce cadre :
- **Identification des contraintes majeures** : pleamar 0.4.31 impose des contraintes sévères de runtime (ordre d'affichage impératif, limitations Luau sandbox sans `io`/`os` générique, comportement partagé du store de facts en multi-écran `screens: each`, interdiction de bloquer le thread graphique, gestion des événements sortants avec syntaxe stricte `->`).
- **Arbitrages & compromis** :
  - La spec exige une parité d'intégration native sur 4 compositeurs (Hyprland, KWin, Denial, pleamar-wm). Or, `kwin.rs` prouve que la suspension/restauration des panneaux Plasma (`config_suspend_restore`) est actuellement retournée en `Err(unsupported)` ! C'est une divergence directe avec le filet de sécurité §4.1 / risques #87–91 où Islansia est censé garantir qu'un crash ne laisse pas l'utilisateur sans barres KDE.
  - La déconnexion entre l'application Iced `islansia-settings` et la scène en temps réel : `islansia-settings` sauvegarde atomiquement dans `$XDG_CONFIG_HOME/islansia/config.json`, mais `island.luau` ne surveille que `state/colors.json` et les signaux MPRIS/Notifications/KDEConnect. Le hot-reload promis par le cahier des charges (§4.3) pour propager les modifications de géométrie, d'animation réduite (`reduced_motion`) ou d'opacités est rompu au niveau de la passerelle.
  - La chaîne du superviseur watchdog : `islansia.sh` implémente un `watchdog_loop` en bash avec calcul `bc` (N0/N1/N2), alors que `crates/islansia-core/src/supervisor.rs` possède un orchestrateur complet typé Rust (`RecoveryMachine`, `Supervisor`, gestion de signaux propre). Cette duplication logique entre script shell et crate core crée deux vérités de supervision.
- **Pistes écartées** :
  - Réécrire le dock complet en pleamar immédiatement : prématuré car l'exposition des fenêtres/workspaces côté adaptateur dépend d'abord de la stabilisation des capacités compositeur.
  - Tenter d'utiliser des shaders WGSL personnalisés dans le `.plm` : pleamar 0.4.31 ne les expose pas encore dans les scènes utilisateur ; le choix actuel de déporter le calcul OKLCH dans `islansia-cava` et d'injecter des composantes RGB lissées est le bon compromis technique pragmatique.

#### 🔎 Avis franc
Le projet présente une remarquable rigueur d'ingénierie inversée et empirique : les tests au pixel près, la documentation impitoyable des pièges du runtime pleamar dans `PROJECT_CONTEXT.md` (ordre de rendu écrasant TipSpectrum, `screens: each` partageant le fact store, latence des règles `on change`, comportement des zones d'input Wayland découpées en 5 tranches dans la passe 16) témoignent d'un travail de terrain exceptionnel. Le code Rust (`supervisor.rs`, `islansia-settings`) est propre, utilise `#![forbid(unsafe_code)]` et applique une stricte gestion d'erreurs typée sans `unwrap` sauvage.

Cependant, il existe un décalage substantiel entre les promesses du cahier des charges et l'implémentation opérationnelle :
1. **L'illusion du pont Paramètres ↔ Île vivante** : L'interface Iced est très complète, mais elle écrit dans le vide vis-à-vis du shell actif.
2. **KDE Plasma est en danger en cas de crash** : Présenté comme cible principale pleinement spécifiée, son adaptateur ne sait pas suspendre/restaurer les panneaux (`suspend_native_surfaces` retourne `unsupported`), violant le principe cardinal de ne pas dégrader la session hôte.
3. **Dichotomie Bash / Rust** : Le script `islansia.sh` duplique des pans entiers de la logique du `supervisor.rs` (détection de conflits, watchdog backoff, niveaux de cascade N1/N2), risquant des désynchronisations de comportement en production.

#### 🐛 Failles observées
- **Absence de pont de configuration dans la logique Luau (Rupture du hot-reload §4.3)** : `shell/island.luau` ne surveille jamais le fichier de configuration JSON (`config.json`) édité par `islansia-settings`. Les modifications de `reduced_motion`, d'opacité de fond (50/80%), de safe-area ou d'activation du TipSpectrum effectuées dans l'interface graphique ne sont pas répercutées dans les facts de la scène en cours d'exécution.
- **Incapacité de restauration des panneaux Plasma KWin (Risques #87–#92, Spec §4.1 & §15.11)** : Dans `crates/islansia-core/src/kwin.rs`, `suspend_native_surfaces` et `restore_native_surfaces` renvoient systématiquement `Err(self.unsupported("config_suspend_restore"))`. Si Islansia masque les panneaux KDE pour prendre le dessus et subit un crash non récupéré, l'utilisateur n'a aucune garantie de retrouver son environnement de bureau intact.
- **Duplication architecturale de la boucle de supervision (Spec §4.1)** : `islansia.sh` implémente `watchdog_loop` en Bash avec appel externe à `bc` et calcul manuel de backoff, alors que `crates/islansia-core/src/supervisor.rs` contient une machine à états complète (`RecoveryMachine`, `Supervisor`, `SingleProcess`, `ChildProcesses`). L'appel de supervision depuis le shell devrait déléguer à la CLI Rust au lieu de refaire une implémentation parallèle approximative.
- **Dépendance non documentée à l'outil `bc` dans `islansia.sh`** : `islansia.sh:launch_watchdog` vérifie `command -v bc`, mais `bc` n'est pas une commande POSIX garantie présente par défaut sur toutes les distributions minimales ou conteneurs de test, et cette exigence de calcul flottant n'est nécessaire que parce que le calcul de délai est fait en Bash plutôt qu'en Rust.
- **Délai hardcodé du mode Appel KDE Connect dans `shell/island.luau` (Passe 15)** : En l'absence de signal D-Bus de fin d'appel sur `org.kde.kdeconnect`, `island.luau` arme une minuterie fixe de 4 minutes (`after(240000, call_ended)`). Si un appel dure plus de 4 minutes, l'île revient au mode précédent en plein appel ; s'il dure 10 secondes sans `missedCall` (appel décroché puis raccroché), l'île reste bloquée en mode Appel pendant près de 4 minutes.

#### 💡 Propositions
1. **Câbler le Watcher de configuration dans `island.luau`**
   - *Cahier des charges* : Spec §4.3 (« Watcher du service de configuration Islansia → application à chaud sans redémarrage ») et Axe P1.
   - *Réalisation* : Ajouter dans `island.luau` un `sys.watch("files:config.json", ...)` lisant `$XDG_CONFIG_HOME/islansia/config.json` via `sys.ask("files.read", ...)` pour mettre à jour immédiatement `fact["motion.reduced"]`, les marges et les opacités.
   - *Coût* : Faible (environ 25 lignes de Luau, zéro coût CPU hors événement d'écriture disque).
2. **Implémenter la sauvegarde et restauration des panneaux KWin via D-Bus Scripting**
   - *Cahier des charges* : Spec §4.1 (KDE restauration panneaux), Audit risques #87–#91, Axe P1.
   - *Réalisation* : Exploiter `org.kde.PlasmaShell` / `org.kde.KWin.Scripting` via `gdbus` pour exécuter un script ECMAScript éphémère (`evaluateScript`) qui lit l'état `panels()` (id, screen, location, hiding) dans `suspend_native_surfaces` et restaure les propriétés lors de `restore_native_surfaces`.
   - *Coût* : Moyen (nécessite de tester la compatibilité du scriptlet KWin/Plasma 6.x sur session jetable KWin).
3. **Unifier la supervision en délégant `watchdog_loop` à `islansia-cli`**
   - *Cahier des charges* : Spec §4.1 (Watchdog permanent) et Architecture §2.
   - *Réalisation* : Remplacer la fonction Bash `watchdog_loop` dans `islansia.sh` par une commande CLI Rust `islansia supervisor --watch` qui instancie le `Supervisor<SingleProcess>` déjà unitairement testé et prouvé dans `crates/islansia-core/src/supervisor.rs`.
   - *Coût* : Faible (supprime la dépendance à `bc` dans le script shell et élimine la duplication de code).
4. **Détection d'état d'appel KDE Connect bidirectionnelle**
   - *Cahier des charges* : Spec §6.4 & §14.7 (Mode Appel prioritaire).
   - *Réalisation* : Plutôt que de dépendre du seul signal passif `callReceived` avec un timer arbitraire de 4 minutes, sonder périodiquement (toutes les 5 s pendant l'état actif) l'état de l'interface telephony via `gdbus call --session --dest org.kde.kdeconnect ...` ou écouter les changements de propriétés de l'appareil distant pour clore l'état dès la fin réelle de la communication.
   - *Coût* : Faible (quelques lignes de script Luau pour le polling de garde).

#### 📊 Auto-évaluation /10
- Respect du cahier des charges : 8.5/10 — L'architecture socle, la cascade de sécurité N0/N1/N2, le Color Engine OKLCH et l'UI du lecteur sont fidèles et mesurés, mais les panneaux KDE et le hot-reload de configuration restent inachevés.
- Faisabilité technique : 9.5/10 — Les solutions proposées réutilisent les briques déjà éprouvées dans le dépôt (patterns `sys.watch`, scripts D-Bus KWin existants dans `session_jetable.sh`, supervisor Rust prêt à l'emploi).
- Originalité / synergie : 9.0/10 — L'élimination du code shell redondant au profit des structures Rust typées renforce directement la robustesse exigée par les 180 points d'audit.

### 🏷️ Claude Fable 5.1 (`anthropic/claude-fable-5.1`)

#### 🏷️ Identité
Claude Fable 5.1 — `anthropic/claude-fable-5.1`

#### 🔎 Avis franc

**Points forts réels.** La discipline de preuve est exceptionnelle pour un projet de cette taille : chaque correctif visuel est mesuré au pixel, chaque piège pleamar est cité avec `fichier:ligne` du runtime amont, les régressions ont un harnais (`test_moteur_titre.sh` 14/14, `test_zones_clic.sh` 3/3), et le noyau Rust est propre (`#![forbid(unsafe_code)]`, 0 `unwrap` hors tests, clippy `-D warnings`, erreurs typées `Unsupported` plutôt que faux succès). `supervisor.rs` et `safe_mode.rs` sont de la vraie ingénierie : machine à états testée avec des processus réels, aucun zombie, roue figée refusée tant que le vide n'est pas confirmé. L'audit des 180 risques est honnête (il dit lui-même que 180 lignes ≠ 180 bugs) et la spec a bien été respectée sur ses règles non négociables (§20.1 : rien de privé dans les logs, aucune installation silencieuse, jamais de snapshot restauré).

**Points faibles réels.** Il y a un écart majeur entre « ce qui est testé » et « ce qui est câblé ». La cascade N1 est superbement testée en isolation mais, en production, `islansia-cli safe-mode` instancie `UnavailableAdapter`, l'inventaire n'est jamais `Present` (personne n'appelle `record_present`), et le `GenerationStore` n'est alimenté par aucune commande (install/update refusent). Résultat : en vrai, N1 est toujours épuisé et tout crash répété finit en N2. De même `privacy::DebugReport` (Super+B) n'a aucun appelant hors tests, `media.rs` (extrapolation, skip, sélection du lecteur) n'a aucun consommateur — le Luau réimplémente la même logique sans test unitaire. Le watchdog existe DEUX fois (Rust testé, bash non testé et buggé, voir plus bas). Enfin la spec §6 (SDF, bulle détachée, paroles LRCLIB, pointes) reste largement devant l'implémentation ; `docs/VALIDATION.md` le documente, mais `PROJECT_CONTEXT.md` surestime (« N1/N2 essentiellement fait »).

**Bancal / surestimé.** `PROJECT_CONTEXT.md` contient des résidus hallucinés d'un autre projet (« NOT an MMO voxel game », « Audio MP3 + sprite rendering », « docs/user/spec.md » absent de l'arbre) et des compteurs de tests incohérents entre sections (12 vs 14 settings, 205 vs 216). Pour un document déclaré « à relire à chaque message », c'est du bruit qui finira par induire une IA en erreur. Le fait que `islansia.sh doctor` affiche `accepted_only_after_version_verification` alors qu'aucune vérification de version pleamar contre `versions.lock` n'est faite est symptomatique : la promesse dépasse le code (contraire à §20.1 r.4).

#### 🐛 Failles observées

- **N1 inopérant en production** — `crates/islansia-cli/src/main.rs::safe_mode` : `UnavailableAdapter::new(...)` au lieu de `adapter_factory::from_detection` ; aucun code n'appelle `PreexistingRecord::record_present` ni `GenerationStore::stage/activate` hors tests. La route « restaurer la config utilisateur » (§4.1, #87–91) ne peut jamais réussir ; la cascade réelle = toujours N2.
- **Watchdog bash cassé par `exec`** — `islansia.sh::safe_mode` fait `exec "$executable" safe-mode` ; appelé via `safe_mode || true` dans `watchdog_loop`, le shell est remplacé : les lignes `level=N2`/retour ne s'exécutent jamais, et un échec de `check_no_shell_conflict` sort en code 2 sans journal. Double machine à états (bash non testé vs `supervisor.rs` testé) : viole « une seule autorité » (§15.10, anti-choix §18.2).
- **Watchdog sans readiness** — `watchdog_loop` ne réutilise pas `wait_ready` : un pleamar vivant mais qui ne compose jamais est « sain » ; `launch_shell`, lui, vérifie `hello describe`.
- **Silence ≠ énergie nulle** — `shell/island.luau::hex_to_energy` dérive `color_avg` de la **luminance des hex** alors que `islansia-cava::energy_to_hex_oklch` impose un plancher `MINIMUM_LUMINANCE = 0.08` (linéaire ≈ 0.31 gamma). En silence, `color_avg` ≈ 30, pas 0 : le glow (`color_avg*0.04%`) et les pastilles ne retombent jamais à zéro, contrairement à la règle « Mode silence » de PROJECT_CONTEXT et §5.
- **Zones Color Engine symétriques** — `crates/islansia-cava/src/main.rs::bands_to_colors` : `top_left == top_right` (`bands[1..=3]`), `bot_left == bot_right` (`bands[11..=15]`), seul le terme `left/right` à 30 % diffère. Le parcours « serpent » de §5 (bandes 1–5 haut, 6–11 flancs, 12–16 bas) n'est pas respecté ; les 4 facts zone sont quasi redondants.
- **Pipeline OKLCH dupliqué** — le docstring de `islansia-cava` annonce `islansia-core::color::token_from_energy`, mais le code réimplémente la matrice OKLCH et la bissection à la main : dérive garantie entre `color.rs` (testé, 153 tests) et le binaire réellement exécuté.
- **Instances CAVA concurrentes** — `islansia-cava` écrit `$TMP/islansia-cava/cava.conf` et `.colors.json.tmp` à chemins **fixes**, sans verrou ni pidfile ; 4 orphelins constatés (passe 15) → courses sur le `rename`, couleurs alternées. Aucun heartbeat/relance (#2), aucun payload « silence » écrit à la mort de CAVA : le dernier JSON reste figé, l'île garde une couleur périmée. Contradiction avec PROJECT_CONTEXT (« nom unique `cava-<pid>-<compteur>` » — c'est `cava_bridge.rs`, pas le binaire livré).
- **Timer 60 Hz permanent** — `every(16, advance_scroll)` tourne tant que le titre déborde, même en mode Horloge/Notifications et en compact, où le titre n'est pas rendu ; viole §20.3 étape 9 (« arrêt quand invisible ») et #142.
- **`sys.call` sans `pcall`** — `on("dismiss_row")`, `on("media_cmd")`, `on("seek_to")` : la découverte 3 de la passe 15 établit qu'un `sys.call` en échec LÈVE une erreur Luau ; seul `clear_notes` est protégé. Un lecteur disparu pendant le clic (#145) fait planter le handler.
- **Logs de debug en production** — `shell/island.luau` : `log("island dbg: clear recu")`, `log("island dbg: clear pcall ok=", …)`.
- **Mode Appel sans relance** — `spawn("gdbus monitor …")` : si `kdeconnectd` démarre après l'île ou redémarre, le callback d'exit ne relance rien → mode appel mort jusqu'au prochain `pkill pleamar`.
- **`motion.reduced == 1`** — comparé à un nombre alors que la spec pleamar (facts booléens, passe 15 découverte 5) suggère un booléen ; si `motion.reduced` est `true`, la réduction des animations n'est jamais honorée (§10, §16 accessibilité). À vérifier par sonde.
- **Interface KWin probablement fausse** — `crates/islansia-core/src/kwin.rs` interroge `virtualDesktops`, `desktopNames`, `currentDesktop` et appelle `SetCurrentDesktop`. L'interface `org.kde.KWin.VirtualDesktopManager` que je connais expose `desktops` (`a(iss)`), `current` (`s`), `count`, `rows` et la bascule par écriture de la propriété `current`. Les tests ne mockent que le runner : un échec réel tombe silencieusement en `Unknown` (ce que le banc ne distingue pas). À introspecter (`gdbus introspect`) avant de maintenir `focus-workspace` dans le CLI.
- **Paramètres fantômes** — `config.rs` : `thumbnail_width/height` validés à exactement 320×180 (réglage qui n'accepte qu'une valeur, §15.10), `Language`, `ThemeSettings.active`, `SpectrumSettings.bands` (cava hardcode 16), `OpacitySettings` (scène hardcode 50/80) : écrits par l'app, jamais lus (P1 reconnu mais la liste exacte manque).
- **`migrate` tronque** — `as_u64().unwrap_or(0) as u32` : `schema_version: 4294967296` devient 0 → migré comme v0 au lieu d'être refusé comme futur.
- **Redaction partielle** — `privacy::redact_text` travaille mot par mot : `title=Ma Chanson` ne masque que `title=Ma` ; les chemins hors début de mot (`cwd=/home/…` est couvert par `starts_with("/")`? non : le mot est `cwd=/home/x`) passent. Le test ne couvre que des valeurs sans espace.
- **Super+B non câblé** — `islansia.sh debug-report` exécute `cli detect` ; `DebugReport`/`to_markdown` n'ont aucun appelant hors tests (§4.1, §15.14.4).
- **Conflit NotificationServer non vérifié au lancement** — l'île prend `org.freedesktop.Notifications` (passe 15) mais `check_no_shell_conflict` ne teste pas le propriétaire actuel du nom (#26, #102) ni ne prouve la récupération par Plasma au stop.
- **Store de facts global entre copies `screens: each`** — connu, non corrigé : sur deux sorties de largeurs différentes, la vitesse/fenêtre du titre et `title_clip_px` sont ceux de la dernière copie écrivaine (#138/#139, §18.1 pt 5).
- **CI incomplète** — `.github/workflows/ci.yml` : pas de `cargo test` sur `islansia-cava`, pas de `--check dock-maquette.plm`, shellcheck sur 2 scripts sur 5, harnais titre/zones absents.
- **Spec §6 non couverte** — paroles LRCLIB (`lyrics.rs` sans client ni UI), cercle privacy, KDE Connect/compteur de MAJ en mode Horloge, bulle détachée ≈10 px (`GeometrySettings.attach` ignoré par la scène), skip-rules (modèle Rust prêt, zéro câblage).
- **Documentation** — `PROJECT_CONTEXT.md` : résidus « MMO voxel / sprites », `docs/user/spec.md` inexistant, compteurs de tests divergents (12/14 settings, 205/216).

#### 💡 Propositions

1. **Un seul superviseur (§4.1, #153)** — supprimer `watchdog_loop` bash ; ajouter `islansia supervise` (Rust) = `Supervisor<SingleProcess>` + readiness par `pleamar --say hello describe` (porter `wait_ready`) + à N1 appel direct de `run_n1`, pas d'`exec`. `islansia.sh launch` devient un wrapper fin. Faisable immédiatement, ~300 lignes, retire du code bash non testé ; perf nulle.
2. **Rendre N1 réel (§4.1, #87–91, étape 11)** — `KwinAdapter::suspend/restore_native_surfaces` via `plasmashell /PlasmaShell evaluateScript` : snapshot JSON de `panels()` (id, screen, location, hiding, height, config) → `record_present` au launch, réconciliation **par sortie** au restore, validation `panels()` après coup ; CLI `safe_mode` → `adapter_factory::from_detection`. Coût moyen (session KDE réelle requise), risque contenu par l'incapacité typée si l'API diffère.
3. **Alimenter les générations (§4.2)** — à chaque `launch`, `stage(shell/)` + `activate` avec health check = `--check` + readiness ; conserver N générations (`config.generations.keep`). Donne enfin des candidats à `rollback_with_health_check`. Faible coût, réutilise `generation.rs` existant.
4. **Color Engine honnête (§5, #2, #18)** — (a) cava publie `energy_avg` = moyenne des 16 bandes normalisées ; le Luau cesse de dériver l'énergie des hex ; (b) zones = vraies tranches du serpent (1–5, 6/8/10, 7/9/11, 12–16) ; (c) cava devient membre du workspace (ou dépendance de `islansia-core` avec feature) et appelle `color::token_from_energy` — une seule matrice OKLCH ; (d) lockfile `$XDG_RUNTIME_DIR/islansia-cava.lock` + conf/tmp nommés par pid ; (e) à la mort de CAVA, écrire un payload silence puis relancer avec backoff borné. Coût faible, supprime trois bugs et une duplication.
5. **Config → île vivante sans fantômes (§4.3, §15.10)** — `sys.watch("files:config.json")` dans `island.luau`, table de mapping explicite (`opacity.resting/active → island_op`, `animation.reduced_motion → motion`, `spectrum.enabled/monochrome → show/couleur des barres`) ; tout champ de `IslansiaConfig` sans consommateur est soit câblé soit retiré de l'app (thumbnails 320×180 → constante, pas réglage). Pattern déjà prouvé avec `colors.json`.
6. **Durcir le Luau (§11, #142, #145)** — `pcall` autour de chaque `sys.call` avec log technique ; timer de défilement créé seulement si `mode == 1` et titre rendu (`every` annulé sinon) ; `motion.reduced` testé `== true or == 1` ; relance de `gdbus monitor` avec backoff (après 5 s, max 60 s) ; purge des `dbg`. Une passe, zéro primitive nouvelle.
7. **Super+B réel (§4.1, #177)** — CLI `debug-report` → `DebugReport::new(versions depuis versions.lock + pleamar --version, capabilities, journal pleamar filtré)` → `to_markdown` → `wl-copy` avec timeout 2 s (#83) ; redaction renforcée : si une clé sensible apparaît, tronquer toute la **ligne** après la clé, et redacter `=/…` en milieu de mot. Tests de fuite avec espaces et chemins encapsulés.
8. **Introspection KWin avant usage (#91)** — à la construction, `gdbus introspect --dest org.kde.KWin --object-path /VirtualDesktopManager` ; parser les noms réels (`desktops a(iss)`, `current s`) ; `focus_workspace` écrit `Properties.Set current` si présent, sinon `Unsupported` typé. Ajouter au banc jetable une assertion « Workspaces == Available sur KWin » pour que l'échec silencieux devienne rouge.
9. **Multi-écran sans store partagé (#138/#139)** — une instance pleamar **par sortie** (`--screen <nom>`) lancée par le superviseur Rust (table sortie→PID, hotplug via `wlr-output`/KScreen D-Bus) plutôt que `screens: each` ; facts strictement par instance, vitesse px/s exacte partout, et la mort d'une île ne touche pas l'autre. Coût moyen (orchestration), mais lève une limite structurelle documentée depuis la passe 13.
10. **CI complète (§16, P2)** — jobs : `cargo +stable test` islansia-cava, `--check` des 3 scènes, shellcheck des 5 scripts, `grep -n 'dbg\|io\.open' shell/*.luau` interdit, exécution du harnais titre/zones avec le pleamar construit (Xvfb/weston headless si disponible, sinon marqué `skipped` explicite). Coût faible.
11. **Paroles LRCLIB en service Rust (§6.5, #34, #147–148)** — `islansia-lyrics` écrit `files:state/lyrics.json` (ligne courante/voisines, état `synced|plain|none`) à partir de `media.rs::PositionEstimator` + `lyrics.rs` (cache LRU 500 Mo, TTL d'échec, `Retry-After`) ; la scène consomme par le même pont `sys.watch` que les couleurs ; masquage au lock via `privacy::lock_visibility`. Réutilise trois modules Rust aujourd'hui morts ; coût moyen.
12. **Hygiène documentaire (§20.1 r.3, r.4)** — purger les résidus hallucinés de `PROJECT_CONTEXT.md`, unifier les compteurs, étiqueter chaque TODO « câblé / testé isolément / non câblé » (N1, Super+B, media.rs), et faire vérifier `pleamar --version` contre `versions.lock` dans `doctor` avant d'afficher `accepted_only_after_version_verification`. Coût trivial, gain élevé pour toute IA suivante.

#### 📊 Auto-évaluation /10
- Respect du cahier des charges : 8/10 — les trois points (avis, failles sourcées, propositions) sont couverts avec références fichier/section ; une faille (interface KWin) reste une hypothèse à confirmer par introspection.
- Faisabilité technique : 8/10 — toutes les propositions réutilisent des modules ou des ponts déjà prouvés (supervisor.rs, generation.rs, pattern `sys.watch`) ; seules 2 et 9 exigent une session KDE réelle.
- Originalité / synergie : 7/10 — la valeur vient surtout d'avoir relié « testé » et « câblé » (N1, Super+B, media.rs morts) et proposé une instance par sortie ; les autres idées sont des consolidations plutôt que des inventions.

### 🏷️ Kimi K3 (`kimi/kimi-k3`)

#### 🏷️ Identité
MoonshotAI Kimi K3 — `kimi/kimi-k3`

#### 🧠 Pensée / raisonnement

Contraintes d'abord : lecture seule, quota de fichiers, isolation stricte — j'ai donc arbitraire ma couverture : socle exécuté (`islansia.sh`, `island.luau`, CLI), modules de sécurité (`safe_mode`, `supervisor`, `generation`, `adapter` + adaptateurs KWin/Hyprland, `detection`), modules métiers testés (`media`, `lyrics`, `privacy`, `config`), ponts CAVA (les deux), CI et banc de session. Non lus : `island.plm` (52 Ko, pourtant central), l'app Paramètres (43 Ko), `geometry.rs`, `plugin.rs`, `atomic.rs`, `color.rs`, `hyprland.rs` — je m'interdis de m'y prononcer en fait, sauf par inférence croisée depuis PROJECT_CONTEXT (je le dis quand c'est le cas).

Cheminement : (1) vérifier la cohérence des trois documents entre eux — elle est bonne, l'audit classe honnêtement ses 180 entrées et PROJECT_CONTEXT dit noir sur blanc « ce n'est PAS le jeu de la spec » ; (2) vérifier la cohérence code↔PROJECT_CONTEXT — c'est là que ça se gâte : le contexte décrit fidèlement ce qui *tourne* (scène, passes 10→17, banc), mais **tait trois modules Rust pleinement testés et pourtant non câblés** (`media.rs`, `lyrics.rs`, `DebugReport`), ainsi que quatre bugs concrets que j'ai trouvés en lisant le code « de confiance » ; (3) hiérarchiser : séparer les écarts *déclarés* (dock maquette, panneaux KDE, hot-reload config — tous assumés dans les axes P1/P2) des écarts *non déclarés*, qui sont les vrais résiduels d'audit. Pistes écartées : audit pixel de `island.plm` (pas lu — quota), évaluation de l'app iced (non lu), re-run des 216 tests (pas d'exécution disponible) — je m'en tiens à la lecture statique et je le déclare.

#### 🔎 Avis franc

**Points forts réels, rares à ce niveau sur un projet perso :** discipline de mesure exceptionnelle (chaque bug des passes 10→17 est diagnostic *avant* correctif, avec captures, sondes et chiffres) ; socle de sécurité de qualité professionnelle — générations atomiques avec re-hash SHA256 complet avant bascule, refus des liens symboliques dans le payload, pointeur tronqué refusé sans faux succès, tolérance aux temporaires orphelins, `PreexistingRecord` en 0600 écrit une seule fois, roue figée derrière `PLEAMAR_NO_RELAUNCH` et double variable d'environnement ; détection conservatrice (Unknown ≠ absent, conflit shell par session avec économie du PID réutilisé via start-time `/proc`) ; banc de session jetable avec sentinelles hashées sur les vrais chemins utilisateur — c'est du niveau « infrastructure de distro ».

**Points faibles réels :** l'écart spec↔code est énorme et ne doit pas être minimisé par l'honnêteté du contexte — dock (§7) maquette seule, launcher unifié (§7.2) absent, widgets (§8) absents, plugins/mods (§9) refusés, paroles LRCLIB (§6.5) sans aucun client réseau (le dépôt n'a *aucun* code réseau), catégories Système/Hyprland de l'app (§15.5-15.6) inexistantes. Sur la cible principale (KDE), le filet de sécurité central de §4.1 — restaurer les panneaux — n'existe pas (`suspend_native_surfaces` = `Unsupported`), et pire : la CLI `safe-mode` utilise *toujours* `UnavailableAdapter`, donc même implémentée, la restauration native ne serait jamais appelée. Le plus gênant intellectuellement : `media.rs`, `lyrics.rs` et `privacy.rs` (skip rules avec `TrackId`+`CanSeek`, estimateur borné, caches LRU/TTL, `RetryPolicy` respectant `Retry-After`, rapport Super+B redigé) sont **testés mais raccordés à rien** — la scène refait l'extrapolation de position en Lua sans garde `TrackId` (#146 contourné), et `islansia.sh debug-report` est un alias de `detect`. Enfin l'app Paramètres écrit une config que l'île ne regarde jamais : §4.3 est à moitié câblé, l'app est décorative sur l'île vivante. Ce sont des modules morts qui donnent une illusion de couverture spec — exactement ce que §20.1 r.4 interdit (« jamais déclarer supporté sans preuve » : ici c'est l'inverse, du testé-non-branché).

#### 🐛 Failles observées

- **`crates/islansia-cli/src/main.rs` (`safe_mode()`) : la cascade N1 utilise `UnavailableAdapter::new(...)` au lieu de `adapter_factory::from_detection()`** — la route 1 « restauration de la config préexistante » est donc *morte en production* par construction ; même un adaptateur KWin complet ne serait jamais invoqué. Testée seulement avec `MockAdapter`/`UnavailableAdapter`, donc verte.
- **`crates/islansia-core/src/cava_bridge.rs` (`start_bridge`) : le buffer retourné n'est jamais celui que le thread écrit** — la closure crée son propre `ColorBuffer` local (avec `let _ = buffer;` et un commentaire qui l'admet), `read_loop` écrit dedans ; la fonction retourne un *autre* buffer créé après le spawn. API publique piégée, silencieuse. Le runtime réel utilise le binaire JSON, d'où l'invisibilité du bug.
- **`crates/islansia-cava/src/main.rs` : config temporaire à chemin fixe** (`tmpdir.join("cava.conf")`) — le pont *core* a appris le nom unique par PID (`cava-<pid>-<compteur>.conf`, commentaire « flaky sous cargo test parallèle ») mais le binaire standalone a réintroduit le bug ; deux instances concurrentes (PROJECT_CONTEXT documente des orphelins multi-bacs à sable) s'écrasent mutuellement la config. Nettoyage aussi absent sur le chemin d'échec de spawn.
- **`crates/islansia-cava/src/main.rs` (`bands_to_colors`) : `top_left` et `top_right` lisent le MÊME intervalle `bands[1..=3]`** (et `bot_left`/`bot_right` tous deux `bands[11..=15]`) — les deux zones hautes ne diffèrent que par le blend 30 % des tranches latérales ; en audio symétrique, couleurs identiques. Copier-coller probable, contraire à §5 (zones distinctes le long du serpent). Aucun test ne pin la distinction.
- **Duplication du pipeline OKLCH** : `energy_to_hex_oklch` recopie `islansia-core::color` (conversion + bisection de luminance) au lieu de dépendre de la crate — deux vérités pour le garde-fou accessibilité §5, avec `islansia-cava` exclu du workspace (prétexte « compile en stable » boiteux : MSRV 1.63 = stable), donc ses 9 tests et son clippy sortent du gate.
- **`islansia.sh` (`watchdog_loop`) : toute sortie compte comme crash** (y compris code 0 / SIGTERM d'un `stop` propre) → relance en boucle ; **course stop/watchdog** : le watchdog réécrit `pleamar.pid` après que `stop_shell` ait lu l'ancien enregistrement → `{"stopped":true}` affiché pendant que l'île repart, sans verrou ni flag d'arrêt. Et **`safe_mode()` fait `exec`** : dans la boucle watchdog, `level=N2`, le message « N1 épuisé » et `return 1` sont du code mort (jamais atteints après `exec`).
- **`islansia.sh` (`doctor`)** affiche `{"scene_syntax":"accepted_only_after_version_verification"}` **sans jamais vérifier** la version de pleamar contre `versions.lock` (seul le banc le fait) — sortie trompeuse, contraire à l'esprit §20.1 r.4.
- **`islansia.sh` : `debug-report` est un alias de `detect`** — le rapport Super+B de §4.1 (markdown, versions, mods, logs filtrés, presse-papier) n'existe pas ; `privacy.rs::DebugReport` avec sa redaction testée est **inutilisé** par la CLI.
- **§4.3/§10 non câblés** : `island.luau` ne `sys.watch` que `colors.json` et `notifications` — jamais le fichier de config écrit par l'app Paramètres ; les réglages opacité/mouvement réduit/spectre de `config/default.json` sont des boutons morts (`theme.minimum_luminance` pareil : color.rs utilise un `0.08` en dur).
- **§6.5/#146 contournés** : `seek_to` en Lua appelle `sys.call("media.seek", target)` sans vérifier `CanSeek` ni le `TrackId` courant — toute la protection testée de `media.rs::validate_seek` est hors circuit ; les skip rules (§6.5) et le `ActivePlayerSelector` (#14) n'ont aucun consommateur.
- **`HyprlandAdapter::probe` n'est jamais appelé** par `adapter_factory::from_detection` → `snapshot()` renvoie `Unsupported` tant que personne ne sonde ; incohérent avec `KwinAdapter` qui sonde dans son constructeur. Connu (TODO #3) mais non listé comme *bug* de factory.
- **`shell/island.luau` : logs de debug oubliés** `log("island dbg: clear recu")` / `clear pcall ok=…` (passe 15) — bruit en production, contraire à la règle de journalisation du projet ; le handler `on("safe_mode")` est mort tant que le superviseur ne pousse pas l'événement (reste de TODO #4, admis).
- **`capabilities.json` : `"wayland_outputs": "DP-3, DP-3"`** (doublon) — sortie clonée réelle ou parseur `detection.rs` qui mélange deux blocs `xdg_output_v1` ; à revérifier, l'évidence n'est pas fiable (#8 : mapping par nom, pas par index).
- **Dérive documentaire** : PROJECT_CONTEXT « Key Files » dit encore « fond `coal` 94 % » alors que la passe 15 l'a remplacé par `island_op` 50/80 — double vérité interne au document d'autorité (ironie : §13 règle « une seule autorité »).
- **Écart §15.2/#144 non déclaré** : le pont CAVA écrit `colors.json` sur disque ~10×/s (lissé à 100 ms) — le « domaine rapide en mémoire » de la spec passe par le disque et le polling mtime du watcher pleamar (#129). Pragmatique sous 0.4.31, mais c'est l'anti-choix documenté, il mérite une ligne dans VALIDATION.md.
- **`PreexistingRecord::write`** : check-then-write (TOCTOU) entre `symlink_metadata` et l'écriture atomique — deux `confirm-empty` concurrents peuvent tous deux réussir ; un `create_new(true)` règle ça.
- **`config.rs`** : rejet dur `dock.thumbnail_width != 320` rend le réglable inutile ; `AutoUpdatePolicy` ne contient que `None` — soit fixer, soit retirer les champs.
- **CI (`.github/workflows/ci.yml`)** : `islansia-cava` non testé/compilé, shellcheck limité à 2 scripts sur 5 (`session-manuelle.sh`, `test_moteur_titre.sh`, `test_zones_clic.sh` exclus), `dock-maquette.plm` non `--check`é — admis en P2 mais c'est du périmètre qui part en prod sans gate.

#### 💡 Propositions

1. **Brancher `safe_mode()` sur `adapter_factory::from_detection()`** (§4.1, TODO #4). Quelques lignes + test d'intégration avec `KwinAdapter` mocké ; coût : faible — et c'est le préalable absolu de toute restauration KDE, sinon la P1 « panneaux » serait une impasse même réussie.
2. **Câbler le watcher de config côté `island.luau`** (`sys.watch("files:…")` + mapping opacité/`motion.reduced`/spectre vers les facts, même chemin XDG que `IslansiaConfig::load`) (§4.3/§10, axe P1). Coût : moyen — alignement de chemin + assertions au banc ; rend l'app Paramètres réellement fonctionnelle avec un pattern déjà mesuré sain (`colors.json`).
3. **Faire passer `seek_to` par les gardes #146** : lire `media.can_seek` + ancrer le `TrackId` courant, refuser si piste changée — soit en Lua (1 handler), soit en exposant `media.rs::validate_seek` via un petit service (§6.5, risques #145/#146). Coût : faible ; ferme un trou fonctionnel avec du code déjà testé.
4. **Implémenter `debug-report` avec `privacy.rs::DebugReport`** (§4.1 Super+B) : versions, capacités, logs techniques redigés, markdown sur stdout (presse-papier optionnel). Coût : faible — la structure et ses tests existent ; remplace l'alias `detect` mensonger.
5. **Corriger `start_bridge`** (le faire déléguer à `start_bridge_with_buffer`) et **fusionner le pipeline OKLCH** : `islansia-cava` dépend d'`islansia-core` (ou extraction d'une crate `islansia-color`) — supprime la duplication bisection/garde-fou. Coût : faible ; fiabilise l'accessibilité §5 avec une seule vérité.
6. **Nom de config unique par PID dans `islansia-cava` + nettoyage sur tous les chemins de sortie** (reprendre la solution de `cava_bridge.rs`). Coût : trivial ; aligne le binaire sur la leçon déjà apprise.
7. **Corriger `bands_to_colors`** avec des tranches distinctes gauche/droite conformes au serpent §5, et un test pin `top_left ≠ top_right` sur rampe d'énergie. Coût : trivial + un test ; à valider visuellement une fois (une passe de capture).
8. **Watchdog : distinguer sortie propre (code 0/SIGTERM via `stop`) de crash** + mécanisme d'arrêt coordonné (fichier-flag `stop-requested` vérifié avant chaque relance, ou `flock` sur le PID file partagé) et suppression du `exec` mort dans la cascade (appeler la CLI en sous-processus). Coût : moyen — touche le cycle de vie, exige 2-3 scénarios neufs au banc (stop sous watchdog, stop pendant backoff, N1→N2) ; c'est le trou opérationnel le plus dangereux du socle.
9. **Sondage paresseux dans `HyprlandAdapter`** (sonder au premier `snapshot()`/`workspaces()` avec cache) et **test de contrat unique** (les scénarios de `adapter.rs::contrat_identique…`) exécutés contre `KwinAdapter` mocké et `HyprlandAdapter` fake-socket (§20.3 étape 2). Coût : faible-moyen.
10. **KDE panneaux, par incréments** (§4.1 règle KDE, #87-91/#167) : d'abord snapshot en lecture seule via `evaluateScript` (`panels()` : id, sortie, location, hiding, géométrie), restauration *read-only* vérifiée, puis écriture avec sauvegarde et réconciliation par sortie — jamais par index. Coût : élevé (le vrai chantier P1, session KDE réelle requise) ; proposition 1 est son préalable.
11. **Étendre la CI** : job `islansia-cava` (`cargo test` avec son lock), shellcheck des 3 scripts restants, `--check dock-maquette.plm` (§16 CI/CD, axe P2). Coût : faible.
12. **Hygiène** : retirer les `dbg` logs du Luau (garder la ligne `expanded` du banc derrière un fact), `create_new(true)` pour l'inventaire, fixer ou retirer les champs config morts, corriger la fiche « coal 94 % » → 50/80, faire vérifier par le banc le doublon `DP-3` (§13 #8, §20.1 r.10). Coût : trivial chacun, un seul commit.

#### 📊 Auto-évaluation /10

- Respect du cahier des charges : **7/10** — les trois documents relus et 24 fichiers inspectés sur l'ossature complète (socle, sécurité, CLI, ponts, CI, banc), mais `island.plm` et l'app Paramètres non lus (quota) : l'audit de la couche scène reste en partie par inférence depuis PROJECT_CONTEXT, déclarée comme telle.
- Faisabilité technique : **8/10** — chaque proposition est un diff incrémental coûté, la plupart réutilisent des patterns déjà mesurés du dépôt (watcher `files`, health-check génération, banc jetable) ; seule la #10 est un chantier lourd, volontairement découpée et conditionnée à la #1.
- Originalité / synergie : **7/10** — la valeur ajoutée du conseil ici n'est pas dans les gros axes déjà listés par le projet (P0-P3), mais dans la remise au jour des écarts *non déclarés* : modules testés-non-câblés, buffer scindé du pont CAVA, tranches dupliquées des zones, `exec` mort du watchdog — défauts invisibles aux gates actuels précisément parce que les gates eux-mêmes sont à trous.

### 🏷️ GPT-5.6 Luna (`openai/gpt-5.6-luna`)

#### 🏷️ Identité
OpenAI GPT-5.6 Luna — `openai/gpt-5.6-luna`

#### 🧠 Pensée / raisonnement

J’ai confronté les trois niveaux suivants :

1. **Le contrat fonctionnel** de `docs/spec/architecture-pleamar.md` : environnement post-installation complet, intégration de quatre cibles, restauration des surfaces natives, générations atomiques, Safe Mode N0/N1/N2, paramètres à chaud, dock, launcher, widgets, confidentialité et matrice de capacités.
2. **L’audit des 180 risques** de `docs/spec/audit.md` : il distingue correctement les bugs avérés, les préventions architecturales, les limites pleamar et les affirmations non confirmées. C’est un registre sérieux, mais une mitigation documentée n’est pas une fonctionnalité implémentée.
3. **L’état réel** décrit par `PROJECT_CONTEXT.md` et confirmé par les fichiers fournis : le projet possède un socle Rust assez avancé, une scène pleamar fonctionnelle et un début de supervision, mais reste très loin du produit complet décrit par la spécification.

J’ai privilégié les écarts vérifiables dans le code plutôt que les promesses ou les résultats de tests rapportés dans le contexte. Les tests unitaires démontrent surtout la cohérence des abstractions et des scénarios simulés ; ils ne démontrent pas encore la restauration KDE réelle, le comportement sur les quatre compositeurs, le lancement depuis une installation propre, ni le fonctionnement bout-en-bout du produit.

Le compromis principal est donc le suivant : il faut reconnaître les progrès réels du socle sans confondre **« architecture préparée »**, **« comportement simulé par mock »** et **« fonctionnalité livrée sur une session graphique réelle »**.

#### 🔎 Avis franc

Le projet est techniquement plus solide qu’un simple prototype : le découpage `core / CLI / settings`, les erreurs typées, l’interdiction de `unsafe`, les snapshots, la redaction des rapports, les tests de processus enfants et la volonté de ne jamais produire de succès fictif sont de bonnes décisions.

Le registre des risques est également meilleur que la moyenne : il classe explicitement les niveaux de preuve et évite plusieurs affirmations universelles abusives. Le code de supervision contient de vrais garde-fous : backoff, fenêtre de trois crashs, terminaison avec délai de grâce, collecte des enfants et distinction PID/démarrage dans le script.

Mais l’avis franc est que **le projet n’est pas actuellement Islansia au sens complet de la spec**. C’est un socle de shell post-installation avec une île pleamar, une application de paramètres partielle et des adaptateurs en cours. La spec décrit un environnement complet ; l’implémentation actuelle n’en livre qu’une fraction.

Les écarts les plus importants sont structurels :

- le Safe Mode réel ne restaure pas encore correctement l’environnement natif ;
- le watchdog shell est une seconde implémentation partiellement divergente du superviseur Rust ;
- l’intégration CI ne couvre pas tout le code réellement présent ;
- les commandes fondamentales `install`, `update`, `plugins`, `mods` et `uninstall` refusent explicitement d’agir ;
- le dock reste une maquette ;
- la restauration des panneaux KDE n’est pas implémentée ;
- la configuration de l’île n’est pas appliquée à chaud depuis l’application Paramètres ;
- les capacités natives ne sont pas certifiées sur les quatre cibles ;
- les écarts pleamar documentés — absence de shaders WGSL accessibles, TipSpectrum en boxes, intégration Color Engine déplacée — ne sont pas de simples détails visuels : ils modifient le contrat technique de la spec.

Le projet est donc **prometteur et discipliné, mais survendrait son niveau de maturité s’il se présentait comme conforme à 100 %**.

#### 🐛 Failles observées

- **Le Safe Mode CLI utilise toujours `UnavailableAdapter`.**  
  Dans `crates/islansia-cli/src/main.rs`, `safe_mode()` construit :
  ```rust
  let mut adapter = UnavailableAdapter::new(DetectionReport::detect().compositor);
  ```
  Puis il transmet cet adaptateur à `run_n1()`. La première route N1, `RestoreUserConfiguration`, appelle donc nécessairement une opération non disponible au lieu d’utiliser `adapter_factory::from_detection(&report)`. La restauration réelle des panneaux/surfaces natives ne peut pas réussir depuis ce chemin. Cela contredit `architecture-pleamar.md §4.1`, §4.1 KDE, et les risques #87–#92.

- **Le commentaire du Safe Mode promet une restauration qui n’est pas branchée.**  
  `safe_mode.rs` implémente correctement l’ordre conceptuel « configuration préexistante → génération valide → marea », mais le point d’entrée CLI empêche la première route de fonctionner. Les tests passent parce qu’ils utilisent `MockAdapter` ou vérifient explicitement des échecs avec `UnavailableAdapter`; ils ne prouvent pas la restauration native réelle.

- **Le watchdog Bash et le superviseur Rust sont deux machines de récupération divergentes.**  
  `crates/islansia-core/src/supervisor.rs` possède une machine testable avec `RecoveryMachine`, `Supervisor`, `ChildProcesses` et `SingleProcess`. `islansia.sh`, lui, réimplémente une boucle distincte dans `watchdog_loop()`. Cette duplication permet aux règles de dériver : le watchdog Bash ne réutilise pas les mêmes transitions, ne vérifie pas la readiness après relance et ne supervise pas les mêmes objets abstraits. Cela viole l’esprit de `architecture-pleamar.md §4.1` et le principe d’une stratégie de récupération unique.

- **Le watchdog Bash lance directement pleamar sans contrôle de readiness.**  
  Après chaque relance, `watchdog_loop()` attend uniquement la fin du processus :
  ```bash
  (cd -- "$SCENE_DIR" && exec pleamar --scene "$SCENE_FILE" --no-hud) &
  ...
  wait "$CHILD_PID"
  ```
  Il n’appelle pas `wait_ready()`, ne vérifie pas `hello describe`, ne confirme pas une première composition et peut donc considérer comme « relancée » une instance qui démarre mais n’affiche rien.

- **Le watchdog ne vérifie pas réellement la paire runtime/scène.**  
  Le code Bash traite pleamar comme un seul processus, ce qui peut être justifié par l’architecture actuelle de pleamar, mais la spécification exige de surveiller scène et runtime séparément lorsque cette distinction existe. Cette limitation doit être explicitement inscrite dans la matrice de capacités et non seulement commentée dans le code Rust.

- **Le passage N1 → N2 du watchdog est inconditionnel.**  
  Dans `watchdog_loop()` :
  ```bash
  safe_mode || true
  level=N2
  printf '... passage en N2.\n'
  return 1
  ```
  Même si `safe_mode` récupère réellement la session et retourne avec succès, le watchdog force ensuite son état local à N2. Il n’existe aucune lecture du résultat fonctionnel de la récupération. Cela contredit la cascade graduée de `architecture-pleamar.md §4.1`.

- **`safe_mode()` Bash peut refuser le Safe Mode à cause d’un conflit détecté dans la session courante.**  
  Le script appelle `check_no_shell_conflict` avant d’exécuter la CLI Safe Mode. Or le Safe Mode est précisément censé intervenir dans un contexte où un shell défaillant ou résiduel peut encore être détecté. La politique de conflit doit distinguer le shell Islansia à récupérer, les processus morts, les processus de la même génération et les autres shells concurrents.

- **Risque de ciblage d’une ancienne instance dans `wait_ready()`.**  
  `wait_ready()` appelle :
  ```bash
  pleamar --say "$SCENE_NAME" hello describe
  ```
  sans garantir que le socket ciblé appartient au PID venant d’être lancé. Le contexte du projet documente lui-même les sockets et scènes homonymes périmés. Le contrôle du PID local ne suffit pas à empêcher `--say` de parler à une instance précédente portant le même nom.

- **`islansia.sh debug-report` n’est pas un rapport Super+B.**  
  La commande est routée vers :
  ```bash
  debug-report) cli detect ;;
  ```
  Elle ne collecte ni générations, ni capacités détaillées, ni erreurs récentes, ni état des services, ni résumé filtré conforme à `architecture-pleamar.md §4.1` et §13.7. Le nom de commande est donc actuellement trompeur.

- **`islansia.sh launch` n’active pas le watchdog par défaut.**  
  Le watchdog est opt-in via `ISLANSIA_WATCHDOG=1`, alors que la spec décrit un micro-daemon permanent comme filet de sécurité central. Un lancement normal peut donc laisser pleamar mourir sans relance. Si ce choix est volontaire pour le développement, il doit être présenté comme un mode de développement et non comme l’implémentation du Safe Mode final.

- **L’état préexistant est insuffisamment déterminé pour satisfaire la règle de lancement.**  
  `detect_preexisting_shells()` inspecte seulement une liste de chemins dans `XDG_CONFIG_HOME`. La spec exige aussi la détection des processus actifs, des configurations chargées et des conflits D-Bus. Le Bash effectue une détection de processus séparée, mais le résultat n’est pas enregistré dans `PreexistingRecord`; le système peut donc confirmer un « vide » sur la base d’un instant différent de celui du lancement.

- **`inventory confirm-empty` ne possède pas de mécanisme de confirmation transactionnelle avec le lancement.**  
  Entre `islansia.sh inventory confirm-empty` et `islansia.sh launch`, une configuration ou un shell peuvent apparaître. Le fichier `preexisting.json` devient alors une autorité persistante sans revalidation forte. Il faut conserver un instantané d’environnement et refuser le lancement si l’état courant ne correspond plus à l’état confirmé.

- **La CI ignore la crate `islansia-cava`.**  
  `.github/workflows/ci.yml` exécute `cargo test --workspace`, mais `islansia-cava` est exclue du workspace. Elle n’est donc ni testée, ni lintée, ni formatée dans la CI, malgré son rôle dans le Color Engine et les 9 tests annoncés dans `PROJECT_CONTEXT.md`.

- **La CI ne valide pas toutes les scènes déclarées.**  
  Le job `scenes-pleamar` vérifie `island.plm` et `safe-mode.plm`, mais pas `dock-maquette.plm` ni l’intégration de `palette.plm`. La maquette dock peut donc régresser sans bloquer la CI.

- **La CI ne couvre pas les scripts réellement utilisés.**  
  Elle vérifie `islansia.sh` et `scripts/session_jetable.sh`, mais pas `session-manuelle.sh`, `test_moteur_titre.sh`, `test_zones_clic.sh` ni `validate_artifacts.py` par analyse syntaxique dédiée. Cela contredit les conventions de validation décrites dans `PROJECT_CONTEXT.md`.

- **Les commandes principales du cahier des charges sont explicitement non implémentées.**  
  Dans `islansia.sh`, `install|update|plugins|mods|uninstall` retournent une erreur. C’est cohérent avec l’état de développement, mais incompatible avec `architecture-pleamar.md §3`, §4.2, §9 et §16.

- **La restauration KDE des panneaux n’est pas implémentée dans `kwin.rs` d’après le contexte fourni.**  
  La spec en fait une obligation de sécurité à tous les niveaux, pas une fonctionnalité secondaire. Tant que cette route n’est pas réellement branchée et testée avec KWin, le lancement qui masque ou remplace des panneaux reste dangereux.

- **La configuration de l’application Paramètres n’est pas appliquée à chaud à l’île.**  
  D’après `PROJECT_CONTEXT.md`, `shell/island.luau` surveille `colors.json` et les notifications, mais pas le fichier de configuration Islansia. L’application peut donc sauvegarder des réglages que l’île ignore jusqu’à un redémarrage, en contradiction avec `architecture-pleamar.md §4.3` et §10.

- **Les tests de supervision valident surtout des mocks et des enfants directs, pas un crash réel de la scène pleamar.**  
  Les tests de `supervisor.rs` utilisent `sleep`, `sh` et des implémentations simulées. Ils sont utiles, mais ne couvrent pas la fermeture du socket IPC, une scène invalide après lancement, la perte du bus D-Bus, un runtime pleamar bloqué ou l’échec de composition GPU.

- **La documentation et le code ne séparent pas assez “supporté”, “détecté” et “préparé”.**  
  Les adaptateurs existent dans `core`, mais le contexte reconnaît que les exécutions natives Hyprland, denial et pleamar-wm restent à faire. La matrice de support doit empêcher qu’une présence de module Rust soit interprétée comme support effectif.

- **Le produit actuel ne couvre pas plusieurs sections majeures de la spec :** paroles LRCLIB, règles de skip, dock fonctionnel, panels, launcher unifié, widgets, profils de performance, import/export de thèmes, gestion réelle des plugins/mods, installation/désinstallation et restauration système guidée. Ces absences sont cohérentes avec l’état V1 Dev, mais elles empêchent toute revendication de conformité complète.

#### 💡 Propositions

1. **Corriger immédiatement le Safe Mode réel.**  
   **Cahier des charges servi :** `architecture-pleamar.md §4.1`, restauration KDE, risques #87–#92.  
   Remplacer `UnavailableAdapter` dans `islansia-cli/src/main.rs` par l’adaptateur issu de `DetectionReport`, conserver une incapacité typée si la détection échoue, puis ajouter un test d’intégration avec un adaptateur simulant une restauration réussie.  
   **Coût :** faible à moyen ; risque principal lié aux tests natifs KWin et à la gestion des capacités absentes.

2. **Supprimer la double machine de supervision.**  
   **Cahier des charges servi :** N0/N1/N2, watchdog permanent, risques #27 et #153.  
   Faire de la machine Rust l’autorité de décision et réduire `islansia.sh` à un lanceur minimal ou à un adaptateur de processus ; exposer les transitions N1/N2 et les événements dans une API CLI stable.  
   **Coût :** moyen ; maintenance fortement réduite ensuite.

3. **Faire retourner un résultat structuré au Safe Mode.**  
   **Cahier des charges servi :** cascade N1/N2 et restauration graduée.  
   Le CLI doit retourner explicitement `Recovered`, `Exhausted` ou `EnteredTty`, avec route, génération et erreurs filtrées. Le watchdog ne doit entrer en N2 que si N1 est réellement épuisé.  
   **Coût :** faible ; nécessite de stabiliser le contrat CLI/JSON.

4. **Rendre la readiness obligatoire après chaque relance.**  
   **Cahier des charges servi :** health check de génération, N0 et rollback automatique.  
   Réutiliser `wait_ready()` après `start_pair`, vérifier le socket correspondant au PID ou utiliser un nom de scène/socket par génération, puis considérer un lancement sans première composition comme un crash.  
   **Coût :** moyen ; ajoute une latence de démarrage bornée, mais élimine les faux succès.

5. **Construire un vrai composant `RuntimeInstance`.**  
   **Cahier des charges servi :** générations atomiques, inventaire, désinstallation propre et diagnostic.  
   Regrouper PID, heure de démarrage, chemin du binaire, scène, socket, environnement minimal, génération active et sortie cible dans un manifeste privé en `0600`.  
   **Coût :** moyen ; bénéfice élevé pour les PID réutilisés, les sockets périmés et le debug.

6. **Rendre l’inventaire préexistant transactionnel.**  
   **Cahier des charges servi :** interdiction de remplacer une configuration existante et restauration exacte.  
   Enregistrer à la confirmation les types détectés, processus pertinents, session Wayland/D-Bus et hash de l’inventaire ; revalider au lancement et refuser si l’état a changé.  
   **Coût :** moyen ; nécessite une politique claire pour les changements légitimes entre confirmation et lancement.

7. **Transformer `debug-report` en véritable rapport Super+B filtré.**  
   **Cahier des charges servi :** `architecture-pleamar.md §4.1`, §13.7 et risque #177.  
   Ajouter versions, compositeur, capacités, génération, état du superviseur, derniers événements, erreurs de démarrage et routes de récupération, avec allowlist stricte excluant chemins personnels, titres, paroles, presse-papiers et secrets.  
   **Coût :** moyen ; coût de maintenance continu à chaque nouveau champ sensible.

8. **Étendre la CI au périmètre réel.**  
   **Cahier des charges servi :** CI/CD de §16 et conventions `PROJECT_CONTEXT.md`.  
   Ajouter un job stable pour `islansia-cava`, `cargo fmt`, `cargo clippy` et ses tests ; vérifier `dock-maquette.plm`, tous les scripts avec `bash -n`/ShellCheck, les harnais disponibles et les artefacts JSON.  
   **Coût :** faible ; possible besoin de compiler séparément sur stable.

9. **Ajouter des tests de contrat pour les quatre adaptateurs.**  
   **Cahier des charges servi :** matrice de capacités et §20.3 étapes 2 et 11.  
   Définir un ensemble commun : snapshot, workspaces, focus, suspension/restauration, incapacité et erreurs ; chaque adaptateur doit retourner une incapacité typée ou un résultat vérifiable, jamais un succès vide.  
   **Coût :** moyen à élevé ; indispensable avant de déclarer les compositeurs supportés.

10. **Implémenter le pont Paramètres → île par fichier JSON versionné.**  
    **Cahier des charges servi :** `architecture-pleamar.md §4.3`, §10 et §15.14.  
    Ajouter un watcher Luau du même fichier XDG que l’application Rust, valider le schéma avant écriture, publier les changements sous forme de facts et distinguer hot-reloadable/restart-required.  
    **Coût :** moyen ; faible impact performance si les écritures sont événementielles et atomiques.

11. **Faire de la matrice de support un artefact bloquant.**  
    **Cahier des charges servi :** §2, §20.2 et risques #132, #161, #173.  
    Ajouter pour chaque fonctionnalité les colonnes `implémentée`, `testée`, `capacité requise`, `dégradation`, `preuve`, puis faire échouer la validation si une fonctionnalité est annoncée comme supportée sans preuve.  
    **Coût :** moyen ; dette documentaire initiale importante, mais excellent garde-fou.

12. **Traiter la restauration des panneaux KDE comme une porte de sortie avant tout lancement complet.**  
    **Cahier des charges servi :** §4.1 et risques #87–#91/#167.  
    Implémenter snapshot par sortie, restauration idempotente, détection de l’API Plasma disponible, vérification post-restauration et incapacité explicite si l’API n’est pas utilisable.  
    **Coût :** élevé ; dépend fortement de KWin/Plasma et nécessite des tests de session réels.

13. **Séparer les niveaux de produit dans la documentation.**  
    **Cahier des charges servi :** définition de terminé §20.7.  
    Publier trois statuts distincts : `socle compilé`, `fonctionnalité testée en session jetable`, `fonctionnalité certifiée sur cible native`. Aucun élément ne doit passer au statut supérieur sur la seule base d’un mock ou de `--check`.  
    **Coût :** faible ; coût documentaire permanent mais réduction majeure du risque de sur-promesse.

14. **Prioriser la chaîne de récupération avant l’expansion UI.**  
    **Cahier des charges servi :** étapes 3–6 du plan IA et stabilité §16.  
    Ordre recommandé : adaptateur réel KDE, restauration des panneaux, watchdog unifié, génération/rollback de bout en bout, configuration à chaud, puis dock/launcher/widgets.  
    **Coût :** coût de planning plutôt que code ; retarde certaines fonctions visuelles mais sécurise le produit.

15. **Ajouter des tests de fault injection réels.**  
    **Cahier des charges servi :** §20.5 et risques #2, #41, #97, #107–#112.  
    Tester processus tué, socket disparu, socket périmé, scène qui ne compose pas, fichier de configuration tronqué, permission refusée, disque plein, arrêt/reprise et perte de CAVA.  
    **Coût :** moyen à élevé ; nécessite des fixtures isolées et des sessions graphiques contrôlées.

#### 📊 Auto-évaluation /10
- Respect du cahier des charges : **9/10** — audit croisé de la spec, du registre des risques, du contexte et des principaux chemins Rust/Bash ; certaines implémentations natives non demandées n’ont pas été inspectées.
- Faisabilité technique : **9/10** — les corrections prioritaires sont compatibles avec l’architecture actuelle, mais la restauration KDE et la certification multi-compositeur restent coûteuses.
- Originalité / synergie : **8/10** — recommandations centrées sur l’unification du superviseur, les capacités typées, les générations et la preuve de support plutôt que sur l’ajout superficiel de fonctionnalités.

### 🏷️ Claude Opus 5 (`anthropic/claude-opus-5`)

#### 🏷️ Identité
Claude Opus 5 — `anthropic/claude-opus-5`

#### 🔎 Avis franc

Le travail d'ingénierie visible dans `shell/island.plm` + `island.luau` + les 17 passes de validation est d'un niveau rare : les pièges du moteur sont mesurés et non supposés (ordre de rendu, `let` non figés, store de facts global entre copies `screens: each`, `on change` qui ne tire pas à la première évaluation, `screen.width == 0` dans le corps d'une règle). La discipline « diagnostic avant correctif » de la passe 12 — où quatre causes présumées ont été *réfutées* par la mesure — est exactement ce que la spec §20 exige. C'est le point fort réel, et il n'est pas surestimé.

Le problème est ailleurs : **le périmètre livré et le périmètre documenté ne sont pas le même produit**. La spec décrit un environnement post-install (installateur, générations atomiques, dock 5 sections, launcher circulaire, paroles LRCLIB, mixeur par app, catalogues KDE/denial/pleamar-wm, profils de performance). Ce qui existe est : une scène d'île très aboutie, un noyau Rust de contrats/sécurité bien testé, une app Paramètres à 5 pages — et `install|update|plugins|mods|uninstall` qui répondent « non implémentée » dans `islansia.sh`. C'est honnête, mais ça situe l'avancement autour de 15–20 % du cahier des charges fonctionnel, pas « V1 utilisable à fond » comme le suggère la passe 15.

Trois déséquilibres me paraissent nets :

- **Le soin est concentré sur le pixel, pas sur le filet de sécurité.** Le moteur du titre a 14 assertions, un harnais dédié, des records à 0,01 px/s près. La restauration des panneaux KDE — qui décide si l'utilisateur se retrouve *sans barre* après un crash, exigence §4.1 répétée à tous les étages — n'est pas implémentée (`kwin.rs` ne sonde que `VirtualDesktopManager`). La hiérarchie de risque est inversée.
- **Le code Rust le plus critique n'est pas sous le même régime de preuve que la scène.** La seule implémentation du Color Engine réellement utilisée (`crates/islansia-cava`) est **hors workspace** : ni `cargo clippy --workspace`, ni `cargo fmt --all`, ni le job CI ne la couvrent. 9 tests sur 216 vivent hors du gate, et ce sont ceux du chemin audio.
- **PROJECT_CONTEXT.md, qui est décrété autorité de session, contient de la fiction.** Son en-tête affirme « NOT an MMO voxel game — that's the spec », cite `docs/user/spec.md` (inexistant), `crates/islansia-cli/main.rs` (le fichier est `src/main.rs`) et conclut « This project has NO sprite/animation/frame-position code ». Ce sont des résidus d'un autre projet. Un document d'autorité qui se trompe sur la nature du projet n'est plus une autorité.

Sur la cohérence des trois documents : la spec et l'audit sont remarquablement bien articulés (l'audit *dégrade* des affirmations de la spec en « non confirmé » plutôt que de les valider — c'est le bon sens de lecture). Ce qui décroche, c'est le troisième étage : l'état réel ne trace pas ses écarts à la spec de façon vérifiable. TipSpectrum visible dans les 4 modes contredit §6.3 (« visibles uniquement en mode lecteur actif ») et c'est assumé ; mais rien dans l'outillage (`validate_artifacts.py`, `risks.json`) n'oblige un écart à porter une décision signée. Les 180 risques existent comme inventaire, pas comme contrainte exécutable : `risk_evidence_linked = 11` sur 180, soit 6 %.

Enfin, deux chiffres qui m'ont fait tiquer : le même document annonce « 14 settings » et « 12 tests settings » dans deux sections, et « 99 ok », « 90 ok », « 91 ok » pour le même banc. Ce n'est pas grave en soi, mais c'est le symptôme d'un journal qui s'allonge (281 ko) sans jamais être réconcilié — et la règle de session impose de le relire à chaque message.

#### 🐛 Failles observées

- **`start_bridge()` retourne un tampon qui ne sera jamais écrit.** `crates/islansia-core/src/cava_bridge.rs` : la closure du thread construit son *propre* `ColorBuffer` local, le passe à `read_loop`, et `start_bridge` retourne **un second `Arc` indépendant** créé après le `spawn`. L'appelant lit donc 16 tokens de silence pour toujours. Le code l'admet en commentaire (`// TODO: l'appelant voudra récupérer CE buffer…`) tout en restant `pub`. Clippy est muet, les 153 tests core passent : aucun ne teste le contrat de `start_bridge`.
- **Décodage CAVA probablement faux d'un facteur 2 sur la moitié de la dynamique.** `decode_frame` lit chaque bande en `i16` puis prend `unsigned_abs()`. La sortie raw `bit_format = 16bit` de cava est une **hauteur de barre non signée 0..65535**, pas une amplitude signée. Une barre à 60000 devient `i16 = -5536` → `0,169` au lieu de `0,915` : au-delà de 50 % d'énergie, le spectre s'effondre et remonte. Les quatre tests de décodage (`decode_valeur_negative_i16`, `decode_douze_cents_quarante_deux`…) encodent la même hypothèse, donc ils confirment le bug au lieu de l'attraper.
- **Le chemin de secours N2 du watchdog est du code mort.** `islansia.sh` : `safe_mode()` termine par `exec "$executable" safe-mode`, ce qui **remplace le processus**. Dans `watchdog_loop`, `safe_mode || true` ne rend donc jamais la main : les lignes `level=N2`, « N1 épuisé, passage en N2 » et `return 1` qui suivent sont inatteignables. Pire : `safe_mode` appelle `check_no_shell_conflict`, dont l'échec passe par `fail()` → `exit 2`, ce qui tue le watchdog sans rapport N2. La cascade §4.1 N1→N2 n'est donc pas réellement câblée côté superviseur shell (cohérent avec le TODO #4 résiduel, mais plus grave que décrit).
- **`check_no_shell_conflict` interdit son propre secours.** La liste de détection inclut `pleamar`. En situation N1, l'instance qui vient de crasher peut encore être en vie, ou la roue figée déjà lancée : le safe-mode refuse alors de démarrer (« double lancement refusé »). La règle §4.1 « on restaure *toujours* la config utilisateur » devient conditionnelle à l'absence de tout pleamar.
- **Fenêtre de 30 s mal mesurée.** Dans `watchdog_loop`, `crash_ts+=("$now_ms")` enregistre l'instant de **démarrage** de la tentative, pas celui du crash, et `restart_count` n'est jamais remis à zéro après un fonctionnement sain. Trois crashs espacés de 29 s (87 s au total) déclenchent N1, alors que §4.1 dit « 3 crashs en 30 s ». Inversement, une instance saine pendant deux heures garde son historique de backoff.
- **Le lanceur de production ne démarre pas le Color Engine.** `islansia.sh launch` lance uniquement `pleamar --scene island.plm`. Seul `scripts/session-manuelle.sh` lance `islansia-cava` (d'après PROJECT_CONTEXT). Sur un `launch` réel, `state/colors.json` n'est jamais écrit : glow, TipSpectrum et `color_avg` restent à zéro. §5 n'est donc pas opérationnel hors session manuelle.
- **Le domaine rapide passe par le disque persistant, à 10 Hz.** `$XDG_DATA_HOME/pleamar/island/state/colors.json` est sous `~/.local/share` (disque, pas tmpfs), réécrit par temp + rename **~10 fois par seconde**. §15.2 exige « domaine rapide 60 Hz, 0 écriture disque », et l'anti-choix #144 condamne explicitement l'écriture de fichiers au rythme des bandes CAVA. Double manquement : fréquence réelle 10 Hz au lieu de 60, et support persistant au lieu de mémoire.
- **Le mode silence ne peut pas atteindre zéro.** `island.luau:hex_to_energy` reconstruit l'énergie depuis les couleurs hex, or celles-ci sortent du gardefou de luminance 0,08 (§5, « les couleurs ne peuvent jamais devenir invisibles »). En silence total, les 4 hex valent ~#4d4d4d → `raw ≈ 30` → `color_avg` converge vers 30, pas 0. Le glow (`color_avg * 0.04%`) et les pastilles restent allumés. La fiche « Mode silence Color Engine : énergie nulle → `color_avg=0` » est contredite par le code. Accessoirement, la pondération Rec.709 est appliquée à des valeurs **gamma-encodées** sans linéarisation : l'énergie est doublement approximative, alors que la valeur exacte existe déjà côté Rust.
- **Deux conventions de type pour les booléens dans le même fichier.** `island.luau` compare `fact["motion.reduced"] == 1` (nombre) mais `playing == true` et `fact["media.playing"] == true` (booléen), et écrit `fact.expanded = false`. Si pleamar livre les bools en 0/1 côté Luau, `anchor_playing` reste **toujours faux** et la barre de progression ne bouge jamais en lecture — ce qui correspond exactement au symptôme noté passe 14 (« `media_progress` resté à 0 avec le lecteur réel »), attribué là-bas à une longueur non publiée. Une des deux conventions est fausse ; aucune n'est vérifiée par assertion.
- **Déduplication faite sur le titre, oubliée sur la longueur.** La passe 13 a dédupliqué `fact:media.title` parce que Firefox republie ses métadonnées. Mais `on("fact:media.length", …)` remet `fact.media_progress = 0` **sans dédup** : le même lecteur remet donc la barre de progression à zéro à chaque republication. Même cause, correctif appliqué à un seul des deux handlers.
- **Résidus de débogage en production.** `on("clear_notes", …)` journalise `island dbg: clear recu` puis `island dbg: clear pcall ok=…`. Inoffensif mais contraire à la discipline de log du projet, et c'est le genre de ligne qui finit dans un rapport `Super+B`.
- **Surface de confidentialité du mode Appel.** `spawn("gdbus", {"monitor", "--session", "--dest", "org.kde.kdeconnect"}, …)` fait entrer dans le processus de l'île **toutes** les lignes de signal, numéro et nom de contact compris, même si seul le premier argument est testé. §20.1 r.8 est respectée *par convention de lecture*, pas par construction : un seul `log(line)` futur suffit à fuiter. Et la permission `run: "gdbus"` est grossière par nature (#130) : elle autorise n'importe quel appel `gdbus`. La minuterie de 4 min comme détection de fin d'appel est un repli assumé, mais elle laisse l'île en mode 3 jusqu'à 4 minutes après un appel raccroché.
- **Conflit du serveur de notifications non détecté (#26).** La scène prend `org.freedesktop.Notifications` (passe 15), mais ni `check_no_shell_conflict` (`islansia.sh`) ni `SHELL_CONFIGURATIONS` (`safe_mode.rs`) ne cherchent `dunst`, `mako` ou `swaync`. L'audit §13.2 #26 exige pourtant : « Doctor + Safe Mode détectent le conflit (dunst/mako/autre shell) **avant lancement** ». Rien ne libère non plus le nom au stop de façon explicite.
- **`IslansiaConfig` est en écriture seule.** `config.rs` définit 9 structures, une migration v0→v1, une sauvegarde atomique, et `islansia-settings` les écrit. Mais `island.luau` ne `sys.watch` que `colors.json` et `notifications` : **aucun réglage n'atteint la scène**. Opacité, `reduced_motion`, nombre de bandes, ordre des modes sont des constantes dans le `.plm`/`.luau` (90 px/s, 28 %/10 %, 44/120 px). §4.3 « watcher du service de configuration → application à chaud » n'est câblé qu'à moitié, et §10 « l'île recharge à chaud via watcher » est faux aujourd'hui.
- **Réglage fantôme inversé dans le schéma.** `IslansiaConfig::validate` refuse toute valeur autre que 320×180 pour les miniatures (`dock.thumbnail_width != 320 → InvalidConfig`). Le champ est donc exposé, migrable, sérialisé… et non réglable. §15.10 « découverte avant affichage, jamais de réglage présenté comme appliqué » demande l'inverse : soit la borne est réelle, soit le champ n'existe pas encore.
- **Pas de portée ni de métadonnée dans le schéma.** §15.14 impose pour chaque réglage « valeur par défaut, type, bornes, portée (`global`/`output`/`profile`/`instance`), nécessité de redémarrage, comportement dégradé ». `IslansiaConfig` est plat, sans portée par sortie ni marqueur restart-required : l'UI « générée depuis la matrice de capacités » (§2, §10) n'est pas dérivable de ce modèle.
- **Le watchdog n'est pas un daemon.** §4.1 le décrit comme « micro-daemon permanent, seul processus toujours actif », surveillant **les deux** processus (scène + runtime) et protégé de l'OOM killer (#97). L'implémentation est une boucle bash dans le processus du lanceur, opt-in par `ISLANSIA_WATCHDOG=1`, surveillant un seul enfant, sans unité systemd dans l'arbre, sans `OOMScoreAdjust`, et qui meurt avec le terminal. Le `Supervisor` Rust (qui gère bien les paires) n'est pas utilisé par ce chemin.
- **`debug-report` n'est pas le rapport `Super+B`.** `islansia.sh` mappe `debug-report) cli detect`. §4.1 demande un markdown (versions, génération active, mods/plugins, logs récents, filtré) copié dans le presse-papier. Ce qui sort est un rapport de capacités.
- **Triple source de vérité pour les défauts de configuration.** `config/default.json`, `schemas/config-v1.schema.json` et les `impl Default` de `config.rs` décrivent les mêmes valeurs indépendamment. Rien dans le code ne les dérive l'une de l'autre ; seule une vérification dans `validate_artifacts.py` les surveille éventuellement. §20.1 r.10 (une seule autorité) est enfreinte au même titre que les copies de spec racine déjà supprimées.
- **TOCTOU mineur sur l'inventaire.** `PreexistingRecord::write` teste `symlink_metadata` puis appelle `atomic::write` : deux processus concurrents peuvent tous deux passer le test. Le fichier porte le jeton de restauration de l'utilisateur, donc la conséquence d'une écrasure est sérieuse même si la fenêtre est étroite.
- **Molette sans capture de focus.** §6.4 : « Clic sur la bulle → **la molette définit les modes** (le focus est capturé par la bulle) ». Les 5 tranches `zone path` portent `on scroll` inconditionnellement : la molette change de mode sans clic préalable, y compris au simple survol de l'île pendant un défilement de page.
- **Contradiction interne sur l'opacité.** La fiche « Key Files » décrit `fond coal 94%`, la passe 15 annonce `let island_op = if(expanded, 80%, 50%)` conformément à §6.1. Les deux affirmations coexistent dans le document d'autorité sans que l'une soit marquée remplacée.
- **La crate du Color Engine est hors du gate.** `crates/islansia-cava` a son propre `Cargo.lock`, est exclue du workspace, et PROJECT_CONTEXT note lui-même « islansia-cava hors périmètre du fmt workspace » ; `ci.yml` ne la teste pas. Le composant le plus proche du temps réel est celui qui a le moins de garde-fous automatiques.

#### 💡 Propositions (avec ta pensée)

**1. Une seule autorité Color Engine, dans le workspace, et un transport mémoire**

(a) §5 (pipeline CAVA→OKLCH), §15.2 (domaine rapide 60 Hz sans disque), anti-choix #144, §20.1 r.10 (une autorité).

(b) Trois problèmes se recouvrent et une seule décision les règle. Il existe aujourd'hui **deux** implémentations du pont CAVA : `islansia-core/src/cava_bridge.rs` (publique, buguée, non utilisée) et `crates/islansia-cava` (utilisée, hors gate). Tant que les deux coexistent, chaque correctif a 50 % de chances d'être appliqué au mauvais endroit — et c'est déjà arrivé : le décodage `i16`/`unsigned_abs` est faux dans `cava_bridge.rs`, et personne ne peut dire sans lire `islansia-cava/src/main.rs` si le même raisonnement y a été copié. Je supprime donc `cava_bridge.rs` (ou je le réduis à `decode_frame` + `tokens_from_bands`, purement fonctionnels et testables) et je **réintègre `islansia-cava` dans le workspace**. L'argument invoqué pour l'exclusion — « compile en stable » — ne tient pas : `rust-toolchain.toml` pin déjà une toolchain pour tout le dépôt, et si une dépendance exige une version différente, c'est un `rust-version` par crate, pas une exclusion du gate.

Sur le transport, j'ai hésité entre trois options. *Socket Unix* dans `$XDG_RUNTIME_DIR` : c'est le plus propre, mais pleamar n'expose à la scène qu'un service `files` et un watcher de fichiers — il faudrait un service amont inexistant, donc contribution upstream et attente. *Partage mémoire* : même problème, et §14.1 interdit de réimplémenter en contournant le natif. *Fichier dans `$XDG_RUNTIME_DIR`* (tmpfs) : garde le pont `files` déjà mesuré sain sur 7 passes, supprime l'écriture disque persistante, et ne coûte qu'un changement de chemin. Je retiens la troisième — c'est le compromis honnête : on ne gagne pas les 60 Hz (le hot-reload pleamar sonde les timestamps 4×/s, #129, donc 10 Hz est déjà au-dessus de ce que la scène peut consommer), mais on supprime l'usure disque et on documente la limite réelle de 4–10 Hz au lieu de prétendre 60 Hz. Il faut vérifier que le dossier `files` d'une scène pleamar peut être redirigé vers `XDG_RUNTIME_DIR` ; si non, le binaire écrit dans `XDG_RUNTIME_DIR` et un lien symbolique est posé à l'installation, en consignant ce contournement.

Troisième volet : corriger le décodage. La sortie `bit_format = 16bit` de cava est une hauteur de barre **non signée**. Le test doit être une mesure, pas une relecture du code : `cava -p config | xxd` avec un signal connu (sinus à pleine échelle), et l'assertion porte sur la valeur observée. Si `u16` est confirmé, `decode_frame` devient `u16::from_le_bytes(...) as f64 / 65535.0` et les quatre tests actuels sont réécrits — ils documentent aujourd'hui le bug.

(c) Faisable immédiatement, sans dépendance externe. La seule inconnue est la redirection du dossier `files`, mesurable en dix minutes avec une sonde sous `/tmp`.

(d) Coût : ~1 jour ; supprime ~200 lignes de code mort ; gain net en maintenance et en I/O ; aucun risque de régression visuelle si le décodage est validé par mesure avant bascule.

**2. Rendre la configuration effective : un fait par réglage, un watcher, zéro constante en dur**

(a) §4.3 (hot-reload), §10 (l'app écrit, l'île recharge), §15.14 (schéma de réglages), §2 (UI générée depuis les capacités).

(b) C'est l'écart le plus coûteux du projet aujourd'hui : une app Paramètres à 5 pages, un schéma versionné avec migration, une sauvegarde atomique — et une île qui n'en lit rien. L'utilisateur peut régler l'opacité à 60 % et ne rien voir changer, ce qui est précisément le « réglage fantôme » que §2 et §15.10 interdisent.

La technique est déjà prouvée dans le dépôt : le pont `colors.json` (watcher natif + `sys.ask("files.read", …, "json")`) fonctionne depuis la passe 10 et a survécu à sept passes. Je le réplique à l'identique sur un second fichier. J'ai écarté deux alternatives. *Lire directement le fichier de config de l'app* : mauvais, parce que le schéma de persistance (9 structures imbriquées, migrations) n'est pas un format de consommation — la scène devrait connaître les migrations, et la moindre évolution du schéma casserait le `.plm`. *Pousser les réglages par `pleamar --say fact` depuis un service Rust* : écarté parce que la passe 14 a mesuré que `--say fact X` **n'émet pas** l'événement `fact:X` vers le Luau (il faudrait poller) et que chaque `--say` bloque la logique 600 ms (passe 10) — inacceptable pour un lot de 30 réglages.

Donc : un **service de projection** en Rust (dans `islansia-cli` ou le futur daemon) lit `IslansiaConfig`, applique les migrations, et écrit un `runtime.json` **plat** dans `$XDG_RUNTIME_DIR` — uniquement les clés que la scène sait consommer, déjà converties dans les unités du `.plm`. La scène watche ce fichier et mappe vers des facts. Deux bénéfices indirects : le `runtime.json` devient le contrat explicite entre Rust et scène (donc testable des deux côtés sans pleamar), et la liste de ses clés *est* la liste des réglages réellement appliqués — ce qui permet enfin de générer l'UI sans réglage fantôme.

Conséquence à accepter : il faut étiqueter chaque réglage `hot` ou `restart-required` (§4.3 le demande déjà). Les mods, la structure de fichiers et l'ajout de widgets restent restart-required ; opacité, animations, bandes, ordre des modes sont hot. Et pour `dock.thumbnail_width`, deux routes honnêtes : retirer le champ du schéma jusqu'à ce que les miniatures existent, ou le laisser avec une borne documentée — mais pas le garder réglable-en-apparence-refusé-à-la-validation. Je retiens le retrait : §20.7 dit qu'une fonctionnalité n'est terminée que si ses états existent, et ici aucun état n'existe.

(c) Faisable : aucune primitive pleamar nouvelle, le pont est déjà mesuré. Le travail est du mapping, pas de la découverte.

(d) Coût : ~2–3 jours ; +1 fichier d'interface à maintenir ; gain de maintenabilité majeur (fin des constantes dispersées dans 52 ko de `.plm`).

**3. Réparer la cascade de secours et en faire un vrai daemon**

(a) §4.1 (N0/N1/N2, watchdog permanent, surveillance des deux processus), risques #27, #97, #153.

(b) C'est le filet de sécurité, donc la priorité devrait être supérieure à celle du titre défilant. Quatre défauts à corriger ensemble, parce qu'ils se masquent mutuellement.

D'abord, `safe_mode()` doit cesser d'utiliser `exec` : le watchdog a besoin du code de retour pour décider de passer en N2. Deux options : appeler la CLI en sous-processus (`"$executable" safe-mode; rc=$?`) ou déplacer toute la cascade dans la CLI Rust. Je préfère la seconde à terme — le `Supervisor` Rust gère déjà correctement les paires et les niveaux, et le bash en duplique une version dégradée — mais la première est un correctif d'une ligne qui débloque immédiatement le chemin N2. Faire les deux, dans cet ordre.

Ensuite, `check_no_shell_conflict` doit distinguer « un autre shell occupe la session » de « notre propre instance ou notre roue de secours tourne ». Le dépôt possède déjà l'outil : `instance_alive()` identifie une instance par PID + instant de démarrage + cwd + ligne de commande. La détection de conflit doit l'exclure, et exclure de même le pleamar figé (reconnaissable par son binaire, `ISLANSIA_FROZEN_PLEAMAR`). Sinon §4.1 — « on restaure *toujours* la config utilisateur » — reste conditionnel au hasard de l'ordonnancement.

Puis la fenêtre de 30 s : enregistrer l'horodatage **après** `wait`, et remettre `restart_count` à zéro après un temps de fonctionnement sain (je propose le double de la fenêtre, 60 s — valeur à consigner comme choix, pas comme vérité). Sans cela, « 3 crashs en 30 s » signifie en pratique « 3 crashs en 90 s » et un bureau sain pendant une heure garde un backoff de 5 s.

Enfin, le daemon. §4.1 dit « seul processus toujours actif » et « surveille **les deux** processus ». Une boucle bash dans le lanceur ne peut tenir ni l'un ni l'autre : elle meurt avec le terminal et ne voit qu'un enfant. J'ajoute une unité systemd utilisateur (`Restart=on-failure`, `OOMScoreAdjust=-500` pour #97, `RestartSec` aligné sur le backoff) qui lance le superviseur Rust, pas le bash. J'écarte le `Restart=always` de systemd comme seule politique : il ne sait pas compter 3 crashs en 30 s ni basculer en N1, donc la logique de niveaux reste dans notre superviseur et systemd ne sert que de garde-fou de dernier recours. Et `RestartPreventExitStatus` doit couvrir le code de sortie « N2 atteint », sinon systemd relancera indéfiniment ce que notre cascade vient de déclarer irrécupérable — c'est exactement l'anti-pattern #153.

(c) Faisable, entièrement local, testable par injection de fautes (`tests/secours.rs` et `session_tests.rs` existent déjà et donnent le squelette).

(d) Coût : ~2 jours ; +1 unité systemd à empaqueter ; réduit la dette (suppression de la duplication bash/Rust de la cascade).

**4. Snapshot et restauration des panneaux Plasma, par capacités**

(a) §4.1 « KDE (cas particulier, à tous les étages) », risques #87–#91, #167, §20.3 étape 11.

(b) C'est l'exigence la plus répétée de la spec et la seule entièrement absente. Aujourd'hui, si l'île prend la place des panneaux puis crashe, l'utilisateur peut rester sans barre — et KDE est la cible principale pleinement spécifiée.

Le canal existe : `kwin.rs` parle déjà `gdbus`. Il faut y ajouter Plasma Desktop Scripting (`evaluateScript`). Trois contraintes dictent la conception. Primo, #91 est classé **non confirmé** : la différence exacte de `panels()` entre Plasma 5 et 6 n'est pas établie. Donc interdiction de brancher sur un numéro de version — on introspecte l'API disponible et on renvoie une **incapacité typée** si elle manque (le pattern `UnavailableAdapter` du dépôt est déjà le bon moule). Secundo, #167 : jamais de réconciliation par index d'écran, toujours par identifiant de sortie — `#8` dit que l'ordre des sorties change au hotplug. Tertio, #88 : `evaluateScript` n'est pas une réparation magique ; il faut **relire** l'état après restauration et ne conclure au succès qu'après vérification, sinon on produit le « faux succès » que §20.1 r.4 interdit.

J'écarte explicitement deux routes plus rapides : appliquer un Global Theme (anti-choix §18.2 — peut supprimer panneaux, docks et widgets) et éditer `plasma-org.kde.plasma.desktop-appletsrc` directement (anti-choix §18.2 — plasmashell réécrit le fichier sous nos pieds). Le snapshot doit capturer visibilité, autohide, géométrie, sortie **et** configuration complète, parce que §4.1 énumère les quatre.

Point d'honnêteté : cela ne peut pas être validé par le banc KWin imbriqué, qui couvre le cycle de vie et la géométrie, pas plasmashell. Il faut une session KDE réelle, donc une passe de validation avec geste utilisateur. Mieux vaut l'écrire tout de suite que de laisser la ligne « #91 Non implémenté » dans `VALIDATION.md` une passe de plus.

(c) Faisable techniquement ; dépend d'une session KDE réelle pour la preuve, et d'un `kill -9` volontaire de l'île pour tester le chemin crash.

(d) Coût : ~3–4 jours dont la moitié en validation manuelle ; complexité moyenne ; c'est la dette la plus rentable du projet au regard du risque utilisateur.

**5. Détection et cession du nom `org.freedesktop.Notifications`**

(a) Risque #26 (confirmé), #102 (conflit de nom limité au même bus), §4.1 check de conflit au lancement, §14.1.

(b) L'île prend le nom du serveur de notifications (passe 15, vérifié par `busctl`), mais rien ne vérifie d'abord qui le détient. Si `dunst` ou `mako` tourne, le résultat est soit une prise silencieusement refusée — l'île affiche un centre de notifications vide sans le dire —, soit deux daemons qui se disputent les popups. #26 est classé **confirmé** et exige la détection avant lancement : c'est une obligation, pas une amélioration.

La bonne primitive n'est pas `pgrep` : #102 rappelle qu'un conflit de nom ne concerne que les clients du **même** bus, et deux sessions TTY ont souvent des bus distincts. Donc on interroge le bus : propriétaire actuel de `org.freedesktop.Notifications`, et on compare à notre propre PID. Trois issues distinctes à traiter séparément — nom libre (on prend), nom détenu par nous (idempotent), nom détenu par un tiers (on signale et on dégrade le mode Notifications en l'indiquant, sans prétendre fonctionner). Le troisième cas est le seul intéressant, et c'est celui qui manque.

À ajouter en symétrie : `SHELL_CONFIGURATIONS` dans `safe_mode.rs` ne cherche que des *configurations* de shell. Un daemon de notifications n'a pas forcément de config dans `~/.config` — `mako` fonctionne sans. La détection par nom D-Bus est donc complémentaire et non redondante. Et §4.1 exige l'inverse au stop : rendre le nom pour que Plasma le récupère, ce qui est documenté comme automatique à l'arrêt du processus mais n'a jamais été vérifié après un `kill -9`.

(c) Faisable : `gdbus call --dest org.freedesktop.DBus GetNameOwner` suffit, le canal existe déjà dans `kwin.rs`.

(d) Coût : ~0,5 jour ; complexité faible ; ferme un risque confirmé du registre.

**6. Durcir la frontière de typage et de confidentialité du Luau**

(a) §20.1 r.8 (aucun titre, chemin ou contenu privé journalisé), §20.5 (unitaires sur normalisation MPRIS et filtrage), §6.5 Mode Appel, #130 (permissions grossières).

(b) Quatre défauts du même ordre : la logique Luau fait confiance à des types et à des contenus qu'elle ne contrôle pas.

Le typage d'abord. `fact["motion.reduced"] == 1` et `playing == true` dans le même fichier ne peuvent pas être tous deux corrects. Je ne propose pas de choisir au jugé : une sonde sous bus privé qui écrit `type(v)` pour chaque fait booléen de la scène, puis une fonction unique `truthy(v)` qui accepte `true`, `1` et `"true"`, appliquée partout. Le gain dépasse la propreté : si `anchor_playing` est effectivement toujours faux, cela explique le `media_progress = 0` observé passe 14 et attribué à une autre cause — un diagnostic rouvert, ce qui est exactement ce que la discipline de la passe 12 recommande.

La déduplication ensuite. `fact:media.title` est dédupliqué, `fact:media.length` non, alors que c'est le même lecteur qui republie les deux ensemble. Même correctif, même raison, deux lignes.

Le mode Appel ensuite. Faire passer le flux `gdbus monitor` dans le processus de l'île met numéro et nom de contact à portée d'un `log()` futur, et la permission `run: "gdbus"` est par nature non bornée en arguments (#130 : permissions par nom de commande, sans limite fine). La route correcte est un petit pont Rust (processus séparé, §14.1 « si le pont meurt, la scène survit ») qui s'abonne au signal, **n'extrait que l'événement** et publie un enum — `ringing` / `missed` — sans jamais transporter d'identité. §20.1 r.8 devient alors structurelle au lieu d'être une convention de relecture. La minuterie de 4 min reste un repli honnête puisque le plugin n'émet rien au raccroché, mais le pont peut au moins sonder l'état du périphérique pour raccourcir la fenêtre, et le repli doit être annoncé comme tel dans l'UI, pas silencieux.

Enfin, les `log("island dbg: …")` de `clear_notes` sortent.

(c) Faisable ; le pont Rust est le seul morceau non trivial, et le pattern « processus séparé qui publie des événements » existe déjà avec `islansia-cava`.

(d) Coût : ~1,5 jour ; +1 petit binaire à superviser ; réduit une surface de fuite et une permission large.

**7. Rendre les écarts à la spec et les risques mécaniquement vérifiables**

(a) §20.1 r.3–r.5 (conserver les décisions, ne jamais déclarer corrigé sans preuve, classer chaque risque), §20.2 (artefacts à maintenir), §20.7 (définition de terminé).

(b) 180 risques inventoriés, **11** liés à une preuve. Les écarts assumés — TipSpectrum visible dans les 4 modes contre §6.3, boxes au lieu de shaders WGSL, interpolation OKLCH côté Rust — vivent en prose dans `VALIDATION.md`, donc rien n'empêche qu'un futur correctif les contredise sans que personne ne s'en aperçoive.

Je propose de transformer `risks.json` en contrainte exécutable. `validate_artifacts.py` existe déjà, tourne dans la CI, et valide des artefacts JSON : il devient l'endroit où l'on refuse qu'une entrée marquée « confirmé corrigé » ne cite pas au moins un test nommé (fonction `#[test]`, assertion de harnais, ou passe de `VALIDATION.md` avec commande et code de sortie). Même traitement pour les écarts : une table `deviations` où chaque ligne porte la section de spec, la raison, la décision utilisateur et sa date. §20.1 r.3 autorise une déviation **justifiée explicitement** — le mot clé est « explicitement », et une prose de 281 ko ne l'est pas.

J'ai écarté l'alternative « documenter mieux » : c'est ce qui est déjà fait, abondamment, et ça n'a pas empêché l'en-tête de PROJECT_CONTEXT d'affirmer pendant 17 passes que le projet est un jeu voxel. Ce qui n'est pas vérifié par une machine dérive.

Travail de nettoyage lié, à faire une fois : réécrire l'en-tête de PROJECT_CONTEXT (nature du projet, fichiers inexistants, « no sprite code »), réconcilier les chiffres contradictoires (12 vs 14 tests settings ; 99/90/91 ok au banc), et marquer « REMPLACÉ » la ligne `coal 94%` contredite par la passe 15. Et commencer à condenser : un document qu'on doit relire à chaque message doit tenir dans un budget de lecture — je viserais un noyau de 30–40 ko (règles actives, état, écarts) et un historique archivé à part.

(c) Faisable immédiatement ; l'outillage existe, il s'agit d'ajouter des vérifications et de remplir des champs.

(d) Coût : ~1 jour d'outillage + ~1 jour de réconciliation ; rend la CI plus bruyante au départ (c'est l'intérêt) ; divise le coût de relecture par message.

**8. Publier l'énergie côté Rust au lieu de l'inverser côté Luau**

(a) §5 (mode silence, gardefou luminance), §11 (FFT/spectre jamais dans le thread Luau).

(b) `hex_to_energy` reconstruit une énergie depuis des couleurs qui ont déjà subi le gardefou de luminance 0,08 et la conversion OKLCH→sRGB. Deux conséquences : le silence ne peut pas donner zéro (le plancher de luminance garantit un `color_avg ≈ 30`), et la pondération Rec.709 est appliquée à des valeurs gamma-encodées sans linéarisation. On recalcule approximativement, dans la scène, une grandeur que le Rust possède exactement.

Le correctif est une ligne de JSON : `islansia-cava` publie `energy_avg` (0..100) calculé **avant** le gardefou, et le Luau ne fait plus que le lissage — qui, lui, est à sa place côté logique. Le silence redevient 0, le glow s'éteint vraiment, et §11 est mieux respecté.

J'ai envisagé de lisser côté Rust aussi, pour que la scène n'ait rien à faire. Écarté : les constantes de lissage (0,35 montée / 0,12 descente) sont un réglage de confort visuel, donc elles appartiennent au même domaine que l'opacité et devront passer par le `runtime.json` de la proposition 2 — les mettre côté Rust les figerait dans un binaire.

Note de vérification : la fiche « Mode silence » annonce `color_avg=0`. Si une mesure passée a bien observé 0, alors `islansia-cava` n'applique pas le gardefou aux 4 couleurs de zone, et c'est la *documentation* du gardefou qui est fausse. Dans les deux cas une contradiction existe entre le code et le document, et elle se tranche par une mesure de 5 minutes (silence total, lire `colors.json`), pas par une relecture.

(c) Faisable ; un champ JSON et deux fonctions retirées du Luau.

(d) Coût : ~2 heures ; complexité négative (supprime `hex_to_energy`) ; ferme une contradiction document/code.

#### 📊 Auto-évaluation /10

- Respect du cahier des charges : 7/10 — j'ai couvert les trois demandes (avis de cohérence, inspection du code réel, propositions raisonnées) et mes failles sont référencées au fichier ou à la section, mais je n'ai lu que 6 fichiers sur 90 : `island.plm` (52 ko), `islansia-cava/src/main.rs`, `supervisor.rs`, `kwin.rs` et `VALIDATION.md` restent hors de mon champ, donc certaines de mes affirmations sont des hypothèses explicitement signalées plutôt que des mesures.
- Faisabilité technique : 8/10 — chaque proposition réutilise un mécanisme déjà prouvé dans le dépôt (pont `files`, `UnavailableAdapter`, `validate_artifacts.py`, processus séparé) et aucune ne dépend d'une primitive pleamar inexistante ; la seule inconnue réelle est la redirection du dossier `files` vers tmpfs, et elle est mesurable en dix minutes.
- Originalité / synergie : 7/10 — le lien entre les deux implémentations du Color Engine, le `start_bridge` cassé et l'exclusion du workspace est une lecture que l'inventaire de passes ne fait pas, et la réouverture du diagnostic `media_progress` via le conflit de typage booléen est utile ; en revanche les axes P0/P1/P2 du document anticipaient déjà la configuration non câblée et la restauration KDE, donc une partie de mes priorités confirme plutôt qu'elle ne découvre.

### 🏷️ GPT-5.6 Sol (`openai/gpt-5.6-sol`)

#### 🏷️ Identité
OpenAI GPT-5.6 Sol — `openai/gpt-5.6-sol`

#### 🔎 Avis franc
Islansia est un **socle V1 sérieux**, pas le produit décrit intégralement par la spécification. Le code montre de bonnes pratiques réelles : Rust sans `unsafe`, erreurs typées, écritures atomiques avec `fsync`, refus des liens symboliques, limites de snapshots, processus récoltés, backoff borné, permissions restrictives, tests de panne et matrice de support honnête.

La cohérence documentaire reste toutefois trompeuse par volume : les 180 risques sont surtout une **checklist de conception**, dont seulement 11 ont une preuve liée selon `PROJECT_CONTEXT.md`. La spec décrit un environnement complet — installation, restauration native, dock, launcher, widgets, paroles réseau, plugins/mods, verrouillage et quatre compositeurs — alors que l’état réel est principalement une île pleamar, une GUI partielle, des modèles Rust et des adaptateurs largement inopérants.

Le choix de refuser explicitement une capacité absente est juste. En revanche, `SupportLevel::Specified` pour KDE/Hyprland et les formulations « cascade câblée » surestiment l’intégration : la route de secours réelle n’utilise pas les adaptateurs natifs et un rollback N1 ne relance pas la génération restaurée. Le projet est techniquement prometteur, mais **loin d’un respect à 100 %** et non publiable comme environnement post-installation complet.

#### 🐛 Failles observées
- **N1 ne peut jamais restaurer les surfaces natives.** La CLI construit toujours `UnavailableAdapter` au lieu de `adapter_factory::from_detection` (`crates/islansia-cli/src/main.rs`, `safe_mode()`), donc un inventaire `Present` échoue systématiquement, notamment pour les panneaux KDE exigés par spec §4.1 et risques #87–91.
- **Le rollback est déclaré “Recovered” sans relancer le shell restauré.** `run_n1()` appelle seulement `rollback_with_health_check()` puis retourne le succès (`safe_mode.rs`) ; aucun processus ne démarre le payload devenu courant. Le bureau peut rester sans Islansia ni shell utilisateur.
- **Chemin de générations probablement doublé.** La CLI crée `GenerationStore::new(state.join("generations"))`, tandis que `GenerationStore` ajoute lui-même `generations/` (`main.rs`, `generation.rs`) : stockage sous `…/generations/generations/`, incompatible avec l’intention et potentiellement avec d’autres producteurs.
- **La limite de 4096 fichiers est contournable.** `copy_tree()` vérifie `entries.len()` une seule fois à l’entrée de chaque appel ; un répertoire plat peut ajouter bien plus de 4096 fichiers dans la même boucle (`generation.rs`). Le calcul répété de la somme est aussi en O(n²).
- **Manifestes incomplets acceptés.** `validate_generation()` vérifie les entrées déclarées mais ne refuse pas les fichiers supplémentaires introduits dans `payload`. Un artefact non manifesté peut donc atteindre le health check ou l’exécution (`generation.rs`, risque #152).
- **TOCTOU sur activation.** Validation, health check puis publication du pointeur ne verrouillent ni ne rendent le payload immuable ; un autre processus peut modifier un fichier entre ces étapes (`generation.rs`).
- **Détection layer-shell Hyprland non fiable.** `HyprlandAdapter` déduit les surfaces layer-shell de `j/clients` et de `windowType`; cette commande décrit normalement les clients fenêtres, pas un inventaire fiable des layers. La capacité peut rester `Unknown` sans surface active ou être mal classée (`hyprland_adapter.rs`).
- **Snapshot KDE masque les pannes.** `snapshot()` transforme toute erreur de sonde en liste vide et retourne `Ok`, ce qui rend “aucun workspace” indistinguable de “D-Bus cassé” (`kwin.rs`).
- **Le filtre de confidentialité n’est pas une allowlist.** `DebugReport::new` accepte des lignes techniques arbitraires et `redact_text` repose sur des motifs textuels limités ; jetons sans `key=`, URLs, noms d’utilisateur hors `$HOME` ou données encodées peuvent fuiter (`privacy.rs`, risque #177).
- **`debug-report` n’est pas implémenté.** `islansia.sh debug-report` appelle simplement `cli detect`, sans logs filtrés, génération, plugins/mods ni copie presse-papier prévue par §4.1.
- **Configuration non appliquée à l’île.** `config/default.json` et l’app peuvent persister opacité, mouvement réduit et spectre, mais `island.luau` ne surveille que couleurs et notifications. Le hot-reload §4.3 est absent.
- **Écart TipSpectrum non résolu.** L’état courant l’affiche dans tous les modes si un média existe, alors que spec §6.3 exige uniquement le mode lecteur actif.
- **CI incomplète.** Elle omet `islansia-cava`, `dock-maquette.plm`, `session-manuelle.sh`, les deux harnais et toute session KWin (`.github/workflows/ci.yml`).
- **Traces de débogage en production.** `clear_notes` journalise réception et erreur brute (`shell/island.luau`), contraire à la discipline de logs minimaux.
- **Fonctions majeures explicitement absentes.** `install/update/plugins/mods/uninstall` refusent toute opération ; denial et pleamar-wm refusent toutes les mutations ; restauration KDE/Hyprland indisponible ; dock seulement maquetté (`islansia.sh`, adaptateurs, spec §§3, 7, 9, 11).

#### 💡 Propositions (avec ta pensée)
1. **Rendre N1 transactionnel et réellement exécutable.**  
   **Cahier servi :** §4.1–4.2, risques #87–91, #151–153.  
   Injecter l’adaptateur réel dans `safe_mode()`, restaurer d’abord les surfaces, puis lancer et sonder la route choisie avant de conclure au succès. Un rollback doit basculer le pointeur, démarrer son payload, attendre readiness, puis revenir à l’ancien pointeur s’il échoue. La restauration KDE doit précéder toute prétention de release ; une roue riche ou un simple changement de pointeur sont écartés car ils ne prouvent pas la récupération visuelle.  
   **Faisabilité :** élevée, les abstractions existent déjà.  
   **Coût :** complexité élevée, maintenance moyenne, impact runtime négligeable.

2. **Durcir le store de générations.**  
   **Cahier servi :** atomicité §4.2, risques #152/#175, tests §20.5.  
   Corriger la racine unique, maintenir compte et taille cumulés en O(n), comparer l’inventaire disque exact au manifeste, verrouiller les transactions (`flock`), ouvrir les fichiers sans suivre de liens et publier un payload immuable. Écarter la seule vérification SHA avant activation : elle ne supprime pas la course interprocessus.  
   **Faisabilité :** élevée.  
   **Coût :** complexité moyenne, légère I/O supplémentaire à l’activation.

3. **Transformer la matrice de support en portes de release exécutables.**  
   **Cahier servi :** §20.3, §20.7 et audit des 180 risques.  
   Chaque capacité revendiquée doit référencer un test daté ; `Specified` devient `implemented_unvalidated` tant qu’aucune cible native ne passe. Priorité : KDE restauration, Hyprland IPC réel, verrouillage, hotplug et échelle fractionnaire. Les 180 risques ne doivent pas être comptés comme couverture : suivre séparément mitigation codée, testée et validée nativement.  
   **Faisabilité :** élevée.  
   **Coût :** maintenance CI/matériel élevée, aucun coût produit.

4. **Créer un service de configuration versionné consommé par la scène.**  
   **Cahier servi :** §4.3, §10, §15.14.  
   Exporter un JSON validé dans le sandbox pleamar, le surveiller comme `colors.json`, puis appliquer opacité, mouvement réduit, spectre et modes. Les réglages structurels restent “restart required”. Lire directement le fichier iced ou dupliquer les valeurs en Luau est écarté : cela créerait deux autorités et contournerait migrations/validation.  
   **Faisabilité :** élevée.  
   **Coût :** complexité moyenne, charge négligeable avec debounce.

5. **Réduire le périmètre V1 annoncé.**  
   **Cahier servi :** exactitude documentaire §20.1 et définition de terminé.  
   Publier d’abord « île KDE expérimentale » ; déplacer dock, launcher, plugins/mods, installateur, LRCLIB et autres compositeurs dans une roadmap avec critères mesurables. Cela évite qu’une abondance de modèles et de tests mockés soit confondue avec un produit intégré.  
   **Faisabilité :** immédiate.  
   **Coût :** faible techniquement, coût produit/communication moyen.

6. **Sécuriser les rapports par données structurées.**  
   **Cahier servi :** confidentialité §20.1 r.8, risques #150/#177.  
   Remplacer les logs libres par événements à champs autorisés, identifiants opaques et codes d’erreur ; ajouter des tests génératifs de secrets, URI, Unicode et variables d’environnement. La redaction regex seule reste une défense secondaire.  
   **Faisabilité :** élevée.  
   **Coût :** complexité moyenne, maintenance faible.

#### 📊 Auto-évaluation /10
- Respect du cahier des charges : 9/10 — audit relié aux exigences et aux fichiers, avec écarts concrets plutôt qu’un verdict fondé sur les métriques déclarées.
- Faisabilité technique : 9/10 — priorités construites sur les abstractions existantes et ordonnées par sécurité de récupération.
- Originalité / synergie : 8/10 — rapprochement du rollback, de la readiness, de la matrice de support et de la confidentialité en portes de release cohérentes.

### 🏷️ GPT-6 Astra (`openai/gpt-6-astra`)

#### 🏷️ Identité

ChatGPT — OpenAI. Désignation demandée : « OpenAI GPT-6 Astra — `openai/gpt-6-astra` » ; cet identifiant technique ne m’est pas vérifiable.

#### 🧠 Pensée / raisonnement

**Synthèse des critères et arbitrages :** je distingue contrat spécifié, code effectivement raccordé et preuves d’exécution. Un module testé mais inutilisé par le lanceur ne sécurise pas le produit livré.

L’inspection porte sur les fichiers fournis ; aucun test n’a été exécuté ici. `island.plm` étant tronqué au milieu, les conclusions sur cette scène restent limitées aux passages visibles.

Priorité : récupération, confidentialité et intégrité des fichiers avant finition graphique. Je privilégie l’unification des chemins Rust existants plutôt qu’une nouvelle couche de supervision Bash. Les refus explicites de fonctions indisponibles sont préférables aux succès fictifs.

Le « 100 % » exige d’abord un contrat cohérent : §7 interdit historique et applications fermées dans le dock, tandis que §15.14.2 propose épinglés et applications récentes ; §10 annonce une fusion des réglages natifs, contrairement à §15.10. Ces contradictions demandent un arbitrage explicite, pas une interprétation silencieuse.

#### 🔎 Avis franc

**Prototype fonctionnel intéressant, mais pas environnement post-installation achevé ni candidat à une release sûre.**

Les fondations positives sont réelles : erreurs typées, écritures individuelles avec synchronisation, refus des installations non implémentées, inventaire « inconnu » conservateur, contrôle PID/instant de démarrage et banc KWin isolé.

Le problème principal est **l’écart entre composants et intégration** : deux superviseurs, deux ponts CAVA, générations non consommées par le lancement normal, paramètres non lus par l’île. Les tests valident souvent des briques ou des mocks, pas la chaîne utilisateur.

L’audit documentaire distingue correctement 180 risques de 180 bugs. En revanche, les 216 tests annoncés ne mesurent pas la conformité fonctionnelle. `PROJECT_CONTEXT.md` conserve des états contradictoires : notifications « placeholders » puis implémentées, opacité 94 % puis 50/80 %, et référence au jeu obsolète alors que la spécification fournie décrit bien un shell.

#### 🐛 Failles observées

- **P0 — Arrêt contredit par le watchdog.** Dans `islansia.sh`, `stop_shell()` tue seulement Pleamar ; `watchdog_loop()` interprète sa sortie comme un crash et le relance. Cette boucle n’installe ni gestionnaire de signaux ni contrôle de disponibilité. Le watchdog est désactivé par défaut, contrairement au §4.1.

- **P0 — Fenêtre de crash incorrecte.** `watchdog_loop()` enregistre l’heure du **lancement**, pas celle de la mort, et purge avant l’attente. Deux crashs rapides suivis d’une longue exécution peuvent déclencher N1 au troisième arrêt, hors fenêtre réelle de trente secondes.

- **P0 — Récupération annoncée sans shell récupéré.** `safe_mode()` de la CLI utilise systématiquement `UnavailableAdapter`. Le rollback ne fait qu’un `pleamar --check` et change un pointeur ; aucun shell candidat n’est démarré. Le lancement normal utilise toujours `$ROOT/shell`, pas `current_payload()` : §4.2 non raccordé.

- **P0 — Rollback bloqué par la corruption active.** `generation.rs::rollback_with_health_check()` commence par `current()`, qui valide la génération active. Si celle-ci est corrompue, impossible d’atteindre la précédente pourtant saine. `run_n1()` ne recherche pas les autres générations valides.

- **P0 — Validation de génération incomplète.** `validate_generation()` accepte un manifeste vide, ignore les fichiers supplémentaires et ne refuse les liens symboliques qu’au dernier composant du chemin. Un répertoire parent symbolique peut donc sortir du payload. Les fichiers copiés et répertoires publiés ne sont pas tous synchronisés : durabilité après panne non établie.

- **P0 — Temporaires CAVA prévisibles.** Le binaire utilise `/tmp/islansia-cava/cava.conf` et un temporaire de sortie fixe avec `fs::write`, sans création exclusive ni contrôle du propriétaire. Un répertoire précréé hostile peut détourner les écritures via liens symboliques ; deux instances peuvent également se concurrencer.

- **P0 — Filtrage privé insuffisant.** `privacy.rs::redact_text("title=Une chanson privée", …)` conserve « chanson privée » ; `Authorization: Bearer SECRET` conserve le secret. `DebugReport` accepte des journaux arbitraires et des champs publics, puis affirme systématiquement qu’ils sont filtrés. `to_markdown()` ne refiltre pas.

- **P1 — Faux buffer audio public.** `cava_bridge.rs::start_bridge()` retourne un buffer différent de celui alimenté dans le thread : le consommateur reste au silence. L’échec de lancement CAVA dans le thread est aussi avalé malgré le contrat documenté.

- **P1 — Domaine rapide sur disque et sans surveillance.** `islansia-cava` écrit dix fois par seconde ; `island.luau` décrit un watcher à quatre lectures par seconde. Cela contredit §§15.2/20.3. La lecture bloquante n’a ni heartbeat, ni délai d’expiration, ni relance bornée ; les dernières bandes peuvent rester figées.

- **P1 — Silence incorrect.** `island.luau::apply_colors()` déduit l’énergie de couleurs volontairement non noires grâce au plancher de luminance. Des bandes nulles produisent donc un `color_avg` positif et un glow résiduel, contrairement au comportement annoncé.

- **P1 — Paramètres déconnectés et validation permissive.** Aucun abonnement à la configuration dans `island.luau` ; `island.plm` impose sorties, dimensions et opacités. `config.rs` accepte un contraste minimal de 1 et une luminance minimale de 0 malgré §15.4. `migrate()` traite aussi une version de schéma mal typée comme v0.

- **P1 — Deux erreurs Luau déterministes.** `event safe_mode` n’a pas `->`, donc son handler Luau ne reçoit pas l’émission de scène selon le contrat documenté. Le ré-ancrage du titre conserve la phase, mais pas la position : avec `x=(phase−0,5)×span`, changer `span` peut provoquer un saut.

- **P1 — Adaptateur KWin et tests incomplets.** `snapshot()` transforme une erreur de sonde en succès vide ; suspension/restauration sont explicitement indisponibles. Le parseur textuel D-Bus ne gère pas correctement toutes les chaînes échappées. Les mocks ne prouvent pas l’existence des méthodes natives invoquées.

- **P1 — Couverture produit et CI insuffisante.** Installation, mise à jour, plugins, mods et désinstallation sont refusés ; `debug-report` appelle seulement `detect`. La CI omet le binaire CAVA et l’exécution Luau. Le test nommé `fenetre_de_crash_exclut_evenements_de_plus_de_30_secondes` attend huit secondes et accepte présence ou absence de N1 : il ne vérifie pas son intitulé.

#### 💡 Propositions

1. **Un seul superviseur Rust — §§4.1, 20.3.** Faire déléguer `islansia.sh` à `Supervisor`, avec verrou d’instance, commande d’arrêt explicite, horloge monotone, heartbeat logique et gestion de tous les enfants. Tester arrêt volontaire, blocage et trois décès réellement horodatés. **Coût : moyen ; réduit fortement la maintenance.**

2. **Transaction de génération réellement consommée — §§4.2, 13/#152.** Lancer exclusivement le payload désigné ; vérifier syntaxe puis disponibilité réelle avant validation définitive. En corruption, examiner les générations candidates indépendamment du pointeur actif. Ajouter inventaire exhaustif, quotas avant copie, parcours sans liens et synchronisation durable. **Coût : élevé ; indispensable avant update/uninstall.**

3. **Restauration native transactionnelle — §4.1.** Conserver le refus de masquage KDE tant qu’un snapshot complet et sa restauration après crash/hotplug ne sont pas démontrés. Raccorder ensuite le véritable adaptateur à N1 et vérifier les postconditions. **Coût : élevé ; tests Plasma dédiés.**

4. **Unifier CAVA — §§5, 14.8, 15.2.** Réutiliser un seul pipeline couleur, un buffer partagé correctement et des temporaires privés exclusifs. Publier énergie et tokens séparément via transport mémoire ; si Pleamar exige une extension, contribution amont ou déviation explicitement approuvée. **Coût : moyen à élevé ; supprime duplication et écritures périodiques.**

5. **Configuration effective et confidentialité — §§4.3, 15.4, 20.1.** Publier un JSON validé dans l’espace accessible à la scène, avec révision appliquée et confirmation. Remplacer les logs libres exportables par événements techniques typés ; appliquer le masquage dès le modèle et tester des marqueurs secrets multi-mots. **Coût : moyen ; meilleure traçabilité.**

6. **Matrice de conformité exécutable — §§20.2–20.7.** Associer chaque exigence à son chemin de production, test, cible et statut ; séparer « bibliothèque », « intégré », « testé nativement ». Ajouter CAVA, Luau, concurrence, corruption et arrêt watchdog à la CI ; conserver les tests matériels séparés. **Coût : moyen ; transforme les compteurs verts en preuves utiles.**

#### 📊 Auto-évaluation /10

- Respect du cahier des charges : **8/10** — inspection concrète et références précises ; aucun résultat runtime nouveau ni certification exhaustive.
- Faisabilité technique : **9/10** — corrections réalisables ; transport Pleamar et restauration Plasma exigent validation native.
- Originalité / synergie : **8/10** — priorité aux chemins réellement exécutés, à leur unification et aux preuves plutôt qu’à l’ajout de couches.

### 👑 Récapitulatif du Master

#### 1. Vue d'ensemble

Le conseil converge sur un diagnostic nuancé : **le socle est de qualité professionnelle, le produit ne l'est pas encore**. Dix membres sur dix saluent la discipline de preuve (mesures au pixel, pièges pleamar documentés avec `fichier:ligne`, 0 `unwrap` hors tests, refus des capacités fantômes) — mais neuf sur dix constatent que le périmètre livré (île trapézoïdale, socle Rust, app Paramètres partielle) représente une fraction minoritaire du cahier des charges fonctionnel (dock §7, launcher §7.2, widgets §8, plugins/mods §9, paroles LRCLIB, installateur : tous absents ou refusés explicitement). Claude Opus 5 estime l'avancement à 15–20 % du contrat fonctionnel ; personne ne le contredit.

Le signal le plus fort du conseil ne porte pas sur l'écart de périmètre (assumé dans PROJECT_CONTEXT) mais sur les **chaînons morts non déclarés** : des modules Rust pleinement testés (`media.rs`, `lyrics.rs`, `DebugReport`, `GenerationStore`) raccordés à rien, une cascade N1 structurellement inopérante en production, une app Paramètres qui écrit dans le vide. Divergence notable : GLM 5.3 Flash propose un test de parité croisée OKLCH plutôt qu'une fusion des deux implémentations ; le conseil reste partagé sur la sévérité du safe-mode (dette assumée chez Kimi, faille critique chez Luna).

#### 2. Tableau des meilleures idées

| Point du cahier des charges / du projet | Meilleure idée | Proposée par |
|---|---|---|
| §4.1 Cascade N1/N2 | Rendre N1 **transactionnel** : injecter l'adaptateur réel, restaurer → lancer → sonder la readiness → revenir à l'ancien pointeur si échec | GPT-5.6 Sol, GPT-5.6 Luna |
| §4.1 Watchdog | **Un seul superviseur** : déléguer `watchdog_loop` bash à la CLI Rust (`Supervisor`), avec horloge monotone, readiness check après relance et arrêt explicite | GPT-6 Astra, Gemini 3.8 Flash |
| §4.1 Super+B | Câbler `islansia.sh debug-report` sur `privacy.rs::DebugReport` (déjà testé, redaction incluse) au lieu de l'alias `detect` | GLM 5.3 Flash, Claude Fable 5.1 |
| §4.3 Hot-reload | Ajouter `sys.watch("files:config.json")` dans `island.luau` en copiant le pattern colors.json déjà mesuré sain (passes 10→15) | Gemini 3.8 Flash, DeepSeek V4 Flash |
| §5 Color Engine | Heartbeat CAVA + écriture d'un **payload « silence »** à la mort du pont (mitigation #2 enfin réelle) ; test de parité OKLCH cava↔core plutôt que fusion | Claude Fable 5.1, GLM 5.3 Flash |
| §15.2 / #144 Domaine rapide | Sortir `colors.json` du disque persistant (tmpfs ou canal mémoire) — l'écriture à 10 Hz contredit frontalement l'anti-choix #144 | Claude Opus 5, GPT-6 Astra |
| §4.2 Générations | Durcir le store : racine unique (bug `generations/generations`), `flock`, payload immuable, inventaire disque exact vs manifeste, rollback sans précondition de validité | GPT-5.6 Sol, GPT-6 Astra |
| §20.3 / §20.7 Matrice | Transformer la matrice de support en **portes de release exécutables** : `Specified` → `implemented_unvalidated` tant qu'aucune cible native ne passe | GPT-5.6 Sol, Kimi K3 |
| §13.7 / #177 Confidentialité | Redaction par **allowlist** (pas de motifs textuels) + refiltrage systématique dans `to_markdown()` | GPT-5.6 Sol, GPT-6 Astra |
| §16 CI | Intégrer `islansia-cava` au gate (clippy/fmt/tests — 9 tests du chemin audio vivent hors gate), + `dock-maquette.plm` + les deux harnais | Claude Opus 5, Kimi K3 |
| §6.3 / écarts visuels | Documenter TipSpectrum-tous-modes et l'absence de pointes SDF comme **écarts signés** dans VALIDATION.md (aujourd'hui omis — viole §20.1 r.4) | Claude Opus 5, GPT-5.6 Sol |
| Robustesse Luau | `pcall` systématique autour de `sys.call` (la passe 15 a prouvé que l'échec lève une erreur) + retrait des logs `island dbg` | DeepSeek V4 Flash, Claude Fable 5.1 |
| Mode Appel (§6.4) | Remplacer la minuterie fixe de 4 min par les signaux réels KDE Connect (appel décroché/raccroché) | Gemini 3.8 Flash |
| PROJECT_CONTEXT | Purger les résidus de fiction (« MMO voxel », `docs/user/spec.md`) et réconcilier les compteurs contradictoires (12/14 settings, 205/216 tests) | Claude Opus 5, Claude Fable 5.1 |
| Séquencement dock | Ne pas écrire le dock avant la capacité `workspaces` de l'adaptateur — le placement EST la capacité | Gemini 3.8 Flash |

#### 3. Failles convergentes

**Signal très fort (≥4 membres, découvertes indépendantes) :**

1. **N1 mort en production** — `safe_mode()` de la CLI construit toujours `UnavailableAdapter` au lieu de `adapter_factory::from_detection` : la route « restaurer la config utilisateur » ne peut jamais réussir, quels que soient les tests verts (Claude Fable 5.1, Kimi K3, GPT-5.6 Luna, GPT-5.6 Sol, GPT-6 Astra).
2. **Restauration des panneaux KDE absente** — `kwin.rs` retourne `Unsupported` typé pour `config_suspend_restore` ; sur la cible principale, un crash peut laisser l'utilisateur sans barre (#87–91). Relevé par 9 membres — la convergence la plus large du conseil.
3. **Double superviseur bash/Rust** — deux machines N0/N1/N2 divergentes (backoff max 5000 ms bash vs 4000 ms Rust), contraire au principe d'autorité unique (GLM 5.3, Gemini 3.8 Flash, Claude Fable 5.1, GPT-5.6 Luna, GPT-6 Astra).
4. **Code mort dans le watchdog après `exec`** — `safe_mode` se termine par `exec`, donc `level=N2`, le message « N1 épuisé » et `return 1` sont inatteignables ; un échec de conflit tue le watchdog en exit 2 sans rapport N2 (GLM 5.3 Flash, Claude Fable 5.1, Kimi K3, Claude Opus 5).
5. **Hot-reload §4.3 rompu** — `island.luau` ne watch ni la config ni rien d'autre que colors.json/notifications ; l'app Paramètres est décorative sur l'île vivante (DeepSeek, Gemini, Kimi K3, GPT-5.6 Sol, GPT-6 Astra).
6. **`debug-report` = alias de `detect`** — le rapport Super+B filtré de §4.1 n'existe pas bout-en-bout ; `DebugReport` testé mais sans appelant (GLM 5.3 Flash, Fable, Kimi, Sol, Astra).
7. **`start_bridge()` retourne un buffer jamais écrit** — le thread écrit son propre `ColorBuffer` local ; l'appelant lit du silence pour toujours (Kimi K3, Claude Fable 5.1, GPT-6 Astra).
8. **Fenêtre de 30 s faussée** — timestamp du *début* du cycle enregistré comme instant de crash, purge avant l'attente, `restart_count` jamais remis à zéro (GLM 5.3, Claude Opus 5, GPT-6 Astra).
9. **CAVA fragile** — chemins temporaires fixes sans verrou (instances concurrentes, 4 orphelins constatés), mort silencieuse avec CAVA sans payload « silence », pipeline OKLCH dupliqué hors gate (Fable, Kimi, Astra, GLM Flash).
10. **`motion.reduced` inert** — jamais initialisé ni ponté ; l'option « réduire les animations » (#141, §10) ne fait rien (DeepSeek, Gemini, Fable, Astra).
11. **PROJECT_CONTEXT contient de la fiction** — résidus d'un autre projet (« NOT an MMO voxel game », `docs/user/spec.md` inexistant), compteurs incohérents ; un document d'autorité qui se trompe n'est plus une autorité (Fable, Opus, Astra, GLM Flash).
12. **CI incomplète** — `islansia-cava` hors workspace donc hors clippy/fmt/tests/CI ; dock-maquette et harnais absents du workflow (Kimi, Opus, Sol, Astra, GLM Flash).

**Failles graves signalées par un seul membre — à vérifier en priorité :**

- **Décodage CAVA faux d'un facteur 2 au-delà de 50 % d'énergie** : `decode_frame` lit des `i16` alors que le format raw 16-bit de cava est non signé 0..65535 ; les tests encodent la même hypothèse et confirment le bug au lieu de l'attraper (Claude Opus 5 — impact visuel majeur si confirmé).
- **Interface KWin probablement fausse** : `virtualDesktops`/`SetCurrentDesktop` ne correspondent pas à l'API réelle de `org.kde.KWin.VirtualDesktopManager` (`desktops`, propriété `current`) ; à introspecter avant tout (Claude Fable 5.1).
- **`islansia.sh launch` ne démarre pas islansia-cava** : le Color Engine est inopérant hors session manuelle (Claude Opus 5).
- **`event safe_mode` sans `->`** : selon la découverte passe 15 du projet lui-même, le handler Luau ne reçoit jamais l'émission (GPT-6 Astra).
- **Chemin générations doublé** (`generations/generations/`) et **rollback bloqué si la génération active est corrompue** (Sol, Astra).
- **`check_no_shell_conflict` interdit son propre secours** : la liste inclut `pleamar`, donc le safe-mode peut refuser de démarrer précisément dans le scénario où il est nécessaire (Opus, Luna partiel).
- **`settings_btn` déclaré en `box` et non `zone`** : le clic Paramètres ne fonctionne peut-être que par `--say` (DeepSeek).
- **Saut de la barre de progression à la pause** : `reanchor` sur une position MPRIS figée (DeepSeek).
- **Timer 60 Hz permanent du titre** même hors mode lecteur, contraire à « arrêt quand invisible » (Fable).
- **`doctor` affiche une vérification de version jamais faite** (Kimi) ; **`migrate()` traite une version mal typée comme v0** (Astra).

#### 4. Idées à retenir

1. **Unifier la supervision sur le Rust** (GPT-6 Astra, Gemini) : supprimer `watchdog_loop` bash au profit d'appels CLI au `Supervisor` testé — readiness après relance, horodatage du crash réel, arrêt explicite, gestion du conflit pleamar dans le chemin de secours. Couvre §4.1, #27, #153.
2. **Rendre N1 transactionnel et réel** (GPT-5.6 Sol, Luna, Kimi) : `adapter_factory::from_detection` dans la CLI, restauration → lancement → sonde → rollback si échec. Sans cela, la cascade entière est décorative.
3. **Câbler les modules morts ou les retirer** (GLM 5.3 Flash, Kimi, Opus) : `debug-report` → `DebugReport` ; `launch` démarre `islansia-cava` ; `media.rs`/`lyrics.rs` branchés ou explicitement marqués non câblés dans la matrice. Applique §20.1 r.4 dans les deux sens.
4. **Pont config Paramètres → île** (Gemini, DeepSeek) : `sys.watch("files:config.json")` + mapping vers `motion.reduced`, opacités 50/80, gating spectre — réutilise le pattern colors.json déjà prouvé. Livre §4.3 et #141.
5. **Durcir islansia-cava** (Kimi, Fable, Opus) : chemin temp unique par PID (le correctif existe dans `cava_bridge.rs`, pas dans le binaire), heartbeat + payload silence, vérifier le décodage i16/unsigned, test de parité OKLCH avec `color.rs`, intégration au gate CI. Couvre §5, #2, #144.
6. **Purge et réconciliation de PROJECT_CONTEXT.md** (Opus, Fable) : supprimer les résidus d'un autre projet, réconcilier les compteurs, signer les écarts visuels (pointes SDF, TipSpectrum, opacité) comme décisions datées. Restaure la fiabilité de l'autorité de session.
7. **Matrice de support exécutable** (Sol, Luna, Kimi) : chaque `Specified` référence un test daté sur cible native, sinon `implemented_unvalidated` ; `risk_evidence_linked` (11/180) devient une métrique suivie. Transforme l'audit en contrainte.
8. **Durcissement du store de générations** (Sol, Astra) : racine unique, `flock`, payload immuable après publication, inventaire exact vs manifeste, rollback cherchant la précédente génération *valide* sans exiger la validité de l'active. Couvre §4.2, #152, #175.
9. **Confidentialité par allowlist** (Sol, Astra) : `DebugReport` n'accepte que des champs déclarés, refiltrage à l'export, tests de fuite sur champs interdits (§20.5). Couvre #177, §13.7.
10. **Hygiène Luau immédiate** (DeepSeek, Fable, Gemini) : `pcall` sur tous les `sys.call`, retrait des logs de debug, vérification `settings_btn`/zone, minuterie KDE Connect remplacée par les signaux réels, vérifier le type de `motion.reduced` (bool vs 1).

#### 5. Classement indicatif

1. **Claude Fable 5.1** — densité maximale de failles vérifiables couvrant simultanément Rust, Luau, scripts et spec ; plusieurs découvertes uniques de premier plan (silence≠zéro, timer 60 Hz, interface KWin).
2. **Kimi K3** — méthodologie la plus honnête (périmètre déclaré), découvertes majeures (`start_bridge`, `cava.conf` fixe, câblage mort des modules testés) et constat central « testé-non-branché ».
3. **Claude Opus 5** — lecture macro la plus juste du conseil (hiérarchie de risque inversée pixel/filet, cava hors gate, fiction de PROJECT_CONTEXT) + découverte du décodage i16, potentiellement la plus grave.
4. **GPT-6 Astra** — hiérarchisation P0/P1 rigoureuse, contradictions internes de la spec relevées (§7 vs §15.14), failles uniques (`event safe_mode` sans `->`, rollback bloqué par corruption).
5. **GPT-5.6 Sol** — analyse du sous-système générations la plus précise du conseil (racine doublée, TOCTOU, manifestes incomplets) ; propositions systématiquement adossées au cahier.
6. **GPT-5.6 Luna** — propositions les mieux structurées (cahier servi, faisabilité, coût), N1 transactionnel et durcissement des générations formulés de façon directement implémentable.
7. **Gemini 3.8 Flash** — convergences solides (hot-reload, duplication superviseur, `bc`) + seule alerte utile sur la minuterie 4 min du mode Appel.
8. **DeepSeek V4 Flash** — bonnes prises sur le produit visible (`pcall`, `motion.reduced`, `settings_btn`, saut de barre) mais périmètre d'inspection plus étroit.
9. **GLM 5.3 Flash** — arbitrage méthodologique intelligent (parité OKLCH plutôt que fusion) et bonnes convergences, mais réponse tronquée tôt dans la section failles.
10. **GLM 5.3** — découverte utile du timestamp de crash et de la divergence de backoff, mais couverture et profondeur inférieures au reste du conseil.
