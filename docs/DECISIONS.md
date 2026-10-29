# Journal des décisions

Chaque décision concerne ce socle et non une certification des intégrations natives. Les IDs renvoient au registre stable `docs/risks.json`.

| Décision | Alternative écartée | Raison | Conséquences et risques associés |
| --- | --- | --- | --- |
| pleamar `.plm` + Luau comme chemin principal | Quickshell/QML/JS comme moteur principal | L’architecture vérifiée impose pleamar ; Quickshell reste le plan B | Syntaxe des scènes à valider avec le binaire épinglé ; pas d’équivalence plan B revendiquée |
| Rust pour les services structurés et iced pour Paramètres | Scripts shell ou QML pour la logique de services | Typage, contrats, tests et séparation du renderer | Compilation iced encore à établir ; risques #124 et #130 |
| Un `CompositorAdapter` commun avec capacités trivalentes | Succès supposé selon le nom du compositeur | Une capacité non sondée doit rester `Unknown` | Fonctions masquées ou erreurs typées ; risques #96, #132, #173 |
| Mocks communs pour les quatre cibles | Déclarer les intégrations natives terminées | Les mocks testent le contrat sans matériel | Hyprland, KDE, denial et pleamar-wm restent non validés nativement |
| denial en expérimental dégradé | Île layer-shell annoncée partout | Le commit retenu ne publie pas layer-shell | Pas d’île externe sur denial ; risque #132 |
| Schéma JSON v1 et migration explicite v0 → v1 | Deviner les champs ou réécrire silencieusement | Refus des versions futures et des champs inconnus | Migration limitée à `bubble` → `island` ; sauvegarde seulement sur action explicite |
| Écriture via temporaire, `fsync`, renommage et `fsync` du répertoire | Réécriture directe du fichier | Réduire les états partiellement écrits sans promettre l’impossible | Le nom « atomique » n’est utilisé qu’avec la preuve du test associé ; risques #97 à #105 |
| Plugins/mods installés désactivés, API versionnée | Activation ou mise à jour automatique | Consentement explicite et démarrage minimal | Permissions réelles et sandbox encore à tester ; risques #109, #110, #130 |
| Aucune écriture native depuis l’UI ou le thème | Modifier directement KDE/denial/compositeur | Une seule autorité native ou adaptateur | Lien System Settings seulement sur KDE détecté ; aucune prétention de fusion native terminée |
| Générations communes avec health check avant bascule | Snapshots système automatiques | Retour arrière borné au périmètre Islansia | Pas de snapshot BTRFS/snapper ; crashs et disque plein à tester sur session jetable |
| Domaine rapide en mémoire, 60 Hz maximum | Écriture de tokens ou rechargement disque par frame | Séparation absolue domaine lent/rapide | Tests d’absence d’écriture et de performance encore nécessaires ; risques #18 à #21 |
| MPRIS par identité bus + `TrackId`, seek conditionnel | Position ou titre comme identité de piste | Éviter seeks et métadonnées appliqués à la mauvaise piste | Veille, scrub et lecteurs non conformes à tester ; risques #6, #11 à #17 |
| Cache LRCLIB borné avec échecs TTL et `Retry-After` | Requêtes ou cache illimités | Quotas, offline et 429 font partie du contrat | Tests réseau réels non effectués ; risques liés aux paroles du registre |
| IDs de génération avec nanosecondes, PID et compteur | Horodatage à la seconde | Éviter les collisions dans une même seconde | Test de collision unitaire requis et présent dans les sources |
| Verrouiller pleamar crate 0.4.31 au commit retenu | Reprendre l’exemple documentaire 0.4.13 comme version du crate | Le `Cargo.toml` du commit est la source de version du runtime | L’exemple 0.4.13 reste tracé séparément dans `versions.lock` |
| Aucun installateur/modificateur de système dans ce socle | Installer ou remplacer le shell automatiquement | Aucun parcours d’installation propre/existant/désinstallation n’est validé | Les commandes correspondantes échouent sans action ; aucune release déclarée |
