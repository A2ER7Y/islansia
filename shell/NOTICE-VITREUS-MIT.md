# NOTICE — provenance Vitreus (MIT) dans `shell/vitreus/`

Ce dossier réutilise des éléments du projet **Vitreus**
(`https://github.com/natepayn3/Vitreus`, **Copyright (c) 2026 natepayn3**,
**licence MIT**), copiés depuis le clone d'analyse local
`~/Téléchargements/Vitreus-ref` (révision **ba3fcd6**, datée 2026-11-14).

## Fichiers copiés VERBATIM (aucune modification)

| Fichier ici | Origine dans Vitreus | sha256 (vérifié identique) |
|---|---|---|
| `blur.wgsl` | `blur.wgsl` (racine du dépôt) | `1714a5d21c1cc0479f130e44fc31ce8158dfa4df0e8b9a55b4c36ace68e2ae28` |
| `LICENSE-Vitreus-MIT.txt` | `LICENSE` | `c11c16ec2163d85a3f75493f263a6b03678aa403a59e96359c9001f0aa5c7506` |

## Fichiers ADAPTÉS (réécrits pour pleamar 0.4.31 épinglé, format et mécanismes
crédités à Vitreus)

| Fichier ici | Ce qui vient de Vitreus |
|---|---|
| `vitreus-palette.plm` | Patron `palette-live.plm` (library de `let rgb(fact_*…)` alimentée par des faits de la scène importatrice) et tokens de `palette.default.plm:8-19` (ink/faint/mint/mintlo/minthi/onmint/tint/panel/deep/off/alert, valeurs conservées). L'accent vivant est re-branché sur CAVA (aucun Iris). |
| `vitreus-glyphs.plm` | Format crayon de `addons/news-weather/pencil-glyphs.plm` (carré 24 unités, `z` px/unité, double trait à 30 %) : primitifs `GLn`/`GArc`/`GBox` et glyphes `GBattery`/`GBell`/`GPlay`/`GPause`/`GSkip`/`GSpeaker`/`GSun`/`GClose` repris ; wifi/wifi_off/bell_dot/gear/phone/chevrons tracés pour l'île dans le même langage. SOUS-ENSEMBLE de 17 glyphes, pas de copie aveugle (matrice M16). |
| `vitreus-island.plm` | Recettes (re-écrites, unités recalées u = 1.35) : corps de verre `pages/bar_glass.plm:17-27` (tint 22 %, rim 10 %+14 %·pv, shine, ombre drop 1) ; morph de panneau `pages/panel_frame.plm:7-23` (clip + pivot/scale, coin `26·cu·(1−0.73·sq)`) ; cou de raccord `pages/bar_shapes.plm:56` ; vagues `pages/bar_waves_12.plm` ; surface `full,full` + `reserve: 62` + `screens: each max 1` (`vitreus.plm:85,2901,5653`). Backends remplacés par les services réels Islansia (contrat §4 de `~/Téléchargements/islansia-vitreus/MATRICE-UI-BACKEND.md`). |

## Obligation de conservation (MIT)

Le texte de la licence MIT (`LICENSE-Vitreus-MIT.txt`) est copié verbatim à
côté des fichiers réutilisés et DOIT être conservé — ainsi que ce notice — dans
toute redistribution ou copie du dépôt, des scènes ou d'un paquet qui les
embarque (« The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software »). Aucune
modification du texte de licence ; les adaptations ci-dessus sont documentées
en tête de chaque fichier concerné.

## Usage dans Islansia

- `blur.wgsl` : givrage de la variante B des panneaux
  (`blur = file "blur.wgsl" { passes: wide 0.5, tall 1; values: 0.5; reach: 34 }`
  dans `vitreus-island.plm`), actif seulement quand le fait
  `panel_variant_b` vaut 1 — jamais chargé en variante A.
- `lens.png` (image courbée par le lens de la variante B) n'est PAS copié ici :
  au banc il vit dans `~/Téléchargements/islansia-vitreus/scenes/` ; son
  embarquement définitif suit la décision d'activation (M18).
