# Islansia V2 — état courant

Doc maintenue à chaque changement. Dernière mise à jour : 2026-12-05.

## Contenu du dossier

| Élément | Rôle | État |
| --- | --- | --- |
| `documentation/architecture-pleamar.md` | Spec de référence (1443 lignes, lue en entier) | Référence — ne pas modifier sans raison technique |
| `shell/island.plm` | L'île (bulle horloge liquid glass, pleamar 0.8.3 @43c1d17) | Livré, vérifié par exécution |
| `shell/island.luau` | Persistance : applique `settings.json` au démarrage + watcher live | Livré, vérifié (relance 100/45 conservée, watcher live 30/60 ✓) |
| `launch.sh` | Lanceur de l'île (+ setup du store idempotent) | Livré, testé réel |
| `settia/` | App Paramètres (Rust/iced 0.14, fenêtre standard — spec §10/§2) | Livré, build + fenêtre + test unitaire |

## shell/island.plm — ce qu'elle fait aujourd'hui

- **Bulge horloge** : heure (compact) + date (étendu), via `service clock` (permission `services: "clock"`).
- **Compact ⇄ étendu** : clic sur la bulle (`on press bulle { toggle open }`), sortie du halo referme (`on away halo_zone for 300ms`). Springs désynchronisés `~lively`/`~calm`/`~quick` avec overshoot naturel. Compact 320×50,4 / étendu 665,6×108 (% de l'écran, `sh=1440` en dur — voir Limites).
- **Halo lumineux** : les bords s'illuminent uniquement près du curseur — stroke de la bulle clippé à une ellipse de rayon `halo` (= 40 px, constant tous modes) centrée au point le plus proche (`sx/sy` clamp). `prox` piloté par `enter`/`away` (fiable — `cursor.x/y` gèle hors zone interactive, rampe de distance abandonnée).
- **Thème** : suit le système via le fact builtin `color.scheme` (portail freedesktop, live : 1 = sombre, 2 = clair, 0 = sans préférence → repli sombre). Fond, texte et bord lumineux basculent ensemble via `mix()`.
- **Transparence** : fond gris uniforme à **50 %** h24, île et pill de contenu compris (demande utilisateur) ; en développé, l'horloge et la date vivent dans le **petit pill de contenu** (`opacity: 50% * content`, taillé au contenu mesuré : 110×58 px, **ancré à sa position finale** `cy_pill = gap + he/2 + 3` — sinon son bord haut balayait la bulle pendant le spring d'ouverture, ligne lumineuse vécue comme un « bug de couleur »), stroke lumineux sp dans le halo, sans cursor ni press (les clics traversent vers les formes fK — prouvé au harness : open 1→0 au clic sur le pill). `ripple: 0%` partout (l'anneau lumineux au clic, ~112, était perçu comme un flash de couleur ; le % pilote le flex, pas la luminosité — seul 0 le coupe, doc §11).
- **Verre** : `glass: if(blur_mix < 1, 20, min(60 + blur_mix * 0.4, 100)) * 1%` — le blur KWin n'est demandé que si `glass × opacity ≥ 30` (doc §11) et le protocole (ext-background-effect) est **binaire : une région, pas de dosage** → interrupteur, pas rampe. Placé à blur_mix ≥ 1 : **0 = pur (glass 20, aucun blur), dès 1 = blur actif** (mesuré : blur_mix=2 → std 1,0 = fond lissé) → montée quasi linéaire portée par le voile smoke/tint. Historique : rampe (28+0,72×) → blur à 44 (zone morte constatée) ; puis min(20+4×) → blur à 10 (saut visible, « pas linéaire »). `blur_mix` (0 → 100) = pur ↔ frosted/blur : `frost: blur_mix * 1%` (réel seulement si lens ; ignoré sur KWin sans capture), **`smoke`/`milk` = `(20 + blur_mix × 0,8)` par thème — plancher voile 20 % h24 + rampe linéaire à 100 % (« le voile doit toujours être là à 20 % » ; vérifié : à 0 l'intérieur (16,19,21) porte le voile vs wallpaper (6,12,17))**, `tint: blur_mix * 20%` (0 % en pur → 20 % à fond), **`refraction: smooth × 1,5%`, `dispersion: smooth × 1,2%`** (lissage réglable : le bend/franges du verre étaient la source du « bruit » constaté — 150/120 → sd intérieur 12,5 + franges lumineuses 142 ; 0 → 3,7 ; défaut `smooth: 40` ≈ 60/48, lisse sur wallpaper uniforme et garde un soupçon de verre), `ripple: 0%`, shadow 0,10,22,30%.
- **Facts** : `open`, `blur_mix`, `halo`, `smooth` (lissage 0–100 : pilote refraction/dispersion, défaut 40), `shape_rest` + `shape_dev` (forme par mode : base = compact, développé = étendu ; 0 pill · 1 carré · 2 cercle · 3 ovale · 4 losange · 5 trapèze · 6 trapèze inversé — défauts : base pill, développé trapèze inversé ; **un body par forme** avec `show: shape_eff == k` sur le body, `shape_eff = if(open, shape_dev, shape_rest)` : dans un body les formes fusionnent en une seule silhouette et `show:` ne les en retire pas, le blur KWin suivrait le rectangle fondu ; stroke lumineux jumeau s0–s6), `attached_rest` + `attached_dev` (collée au bord par mode ; défaut false partout = base « touche pas le bord », espacée ≈13 px) — modifiables via `pleamar --say island "fact <n> <v>"` ou le store.
- **Bouton réglages** (développé, à droite, bx = cx + we×36 %) : cercle verre 50 % + glyph ⚙ + stroke halo, `on press btn_settia { emit open_settia }` → la logique fait un **toggle** : 1er clic = `spawn` settia, re-clic = `kill(id)` (suivi remis à nil en `on_exit` — fenêtre fermée à la main → relance propre ; vérifié live emit ×3 : lance→kill→relance). Symlink `~/.local/bin/settia` créé par launch.sh (chemin avec espace indéclarable dans `permissions { run: }`).

## launch.sh

Refuse une seconde instance du même stem (§4.1), purge le socket orphelin (ECONNREFUSED sinon), exige la session graphique, log à `~/.local/state/islansia/island.log`, échec = log affiché + exit 1. Overrides : `ISLANSIA_PLEAMAR`, `ISLANSIA_SCENE_FILE`. Crée le store idempotent au lancement (`~/.config/islansia/settings.json` si absent + symlink dans `~/.local/share/pleamar/island/`). Stop : `~/Téléchargements/Islansia-amont/pleamar/target/release/pleamar --say island quit`.

## Persistance des réglages (§15.4)

`~/.config/islansia/settings.json` = **source unique** (`{"blur_mix":N,"halo":N}`), liée par symlink dans le dossier de la scène `~/.local/share/pleamar/island/settings.json` (recette quirks : `path_in` valide le nom seulement, le symlink est suivi, watcher sur la cible aussi). `shell/island.luau` applique le fichier au démarrage (`sys.ask("files.read", FILE, "json")` → `fact.blur_mix` / `fact.halo`) et le suit en direct via `sys.watch` (mtime poll ~4 Hz). settia l'écrit atomiquement (tmp + rename). Vérifié : relance → 100/45 conservés ; édition fichier → watcher live 30/60 appliqués ✓.

## settia — app Paramètres

- Fenêtre standard (iced 0.14, Wayland) titrée « settia », 560×540 (470 → le slider lissage poussait Appliquer hors écran, bug constaté), **translucide fusion glass, voile synchronisé sur l'île** : `window.transparent` + `style` du programme à `background_color: Color::TRANSPARENT` (sans ça iced efface le framebuffer avec le fond du thème opaque ≈(43,45,49) → 100 % opaque, bug constaté) + container `glass_style(scheme, blur_mix)` : **alpha 0,5 constant + couleur = mix(c_fill, smoke_dark, blur_mix/100)** — gris #1d1d1f à 0 → smoke sombre ≈(10,10,12) à 100, comme le smoke de l'île (direction vérifiée : (42,42,45)@0 → (15,15,18)@100), recalculé live depuis le slider. Vérifié alpha-channel (spectacle -a) : coin 0, intérieur translucide, widgets/texte 1 ✓. Rendu IM srgba : alpha ≈1/3 quel que soit le 0,5 demandé et couleur ≈×1,5 (facteur pipeline premultiply/linéaire-sRGB, constant — le visuel reste un voile translucide correct). Pas de blur compositeur (iced ne pose pas le hint ext-background-effect).
- Sliders `blur_mix` (0 = liquid glass pur → 100 = frosted/blur), `halo` (10–200) et **`smooth`** (lissage des couleurs 0 = plat → 100 = bend/franges du verre) ; **deux rangées de 7 boutons de forme** (base = compact, développé = étendu : pill, carré, cercle, ovale, losange, trapèze, trapèze inv.) ; **deux checkbox collée au bord** (une par mode — défaut : base « touche pas le bord », espacée) ; bouton **Appliquer** écrit le store JSON atomiquement (tmp + rename) — l'île suit en direct via son watcher, et le retrouve au relancement.
- Au démarrage : lit le store d'abord (repli probe IPC), affiche le thème système (`color.scheme`, lecture système non persistée), alerte si l'île n'est pas lancée.
- Build : `cargo build --release` dans `settia/` (binaire `settia/target/release/settia`). Override binaire : `ISLANSIA_PLEAMAR`. Test unitaire (`json_round_trip`) via `cargo test`.

## Vérifications faites par exécution (05/12)

- `--check` OK à chaque lot ; probes `--say get/fact` ; harness `--record/--mouse/--seconds/--film` (**sans socket IPC** — probes impossibles, vérifier par TSV/pixels ; **screen.width = 1280 en --film**, adapter les coords) ; captures spectacle + mesures pixels (diff de blobs, ASCII).
- Île : compact w=320 h=50,4 / étendu 665,6×108 ; `prox` enter→1, away→0 (reste 0) ; bords allumés uniquement dans le rayon 40 du point le plus proche (film) ; fond black (36,36,38) / white (216,217,221) ; transparence 50 % (51,51,54) / 80 % (39,39,40).
- settia : build OK (238 crates), fenêtre 522×450 rendue sur DP-2, process stable ; le chemin IPC (read + apply) = commandes `--say` éprouvées à l'identique. **Non automatisé** : le drag des sliders et le clic Appliquer (pas de pilote GUI dans cet env — à valider à la main).

## Limites connues

- `sh = 1440` hardcodé : `screen.height` = hauteur de la **surface** (160), pas le moniteur — mesuré 0.8.3 malgré la doc ; généraliser quand l'adapter exposera la taille moniteur.
- `screens: "DP-2"` épinglé (#55) — choix d'écran par nom à faire via Paramètres.
- KWin sans `wlr-screencopy` : pas de bend live (lens) ; le verre = fill + tint + bord ; blur compositeur non demandé (< 30).
- Bande surface 160 px ancrée top ; cliquer dans la marge halo (zone invisible) ne fait rien (trade-off du tracking).
- Le hot reload conserve les valeurs runtime des facts — un nouveau défaut n'est actif qu'après relance.

## IPC utile

`pleamar --say island "get <fact|prop>"` (w, h, act, content, prox, open, blur_mix, halo, color.scheme) · `"fact <n> <v>"` · `"press bulle"` · `"quit"`. Verbes supportés : emit, fact, text, submit, focus, get, describe, press, hold, drag, wheel, type, key, wait, watch, hello, probe, quit.
