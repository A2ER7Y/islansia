# AGENTS.md — Univertia

> Instructions pour tout agent de code (Kimi Code ou autre) travaillant sur un dépôt Univertia.
> À placer à la racine de chaque dépôt. **Lire entièrement avant toute tâche de développement.**
> Ce fichier fait foi pour les règles transverses ; le document maître de chaque projet fait foi pour son périmètre.

---

## 1. Contexte

Univertia est le projet central : chaque dépôt est un sous-projet d'un même écosystème.
Le suffixe **-tia** des noms de projets a un double sens : **T**uring **I**ntelligent **A**rtificial et **T**uring **A**lan **I**nformatique — dans les deux lectures, hommage à Alan Turing.

**Vaisseau amiral : CK + COOP.**
- **CK (Center Kernel)** : noyau à gestion mémoire transactionnelle stricte (demande → vérification → commit), anti-injection à performance quasi native. Rust `no_std` + ASM x86_64.
- **COOP (Center Open Operation System)** : l'OS complet bâti sur CK. COOP est à CK ce que Fedora est à Linux.
- Vision : **« marcher partout, tout le temps, avec tout »** — un système unifié dans l'esprit HarmonyOS NEXT, mais **open source (GPL-2.0)** et **inblocable** : aucune restriction extérieure (sanctions, retrait de licence, kill-switch) ne doit pouvoir empêcher l'usage, la distribution ou la modification.

Tous les autres projets sont des **satellites** : ils alimentent CK/COOP ou prouvent des briques en amont. Ne jamais les traiter comme prioritaires sur CK/COOP.

## 2. Règles absolues (non négociables)

### R1 — Langages autorisés
Uniquement : **Rust, Go, Lua/Luau, HTML, CSS, ASM**.
Aucun autre langage sans décision explicite et datée de l'utilisateur.

**Exception R1a (validée, périmètre Android/Androitia uniquement)** :
- Le code injecté dans le framework Android (hooks LSPosed, dex, Smali) s'écrit en Java/Kotlin/Smali — ART n'exécute que du bytecode JVM.
- Les hooks de couche native s'écrivent en **Rust**, jamais en C/C++.
- Les outils tiers adoptés (KernelSU, Shizuku…) s'utilisent tels quels, sans réécriture, et restent optionnels.
- À terme (~2-3 versions), les outils tiers critiques seront réécrits en langages R1.

### R2 — Versionnement des documents
- `v1.xx` = version **vérifiée** ; `v1.xx.a` = **non vérifiée**.
- « Vérifié » signifie : **l'utilisateur a lu le document et validé son contenu**. L'agent ne promouvoit jamais une version `.a` lui-même.
- Quand `xx` atteint 99 → `v2`, et ainsi de suite.
- Tout document produit par l'agent naît en `.a`.

### Documents maîtres
- Un document maître par projet, versionné selon R2.
- **Le document CK fait foi.** La partie II du document COOP est une copie de CK : toute modification se fait dans CK puis se resynchronise dans COOP — jamais l'inverse.

### R3 — Tenue des documents vivants
- **PROJECT_CONTEXT.md** (racine du dépôt) = le **journal de raisonnement** de l'agent : hypothèses, alternatives écartées ET pourquoi, blocages, essais échoués, décisions prises en route, preuves (mesures, commandes). But : qu'une autre IA reprenne le projet sans mémoire de la session. Tenu **à chaque lot**, daté ; on ajoute, on ne réécrit pas l'historique ; une correction se marque comme telle.
- **documentation/** = les documents **durables** du projet : état actuel, contrats, formules, décisions actées, registres de composants. C'est ce qui est **gardé** — sans la mécanique de la réflexion, qui vit dans PROJECT_CONTEXT.md. Versionnés selon R2 (naissance en `.a`).
- En un mot : le **pourquoi** va dans PROJECT_CONTEXT.md, le **ce qui est** va dans documentation/. Aucun des deux ne remplace le document maître.

## 3. Carte des projets

| Projet | Rôle | Stack | Statut |
|---|---|---|---|
| **CK** | Noyau | Rust `no_std` + ASM | Conception (doc maître v1.31) |
| **COOP** | OS sur CK | Rust + ASM | Conception (doc v1.1.a) |
| **Omnitia** | PM typé / traducteur universel (fork d'Omni), base userland COOP | Go + Rust | Phase 1 : changeur d'init systemd↔dinit |
| **Islansia** | Shell Wayland (island + dock + Color Engine) | Luau (.plm) + Rust/iced | Spécifié |
| **Androitia** | Modding Honor MagicOS | Java/Kotlin (R1a) + Rust natif | Actif |
| **Sensotia** | Projet web | HTML/CSS (+ WASM Rust/Go, JS non tranché) | À discuter |
| **Organitia** | App d'organisation | — | **Fini** ; chantier : MCP Organitia |

Question en suspens à ne pas trancher seul : logique web navigateur (WASM strict vs glue JS) → à décider avec l'utilisateur dans la discussion Sensotia.

## 4. Discipline de développement

### Principes CK/COOP à respecter dans le code
- Tout est un **commit** : demande → vérification → commit. Pas d'effet de bord invisible.
- Communication **verticale uniquement** entre modules ; jamais de pair-à-paire entre frères.
- Aucune injection/modification de code sans commit d'autorisation borné et audité.
- Journal d'audit first-class : toute action sensible est tracée.
- « On autorise tout, on recommande le bon » : signaler, ne jamais bloquer silencieusement.

### Par langage
- **Rust** : `unsafe` isolé et justifié en commentaire ; `cargo clippy` propre ; `no_std` pour tout ce qui touche CK ; tests unitaires sur la logique pure.
- **Go** : binaires statiques (`CGO_ENABLED=0`), pas de dépendance système ; `go vet` propre.
- **Luau** : typage strict (`--!strict`) quand le contexte le permet.
- **HTML/CSS** : sémantique, accessible, sans framework JS sauf décision Sensotia.

### Sécurité et tests
- **Jamais de test sur machine réelle** pour Omnitia et tout ce qui touche init/stockage : VM QEMU avec snapshots uniquement.
- Jamais de secret, token ou mot de passe en clair dans le code, les docs ou les commits.
- Pas de `push --force`, pas de suppression de branches sans accord.
- Relecture **« œil hostile »** avant toute version candidate vérifiée : chercher activement les failles, pas confirmer que ça marche.

### Dev assisté par IA (assumé)
L'utilisateur développe avec des agents. Donc :
- Code lisible par un humain avant tout : noms explicites, commentaires sur le *pourquoi*, pas sur le *quoi*.
- Commits petits et thématiques, messages en français.
- Quand une décision d'architecture dépasse le document maître : **s'arrêter et demander**, ne pas improviser.

## 5. Outillage agent : skills, MCP, code mode

### Skills
- Réutiliser les skills existantes avant de coder from scratch (format `SKILL.md` : instructions packagées pour agents).
- Toute procédure répétée ≥ 3 fois (build QEMU, resync COOP depuis CK, release d'un document maître…) mérite d'être figée en skill — proposer sa création à l'utilisateur.

### MCP
Serveurs recommandés selon le chantier :
- **Toujours utiles** : git, filesystem, shell sandboxé.
- **Rust/CK** : accès docs.rs / crates.io pour vérifier les APIs au lieu d'inventer.
- **Organitia** : le futur MCP Organitia est le canal prévu pour que les agents (et Yoyo/Androitia) modifient les données de l'app.
- **GPU (le truc NVIDIA)** : si un jour un chantier touche au profilage GPU, au passthrough ou au compute, NVIDIA publie des **skills Nsight AI** (Compute Sanitizer, Nsight Systems) et un **serveur MCP CUDA** — à brancher à ce moment-là, pas avant.
- **Modèles** : surveiller **Nemotron 4** (famille open weights NVIDIA pensée pour agents de code longue durée, Super attendu début 2027) comme candidat d'exécution locale, cohérent avec l'objectif « inblocable ».

### Code mode
Pour les tâches multi-outils ou répétitives, préférer le **code mode** : écrire un script (dans les langages R1, ou le shell du sandbox pour l'outillage) qui orchestre les appels — boucles, `try/catch`, parallélisme — au lieu d'enchaîner les appels d'outils un par un. Plus fiable, plus rapide, moins de contexte consommé.

## 6. Definition of done

- [ ] Conforme à R1/R2 et au document maître du projet.
- [ ] Compile et passe les tests (VM si applicable).
- [ ] Aucun secret, aucun effet de bord non journalisé.
- [ ] Document maître mis à jour en version `.a` si le design a changé.
- [ ] PROJECT_CONTEXT.md (raisonnement) et documentation/ (état gardé) mis à jour selon R3.
- [ ] Résumé en français des changements et des points laissés ouverts.

*AGENTS.md v1.1.a — non vérifié, en attente de relecture par l'utilisateur (règle R2).*
