# Architecture Islansia — Document de spécification (version pleamar)

> Spec de référence du projet, socle **pleamar** (décision actée : full pleamar). Toute décision technique future doit s'y conformer ou justifier explicitement une déviation.
> Plan B théorique si pleamar s'avère impraticable : `Architecture Islansia — plan B Quickshell dérivé.md` (même design fonctionnel, socle Quickshell 0.3.2 + roue de secours figée adaptée au compositeur).
> Inspirations (sans fork) : quickshell-dynamic-island (lunanoir21) · Noctalia v5 (plugins) · Ambxst (mods) · Caelestia (fluidité) · DankMaterialShell (simplicité) · Honor Magic Capsule (animations) · end-4/dots-hyprland · pocket-dots (compagnons Pokémon) · skwd-wall (wallpapers) · ApolloShell (macOS/iOS, Nexus) · tacit (apps, notch) · denial (settings cliquables, tout-intégré) · pleamar + marea-plm + pleamar-wm (k4ditano) · hypredging + confined-floats · Orbitos(-island) · NyarchAssistant · Cartridges · quickshell-games-launchers (Eaquo) · ilyamiro/nixos-configuration · miniguys/desktopify-lite · Xiaomi/HyperOS (points privacy) · Mugen/AMV (wallpapers animés).

---

## 1. Identité

| **Nom** | Islansia (anciennement « hyprtia », renommé) |
| --- | --- |
| **Nature** | **Environnement post-install Bedrock Linux** : stratas Arch + Fedora — l'utilisateur choisit quelle strata héberge la partie « user » et laquelle héberge la partie « bas niveau ». **Hors Bedrock Linux → installation normale** (une seule distro). Comprend : installateur interactif + dynamic island (panel central) + système d'environnement |
| **Repo** | Local actuellement — branche `/dev` (développement), branche `/projet` (versions stables publiques) |
| **Licence** | MIT (code original) |

## 2. Versions cibles et stack

| Composant | Version |
| --- | --- |
| Hyprland | 0.56.2^61.git23118f9-1 (config Lua) |
| **pleamar** | runtime principal d'Islansia (dernière version via `pleamar-update`) + **runtime figé épinglé avec ses dépendances vérifiées** pour la roue de secours (§4.1) |
| Quickshell | 0.3.2 — **plan B uniquement** (chemin 2, voir document dédié) ; absent du chemin principal |
| KDE Plasma | Wayland — cible principale ; capacités et chemins d’intégration propres à KWin, pas identité technique avec Hyprland |

| Langage | Rôle |
| --- | --- |
| **pleamar (`.plm`) + Luau (`.luau`)** | Shell (île), widgets, panels — toute l'UI système. Springs natifs, SDF, shaders WGSL, plugins isolés avec permissions encore grossières |
| **Rust (GUI : iced)** | App Paramètres (fenêtre standard, pas une layer) + services bas niveau (pont CAVA → Color Engine, IPC Hyprland). Un seul langage pour tout ce qui n'est pas la scène |
| **Lua** | Uniquement `hyprland.lua` (binds, autostart) |
| QML + JS | **Plan B uniquement** (shell Quickshell + app Paramètres QML du plan B) |

**Pont Lua ↔ pleamar** : `hl.bind(...)` → `pleamar --say islansia ...` (événements externes vers la scène).

**Langages de config par compositeur** (l'adapter traduit — Islansia **n'écrit jamais** la config du compositeur directement) :

| Compositeur | Config native | Interface |
| --- | --- | --- |
| Hyprland | Lua | `hyprland.lua` + IPC |
| KDE Plasma | INI | `kwriteconfig6` + KWin Scripting/D-Bus + Plasma Desktop Scripting (`evaluateScript`) ; restauration exacte des panneaux |
| denial | `settings.json` + GUI Flutter | `denialctl` / socket versionné ; Rust reste l’autorité de persistance — pas de Lua |
| pleamar-wm | `session.conf`, `keys.conf`, `wm/session.plm` | Interfaces réellement exposées par la version/commit épinglée |

Règle : chaque CompositorAdapter expose ses capacités ; l'UI des Paramètres envoie les demandes à l'adapter, qui les traduit dans le langage natif du compositeur.

**Pourquoi pleamar** : springs natifs sur chaque propriété, animation indépendante de la logique (supprime le blocage par le thread Luau, pas toute perte de frames sous charge machine), formes SDF qui fusionnent (bulle + pointes morphing), plugins isolés avec permissions, live reload avec fallback et langage vérifié au chargement. Les mesures amont 81 Mo / 175 ms sont celles d’une scène de référence, pas une garantie Islansia (#134).

**Politique compositeurs** : **un seul core, zéro fork**. La surface visible (île, dock, panels, widgets) partage les mêmes scènes et le même contrat fonctionnel lorsque layer-shell et les protocoles nécessaires existent. Ce qui change d’un compositeur à l’autre = la **couche d’intégration** (workspaces/focus, bordures, blur, capture, drag-to-workspace, suspend/restore) et les dégradations imposées par ses capacités. Aucune identité pixel-perfect, de sécurité ou de performance n’est promise entre moteurs ou compositeurs.

- **Le CompositorAdapter est un contrat formel avec matrice de capacités** : chaque adapter déclare ses capacités (`workspaces`, `borders`, `blur_rules`, `drag_to_workspace`, `config_suspend_restore`…). Capacité manquante = feature **dégradée proprement**, jamais d'erreur (ex. Wayfire sans hypredging : la zone de drop ne s'affiche juste pas). **Les réglages suivent les capacités** : si un WM n'a pas de blur natif, aucun paramètre blur n'est affiché pour lui — l'UI des Paramètres est générée depuis la matrice, jamais de réglage fantôme.
- **Compositeurs principaux** : **Hyprland, KDE Plasma, denial et pleamar-wm**. Hyprland et KDE sont les cibles pleinement spécifiées. pleamar-wm est une cible expérimentale à épingler par version/commit. denial reste une cible expérimentale/dégradée pour le shell externe tant que layer-shell n’est pas publié (#132) ; sa capture native peut néanmoins servir aux miniatures.
- **Compositeurs secondaires — hors obligations** : niri, Sway, MangoWC, Scroll, labwc, dwl, Miracle, Wayfire et Pinnacle restent des inspirations ou des cibles d’adapters communautaires, pas des engagements de release. Le mode protocoles-seuls n’est activé qu’après détection de chaque capacité : ext-workspace-v1 et wlr-output-management ne sont pas universels. Aucun plugin compositeur n’est réécrit tant que la cible n’est pas déclarée principale.
- **Deux moteurs d'animation, deux responsabilités** : ① **l'île/l'UI** = pleamar (springs natifs, SDF, shaders WGSL) ; ② **les transitions de wallpaper** = skwd-wall v2 (39 transitions, départ bord/curseur). skwd-wall a une évolution majeure en cours côté projet (WPE WIP, nouvelles versions) — règle : **on suit ses versions** (mises à jour via générations atomiques, tests visuels IA avant bascule, toujours en processus séparé — risques #115/#121/#122) et on maintient des **points de compatibilité par WM/DE** (KDE : `skwd-paper-plasma` ; ailleurs : layer verrouillée sous l'île) pour que les transitions fonctionnent sur les **cibles principales effectivement supportées**, selon la version de skwd-wall ; GNOME/Cinnamon ne sont pas promis (#115). Même règle de suivi pour pleamar lui-même.
- **Tests** : validation visuelle par l’IA et A2ER7Y, complétée par des tests automatisés de compilation, protocoles, services et restaurations. La CI ne repose pas uniquement sur une appréciation visuelle de l’IA.

**Note Fedora** : disponibilité Hyprland, état des COPR et compatibilité Qt varient avec la version de Fedora. Le doctor détecte la source du paquet, les bibliothèques liées et le résultat du premier frame ; un COPR (dont AshBuk/Hyprland-Fedora) n’est proposé qu’après vérification datée de son contenu, sans prétendre qu’un RPATH privé immunise contre tous les conflits (#119/#120).

## 3. islansia.sh — le tout-en-un

```javascript
islansia.sh install all      # système + dépendances + environnement + île
islansia.sh install island   # uniquement le shell
islansia.sh launch / stop    # superviseur (suspend bars → lance → restore)
islansia.sh update           # core + plugins + mods, générations atomiques
islansia.sh doctor           # santé complète et très complète — détecte aussi les anomalies visuelles (ex. un élément de l'UI qui bouge beaucoup et rapidement sans raison)
islansia.sh config           # lance l'app Paramètres (option : --page <id> lien profond)
islansia.sh plugins ...      # install/enable/disable/list
islansia.sh mods ...         # install/enable/disable/reorder/rollback
islansia.sh debug-report     # rapport Super+B (aussi via IPC/binds)
islansia.sh uninstall        # propre + restauration état d'avant + suppression de TOUT ce qu'Islansia a fait (fichiers, services, règles, binaires épinglés)
```

L'installateur interactif appelle `islansia.sh` ; les explications FR/EN (« Ceci installe X, impacte Y, recommandé si Z ») accompagnent chaque question **uniquement pour `install all`** — la version `install island` est minimale : pas d'installation de DE/WM, juste le shell + le lancement auto. **Seule interaction : le choix d'un ou plusieurs WM/DE** cibles (détectés automatiquement, proposés en liste — Hyprland, KDE, denial ou pleamar-wm ; les autres adapters restent communautaires) ; la syntaxe d'autostart et les capacités activées sont adaptées au(x) choix.

## 4. Filets de sécurité

### 4.1 Safe Mode (haute priorité) — cascade finale

**Fondation : pleamar** (runtime principal d'Islansia). Roue de secours : **marea-plm figée** (shell de référence de l’auteur de pleamar) tournant sur un **runtime pleamar figé** (version épinglée, dossier séparé, jamais mis à jour). Le paquet de secours conserve aussi les bibliothèques nécessaires ou vérifie leur compatibilité : copier le seul binaire ne fige pas ses dépendances partagées (#111).

⚠️ **Roue de secours et restauration (règle finale)** : on **restaure toujours** la config de l'utilisateur quand elle existe. La config figée marea-plm (dotfile de secours) n'est utilisée **que s'il n'existe aucune config shell/dotfile préexistante** (pas de waybar, quickshell, ags, end-4, etc. détecté) — elle meuble le vide, elle ne remplace jamais l'existant. Sur KDE : restaurer les panneaux Plasma dans leur état initial (cf. ligne KDE ci-dessous).

**Check de conflit au lancement** (`islansia.sh launch`, avant tout démarrage) : détecter tout processus shell déjà actif avec une config chargée — `quickshell`, `ags`/`astal`, `ignis`, `eww`, `waybar` avec config, un autre `pleamar`, etc. Si détecté : **jamais de lancement par-dessus** (deux shells = layers qui se chevauchent, NotificationServer en conflit — risque #26).

- **Lancement manuel** : le script propose de suspendre proprement la config existante (chemin normal) ou d'annuler.
- **Lancement auto** (autostart de session) : **remplacement direct, sans demander** — la config externe est suspendue et Islansia démarre ; la config suspendue sera restaurée au stop/uninstall. Doctor vérifie aussi ces conflits.

Cascade de secours — du plus léger au plus brutal, on ne monte d'un étage que si le précédent a échoué :

- **N0 — plantage isolé** : Islansia crash une fois → le superviseur le relance avec un backoff borné, l’utilisateur voit juste l’île clignoter. Mais **3 crashs en 30 s** = bug systématique, relancer ne sert plus à rien → abandon, on passe à N1.
- **N1 — bug répétitif → fallback** (voir watchdog ci-dessous) : on **restaure toujours la config de l'utilisateur** si elle existait (Hyprland avec config externe, panneaux Plasma sur KDE). La config figée marea-plm (+ binaire pleamar épinglé) ne sert que si **aucune config préexistante** : environnement basique mais fonctionnel (terminal, logs, désactivation du mod coupable). Dans tous les cas : popup d'avertissement + logs conservés + `Super+B` rapport debug prêt à poster.
- **N2 — tout le graphique est mort** (compositeur ou session HS, la roue de secours ne peut plus tourner non plus) : passage en TTY pour lire les logs et réparer ; si le compositeur peut être relancé, repartir sur Hyprland/KDE nu avec binds + terminal. Point final pour Islansia : la restauration de snapshots BTRFS/snapper est une **action manuelle de l'utilisateur** — Islansia ne restaure jamais de snapshot lui-même, il documente la procédure dans `RESTORE.md`.
- **KDE (cas particulier, à tous les étages)** : Islansia masque les panneaux Plasma pour prendre leur place — en cas de crash il doit **toujours les restaurer dans leur état sauvegardé** (visibilité, autohide, géométrie et configuration, cf. risques #87-91), sinon l’utilisateur peut se retrouver sans barre ou avec une configuration modifiée.
- **Généralisation à tous les WM/DE** : la règle KDE ci-dessus vaut pour **tout compositeur** dont Islansia suspend/masque un élément natif (panneaux, barres, docks natifs) : cet élément est **toujours restauré** au stop/crash/uninstall, quel que soit le WM/DE. **Seule exception** : le cas de lancement automatique (autostart de session) — le remplacement est direct (cf. check de conflit ci-dessus) mais la suspension reste inversée au stop/uninstall.

**Le watchdog** (micro-daemon permanent, seul processus toujours actif — la roue de secours ne consomme **rien** tant qu'Islansia tourne) :

- Surveille les deux processus : la scène Islansia et son runtime pleamar.
- Si l’un des deux manque → tue l’autre (pas de zombie), puis relance avec backoff ; 3 crashs en 30 s font passer au fallback N1 approprié (restauration de la config utilisateur / panneaux Plasma ; config figée marea-plm **uniquement s'il n'y a aucune config préexistante**).
- Si Islansia revient à la vie → inverse proprement.

**Règles de la config de secours** (mêmes spécificités que le principe end-4 figé) :

- **Figée** : jamais mise à jour, hors générations atomiques, **aucun mod ne peut la patcher** — c'est la seule chose du système que rien ne modifie.
- Bugs non critiques tolérés : c'est une roue de secours, elle doit marcher, pas être belle.
- Isolation processus : Islansia et la roue de secours sont deux processus pleamar distincts — un crash de notre scène/logique/plugins ne touche jamais la roue de secours.
- Isolation version : le runtime figé et ses dépendances vérifiées couvrent les régressions du moteur pleamar introduites par les mises à jour.

`Super+B` = rapport de debug formaté markdown (versions, génération active, mods/plugins, logs récents, **vie privée filtrée** : pas de chemins perso ni titres de musique etc) copié en presse-papier, prêt pour GitHub/Discord/Reddit.

### 4.2 Générations atomiques (style Ambxst)

- Arbre core **propre, jamais modifié** ; les mods sont composés par-dessus en copie.
- Activation atomique + **health check** (~8 s) → rollback auto vers génération précédente si l'île ne répond pas.
- `islansia.sh update` passe par le même pipeline (jamais de bureau cassé par un update).

### 4.3 Hot-Reload 

- Watcher du service de configuration Islansia → confirmation popup → application à chaud **sans redémarrage**. Le rechargement interne de pleamar vérifie les timestamps quatre fois par seconde ; il ne faut pas le décrire comme un watcher inotify natif (#129).
- **Hot-reloadable** : couleurs, règles skip, toggles, opacités, langue.
- **Restart-required** : mods, structure de fichiers, ajout de widgets.
- Un hot-reload cassant est détecté par le health check → rollback auto.

## 5. Color Engine (service core, Rust)

### Principe fondamental

**Position = fréquence · Couleur = énergie.** Les zones ne sont PAS assignées à des Hz : les Hz sont assignés à des couleurs, recalculées en continu.

### Pipeline

```javascript
CAVA → 16 bandes (valeurs 0–100%, déjà lissées par CAVA : attaque rapide, chute lente)
     → pour chaque bande : % → position sur le chemin chromatique
       (0% = violet le plus sombre → 100% = jaune/blanc vif)
     → interpolation OKLCH
     → publie 16 tokens couleur à toutes les surfaces (~60 Hz)
```

- **16 bandes / 16 couleurs max affichées simultanément** (configurable 4/8/16, table régénérée automatiquement).
- **Zones fixes à l'écran** (parcours périphérique, serpent de la bande 1 vers la 16) :

```javascript
 [1][2][3][4][5]        10 zones haut/bas
 [6]           [7]       6 zones gauche/droite
 [8]           [9]
[10]          [11]
[12][13][14][15][16]
```

- L'île vit dans les bandes 2–4 (haut-centre = la bulle), panels latéraux 6–11, dock/bas 12–16.
- Chaque surface déclare quelles zones elle recouvre → le shader interpole un dégradé OKLCH entre zones adjacentes.
- **Mode silence** : énergie nulle → toutes les zones au bout sombre → fondu (chute lente) vers **accents transparents + blur ~20%** délégué au compositeur (`layerrule` Hyprland / KWin). Aucun sampling d'écran : le wallpaper (AMV Mugen) transparaît directement.
- **Garde-fou luminance** : seuil minimal de luminosité sur les tokens (lisibilité + accessibilité) — les couleurs ne peuvent jamais devenir invisibles.
- Mise en pause : CAVA redescend naturellement → les couleurs glissent vers le sombre sans logique spéciale.

## 6. L'île Islansia

### 6.1 Forme — la bulle suspendue

```javascript
┌─ ÉCRAN ──────────────────────────────┐
╲                                       ╱  ← POINTES : partent de la bulle,
 ╲                                     ╱     montent EN DIAGONALE vers les bords
  ╲                                   ╱      de l'écran (courbes de Bézier)
   └─────┬───────────────┬─────┘
         │   01:38  47   │         ← BULLE : coins arrondis, détachée du bord
         └───────────────┘           (≈10px d'espace — en % de l'écran)
```

- **Une seule forme continue** : pointes diagonales + creux central + bulle arrondie, définie en **SDF pleamar** (formes signées qui fusionnent nativement — le morphing bulle↔pointes est le cas d'usage exact pour lequel le moteur SDF existe ; courbes quadratiques et primitives SDF réellement supportées ; pas de cubiques directes dans `path` (#131)).
- **Fond noir**, opacité **50 % au repos / 80 % actif** (wallpaper visible, texte lisible), transition animée ~200 ms.
- **Toutes les tailles en % de l'écran** — jamais de px fixes (sauf détails : épaisseurs de bordure, police minimale).
- Les **springs natifs** animent les points de contrôle de la forme SDF → morphing "goutte de mercure" entre modes.

### 6.2 Animations (philosophie Honor)

- **Springs natifs pleamar** — chaque propriété est un ressort par construction (largeur / hauteur / points de contrôle, légèrement désynchronisés). Aucun import d'animation nécessaire : c'est le modèle par défaut du runtime.
- **Interruption à tout moment depuis la vélocité courante** (pas de sauts) — natif : l'animation est indépendante de la logique, une réassignation de cible repart de l'état courant. Le blocage du thread de logique ne bloque pas le moteur de springs ; cela ne garantit toutefois pas le frame time si le CPU, le GPU ou le compositeur est saturé (#7).
- Stagger 30–50 ms sur le contenu entrant/sortant (offsets de délai dans la scène).
- Rendu GPU natif wgpu ; jamais d'interpolation animée sur les valeurs à 30–60 Hz (spectre CAVA) — elles se bindent directement.

### 6.3 Pointes-spectre (TipSpectrum)

- **8 bandes CAVA dans la pointe gauche + 8 dans la droite**, suivant les ramps diagonales.
- Zone totale des pointes ≈ 1–2 % de l'écran (valeur indicative, configurable).
- Couleur des micro-barres = **token Color Engine de leur bande** (option monochrome en réglage).
- Hauteur max 2 % — un détail visible en s'approchant, pas un élément criard.
- **Visibles uniquement en mode lecteur actif** ; sinon pointes noires et vides.
- Rendu direct des valeurs CAVA (binding direct, jamais de spring sur le spectre).

### 6.4 Navigation par modes

**Clic sur la bulle → la molette définit les modes** (le focus est capturé par la bulle) :

```javascript
molette ↓ / ↑ : horloge ⇄ lecteur ⇄ notifications ⇄ appel (prioritaire si actif)
```

Chaque switch = morphing de la forme (springs sur les Béziers). Le mode appel est prioritaire : lorsqu’un appel arrive, la molette bascule dessus automatiquement.

### 6.5 Les modes

**Mode Horloge (défaut)**

- L'heure (seul élément temporel autorisé dans la capsule — **pas de timer, pas d'alarme, pas de vue workspaces**).
- Icônes des notifications **maximum 10, puis « … »**.
- **Cercle privacy style Xiaomi** (comme l'île HyperOS à deux points) : s'affiche à côté de la bulle quand micro/caméra actifs — point coloré = alerte.
- **Haut-droite** : bouton **KDE Connect** (interface refresh simple, style Caelestia/NyarchAssistant — le plus simple à implémenter) + **compteur de mises à jour** (AUR / Flatpak / Snap / AppImage / Islansia).

**Mode Lecteur** (le module prioritaire)

- **Paroles** : ligne par ligne via **LRCLIB** (gratuit, sans clé). Ligne courante **blanc**, lignes voisines **gris**. Affichées **uniquement si lecture en cours** (pas en pause) ; un recalage est possible lorsque la position du player dérive.
- Paroles non timestampées : affichées avec le libellé « non synchronisées » ; aucune ligne si elles sont absentes ou incompatibles avec une vidéo/clip.
- Synchro : `Position` MPRIS lue une fois + extrapolation par horloge locale + recalage doux (lerp) toutes les 2–3 s + écoute du signal `Seeked`.
- Cache disque + **cache des échecs avec TTL** (un morceau sans paroles n’est pas redemandé à chaque lecture, mais peut être retenté après expiration ou changement de métadonnées).
- Nettoyage regex des métadonnées (« - Topic », « (Official Video) »…) avant recherche.
- Pointes-spectre actives.

**Règles de skip (macros musique)**

- Clé : **artiste + titre + SOURCE** (Spotify ≠ YT Music — montages différents ; la durée n'est pas utilisée).
- Segments multiples par titre (`from`/`to`) : skip d'intro ET d'outro dans la même règle.
- Création : **bouton dans le lecteur ET bind** (même handler IPC) — deux appuis marquent `from` puis `to`.
- Règle appliquée à **chaque démarrage naturel de morceau**, y compris après un next manuel. Exception : un **seek manuel à l’intérieur du morceau** vers un segment ne re-skippe pas (l’utilisateur a le droit d’écouter). Le seek automatique utilise `SetPosition` avec le `TrackId` courant lorsque `CanSeek` et les métadonnées le permettent.
- Jamais de notification d'erreur : c'est une feature de confort (échec silencieux si `CanSeek` = false).
- Confirmation visuelle micro-animation dans la capsule.

**Mode Notifications**

- Pop dans la pilule + panel étendu = **historique complet** des notifications.
- Appels : mode dédié prioritaire (prend le dessus sur la bulle).

## 7. Le dock (5 sections)

### Principe fondamental

Le dock affiche **uniquement les fenêtres GUI actuellement ouvertes** (visibles ou minimisées). Rien d'autre : pas de cache, pas d'historique, pas de daemons, pas de services système. Une application fermée **disparaît immédiatement** du dock. Si minimisée, la fenêtre garde le dernier workspace où elle a été ouverte et reste dans la section correspondante.

### Règle de placement

| La fenêtre GUI est sur... | Section |
| --- | --- |
| Workspace 1 | **Section 2** |
| Workspace 2 | **Section 3** |
| Workspace 3+ | **Section 4** |
| Fermée | **Disparaît immédiatement** |
| Pas de fenêtre (daemon, service…) | **N'apparaît jamais** |

### Les 5 sections

- **Section 1 — Extrême gauche** : app launcher (deuxième launcher, même comportement que la top bar ; un seul ouvert à la fois).
- **Section 2 — Workspace 1** : applications ouvertes sur le workspace 1, même minimisées ; comportement style Mac/Windows.
- **Section 3 — Workspace 2** : idem pour le workspace 2.
- **Section 4 — Autres workspaces** : applications des workspaces 3+, même minimisées.
- **Section 5 — Extrême droite** :
- Widget gestionnaire de copier/coller (ultra configurable) ;
- Gestionnaire Bluetooth (design inspiré de ilyamiro/nixos-configuration, image 5) ;
- **Mixeur de volume par application**  : chaque app audio = un contrôle (ex. baisser Clair Obscur : Expédition 33 sans toucher Spotify). Données : streams PipeWire groupés par application via le service audio natif pleamar (cf. §14.1), sliders en courbe cubique ou linéaire selon l’API (risque #21), cap à 1.0 (risque #63), nœuds « effect » ignorés (risque #70).

### Fonctionnalités

- **Drag & drop** pour réorganiser les icônes **uniquement au sein d'une même section**.
- **Aperçu fenêtre au survol** : service `thumbnails` pleamar via `ext-image-copy-capture-v1` quand le compositeur l’expose ; fallback adapter `wlr-screencopy-unstable-v1` uniquement si disponible, sinon icône. Debounce 150–200 ms, miniature 320×180, fade-in/fade-out.
- **Séparateurs animés** entre les 5 sections.
- **Trois modes d'affichage** : intelligent (apparaît au survol du bord) · normal (toujours affiché) · caché (jamais affiché).
- **Règle de taille** : le dock vide fait **la même taille que la capsule** (bulle) — cohérence visuelle entre les deux surfaces, et tailles toujours en % de l'écran (§6.1).
- Données fenêtres/workspaces : IPC Hyprland natif pleamar si disponible, sinon pont Rust via crate `hyprland` exposé en service pleamar (§14.3) ; côté KDE, source équivalente via le CompositorAdapter.

## 7.1 Panels latéraux (widgets gauche et droite)

La capsule est flanquée à gauche et à droite de **boutons (scène pleamar) qui font office de panels** : ils ouvrent les widgets latéraux.

### Widgets Gauche (dossier `ia/app`)

**NyarchAssistant minimaliste** (base : NyarchLinux/NyarchAssistant)

- Interface ultra minimaliste type téléphone ; conserver l'image waifu, réduire l'interface globale.
- Ne prend pas toute la partie gauche (ni en hauteur, ni en largeur).
- Paramètres : modèles installables selon les providers réellement supportés (Ollama/llama.cpp pour le local). Les mentions **mode swarm de Kimi** et **Kimi K2.6** restent des options à confirmer dans NyarchAssistant, pas des capacités présumées.
- Optimisation très avancée pour limiter lag/crash de l'application.
- Intégration serveur **GitHub / GitLab / autre interface Git**.
- Possibilité de **modifier / créer / supprimer des fichiers**.
- **Mode offline** : support local via Ollama (Llama, etc.) — natif dans Nyarch.
- **Changement d'accent automatique selon la langue d'écriture**.
- Référence technique si besoin de plus de technique : jomvick/Orbitos-island.
- **Positionnement** : dépannage rapide (« j'ai un bug méga grave → ça dépanne »), pas fait pour une utilisation extrême en boucle.

**Widget temps d'écran** (design : ilyamiro/nixos-configuration, image 6)

- Temps d'utilisation **par application** + temps d'utilisation du pc : année / mois / semaine / depuis install.

**Raccourcis personnalisables**

- Programmes/scripts définis par l'utilisateur dans Paramètres (ex. lancer `install.sh`, ouvrir un terminal spécifique, script custom).
- Pinning d'applications ; pour les éléments qui ne sont pas des apps : miniguys/desktopify-lite.

**Widget Todo / Organisation** (copie de end-4/dots-hyprland, image 2)

**Widget Compagnons Pokémon** (optionnel, inspiration : diegoMalagrida/pocket-dots)

- Une équipe Pokémon vit sur le bureau / dans le panel ; les Pokémon **évoluent avec l'activité Git** (commits GitHub, comme pocket-dots).
- Widget optionnel au sens §8 : désactivé = widget non instancié. Mode hors-ligne : état figé, aucune erreur.

### Widgets Droite en Haut (dossier `other`)

**Visionneuse de notifications**

- Bouton « Ne pas déranger » (NPD).
- Bouton pour tout supprimer.
- **Whitelist** : applications autorisées à notifier même en plein écran / NPD activé.
- **Gestion des permissions par app/site** : retirer / autoriser l'envoi de notifications (GitHub, Google, YouTube, etc).

**Contrôles audio**

- Bouton de sélection de l'**entrée** audio.
- Bouton de sélection de la **sortie** audio.

**Mode Performance (widget)**

- **Un seul profil par défaut** : le mode Performance.
- **Bouton toggle** dans le widget pour activer/désactiver le profil actif.
- Quand activé : applique les tweaks système pour performance max en jeu (MangoHud, Gamescope, gouverneur CPU, tweaks GPU…).
- **Configuration du widget** (mode paramètres) : choix des tweaks appliqués quand le mode est actif — modifiable de A à Z.
- **Profils supplémentaires** : création via Paramètres (catégorie Islansia), avec combinaisons de tweaks différentes ; **activation uniquement dans Paramètres** — le widget ne fait que toggle le profil actif (par défaut Performance, ou le profil sélectionné dans Paramètres).
- En mode petit, le widget affiche toujours son état (on/off).

### Organisation des widgets

- Bouton pour entrer en **mode modification** : vue éloignée avec tous les widgets ouverts en taille moyenne.
- **Panels repositionnables** (inspiration : Nexus d'ApolloShell) : en mode modification, les panels/widgets se **déplacent par drag** et se placent où l'utilisateur veut (gauche/droite/haut, ordre libre), positions persistées dans le profil.

## 7.2 Launcher unifié (apps + jeux)

Références : disposition **radiale/circulaire** des icônes (style « apps en cercle » du post r/hyprland) **sans visuel central** (pas de planète/sphère — le cercle flotte dans le vide, fond transparent + blur selon le thème actif) + mécaniques de **Eaquo/quickshell-games-launchers** (daemon persistant, toggle IPC sans cold start, config TOML live, i18n FR/EN, Big Picture optionnel).

- **Un seul launcher** pour les apps ET les jeux ; la recherche reste à son emplacement habituel, seul l'affichage des résultats change : les résultats se répartissent **en cercle** pendant la frappe (rotation du cercle à la molette, icônes qui s'affinent/rentrent selon le filtre).
- **Apps** : entrées `.desktop` standard.
- **Jeux** : **Cartridges comme unique source** (source par défaut, modifiable dans Paramètres et adaptée à l’installation selon les sources présentes ; pas de scanners multiples maison, on lit sa bibliothèque). Cartridges n’étant plus activement maintenu, ce connecteur reste optionnel et remplaçable (#133).
- De la référence on reprend : le **daemon persistant** (ouverte instantanée, liste pré-chargée, F5 pour rescanner), l'écriture de config **préservant les commentaires** (tomlkit), les badges favoris/récent, la navigation clavier + molette.
- On ne reprend PAS : wallust/pywal (remplacé par le Color Engine, §5), les scanners Steam/Heroic/Lutris directs (Cartridges s’en charge).
- Covers de jeux : via Cartridges / SteamGridDB optionnel (clé API dans Paramètres), cache borné (risque #105).

## 8. Système de widgets

- **1 widget = 1 fichier/dossier** · import/export de modules.
- **3 modes** : petit (icône) · moyen (interface du widget) · **« + »** = lien profond vers **l'onglet de ce widget** dans l'app Paramètres (ex. modifier une règle de skip du lecteur).
- **Désactivé = widget non instancié lors de la composition/génération de la scène** (pas de hidden cost visé — façon Ambxst). pleamar ne fournit pas de `Loader`/`LazyLoader` natif : ne pas promettre un chargement différé à chaud inexistant (#127).
- Timer / workspaces / tout module futur = widgets optionnels, jamais codés en dur dans la capsule.
- **Presets par wallpaper** (inspiration : skwd-wall v2) : une disposition de widgets (positions, tailles, widgets actifs) peut être liée à un wallpaper précis — « seul ce wallpaper utilise ce preset » — sinon preset global par défaut. Changement de fond = bascule de preset animée.

## 9. Extensibilité

### Plugins (style Noctalia — ils AJOUTENT)

- Manifest déclaratif (`plugin.toml`) + slots optionnels : `CapsuleChip.plm`, `PanelPage.plm`, `Settings.plm`, logique de fond en **Luau sandboxé**.
- **Isolation native pleamar** : chaque plugin tourne dans sa propre VM Luau et son propre thread, avec permissions demandées dans le manifest et affichées avant activation. Le manifest `plugin.toml` est lu par le service Islansia. ⚠️ L’approbation native reste « tout ou rien » et les permissions de commandes sont grossières (#130) ; Luau seul ne borne pas CPU/RAM. Timeout natif + désactivation après échecs répétés obligatoires (#109/#110) ; aucun budget mémoire par VM n’est promis sans support amont.
- `plugin_api` versionné (entier) — hors plage = affiché mais inactivable.
- **Installé ≠ activé.** Sources : repos git (officiel/communauté) ou dossier local.
- Settings déclaratives dans le manifest → UI auto-générée par l'app Paramètres.
- Un plugin n'utilise que l'API publique. Besoin de toucher le core → c'est un mod.

### Mods (style Ambxst — ils MODIFIENT le core)

- Manifest `islansia.mod.json` + patches/overlay composés sur l'arbre core propre.
- **Générations atomiques** avec rollback auto (voir 4.2) — l'arbre core ne contient jamais de mod.
- Ordre de charge explicite, dépendances en tri topologique.
- Prompt de confiance (auteur/licence/permissions) avant activation ; installé **désactivé** par défaut.

## 10. App Paramètres (Rust/iced, app séparée) — fonctionnement et règles natives

> **Stack : iced** (GUI Rust pur, Wayland natif via winit). Fenêtre standard, pas une layer-shell — son crash ne touche ni la scène ni le compositeur. Le plan B conserve sa propre app Paramètres en QML.

**Deux règles de forme** : ① l'ensemble « settings + apps » vise le niveau de finition tout-intégré de **denial** et **tacit** (§14.10) — cohérent, cliquable, satisfaisant, sans terminal ; ② **les réglages WM/DE suivent la matrice de capacités** (§2) : si le compositeur n'a pas de blur natif, aucun réglage blur n'apparaît — zéro paramètre fantôme.

**Distinction de scope** : la section 10 décrit **comment l'app Paramètres fonctionne** (mécanismes, règles natives : liens profonds, watcher, F1…). La section 15 « Paramètres et données » décrit **ce que l'utilisateur peut régler** et comment (thèmes, profils de performance, moteur de couleurs…).
**Fusion avec les réglages natifs** : l'app Paramètres **copie le périmètre de l'app de réglages native du WM/DE** — sur **denial** : layouts, affichages (displays), périphériques d'entrée (input), raccourcis, apparence ; sur **KDE Plasma** : catégories équivalentes de System Settings (géré par les mêmes interfaces natives que l'adapter, jamais en écriture directe) — **puis ajoute par-dessus** les catégories propres à Islansia (île, dock, widgets, Color Engine, plugins/mods, règles de skip). Une seule app pour tout régler, quelle que soit la WM/DE ; les entrées affichées suivent la matrice de capacités (§2).

- **Contrôle total** : opacités 50/80, presets de springs, modules, Color Engine, langue FR/EN, widgets, règles de skip…
- **Liens profonds** par widget (`islansia.sh config --page <widgetId>`).
- **Section règles de skip** : recherche, liste, toggles, édition au dixième de seconde, prévisualisation (seek le player à `from − 3 s`).
- Communication : écrit les fichiers config → l'île recharge à chaud via watcher (crash de l'app ≠ crash de l'île).
- **F1** = aide contextuelle (uniquement dans Paramètres) — textes d'aide déclarés à côté des contrôles, FR/EN.
- **Accessibilité** : contraste AA/AAA (le fond noir 50/80 + seuil de luminance en sont les fondations), navigation clavier complète, polices ajustables, option « réduire les animations ».

## 11. Conventions et pièges documentés

- **Pas de spring sur des valeurs haute-fréquence** (spectre CAVA) — binding direct (un spring par défaut sur tout = il faut explicitement le désactiver sur les props 30–60 Hz).
- **Les animations en boucle ne lient jamais directement une propriété visuelle** — elles pilotent un nombre réinitialisable avec une valeur de repos connue.
- FFT/spectre **jamais dans le thread Luau de la scène** — pont Rust dédié, tokens poussés aux surfaces.
- Rendu GPU wgpu natif ; flou délégué au compositeur, jamais en temps réel pendant un morphing.
- Shaders custom en **WGSL** (pipeline wgpu) — spectre des pointes et dégradés Color Engine en shader, pas en logique Luau par frame.
- Zéro fuite mémoire objectif ; widgets désactivés = non instanciés, sans prétendre à un lazy-loader pleamar inexistant.

---

## 13. Registre des risques (bugs connus et mitigations)

> Chaque entrée conserve son identifiant d’origine, mais toutes ne sont pas des bugs actifs. **Statuts** : « confirmé » = preuve directe ou cas identifiable ; « partiellement confirmé » = cas limité, formulation trop générale ou cause incertaine ; « obsolète/corrigé » = correctif amont ou limitation disparue ; « non confirmé » = source primaire insuffisante ; « prévention » = risque de conception, pas bug externe recensé ; « absent/non décrit » = aucune invention pour combler le registre. La mitigation reste une exigence lorsqu’elle protège Islansia, même si le bug d’origine est corrigé.
>
> #9 et #76 étaient absents du document original ; #101 ne contenait qu’une mitigation. Ils sont explicitement tracés en §13.16 et §13.11. Les liens renvoient à la documentation amont ou au cas précis : un cas isolé n’est jamais une preuve d’universalité.

### 13.1 Hyprland (1, 4, 22–24, 53–62)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 1 | Avec un fournisseur de configuration Lua, `hyprctl keyword` est refusé (« use eval ») ; un cas Omarchy montre aussi un code de sortie 0 malgré le refus. Ce n’est pas une suppression de `keyword` pour les configurations classiques. | Pilotage runtime Lua via `hyprctl eval` / API Lua ; toujours lire stderr, même si le code de sortie vaut 0. | Partiellement confirmé | [hyprctl](https://github.com/hyprwm/Hyprland/blob/main/docs/hyprctl.1.rst) · [cas Omarchy #6968](https://github.com/basecamp/omarchy/issues/6968) |
| 4 | Binds multi-modificateurs signalés comme capricieux en 0.55/0.56 ; le correctif 0.57 annoncé n’a pas été retrouvé dans une release officielle. | Conserver des binds simples pour le chemin critique ; tester les combinaisons sur la version épinglée au lieu de présumer le correctif. | Non confirmé | [releases à contrôler](https://github.com/hyprwm/Hyprland/releases) |
| 22 | La syntaxe des layer-rules a changé autour de 0.53 : bloc `match` avec `namespace`, propriétés booléennes ; ce n’est pas un changement propre à 0.56. | Blur ciblant le namespace pleamar exact avec `hl.layer_rule({ match = { namespace = … }, blur = true })`, selon la version épinglée. | Confirmé | [layer-rules](https://wiki.hypr.land/configuring/core/rules/layer-rules/) |
| 23 | Des cas de fond de blur périmé ont été rapportés ; fréquence et versions concernées ne sont pas établies. | Test visuel sur le pin ; si reproduit, augmenter l’opacité du mode silence et désactiver l’optimisation concernée. | Partiellement confirmé | [discussion #14525](https://github.com/hyprwm/Hyprland/discussions/14525) |
| 24 | Les layer-rules documentées exposent notamment blur, xray, animation et order, mais pas de propriété `opacity` générale. | Opacité 50/80 % gérée dans la scène `.plm`, jamais par le compositeur. | Confirmé | [propriétés layer-rules](https://wiki.hypr.land/configuring/core/rules/layer-rules/) |
| 53 | `hl.dsp.*` décrit une action : dans une fonction il faut la passer à `hl.dispatch()` ; avec `hl.bind()`, l’action est fournie au binding. | Convention absolue dans tout `hyprland.lua` ; test unitaire des dispatchers générés. | Confirmé | [dispatchers](https://wiki.hypr.land/configuring/core/dispatchers/) |
| 54 | Le cas retrouvé venait d’un dispatcher non exécuté, pas d’une preuve que `hyprland.start` serait systématiquement trop tôt. Une race de démarrage reste possible sur une machine donnée. | Corriger d’abord #53 ; n’ajouter signal tardif/retry que si les logs démontrent une race de readiness. | Non confirmé | [discussion #12798](https://github.com/hyprwm/Hyprland/discussions/12798) |
| 55 | Le choix du moniteur principal au démarrage peut être ambigu en multi-écran ; ce n’est pas l’absence absolue de tout moniteur par défaut. | L’île choisit son écran explicitement par nom et mémorise ce choix, jamais « le premier ». | Partiellement confirmé | [cas multi-écran](https://forum.hypr.land/t/how-to-focus-main-monitor-main-workspace-at-startup/2026) · [moniteurs](https://wiki.hypr.land/Configuring/Basics/Monitors/) |
| 56 | Focus fenêtre/workspace désynchronisé en multi-monitor (#6146) | Ne jamais supposer fenêtre focusée = workspace focusé | Confirmé (cas) | [Hyprland #6146](https://github.com/hyprwm/Hyprland/issues/6146) |
| 57 | L’IPC historique `/tmp/hypr` a été remplacé par `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/` ; les outils figés sur l’ancien chemin échouent. | Résolution via `XDG_RUNTIME_DIR` + `HYPRLAND_INSTANCE_SIGNATURE` ; sockets `.socket.sock` et `.socket2.sock`. | Confirmé | [IPC officiel](https://wiki.hypr.land/IPC/) |
| 58 | Race au login : client IPC peut ne jamais s'abonner (Waybar #4279) | `launch` attend un event IPC de test avant de déclarer le démarrage OK | Confirmé (cas) | [Waybar #4279](https://github.com/Alexays/Waybar/issues/4279) |
| 59 | L’IPC peut changer entre builds de développement, mais le renommage du socket « par hash » n’est pas confirmé et contredit le chemin officiel stable par instance. | Pin stable testé ; détecter version et capacités IPC après update ; conserver la résolution officielle par HIS. | Partiellement confirmé | [IPC officiel](https://wiki.hypr.land/IPC/) |
| 60 | Des artefacts XWayland/fullscreen ont été rapportés dans des contextes précis ; rien ne prouve un comportement universel ni son absence sous KDE. | Tests jeux/fullscreen par GPU et compositeur ; documenter le cas reproduit, sans correctif global non sourcé. | Non confirmé (généralisation) | [exemple #2941](https://github.com/hyprwm/Hyprland/issues/2941) |
| 61 | Flicker motion blur/wobble + xray documenté sur 0.56.0 ; un retour indique une correction dans un `-git` ultérieur. | Ne pas activer cette combinaison sur la layer de l’île avec le pin affecté ; retester avant de lever la restriction. | Confirmé (versionnée) | [rapport et suivi](https://forum.hypr.land/t/hyprland-motion-blur-xray-flickering/2066) |
| 62 | Certains moniteurs varient en luminance avec le refresh rate ; VRR=2 était un contournement historique, pas un réglage universel. | VRR auto par défaut ; proposer VRR=2/fullscreen-only seulement si le phénomène est reproduit sur le moniteur. | Confirmé (matériel-dépendant) | [moniteurs](https://wiki.hypr.land/Configuring/Basics/Monitors/) · [ancien FAQ](https://wiki.hyprland.org/0.41.0/FAQ/) |

### 13.2 Quickshell (5, 25–29, 42–52) — pertinents pour le plan B uniquement

> Socle pleamar : ces risques restent la checklist du plan B. Les corrections Quickshell 0.3.2 sont indiquées entrée par entrée.

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 5 | Quickshell utilise des API privées Qt : un paquet construit contre un autre couple Qt/private-headers peut devenir incompatible ou exiger une reconstruction. | `doctor` vérifie versions build/runtime Qt et Quickshell avant update ; reconstruction et rollback de génération si nécessaire. | Confirmé (paquetage) | [cas #932](https://github.com/quickshell-mirror/quickshell/issues/932) · [changelog](https://quickshell.org/changelog/) |
| 25 | Des segfaults ont été rapportés sur des builds précis, notamment `-git` ; « fréquents sur tout quickshell-git » est trop général. | Baseline stable 0.3.2, jamais `-git` pour une release Islansia ; conserver les rapports de crash reproductibles. | Partiellement confirmé | [releases](https://github.com/quickshell-mirror/quickshell/releases) · [changelog](https://quickshell.org/changelog/) |
| 26 | Le nom D-Bus du serveur de notifications est unique : un autre daemon déjà enregistré empêche le second de prendre ce nom. | Doctor + Safe Mode détectent le conflit (dunst/mako/autre shell) avant lancement. | Confirmé | [Notifications Quickshell](https://quickshell.org/docs/types/Quickshell.Services.Notifications/NotificationServer) |
| 27 | Boucle crash-relaunch infinie possible | Superviseur avec backoff : 3 crashs/30 s = abandon + Safe Mode | Prévention (architecture) | Conséquence directe du superviseur ; mitigation conservée |
| 28 | Des crashs `FileView`/watchChanges et des problèmes de watcher ont existé ; le changelog récent annonce des corrections. Les sauvegardes atomiques restent un cas à tester. | Baseline 0.3.2 ; hot-reload avec debounce et gestion supprimer/recréer ; ne pas figer l’ancien bug comme actif. | Obsolète / partiellement corrigé | [changelog](https://quickshell.org/changelog/) |
| 29 | Plusieurs crashs au hotplug, à la création de layers ou au session-lock ont été corrigés dans les versions récentes ; tous les scénarios matériels ne sont pas couverts. | Tester hotplug tôt ; rester à jour en patch releases ; scénarios lock sans moniteur obligatoires. | Partiellement corrigé | [changelog](https://quickshell.org/changelog/) |
| 42 | Crash EGL au unlock en dock multi-écran rapporté dans un contexte précis ; à retester sur la baseline actuelle. | Scénario lock/unlock multi-écran dans les tests ; collecter versions Qt/driver. | Partiellement confirmé | [Quickshell #1087](https://github.com/quickshell-mirror/quickshell/issues/1087) |
| 43 | Sockets IPC fantômes après crash → IPC vers instance morte (end-4 #3630) | `launch` nettoie les sockets orphelines avant démarrage | Confirmé (cas downstream) | [end-4 #3630](https://github.com/end-4/dots-hyprland/issues/3630) |
| 44 | Crash sur event Hyprland inattendu (`openwindow` workspace non tracké) | Tout handler d'event tolère un état inconnu | Confirmé (cas downstream) | [end-4 #3516](https://github.com/end-4/dots-hyprland/issues/3516) |
| 45 | Déchargement d’un `PanelWindow` associé à un crash dans un cas COSMIC précis ; pas une règle pour tous les compositeurs. | Préférer cacher les fenêtres persistantes ; tester destruction/recréation par compositeur avant de généraliser. | Partiellement confirmé | [COSMIC #1590](https://github.com/pop-os/cosmic-comp/issues/1590) |
| 46 | Des crashes de popup liés à `PopupAnchor.item` ont été rapportés et figurent parmi les corrections récentes. | Baseline 0.3.2 + gardes de taille avant ouverture ; ne pas décrire le bug comme nécessairement actif. | Obsolète / corrigé | [changelog](https://quickshell.org/changelog/) |
| 47 | Des ordres d’initialisation toplevel/workspaces ont provoqué des crashes dans des configurations précises. | Ordre d’init strict et état inconnu toléré ; retester sur 0.3.2. | Partiellement confirmé | [Quickshell #1133](https://github.com/quickshell-mirror/quickshell/issues/1133) |
| 48 | Un log SNI `RegisteredStatusNotifierItems NoReply` peut signaler une déconnexion, mais ne prouve pas à lui seul la mort du watcher. | Module tray tolère la déconnexion et se réabonne ; diagnostiquer le propriétaire D-Bus avant de conclure. | Non confirmé (cause) | [cas Caelestia #1053](https://github.com/caelestia-dots/shell/issues/1053) |
| 49 | `QFont::fromString: Invalid description "(empty)"` est un warning de description vide ; ce n’est pas nécessairement un crash. | Fallback de police toujours défini ; corriger la valeur vide plutôt que masquer le log. | Confirmé (warning) | [cas Quickshell #1215](https://github.com/quickshell-mirror/quickshell/issues/1215) |
| 50 | Des cas d’utilisation après destruction/UAF asynchrone existent ; ils ne démontrent pas que tout binding vers un singleton est interdit. | Encapsuler les singletons dans des propriétés stables, annuler les callbacks à destruction ; tester le hot-reload. | Partiellement confirmé | [cas Caelestia #1161](https://github.com/caelestia-dots/shell/issues/1161) |
| 51 | Un crash dans jemalloc a été observé lors d’un hot-reload ; la stack seule ne prouve pas que jemalloc est la cause racine (corruption du heap possible en amont). | Conserver core dump + rapport ; Safe Mode ; ne pas supprimer/remplacer jemalloc comme « correctif » sans preuve. | Partiellement confirmé | [Omarchy #7362](https://github.com/omacom/omarchy/issues/7362) |
| 52 | Les boucles de bindings QML sont un risque de conception et peuvent bloquer l’UI ; ce n’est pas un bug propre à Quickshell. | Bindings en arbre, jamais en cycle ; warnings de binding loop traités en CI. | Prévention (QML) | [Qt QML](https://doc.qt.io/qt-6/qml-qtquick-frameanimation.html) |

### 13.3 MPRIS & lecteur (6, 11–17)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 6 | Quickshell : `position` n’est généralement pas réévalué pendant une lecture linéaire (optimisation documentée) ; `lengthSupported` non réactif est corrigé dans les versions récentes. | Plan B : Timer/FrameAnimation appelant explicitement `positionChanged()` pendant l’observation ; baseline 0.3.2. Socle pleamar : tester son service media séparément. | Partiellement corrigé | [MprisPlayer](https://quickshell.org/docs/types/Quickshell.Services.Mpris/MprisPlayer) · [changelog](https://quickshell.org/changelog/) |
| 11 | Des clients/builds Spotify ont historiquement renvoyé `Position = 0` ; ce n’est pas établi comme propriété permanente de toute version actuelle. | Extrapolation bornée + recalage ; vérifier `CanSeek`/`CanControl` ; désactiver le skip si le client testé ne fournit pas une position fiable. | Partiellement confirmé (historique) | [Waybar #2065](https://github.com/Alexays/Waybar/issues/2065) · [MPRIS](https://specifications.freedesktop.org/mpris/latest/Player_Interface.html) |
| 12 | La spec exige `mpris:trackid` lorsqu’un morceau existe, mais Quickshell documente des players qui l’omettent ou le réutilisent ; `uniqueId` identifie le player, pas le morceau. | Détection par métadonnées normalisées + trackid quand fiable ; ne jamais utiliser `MprisPlayer.uniqueId` comme identifiant de piste. | Confirmé | [spec MPRIS](https://specifications.freedesktop.org/mpris/latest/Player_Interface.html) · [tolérance Quickshell](https://quickshell.org/docs/types/Quickshell.Services.Mpris/MprisPlayer) |
| 13 | Des modules Waybar ont conservé des métadonnées après disparition/arrêt du player dans des bugs précis ; ce n’est pas une loi MPRIS universelle. | Écouter la disparition du nom sur le bus et vider l’état, pas seulement lire `PlaybackStatus`. | Confirmé (cas) | [Waybar #3107](https://github.com/Alexays/Waybar/issues/3107) · [#3879](https://github.com/Alexays/Waybar/issues/3879) |
| 14 | MPRIS ne définit pas de player actif global ; `playerctld` suit celui ayant l’activité la plus récente. | Priorité documentée : dernier player en lecture/actif selon événements ; comportement déterministe en cas d’égalité. | Confirmé | [playerctl/playerctld](https://github.com/altdesktop/playerctl) · [manuel](https://man.archlinux.org/man/extra/playerctl/playerctl.1.en) |
| 15 | Flatpak autorise par défaut `org.mpris.MediaPlayer2.$FLATPAK_ID` et ses sous-noms ; une permission manuelle concerne surtout une application utilisant un autre nom D-Bus. | Doctor compare le nom MPRIS réel à l’ID Flatpak ; guider Flatseal uniquement si le nom non conforme est confirmé. | Partiellement confirmé | [permissions Flatpak](https://docs.flatpak.org/en/latest/sandbox-permissions.html) |
| 16 | playerctl #360 documente des players qui ignorent la durée d’un seek relatif et appliquent environ trois secondes. | Règles de skip : `SetPosition` absolu avec le `TrackId` courant si `CanSeek` ; vérification post-seek, sans retry en boucle. | Confirmé (cas) | [playerctl #360](https://github.com/altdesktop/playerctl/issues/360) · [SetPosition](https://specifications.freedesktop.org/mpris/latest/Player_Interface.html) |
| 17 | Des builds Spotify ont historiquement exposé un volume MPRIS absent ou non inscriptible ; cela dépend du client réel. | Lire `volumeSupported`/`CanControl` ; slider désactivé si non supporté, sinon optimisme borné avec retour d’état. | Partiellement confirmé (historique) | [playerctl #20](https://github.com/altdesktop/playerctl/issues/20) · [MPRIS](https://specifications.freedesktop.org/mpris/latest/Player_Interface.html) |

### 13.4 Audio / PipeWire / CAVA (2, 10, 18–21, 63–72)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 2 | Un arrêt ou une déconnexion PipeWire peut laisser CAVA sans données dans certains cas ; le freeze Plasma associé n’est pas une conséquence universelle. | Heartbeat CAVA dans le pont Rust ; relance bornée ; mode silence si absent ; ne jamais laisser le shell attendre indéfiniment. | Partiellement confirmé | [CAVA #692](https://github.com/karlstav/cava/issues/692) |
| 10 | Wine/Proton peut bégayer avec certains quanta bas selon matériel et graphe ; `pulse.min.quantum` est un réglage contextualisé, pas un fix universel. | Ne rien modifier automatiquement ; doctor mesure et propose un profil par application avec retour arrière. | Partiellement confirmé | [PipeWire — dépannage](https://wiki.archlinux.org/title/PipeWire/Troubleshooting) · [propriétés](https://docs.pipewire.org/page_man_pipewire-props_7.html) |
| 18 | CAVA peut conserver l’ancien sink dans certains changements de périphérique ; le comportement dépend de sa configuration et du session manager. | Le pont Rust suit le default sink et redémarre/reconfigure CAVA seulement sur changement confirmé. | Partiellement confirmé | [CAVA #692](https://github.com/karlstav/cava/issues/692) · [WirePlumber](https://pipewire.pages.freedesktop.org/wireplumber/daemon/configuration/settings.html) |
| 19 | WirePlumber restaure par défaut les propriétés des streams (`node.stream.restore-props = true`) ; la copie exacte de volumes entre toutes les apps d’un même role n’est pas démontrée. | Ne pas désactiver globalement la restauration ; option `node.stream.restore-props = false` seulement après reproduction et avec explication. | Partiellement confirmé | [paramètres WirePlumber](https://pipewire.pages.freedesktop.org/wireplumber/daemon/configuration/settings.html) |
| 20 | Les volumes par app ne sont pas généralement non persistants : WirePlumber restaure leurs propriétés par défaut ; l’identification de certains streams peut toutefois varier. | S’appuyer d’abord sur WirePlumber ; sauvegarde Islansia optionnelle seulement pour les cas où l’identification/restauration échoue. | Obsolète (formulation) | [restauration WirePlumber](https://pipewire.pages.freedesktop.org/wireplumber/daemon/configuration/settings.html) |
| 21 | PipeWire ne se résume pas à un « volume logarithmique » : l’API et les clients exposent notamment des mappings linéaire/cubique selon le chemin utilisé. | Choisir explicitement une courbe `linear` ou `cubic` cohérente avec l’API ; supprimer « log » des libellés techniques. | Partiellement confirmé | [configuration client PipeWire](https://docs.pipewire.org/devel/page_man_pipewire-client_conf_5.html) · [propriétés](https://docs.pipewire.org/page_man_pipewire-props_7.html) |
| 63 | Sans limite explicite, `wpctl set-volume` peut dépasser 100 % et provoquer de la distorsion numérique. | Mixeur : limite 1.0 par défaut (`-l 1.0` si wpctl est utilisé) ; boost 1.5 uniquement sur action explicite. | Confirmé | [wpctl](https://man.archlinux.org/man/wpctl.1.en) |
| 64 | Un parsing `pw-dump`/jq peut sélectionner le mauvais objet si les hypothèses sur les nodes sont fausses ; c’est un risque d’implémentation, pas un bug PipeWire recensé. | Source de vérité = événements/properties PipeWire-WirePlumber et default metadata, pas de parsing texte ad hoc. | Prévention (conception) | [propriétés PipeWire](https://docs.pipewire.org/page_man_pipewire-props_7.html) · [WirePlumber](https://pipewire.pages.freedesktop.org/wireplumber/daemon/configuration/settings.html) |
| 65 | Un scheduler agressif a déjà provoqué des underruns PipeWire dans une configuration documentée ; la priorité fifo 49 n’est pas une panne universelle. | Ne jamais RT-prioriser PipeWire automatiquement via ananicy-cpp/sched-ext ; profils Performance soumis à test audio. | Confirmé (cas) | [system76-scheduler #114](https://github.com/pop-os/system76-scheduler/issues/114) |
| 66 | Aucune source fiable ne confirme qu’un volume supérieur à 80 % puisse crasher PipeWire « sur certaines configs » dans la forme annoncée. | Ne pas utiliser ce risque pour justifier le cap ; conserver 100 % par défaut uniquement pour éviter la distorsion (#63). | Non confirmé | Recherche effectuée ; source précise absente |
| 67 | Des pertes audio après suspend ont été rapportées selon driver/matériel ; un processus en état D ne se répare pas proprement par un simple restart automatique. | Après réveil : resync MPRIS/paroles et diagnostic audio ; restart PipeWire/WirePlumber seulement avec confirmation si le service est réellement en échec. | Partiellement confirmé | [mpv #9992](https://github.com/mpv-player/mpv/issues/9992) · [cas Arch](https://bbs.archlinux.org/viewtopic.php?id=274296) |
| 68 | La non-redétection d’un casque après suspend dépend du driver, du device et du profil ; ce n’est pas systématique. | Doctor audio après réveil si le device manque ; ne pas réinitialiser le graphe sans symptôme. | Partiellement confirmé | [mpv #11065](https://github.com/mpv-player/mpv/issues/11065) · [dépannage](https://wiki.archlinux.org/title/PipeWire/Troubleshooting) |
| 69 | Des crackles Bluetooth en charge/jeu sont documentés, mais le couple SBC-XQ → AAC comme fix universel n’est pas confirmé et dépend des codecs du casque. | Tester les codecs supportés par device ; proposition WirePlumber réversible, jamais de forçage AAC automatique. | Partiellement confirmé | [dépannage PipeWire](https://wiki.archlinux.org/title/PipeWire/Troubleshooting) |
| 70 | EasyEffects/JamesDSP ajoutent des nodes d’effets au graphe ; « polluent » ne doit pas conduire à masquer de vraies apps. | Mixeur filtre par classes/propriétés des nodes et regroupe les effets séparément des applications sources. | Confirmé (graphe) | [EasyEffects](https://github.com/wwmm/easyeffects) · [nodes PipeWire](https://docs.pipewire.org/page_man_pipewire-props_7.html) |
| 71 | Un quantum trop bas pour la charge/le matériel peut provoquer xruns et crackles ; ils ne sont pas garantis à une valeur donnée. | Islansia ne touche jamais le quantum global ; tests avec `pw-top` avant tout profil utilisateur. | Confirmé (conditionnel) | [dépannage PipeWire](https://wiki.archlinux.org/title/PipeWire/Troubleshooting) |
| 72 | `pipewire-media-session` est l’ancien session manager, remplacé par WirePlumber ; faire tourner deux session managers peut créer des conflits selon les paquets/services. | Doctor vérifie qu’un seul session manager audio est actif ; ne pas supprimer un paquet sans vérifier les dépendances. | Confirmé (historique) | [annonce Void](https://voidlinux.org/news/2023/05/audio-breakage.html) · [WirePlumber releases](https://pipewire.pages.freedesktop.org/wireplumber/resources/releases.html) |

### 13.5 Qt6 / QML / rendu (7, 33, 73–77) — plan B uniquement (app Paramètres = Rust/iced)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 7 | Les animations dépendent de l’avancement des frames, mais « les springs ralentissent sous charge CPU » n’est pas confirmé comme loi technique de `SpringAnimation`. | Cap de vélocité avec `maxVelocity` si nécessaire ; profiler ; option « réduire les animations » ; ne pas promettre 60 fps sous saturation. | Non confirmé (généralisation) | [SpringAnimation](https://doc.qt.io/qt-6/qml-qtquick-springanimation.html) |
| 33 | Le fractional scaling peut produire du texte ou des alignements imparfaits selon Qt, plateforme et géométrie ; pas un bug universel de tout centrage. | Snapping pixel sur la bulle quand pertinent ; tests à 1,25/1,5/1,75. | Partiellement confirmé | [Qt/Wayland](https://wiki.archlinux.org/title/Qt) |
| 73 | Une MAJ partielle ou des plugins Qt incompatibles peuvent provoquer `Ignoring QPA plugin` et empêcher le démarrage. | Doctor = cohérence versions Qt/plugins ; jamais de MAJ partielle Arch. | Confirmé (paquetage) | [Arch — Qt](https://wiki.archlinux.org/title/Qt) · [maintenance Arch](https://wiki.archlinux.org/title/System_maintenance#Partial_upgrades_are_unsupported) |
| 74 | Un remplacement incorrect de bibliothèques chargées peut crasher ; une mise à jour atomique laisse souvent l’ancien inode au processus, mais les chargements ultérieurs/ABI mixtes restent risqués. | Redémarrer le shell après toute MAJ Qt : précaution simple et sûre, sans affirmer qu’un crash différé est systématique. | Partiellement confirmé | [bibliothèques partagées](https://www.debian.org/doc/debian-policy/ch-sharedlibs.html) |
| 75 | `qt6ct` n’est pas intrinsèquement incompatible avec QML ; seuls certains thèmes/plugins ou variables d’environnement incohérents causent un problème. | Doctor signale seulement une erreur reproduite et la configuration de platformtheme concernée. | Non confirmé (généralisation) | [Qt et qt6ct](https://wiki.archlinux.org/title/Qt) |
| 77 | Un mismatch HarfBuzz/fontconfig après MAJ n’a pas été confirmé dans la forme originale ; des stacks partiellement mises à jour restent risquées. | Restart shell après MAJ fontes ; vérifier cohérence des paquets avant d’accuser une bibliothèque précise. | Non confirmé | [maintenance Arch](https://wiki.archlinux.org/title/System_maintenance#Partial_upgrades_are_unsupported) |

### 13.6 Fontes / emoji / IME (36, 78–82)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 36 | Sans couverture de fontes et shaping adaptés, les paroles CJK/RTL/emoji peuvent produire tofu ou une segmentation incorrecte. | Noto Sans CJK + Noto Color Emoji et fallback explicite ; tests CJK, RTL,ZWJ et variation selectors. | Prévention confirmée | [emoji Qt 6.9](https://www.qt.io/blog/emoji-in-qt-6.9) |
| 78 | Des tofu emoji ont été observés selon fontconfig/version Qt ; Qt 6.9 a amélioré segmentation et CBDT/COLRv0/COLRv1, donc l’ancien contournement n’est pas universel. | Fallback déclaré pour l’île ; doctor conditionné à la version Qt/fontconfig et au cas effectivement reproduit. | Partiellement confirmé | [Qt 6.9](https://www.qt.io/blog/emoji-in-qt-6.9) · [cas Fedora](https://discussion.fedoraproject.org/t/qt-based-apps-use-low-quality-black-and-white-emoji/81017) |
| 79 | Le cas antialias/Noto CBDT/emoji invisibles est documenté notamment dans un contexte Firefox/fontconfig ; il ne faut pas l’ériger en règle Qt universelle. | Doctor fontes seulement si reproduit ; tester `useEmbeddedBitmaps` et les alternatives CBDT/COLR selon stack. | Partiellement confirmé (contexte) | [Red Hat #1954359](https://bugzilla.redhat.com/show_bug.cgi?id=1954359) · [cas NixOS](https://discourse.nixos.org/t/firefox-doesnt-render-noto-color-emojis/51202) |
| 80 | Les glyphes privés d’une Nerd Font ne sont pas résolus si la police n’est ni installée ni dans le fallback. | Police d’icônes externalisée en config ; vérifier la couverture des glyphes dans doctor. | Prévention (fontes) | [fontconfig](https://www.freedesktop.org/wiki/Software/fontconfig/) |
| 81 | Fcitx 5 sous Wayland dépend de la matrice Qt × compositeur × protocoles : les modules IM ne sont pas toujours requis ; les anciennes variantes text-input Qt<6.7 étaient surtout supportées par KWin. | Doctor détecte Qt/compositeur/protocoles ; appliquer `QT_IM_MODULES="wayland;fcitx"` seulement dans la combinaison documentée, jamais une variable globale unique. | Partiellement confirmé | [guide Fcitx 5](https://fcitx-im.org/wiki/Using_Fcitx_5_on_Wayland) · [Arch Fcitx5](https://wiki.archlinux.org/title/Fcitx5) |
| 82 | Le popup IME dépend de text-input/input-method : KWin supporte text-input v2/v3 et lance Fcitx via le clavier virtuel ; GNOME ne supporte pas le protocole input-method requis par le popup natif et utilise Kimpanel. La formulation « hors GNOME/KWin » était donc fausse. | Matrice par compositeur ; sous Plasma, laisser KWin lancer Fcitx ; sous GNOME, Kimpanel ; ailleurs tester le frontend Wayland avant d’accepter la limite. | Confirmé (corrigé) | [Fcitx/Wayland](https://fcitx-im.org/wiki/Using_Fcitx_5_on_Wayland) · [KWin/Fcitx](https://www.csslayer.info/wordpress/linux/use-plasma-5-24-to-type-in-alacritty-or-any-other-text-input-v3-client-with-fcitx-5-on-wayland/) |

### 13.7 Presse-papier / Super+B (83–86)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 83 | Sans data-control, wl-clipboard peut créer une petite surface transparente pour recevoir le focus ; des flashs ou blocages ont été rapportés. | Rapport via API native/data-control ; fallback wl-copy avec timeout et sans surface persistante. | Confirmé (cas) | [manuel wl-clipboard](https://man.archlinux.org/man/wl-clipboard.1.en) · [issue #149](https://github.com/bugaevc/wl-clipboard/issues/149) |
| 84 | Le presse-papiers Wayland appartient à la source : son contenu peut disparaître quand elle ferme, sauf persistence par un client data-control. | wl-clip-persist recommandé si `ext-data-control-v1` ou `wlr-data-control-unstable-v1` est disponible ; fallback documenté sinon. | Confirmé | [wl-clip-persist](https://github.com/Linus789/wl-clip-persist) · [Hyprland clipboard](https://wiki.hypr.land/Useful-Utilities/Clipboard-Managers/) |
| 85 | Un `wl-paste` peut rester en attente dans certains états de presse-papiers vide, notamment dans un cas KDE documenté. | Jamais de wl-paste bloquant dans les scripts : timeout, sélection du MIME et état vide géré. | Partiellement confirmé | [KDE #500927](https://bugs.kde.org/show_bug.cgi?id=500927) · [wl-clipboard](https://man.archlinux.org/man/wl-clipboard.1.en) |
| 86 | KDE #500927 décrit un historique réduit dans un environnement précis, avec notamment des paquets `-git` mélangés ; ce n’est pas une limitation universelle de Klipper. | Pas de dépendance obligatoire à Klipper ; ne pas contourner un bug KDE supposé sans vérifier versions et mélange de paquets. | Partiellement confirmé (contexte) | [KDE #500927](https://bugs.kde.org/show_bug.cgi?id=500927) · [#466041](https://bugs.kde.org/show_bug.cgi?id=466041) |

### 13.8 KDE Plasma — restauration (30, 87–92)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 30 | KDE 519046 documente un crash d’applet notifications dans une version/contexte précis ; il ne suffit pas à conclure que toutes les notifications Plasma 6.6 sont défaillantes. | L’île garde son NotificationServer propre ; restaurer l’applet KDE au stop ; suivre le statut du bug. | Confirmé (cas) | [KDE #519046](https://bugs.kde.org/show_bug.cgi?id=519046) |
| 87 | Des panneaux autohide peuvent ne plus réapparaître après des changements Screen Edges dans des cas Plasma 6 rapportés. | Sauvegarder puis restaurer l’état exact du panneau, y compris autohide ; ne jamais forcer systématiquement `none`. | Confirmé (cas) | [discussion KDE](https://discuss.kde.org/t/plasma-6-panel-unhide-not-reliable/14843) · [scripting](https://develop.kde.org/docs/plasma/scripting/) |
| 88 | Des panneaux qui disparaissent ou changent après veille/reboot ont été rapportés ; `evaluateScript` n’est pas une réparation magique. | Restaurer géométrie, visibilité et configuration depuis le snapshot, puis vérifier l’état ; refresh seulement si nécessaire. | Partiellement confirmé | [KDE #356727](https://bugs.kde.org/show_bug.cgi?id=356727) · [cas veille](https://discuss.kde.org/t/panel-disappears-when-the-monitor-wakes-up-from-sleep-off-state/25298) |
| 89 | Le flicker autohide KDE 376065 est un cas historique ; la cause « arrondi d’animation » n’est pas confirmée. | Conserver et restaurer le mode initial ; si le bug est présent, proposer de désactiver autohide avec accord, sans modifier le défaut utilisateur. | Partiellement confirmé (historique) | [KDE #376065](https://bugs.kde.org/show_bug.cgi?id=376065) |
| 90 | KDE 351175 documente une limitation autohide multi-écran ancienne/contextuelle, à retester sur la cible Plasma actuelle. | Tester chaque bord et chaque écran ; documenter le layout affecté, sans interdire autohide partout. | Partiellement confirmé (historique) | [KDE #351175](https://bugs.kde.org/show_bug.cgi?id=351175) |
| 91 | Une différence précise de `panels()` entre Plasma 5 et 6 n’a pas été confirmée dans la forme originale ; l’API et les objets disponibles doivent être détectés. | Wrapper par capacités et introspection, version Plasma utilisée seulement comme information complémentaire. | Non confirmé | [Desktop Scripting](https://develop.kde.org/docs/plasma/scripting/) · [KWin API](https://develop.kde.org/docs/plasma/kwin/api/) |
| 92 | Doublon de #30 : régressions notifications liées à des rapports précis, pas justification d’ignorer toutes les corrections KDE ultérieures. | NotificationServer propre ; suivre #30 et tester la restauration de l’applet KDE. | Partiellement confirmé (doublon) | [KDE #519046](https://bugs.kde.org/show_bug.cgi?id=519046) |

### 13.9 KDE Connect (31–32)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 31 | Sous Wayland, remote input dépend des protocoles/portails et du consentement ; le clipboard KDE Connect dépend aussi de data-control et de l’environnement. « Clipboard cassé » est trop absolu. | Détecter séparément remote input et clipboard ; n’afficher que les fonctions réellement disponibles, avec diagnostic du portail/protocole. | Partiellement confirmé | [kde-fake-input](https://wayland.app/protocols/kde-fake-input) · [KDE Connect](https://userbase.kde.org/KDEConnect) |
| 32 | KDE Connect utilise la plage TCP/UDP 1714–1764 ; un pare-feu bloquant peut empêcher découverte ou transferts, parfois sans explication visible. | Check firewall dans doctor et test de pairage ; ne pas ouvrir les ports automatiquement. | Confirmé | [KDE Connect](https://userbase.kde.org/KDEConnect) |

### 13.10 NVIDIA (93–96)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 93 | Le flicker XWayland historique est lié à l’absence d’explicit sync ; le trio driver ≥555, Xwayland ≥24.1 et wayland-protocols ≥1.34 apporte la base nécessaire, sans garantir tous les cas. | Doctor vérifie versions et support linux-drm-syncobj ; test visuel XWayland avant de conclure. | Confirmé (avec réserve) | [Hyprland/NVIDIA](https://wiki.hypr.land/Nvidia/) · [explicit sync](https://zamundaaa.github.io/wayland/2024/04/05/explicit-sync.html) |
| 94 | Des flickers Electron/Obsidian sont documentés sur NVIDIA ; Electron 35/Chromium 134 ajoute `WaylandLinuxDrmSyncobj`, à activer manuellement selon le wiki Hyprland. Cela ne concerne pas automatiquement Qt natif. | Proposer le feature flag seulement aux applications Electron concernées ; test par app, aucun flag global aveugle. | Confirmé (applications) | [Hyprland/NVIDIA](https://wiki.hypr.land/Nvidia/) · [cas NVIDIA](https://forums.developer.nvidia.com/t/opengl-xwayland-insane-flickering/283087) |
| 95 | Certaines variables NVIDIA legacy sont obsolètes ou contre-productives ; `WLR_NO_HARDWARE_CURSORS` est déprécié au profit de `cursor:no_hardware_cursors` selon la configuration Hyprland. | Installateur ne pose pas les variables legacy ; doctor propose uniquement les options encore documentées pour la version détectée. | Confirmé | [NVIDIA actuel](https://wiki.hypr.land/Nvidia/) · [ancienne référence](https://wiki.hyprland.org/0.48.0/Nvidia/) |
| 96 | « Drivers <535 : sync impropre » est trop vague ; les capacités dépendent du driver, d’Xwayland, des protocoles et du compositeur, pas d’un seul seuil. | Doctor détecte les capacités et ne garantit jamais 60 fps ; afficher la combinaison réellement testée. | Non confirmé (seuil) | [explicit sync](https://zamundaaa.github.io/wayland/2024/04/05/explicit-sync.html) · [NVIDIA](https://wiki.hypr.land/Nvidia/) |

### 13.11 Système / installateur (8, 38–41, 97–105)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 8 | L’ordre de sortie des outputs peut changer après hotplug/veille ; les index ne sont donc pas des identifiants stables. | Mapping zones↔surfaces par nom/identifiant d’écran et re-resolution après hotplug, jamais par index. | Prévention confirmée | [KWin outputs](https://develop.kde.org/docs/plasma/kwin/api/) · [Hyprland moniteurs](https://wiki.hypr.land/Configuring/Basics/Monitors/) |
| 38 | Les paquets `-git` ne suivent pas la même logique de version que les paquets binaires ; `checkupdates` et les helpers AUR peuvent exiger des bases synchronisées et produire des compteurs différents. | Compteur AUR traite les `-git` à part, avec helper configurable et bases cohérentes ; pas de `pacman -Sy` isolé. | Partiellement confirmé | [checkupdates](https://man.archlinux.org/man/checkupdates.8.en) · [AUR](https://wiki.archlinux.org/title/Arch_User_Repository) |
| 39 | AppImage ne définit pas un mécanisme universel de mise à jour ; les requêtes Flatpak peuvent être lentes selon dépôts/réseau. | Compteur asynchrone avec timeout ; AppImage = « non vérifiable » sauf metadata de mise à jour réellement fournie. | Prévention confirmée | [AppImage](https://docs.appimage.org/packaging-guide/optional/updates.html) · [Flatpak](https://docs.flatpak.org/en/latest/) |
| 40 | Des paquets AUR malveillants ont été publiés ; l’AUR est une source communautaire dont le PKGBUILD doit être inspecté. | Jamais d’install auto AUR/plugins/mods sans confirmation, affichage de la source et du diff ; signatures/hashes quand disponibles. | Confirmé | [AUR — règles et prudence](https://wiki.archlinux.org/title/Arch_User_Repository) · [exemple 2025](https://www.bleepingcomputer.com/news/security/malicious-arch-linux-aur-packages-found-installing-chaos-rat-malware/) |
| 41 | Une extrapolation MPRIS fondée sur l’horloge doit être invalidée après suspend/reprise, sinon elle peut avancer de toute la durée de veille. | Resync forcé au signal de réveil système et sur événement `Seeked`/changement de position non linéaire. | Prévention (logique) | [MPRIS Position/Seeked](https://specifications.freedesktop.org/mpris/latest/Player_Interface.html) |
| 97 | Un OOM killer peut sélectionner le shell comme tout autre processus utilisateur ; une protection trop forte peut seulement déplacer le problème. | `OOMScoreAdjust` protecteur modéré sur Islansia/watchdog, plafonds mémoire et surveillance ; ne jamais rendre le système insensible à une vraie fuite. | Prévention confirmée | [systemd OOMScoreAdjust](https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html#OOMScoreAdjust=) · [earlyoom](https://github.com/rfjakob/earlyoom) |
| 98 | Les mises à niveau partielles ne sont pas supportées par Arch : synchroniser les bases sans mettre à niveau peut produire des bibliothèques incompatibles. | Jamais `pacman -Sy` sans `-u` dans le script ; utiliser `pacman -Syu` selon le flux prévu. | Confirmé | [Arch — partial upgrades](https://wiki.archlinux.org/title/System_maintenance#Partial_upgrades_are_unsupported) |
| 99 | Une ancienne FAQ Hyprland signalait paru pour certaines mises à jour `-git` ; cela ne justifie plus une recommandation universelle de yay. | Helper AUR configurable ; tester la résolution `-git` du helper choisi au lieu d’imposer yay. | Obsolète / contextuel | [ancienne FAQ](https://wiki.hyprland.org/0.41.0/FAQ/) · [AUR helpers](https://wiki.archlinux.org/title/AUR_helpers) |
| 100 | Un module DKMS peut manquer pour le noyau nouvellement installé si sa reconstruction échoue ; la simple présence du paquet ne suffit pas. | `update` vérifie `dkms status`, les modules du noyau cible et le résultat des hooks avant de proposer le reboot. | Prévention confirmée | [Arch DKMS](https://wiki.archlinux.org/title/Dynamic_Kernel_Module_Support) |
| 101 | Entrée sans description de bug dans le document original ; seule la stratégie de secours était fournie. | Stratégie de secours : fallback N1 (marea figée si aucune configuration préexistante, sinon restauration config/panneaux) → générations atomiques → snapshots BTRFS/snapper (restauration **manuelle par l'utilisateur**, documentée dans RESTORE.md — jamais automatisée) | Non décrit | Constat documentaire |
| 102 | Un conflit de nom D-Bus ne concerne que des clients partageant le même bus ; deux sessions TTY ont souvent des bus distincts, donc la désactivation systématique est trop large. | Tenter l’enregistrement et détecter un propriétaire existant sur le même bus ; ne se désactiver qu’en conflit réel. | Partiellement confirmé | [D-Bus names](https://dbus.freedesktop.org/doc/dbus-specification.html#message-protocol-names) |
| 103 | Les médias/paroles peuvent divulguer de l’information si la scène de lock les affiche ; ext-session-lock protège l’affichage mais ne choisit pas quelles données Islansia montre. | Masquage forcé des médias/paroles sur session-lock ; lock natif `kind: lock` pleamar ou `WlSessionLock` en plan B ; waylock seulement en fallback. | Prévention confirmée | [ext-session-lock](https://wayland.app/protocols/ext-session-lock-v1) · [pleamar](https://github.com/k4ditano/pleamar) |
| 104 | À refresh rate élevé, des publications/callbacks à chaque frame peuvent multiplier la charge CPU si le Color Engine suit aveuglément l’écran. | Color Engine publie à 60 Hz max même sur 240 Hz ; le renderer reste libre d’interpoler sans recalculer les tokens. | Prévention (performance) | Règle d’architecture ; mesure Islansia requise |
| 105 | Des caches de paroles/covers sans quota peuvent croître indéfiniment ; ce n’est pas un bug externe mais une exigence de conception. | LRU avec quota global de 500 Mo, TTL des échecs réseau et purge mesurée. | Prévention (conception) | Règle d’architecture ; seuil produit à valider |

### 13.12 Blur & couleurs (3)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 3 | La teinte du blur dépend du contenu réellement derrière la surface ; les cas de différence entre workspaces restent à reproduire sur le pin. | Test visuel avec plusieurs fonds ; fallback = opacité silence plus haute, sans prétendre à une teinte identique sur tous les compositeurs. | Partiellement confirmé | [layer-rules](https://wiki.hypr.land/configuring/core/rules/layer-rules/) |

### 13.13 Paroles & réseau (34–37)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 34 | LRCLIB documente les limites de débit et les réponses 429 avec `Retry-After` ; l’API peut évoluer, mais « beta + breaking changes » doit être suivi par version plutôt que supposé. | Cache + User-Agent identifiant, quotas, respect de 429/`Retry-After`, TTL des échecs et repli gracieux. | Confirmé (rate limit) | [LRCLIB](https://lrclib.net/docs) |
| 35 | Les métadonnées peuvent sélectionner un remix/live/radio edit différent ; aucune tolérance de durée ne garantit la bonne version. | Score artiste/titre/album/durée, tolérance ±3 s comme indice seulement + bouton « mauvaises paroles ». | Prévention confirmée | [recherche LRCLIB](https://lrclib.net/docs) |
| 37 | Hors ligne, LRCLIB et les covers distantes sont indisponibles ; les requêtes doivent échouer sans bloquer le lecteur. | Mode dégradé élégant (titre + cache), pas de cadres vides ; timeouts et cache des échecs avec TTL. | Prévention confirmée | [LRCLIB](https://lrclib.net/docs) |

### 13.14 pleamar / wgpu / Luau (106–112) — socle actuel

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 106 | Les limitations pleamar ont évolué : `kind: lock` utilise désormais ext-session-lock et `thumbnails` fournit des fenêtres via ext-image-copy-capture ; restent notamment IME, écran entier live dans la scène et copies de listes dynamiques de type Loader. | Lock natif pleamar ; miniatures natives avec fallback icône selon capacités ; IME = limite acceptée ; pas de pont Rust pour session-lock/thumbnails par défaut. | Obsolète / partiellement corrigé | [ce qui manque](https://github.com/k4ditano/pleamar/blob/main/docs/07-whats-missing.md) · [limitations](https://github.com/k4ditano/pleamar/blob/main/docs/08-limitations.md) |
| 107 | wgpu #6320 documente un échec de création de surface Vulkan/Wayland dans un contexte donné ; à retester avec le runtime et les drivers actuels. | Doctor teste le premier frame sur GPU réel ; backend alternatif si effectivement supporté par le binaire pleamar ; roue de secours si échec. | Partiellement confirmé (cas) | [wgpu #6320](https://github.com/gfx-rs/wgpu/issues/6320) |
| 108 | wgpu #5505 documente un problème `EGL BadDisplay`/display dans un contexte donné ; ce n’est pas une panne de tous les couples Wayland/EGL. | Doctor détecte driver/backend et capture les logs ; variable de backend seulement si exposée par la version pleamar épinglée. | Partiellement confirmé (cas) | [wgpu #5505](https://github.com/gfx-rs/wgpu/issues/5505) |
| 109 | Luau seul ne constitue pas un budget CPU/RAM. pleamar interrompt un handler après deux secondes, mais un plugin qui se bloque en permanence peut recommencer et consommer un cœur par intermittence ; les permissions restent grossières. | Réutiliser le timeout natif, désactiver après échecs répétés et surveiller la mémoire du processus ; budgets par VM à demander/valider amont avant de les promettre. | Confirmé (corrigé) | [limitations plugins](https://github.com/k4ditano/pleamar/blob/main/docs/08-limitations.md) · [Luau sandbox](https://luau.org/sandbox) |
| 110 | Un plugin pleamar possède VM/frontière et thread/mailbox propres : sa boucle ne doit pas geler le renderer, mais elle peut consommer du CPU et la logique principale peut aussi contenir des boucles. | Appels async sans attente du renderer ; désactivation après timeouts répétés ; CI et watchdog mesurent aussi la logique Luau Islansia. | Partiellement confirmé | [threads et plugins](https://github.com/k4ditano/pleamar) · [limitations](https://github.com/k4ditano/pleamar/blob/main/docs/08-limitations.md) |
| 111 | Projet jeune et API mouvante : risque de maintenance, pas bug logiciel. Copier seulement le binaire ne fige pas ses bibliothèques partagées. | Épingler version/commit et ensemble runtime testé ; générations atomiques, tests de linkage et de premier frame avant bascule ; roue de secours séparée. | Prévention (maintenance) | [projet et releases](https://github.com/k4ditano/pleamar) · [bibliothèques partagées](https://www.debian.org/doc/debian-policy/ch-sharedlibs.html) |
| 112 | La validation du langage et le LSP réduisent les erreurs de scène, mais ne prouvent ni la logique Luau, ni les permissions, ni le rendu sur chaque GPU. | Fallback-on-error conservé ; CI valide `.plm`/`.luau`, tests visuels et runtime avant release. | Prévention (validation) | [langage et LSP](https://github.com/k4ditano/pleamar) |

### 13.15 Dépendances externes optionnelles (113–126)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 113 | hypredging publie une matrice explicite : Hyprland 0.57.0 commit `0aa6745f` avec v0.7.0 ; 0.56.2 commit `efb50993` avec v0.6.4 legacy. Le pin Islansia `23118f9` ne correspond pas au couple legacy annoncé. | Optionnel ; choisir un couple version/commit/plugin exactement supporté, ou ne pas l’installer ; doctor refuse toute combinaison inconnue. | Confirmé | [matrice hypredging](https://github.com/mscharstrom/hypredging) |
| 114 | skwd-wall fournit des bridges Matugen/Wallust/Pywal/Caelestia/end-4 ; les laisser actifs créerait deux autorités de couleurs. | Bridges skwd-wall désactivés à l’installation ; doctor vérifie qu’aucun bridge concurrent n’est actif. | Confirmé | [skwd-wall](https://github.com/liixini/skwd-wall) |
| 115 | skwd-wall v2 est en bêta ; la compatibilité Wallpaper Engine reste WIP et GNOME/Cinnamon ne sont pas supportés actuellement. | Documenté ; fallback scènes → vidéo si une scène WPE échoue ; n’afficher la fonction que sur les cibles supportées. | Confirmé | [support et limites skwd-wall](https://github.com/liixini/skwd-wall) |
| 116 | Le document original attribue tacit une licence GPL-3.0 ; la règle de non-copie est prudente, mais dépôt et licence doivent être revérifiés avant toute réutilisation. | Référence/lecture uniquement ; vérifier licence et notices de chaque source avant copie, sans déduire une incompatibilité absolue d’une simple lecture. | Partiellement confirmé | [dépôt à contrôler](https://github.com/ciscobugger/tacit) |
| 117 | confined-floats documente les offsets positifs vers l’intérieur et négatifs autorisant le dépassement ; l’interférence exacte avec hypredging est une déduction d’intégration à tester. | Sur les bords où hypredging est actif : offset ≤ 0 ; test de drag réel et doctor de cohérence des deux règles. | Partiellement confirmé | [offsets confined-floats](https://github.com/mennemann/hyprland-confined-floats) · [hypredging](https://github.com/mscharstrom/hypredging) |
| 118 | Charger deux plugins C++ augmente la surface d’ABI et toute faute native peut affecter le compositeur ; ce n’est pas un crash observé systématique de ce couple. | Optionnels uniquement ; matrice version/commit et CI ; désactivation avant le lancement si la combinaison est inconnue. | Prévention confirmée | [hypredging](https://github.com/mscharstrom/hypredging) · [confined-floats](https://github.com/mennemann/hyprland-confined-floats) |
| 119 | Le cas COPR/NEVR inchangé/F44/Qt 6.11 est affirmé dans le document original, mais sa source primaire n’a pas été retrouvée ; il ne doit pas être présenté comme fait vérifié. | Reconstruire contre la Qt cible, vérifier buildtime/linkage et premier frame ; greeter indépendant du shell ; rollback de génération. Conserver le cas comme « à sourcer ». | Non confirmé | Source primaire du cas précis manquante ; [règle ABI générale](https://www.debian.org/doc/debian-policy/ch-sharedlibs.html) |
| 120 | La disponibilité Hyprland/Qt sur Fedora et l’état des COPR changent avec les versions ; le conflit F43 et la recommandation COPR ne doivent pas être figés comme vérités permanentes. | Doctor détecte la source du paquet, les versions Qt et le linkage ; n’utiliser un COPR qu’après vérification au moment de l’installation, avec chemin de secours hors greeter. | Partiellement confirmé (à dater) | [paquets Fedora à contrôler](https://packages.fedoraproject.org/) · [COPR](https://copr.fedorainfracloud.org/) |
| 121 | skwd-wall #95 : crash Quickshell à l’ouverture sur NixOS ; le rapport soupçonne l’environnement/wrapper skwd et indique que `shell.qml` direct fonctionne. | skwd-wall toujours en processus séparé ; plan B : tester le wrapper et le couple Qt, sans accuser Quickshell seul. | Confirmé (cas) | [skwd-wall #95](https://github.com/liixini/skwd-wall/issues/95) |
| 122 | skwd-wall #103 documente linux-wallpaperengine sur la mauvaise layer au-dessus de Waybar ; #75 décrit surtout l’état de développement KDE/multi-écran, pas une preuve de détection d’écrans toujours fautive. | Layers testées avec la barre ; mapping écrans par nom ; KDE bridge suivi selon maturité, sans généraliser #75. | Partiellement confirmé | [layer #103](https://github.com/liixini/skwd-wall/issues/103) · [KDE #75](https://github.com/liixini/skwd-wall/issues/75) |
| 123 | Les plugins hyprpm doivent être reconstruits contre les headers/API du Hyprland cible ; les permissions Lua et paquets de développement dépendent de la version/distribution. | Recompilation contrôlée à chaque update ; permission `hl.permission` seulement selon la syntaxe de la version ; doctor vérifie headers et succès du build. | Partiellement confirmé | [hypredging/install](https://github.com/mscharstrom/hypredging) · [Hyprland releases](https://github.com/hyprwm/Hyprland/releases) |
| 124 | Les bugs iced cités (« centrage », « dlopen libwayland ») n’ont pas de numéro d’issue ni de version dans le document original ; ils restent à sourcer. | App Paramètres testée sur Hyprland + KWin ; consigner versions iced/winit et rapports reproductibles avant toute mitigation spécifique. | Non confirmé | Source primaire précise manquante |
| 125 | Heroic #5123 documente un cas de rendu logiciel lié à des runtimes Flatpak non actualisés ; Cartridges est disponible en Flatpak mais pas limité à ce format. | Proposer `flatpak update` dans le flux global avec confirmation ; doctor vérifie runtimes GL et renderer réel, sans mise à jour forcée. | Confirmé (cas) | [Heroic #5123](https://github.com/Heroic-Games-Launcher/HeroicGamesLauncher/issues/5123) · [Cartridges](https://github.com/kra-mo/cartridges) |
| 126 | NyarchAssistant #110 documente un crash Flatpak ; l’AUR a aussi enregistré un téléchargement 404 puis un correctif annoncé. Cela ne prouve pas que toute installation AUR reste cassée. | Widget en processus séparé ; tester Flatpak/AUR au moment de l’installation ; absent = widget grisé avec explication. | Confirmé (historique) | [NyarchAssistant #110](https://github.com/NyarchLinux/NyarchAssistant/issues/110) · [suivi AUR](https://aur.archlinux.org/packages/nyarchassistant-git) |

### 13.16 Entrées absentes et ajouts de la vérification (9, 76, 127–135)

| # | Bug / risque vérifié | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 9 | Entrée absente du document original ; aucun bug ne peut lui être attribué rétroactivement. | Aucune mitigation spécifique à inventer. | Absent | Constat documentaire |
| 76 | Entrée absente du document original ; aucun bug ne peut lui être attribué rétroactivement. | Aucune mitigation spécifique à inventer. | Absent | Constat documentaire |
| 127 | pleamar : pas de `Loader`/`LazyLoader` natif ; les éléments sont expandus au chargement de la scène. | « Widget désactivé = code jamais chargé » signifie non instancié lors de la composition/génération ; lazy-loading natif non promis. | Confirmé | [parity/Loader](https://github.com/k4ditano/pleamar/blob/main/docs/07-whats-missing.md) |
| 128 | pleamar : le service de fichiers structurés lit nativement JSON, pas TOML ni INI. | Les thèmes/manifests TOML sont parsés par le service/app Rust puis exposés en JSON/API à la scène. | Confirmé | [limitations fichiers](https://github.com/k4ditano/pleamar/blob/main/docs/08-limitations.md) |
| 129 | pleamar : le hot reload vérifie les timestamps quatre fois par seconde ; le présenter comme un watcher inotify natif est inexact. | Distinguer watcher de configuration Islansia et rechargement interne pleamar ; mesurer la latence au lieu de promettre inotify. | Confirmé | [limitations watcher](https://github.com/k4ditano/pleamar/blob/main/docs/08-limitations.md) |
| 130 | pleamar : approbation de plugin « tout ou rien » via `pleamar --approve` ; permissions par nom de commande sans limites fines d’arguments/chemins. | UI Islansia explicite sur ce niveau de confiance ; ne pas annoncer de permissions fines tant que le runtime ne les fournit pas. | Confirmé | [limitations permissions](https://github.com/k4ditano/pleamar/blob/main/docs/08-limitations.md) |
| 131 | pleamar : les cubiques écrites directement dans `path` ne sont pas encore supportées ; les cubiques SVG sont converties en quadratiques. | SDF/path avec primitives et courbes quadratiques disponibles ; pas de cubiques directes non validées. | Confirmé | [limitations paths](https://github.com/k4ditano/pleamar/blob/main/docs/08-limitations.md) |
| 132 | denial : capture ext-image-copy-capture et wlr-screencopy disponible, mais pas de layer-shell publié actuellement ; une île externe ancrée ne peut donc pas être complète. | Cible denial expérimentale/dégradée : fonctionnalités internes seulement ou shell externe bloqué ; réévaluer quand layer-shell existe. | Confirmé | [architecture denial](https://github.com/denialwm/denial/blob/main/docs/architecture.md) · [capture denial](https://github.com/denialwm/denial/blob/main/docs/SCREEN_CAPTURE.md) |
| 133 | Cartridges indique que le projet n’est plus activement maintenu et déconseille le code de `main` ; la branche `rewrite` est incomplète. | Dépendance jeux optionnelle et remplaçable ; ne pas copier `main`, ne pas installer automatiquement ; prévoir une source de bibliothèque alternative validée. | Confirmé | [état Cartridges](https://github.com/kra-mo/cartridges) |
| 134 | Les « 81 Mo / 175 ms » de pleamar sont des mesures d’une scène de référence sur une machine donnée, pas une garantie pour Islansia. | Publier les mesures Islansia avec scène, matériel et méthode ; aucun budget de performance déduit du benchmark amont. | Confirmé (contexte benchmark) | [méthode et mesures pleamar](https://github.com/k4ditano/pleamar) |
| 135 | Plan B : le cas Qt 6.12/Omarchy distingue la reconstruction Quickshell et une collision du singleton `Color` dans un shell downstream ; ce n’est pas un bug universel de tout QML. | Après MAJ Qt : reconstruire, puis compiler/charger les singletons Islansia ; renommer toute collision démontrée et tester le hot-reload. | Partiellement confirmé (downstream) | [Omarchy #14469](https://github.com/omacom/omarchy/issues/14469) · [changelog Qt 6.12](https://quickshell.org/changelog/) |

---

### 13.17 Alternatives, paramètres et nouvelles routes (136–180)

| # | Bug / risque vérifié ou à prévenir | Mitigation Islansia | Statut | Source |
| --- | --- | --- | --- | --- |
| 136 | Une bulle détachée peut recouvrir une barre, un panneau ou la zone de notification si sa géométrie ignore les surfaces réservées. | Mode `auto` : lire les zones utilisables de l’adaptateur, appliquer `safe-area`, puis tester les quatre bords et les panneaux natifs ; repli sur une marge conservatrice. | Prévention liée au nouveau paramètre | [wlr-layer-shell — exclusive zone](https://wayland.app/protocols/wlr-layer-shell-unstable-v1) |
| 137 | Une bulle « collée » au bord ne doit pas créer une zone exclusive permanente qui décale toutes les fenêtres. | `exclusive_zone = 0` pour une île overlay par défaut ; zone exclusive seulement pour un mode docké explicitement choisi et testé. | Prévention | [wlr-layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1) |
| 138 | Après hotplug, retrait ou réordonnancement d’écrans, un nom de sortie ou une coordonnée mémorisée peut placer l’île hors écran. | Identifier la sortie, réévaluer la géométrie à chaque changement, replier sur l’écran principal puis sur toute sortie disponible ; ne jamais conserver seulement des pixels absolus. | Prévention | [KScreen Display Configuration 6.8.2](https://github.com/KDE/kscreen/tree/v6.8.2/kcm) |
| 139 | Avec une échelle fractionnaire, arrondir séparément position, taille et marge produit des trous, doubles contours ou zones de clic décalées. | Calculer en coordonnées logiques, arrondir une seule fois à la frontière de rendu, tester 100/125/150/175/200 % et les tailles impaires. | Prévention | [Qt High DPI](https://doc.qt.io/qt-6/highdpi.html) |
| 140 | Des marges négatives ou une largeur maximale supérieure à la sortie peuvent rendre la bulle inaccessible. | Valider et borner chaque valeur ; largeur effective ≤ largeur disponible ; bouton « Réinitialiser la géométrie » accessible au clavier et depuis le Safe Mode. | Prévention | Spécification Islansia §15.14 |
| 141 | Les animations de bulle, dock et panneau peuvent continuer alors que l’utilisateur demande une réduction des animations. | Un jeton global `reducedMotion` coupe les mouvements non essentiels, raccourcit les fondus et désactive parallaxe, magnification et réaction audio décorative. | Prévention | [Qt QML Behavior/animations](https://doc.qt.io/qt-6/qml-qtquick-behavior.html) |
| 142 | Des springs et minuteurs indépendants par widget provoquent un réveil permanent du processeur et des animations qui se contredisent. | Un orchestrateur d’animation par surface, arrêt des minuteurs invisibles, un seul état de transition et budgets mesurés sur le produit complet. | Prévention | [Qt Quick performance](https://doc.qt.io/qt-6/qtquick-performance.html) |
| 143 | Glass, blur ou opacité faible peuvent rendre texte et focus illisibles selon le wallpaper. | Seuils de contraste, voile de fond adaptatif, mode opaque à contraste élevé ; ne pas considérer le blur comme une garantie de lisibilité. | Prévention | [WCAG contrast minimum](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) |
| 144 | Écrire les thèmes ou les fichiers du compositeur à chaque bande CAVA use le disque et déclenche des reloads en boucle. | Domaine rapide en mémoire à 60 Hz maximum ; domaine lent sur disque uniquement lors d’un changement explicite, avec debounce et transaction séparée. | Prévention ; cohérent avec §15.2 | Architecture Islansia §5 et §15.2 |
| 145 | Le lecteur MPRIS sélectionné peut disparaître pendant une animation, laissant un contrôle actif sur un objet mort ou sur le mauvais lecteur. | Réexaminer l’identité du bus avant chaque action, désactiver les contrôles pendant la transition et annuler proprement les appels en vol. | Prévention | [MPRIS specification](https://specifications.freedesktop.org/mpris-spec/latest/) |
| 146 | `SetPosition` sans le `TrackId` courant peut chercher dans une piste qui vient de changer. | Capturer `TrackId` et position au début du scrub ; à la validation, ne chercher que si la piste est inchangée et `CanSeek` vrai. | Prévention | [MPRIS Player.SetPosition](https://specifications.freedesktop.org/mpris-spec/latest/Player_Interface.html) |
| 147 | Une réponse LRCLIB 429 ou 5xx peut déclencher une tempête de nouvelles requêtes à chaque changement de piste. | Backoff avec jitter, respect de `Retry-After`, annulation de la requête précédente, quota et cache d’échec à TTL. | Prévention | [LRCLIB API](https://lrclib.net/docs) |
| 148 | Des paroles mises en cache uniquement par titre/artiste peuvent être affichées sur une autre version ou rester visibles après changement de piste. | Clé normalisée incluant durée et identifiant de piste lorsqu’il existe ; vider l’affichage au changement, marquer synchronisé/non synchronisé/introuvable. | Prévention | [LRCLIB API](https://lrclib.net/docs) |
| 149 | L’historique du presse-papiers peut conserver mots de passe, jetons, données bancaires ou contenus d’un gestionnaire de secrets. | Historique désactivable, ignore-list, marqueurs sensibles, exclusion des types non textuels par défaut, TTL, effacement au verrouillage optionnel et action « tout effacer ». | Prévention | [ext-data-control-v1](https://wayland.app/protocols/ext-data-control-v1) |
| 150 | Média, paroles, notifications ou aperçu du presse-papiers peuvent fuiter sur l’écran de verrouillage. | Verrouiller par défaut toutes les données privées ; n’autoriser que des contrôles limités et explicites, sans titres, paroles, extraits ni noms de fichiers. | Prévention | Contrainte de confidentialité Islansia §4 et §13.7 |
| 151 | Un Safe Mode qui régénère une roue de secours complète peut écraser la configuration que l’utilisateur tentait de récupérer. | Restaurer d’abord la dernière génération utilisateur valide ; roue de secours seulement sans configuration préexistante ; aucune suppression silencieuse. | Prévention | Architecture Islansia §4.1–4.2 |
| 152 | Une génération dite atomique peut mélanger shell, services et thèmes de révisions différentes si chaque composant commit séparément. | Manifeste de génération commun, écriture temporaire, validation complète puis publication d’un seul pointeur ; rollback de l’ensemble. | Prévention | Architecture Islansia §4.2 |
| 153 | Un watchdog trop agressif peut relancer indéfiniment shell et services, multiplier les enfants et empêcher le Safe Mode. | Trois crashs en 30 s → N1, backoff, nettoyage des enfants, budget de relances et journal d’état ; ne pas relancer le compositeur à la place de l’utilisateur. | Prévention | Architecture Islansia §4.1 |
| 154 | Un plugin QML/JS de confiance peut bloquer la boucle UI, lire les fichiers de l’utilisateur ou exécuter des processus avec ses droits. | Le présenter comme code de confiance, revue/signature/source épinglée, installation explicite, isolation en processus pour les services quand possible ; ne pas revendiquer de sandbox QML. | Limite confirmée du modèle choisi | [Quickshell](https://quickshell.org/) |
| 155 | Un plugin pleamar isolé n’offre pas pour autant des permissions fines : l’approbation reste grossière et les commandes ne sont pas limitées finement par arguments/chemins. | Afficher les capacités réelles, conserver l’approbation explicite, journaliser les actions et ne pas présenter la VM comme une sandbox système complète. | Confirmé | [pleamar limitations](https://github.com/k4ditano/pleamar/blob/main/docs/08-limitations.md) |
| 156 | Deux mods qui patchaient le même composant peuvent produire une configuration valide mais un comportement incohérent après mise à jour du core. | Déclarer points d’extension et conflits, ordre déterministe, désactivation automatique du mod incompatible, test de chaque combinaison activée et Safe Mode sans mods. | Prévention | Architecture Islansia §9 |
| 157 | Une mise à jour automatique de plugins peut changer leur API, leurs dépendances ou leur code sans nouveau consentement. | `auto_update = none` par défaut ; versions/manifestes verrouillés, changelog et diff avant mise à jour, rollback du plugin seul. | Prévention | [Noctalia plugins — modes de mise à jour](https://docs.noctalia.dev/noctalia/plugins/) |
| 158 | Écrire directement `settings.json` de denial pendant que l’application native fonctionne crée deux autorités et des mutations perdues. | Utiliser l’API/socket ou ouvrir denial Settings ; une seule autorité Rust, révisions et relecture après mutation. | Confirmé par l’architecture amont | [denial architecture](https://github.com/denialwm/denial/blob/main/docs/architecture.md) |
| 159 | Une édition externe invalide de denial peut rester sur disque alors que la dernière configuration valide reste active ; relire le fichier ne prouve donc pas l’état actif. | Afficher séparément état actif et fichier invalide, conserver la sauvegarde et proposer réparation/retour à la dernière valeur valide. | Confirmé | [denial architecture](https://github.com/denialwm/denial/blob/main/docs/architecture.md) |
| 160 | Les exemples denial avec schéma 10 et le SDK avec schéma 28 ne sont pas interchangeables. | Épingler le commit testé, lire le schéma du code correspondant, migrer avant écriture et refuser une version future inconnue. | Confirmé — divergence de documentation/version | [denial architecture](https://github.com/denialwm/denial/blob/main/docs/architecture.md) · [SDK ShellSettings](https://github.com/denialwm/denial/blob/main/packages/denial_flutter_sdk/lib/src/settings/shell_settings.dart) |
| 161 | Sur denial, un shell externe ancré ne peut pas être complet tant que layer-shell n’est pas publié. | Conserver le mode expérimental/dégradé : application ordinaire ou fonctionnalités internes ; ne pas simuler une layer surface par une fenêtre toujours au-dessus. | Confirmé | [denial architecture](https://github.com/denialwm/denial/blob/main/docs/architecture.md) |
| 162 | pleamar-wm annonce des limites de 16 fenêtres et 4 moniteurs ; dépasser ces bornes invalide les tests de géométrie et de workspaces. | Limites visibles dans la documentation et tests de capacité ; ne pas promettre de les lever par un simple réglage Islansia. | Confirmé | [pleamar-wm README](https://github.com/k4ditano/pleamar-wm) |
| 163 | Les fonctions tactiles et le drag hors de la scène du WM sont encore listés comme non supportés par pleamar-wm. | Ne pas exposer ces interactions comme disponibles ; alternatives clavier/souris et tests de régression lors d’une nouvelle version épinglée. | Confirmé | [pleamar-wm README](https://github.com/k4ditano/pleamar-wm) |
| 164 | Des valeurs absentes de `session.conf` peuvent être héritées de la configuration Hyprland, ce qui rend l’origine d’un réglage ambiguë. | Afficher « explicite / hérité / défaut », documenter la source effective et ne pas dupliquer aveuglément les valeurs héritées. | Confirmé | [pleamar-wm README](https://github.com/k4ditano/pleamar-wm) |
| 165 | Appliquer un Global Theme KDE avec sa disposition de bureau peut supprimer desktops, panneaux, docks et widgets existants. | Ne jamais appliquer le layout par défaut ; sauvegarde complète, confirmation distincte et restauration exacte si cette route est choisie. | Confirmé dans l’avertissement du KCM | [KDE Global Theme 6.8.2](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/lookandfeel) |
| 166 | Une page ou un contrôle KDE peut être absent selon le paquet, le matériel, le display manager ou les extensions ; un catalogue statique ne décrit pas toutes les installations. | Découvrir les KCM à l’exécution, ouvrir la page native et traiter le catalogue 6.8.2 comme référence versionnée, non comme une promesse universelle. | Confirmé — modularité KCM | [System Settings 6.8.2](https://github.com/KDE/systemsettings/tree/v6.8.2) |
| 167 | La restauration de panneaux KDE par index d’écran peut échouer après hotplug ou changement de disposition. | Sauvegarder identité, géométrie, contenant et configuration complète ; réconcilier par sortie et valider visuellement avant de conclure. | Prévention | [KScreen 6.8.2](https://github.com/KDE/kscreen/tree/v6.8.2/kcm) · [Plasma panel scripting](https://develop.kde.org/docs/plasma/scripting/) |
| 168 | Les instructions X11 ne sont pas transposables à Plasma 6.8, dont la session est Wayland-only. | Supprimer les chemins X11 du support obligatoire ; conserver seulement la compatibilité des applications Xwayland prévue par KWin. | Confirmé | [Annonce Plasma 6.8](https://kde.org/announcements/plasma/6/6.8.0/) |
| 169 | Activer `agent`, `a11y`, injection clavier/souris ou contrôle distant pour résoudre un problème ouvre une surface sensible sans que l’utilisateur l’ait demandé. | Toujours désactivé par défaut côté Islansia, consentement séparé, portée minimale, indicateur visible et journal ; ouvrir l’interface native si nécessaire. | Prévention de sécurité | [pleamar-wm config.example](https://github.com/k4ditano/pleamar-wm/blob/main/config.example) · [KRDP](https://github.com/KDE/krdp/tree/v6.8.2/src/kcm) |
| 170 | Choisir la capture directe alors qu’un portail est requis peut échouer, ou contourner le modèle de consentement attendu. | Détection des protocoles et politique du compositeur ; portail quand il est requis, consentement explicite, arrêt de la capture dès que la fonction est fermée. | Prévention | [XDG Desktop Portal ScreenCast](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast.html) |
| 171 | Le presse-papiers ne fonctionne pas partout avec le même protocole ; `ext-data-control-v1` et le fallback wlr ne sont pas universels. | Détecter `ext-data-control-v1`, puis `wlr-data-control-unstable-v1`, sinon désactiver l’historique plutôt que capturer par injection ou focus forcé. | Prévention conditionnelle | [ext-data-control-v1](https://wayland.app/protocols/ext-data-control-v1) · [wlr-data-control](https://wayland.app/protocols/wlr-data-control-unstable-v1) |
| 172 | Une liste de workspaces obtenue par IPC peut diverger de `ext-workspace-v1` ou de l’état réel après changement de compositeur. | Une seule source par adaptateur, abonnement aux événements, resynchronisation et tests de création/suppression/renommage ; pas de double autorité. | Prévention | [ext-workspace-v1](https://wayland.app/protocols/ext-workspace-v1) |
| 173 | Viser tous les compositeurs dès le MVP multiplie les combinaisons de protocoles, versions, GPU et paquets, et laisse des routes non testées présentées comme supportées. | Quatre cibles principales seulement, matrice de capacités et niveau de support explicite ; adaptateurs communautaires non certifiés séparés. | Prévention de périmètre | Architecture Islansia §2 |
| 174 | L’installation automatique d’un plugin, mod, paquet AUR ou projet d’inspiration peut exécuter du code non relu et modifier des fichiers hors d’Islansia. | Aucun fork/installation automatique ; revue de licence et de code, confirmation explicite, version épinglée, rollback et inventaire des fichiers touchés. | Prévention de sécurité | Contraintes Islansia §3, §9 et §19 |
| 175 | Une transaction de thème qui écrit plusieurs applications une par une peut laisser un mélange de thèmes après crash ou refus d’un programme. | Prévalidation, sauvegarde, manifeste transactionnel, état « partiel » visible et rollback par cible ; ne jamais annoncer une atomicité inter-processus impossible. | Prévention | Architecture Islansia §4.2 et §15 |
| 176 | Des templates de thème contenant commandes, chemins ou chaînes non échappées peuvent provoquer injection ou corruption de configuration. | Templates déclaratifs sans exécution, échappement propre au format, chemins autorisés, validation syntaxique et aperçu du diff avant application. | Prévention | Architecture Islansia §15.4 |
| 177 | Journaliser les arguments Polkit, le contenu du presse-papiers, les paroles, les titres ou les chemins personnels ferait fuiter des données dans `Super+B`. | Redaction au collecteur et à l’export, liste d’autorisation des champs, aucun secret dans les logs, rapport filtré par défaut. | Prévention | Contraintes Islansia §13.7 |
| 178 | Les profils de performance peuvent modifier gouverneur, ordonnanceur, RT, DPMS ou services sans restauration, dégradant stabilité et audio. | Profils non privilégiés par défaut, actions privilégiées via Polkit avec confirmation, aucune RT-priorisation PipeWire, état antérieur et rollback. | Prévention | Architecture Islansia §15.7 · risque #65 |
| 179 | Les caches de paroles, pochettes, historique et plugins peuvent croître sans borne et conserver des données après désactivation d’un module. | Quota, TTL, comptabilité par module, purge à la désinstallation optionnelle et bouton « effacer les données » distinct de « désactiver ». | Prévention | Spécification Islansia §15.14 |
| 180 | La page Developer de denial ne prouve pas que le développement Flutter est disponible : le paquet optionnel indiqué peut être indisponible ou en pause selon la génération. | Détecter les outils réellement installés, griser les actions absentes et ne jamais installer automatiquement le paquet de développement. | Confirmé comme limitation conditionnelle | [denial README](https://github.com/denialwm/denial) · [Developer page](https://github.com/denialwm/denial/blob/main/plugins/denial_desktop/lib/src/settings/widgets/settings_developer_page.dart) |


## 14. Technologies d'intégration (natif > externe)

> Principe directeur : **tout ce que pleamar ou le système fournit nativement ne doit JAMAIS être réimplémenté en bash**. Le `backend.sh` + playerctl/jq/curl du projet d'inspiration est remplacé par les services natifs ci-dessous. (Plan B : le tableau équivalent Quickshell est dans `Architecture Islansia — plan B Quickshell dérivé.md`, §14.1.)

### 14.1 Services natifs pleamar (changements majeurs d'architecture)

| Service pleamar | Ce qu'il remplace | Usage Islansia |
| --- | --- | --- |
| Service **media** (MPRIS natif) | playerctl + polling bash | Lecteur : métadonnées, position, events track/seek ; détection morceau par métadonnées normalisées (risque #12), compat players non-conformes à tester (#11, #16, #17) |
| Service **notifications** (serveur natif) | daemon externe | NotificationServer propre (historique, icônes) — isole des régressions KDE (#30, #92) |
| Service **audio** (PipeWire natif) | wpctl/pactl + parsing | **Mixeur par app du dock** + sélecteurs entrée/sortie (§7.1) : nœuds et volumes natifs, sans parsing jq (risque #64) |
| Service **tray** (natif) | — | Futur module tray |
| Service **clock** | timers shell | Mode horloge de la capsule |
| Sandbox **Luau + permissions** | JS non isolé | Logique des plugins et widgets : VM et thread par plugin, permissions déclaratives mais grossières. Timeout natif + désactivation après échecs répétés ; budgets par VM non promis sans API amont (#109/#110/#130) |
| **Live reload** avec fallback | reload cassant | Hot-reload §4.3 : une scène invalide ne casse jamais l'affichage (dernière scène saine conservée) |

**Services manquants côté pleamar → pont Rust dédié** (processus séparé, exposé à la scène par événements, jamais de bash) : workspaces/focus Hyprland (crate `hyprland`, §14.3), idle/idle-inhibit (ext-idle-notify-v1) et Bluetooth. Le session lock et les miniatures utilisent désormais les fonctions natives pleamar (#106) ; la batterie figure aussi parmi ses services. Règle identique : si le pont meurt, la scène survit (état dégradé).

### 14.2 Protocoles Wayland à exploiter

- **ext-session-lock-v1** : base du verrouillage natif `kind: lock` pleamar. Le protocole prévoit le maintien du verrouillage en cas de disparition du client ; masquer médias/paroles reste une responsabilité Islansia (#103). Alternative éprouvée : `waylock`.
- **ext-idle-notify-v1** : requis par IdleMonitor (supporté par Hyprland et KWin).
- **wlr-layer-shell** : la bulle elle-même sur Hyprland et KWin ; pleamar-wm accepte aussi les surfaces externes. denial ne le publie pas actuellement (#132), donc pas de promesse d’île externe sur cette cible.
- **ext-data-control-v1**, avec fallback `wlr-data-control-unstable-v1` : presse-papier sans surface fantôme lorsque le compositeur l’expose (risque #83).
- **ext-workspace-v1** : socle possible pour un adapter générique, uniquement après détection. Il n’est pas implémenté par tous les compositeurs cités et ne remplace ni l’IPC Hyprland ni les virtual desktops KWin. Les cibles secondaires restent hors obligations.
- **wlr-output-management-unstable-v1** : gestion écrans/scaling seulement si exposée ; sinon capacités natives de l’adapter ou réglage absent, jamais d’écriture fictive.

### 14.3 IPC Hyprland pour les services Rust

- **Crate `hyprland`** (Rust) pour le pont bas niveau.
- ⚠️ **Règle critique** : le socket de commande Hyprland est **synchrone — une connexion non fermée gèle le compositeur 5 s**. Toute connexion commande = ouvrir/écrire/fermer immédiatement ; seul le socket d'événements (`.socket2.sock`) peut rester ouvert.
- Toujours résoudre les chemins via `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/` (risques #57, #59).

### 14.4 Sélection du player actif

- **`playerctld`** (daemon officiel playerctl) suit le "dernier player actif" — référence pour la logique de priorité multi-players (risque #14). Implémentation recommandée : logique équivalente en interne via le service Mpris natif (dernier `PlaybackStatus=Playing` gagne), sans dépendre du daemon.

### 14.5 Paroles — sources et outils

- **LRCLIB direct** (API, sans clé) : source principale — déjà spécifié.
- **lrcget** : client LRCLIB (Tauri) — référence d'implémentation et outil de pré-remplissage du cache pour les bibliothèques locales.
- **syncedlyrics** (CLI) : source de repli multi-providers ; supporte le word-sync (option future si un jour karaoké mot-par-mot, sans changer l'archi).
- **LDDC** : référence pour paroles CJK/traductions si besoin.

### 14.6 Couleurs — Material Color Utilities & matugen

- **material-color-utilities** (Google, dispo en Python/TS/Rust via `material-colors`) : 
- `blend` (interpolation/animation en HCT) → transitions de tokens,
- `contrast` (mesure + obtention de couleurs contrastées) → **aide à implémenter le garde-fou luminance et à mesurer les ratios WCAG** au lieu de calculs maison ; cela ne constitue pas une certification AA/AAA,
- `dislike` (corrige les couleurs universellement détestées) → filtre qualité sur les tokens,
- `quantize`/`score` → si un jour extraction de palette d'image (fallback wallpaper statique).
- **matugen** (Rust, Material You + base16) : **intégration système** — exporter les couleurs Islansia vers le reste de l'environnement (GTK, Qt, kitty, waybar, hyprland borders…) via son moteur de templates. C'est le pont "l'île thème tout le système", cohérent avec la vision du projet.

### 14.7 KDE Connect hors Plasma

- Le bouton KDE Connect pilote le daemon via D-Bus/CLI sans exiger Plasma. Le fonctionnement headless, le remote input et le clipboard sont détectés séparément selon le build, les portails et data-control ; `-platform offscreen` n’est pas une garantie de clipboard (#31/#32).

### 14.8 CAVA — mode de consommation

- Sortie **raw** (`method = raw`, `data_format = binary/ascii`, `channels = mono`, `bars = 16`) lue par le pont Rust — pas de parsing de sortie terminal.
- Le pont Rust détecte la mort de CAVA (heartbeat, risque #2), suit le default sink (#18), et publie les 16 valeurs au Color Engine.

### 14.9 Sécurité & permissions

- **hyprland-guiutils** : système de permissions natif d'Hyprland (2026) — à surveiller pour verrouiller l'accès IPC aux mods/plugins tiers.
- Règle déjà actée (#40) : rien d'AUR/communautaire ne s'installe sans confirmation explicite.
- **Isolation Luau** : s’appuyer sur la frontière native pleamar, son timeout de handler et la désactivation après échecs répétés. Les permissions restent grossières (#130) ; cap d’allocation/budget d’instructions par VM seulement si une API amont les expose réellement. La doc luau.org/sandbox reste une référence, pas la preuve que ces budgets existent dans pleamar (#109/#110).

### 14.10 Références design et outils de développement

- **ApolloShell** (Silvertree2010) : référence design macOS/iOS (thème §15.8) + concepts « thème = 1 fichier » et Nexus (panels réorganisables → §7.1). Swift/macOS, lecture seule.
- **tacit** (ciscobugger) : référence pour le **code du notch** (une ligne quand quelque chose se termine, puis silence) et la cohérence apps desktop. Arch+Hyprland+Quickshell, fork d'end-4. ⚠️ GPL-3.0 (risque #116).
- **rea** (morluto) : outil de **reverse engineering pour agents** (MCP) — utilisé **pendant le développement uniquement** pour étudier comment les animations/effets macOS (ou d'autres apps) sont implémentés et les reproduire proprement. Jamais livré dans le système.
- **pocket-dots** (diegoMalagrida) : référence du widget Pokémon (§7.1) — Pokémon qui évoluent avec les commits GitHub.
- **hypredging** (mscharstrom) : plugin Hyprland optionnel — drag d'une fenêtre jusqu'au bord de l'écran = passage au workspace adjacent (hystérésis anti-rebond). ⚠️ ABI-sensible (risque #113).
- **denial** (denialwm/denial) : compositeur Wayland tout-intégré (3 layouts, glass/blur customisable, **settings cliquables à la souris**, hot reload du shell, accent repris du wallpaper) — la preuve que la vision « tout intégré, configurable sans terminal » est partagée. **Référence design + cible principale expérimentale** (§2) : capture utilisable selon protocoles, mais shell externe dégradé tant que layer-shell est absent (#132).
- **pleamar-wm** (k4ditano/pleamar-wm) : « a window manager written as a pleamar scene » — un compositeur Wayland (Rust) dont le shell/window management est **écrit en pleamar**, par l'auteur de pleamar. **Cible principale expérimentale** (§2) : synergie maximale avec notre stack — l’île, le WM et le fallback parlent le même moteur de scène. Version/commit épinglés et tests de protocoles avant toute release.
- **DMS (dux-shell) et Noctalia — listes de compositeurs** : leurs backends natifs (niri, Hyprland, Sway, MangoWC, labwc, Scroll, dwl, Miracle) + socle générique layer-shell/session-lock/ext-workspace-v1/wlr-output-management définissent notre mode dégradé et la liste d'adapters communautaires (§2).
- **Animations wallpaper/fenêtres** (référence Reddit r/hyprland — **vidéo fournie par Jasper, confirmée : c'est la démo skwd-wall v2**) : galerie de transitions (Circle, Ripple, Black hole, Kaleidoscope, Glitch, Datamosh, CRT, Sakura…), départ de transition **depuis le bord de l'écran ou depuis le curseur**, diaporama, et **presets de widgets desktop par wallpaper** (« Only this wallpaper uses it » : visualizer/horloge/météo/lyrics/now-playing positionnés par drag, accent qui suit le fond). Étalon de finition acté — couvert par skwd-wall (§15.9).
- **hyprland-confined-floats** (mennemann) : plugin Hyprland optionnel — window rule `confined-floats:confine` qui **empêche les fenêtres flottantes d'être draggées hors écran**, offsets réglables (positif = repousse vers l'intérieur, négatif = dépassement autorisé). Listé dans les plugins officiels hyprwm. À combiner avec hypredging : ⚠️ hypredging se déclenche quand la fenêtre **atteint le bord**, donc sur les bords où hypredging est actif l'offset de confinement doit être **≤ 0** (risque #117). ABI-sensible comme tout plugin hyprpm (risque #113).

**Zone de drop workspace (feature Islansia associée à hypredging)** : pendant le drag d'une fenêtre, si un workspace numéroté existe à gauche/droite, une **zone grisée translucide apparaît au bord correspondant** (couche layer-shell, opacité basse, coins arrondis côté intérieur, apparition/disparition en spring) : « lâche ici → la fenêtre part sur ce workspace ». Règles :

- Affichée **uniquement si un workspace adjacent existe** (hypredging ignore les special workspaces et ne fait rien au bord gauche du workspace 1 → pas de zone dans ces cas).
- La zone respecte l'hystérésis d'hypredging (`edge_delay_ms`, `rearm_delay_ms`) : elle s'affiche à l'approche, le drop ne part que selon les règles du plugin.
- Contrainte #117 maintenue : offset confined-floats ≤ 0 sur ces bords.
- **Implémentation** : idéalement état exposé par hypredging lui-même (il connaît déjà la proximité du bord et l'hystérésis — contribution/mod au plugin) ; sinon overlay Islansia piloté par heuristique IPC (fenêtre active + bouton souris maintenu + position curseur qui converge vers le bord). L'heuristique est le chemin de repli documenté, pas le défaut.

### 14.11 Table de correspondance finale (externe → natif)

| Prévu initialement | Remplacé par | Gain |
| --- | --- | --- |
| backend.sh + jq | Services natifs pleamar | -1 process, zéro parsing, hot-reload propre |
| playerctl | Service media pleamar | Events natifs, survie au reload |
| wpctl/pactl parsing | Service audio pleamar | Mixeur fiable, events natifs |
| Daemon notifs externe | Service notifications pleamar | Historique maîtrisé |
| hypridle | ext-idle-notify-v1 (pont Rust) | Un démon de moins |
| hyprlock | `kind: lock` pleamar / ext-session-lock-v1 (ou waylock) | Verrouillage natif ; médias/paroles masqués par Islansia |
| Parsing sockets bash | crate `hyprland` | Typé, sûr, pas de freeze 5 s |
| Contrast maison | MCU `contrast` | ratios WCAG mesurés |
| Thème île seule | matugen templates | Tout le système suit l'île |

---

## 15. Paramètres et données (système de thèmes inclus) — ce que l'utilisateur peut régler

> Côté « données réglables » : thèmes, moteur de couleurs externe, profils de performance (création/activation — cf. §7.1 Mode Performance), et tout réglage exposé à l'utilisateur. Le fonctionnement interne de l'app est en §10.

### 15.1 Choix du moteur de couleurs externe (Paramètres → Thème)

- **Color Engine natif** (défaut) : couleurs sur les surfaces Islansia (bulle, panels, dock) + contours de fenêtres Hyprland via `hl.config("general:col.active_border", ...)` en domaine lent (changement de morceau/wallpaper). Zéro dépendance externe.
- **matugen** (optionnel) : thème système complet (GTK, Qt, terminaux) via templates. L'option n'apparaît dans les réglages que si matugen est détecté sur le système — sinon grisée avec explication, jamais d'erreur.
- Le choix est **exclusif** : un seul moteur externe actif à la fois.

### 15.2 Les deux domaines de fréquence (règle absolue)

```javascript
DOMAINE RAPIDE (60 Hz)                  DOMAINE LENT (événementiel)
Color Engine → tokens → shader WGSL     Color Engine → couleur résumée
(GPU, 0 CPU, 0 écriture disque)         → contours Hyprland OU matugen
Surfaces Islansia uniquement            Déclencheurs : nouveau morceau,
                                        nouveau wallpaper, ou moyenne
                                        lissée toutes les ~10 s
```

Jamais de réécriture de fichiers de thème à 60 Hz (usure disque, flicker des apps, GTK4 ne recharge pas proprement).

### 15.3 Galerie de thèmes (Paramètres → Thème)

Un thème = un preset de comportement des surfaces :

| Thème | Effet |
| --- | --- |
| **Nuit** (défaut) | Fond noir 50 %/80 %, comportement standard de la spec |
| **Transparent** | Fond quasi nul + blur fort, accents Color Engine seuls. ⚠️ exposé aux risques #3/#23 (teinte workspace, fond périmé) — indiqué dans sa description |
| **Verre** | Fond clair très faible opacité + blur (liquid glass) |
| **Monochrome** | Gris/blanc uniquement, Color Engine désactivé |
| **Couleur fixe** | Teinte choisie par l'utilisateur, aucune réactivité audio |

### 15.4 Règles des thèmes

- Un thème = **un fichier TOML** → hot-reload via watcher (changement sans restart), partage communautaire, import/export. Le service/app Rust parse TOML et expose JSON/API à la scène, car le service fichiers pleamar est JSON-only (#128).
- Les **plugins peuvent fournir des thèmes** (slot déclaratif dans le manifest).
- **Compatibilité garde-fou obligatoire** : aucun thème ne peut désactiver le seuil de luminance minimale ni passer sous les ratios AA/AAA. L'accessibilité n'est jamais optionnelle.
- Le thème « Nuit » est le fallback du Safe Mode (ultra-testé, jamais patché par un mod sans nouvelle génération).

### 15.5 Catégorie Système

*(Rappel stack : shell en pleamar/Luau, app Paramètres en Rust/iced, services bas niveau en Rust — cf. §2 et §10. Objectif : centre de contrôle pour limiter l'usage du terminal.)*

**GRUB**

- Visualiseur de boot : aperçu du rendu + effets des options.
- Sélecteur de fichier de configuration GRUB.
- Choix de l'image de background / thème associé.

**Services de démarrage**

- Gestion systemd avec visualisation des dépendances ; activer/désactiver les services. Toute opération privilégiée passe par Polkit avec confirmation, journalisation et rollback lorsque possible ; aucun mot de passe n’est stocké par Islansia.

**Gestionnaire de paquets**

- Interface pacman / yay / AUR : installer, supprimer, rechercher (tous les AUR notés au-dessus) ; historique des opérations.

**Mises à jour système**

- Section dédiée reprenant le widget de la Top Bar en mode étendu.
- Liste complète des updates (pacman, AUR, Flatpak, Snap, AppImage, Islansia) ; action par élément ou globale.
- **Diff visuel des changements avant application** (référence : fbrosda/pacdiff.el).

**Utilisateurs**

- Création/modification de comptes multi-utilisateurs ; permissions de base.
- **Profils Islansia par utilisateur** : chaque user a son `islansia-profile.json` ; switch rapide au login (greeter) ; isolation des configs (user A en Cyberpunk, user B en Nord).

**Pare-feu**

- Toggle UFW / Firewalld ; règles de base via interface.

**Conteneurs**

- Liste des boxes Distrobox actives (Athena, Alpine…) ; widget conteneurs optionnel ; intégration clipboard/périphériques hôte↔box.
- Lancement d’apps depuis les boxes : géré par le launcher unifié (§7.2), pas ici ; Rofi/Wofi seulement en fallback explicite.

### 15.6 Catégorie Hyprland

**Support configuration**

- Détection du format de la config **entière** au chargement ; format principal `.lua` (Hyprland 0.55+).
- Fallback : mode end-4 (safe mode). **Migration optionnelle** `.conf` → `.lua` (jamais forcée) ; conservation des commentaires manuels ; plugins/widgets peuvent rester en `.conf` si nécessaire.

**Écrans** — position, échelle, résolution, refresh rate, VRR, HDR.
**Raccourcis clavier** — ajout/modification/suppression, détection visuelle des conflits.
**Animations et courbes Bézier** — éditeur visuel intégré, preview temps réel.
**Apparence/Décoration** — bordures, arrondis, opacité, ombres, blur ; sliders + preview instantanée.
**Règles de fenêtres** — floating, fullscreen, pin, taille fixe ; éditeur visuel de conditions (*si app=X et workspace=Y → floating=on*).
**Variables/Environnement** — gestion complète des variables et options Hyprland.
**Entrées** — souris/clavier : sensibilité, accélération, layout…
**Support multi-fichiers** — configs découpées, import/export de sous-configs.
**Profils exportables** — sauvegarde/chargement rapides ; export « debug » complet (style Nix) pour diagnostic.
**Aperçu en direct** — visualisation immédiate sans appliquer ; boutons Appliquer/Annuler.
**Rollback automatique** — snapshot pré-modification par catégorie ; détection d'erreur post-application → restauration auto ; timeout Hyprland 5 s → bascule roue de secours figée (cohérent avec §4.1).

### 15.7 Catégorie Islansia

**Gestion du setup** — prévisualisation de la config actuelle ; toggle widgets/modules ; organisation drag & drop des widgets.
**Éditeur de thème visuel** — palette couleurs, sliders arrondis/ombres/blur, preview instantanée.
**Mises à jour** — notification de nouvelle version.
**Templates couleurs** — application auto à tous les fichiers de config ; templates personnalisables par app (domaine lent uniquement, cf. §15.2).
**Transitions de thème** — fondu animé, jamais de changement brutal.
**Créateur/modificateur de thème** — interface simple (sliders, preview, export/import TOML, avec JSON comme format d’échange interne si nécessaire) ; créer son thème sans complexité.
**Profils de Performance** — cf. §7.1 : profil par défaut modifiable de A à Z, création/activation uniquement ici ; chaque profil = combinaison de tweaks (sched-ext, gouverneur CPU, animations Hyprland on/off, notifications, MangoHud, Gamescope…). ⚠️ Contrainte : aucun tweak ne RT-priorise PipeWire (risque #65).

### 15.8 Thèmes additionnels (complètent la galerie §15.3)

| Thème | Effet |
| --- | --- |
| **Glassmorph** | flou/opacité/teinte configurables sur toute l'UI, compatible tous widgets, 1 clic (≈ Verre) |
| **White** | interface claire, mêmes réglages |
| **Black** | noir total poussé, mêmes réglages |
| **Cyberpunk** | néon, glitch effects, animations agressives |
| **macOS / iOS** | inspiration **ApolloShell** (design Caelestia porté Mac) : liquid glass, coins très arrondis, vibrancy, sidebar/dock façon macOS. Inspiration visuelle uniquement — ApolloShell est Swift/macOS (APIs privées), aucun code réutilisable |
| **Thème Auto** | clair le jour / sombre la nuit via wlsunset, transition automatique, désactivable |

Tous suivent les règles §15.4 (fichier TOML, hot-reload, garde-fou AA/AAA non désactivable).

### 15.9 Fonctionnalités globales de l'app

- **Recherche globale** : barre de recherche + redirection intelligente (« bordure » → Apparence) via nom/description (hors changelog).
- **Validation temps réel** : alerte immédiate si valeur invalide ; retour en arrière automatique.
- **Avertissement risques** : message clair pour les paramètres dangereux.
- **Import/Export total** : toute la config système en un fichier `.islansia`, partageable et réimportable.
- **Bouton Log global** : vérif des problèmes système (apps en fond, services problématiques, erreurs config) + export de rapport (complète le `debug-report` / Super+B, §4.1).
- **Changelog** présent dans chaque section correspondante.
- **Outils visuels** : color picker intégré, éditeur de dégradés, redimensionnement dynamique de l'UI.
- **Audio** : périphériques, volumes, désactivation des périphériques indésirables (PipeWire/PulseAudio).
- **Fonds d’écran** : **skwd-wall v2 (liixini) comme sélectionneur ET moteur officiel sur les cibles supportées** — images, vidéos et scènes Wallpaper Engine rendues en Vulkan, 39 transitions de changement de fond (départ **depuis le bord ou le curseur**, durées réglables, diaporama), playlists/shuffle, multi-écran indépendant, recherche dans Wallhaven/Steam Workshop/YouTube, daemon `skwd-walld`. Remplace l'ancienne fusion linux-wallpaper-engine + skwd-wall. **Presets de widgets desktop par wallpaper** (vu dans la démo) : à reprendre dans le système de widgets §8 — un preset de disposition des widgets peut être lié à un wallpaper. ⚠️ Règles d'intégration : les **bridges de theming de skwd-wall (Matugen/Wallust/Pywal…) sont désactivés** — Islansia garde la main exclusive sur les couleurs (§15.1) ; sur KDE le plugin `skwd-paper-plasma` est requis ; support WPE encore WIP chez l'auteur (risque #115). **Suivi des versions** : mises à jour skwd-wall via générations atomiques + tests visuels IA avant bascule ; points de compatibilité par WM/DE maintenus pour les cibles déclarées supportées (§2), sans promesse GNOME/Cinnamon.
- **Luminosité/température** : gamma et température (wlsunset/gammastep), planning jour/nuit.
- **Workspaces** : renommer, réorganiser, assigner des apps par défaut.
- **Tiling debug** : zones de tiling en couleur + grille modifiable.
- **Gestion plugin/mod** : toggle des plugins Hyprland, configuration des mods installés (cf. §9).

---

### 15.10 Politique commune pour les réglages natifs

- **Ne pas recréer trois applications Settings.** Islansia possède ses propres réglages ; pour KDE et denial, les réglages natifs restent accessibles par liens profonds ou par l’application d’origine. Pour pleamar-wm, l’adaptateur peut éditer les fichiers déclarés après sauvegarde, ou ouvrir `pleamar-wm control`.
- **Une autorité par domaine.** Islansia pour ses paramètres, System Settings/KConfig pour Plasma, Rust/`denialctl` pour denial, `session.conf`/`keys.conf` et le centre de contrôle pour pleamar-wm. Aucun miroir ne doit réécrire périodiquement un réglage natif.
- **Découverte avant affichage.** Une entrée est visible seulement si la page, le paquet, le protocole, le service et le matériel correspondants sont disponibles. Sinon elle est masquée ou marquée « indisponible », jamais présentée comme appliquée.
- **Portée des catalogues.** Les noms anglais sont conservés pour retrouver les pages et le code. Les listes de thèmes, applications, périphériques, effets, plugins, réseaux, polices et profils sont dynamiques : l’inventaire couvre tous leurs contrôles, tandis que les éléments eux-mêmes sont énumérés sur la machine au moment de l’exécution.

### 15.11 Catalogue KDE System Settings — référence Plasma 6.8.2

Référence arrêtée au **27 octobre 2026** : [annonce Plasma 6.8.2](https://kde.org/announcements/plasma/6/6.8.2/), modules lus dans les dépôts officiels étiquetés `v6.8.2`. Plasma 6.8 est Wayland-only : les anciens réglages propres à la session X11 ne font pas partie du socle. Une installation minimale n’a pas nécessairement tous les modules ; System Settings assemble les KCM réellement installés ([System Settings](https://github.com/KDE/systemsettings/tree/v6.8.2)).

#### 15.11.1 Accueil, apparence et texte

| Page native | Paramètres et actions présents | Origine / condition |
| --- | --- | --- |
| **Quick Settings** | Global Theme clair/sombre et bascule automatique jour/nuit ; vitesse d’animation ; simple clic pour sélectionner ou ouvrir, double-clic et marqueur de sélection ; accès aux pages les plus utilisées. | [plasma-desktop/landingpage](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/landingpage) |
| **Global Theme** | Choix et aperçu du thème ; thème clair et sombre ; choix des composants à appliquer ; **apparence** et **disposition du bureau** séparées ; installation, obtention et suppression de thèmes. Le layout peut remplacer desktops, panneaux, docks et widgets. | [lookandfeel](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/lookandfeel) |
| **Colors** | Schéma de couleurs ; accent du schéma, du wallpaper ou personnalisé ; barres de titres colorées par l’accent ; teinte globale et intensité ; contraste des cadres/séparateurs/contours ; effets sur fenêtres inactives ; couleurs de sélection inactives ; ombrage des colonnes triées ; édition des rôles de couleurs et effets/contraste des éléments désactivés. | [colors](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/colors) |
| **Application Style** | Style des applications Qt ; configuration du style ; icônes et barres d’outils ; style GNOME/GTK ; installation et désinstallation des styles Union compatibles. | [style](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/style) ; le KCM GTK dépend de `kde-gtk-config` |
| **Window Decorations** | Thème de décoration ; organisation par glisser-déposer des boutons de barre de titre ; ajout/retrait des boutons ; édition et récupération de thèmes. | [kwin/decoration](https://github.com/KDE/kwin/tree/v6.8.2/src/kcms/decoration) |
| **Plasma Style** | Thème ; filtres tous/clair/sombre/compatible avec le schéma ; suivi du schéma ; installation depuis fichier, téléchargement, édition et suppression. | [desktoptheme](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/desktoptheme) |
| **Icons** | Thème d’icônes ; installation depuis archive, téléchargement et suppression des thèmes utilisateur. | [icons](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/icons) |
| **Pointers / Cursors** | Thème et taille du pointeur selon le thème ; aperçu ; installation/suppression des thèmes utilisateur. | [cursortheme](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/cursortheme) |
| **System Sounds** | Thème sonore du système et aperçu des sons disponibles. | [soundtheme](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/soundtheme) |
| **Wallpaper** | Écran concerné ; type/plugin de fond ; image ou collection, diaporama et ordre selon le plugin ; cadrage/remplissage et options propres au plugin ; couleur unie ou autres plugins installés. | [wallpaper](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/wallpaper) ; contrôles dynamiques selon le plugin |
| **Splash Screen** | Écran de démarrage Plasma, aperçu, installation et récupération de thèmes. | [ksplash](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/ksplash) |
| **Boot Splash Screen** | Thème Plymouth et aperçu/application si le système utilise Plymouth. | [plymouth-kcm](https://github.com/KDE/plymouth-kcm/tree/v6.8.2) ; paquet et service optionnels |
| **Fonts** | Polices générale, monospace, petite, barre d’outils, menu et titre de fenêtre ; réglage global ; anticrénelage, plage exclue, rendu subpixel et hinting ; lien vers l’échelle d’affichage. | [fonts](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/fonts) |
| **Font Management** | Installation, suppression, activation/désactivation, classement et aperçu des polices utilisateur/système selon permissions. | [kfontinst](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/kfontinst) |
| **Animations** | Vitesse globale des animations de KWin ; activation et configuration des animations disponibles. | [kwin/animations](https://github.com/KDE/kwin/tree/v6.8.2/src/kcms/animations) |

#### 15.11.2 Bureau, fenêtres et recherche

| Page native | Paramètres et actions présents | Origine / condition |
| --- | --- | --- |
| **General Behavior** | Info-bulles des panneaux/widgets ; OSD de changement d’état ; clic dans la barre de défilement, clic central et défilement fluide ; simple/double-clic et marqueur de sélection ; collage au clic central ; délai de double-clic et test ; action lors du drag de fichiers ; mode tablette automatique/jamais/toujours. | [workspaceoptions](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/workspaceoptions) |
| **Activities** | Créer, renommer, supprimer et choisir l’icône ; raccourci ; confidentialité/suivi des documents selon l’activité ; état et gestion des applications associées. | [activities](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/activities) |
| **Virtual Desktops** | Nombre, lignes, ajout, renommage et suppression ; navigation cyclique ; desktops indépendants par écran ; animation, OSD et indicateurs de disposition avec durée. | [kwin/desktop](https://github.com/KDE/kwin/tree/v6.8.2/src/kcms/desktop) |
| **Desktop Effects** | Activation des effets ; filtre et exclusion des effets non supportés ; configuration individuelle ; téléchargement d’effets additionnels. | [kwin/effects](https://github.com/KDE/kwin/tree/v6.8.2/src/kcms/effects) ; contenu dépendant du GPU et des plugins |
| **Window Behavior** | Politique et délai de focus ; prévention de vol de focus ; action lors d’une demande d’activation ; élévation au clic/survol et délai ; focus multi-écran ; actions double-clic, molette et boutons sur titre/cadre ; boutons de maximisation ; modificateur et actions dans la fenêtre ; placement, maximisation et règles de mouvement proposées par les onglets. | [kwin/options](https://github.com/KDE/kwin/tree/v6.8.2/src/kcms/options) |
| **Window Rules** | Créer, modifier, dupliquer, importer/exporter et supprimer ; détection d’une fenêtre ; correspondance de classe, rôle, type, titre, machine ; propriétés de géométrie, bureau/activité, focus, état, apparence et placement ; stratégies appliquer initialement, mémoriser, forcer, etc. | [kwin/rules](https://github.com/KDE/kwin/tree/v6.8.2/src/kcms/rules) |
| **KWin Scripts** | Activer/désactiver, configurer, installer depuis fichier, télécharger et supprimer les scripts utilisateur. | [kwin/scripts](https://github.com/KDE/kwin/tree/v6.8.2/src/kcms/scripts) |
| **Task Switcher** | Visualisation principale et alternative ; filtres écran/bureau/activité et minimisées ; ordre et groupement selon l’effet ; raccourcis avant/arrière et alternatives ; options de la visualisation sélectionnée. | [kwin/tabbox](https://github.com/KDE/kwin/tree/v6.8.2/src/kcms/tabbox) |
| **Screen Edges** | Action de chaque bord/coin ; maximisation en haut et tiling latéral ; tiling au quart ; comportement en plein écran ; changement de bureau au bord ; délais d’activation/réactivation ; barrières de coins et de bords. | [kwin/screenedges](https://github.com/KDE/kwin/tree/v6.8.2/src/kcms/screenedges) |
| **Touchscreen Gestures** | Actions des balayages depuis les bords/coins et options de déclenchement selon les gestes reconnus. | [kwin/screenedges](https://github.com/KDE/kwin/tree/v6.8.2/src/kcms/screenedges) ; matériel tactile |
| **KRunner Settings** | Position haut/centre ; historique désactivé/activé, suggestions et autocomplétion ; effacement global ou par activité ; accès aux plugins de recherche. | [runners/krunner](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/runners/krunner) |
| **Plasma Search** | Activation, ordre et configuration des plugins de recherche ; réinitialisation selon le plugin. | [runners/plasmasearch](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/runners/plasmasearch) |
| **File Search** | Activation de l’indexation Baloo ; dossiers inclus/exclus ; options d’indexation proposées ; état et suppression/réindexation des données. | [baloo](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/baloo) |
| **Recent Files** | Durée de conservation ; effacement ; mémorisation pour toutes/aucune/applications choisies ; liste d’applications et inversion de l’exclusion. | [recentFiles](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/recentFiles) |

#### 15.11.3 Applications, notifications et permissions

| Page native | Paramètres et actions présents | Origine / condition |
| --- | --- | --- |
| **Default Applications** | Navigateur, e-mail, calendrier, appels, visionneuse d’images, musique, vidéo, éditeur de texte, PDF, gestionnaire de fichiers, terminal, archiveur et cartes ; association globale ou manuelle des types pris en charge. | [componentchooser](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/componentchooser) |
| **File Associations** | Types MIME, extension, icône et description ; ordre des applications ; ajout/retrait d’applications et de motifs ; options d’intégration selon le type. | [keditfiletype](https://github.com/KDE/kde-cli-tools/tree/v6.8.2/keditfiletype) |
| **Notifications** | Popups, position, durée et indicateur ; Ne pas déranger automatiquement en miroir, partage d’écran ou plein écran ; raccourci ; exceptions critiques/faible priorité ; badges dans le gestionnaire de tâches ; progression des tâches ; par application/service : popup, DND, historique, badges et événements/sons. | [notifications](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/notifications) |
| **Legacy X11 App Support** | Écoute des frappes : interdite ; modificateurs seuls ; modificateurs + touches associées ; toujours autorisée ; écoute des boutons souris ; contrôle clavier/pointeur avec liste d’applications autorisées ou sans demande, avec avertissements de sécurité. | [kwin/xwayland](https://github.com/KDE/kwin/tree/v6.8.2/src/kcms/xwayland) ; ne concerne pas la session X11 supprimée |
| **Application Permissions** | Permissions et overrides par application Flatpak : partage, sockets, périphériques, accès aux fichiers, bus et fonctionnalités exposées par le portail ; réinitialisation des overrides. | [flatpak-kcm](https://github.com/KDE/flatpak-kcm/tree/v6.8.2) ; nécessite Flatpak et applications installées |

#### 15.11.4 Écrans, entrées, réseau, son et énergie

| Page native | Paramètres et actions présents | Origine / condition |
| --- | --- | --- |
| **Display Configuration** | Activation des sorties ; disposition, position et écran principal ; résolution, fréquence, orientation et échelle ; options VRR, HDR/couleur, luminosité et autres capacités lorsqu’elles sont publiées ; confirmation avec retour automatique. | [kscreen](https://github.com/KDE/kscreen/tree/v6.8.2/kcm) ; capacités matérielles |
| **Night Light** | Toujours désactivé/actif, horaires ou lever/coucher ; températures jour/nuit ; emplacement et configuration des horaires. | [nightlight](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/nightlight) et [nighttime](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/nighttime) |
| **Mouse** | Périphérique ; gaucher/droitier ; vitesse et accélération ; défilement, direction et vitesse ; options de boutons et verrouillage du défilement lorsqu’elles sont supportées ; test. | [mouse](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/mouse) |
| **Touchpad** | Activation ; vitesse/accélération ; tap-to-click et mapping ; défilement naturel, méthode et vitesse ; tap-and-drag ; désactivation pendant la frappe et autres options libinput supportées. | [touchpad](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/touchpad) ; touchpad détecté |
| **Keyboard** | Modèle ; layouts, variantes, aperçu et nom court ; portée du changement ; raccourcis de changement, OSD ; options XKB ; répétition, délai et taux. | [keyboard](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/keyboard) |
| **Shortcuts** | Raccourcis globaux et par composant ; ajout/édition/suppression de raccourcis personnalisés vers application, commande ou script ; import/export de schémas ; résolution des conflits. | [keys](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/keys) |
| **Virtual Keyboard** | Clavier virtuel et thème/options exposés par le moteur installé. | [kwin/virtualkeyboard](https://github.com/KDE/kwin/tree/v6.8.2/src/kcms/virtualkeyboard) |
| **Drawing Tablet** | Tablette/stylet détecté ; association à un écran ou une zone ; ajustement/étirement et conservation du ratio ; orientation, boutons et autres contrôles publiés par le périphérique ; test/diagnostic. | [tablet](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/tablet) |
| **Game Controller** | Sélection du contrôleur et test des boutons/axes ; options de calibration ou remappage si le périphérique les expose. | [gamecontroller](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/gamecontroller) |
| **Touchscreen** | Association de chaque périphérique tactile à une sortie et calibration/mapping lorsque proposé. | [touchscreen](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/touchscreen) |
| **Accessibility** | Cloche système ; sticky/lock/bounce/slow keys et retours ; navigation au pavé numérique ; dwell clicker, seuil/délais/couleur ; Orca ; secousse et grossissement du pointeur ; zoom/loupe, facteur, suivi, grille, netteté et curseur texte ; inversion ; correction daltonisme, type et intensité. | [access](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/access) ; certaines fonctions exigent Orca ou des effets KWin |
| **Sound** | Périphériques de sortie/entrée, profils, volume, balance et mute ; flux par application ; périphérique par défaut, test ; augmentation du volume maximal ; pas de changement de volume ; OSD pour volume, sensibilité micro, mute, push-to-talk, micro muté utilisé et changement de sortie. | [plasma-pa](https://github.com/KDE/plasma-pa/tree/v6.8.2/src/kcm) ; PipeWire/PulseAudio |
| **Bluetooth** | Radio, adaptateur, nom, visibilité et état à la connexion ; recherche, appairage, connexion, confiance/blocage et suppression ; politique de réception et dossier des fichiers. | [bluedevil](https://github.com/KDE/bluedevil/tree/v6.8.2/src/kcm) |
| **Wi-Fi & Networking** | Ajout/suppression/export de connexions ; Wi-Fi, Ethernet, VPN et autres types installés ; nom, activation automatique, partage, adressage IPv4/IPv6, DNS, routes, sécurité et certificats selon le type ; état et mot de passe via le service natif. | [plasma-nm](https://github.com/KDE/plasma-nm/tree/v6.8.2/kcms) ; NetworkManager |
| **Cellular Network / Hotspot / Wi-Fi / Wired Network** | Modem, SIM, données mobiles, APN et consommation ; création/configuration du hotspot ; notifications et paramètres Wi-Fi ; paramètres filaires. | [plasma-nm](https://github.com/KDE/plasma-nm/tree/v6.8.2/kcms) ; variantes de form factor et matériel |
| **Power Management** | Profil d’énergie ; paramètres sur secteur/batterie/batterie faible ; luminosité, extinction d’écran, veille, bouton et capot selon le matériel ; niveaux batterie faible/critique et périphériques ; action batterie critique ; seuils de charge/décharge ou protection si supportés ; pause des lecteurs à la suspension. | [powerdevil](https://github.com/KDE/powerdevil/tree/v6.8.2/kcm) ; UPower/firmware/matériel |
| **Energy** | Historique et statistiques de consommation ; plage temporelle et détails. **Information, pas réglage fonctionnel.** | [powerdevil/kcm_mobile](https://github.com/KDE/powerdevil/tree/v6.8.2/kcm_mobile) ou kinfocenter selon la plateforme |

#### 15.11.5 Système, stockage amovible, session et diagnostic

| Page native | Paramètres et actions présents | Origine / condition |
| --- | --- | --- |
| **Users** | Avatar, nom, e-mail, mot de passe ; création d’utilisateur standard/administrateur ; suppression avec conservation/effacement des fichiers ; enrôlement d’empreintes si pris en charge. | [users](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/users) ; autorisations natives |
| **Autostart** | Applications, scripts et unités systemd ; ajout, activation/désactivation et suppression ; état d’exécution lorsque disponible. Plasma 6.8 permet de désactiver une entrée sans la supprimer. | [autostart](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/autostart) |
| **Background Services** | Modules/services KDED ; filtre en cours/arrêtés ; activation au démarrage, démarrage/arrêt et état selon le service. | [kded](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/kded) |
| **Desktop Session** | Confirmation d’arrêt/redémarrage/déconnexion ; restauration à la dernière session, session enregistrée manuellement ou session vide ; applications ignorées ; redémarrage vers le firmware UEFI si supporté. | [ksmserver](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/ksmserver) |
| **Locations** | Emplacements XDG Bureau, Documents, Téléchargements, Images, Musique, Vidéos et autres dossiers proposés ; choix du chemin. | [desktoppaths](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/desktoppaths) |
| **Date & Time** | Date/heure, fuseau, synchronisation réseau/NTP et options de réglage manuel selon les permissions. | [dateandtime](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/dateandtime) |
| **Region & Language** | Langues ordonnées ; formats régionaux de date, heure, nombres, monnaie, mesures, papier, adresse/téléphone selon les champs proposés ; aperçu et ajout de langues. | [region_language](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/region_language) |
| **Spell Check** | Langue/dictionnaire, corrections et mots ignorés ; options de vérification proposées par Sonnet. | [spellchecking](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/spellchecking) |
| **Login Screen** | Avec Plasma Login Manager : apparence, horloge et wallpaper ; auto-login utilisateur/session, reconnexion après logout, utilisateur/session présélectionnés ou derniers utilisés ; application/réinitialisation des réglages Plasma synchronisés (langue, clavier, écrans, NumLock, fontes, couleurs, curseur, thème). Avec SDDM : thème et options du thème. | [plasma-login-manager](https://github.com/KDE/plasma-login-manager/tree/v6.8.2/src/frontend/kcm) ou [sddm-kcm](https://github.com/KDE/sddm-kcm/tree/v6.8.2) ; choix de la distribution |
| **Screen Locking** | Verrouillage automatique jamais/préréglé/personnalisé ; verrouillage après veille ; délai avant mot de passe, immédiat/personnalisé/jamais ; raccourci ; apparence et wallpaper du lock screen. | [kscreenlocker](https://github.com/KDE/kscreenlocker/tree/v6.8.2/kcm) |
| **Remote Desktop** | Activation et configuration du serveur RDP ; utilisateurs, identifiants et paramètres de connexion proposés. | [krdp](https://github.com/KDE/krdp/tree/v6.8.2/src/kcm) ; paquet optionnel, surface sensible |
| **Software Update** | Vérification et politique de mises à jour, fréquence, notifications et mises à jour hors ligne selon Discover/backend. | [discover](https://github.com/KDE/discover/tree/v6.8.2/kcm) |
| **SMART Status** | État des disques, détails, surveillance ou ignorance d’un avertissement ; liens sauvegarde/partitionnement. **Diagnostic principalement.** | [plasma-disks](https://github.com/KDE/plasma-disks/tree/v6.8.2/src/kcm) |
| **User Feedback** | Niveau de télémétrie Plasma et consultation des données envoyées ; peut être imposé/désactivé par la distribution. | [feedback](https://github.com/KDE/plasma-workspace/tree/v6.8.2/kcms/feedback) |
| **Plasma Renderer** | Backend automatique/OpenGL/logiciel/Vulkan ; profil GL Core ; boucle de rendu Basic/Threaded et forçage. Réglages avancés pouvant casser le bureau. | [qtquicksettings](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/qtquicksettings) |
| **Device Actions** | Actions sur périphériques : nom, icône, commande ; conditions sur interface/type/propriétés avec égalité/contenance et conjonction/disjonction ; ajout/édition/suppression. | [solid_actions](https://github.com/KDE/plasma-desktop/tree/v6.8.2/kcms/solid_actions) |
| **Device Auto-Mount** | Montage automatique global ; montage des médias connus/nouveaux selon les choix ; activation et comportement par périphérique ; oubli d’un périphérique. | [solid-device-automounter](https://github.com/KDE/plasma-desktop/tree/v6.8.2/solid-device-automounter) |
| **About this System / Info Center** | Distribution, versions, CPU, mémoire, GPU, Wayland, EGL/GLX/Vulkan/OpenCL/VA-API, EDID, réseau, USB, capteurs, interruptions, blocs, Samba, énergie et sécurité firmware. **Lecture/diagnostic, pas paramètres à reproduire.** | [kinfocenter](https://github.com/KDE/kinfocenter/tree/v6.8.2/kcms) ; pages conditionnelles |

**Pages supplémentaires non garanties par le profil de référence** : Printers (`print-manager`), Online Accounts, KDE Connect, Vaults, Firewall, GTK Configuration, drivers propriétaires, modules de distribution et KCM d’applications. Islansia doit les découvrir dynamiquement ; il ne doit ni conclure qu’elles sont absentes de KDE ni prétendre qu’elles sont toujours installées.

### 15.12 Catalogue denial Settings — application native

**Source de vérité** : dépôt [`denialwm/denial`](https://github.com/denialwm/denial), branche `main` consultée le 30 octobre 2026, à épingler par commit avant implémentation. L’application native est [`denial-settings`](https://github.com/denialwm/denial/tree/main/plugins/denial_desktop/lib/src/settings), processus Flutter/Wayland distinct du compositeur. Rust conserve l’autorité de persistance de `settings.json`. Le projet étant en beta publique, les pages ci-dessous décrivent le code consulté, pas une API stable.

> **Version de schéma** : la documentation d’architecture contient encore des exemples `version: 10`, alors que le SDK consulté expose `ShellSettings.schemaVersion = 28`. Ne jamais choisir l’un des deux au hasard : lire la constante du commit épinglé et appliquer sa migration (#160).

| Page | Tous les groupes de paramètres/actions relevés |
| --- | --- |
| **You** | Photo de profil PNG/JPEG/WebP/GIF/BMP de moins de 16 Mio ; avatar par défaut ; nom d’affichage ; retour au nom du compte. |
| **Appearance — base** | Thème clair/sombre/sans préférence ; accent issu du wallpaper ou couleur personnalisée ; police système/installée ; échelle d’arrondi ; bordure de fenêtre active ; opacité des fenêtres actives/inactives ; thème et taille du curseur ; import/suppression d’un ZIP de curseur ; autorisation des curseurs fournis par les applications ; theming des applications compatibles, actuellement Kitty. |
| **Appearance — matériau** | `Off`, `Blur`, `Glass` ; qualité du blur ; opacité des panels/cards ; seuil d’opacité minimale des pixels pris en compte par le blur ; réglages Glass détaillés ci-dessous. |
| **Language** | `System default`, `English`, `Simplified Chinese`. |
| **Keyboard** | Layouts et variantes XKB ; options XKB ; délai et taux de répétition ; `Super+Space` layout suivant, `Shift+Super+Space` précédent. |
| **Touchpad** | Vitesse du pointeur souris ; tap-to-click ; vitesse de défilement ; vitesse du swipe en scrolling layout ; natural scrolling. Page conditionnée par le matériel. |
| **Shortcuts** | Ajout, édition, suppression ; action denial, application, programme avec arguments ou commande shell ; validation par le compositeur et détection de conflit ; raccourcis clavier et gestures trois/quatre doigts. |
| **Environment** | Variables globales ou par application ; ajout/remplacement ou suppression d’une variable héritée. Portée : applications lancées par denial uniquement ; ne modifie ni XDG autostart, ni systemd, ni D-Bus, ni denial lui-même. |
| **Animations** | Fermeture `Explosion`, `Implode`, `Fade`, `None` ; vitesse des animations ; `panel travel` ; animation du lock screen. |
| **Layout** | `Stacking`, `Tiling (dwindle)`, `Scrolling` ; pas de redimensionnement clavier ; conservation des tailles lors des swaps ; vitesse et direction de `Super + mouse wheel` ; workspaces on/off, nombre, orientation ; position, moniteurs et épaisseur de la system bar ; minimisation `Desktop`/`Off-screen` ; espacement des fenêtres maximisées ; bord et largeur du clipboard tray dans le modèle courant. |
| **Overlays** | Launcher, dashboard, notifications et HUD : activation, ouverture au survol du bord, placement, largeur, hauteur et distance au bord. |
| **Lock Screen** | Wallpaper système ; dimming ; blur ; taille de l’horloge ; affichage CPU/GPU/batterie/température. |
| **Fingerprint** | Choix du doigt, enrôlement, progression et gestion/suppression proposée ; autorisation élevée demandée par le mécanisme natif. Islansia ne capte ni ne stocke le mot de passe. Page conditionnée par le matériel et fprintd. |
| **Audio** | Volume de sortie principal ; volumes par application ; rafraîchissement des données. |
| **Displays** | Activation ; disposition, position et écran principal ; résolution, refresh rate, rotation, échelle ; VRR ; axe du scrolling layout par moniteur ; luminosité et software dimming ; confirmation avec restauration automatique. |
| **Network** | Wi-Fi on/off, scan, réseaux disponibles, mot de passe via le flux natif, connexion/déconnexion et état. |
| **Bluetooth** | Radio, adaptateur, découverte, appareils appairés/disponibles et connexion. |
| **Power** | Action du bouton ; verrouillage, DPMS et suspension automatiques avec délais ; mode de suspension ; informations batterie UPower ; charge start/stop ou limite optimisée selon support ; santé, cycles, capacité, puissance, voltage, température et temps restant. |
| **Developer** | Workspace Flutter ; live development ; auto reload, hot reload, hot restart ; build optimized ; revert last working ; restore official UI ; diagnostics et VM service. Actions grisées si les outils absents (#180). |
| **About** | Informations statiques ; aucun paramètre fonctionnel à répliquer. |

#### 15.12.1 Valeurs par défaut et bornes utiles à l’adaptateur

Ces valeurs décrivent le SDK consulté ; elles ne doivent pas être réinjectées dans une installation qui aurait évolué.

| Domaine | Valeurs par défaut / bornes confirmées |
| --- | --- |
| Appearance | `preferDark` ; accent `custom` `0xff6b3f73` ; police `''` ; `cornerRadiusScale = 0.5` ; `panelOpacity = 0.5` ; `cardOpacity = 0.4421052631578947` ; `Glass` ; blur `good` ; seuil `0.19` ; theming applications activé ; bordure active activée ; opacités active/inactive `1` ; curseur `bibata_modern_ice` ; curseurs clients autorisés. |
| Animations | `windowCloseEffect = implode` ; `durationScale = 1` ; `panelTravel = 32` ; lock screen animé. |
| Layout | `stacking` ; pas clavier `'2%'` ; conservation des tailles activée ; vitesse molette `1` dans `0.25..4` ; direction haut `left` ; workspaces activés, `4` par défaut dans `2..9`, orientation horizontale ; barre `top`, toutes sorties (`[]`), épaisseur `33` ; `maximizePadding = 8` ; minimisation `offscreen` ; clipboard tray `bottom`, étendue `160` dans `100..300`. |
| Overlays | Launcher `center`, `730×200`, marge `8` ; dashboard `bottomLeft`, `420×740`, marge `8` ; notifications `bottomRight`, `410×640`, marge `10` ; HUD `bottomCenter`, `350×74`, marge `10`. Hauteur minimale du launcher `200`. |
| Lock Screen | Wallpaper système activé ; `dimAmount = 0.24` ; `blurRadius = 8` ; `clockScale = 1` ; statut système affiché. |
| Power | Bouton `powerOff` ; choix `suspend`, `hibernate` si disponible, `dpms`, `powerOff` ; lock idle activé à `16 min` ; DPMS activé à `15 min` ; suspend idle désactivé à `30 min` ; délais idle `1..120 min` ; mode `deep`, choix limités aux modes `s2idle`/`shallow`/`deep` réellement supportés. |

#### 15.12.2 Glass — paramètres complets du SDK consulté

| Paramètre | Défaut | Bornes |
| --- | ---: | ---: |
| `appearance` | `dark` | apparences publiées par le SDK |
| `opacity` | `0.4` | `0..1` |
| `windowOpacity` | suit `opacity` | `0..1` |
| `appPanelOpacity` | suit `opacity` | `0..1` |
| `blurSigma` | `10` | `0..30` |
| `quality` | `1` | `0.25..1` |
| `thickness` | `25` | `4..48` |
| `refraction` | `0.2` | `0..1` |
| `dispersion` | `0` | `0..1` |
| `saturation` | `1` | `0.5..2` |
| `tintStrength` | `0.1` | `0..0.4` |
| `brightness` | `0` | `-0.2..0.2` |
| `lightAngle` | `50` | `0..360` |
| `lightIntensity` | `1` | `0..1.5` |
| `edgeStrength` | `1` | `0..1.5` |
| `bevelWidthScale` | `1` | `0.25..3` |
| `refractionDepthScale` | `1.1` | `0.25..3` |
| `rimWidth` | `1` | `0.5..6` |
| `rimFalloff` | `1.1` | `0.1..3` |
| `oppositeLightStrength` | `0.8` | `0..1.5` |

Sources : [`shell_settings.dart`](https://github.com/denialwm/denial/blob/main/packages/denial_flutter_sdk/lib/src/settings/shell_settings.dart), [`glass_configuration.dart`](https://github.com/denialwm/denial/blob/main/packages/denial_flutter_sdk/lib/src/theme/glass_configuration.dart), pages [`Settings`](https://github.com/denialwm/denial/tree/main/plugins/denial_desktop/lib/src/settings/widgets). Islansia ouvre ces pages ou utilise l’interface native versionnée ; il ne duplique pas ces écritures dans sa propre boucle de thème.

### 15.13 Catalogue pleamar-wm — centre de contrôle et configuration

**Pas d’application Settings autonome trouvée.** Le projet fournit un centre de contrôle intégré à la scène : `pleamar-wm control`, raccourci `Super+I`. Les pages visibles couvrent notamment le **layout par moniteur**, le **Dock** et la **gestion des touches**. La configuration complète réside dans `~/.config/pleamar/` : `session.conf`, `keys.conf`, `autostart`, `wm/session.plm` et `shells/`. Sources : [`README`](https://github.com/k4ditano/pleamar-wm), [`config.example`](https://github.com/k4ditano/pleamar-wm/blob/main/config.example), [`src/config.rs`](https://github.com/k4ditano/pleamar-wm/blob/main/src/config.rs), [`control/control.plm`](https://github.com/k4ditano/pleamar-wm/blob/main/control/control.plm). Version/commit à épingler ; le commit `c7776d4323df` était disponible lors de cette passe.

```text
monitor NAME WxH@HZ|preferred|highest
  [at X,Y] [scale S] [transform 90|180|270] [vrr] [off]

layout MONITOR|* leader|leader-right|columns|rows|grid|
       scrolling|marea|fractal|free

dock APP...
dock-style hide on|off
           magnify on|off
           dots on|off
           into on|off
           size 32..72
           side bottom|left|right

blur passes 1..6
     offset 0.5..8
     noise 0..0.5
     saturation 0..3
     brightness 0..3
     menus on|off
     menus-ignorealpha 0..1

window app=NAME|title=TEXT
       [float] [size WxH] [monitor N|NAME]
       [workspace N] [private] [frame=own|ours]

keyboard layout L variant V options O repeat RATE delay MS
pointer accel flat|adaptive speed -1..1
touchpad accel flat|adaptive speed -1..1
         natural on|off tap on|off dwt on|off

idle off-after SECONDS
phone lock COMMAND|none
phone output on|off
agent on|off
agent pace default|fast|instant
a11y on|off
a11y reader /chemin/absolu
terminals off
```

| Domaine | Paramètres et précisions |
| --- | --- |
| Moniteurs | Nom, mode explicite ou `preferred`/`highest`, position, échelle, rotation, VRR et désactivation. Quatre moniteurs maximum dans les limites annoncées du projet. |
| Layout | Choix global `*` ou par moniteur : `leader`, `leader-right`, `columns`, `rows`, `grid`, `scrolling`, `marea`, `fractal`, `free`. |
| Dock | Applications épinglées ; auto-hide, magnification, indicateurs `dots`, mode `into`, taille `32..72`, côté `bottom`/`left`/`right`. Défauts du code : `hide=false`, `magnify=false`, `dots=true`, `into=false`, `size=44`, `side=bottom`. |
| Blur | Passes, offset, bruit, saturation, luminosité, activation sur menus et seuil `menus-ignorealpha`. |
| Window rules | Sélection `app=` ou `title=`, float, taille, moniteur, workspace, confidentialité et décorations `own`/`ours`. |
| Entrées | Layout/variant/options XKB, répétition et délai ; accélération/vitesse souris et touchpad ; natural scrolling, tap-to-click et désactivation pendant la frappe. |
| Session et téléphone | Extinction après idle ; commande de verrouillage du téléphone ou `none` ; sortie téléphone. |
| Surfaces sensibles | `agent`, `pace`, `a11y` et lecteur d’accessibilité ; jamais activés silencieusement par Islansia (#169). |
| Touches | Raccourcis dans `keys.conf` et page Keys du centre de contrôle ; conflits et validation à tester sur la version épinglée. |
| Héritage | Certaines valeurs absentes de `session.conf` peuvent venir de la configuration Hyprland : moniteurs, `kb_layout`, `accel_profile`, `sensitivity`. L’UI doit afficher leur origine (#164). |

**Limites amont à conserver dans toutes les routes** : jusqu’à 16 fenêtres et 4 moniteurs ; écrans tactiles/tablettes sur le bureau et drag hors de la scène du WM encore non supportés dans le README (#162–163). Islansia ne doit pas maquiller ces limites par des toggles sans effet.

### 15.14 Paramètres Islansia — schéma fonctionnel proposé

Cette sous-section est une **spécification à implémenter**, pas la description d’options déjà livrées. Les clés sont stables côté modèle, indépendantes du moteur de rendu. Chaque réglage possède : valeur par défaut, type, bornes, portée (`global`, `output`, `profile`, `instance`), nécessité ou non d’un redémarrage, comportement dégradé et version de schéma. Les valeurs dangereuses sont bornées et la géométrie est toujours réinitialisable.

#### 15.14.1 Île / bulle

| Groupe | Paramètres modifiables |
| --- | --- |
| Activation et sorties | Île activée ; sortie principale, liste de sorties ou toutes ; politique lors du hotplug ; profil par écran. |
| Attache | `attached`, `detached`, `auto` ; bord `top`/`bottom`/`left`/`right` ; alignement début/centre/fin ; ancrage à une zone sûre ou à un panneau connu. |
| Géométrie | Marge du bord, marge latérale, décalages X/Y ; largeur compacte/minimale/maximale, hauteur compacte et étendue ; largeur maximale responsive ; rayon, épaisseur de bordure et padding interne. |
| Zone sûre | Respect des zones exclusives, panneaux et encoches logiques ; `safe-area` automatique ou marge manuelle ; aucune zone exclusive par défaut ; option dockée séparée si l’adaptateur la supporte. |
| Apparence | Fond/opacité, blur ou matériau simplifié, couleur de bordure, ombre, contraste renforcé ; thème rapide par tokens, sans réécriture de fichiers. |
| Interaction | Ouverture au clic/survol/raccourci ; délai de survol ; fermeture par Échap, clic extérieur ou perte de focus ; navigation clavier ; gestes seulement si supportés. |
| Masquage | Plein écran : conserver, masquer ou réduire ; verrouillage : masqué par défaut ; auto-hide et délai ; comportement pendant capture/partage d’écran. |
| Modes | Modes disponibles et ordre ; durée des notifications temporaires ; retour au mode compact ; mémorisation ou non du dernier mode. |
| Animation | Activation, échelle de durée, ressort, travel, parallaxe ; `reducedMotion` global ; aucun mouvement infini obligatoire. |
| Spectre | Activation, bandes, gain, lissage, sensibilité, fréquence plafonnée à 60 Hz, couleurs fixes/thème ; arrêt quand invisible ou sans audio. |

#### 15.14.2 Dock, panneaux, launcher et widgets

| Groupe | Paramètres modifiables |
| --- | --- |
| Dock — placement | Activé ; sorties ; bord ; alignement ; longueur ; marges ; taille des icônes ; espacement ; rayon ; opacité/blur ; comportement en plein écran. |
| Dock — contenu | Cinq sections conservées ; ordre des sections et applications ; épinglés ; applications récentes/en cours ; indicateurs ; séparateurs ; actions du clic/molette/clic droit. |
| Dock — confort | Auto-hide, délai de masquage/révélation, zone sensible ; magnification et intensité ; `reducedMotion` ; restauration de l’ordre par défaut. |
| Panneaux | Gauche/droit activés ; sortie, bord, largeur/hauteur, marges, rayon ; widgets et ordre ; ouverture attached/floating ; clic extérieur ; superposition ou zone exclusive seulement si choisie. |
| Launcher | Activé ; position et dimensions ; nombre maximal de résultats ; sources applications/jeux/commandes/fichiers/plugins ; préfixes ; historique et fréquence ; commandes sensibles désactivées par défaut. |
| Widgets | Activation par instance, sortie, panneau, ordre et taille ; intervalle de rafraîchissement borné ; cache hors ligne ; visibilité au verrouillage ; remise à zéro d’une instance. |
| Presets | Présets globaux et par wallpaper ; import/export sans code exécutable ; aperçu avant application ; restauration de la disposition précédente. |

#### 15.14.3 Thème, couleurs, média et paroles

| Groupe | Paramètres modifiables |
| --- | --- |
| Color Engine | Moteur interne ou externe validé ; source wallpaper/couleur/preset ; mode clair/sombre/auto ; contraste ; saturation/chroma bornés ; palette d’accent ; tokens par surface. |
| Matériaux | Opaque/blur/glass selon capacités ; qualité du blur ; opacité ; bruit, saturation et luminosité ; profil de performance ; mode contraste élevé. |
| Thèmes | Galerie ; création/édition ; import/export ; cibles d’application ; preview et diff ; transitions ; rollback ; aucune commande exécutable dans un template (#176). |
| Média | Activation ; sélection automatique/manuelle du lecteur ; ordre de priorité ; contrôles autorisés ; scrub si `CanSeek` ; pochettes et cache ; comportement à la disparition du lecteur. |
| Paroles | Activation ; provider LRCLIB/local ; langue de recherche éventuelle ; synchronisées/simples ; cache, TTL et quota ; masquage au verrouillage ; effacement du cache. |
| Audio/CAVA | Activation ; source ; nombre de bandes ; fréquence maximale ; gain, bruit et lissage ; sensibilité ; arrêt en silence/invisibilité ; visualisation indépendante du domaine de thème lent. |

#### 15.14.4 Confidentialité, sécurité et extensibilité

| Groupe | Paramètres modifiables |
| --- | --- |
| Presse-papiers | Historique on/off ; nombre/TTL ; texte seulement par défaut ; exclusions d’applications et contenus sensibles ; pause privée ; effacement à la déconnexion/verrouillage ; action tout effacer. |
| Verrouillage | Média, notifications, widgets et paroles masqués par défaut ; exceptions explicites et minimales ; aucune action sensible sans déverrouillage. |
| `Super+B` | Inclure versions, capacités et logs techniques ; exclusion des chemins personnels, titres, paroles, secrets et contenus ; aperçu avant copie/export. |
| Plugins | Sources ; installé ≠ activé ; activation ; version épinglée ; permissions/capacités déclarées ; paramètres par plugin ; mise à jour manuelle par défaut ; désactivation et purge des données séparées. |
| Mods | Désactivés en Safe Mode ; compatibilité core ; ordre et conflits ; aperçu des fichiers/points d’extension ; restauration du core ; confiance clairement affichée. |
| Réseau | Providers autorisés ; proxy système ; timeouts ; quotas ; mode hors ligne ; aucune télémétrie Islansia par défaut. |
| Autorisations natives | Liens vers Polkit, fprintd, NetworkManager, BlueZ, portail de capture ; Islansia ne conserve aucun mot de passe et n’active jamais agent/a11y/remote sans consentement séparé. |

#### 15.14.5 Compositeur, système, accessibilité et secours

| Groupe | Paramètres modifiables |
| --- | --- |
| Adaptateur | `auto` ou cible explicite parmi Hyprland, KDE Plasma/KWin, denial, pleamar-wm ; état des capacités ; réinitialisation de la détection ; fonctions dégradées visibles. |
| Workspaces | Source native détectée ; noms et ordre seulement via l’autorité du compositeur ; zones de drop et hystérésis ; comportement si aucun workspace adjacent. |
| Capture | Désactivée par défaut hors fonction explicite ; protocole/portail choisi automatiquement ; sortie et durée ; indicateur visible ; arrêt immédiat. |
| Profils | Profil par défaut ; création, duplication, activation et retour ; tweaks autorisés par profil ; actions privilégiées confirmées ; aucune modification RT PipeWire. |
| Accessibilité | Réduction des animations ; contraste ; taille de texte ; focus visible ; navigation clavier ; libellés sémantiques ; alternatives aux gestes et au survol. |
| Performance | Qualité globale ; fréquence maximale ; blur/ombre/spectre ; suspension des widgets invisibles ; statistiques de diagnostic sans promesse de FPS. |
| Générations | Nombre conservé ; restauration ; export du manifeste ; état partiel ; validation avant bascule ; aucune restauration automatique BTRFS/snapper. |
| Safe Mode | Réparation de la dernière génération ; démarrage sans plugins/mods ; réinitialisation géométrie/thème ; roue de secours seulement sans configuration existante. |
| Mises à jour | Vérification et fréquence ; notification ; téléchargement/installation manuels par défaut ; notes de version ; rollback ; aucune mise à jour automatique des mods/plugins. |
| Diagnostic | Niveau de log non sensible ; état des services ; test de capacités ; export `Super+B` filtré ; purge des caches par domaine. |


## 16. Finitions et qualité

### Uniformité

- Cohérence totale GUI / TUI / UI / UX : même langage visuel partout (springs, tokens du Color Engine, règle des tailles en %).

### Stabilité

- Suppression des bugs et failles connues (le §13 est la checklist obligatoire de chaque release).
- Tests approfondis avant chaque release ; objectif : système le plus stable et le moins bugué possible.
- Stratégie de secours à 3 niveaux : fallback N1 (marea-plm figée si aucune configuration préexistante, sinon restauration) → générations atomiques → snapshots BTRFS/snapper restaurés **manuellement par l'utilisateur** (risque #101).

### CI/CD

- GitHub Actions : compilation automatique, tests, release ; **build reproductible**.
- Branches : `/dev` (développement) → `/projet` (versions stables publiques) ; une release ne part que de `/projet`.

### Accessibilité

- Contrastes AA/AAA (garde-fou luminance via MCU `contrast`, §14.6), navigation clavier complète, polices ajustables **et changeables**, option « réduire les animations ».

### Documentation

- Aide contextuelle **F1** intégrée dans Paramètres (FR/EN).
- README complet, tutoriels, `COMPATIBILITY.md`, `RESTORE.md` (procédure de restauration Safe Mode / générations / snapshots).

## 17. Choix alternatifs et conséquences

Le choix retenu reste celui des sections précédentes. Une alternative n’est adoptée qu’après mise à jour du schéma, des tests, des risques et des deux documents ; elle ne doit jamais devenir un deuxième chemin implicite maintenu par moitié.

| Sujet | Choix de référence | Alternatives possibles | Avantages | Défauts / coûts | Risques liés |
| --- | --- | --- | --- | --- | --- |
| Ancrage de l’île | `auto` : layer-shell si disponible, géométrie safe-area | Fenêtre ordinaire toujours au-dessus ; panneau docké avec zone exclusive | Repli plus large ; docké peut être très stable | Fenêtre ordinaire non fiable au plein écran/focus ; zone exclusive déplace le bureau | #136–140, #161 |
| Position | Collé ou détaché configurable par sortie | Presets uniquement ; géométrie entièrement libre | Presets simples et testables ; liberté maximale pour utilisateurs avancés | Moins de personnalisation ou davantage d’états invalides | #138–140 |
| Multi-écrans | Une instance logique par sortie choisie | Une seule île principale ; duplication sur toutes les sorties | Moins de charge ou meilleure disponibilité | Média/état dupliqué, focus et hotplug complexes | #138–139 |
| Blur / glass | Matériau progressif avec repli opaque | Blur uniquement ; glass maximal partout | Plus rapide ou rendu plus spectaculaire | Perte de style ou coût GPU/lisibilité élevé | #142–143 |
| Color Engine | Rust + tokens OKLCH | `matugen` seul ; `wallust` seul ; scripts par application | Moins de code ou écosystème de templates | Deux pipelines de couleurs, contrastes moins contrôlés, dépendance externe | #175–176 |
| Domaine rapide | Tokens en mémoire ≤60 Hz | Réécrire les configs à chaque frame ; tout figer à 1 Hz | Simplicité apparente ou économie | Reloads/disque ou animation saccadée ; seconde route à éviter | #144 |
| Audio réactif | CAVA → bandes normalisées | FFT Rust native ; PCM du lecteur ; aucune réaction | Moins de dépendances ou données plus précises | Nouveau DSP à tester ; PCM spécifique au lecteur ; perte visuelle | #142, #144 |
| Média | MPRIS uniquement | APIs Spotify/lecteurs spécifiques ; contrôle par touches simulées | Fonctions supplémentaires pour un lecteur | Fragile, comptes/permissions, duplication et injection de touches | #145–146 |
| Paroles | LRCLIB + cache + repli non synchronisé | Fichiers LRC locaux ; autre API ; aucune paroles | Hors ligne ou catalogue différent | Métadonnées, licences, quotas et disponibilité variables | #147–148, #179 |
| Workspaces | Adaptateur natif, une autorité | `ext-workspace-v1` générique ; IPC seul ; simple liste statique | Portabilité ou simplicité | Protocole absent, divergence d’état, fausse UI | #172 |
| Presse-papiers | ext-data-control, fallback wlr, sinon désactivé | Historique via portail/application ; pas d’historique | Meilleure confidentialité ou fonction ailleurs | Protocole absent, permissions, surface sensible | #149–150, #171 |
| Capture | ext-image-copy-capture, fallback conditionnel ou portail | wlr-screencopy seul ; portail seul ; capture permanente | Compatibilité ou consentement uniforme | Dialogues répétés, protocole absent, coût et vie privée | #170 |
| Plugins | Activation explicite et versions épinglées | Tout faire en core ; plugins de confiance uniquement ; store auto-update | Stabilité ou développement rapide | Moins d’extensibilité ; code privilégié ; mise à jour surprise | #154–157 |
| Mods | Points d’extension déclarés | Patchs directs du core ; thèmes seuls sans mods | Personnalisation totale ou maintenance minimale | Conflits et upgrades cassés, ou possibilités limitées | #156 |
| Paramètres | Application Islansia + liens natifs | Répliquer tous les KCM/settings ; édition texte seule | Interface unifiée ou moins de GUI | Dette énorme, divergences et doubles autorités ; moins accessible | #158–160, #166 |
| KDE | Scripting/API natifs et restauration complète | Global Theme ; édition directe de `plasma-org.kde.plasma.desktop-appletsrc` | Application rapide d’un look | Layout destructeur ou fichier réécrit sous plasmashell | #165–167 |
| denial | Application native/API Rust | Réécriture directe de `settings.json` ; réimplémentation du shell | Moins d’IPC ou intégration visuelle | Mutations perdues, schéma incompatible, layer-shell absent | #158–161 |
| pleamar-wm | Fichiers versionnés + centre de contrôle | Hériter silencieusement de toute la config Hyprland ; modifier le code amont | Moins de duplication ou fonction sur mesure | Origine ambiguë, fork coûteux, limites amont | #162–164 |
| Notifications | Réutiliser le service natif quand possible | Daemon Islansia complet ; aucun centre | Historique et UI cohérents ou moins de code | Doublons, DND incompatible, verrouillage et confidentialité | #150 |
| Secours | Génération utilisateur puis fallback minimal | Réinitialisation complète ; roue de secours riche ; redémarrage du compositeur | Retour rapide à un état connu | Perte de configuration, plus de bugs, interruption de session | #151–153 |
| Mises à jour | Manuelles, diff, génération et rollback | Canal `main` en continu ; auto-update de tout | Correctifs rapides | Régressions non contrôlées et code non relu | #157, #174 |
| Performance | Mesures par scène et profils non destructifs | Tweaks système agressifs ; aucun budget | Gains possibles ou simplicité | Instabilité, audio dégradé, consommation et absence de détection des lenteurs | #142, #178 |

## 18. Limitations du projet et anti-choix

### 18.1 Limitations à assumer publiquement

1. **Pas d’universalité Wayland.** Un adaptateur ne peut offrir que les protocoles et IPC réellement publiés ; le nom du compositeur ne suffit pas.
2. **Quatre cibles principales, pas quatre niveaux identiques.** Hyprland et KDE peuvent être mieux intégrés ; denial reste dégradé pour un shell externe sans layer-shell ; pleamar-wm reste lié à une version jeune et à ses limites.
3. **Pas de parité pixel-perfect entre moteurs.** Les primitives de blur, texte, springs, ombres, GPU et arrondis diffèrent. La parité exigée est fonctionnelle et mesurable, pas une identité visuelle absolue.
4. **Pas de garantie de performance issue des benchmarks amont.** Les chiffres doivent être mesurés avec Islansia, par GPU, nombre d’écrans, échelle, scène et version.
5. **Multi-écrans et échelle fractionnaire.** Hotplug, sorties disparues, HDR/VRR et coordonnées mixtes restent des cas de tests obligatoires, jamais des acquis par défaut.
6. **NVIDIA et GPU variés.** Le support dépend des pilotes, du compositeur, de Qt/wgpu et des protocoles ; aucune promesse unique de blur/capture.
7. **pleamar-wm.** Limites amont de 16 fenêtres et 4 moniteurs ; tactile et drag hors scène non supportés selon le README consulté.
8. **denial.** Schéma et API évolutifs ; application Settings et compositeur doivent rester synchronisés ; certaines fonctions Developer sont conditionnelles.
9. **KDE.** Les KCM varient avec paquets, matériel et distribution ; un Global Theme avec layout peut détruire la disposition ; la restauration doit être testée après hotplug.
10. **Quickshell.** Les plugins QML/JS sont du code utilisateur de confiance ; il n’existe pas de sandbox équivalente à celle revendiquée par une VM dédiée.
11. **pleamar.** L’isolation et les permissions amont restent plus grossières qu’un modèle de capacités fines ; un plugin approuvé n’est pas sans risque.
12. **MPRIS.** Tous les lecteurs ne publient pas position, seek, pochette ou contrôles de manière correcte ; les fonctions sont conditionnelles.
13. **Paroles.** Dépendance au réseau, quotas, métadonnées, disponibilité, licences et synchronisation ; l’absence de résultat est un état normal.
14. **CAVA.** Les bandes sont une visualisation, pas une mesure audio scientifique ni nécessairement le PCM du lecteur affiché.
15. **Presse-papiers.** Historique impossible sans protocole compatible ; toujours potentiellement sensible, même avec filtres.
16. **Verrouillage.** Islansia ne remplace pas le session-lock natif ; les données privées restent masquées et les contrôles limités.
17. **Paramètres natifs.** Islansia ne reproduit pas tout System Settings, denial Settings ou le centre pleamar-wm ; il ouvre l’autorité native ou utilise une API validée.
18. **Opérations privilégiées.** Polkit, NetworkManager, fprintd, énergie et capture dépendent du système ; aucun mot de passe n’est stocké et certaines opérations restent impossibles.
19. **Rollback.** Une génération Islansia ne restaure ni le système de fichiers complet, ni les bases NetworkManager, ni un snapshot BTRFS/snapper.
20. **Accessibilité.** Une UI graphique riche exige un travail continu sur clavier, focus, lecteur d’écran, contraste et réduction des mouvements ; le survol seul n’est jamais suffisant.
21. **Langues.** Les catalogues anglais servent de repères techniques ; la traduction et les layouts doivent être testés, notamment avec textes longs et RTL si supporté.
22. **Plugins et mods.** La compatibilité ne peut être garantie que pour une version d’API et des combinaisons testées ; le Safe Mode doit pouvoir tous les exclure.
23. **Tests matériels.** Bluetooth, empreintes, batterie, tablette, multi-GPU et téléphone ne peuvent pas être certifiés uniquement par CI virtuelle.
24. **Inspirations.** Un projet listé n’est ni une dépendance, ni une preuve de licence compatible, ni du code à copier automatiquement.
25. **Zéro erreur impossible à garantir.** La seconde passe réduit les incohérences documentaires ; seuls les tests reproductibles et une matrice de support peuvent établir l’état d’une implémentation.

### 18.2 Choix nettement pires à refuser

| Anti-choix | Pourquoi il est pire | Route correcte |
| --- | --- | --- |
| Supporter « tous les WM » dès le MVP | Matrice non testable et support fictif | Quatre cibles, capacités et niveaux explicites (#173) |
| Utiliser une fenêtre always-on-top pour imiter layer-shell | Focus, plein écran, verrouillage et géométrie incorrects | Mode dégradé honnête ou layer-shell (#161) |
| Appliquer un Global Theme KDE complet pour changer les couleurs | Peut remplacer panneaux/docks/widgets | Tokens/couleurs ciblés, layout séparé (#165) |
| Réécrire directement les configs denial ou Plasma pendant leur exécution | Double autorité, mutations perdues, état incohérent | API/IPC/application native et sauvegarde (#158, #167) |
| Activer agent, a11y, RDP ou injection pour déboguer silencieusement | Surface de contrôle étendue sans consentement | Désactivé par défaut, accord séparé et indicateur (#169) |
| Exécuter du code téléchargé par un thème/plugin | Exécution arbitraire avec les droits utilisateur | Données déclaratives, revue et version épinglée (#174–176) |
| Présenter QML comme sandboxé | Faux sentiment de sécurité | Code de confiance, processus séparés quand possible (#154) |
| Présenter la VM pleamar comme permission système complète | Les capacités amont restent grossières | Afficher la portée réelle (#155) |
| Faire du polling IPC à 60 Hz | Charge permanente et états obsolètes | Événements, cache et resynchronisation (#172) |
| Réécrire le thème ou Hyprland à chaque frame | Disque, reloads et boucles | Tokens mémoire + domaine lent séparé (#144) |
| Installer toutes les inspirations en dépendances | Surface d’attaque et maintenance ingérables | Étude ciblée, dépendance minimale et licence vérifiée (#174) |
| Forker chaque amont pour corriger un détail | Divergence permanente et correctifs non suivis | Contribution, adaptateur ou extension limitée |
| Utiliser `main` non épinglé en production | Build et comportement non reproductibles | Version/commit et lockfile |
| Restaurer automatiquement un snapshot système | Perte possible de données hors Islansia | Rollback de génération Islansia uniquement |
| Appliquer automatiquement des correctifs PipeWire/RT/gouverneur | Régressions système et audio | Diagnostic, confirmation et rollback (#178) |
| Stocker mots de passe Wi-Fi, sudo ou jetons dans Islansia | Fuite et duplication de secrets | Services natifs/Polkit, aucune rétention |
| Logger titres, paroles, presse-papiers et chemins dans `Super+B` | Rapport de debug devenu rapport privé | Redaction et allowlist (#177) |
| Laisser les caches illimités | Disque rempli et données conservées | TTL, quota et purge (#179) |
| Marquer un risque « corrigé » sans test de reproduction | Documentation optimiste et bug persistant | Preuve, version, matrice et statut limité |
| Réécrire les termes/sections d’origine sans raison technique | Perte de traçabilité et divergences pleamar/QS | Modifications ciblées et changelog |

## 19. Projets utiles comme inspirations — sans fork systématique

| Projet | Ce qu’il faut étudier | Ce qu’il ne faut pas en déduire |
| --- | --- | --- |
| [Quickshell — documentation et exemples](https://quickshell.org/) | Cycle de vie QML, surfaces Wayland, services et patterns du moteur plan B | Que tous les compositeurs ou plugins partagent les mêmes capacités |
| [DMS / dux-shell](https://github.com/duxlabs-dev/dux-shell) | Séparation shell/services, diagnostic, intégration multi-compositeurs et empaquetage | Reprendre l’ensemble du shell ou ses dépendances |
| [Noctalia](https://github.com/noctalia-dev/noctalia) et [plugins](https://docs.noctalia.dev/noctalia/plugins/) | Manifestes, sources, activation explicite, réglages de plugins, compatibilité et modes d’update | Que son API ou son moteur actuel soit interchangeable avec Islansia |
| [Caelestia](https://github.com/caelestia-dots/shell) | Continuité des formes, transitions et organisation visuelle | Copier les assets/animations sans licence ni tests de performance |
| [end-4/dots-hyprland](https://github.com/end-4/dots-hyprland) | Parcours d’installation, diagnostic, secours Hyprland et richesse des réglages | En faire un fallback universel hors Hyprland |
| [ashell](https://github.com/MalpenZibo/ashell) | Architecture Rust/iced et intégration Wayland pour l’app Paramètres pleamar | Que layer-shell iced fonctionne pareil sur chaque cible |
| [COSMIC Settings](https://github.com/pop-os/cosmic-settings) et [COSMIC Epoch](https://github.com/pop-os/cosmic-epoch) | Organisation de réglages Rust/iced et services système | Introduire la stack COSMIC complète |
| [KDE System Settings](https://github.com/KDE/systemsettings/tree/v6.8.2) | Recherche, navigation, dépendances conditionnelles et KCM natifs | Réécrire les KCM dans Islansia |
| [KWin Scripting](https://develop.kde.org/docs/plasma/scripting/) | Automatisation KWin et gestion des fenêtres | Une API stable sans tests par version |
| [boring.notch](https://github.com/TheBoredTeam/boring.notch) | Modèle d’interaction notch/média et progression compacte → étendue | Transposer les APIs macOS ou les permissions à Wayland |
| [DynamicNotch](https://github.com/jackson-storm/dynamicnotch) | Capsule flottante sans notch, transitions de rayon et réglages par écran | Copier du Swift ou promettre le même rendu |
| [Atoll](https://github.com/Ebullioscopic/Atoll) | Gestes, configuration des modes et interactions de la bulle | Activer les mêmes accès sensibles sans nécessité |
| [Astal](https://github.com/Aylur/astal) | Services réutilisables et séparation modèle/UI | Ajouter un deuxième framework de shell |
| [SwayNotificationCenter](https://github.com/ErikReider/SwayNotificationCenter) | Centre de notifications, DND et actions | Faire tourner deux daemons de notifications sans arbitrage |
| [mako](https://github.com/emersion/mako) | Notification Wayland minimale comme repli | Garantir les mêmes fonctions d’historique que le centre complet |
| [Walker](https://github.com/abenz1267/walker) ou [Fuzzel](https://codeberg.org/dnkl/fuzzel) | Lancement clavier, recherche et faible latence | Multiplier les launchers actifs par défaut |
| [nwg-shell](https://github.com/nwg-piotr/nwg-shell) | Outils configurables et approche multi-environnement | Supposer que chaque composant est compatible avec les quatre cibles |
| [Stylix](https://github.com/danth/stylix) | Cibles de thème déclaratives et cohérence multi-applications | Introduire Nix comme obligation ou appliquer tous les templates |
| [matugen](https://github.com/InioX/matugen) | Génération Material et templates externes | Remplacer sans mesure le pipeline OKLCH/token |
| [wallust](https://codeberg.org/explosion-mental/wallust) | Backends d’extraction et templates en Rust | Copier un cache/config sans gérer version et migration |
| [Material Color Utilities](https://github.com/material-foundation/material-color-utilities) | Rôles de couleur et contrastes | Considérer qu’un thème généré garantit l’accessibilité |
| [wl-clipboard-rs](https://github.com/YaLTeR/wl-clipboard-rs) et [cliphist](https://github.com/sentriz/cliphist) | Accès presse-papiers Wayland et historique minimal | Stocker tout le contenu sans politique privée |
| [XDG Desktop Portal](https://flatpak.github.io/xdg-desktop-portal/) | Consentement pour capture et intégration sandboxée | Remplacer tous les protocoles natifs par un portail |
| [Nix/Home Manager generations](https://nix-community.github.io/home-manager/) | Idée de générations et retour en arrière déclaratif | Assimiler une génération Islansia à un snapshot système |

**Règle de réutilisation** : lire la licence au commit étudié, conserver les notices, vérifier les assets séparément, préférer une contribution amont ou une interface documentée. Toute copie de code est une décision explicite avec provenance ; aucun projet de cette liste n’est installé par `islansia.sh` sans nécessité et confirmation.

## 20. Plan d’exécution pour une IA — minimiser les erreurs

Cette section est une procédure obligatoire pour l’agent qui implémente ou modifie Islansia. Elle ne remplace pas les tests humains ni la validation sur matériel. L’agent doit travailler par petites étapes vérifiables, conserver les termes du document et ne jamais transformer une hypothèse en fait.

### 20.1 Règles non négociables

1. Lire le document complet, l’audit et le manifeste de versions avant toute modification ; ne pas réécrire l’architecture à partir d’un résumé.
2. Le document pleamar est la source fonctionnelle ; le plan B Quickshell doit rester identique sauf différence de moteur explicitement justifiée.
3. Conserver sections, libellés et décisions existants sauf erreur démontrée, terme faux/obsolète ou simplification qui ne change pas le produit.
4. Ne jamais déclarer « corrigé », « supporté », « sécurisé », « atomique » ou « performant » sans test et preuve associés.
5. Classer chaque risque : confirmé, partiellement confirmé, prévention, non confirmé, obsolète ou absent ; conserver l’historique des IDs.
6. Une source doit correspondre à la version/commit utilisé. Une issue downstream ne devient pas un bug universel ; une erreur réseau n’est pas une source morte.
7. Ne jamais écraser une configuration utilisateur, appliquer un Global Theme avec layout, restaurer un snapshot système ou installer un paquet/plugin/mod sans consentement explicite.
8. Aucun secret, mot de passe, titre, parole, chemin personnel ou contenu de presse-papiers dans les logs et rapports.
9. Ne pas activer agent, accessibilité privilégiée, RDP, injection ou capture pour « tester » sans autorisation séparée.
10. En cas de contradiction : arrêter la modification concernée, documenter les deux sources et choisir la route la plus conservative ; ne pas inventer une troisième règle.

### 20.2 Artefacts que l’agent doit maintenir

- `versions.lock` : moteur, compositeurs, Qt/Rust/Luau, services et commits testés.
- `capabilities.json` : capacités détectées par machine et par compositeur, sans cache présenté comme universel.
- Schéma versionné des paramètres Islansia, migrations et valeurs par défaut.
- Matrice fonctionnalité × compositeur × moteur × niveau de support × test.
- Registre des risques avec IDs stables, sources et dernière vérification.
- Journal des décisions : choix, alternative écartée, raison, conséquences et risques associés.
- Manifeste de génération et inventaire des fichiers modifiés pour le rollback.
- Rapport de validation : commandes, environnement, résultats attendus/obtenus et limites.

### 20.3 Étapes et portes de sortie

| Étape | Travail imposé | Preuve nécessaire avant de continuer |
| --- | --- | --- |
| **0 — Reproduire la base** | Charger les sources épinglées et la configuration de référence ; créer une branche de travail non destructive. | Versions et hashes cohérents ; aucune modification utilisateur. |
| **1 — Détecter** | Identifier OS, session, compositeur, version, GPU, sorties, protocoles, IPC, services et KCM/pages natives. | `capabilities.json` réel, y compris capacités absentes. |
| **2 — Figer le contrat** | Définir modèle de données, `CompositorAdapter`, événements, erreurs, timeouts et comportements dégradés. | Tests de contrat sans UI pour les quatre adaptateurs, avec mocks explicites. |
| **3 — Sécurité d’abord** | Implémenter sauvegarde, générations, Safe Mode, watchdog et démarrage sans plugins/mods. | Tests crash, boucle, config invalide, rollback et absence de config préexistante. |
| **4 — Socle minimal** | Lancer un shell vide et les services Rust ; aucune île ni thème complexe. | Démarrage/arrêt propre, un seul ensemble de processus, logs filtrés. |
| **5 — Géométrie** | Île compacte statique : attach/detach, bord, marges, sorties, safe-area et réinitialisation. | Tests 1/2/4 écrans simulés, hotplug, plein écran, 100–200 %, limites invalides. |
| **6 — Paramètres** | Application Islansia, schéma, validation, migrations, liens natifs ; aucune double autorité. | Chaque contrôle persiste ou signale son indisponibilité ; aucune écriture native directe interdite. |
| **7 — Dock/panels/launcher** | Cinq sections, widgets, ordre, clavier, auto-hide, focus et restauration. | Tests fonctionnels et accessibilité clavier ; widgets invisibles sans minuteur actif. |
| **8 — Thème lent** | Color Engine, presets, import/export, diff et générations ; application par cible. | Crash simulé à chaque étape, état partiel visible, rollback vérifié. |
| **9 — Domaine rapide** | Tokens mémoire, CAVA, spectre et transitions ; séparation absolue du disque. | Aucun write/reload par frame ; fréquence ≤60 Hz ; arrêt quand invisible. |
| **10 — Média/paroles** | MPRIS, identité de piste, seek conditionnel, cache LRCLIB, quotas et verrouillage. | Lecteur disparu, piste changée pendant scrub, 429, offline, instrumental et lock screen. |
| **11 — Intégrations natives** | Hyprland, KDE, denial et pleamar-wm un par un ; ne pas mélanger leurs états. | Matrice par cible, y compris refus explicite des fonctions impossibles. |
| **12 — Extensibilité** | Manifestes, versions, activation, permissions réelles, conflits de mods et Safe Mode. | Plugin malveillant/bloquant testé dans un environnement jetable ; aucune sandbox fictive. |
| **13 — Confidentialité** | Presse-papiers, capture, rapports, caches, verrouillage et Polkit. | Tests de fuite sur champs interdits et purge des données. |
| **14 — Performance** | Mesurer scène compacte/étendue, dock, panels, CAVA, blur et multi-écrans. | Protocole, matériel et résultats publiés ; régressions comparées à la base. |
| **15 — Seconde passe** | Relire exigences, risques, sources, termes et diff pleamar/QS. | Aucun changement fonctionnel accidentel ; liens et statuts revérifiés. |
| **16 — Release candidate** | Installation propre et sur configuration existante, désinstallation, rollback et Safe Mode. | Rapport reproductible, limites connues visibles, aucune promesse non testée. |

### 20.4 Adaptation du moteur pour cette architecture

- **Scènes** : générer et valider les `.plm` avant activation ; ne pas supposer un `Loader`/`LazyLoader` natif. Un widget désactivé n’est pas instancié lors de la composition.
- **Code et services** : Luau pour les scripts/plugins prévus, services Rust pour les données structurées, réseau, persistance et intégrations ; convertir TOML/INI en modèles validés plutôt que prétendre que le service de fichiers les lit nativement.
- **Paramètres** : application Rust/iced séparée ; tests de schéma et de génération indépendants du renderer.
- **Rechargement** : tenir compte du watcher pleamar mesuré, sans le rebaptiser inotify ; séparer watcher Islansia et rechargement de scène.
- **Plugins** : tester la VM et les permissions réellement disponibles ; ne pas inventer de contrôle fin des chemins/arguments.
- **Secours** : `marea-plm` et dernière génération utilisateur ; ne pas remplacer cette route par end-4.


### 20.5 Tests obligatoires par fonctionnalité

- **Unitaires** : parsing, migration, validation des bornes, clés de cache, géométrie, normalisation MPRIS/LRCLIB, filtrage des données sensibles et templates.
- **Contrat** : chaque `CompositorAdapter` répond aux mêmes scénarios ou retourne une incapacité typée ; aucun succès fictif.
- **Intégration** : démarrage réel sur session jetable, services natifs réels quand disponibles, fichiers temporaires isolés.
- **Fault injection** : processus tué, socket fermée, réponse lente/invalide, disque plein, config tronquée, hotplug et permission refusée.
- **Visuels** : captures par état avec tolérance de moteur ; géométrie et ordre des éléments testés séparément du pixel exact.
- **Accessibilité** : parcours clavier complet, focus visible, réduction des animations, texte agrandi, contraste et absence de survol obligatoire.
- **Sécurité** : plugin non approuvé, source remplacée, template hostile, secrets dans les logs, contenu privé au verrouillage.
- **Endurance** : plusieurs heures avec changements de piste, veille/reprise, hotplug et ouvertures répétées ; surveiller minuteurs, mémoire et caches.

### 20.6 Conditions d’arrêt immédiat

L’agent arrête la route et demande une décision si : la seule implémentation exige d’écraser des données utilisateur ; le compositeur ne publie pas la capacité nécessaire ; deux sources de vérité ne peuvent pas être réconciliées ; un correctif nécessite un privilège non prévu ; la licence est incompatible ou inconnue ; le test contredit le document ; ou la correction ferait diverger le produit entre les deux moteurs sans raison de moteur.

### 20.7 Définition de terminé

Une fonctionnalité est terminée seulement si : son paramètre est documenté et migré ; ses états normal/vide/erreur/indisponible existent ; ses risques sont reliés ; les tests correspondants passent sur les cibles revendiquées ; le Safe Mode la contourne ; les données privées sont couvertes ; le plan B possède le même comportement ou une limitation moteur explicite ; et la documentation ne promet rien au-delà de ces preuves.

