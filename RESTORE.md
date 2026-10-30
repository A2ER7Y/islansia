# Secours, générations et restauration

## Périmètre implémenté

Le noyau fournit des primitives de génération : identifiant unique, copie bornée du payload, refus des liens symboliques et chemins traversants, manifeste, inventaire SHA-256 trié, contrôle de santé du candidat avant bascule et pointeur de génération courante. La supervision fournit également des transitions N0/N1 et un backoff testable.

Ces primitives ne constituent pas encore un watchdog complet validé sur une session graphique réelle. Elles ne restaurent jamais un snapshot BTRFS/snapper et ne remplacent pas les outils natifs du compositeur.

Après un plantage, `./islansia.sh status` dit si l’instance enregistrée tourne encore. `./islansia.sh stop` retire un enregistrement périmé sans envoyer de signal ; `launch` le fait aussi avant de relancer. Ces cas ont été rejoués dans une session imbriquée jetable (`docs/VALIDATION.md`, passe 6), pas dans une session réelle.

## Cascade prévue

### N0 — redémarrage contrôlé

Après une défaillance du couple runtime/scène, le survivant est arrêté et attendu. L’appelant doit respecter le backoff avant de recréer la paire. Un redémarrage immédiat en boucle n’est pas une réussite du Safe Mode.

### N1 — trois crashs en 30 secondes

L’ordre fonctionnel attendu est :

1. conserver et utiliser la configuration utilisateur préexistante lorsque cette route native est disponible ;
2. sinon, proposer la dernière génération valide après contrôle explicite ;
3. utiliser la scène `marea-plm` figée **uniquement** lorsque l’absence de configuration préexistante est confirmée.

Le noyau implémente cet ordre (`safe_mode::run_n1`) et le teste hors session graphique. Un inventaire de l’état préexistant absent ou illisible interdit la roue figée, et une configuration préexistante n’est jamais remplacée par marea-plm. Le lanceur n’utilise pas encore cette cascade : la commande ci-dessous reste la seule route exécutable, pour la roue figée uniquement.

Le lanceur exige donc :

```bash
ISLANSIA_FROZEN_PLEAMAR=/chemin/vers/pleamar \
ISLANSIA_FROZEN_MAREA=/chemin/vers/scene.plm \
./islansia.sh safe-mode --no-preexisting-configuration
```

Cette commande ne télécharge aucun runtime et ne prétend pas restaurer une configuration. Elle exécute seulement les deux artefacts figés fournis explicitement.

### N2 — TTY

Le niveau N2 est une sortie vers une session TTY contrôlée par l’utilisateur. Aucun snapshot système, Global Theme avec layout ou retour arrière natif n’est appliqué automatiquement. Le noyau sait écrire un rapport N2 filtré, en 0600, qui liste les tentatives N1 et les générations Islansia valides. Le basculement TTY réel reste à tester sur machine jetable.

## Générations et retour arrière

Une génération Islansia regroupe shell, services et thèmes dans un manifeste commun. Le contrôle de santé reçoit le payload candidat avant que le pointeur courant ne change. Un échec doit laisser la génération précédente utilisable.

Une génération n’est **pas** un snapshot du système. Elle ne doit contenir que les fichiers explicitement admis par l’inventaire. Toute restauration de configuration existante passe par l’autorité native ou l’adaptateur prévu, avec consentement, jamais par une écriture directe de l’UI ou du thème.

## Conditions de test avant toute revendication

Les scénarios suivants restent obligatoires dans un environnement jetable :

- crash du runtime, de la scène puis des deux processus ;
- trois crashs dans la fenêtre de 30 secondes et respect réel du backoff ;
- configuration absente, valide, tronquée, hostile et en lecture seule ;
- disque plein ou health check refusé avant bascule ;
- retour à la dernière génération valide sans toucher à une configuration préexistante ;
- veille/reprise, hotplug et perte du compositeur ;
- confidentialité des logs pendant chaque échec.

Tant que ces preuves ne sont pas jointes à une version précise, le Safe Mode et le rollback restent des primitives partielles, pas une garantie de récupération.
