# Backends audio Islansia — contrat d'implémentation (v1.0.a)

Document agent (R2 : naît en `.a`, jamais promu par l'agent). Source fonctionnelle :
`documentation/architecture-pleamar.md` (§6.5 mode Lecteur, §7.1 contrôles audio,
§13.3 MPRIS, §13.4 Audio/PipeWire/CAVA, §14.1/§14.4/§14.5/§14.8). Référence runtime :
**pleamar 0.8.3 · language 0.15** (`~/Téléchargements/Islansia-amont/pleamar/target/release/pleamar`,
celui de `launch.sh`). Le pleamar du PATH (`~/.local/bin`) est un **0.7.31 différent** — ne pas l'utiliser pour les tests.

## Vérification de socle (06/12/2026, Hermes, probe `shell/probe_audio.plm`)

`--check` ok sous 0.7.31 ET 0.8.3. Exécution 8–12 s sur session live (KWin wayland-1,
PipeWire actif, player MPRIS = chromium/localtify). Preuves :
`~/.hermes/cache/scratch/probe_audio.tsv`, `probe_play.tsv` (0.7.31), `probe_play083.tsv` (0.8.3).

Constats AS-RUN, communs aux deux builds :

- `media` remplit : `player`, `title`, `artist`, `album`, `length`, `playing`,
  `position`. Politique de choix native conforme §14.4 (risque #14) : le player
  signalé = celui qui joue, sinon le dernier ayant joué (vérifié : chromium remonté
  en pause). `players` = liste complète par bus name.
- **`position` est un snapshot : figée pendant toute la lecture** (65 lignes de
  mesure sur ~10 s, position identique, `playing=1`, `audio.level` oscillant).
  → Risque #6 **confirmé sur le socle pleamar** : extrapolation par horloge locale
  + recalage doux = obligatoire (la spec §6.5 le prévoit déjà ; ce n'est plus une
  hypothèse mais une contrainte mesurée).
- `audio` remplit : `volume` (0–1), `muted`, `outputs`/`inputs`, `apps` (un record
  par stream : volume/muted/playing — socle du mixeur par app, risque #70).
- `audio.level` oscille 0↔0,01 pendant la lecture, silence à 0 : VU instantané
  (≤30/s), **pas** un spectre 16 bandes.
- Permission : `services: "media"` = écoute seule ; commandes (`media.toggle`,
  `next`, `previous`, `seek`, `step`, `media.choose`) derrière `"media.*"`,
  `audio.default` derrière `"audio.*"` (règle « listening is not commanding »).

## Inventaire des backends

| # | Backend | Implémentation | État | Notes de conception |
|---|---|---|---|---|
| B1 | Lecteur (métadonnées, contrôles, choix player) | **natif pleamar** `service media` | **câblé L1 (07/12) : titre + progression + ⏮⏵/⏸⏭ dans island.plm, vérifié par exécution** | Position extrapolée horloge + recalage aux rapports (contrainte #6 mesurée) : tick 500 ms × rate en luau, `sys.watch("media")`, rebase sur pause/seek/nouvelle piste — preuves : pos_disp 129.05→135.05 en 6 s de lecture exacte, rebase pause 135.49, toggle via event ×2. Limite luau : `on change` n'accepte pas les champs texte (rebase piste côté watch). Choix player (`media.choose`) non câblé. |
| B2 | Mixeur / entrées / sorties | **natif pleamar** `service audio` | socle vérifié | Cap volume 1.0 par défaut, boost 1.5 sur action explicite uniquement (risque #63). UI générée depuis les capacités — pas de réglage fantôme. |
| B3 | VU-mètre | **natif pleamar** `service audio.level` | socle vérifié | Usage : indicateur simple / fallback. Ne remplace pas le spectre. |
| B4 | Spectre 16 bandes (CAVA) | **pont Rust** (§14.8) | à implémenter | CAVA en raw binaire mono 16 barres, lu par le pont ; heartbeat + relance bornée (risque #2) ; suivi du default sink (risque #18) ; publication au Color Engine. Aucun parsing de sortie terminal. |
| B5 | Paroles (LRCLIB) | **service Rust** (réseau + persistance, §20.4) | à implémenter | Nettoyage regex métadonnées (« - Topic », « (Official Video) »…) ; cache disque + cache des échecs à TTL (risque : re-demandes) ; synchro = extrapolation #6 + lerp 2–3 s ; affichage seulement si lecture en cours ; échec silencieux offline/429. |
| B6 | Macros de skip | **Rust (persistance) + handler scène** | à implémenter | Clé artiste+titre+**source** ; segments `from`/`to` multiples ; `SetPosition` absolu quand `can_seek` (risque #16) ; appliqué à chaque démarrage naturel de piste, jamais après un seek manuel vers le segment ; échec silencieux ; handler partagé bouton + bind. |

Dépendance : B4 publie vers le Color Engine (§5) — crate non encore créée dans V2.
B5/B6 sont des crates Rust indépendantes testables sans UI (mock HTTP / fichiers
temporaires), conformes §20.5 (unitaires + fault injection).

## Table risques → statut

| Risque | Mitigation contrat | Statut |
|---|---|---|
| #6 position non réévaluée | extrapolation horloge + recalage seek | **confirmé mesuré** (probe 0.7.31 + 0.8.3) |
| #12 trackid non fiable | identité par métadonnées normalisées | retenu (pleamar n'expose pas trackid) |
| #14 pas de player actif global | politique native pleamar (playing > dernier joué > premier) | vérifié probe |
| #16 seek relatif ignoré | `media.seek` absolu, vérif post-seek, pas de retry boucle | à valider par test player réel |
| #17 volume MPRIS absent | slider désactivé si non supporté | à confirmer par player |
| #2 CAVA sans données | heartbeat pont Rust, relance bornée, silence sinon | par construction (B4) |
| #18 CAVA garde l'ancien sink | pont suit le default sink, restart sur changement confirmé | par construction (B4) |
| #63 volume >100 % distorsion | cap 1.0, boost 1.5 explicite | par construction (B2/UI) |
| #70 effets (EasyEffects…) dans le graphe | mixeur regroupe par classes/propriétés des streams | à concevoir avec `audio.apps` |
| #64 parsing pw-dump | source de vérité = services natifs, pas de parsing texte | respecté (natif pleamar) |

## Lots proposés (micro-lots, ordre)

1. **L1 — Câblage scène** : déclarer `media` (+`media.*`) et `audio` (+`audio.*`)
   dans `island.plm`, état lecteur minimal (métadonnées + play/pause/next), extrapolation
   horloge luau. Tests : `--check` + probe étendu.
2. **L2 — Mixeur** : widget entrée/sortie + volume par app depuis `audio.apps`/`outputs`/`inputs`.
3. **L3 — crate `islansia-lyrics`** : LRCLIB + caches + regex (tests unitaires, mock HTTP).
4. **L4 — crate `islansia-skip` + handler** : règles, persistance, `media.seek`.
5. **L5 — pont CAVA** : `services/islansia-cava` (raw, heartbeat, sink) — après création
   du socle Color Engine (dépendance).
6. **L6 — paroles dans le mode Lecteur** : binding L3 à la scène.

## Definition of done (rappel §20.7)

Paramètre documenté et migré ; états normal/vide/erreur/indisponible ; risques
reliés ; tests passés sur cible revendiquée ; Safe Mode contourne ; données privées
couvertes ; plan B à comportement égal ou limitation moteur explicite.
