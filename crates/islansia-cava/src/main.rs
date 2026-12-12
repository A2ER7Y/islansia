//! Pont CAVA → Color Engine.
//!
//! Lit la sortie ascii de CAVA (16 bandes), normalise via max glissant sur
//! ~3 s (headroom 20% au-dessus du max historique → évite la saturation
//! permanente), convertit chaque bande en token OKLCH via
//! `islansia-core::color::token_from_energy`, et écrit le résultat en JSON :
//! 4 couleurs hex de zone (top_left/top_right/bot_left/bot_right) + 16 bandes
//! normalisées 0–100 + 16 couleurs hex par bande (colonne `band_colors`) +
//! `energy_avg` (passe 36) : l'énergie moyenne AVANT le plancher de luminance,
//! même normalisation que les bandes — les couleurs hex restent planchées
//! (garde-fou §5) mais un consommateur peut lire l'énergie vraie au lieu de
//! la déduire des hex (le plancher maintient ~31/100 au silence). Le silence
//! — mort du flux ou trames nulles — publie `energy_avg: 0`.
//!
//! Fiabilité (risque #2, passe 22) : chaque payload porte un heartbeat
//! (`heartbeat_ms`, horodatage unix ms) et un champ d'état `cava_alive` —
//! tous deux ADDITIFS (le consommateur Luau n'indexe que ses propres clés).
//! À la terminaison du flux (CAVA mort), UN payload « silence » (bandes 0,
//! `cava_alive: false`) est publié AVANT toute relance ou sortie : colors.json
//! ne reste jamais figé sur la dernière trame vivante. Le pont relance CAVA
//! avec un backoff borné (`MAX_TENTATIVES`, `BACKOFF_INITIAL`) puis sort avec
//! le code distinct `EXIT_MORT_CAVA` (5) pour qu'un futur superviseur
//! distingue cette mort d'une sortie propre (0) ou d'un lancement impossible
//! (1). La cadence de 100 ms est inchangée (action 6) ; la mémoïsation
//! (`Editeur`) SAUTE l'écriture d'un payload identique au précédent (empreinte
//! SANS `heartbeat_ms`, qui n'est qu'un horodatage et non un état) — le
//! silence de CAVA (trames nulles à 60 Hz) ne produit plus AUCUNE écriture ;
//! le payload silence de mort, lui, reste TOUJOURS écrit (le heartbeat doit
//! porter l'heure de la mort).
//!
//! Transport (action 6) : le pont n'a AUCUNE hypothèse sur le support —
//! `--output` peut pointer dans un dossier `state` LIEN SYMBOLIQUE vers
//! `$XDG_RUNTIME_DIR/islansia-cava` (tmpfs) : `write_atomic` (temp + rename
//! dans le dossier parent) reste atomique de part et d'autre du lien, et le
//! watcher de pleamar (stat/read `std::fs`, files.rs:166-186) suit les liens.
//! C'est le lanceur (scripts/session-manuelle.sh) qui pose le lien, jamais le
//! pont. Preuve de sonde : `scripts/test_cava_tmpfs.sh`.
//!
//! Chemin de sortie : `--output CHEMIN` ou `ISLANSIA_CAVA_OUTPUT`,
//! sinon `/tmp/islansia-colors.json`. Écriture atomique (temp + rename,
//! temporaire nommé par PID).
//!
//! Concurrence (Phase 2 P2-1, passe 33) : le pont ne partage plus AUCUN nom
//! fixe et n'écrit plus son travail dans un espace partagé.
//!
//! - RÉPERTOIRE PRIVÉ : conf CAVA et verrou vivent dans
//!   `$XDG_RUNTIME_DIR/islansia-cava/pont` (sous-dossier dédié, 0700, hors
//!   `$XDG_DATA_HOME` — tmpfs sur le déploiement réel, purgé à la
//!   déconnexion) ; repli Linux sans `XDG_RUNTIME_DIR` :
//!   `$TMPDIR/islansia-cava-runtime-<uid>` (0700). La conf est créée
//!   EXCLUSIVEMENT (`create_new`, 0600) sous `cava-<pid>-<n>.conf` (passe 22
//!   conservée : noms uniques par PID + compteur) ; un nom déjà pris ne peut
//!   être qu'un résidu de pid recyclé — réclamation sûre (répertoire privé,
//!   deux processus vivants ne partagent pas un pid).
//! - VERROU EXCLUSIF DE PONT : UN SEUL pont par CIBLE de sortie — flock(2)
//!   non bloquant (même approche que `islansia-core/src/generation.rs::
//!   try_lock`, rustix) sur `pont-<empreinte FNV-1a>.lock` du répertoire
//!   privé, empreinte de la cible CANONIQUE (liens symboliques résolus :
//!   `state/colors.json` et sa cible tmpfs partagent le MÊME verrou).
//!   Second pont → erreur typée `ErreurPont` + sortie propre code 6
//!   (`EXIT_PONT_DEJA_ACTIF`) AVANT toute écriture : jamais de corruption du
//!   colors.json de l'autre. Le fd du verrou est O_CLOEXEC (défaut de std) →
//!   les enfants (CAVA) ne l'héritent jamais, la mort du pont libère le
//!   flock quelle que soit la mort (sondes préalables : exclusivité,
//!   libération au kill -9, piège de l'héritage de fd mesuré). Le FICHIER
//!   verrou est une fixture persistante JAMAIS déliée : l'unlink d'un verrou
//!   (flocké ou balayé) ouvre la course classique de double-writer
//!   (open de l'ancien inode puis flock après unlink par un tiers) ; il est
//!   réclamé IN-PLACE (flock libéré par le noyau + réécriture du pid
//!   titulaire) dès qu'un pont re-vise la même sortie. Analyse de course
//!   passe 33, limite documentée.
//! - CLEANUP TOTAL : conf et temporaire de sortie (`.colors.json.<pid>.tmp`)
//!   sont des artefacts PAR-PID (propriété exclusive de ce processus) —
//!   retirés sur TOUTE sortie douce (retour 1/5/6, panique via garde RAII)
//!   et par le gestionnaire de signaux (SIGINT/SIGTERM/SIGHUP/SIGQUIT :
//!   unlink(2) async-signal-safe puis mort « tué par le signal ») ; après
//!   SIGKILL (aucun code ne peut courir), les résidus par-pid sont réclamés
//!   au DÉMARRAGE suivant (balayage des pids morts dans /proc : conf du
//!   répertoire privé, temporaire du dossier parent de la sortie).
//! - `ISLANSIA_CAVA_PROGRAM` : surcharge EXPLICITE du programme CAVA pour
//!   sondes et tests (jamais définie en production), même statut que
//!   `ISLANSIA_CAVA_OUTPUT`.
//!
//! Garde-fou luminance (§5) : les tokens ne tombent jamais sous une luminance
//! plancher → le silence reste visible.
//!
//! # Tests
//! Les unitaires n'exigent jamais un vrai CAVA ni PipeWire : le lecteur est
//! simulé (`Cursor`), le faux enfant est `/bin/true`, et la parité OKLCH
//! cava↔core est testée contre `islansia_core::color` (dev-dependency path).

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Plafond du max glissant : on garde au moins le max des ~3 dernières secondes.
/// CAVA à 60 Hz → ~180 trames. On en garde 200 pour être large.
const SLIDING_WINDOW_FRAMES: usize = 200;
/// Multiplicateur de headroom : le max effectif = max_historique * HEADROOM.
/// Une bande à 30% du max relatif ne sature pas — elle reste proportionnelle.
const HEADROOM: f64 = 1.20;

/// Luminance plancher pour le garde-fou accessibilité (§5).
/// 0 = pas de plancher (on utilise le token_from_energy standard).
const MINIMUM_LUMINANCE: f64 = 0.08;

/// Code de sortie quand CAVA est mort et que le budget de relance est épuisé
/// (risque #2). Distinct de 0 (n'arrive plus : le pont ne s'arrête que sur la
/// mort de CAVA), de 1 (lancement impossible) et de 6 (refus de pont : la
/// sortie est déjà servie, passe 33) — un futur superviseur détecte « perte
/// de CAVA » sans deviner.
const EXIT_MORT_CAVA: i32 = 5;

/// Code de sortie du REFUS de pont (passe 33, concurrence) : un autre pont
/// tient déjà la cible de sortie, ou le verrou est inutilisable (refus
/// conservateur — jamais de prise de verrou sur un état ambigu). Sortie
/// propre : le refus précède TOUTE création de fichier de travail (ni conf,
/// ni temporaire, ni payload écrit).
const EXIT_PONT_DEJA_ACTIF: i32 = 6;

/// Nombre total de (re)lancements de CAVA, première tentative incluse.
const MAX_TENTATIVES: u32 = 3;
/// Attente avant la 2ᵉ tentative ; doublée à chaque essai suivant
/// (backoff exponentiel borné par `MAX_TENTATIVES` : 500 ms puis 1 s).
const BACKOFF_INITIAL: Duration = Duration::from_millis(500);

/// Contenu de la configuration CAVA du pont (16 bandes, raw ascii sur stdout).
///
/// # Mesure passe 42 (2026-11-14, cava 0.10.2-7.fc44) — TODO chemin binaire
///
/// Si un chemin `data_format = binary` était un jour introduit : les
/// hauteurs y sont NON SIGNÉES u16 LE 0..65535 (`output/raw.c` v0.10.2 :
/// borne à 2^16-1 puis 2 octets ; mesuré sur signal connu — sinus pleine
/// échelle → 42942, bruit saturé → 65535, 10,5 % des valeurs ≥ 32768) — ne
/// JAMAIS les décoder `i16`. Deux pièges mesurés en plus : le défaut
/// `channels` = stéréo donne des bandes EN MIROIR (graves au centre, doc
/// embarquée :153-154) — imposer `channels = mono` comme ici ; et cava peut
/// ajouter un échappement « \x1b]0;cava\x07 » en fin de flux (les lignes non
/// numériques sont déjà ignorées par [`parse_cava_line`]).
const CONFIG_CAVA: &str = "\
[general]
framerate = 60
bars = 16

[output]
method = raw
raw_target = /dev/stdout
data_format = ascii
channels = mono
";

#[derive(serde::Serialize, Clone, Debug)]
struct ColorsPayload {
    top_left: String,
    top_right: String,
    bot_left: String,
    bot_right: String,
    /// 16 bandes CAVA normalisées 0..100 (relatives au max glissant + headroom)
    bands: Vec<f64>,
    /// 16 couleurs hex par bande pour le TipSpectrum (token OKLCH → sRGB → hex)
    band_colors: Vec<String>,
    /// Champ ADDITIF (passe 36) : énergie moyenne 0..100 AVANT le plancher de
    /// luminance — moyenne des 4 énergies de zone (`bands_to_colors`) dans la
    /// MÊME normalisation que `bands` (max glissant + headroom). Les hex, eux,
    /// restent calculés APRÈS le garde-fou §5 : le champ porte l'énergie vraie
    /// là où la couleur ne peut pas la représenter (au plancher, l'hex du
    /// silence reste lisible — luminance 0.08 — alors que l'énergie est 0).
    /// Le silence — mort du flux ou trames nulles — publie 0.0.
    energy_avg: f64,
    /// Champ ADDITIF (passe 22) : `false` = payload « silence » publié à la
    /// mort de CAVA, `true` = trame vivante. Absent des versions précédentes
    /// du pont ; le consommateur Luau ne le lit pas (island.luau:50-94
    /// n'indexe que ses propres clés) — aucun changement requis côté scène.
    cava_alive: bool,
    /// Champ ADDITIF (passe 22) : horodatage unix ms de l'écriture. Un
    /// superviseur extérieur détecte un pont FIGÉ (CAVA vivant mais muet,
    /// donc pas d'EOF) en comparant ce champ entre deux lectures espacées.
    heartbeat_ms: u64,
}

/// Lit une ligne de CAVA et renvoie les 16 valeurs brutes.
fn parse_cava_line(line: &str) -> Option<Vec<f64>> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let values: Vec<f64> = line
        .trim_end_matches(';')
        .split(';')
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    if values.len() == 16 {
        Some(values)
    } else {
        None
    }
}

/// Max glissant sur ~3 secondes avec headroom.
///
/// Garde les N derniers pics dans un buffer circulaire. Le max effectif =
/// max_historique * HEADROOM (jamais en-dessous de 1.0 pour ne pas amplifier
/// le silence). Une bande qui dépasse le max glissant est bornée à 100.
struct SlidingMax {
    history: VecDeque<f64>,
}

impl SlidingMax {
    fn new() -> Self {
        Self {
            history: VecDeque::with_capacity(SLIDING_WINDOW_FRAMES + 1),
        }
    }

    fn push_and_scale(&mut self, bands: &[f64]) -> Vec<f64> {
        let peak = bands.iter().cloned().fold(0.0_f64, f64::max);
        self.history.push_back(peak);
        if self.history.len() > SLIDING_WINDOW_FRAMES {
            self.history.pop_front();
        }
        let effective_max = self
            .history
            .iter()
            .cloned()
            .fold(0.0_f64, f64::max)
            .max(1.0)
            * HEADROOM;
        bands
            .iter()
            .map(|&b| (b / effective_max * 100.0).clamp(0.0, 100.0))
            .collect()
    }
}

/// Bandes : indices 0..15, normalisées 0..100.
fn avg(slice: &[f64]) -> f64 {
    if slice.is_empty() {
        return 0.0;
    }
    slice.iter().sum::<f64>() / slice.len() as f64
}

/// Énergies des 4 zones depuis les 16 bandes — TRANCHES DU SERPENT
/// (architecture-pleamar.md:141-151, P2-5 passe 37).
///
/// Le parcours §5 est périphérique : « serpent de la bande 1 vers la 16 » —
/// le haut se balaye gauche→droite (bandes 1–5), les flancs alternent
/// (6/8/10 à GAUCHE, 7/9/11 à DROITE, de haut en bas), le bas se balaye
/// gauche→droite (12–16). Chaque zone reçoit SA tranche (l'ancien code
/// moyennait la MÊME tranche haut `bands[1..=3]` pour TL et TR et la même
/// tranche bas pour BL/BR — zones de facto 2, audit conseil
/// Feuille_de_route:170/643/704 ; les flancs se contaminaient entre eux :
/// `bands[5..=9]` incluait 7,9 droits et `bands[6..=10]` 8,10 gauches) :
///
///   top_left  = 0.7 × avg(bandes 1–3)   + 0.3 × flanc gauche (6,8,10)
///   top_right = 0.7 × avg(bandes 3–5)   + 0.3 × flanc droit  (7,9,11)
///   bot_left  = 0.7 × avg(bandes 12–14) + 0.3 × flanc gauche
///   bot_right = 0.7 × avg(bandes 14–16) + 0.3 × flanc droit
///
/// Bandes 3 et 14 (centres haut/bas = la bulle et le dock, :151) :
/// frontières de dégradé partagées entre zones adjacentes — l'interpolation
/// entre zones reste du ressort du rendu (§5:152). Les 4 bandes de coin
/// (1, 5, 12, 16) sont EXCLUSIVES à leur zone ; les 16 bandes allument au
/// moins une zone (aucune bande morte, tests d'épinglage passe 37).
/// Indices 0-based : 0..=2 = bandes 1–3, 2..=4 = 3–5, 11..=13 = 12–14,
/// 13..=15 = 14–16 ; flancs [5],[7],[9] = 6/8/10 et [6],[8],[10] = 7/9/11.
fn bands_to_colors(bands: &[f64]) -> [f64; 4] {
    let top_left = avg(&bands[0..=2]);
    let top_right = avg(&bands[2..=4]);
    let bot_left = avg(&bands[11..=13]);
    let bot_right = avg(&bands[13..=15]);

    let left = avg(&[bands[5], bands[7], bands[9]]);
    let right = avg(&[bands[6], bands[8], bands[10]]);

    [
        (top_left * 0.7 + left * 0.3),
        (top_right * 0.7 + right * 0.3),
        (bot_left * 0.7 + left * 0.3),
        (bot_right * 0.7 + right * 0.3),
    ]
}

/// Conversion d'une énergie 0..100 → token OKLCH → sRGB linéaire → hex #rrggbb,
/// avec garde-fou luminance plancher. Reprend le pipeline de `islansia-core::color`.
fn energy_to_hex_oklch(energy: f64) -> String {
    let e = (energy / 100.0).clamp(0.0, 1.0);

    // OKLCH → sRGB linéaire (même formule que `islansia-core::color::Oklch::to_linear_srgb`)
    let h = (300.0 - e * 210.0_f64).to_radians();
    let c = 0.07 + (std::f64::consts::PI * e).sin() * 0.19;
    let l = 0.16 + e * 0.82;

    let a = c * h.cos();
    let b = c * h.sin();

    let lp = l + 0.3963377774 * a + 0.2158037573 * b;
    let mp = l - 0.1055613458 * a - 0.0638541728 * b;
    let sp = l - 0.0894841775 * a - 1.2914855480 * b;

    let l3 = lp * lp * lp;
    let m3 = mp * mp * mp;
    let s3 = sp * sp * sp;

    let r_lin = (4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3).clamp(0.0, 1.0);
    let g_lin = (-1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3).clamp(0.0, 1.0);
    let b_lin = (-0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3).clamp(0.0, 1.0);

    // Garde-fou luminance : si la luminance relative est sous le plancher,
    // on remonte L (bissection, comme dans color.rs).
    let lum = 0.2126 * r_lin + 0.7152 * g_lin + 0.0722 * b_lin;
    if lum < MINIMUM_LUMINANCE {
        let mut low = l;
        let mut high = 1.0_f64;
        for _ in 0..24 {
            let mid = (low + high) / 2.0;
            let lp2 = mid + 0.3963377774 * a + 0.2158037573 * b;
            let mp2 = mid - 0.1055613458 * a - 0.0638541728 * b;
            let sp2 = mid - 0.0894841775 * a - 1.2914855480 * b;
            let l32 = lp2 * lp2 * lp2;
            let m32 = mp2 * mp2 * mp2;
            let s32 = sp2 * sp2 * sp2;
            let r2 = (4.0767416621 * l32 - 3.3077115913 * m32 + 0.2309699292 * s32).clamp(0.0, 1.0);
            let g2 =
                (-1.2684380046 * l32 + 2.6097574011 * m32 - 0.3413193965 * s32).clamp(0.0, 1.0);
            let b2 =
                (-0.0041960863 * l32 - 0.7034186147 * m32 + 1.7076147010 * s32).clamp(0.0, 1.0);
            let lum2 = 0.2126 * r2 + 0.7152 * g2 + 0.0722 * b2;
            if lum2 < MINIMUM_LUMINANCE {
                low = mid;
            } else {
                high = mid;
            }
        }
        // Recalcul avec le L ajusté
        let lp3 = high + 0.3963377774 * a + 0.2158037573 * b;
        let mp3 = high - 0.1055613458 * a - 0.0638541728 * b;
        let sp3 = high - 0.0894841775 * a - 1.2914855480 * b;
        let l33 = lp3 * lp3 * lp3;
        let m33 = mp3 * mp3 * mp3;
        let s33 = sp3 * sp3 * sp3;
        let r3 = (4.0767416621 * l33 - 3.3077115913 * m33 + 0.2309699292 * s33).clamp(0.0, 1.0);
        let g3 = (-1.2684380046 * l33 + 2.6097574011 * m33 - 0.3413193965 * s33).clamp(0.0, 1.0);
        let b3 = (-0.0041960863 * l33 - 0.7034186147 * m33 + 1.7076147010 * s33).clamp(0.0, 1.0);
        linear_to_hex(r3, g3, b3)
    } else {
        linear_to_hex(r_lin, g_lin, b_lin)
    }
}

/// sRGB linéaire → gamma → hex #rrggbb.
fn linear_to_hex(r: f64, g: f64, b: f64) -> String {
    fn gamma(c: f64) -> u8 {
        let srgb = if c <= 0.0031308 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (srgb.clamp(0.0, 1.0) * 255.0).round() as u8
    }
    format!(
        "#{r:02x}{g:02x}{b:02x}",
        r = gamma(r),
        g = gamma(g),
        b = gamma(b)
    )
}

/// Horodatage unix en millisecondes — le heartbeat de chaque payload.
/// Un superviseur extérieur détecte un pont FIGÉ (CAVA vivant mais muet,
/// donc pas d'EOF) en comparant ce champ entre deux lectures espacées.
fn maintenant_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Payload vivant à partir d'une trame brute : bandes normalisées (max
/// glissant + headroom), zones et couleurs OKLCH, `cava_alive: true` et
/// heartbeat courant.
fn payload_vivant(raw_bands: &[f64], sliding_max: &mut SlidingMax) -> ColorsPayload {
    let bands = sliding_max.push_and_scale(raw_bands);
    let energies = bands_to_colors(&bands);
    let band_colors: Vec<String> = bands.iter().map(|&e| energy_to_hex_oklch(e)).collect();
    ColorsPayload {
        top_left: energy_to_hex_oklch(energies[0]),
        top_right: energy_to_hex_oklch(energies[1]),
        bot_left: energy_to_hex_oklch(energies[2]),
        bot_right: energy_to_hex_oklch(energies[3]),
        bands,
        band_colors,
        // Énergie AVANT plancher (passe 36) : moyenne des 4 énergies de zone,
        // les mêmes valeurs qui entrent dans `energy_to_hex_oklch` ci-dessus —
        // les hex en sortent planchées, le champ garde l'entrée.
        energy_avg: avg(&energies),
        cava_alive: true,
        heartbeat_ms: maintenant_ms(),
    }
}

/// Payload « silence » (risque #2) : bandes à zéro, zones au token d'énergie
/// nulle (même garde-fou luminance que le vivant), `cava_alive: false` et
/// heartbeat courant. Publié à CHAQUE terminaison du flux, avant toute
/// relance ou sortie — l'île retombe à un état neutre cohérent dès la mort
/// de CAVA au lieu de garder la dernière trame vivante figée.
fn silence_payload() -> ColorsPayload {
    let hex_silence = energy_to_hex_oklch(0.0);
    ColorsPayload {
        top_left: hex_silence.clone(),
        top_right: hex_silence.clone(),
        bot_left: hex_silence.clone(),
        bot_right: hex_silence,
        bands: vec![0.0; 16],
        band_colors: vec![energy_to_hex_oklch(0.0); 16],
        // Énergie nulle AVANT plancher (passe 36) : le silence de mort ET le
        // silence de trames nulles publient 0 — c'est ce champ qui permet au
        // Luau d'éteindre le glow (les hex planchées ne peuvent pas).
        energy_avg: 0.0,
        cava_alive: false,
        heartbeat_ms: maintenant_ms(),
    }
}

/// Empreinte de comparaison : le payload sérialisé SANS son `heartbeat_ms`.
/// Le heartbeat avance à chaque payload (c'est une métadonnée d'horodatage,
/// pas un état) : le comparer équivaudrait à réécrire à chaque tick. Tout le
/// reste du payload (zones, bandes, couleurs, état vivant) est comparé octet
/// par octet sur sa sérialisation JSON.
fn empreinte(payload: &ColorsPayload) -> String {
    let mut neutre = payload.clone();
    neutre.heartbeat_ms = 0;
    // Sérialisation infaillible sur ce type (String/Vec<f64>/bool/u64) ;
    // `unwrap_or_default` pour ne jamais paniquer dans la boucle 100 ms.
    serde_json::to_string(&neutre).unwrap_or_default()
}

/// Éditeur du fichier de sortie : publie les payloads en MÉMOÏSANT (action 6,
/// correctif du constat conseil « réécriture permanente même en silence »).
/// Un payload dont l'empreinte (sérialisation sans heartbeat) est identique
/// au dernier écrit ne réécrit RIEN — silence = zéro écriture disque. Le
/// contrat JSON est inchangé : chaque écriture porte un heartbeat courant.
/// Le support (disque persistant ou tmpfs derrière un lien symbolique) est
/// indifférent : `write_atomic` reste temp + rename dans le dossier parent.
struct Editeur {
    path: PathBuf,
    /// Empreinte (JSON sans heartbeat) du dernier payload réellement écrit.
    dernier: Option<String>,
    /// Nombre d'écritures réellement posées depuis la création (diagnostic
    /// et tests : « trames identiques répétées → un seul write compté »).
    ecrits: u64,
}

impl Editeur {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            dernier: None,
            ecrits: 0,
        }
    }

    /// Publie `payload` SAUF s'il est identique au dernier écrit (empreinte
    /// sans heartbeat) : retourne `true` si le fichier a été réécrit. Le
    /// premier payload d'une vie est toujours écrit (aucune empreinte).
    fn publier(&mut self, payload: &ColorsPayload) -> io::Result<bool> {
        let empreinte = empreinte(payload);
        if self.dernier.as_deref() == Some(empreinte.as_str()) {
            return Ok(false);
        }
        let json = serde_json::to_string(payload)? + "\n";
        write_atomic(&self.path, &json)?;
        self.dernier = Some(empreinte);
        self.ecrits += 1;
        Ok(true)
    }

    /// Publie le payload silence SANS mémoïsation : à la mort de CAVA le
    /// fichier est TOUJOURS réécrit, même si le contenu est identique (le
    /// heartbeat du fichier doit porter l'heure de la mort).
    fn publier_silence(&mut self) -> io::Result<()> {
        let payload = silence_payload();
        let json = serde_json::to_string(&payload)? + "\n";
        write_atomic(&self.path, &json)?;
        self.dernier = Some(empreinte(&payload));
        self.ecrits += 1;
        Ok(())
    }
}

/// Lit les trames d'un lecteur BufRead et publie les payloads vivants à la
/// cadence de 100 ms inchangée — écriture MÉMOÏSÉE (un payload identique au
/// précédent ne touche plus le disque ; le tick de cadence est consommé dans
/// tous les cas).
fn lire_trames<R: BufRead>(
    reader: R,
    editeur: &mut Editeur,
    sliding_max: &mut SlidingMax,
    last_write: &mut Instant,
) -> io::Result<()> {
    for line in reader.lines() {
        let line = line?;
        if let Some(raw_bands) = parse_cava_line(&line) {
            let payload = payload_vivant(&raw_bands, sliding_max);
            if last_write.elapsed() >= Duration::from_millis(100) {
                // Mémoïsation : un payload identique au précédent (empreinte
                // sans heartbeat) ne réécrit rien. La fenêtre de cadence est
                // consommée dans tous les cas — la cadence de 100 ms est
                // inchangée, seule l'écriture redondante disparaît.
                editeur.publier(&payload)?;
                *last_write = Instant::now();
            }
        }
    }
    Ok(())
}

/// Boucle de vie d'un flux : trames vivants puis, à la terminaison du lecteur
/// (EOF = mort de CAVA, ou erreur de lecture), UN payload « silence » publié
/// avant de revenir — jamais de retour sans publication d'état.
///
/// Générique sur `BufRead` : en test, le lecteur est un `Cursor` (fake reader,
/// jamais de vrai CAVA ni PipeWire requis).
fn boucle_lecture<R: BufRead>(
    reader: R,
    editeur: &mut Editeur,
    sliding_max: &mut SlidingMax,
    last_write: &mut Instant,
) -> io::Result<()> {
    let lecture = lire_trames(reader, editeur, sliding_max, last_write);
    // Mort du flux : le silence est publié AVANT toute relance ou sortie,
    // TOUJOURS écrit (jamais mémoïsé — le heartbeat du fichier doit porter
    // l'heure de la mort).
    if let Err(e) = editeur.publier_silence() {
        return Err(io::Error::other(format!(
            "payload silence non écrit après la mort du flux : {e}"
        )));
    }
    lecture
}

/// Politique de relance bornée après la mort de CAVA (risque #2).
struct PolitiqueRelance {
    /// Nombre total de (re)lancements, première tentative incluse.
    max_tentatives: u32,
    /// Attente avant la 2ᵉ tentative ; doublée à chaque essai suivant.
    backoff_initial: Duration,
}

impl Default for PolitiqueRelance {
    fn default() -> Self {
        Self {
            max_tentatives: MAX_TENTATIVES,
            backoff_initial: BACKOFF_INITIAL,
        }
    }
}

/// (Re)lance CAVA jusqu'à `politique.max_tentatives`, publie les payloads
/// vivants puis le silence à chaque mort. Codes de sortie : `EXIT_MORT_CAVA`
/// (5) après épuisement du budget de relance ; `1` si le lancement lui-même
/// est impossible (binaire absent — pas de relance utile, aucun payload
/// écrit, comportement d'origine conservé). Le code 6 (refus de pont,
/// passe 33) n'est jamais produit ici : il précède la boucle de vie, avant
/// toute écriture.
fn boucle_de_vie(
    program: &str,
    config_path: &Path,
    output_path: &Path,
    politique: &PolitiqueRelance,
) -> i32 {
    let max = politique.max_tentatives;
    let mut sliding_max = SlidingMax::new();
    let mut last_write = Instant::now();
    let mut editeur = Editeur::new(output_path.to_path_buf());

    for tentative in 1..=max {
        if tentative > 1 {
            let attente = politique
                .backoff_initial
                .saturating_mul(2u32.pow(tentative - 2));
            std::thread::sleep(attente);
        }
        let mut child = match spawn_cava(program, config_path) {
            Ok(child) => child,
            Err(error) => {
                eprintln!("islansia-cava : lancement de CAVA impossible : {error}");
                return 1;
            }
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.wait();
            eprintln!("islansia-cava : stdout de CAVA absent malgré Stdio::piped()");
            return 1;
        };

        let lecture = boucle_lecture(
            BufReader::new(stdout),
            &mut editeur,
            &mut sliding_max,
            &mut last_write,
        );
        let _ = child.wait();
        match lecture {
            Ok(()) => eprintln!(
                "islansia-cava : CAVA terminé ({tentative}/{max}) — payload silence publié"
            ),
            Err(error) => eprintln!("islansia-cava : CAVA terminé ({tentative}/{max}) — {error}"),
        }
    }

    eprintln!(
        "islansia-cava : relances épuisées ({max} tentatives, {} écritures posées), sortie {EXIT_MORT_CAVA}",
        editeur.ecrits
    );
    EXIT_MORT_CAVA
}

/// Helper de TESTS UNIQUEMENT (`#[cfg(test)]`) : la production appelle
/// [`nom_config_unique`] puis [`ecrire_config_au`] SÉPARÉMENT (main.rs:1182-1184)
/// car le gestionnaire de signaux doit connaître le chemin AVANT la création
/// du fichier (statique posé avant le fichier qu'il désigne).
#[cfg(test)]
fn ecrire_config(prive: &Path) -> io::Result<PathBuf> {
    let chemin = nom_config_unique(prive);
    ecrire_config_au(&chemin)?;
    Ok(chemin)
}

/// Nom UNIQUE de la conf : `cava-<pid>-<n>.conf` (PID + compteur local,
/// passe 22) dans le répertoire privé. Séparé de l'écriture pour que le
/// gestionnaire de signaux connaisse le chemin AVANT la création du fichier.
fn nom_config_unique(prive: &Path) -> PathBuf {
    static COMPTEUR: AtomicU64 = AtomicU64::new(0);
    let unique = COMPTEUR.fetch_add(1, Ordering::Relaxed);
    prive.join(format!("cava-{}-{unique}.conf", std::process::id()))
}

/// Création EXCLUSIVE (`create_new`) du fichier de configuration (0600 sous
/// Unix) : un nom déjà pris ne peut venir que d'un résidu de processus
/// antérieur au même pid (mort sans nettoyage possible — SIGKILL — puis
/// recyclage de pid). La réclamation est sûre : le répertoire est PRIVÉ au
/// pont et deux processus vivants ne partagent pas un pid ; une collision
/// concurrente reste impossible (pids vivants uniques, compteur local).
fn ecrire_config_au(chemin: &Path) -> io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    if let Err(premiere) = ecrire_contenu_config(&options, chemin) {
        if premiere.kind() != io::ErrorKind::AlreadyExists {
            return Err(premiere);
        }
        std::fs::remove_file(chemin)?;
        ecrire_contenu_config(&options, chemin)?;
    }
    Ok(())
}

fn ecrire_contenu_config(options: &std::fs::OpenOptions, chemin: &Path) -> io::Result<()> {
    let mut fichier = options.open(chemin)?;
    fichier.write_all(CONFIG_CAVA.as_bytes())?;
    fichier.sync_all()
}

/// pid vivant : présence dans `/proc` (Linux, plateforme cible). Un zombie
/// encore non récolté compte comme vivant (conservateur).
#[cfg(unix)]
fn pid_vivant(pid: u32) -> bool {
    Path::new("/proc").join(pid.to_string()).exists()
}

/// Hors Linux : aucun pid ne peut être déclaré mort — rien n'est jamais
/// balayé (conservateur, plateforme non supportée).
#[cfg(not(unix))]
fn pid_vivant(_pid: u32) -> bool {
    true
}

/// Répertoire PRIVÉ du pont (P2-1) : `$XDG_RUNTIME_DIR/islansia-cava` —
/// sous-dossier dédié `pont` (hors `$XDG_DATA_HOME`, tmpfs garanti par la
/// spec XDG sur le déploiement réel) ; repli Linux sans `XDG_RUNTIME_DIR` :
/// `$TMPDIR/islansia-cava-runtime-<uid>` (uid réel lu sur /proc/self).
#[cfg(unix)]
fn repertoire_prive_base() -> io::Result<PathBuf> {
    match std::env::var_os("XDG_RUNTIME_DIR").filter(|valeur| !valeur.is_empty()) {
        Some(dir) => Ok(PathBuf::from(dir).join("islansia-cava")),
        None => {
            let uid = std::fs::metadata("/proc/self")
                .map(|meta| std::os::unix::fs::MetadataExt::uid(&meta))
                .unwrap_or(0);
            Ok(std::env::temp_dir().join(format!("islansia-cava-runtime-{uid}")))
        }
    }
}

#[cfg(not(unix))]
fn repertoire_prive_base() -> io::Result<PathBuf> {
    Ok(std::env::temp_dir().join("islansia-cava"))
}

/// Crée (idempotent) le sous-dossier dédié `pont` sous la base privée et
/// force le mode 0700 sur la base ET le sous-dossier (le mode d'un `mkdir`
/// dépend de l'umask : le chmod explicite est la garantie 0700 réelle).
fn repertoire_prive_sous(base: &Path) -> io::Result<PathBuf> {
    let prive = base.join("pont");
    std::fs::create_dir_all(&prive)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for dossier in [base, prive.as_path()] {
            let mut perms = std::fs::metadata(dossier)?.permissions();
            perms.set_mode(0o700);
            std::fs::set_permissions(dossier, perms)?;
        }
    }
    Ok(prive)
}

fn repertoire_prive() -> io::Result<PathBuf> {
    repertoire_prive_sous(&repertoire_prive_base()?)
}

/// Balayage du répertoire privé au démarrage : retire les confs
/// `cava-<pid>-<n>.conf` dont le pid n'existe plus dans /proc — résidus des
/// ponts morts sans nettoyage possible (SIGKILL). Toute entité hors du motif
/// strict ou au pid vivant (y compris zombie non récolté) est CONSERVÉE :
/// jamais de suppression optimiste, jamais le fichier d'un pont vivant.
fn balayer_confs_mortes(prive: &Path) {
    let Ok(entrees) = std::fs::read_dir(prive) else {
        return;
    };
    for entree in entrees.flatten() {
        let nom = entree.file_name();
        let nom = nom.to_string_lossy();
        if !(nom.starts_with("cava-") && nom.ends_with(".conf")) {
            continue;
        }
        let Some(pid) = nom
            .strip_prefix("cava-")
            .and_then(|reste| reste.split('-').next())
            .and_then(|segment| segment.parse::<u32>().ok())
        else {
            continue;
        };
        if !pid_vivant(pid) {
            let _ = std::fs::remove_file(entree.path());
        }
    }
}

/// Balayage du dossier parent de la sortie : retire les temporaires
/// `.{nom}.{pid}.tmp` (motif exact de [`nom_tmp_sortie`], même construction
/// que le temporaire de `write_atomic`) dont le pid est mort. Ne touche NI
/// au fichier de sortie lui-même, NI au temporaire d'un pid vivant, NI à
/// tout autre fichier du dossier (le transport colors.json/symlink tmpfs de
/// la passe 23 est inchangé : c'est du nettoyage d'artefacts du pont seul).
fn balayer_tmp_sortie(output: &Path) {
    let Some(parent) = output.parent() else {
        return;
    };
    let Some(nom) = output.file_name() else {
        return;
    };
    let prefixe = format!(".{}.", nom.to_string_lossy());
    let Ok(entrees) = std::fs::read_dir(parent) else {
        return;
    };
    for entree in entrees.flatten() {
        let nom_fichier = entree.file_name();
        let nom_lisible = nom_fichier.to_string_lossy();
        let Some(pid_texte) = nom_lisible
            .strip_prefix(&prefixe)
            .and_then(|reste| reste.strip_suffix(".tmp"))
        else {
            continue;
        };
        if let Ok(pid) = pid_texte.parse::<u32>() {
            if !pid_vivant(pid) {
                let _ = std::fs::remove_file(entree.path());
            }
        }
    }
}

/// FNV-1a 64 bits : empreinte STABLE d'une cible de sortie (déterministe et
/// indépendante de la version de std, contrairement à `DefaultHasher`) —
/// deux instances, même binaire ou binaires successifs, nomment le MÊME
/// verrou pour la même cible.
fn empreinte_fnv1a64(bytes: &[u8]) -> u64 {
    let mut empreinte: u64 = 0xcbf29ce484222325;
    for &octet in bytes {
        empreinte ^= octet as u64;
        empreinte = empreinte.wrapping_mul(0x100000001b3);
    }
    empreinte
}

/// Chemin absolu nettoyé (résout `.` et `..` sans toucher au disque) —
/// dernier repli quand `canonicalize` est impossible.
fn nettoyer_chemin(chemin: &Path) -> PathBuf {
    let mut pile: Vec<std::ffi::OsString> = Vec::new();
    for composant in chemin.components() {
        match composant {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                pile.pop();
            }
            composant => pile.push(composant.as_os_str().to_os_string()),
        }
    }
    pile.into_iter().collect()
}

/// Cible CANONIQUE de la sortie : résout les liens symboliques pour que deux
/// chemins vers le même fichier partagent le MÊME verrou (`state/colors.json`
/// via le lien passe 23 et sa cible tmpfs directe). `canonicalize` échoue sur
/// un fichier encore inexistant (première vie du pont) → canonicalisation du
/// parent + nom ; dernier repli : absolu nettoyé.
fn cible_canonique(chemin: &Path) -> PathBuf {
    if let Ok(resolu) = std::fs::canonicalize(chemin) {
        return resolu;
    }
    if let (Some(parent), Some(nom)) = (chemin.parent(), chemin.file_name()) {
        if let Ok(resolu) = std::fs::canonicalize(parent) {
            return resolu.join(nom);
        }
    }
    let absolu = if chemin.is_absolute() {
        chemin.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(chemin)
    };
    nettoyer_chemin(&absolu)
}

/// Nom du temporaire de sortie — UN SEUL constructeur pour que l'écriture
/// atomique ([`write_atomic`]) et le nettoyage (garde, gestionnaire de
/// signaux, balayage) visent exactement le même fichier. `None` exactement
/// quand `write_atomic` n'utilise pas de temporaire (sortie sans parent).
fn nom_tmp_sortie(output: &Path) -> Option<PathBuf> {
    let parent = output.parent()?;
    Some(parent.join(format!(
        ".{nom}.{pid}.tmp",
        nom = output.file_name().unwrap_or_default().to_string_lossy(),
        pid = std::process::id()
    )))
}

fn output_path() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--output" {
            if let Some(p) = args.next() {
                return PathBuf::from(p);
            }
        } else if let Some(p) = arg.strip_prefix("--output=") {
            return PathBuf::from(p);
        }
    }
    if let Ok(p) = std::env::var("ISLANSIA_CAVA_OUTPUT") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    PathBuf::from("/tmp/islansia-colors.json")
}

/// Verrou exclusif de pont (P2-1) : UN SEUL pont par CIBLE de sortie.
/// flock(2) noyau non bloquant — même approche que
/// `islansia-core/src/generation.rs::try_lock` (rustix) — sur
/// `pont-<empreinte FNV-1a de la cible canonique>.lock` du répertoire privé.
/// Le fd est un `std::fs::File` : O_CLOEXEC par défaut de std → les enfants
/// (CAVA) ne l'héritent JAMAIS ; la fermeture (quelle que soit la mort,
/// y compris kill -9) libère le flock dans le noyau.
#[cfg(unix)]
mod verrou {
    use super::{cible_canonique, empreinte_fnv1a64, pid_vivant};
    use rustix::fs::{flock, FlockOperation};
    use std::fs::{File, OpenOptions};
    use std::io::{self, Read, Write};
    use std::path::{Path, PathBuf};

    /// Erreur typée de la mise en pont : la prise de fonction est REFUSÉE.
    #[derive(Debug)]
    pub enum ErreurPont {
        /// Une autre instance tient le verrou de cette cible de sortie.
        DejaActif {
            cible: PathBuf,
            /// pid du titulaire si lisible ET vivant (`inconnu` sinon — le
            /// contenu n'est qu'un diagnostic, jamais l'autorité : le flock
            /// seul décide).
            titulaire: Option<u32>,
            verrou: PathBuf,
        },
        /// Verrou présent mais inutilisable (ouverture ou flock impossible
        /// hors « occupé ») : refus conservateur — la sécurité (un seul
        /// écrivain) prime sur la disponibilité.
        VerrouIllisible { verrou: PathBuf, cause: String },
    }

    /// Verrou TENU. La fermeture du fichier le libère ; la mort du processus
    /// aussi — ce n'est pas un fichier drapeau (mêmes termes que le store de
    /// générations, generation.rs:53-55). Le FICHIER n'est jamais délié : il
    /// est réclamé in-place (flock + réécriture du pid) à la re-visite.
    #[derive(Debug)]
    pub struct VerrouPont {
        /// Le fd détenu AU VIVANT du champ EST le verrou (flock au fd) —
        /// jamais lu, jamais unlinké (réclamation in-place à la re-visite) ;
        /// la mort du processus ou le drop libèrent.
        #[expect(dead_code, reason = "le fd vivant EST le verrou (flock), jamais lu")]
        fichier: File,
    }

    /// Chemin du verrou pour une cible de sortie (canonicalisée ici aussi :
    /// les liens symboliques de la passe 23 donnent le même verrou).
    pub fn chemin_verrou(sortie: &Path, prive: &Path) -> PathBuf {
        let empreinte = empreinte_fnv1a64(cible_canonique(sortie).to_string_lossy().as_bytes());
        prive.join(format!("pont-{empreinte:016x}.lock"))
    }

    /// Acquiert le verrou exclusif non bloquant de la cible. `create(true)`
    /// NON exclusif : deux créateurs concurrents ouvrent le MÊME inode —
    /// c'est le flock qui arbitre (pattern generation.rs:104-108).
    pub fn acquerir(sortie: &Path, prive: &Path) -> Result<VerrouPont, ErreurPont> {
        let chemin = chemin_verrou(sortie, prive);
        let mut fichier = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&chemin)
            .map_err(|erreur| ErreurPont::VerrouIllisible {
                verrou: chemin.clone(),
                cause: format!("ouverture impossible : {erreur}"),
            })?;
        match flock(&fichier, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => {
                // Le verrou est à nous : le contenu devient notre pid — un
                // tiers (refusé, ou balayage humain) saura qui le tenait.
                // Une course de lecture concurrente ne peut au pire donner
                // un pid partiel au message de refus : le flock reste l'unique
                // autorité, jamais ce contenu.
                let ecrit = fichier
                    .set_len(0)
                    .and_then(|()| write!(fichier, "{}", std::process::id()));
                if let Err(erreur) = ecrit {
                    return Err(ErreurPont::VerrouIllisible {
                        verrou: chemin,
                        cause: format!("écriture du pid titulaire impossible : {erreur}"),
                    });
                }
                Ok(VerrouPont { fichier })
            }
            Err(erreur) if erreur.kind() == io::ErrorKind::WouldBlock => {
                Err(ErreurPont::DejaActif {
                    cible: cible_canonique(sortie),
                    titulaire: lire_pid_titulaire(&chemin).filter(|pid| pid_vivant(*pid)),
                    verrou: chemin,
                })
            }
            Err(erreur) => Err(ErreurPont::VerrouIllisible {
                verrou: chemin,
                cause: format!("flock : {erreur}"),
            }),
        }
    }

    /// pid titulaire lisible (diagnostic) : premier entier du fichier verrou.
    fn lire_pid_titulaire(chemin: &Path) -> Option<u32> {
        let mut texte = String::new();
        File::open(chemin)
            .and_then(|mut fichier| fichier.read_to_string(&mut texte))
            .ok()?;
        texte.trim().parse().ok()
    }
}

#[cfg(not(unix))]
mod verrou {
    use std::path::{Path, PathBuf};

    /// Hors Unix : aucune exclusion inter-processus (plateforme non
    /// supportée) — mêmes termes que le store de générations (cfg(unix)).
    #[derive(Debug)]
    pub enum ErreurPont {
        DejaActif {
            cible: PathBuf,
            titulaire: Option<u32>,
            verrou: PathBuf,
        },
        VerrouIllisible {
            verrou: PathBuf,
            cause: String,
        },
    }

    pub struct VerrouPont;

    pub fn chemin_verrou(_sortie: &Path, _prive: &Path) -> PathBuf {
        PathBuf::new()
    }

    pub fn acquerir(_sortie: &Path, _prive: &Path) -> Result<VerrouPont, ErreurPont> {
        Ok(VerrouPont)
    }
}

/// Gestion des signaux (P2-1) : SIGINT (ctrl-c), SIGTERM, SIGHUP, SIGQUIT →
/// nettoyage puis mort « tué par le signal ». Le gestionnaire n'appelle QUE
/// des appels système async-signal-safe (unlink(2), sigaction(2), kill(2))
/// sur des chemins FIGÉS à l'avance (`CString` posés avant la création de
/// chaque fichier — jamais d'allocation dans le gestionnaire).
///
/// Invariant de sécurité : ne sont déliés que les artefacts PAR-PID (conf
/// `cava-<pid>-<n>.conf`, temporaire `.colors.json.<pid>.tmp`) — personne
/// d'autre ne peut en dépendre. Le FICHIER VERROU n'est JAMAIS délié, pas
/// même ici : l'unlink d'un verrou pendant la mise en place d'un tiers
/// ouvre la course de double-writer (nouvel inode acquérable pendant qu'un
/// opener en cours peut encore flocker l'ancien) ; le flock est libéré par
/// la mort du processus, le fichier reste réclamable in-place.
#[cfg(unix)]
mod signaux {
    use std::ffi::CString;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::OnceLock;

    static CONF: OnceLock<CString> = OnceLock::new();
    static TMP: OnceLock<CString> = OnceLock::new();
    /// Verrou EFFECTIVEMENT tenu : sans ce drapeau le gestionnaire ne touche
    /// jamais au fichier verrou (un pont REFUSÉ ne doit pas supprimer le
    /// verrou du titulaire — même nom pour la même cible).
    static VERROU_TENU: AtomicBool = AtomicBool::new(false);

    pub fn poser_conf(chemin: &Path) {
        if let Some(cstring) = chemin_cstring(chemin) {
            let _ = CONF.set(cstring);
        }
    }

    pub fn poser_tmp(chemin: &Path) {
        if let Some(cstring) = chemin_cstring(chemin) {
            let _ = TMP.set(cstring);
        }
    }

    pub fn marquer_verrou_tenu() {
        VERROU_TENU.store(true, Ordering::Relaxed);
    }

    fn chemin_cstring(chemin: &Path) -> Option<CString> {
        use std::os::unix::ffi::OsStrExt;
        CString::new(chemin.as_os_str().as_bytes()).ok()
    }

    extern "C" fn sur_signal(sig: libc::c_int) {
        // Zone async-signal-safe : unlink(2) + sigaction(2) + kill(2) et des
        // lectures atomiques lock-free (OnceLock rempli AVANT l'installation
        // du gestionnaire — simple charge atomique au moment du signal).
        for chemin in [CONF.get(), TMP.get()].into_iter().flatten() {
            unsafe { libc::unlink(chemin.as_ptr()) };
        }
        if VERROU_TENU.load(Ordering::Relaxed) {
            // Le verrou est tenu mais son FICHIER n'est jamais délié (voir
            // l'analyse de course en tête de module) : rien à faire ici.
        }
        // Comportement par défaut restitué puis ré-émission : le processus
        // meurt « tué par le signal » (statut honnête pour un superviseur)
        // APRÈS avoir retiré ses artefacts par-pid — jamais ceux d'autrui.
        unsafe {
            let defaut: libc::sigaction = std::mem::zeroed();
            libc::sigaction(sig, &defaut, std::ptr::null_mut());
            libc::kill(libc::getpid(), sig);
        }
    }

    /// Arme les gestionnaires AVANT toute création de fichier : un signal
    /// pendant la mise en place ne laisse rien derrière (statics vides →
    /// unlink sur rien ; chaque static est posé AVANT la création du fichier
    /// qu'il désigne — unlink sur un fichier pas encore créé = ENOENT inoffensif).
    pub fn installer() {
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = sur_signal as *const () as usize;
            libc::sigemptyset(&mut action.sa_mask);
            for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGQUIT] {
                libc::sigaction(sig, &action, std::ptr::null_mut());
            }
        }
    }
}

#[cfg(not(unix))]
mod signaux {
    use std::path::Path;

    pub fn poser_conf(_chemin: &Path) {}
    pub fn poser_tmp(_chemin: &Path) {}
    pub fn marquer_verrou_tenu() {}
    pub fn installer() {}
}

/// Garde-fou de nettoyage (RAII) : conf et temporaire de sortie retirés au
/// retour NORMAL comme à la PANIQUE (déroutement) ; le verrou est gardé en
/// vie jusqu'au bout puis relâché par simple fermeture (jamais délié —
/// fixture persistante, voir `mod verrou`). Les signaux font le même
/// travail via `mod signaux` ; SIGKILL seul échappe à tout code (résidus
/// réclamés au démarrage suivant par balayage des pids morts).
struct Nettoyeur {
    conf: Option<PathBuf>,
    tmp: Option<PathBuf>,
    verrou: Option<verrou::VerrouPont>,
}

impl Drop for Nettoyeur {
    fn drop(&mut self) {
        if let Some(chemin) = self.conf.take() {
            let _ = std::fs::remove_file(chemin);
        }
        if let Some(chemin) = self.tmp.take() {
            let _ = std::fs::remove_file(chemin);
        }
        drop(self.verrou.take()); // fermeture du fd → flock libéré par le noyau
    }
}

fn write_atomic(path: &Path, json: &str) -> io::Result<()> {
    // Temporaire nommé par PID (passe 22) : deux ponts écrivant la même
    // sortie ne se volent plus leur fichier `.tmp`. Le nom vient de l'UNIQUE
    // constructeur [`nom_tmp_sortie`] — nettoyage et écriture visent le
    // même fichier. Le support (disque ou tmpfs derrière le lien passe 23)
    // reste indifférent : temp + rename dans le dossier parent.
    let Some(tmp) = nom_tmp_sortie(path) else {
        return std::fs::write(path, json);
    };
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)
}

/// Lance CAVA et retourne l'enfant. Erreur propre si le binaire est absent :
/// le pont se termine avec un message clair, jamais en panic.
fn spawn_cava(program: &str, config_path: &Path) -> io::Result<Child> {
    Command::new(program)
        .arg("-p")
        .arg(config_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("échec du lancement de CAVA (cava doit être installé) : {error}"),
            )
        })
}

/// Corps du processus (passe 33) : répertoire privé 0700, balayage des
/// résidus de pids morts, verrou exclusif par cible canonique (refus typé →
/// code 6 SANS aucune écriture), conf exclusive, boucle de vie avec relance
/// bornée, nettoyage RAII à toute sortie douce. Retourne le code de sortie
/// du processus (`std::process::exit` fait le reste dans `main`).
fn pont_principal() -> i32 {
    let output_path = output_path();
    // Programme CAVA : « cava » en production ; ISLANSIA_CAVA_PROGRAM est une
    // surcharge EXPLICITE pour sondes et tests (jamais définie en production) —
    // même statut que ISLANSIA_CAVA_OUTPUT.
    let programme = std::env::var("ISLANSIA_CAVA_PROGRAM")
        .ok()
        .filter(|programme| !programme.is_empty())
        .unwrap_or_else(|| "cava".to_owned());

    let prive = match repertoire_prive() {
        Ok(dossier) => dossier,
        Err(error) => {
            eprintln!("islansia-cava : répertoire privé indisponible : {error}");
            return 1;
        }
    };
    // Réclamation des résidus de ponts morts SANS nettoyage possible
    // (SIGKILL) : confs à pid mort dans le répertoire privé. Le balayage
    // des temporaires de sortie attend la VICTOIRE du verrou : un pont
    // refusé ne touche à RIEN hors le répertoire privé.
    balayer_confs_mortes(&prive);

    // Statique du gestionnaire de signaux posée AVANT la création du
    // temporaire (unlink ENOENT inoffensif si le signal tombe trop tôt).
    let tmp_sortie = nom_tmp_sortie(&output_path);
    if let Some(tmp) = &tmp_sortie {
        signaux::poser_tmp(tmp);
    }

    // UN SEUL pont par cible canonique : les deux chemins d'une sortie liée
    // (state/colors.json ↔ sa cible tmpfs, passe 23) partagent le même verrou.
    let verrou_pont = match verrou::acquerir(&output_path, &prive) {
        Ok(verrou) => {
            signaux::marquer_verrou_tenu();
            verrou
        }
        Err(erreur) => {
            match &erreur {
                verrou::ErreurPont::DejaActif {
                    cible,
                    titulaire,
                    verrou,
                } => eprintln!(
                    "islansia-cava : refus — un pont est déjà actif sur la sortie {} (titulaire : pid {}, verrou {}) ; sortie propre, aucune écriture posée",
                    cible.display(),
                    titulaire
                        .map(|pid| pid.to_string())
                        .unwrap_or_else(|| "inconnu".to_owned()),
                    verrou.display()
                ),
                verrou::ErreurPont::VerrouIllisible { verrou, cause } => eprintln!(
                    "islansia-cava : refus conservateur — verrou {} inutilisable : {cause}",
                    verrou.display()
                ),
            }
            return EXIT_PONT_DEJA_ACTIF;
        }
    };

    // Seul le pont VICTORIEUX maintient le dossier de sortie : retire les
    // temporaires `.colors.json.<pid>.tmp` des pids morts (jamais le fichier
    // de sortie, jamais un temporaire vivant).
    balayer_tmp_sortie(&output_path);

    let mut nettoyeur = Nettoyeur {
        conf: None,
        tmp: tmp_sortie,
        verrou: Some(verrou_pont),
    };

    // Statique du gestionnaire posée AVANT la création de la conf.
    let config_path = nom_config_unique(&prive);
    signaux::poser_conf(&config_path);
    if let Err(error) = ecrire_config_au(&config_path) {
        eprintln!("islansia-cava : impossible d'écrire la configuration CAVA : {error}");
        return 1; // Drop du nettoyeur : verrou relâché, rien d'autre créé
    }
    nettoyeur.conf = Some(config_path.clone());

    let code = boucle_de_vie(
        &programme,
        &config_path,
        &output_path,
        &PolitiqueRelance::default(),
    );
    drop(nettoyeur); // conf + tmp retirés, puis verrou relâché (jamais délié)
    code
}

fn main() {
    // Gestionnaires de signaux ARMÉS EN PREMIER : tout fichier créé ensuite
    // (conf, tmp) est couvert par le nettoyage sur SIGINT/SIGTERM/SIGHUP/SIGQUIT.
    #[cfg(unix)]
    signaux::installer();
    let code = pont_principal();
    if code != 0 {
        std::process::exit(code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn parse_rejette_ligne_incomplete() {
        assert!(parse_cava_line("1;2;3").is_none());
        assert!(parse_cava_line("").is_none());
    }

    #[test]
    fn spawn_echoue_proprement_si_binaire_absent() {
        let error = spawn_cava("islansia-cava-binaire-test-absent", Path::new("/dev/null"))
            .expect_err("le lancement d'un binaire inexistant doit échouer");
        assert!(
            error.to_string().contains("cava doit être installé"),
            "message sans contexte utile : {error}"
        );
    }

    #[test]
    fn spawn_reussit_et_stdout_est_pipe() {
        // « true » ignore ses arguments : spawn réussit et stdout est pipé,
        // ce qui couvre aussi le garde-fou `stdout.take()`.
        let mut child = spawn_cava("true", Path::new("/dev/null"))
            .expect("« true » existe dans tout environnement de test Unix");
        assert!(child.stdout.take().is_some(), "stdout doit être pipé");
        let _ = child.wait();
    }

    #[test]
    fn parse_accepte_16_valeurs() {
        let line = "1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16;\n";
        let bands = parse_cava_line(line).unwrap();
        assert_eq!(bands.len(), 16);
        assert_eq!(bands[15], 16.0);
    }

    #[test]
    fn parse_trame_reelle_mesuree_ascii() {
        // Mesure passe 42 (2026-11-14) : trame verbatim capturée sur cava
        // 0.10.2-7.fc44 avec la config de production (CONFIG_CAVA verbatim +
        // entrée fifo isolée — aucun contact PipeWire ni état de session —,
        // sinus pleine échelle 440+4400 Hz : pics mesurés dans les bandes
        // ~6 et ~13). 16 entiers NON NÉGATIFS 0..ascii_max_range (défaut
        // 1000), séparés par « ; », terminés par « \n » ; aucune trame
        // miroir (channels = mono), aucun négatif sur toute la capture.
        let line = "5;8;12;0;0;0;914;339;1;0;0;0;0;686;0;0;\n";
        let bands = parse_cava_line(line).unwrap();
        assert_eq!(
            bands,
            vec![
                5.0, 8.0, 12.0, 0.0, 0.0, 0.0, 914.0, 339.0, 1.0, 0.0, 0.0, 0.0, 0.0, 686.0, 0.0,
                0.0
            ]
        );
    }

    #[test]
    fn parse_garde_hauteurs_sans_repli_signe() {
        // Mesure passe 42 : le format ascii porte des hauteurs NON SIGNÉES
        // (mesurées jusqu'au haut de la plage — 1000 = ascii_max_range) ; un
        // éventuel chemin binaire futur (u16 LE, voir CONFIG_CAVA) ne doit
        // jamais contaminer ce parseur : 32768 et 65535 restent positifs.
        let line = "65535;".repeat(16);
        let bands = parse_cava_line(&line).unwrap();
        assert!(bands.iter().all(|&b| b == 65535.0));
        let line = "32768;".repeat(16);
        let bands = parse_cava_line(&line).unwrap();
        assert!(bands.iter().all(|&b| b == 32768.0));
    }

    #[test]
    fn parse_refuse_sequences_adverses() {
        // Champ vide au milieu (16 champs, un illisible → 15 valeurs) :
        let ligne_champ_vide = format!("1;;{}", "2;".repeat(14));
        assert!(parse_cava_line(&ligne_champ_vide).is_none());
        // Séparateurs seuls ; 15 valeurs ; 17 valeurs ; non numérique :
        assert!(parse_cava_line(";;;;;;;;;;;;;;;;").is_none());
        assert!(parse_cava_line("1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;").is_none());
        assert!(parse_cava_line("1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16;17;").is_none());
        assert!(parse_cava_line("a;b;c;d;e;f;g;h;i;j;k;l;m;n;o;p;").is_none());
    }

    #[test]
    fn parse_negatives_ascii_comportement_documente() {
        // Mesure passe 42 : le cava réel n'émet JAMAIS de négatif en ascii
        // (output/raw.c v0.10.2 borne chaque barre 0..ascii_range ; 0 négatif
        // sur 1515 + 120 + 120 trames mesurées). Le parseur f64 accepterait
        // pourtant une valeur négative — comportement épinglé TEL QUEL :
        // aucun changement fonctionnel sans trame réelle négative mesurée
        // pour le justifier.
        let line = "-5;".repeat(16);
        let bands = parse_cava_line(&line).unwrap();
        assert!(bands.iter().all(|&b| b == -5.0));
    }

    #[test]
    fn max_glissant_amortit_les_pics() {
        let mut sm = SlidingMax::new();
        // Première trame : pic=100 → max glissant = 100 * 1.20 = 120
        let b1 = sm.push_and_scale(&[
            0.0, 50.0, 100.0, 25.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ]);
        assert!((b1[2] - 83.333).abs() < 1.0); // 100 / (100*1.20) * 100 ≈ 83.3
        assert!((b1[1] - 41.666).abs() < 1.0); // 50 / 120 * 100 ≈ 41.7

        // Deuxième trame : pic=10 → max glissant reste 120
        let b2 = sm.push_and_scale(&[10.0; 16]);
        assert!((b2[0] - 8.333).abs() < 1.0); // 10 / 120 * 100 ≈ 8.3
    }

    #[test]
    fn headroom_empeche_saturation_permanente() {
        let mut sm = SlidingMax::new();
        // Pic stable à 100 → max glissant ≈ 120 (headroom 20%)
        let b = sm.push_and_scale(&[100.0; 16]);
        // Même la bande max ne doit pas être à 100 : elle est à 100/120*100 ≈ 83.3
        assert!(b[0] < 100.0);
        assert!(b[0] > 80.0);
    }

    #[test]
    fn silence_reste_a_zero() {
        let mut sm = SlidingMax::new();
        let b = sm.push_and_scale(&[0.0; 16]);
        assert!(b.iter().all(|&x| x == 0.0));
    }

    #[test]
    fn energy_to_hex_oklch_silence_donne_garde_fou_luminance() {
        let hex = energy_to_hex_oklch(0.0);
        // Le silence (#003737 ou similaire) doit avoir une luminance ≥ MINIMUM_LUMINANCE.
        // On vérifie juste que ça produit une hex valide et pas du noir pur.
        assert_eq!(hex.len(), 7);
        assert_ne!(hex, "#000000");
    }

    #[test]
    fn energy_to_hex_oklch_energie_max_donne_couleur_vive() {
        let hex = energy_to_hex_oklch(100.0);
        assert_eq!(hex.len(), 7);
        // L'énergie max doit produire quelque chose de lumineux, pas du noir.
        let r = u8::from_str_radix(&hex[1..3], 16).unwrap();
        let g = u8::from_str_radix(&hex[3..5], 16).unwrap();
        let b = u8::from_str_radix(&hex[5..7], 16).unwrap();
        let lum = 0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64;
        assert!(
            lum > 128.0,
            "énergie max doit être lumineuse, luminance={lum}"
        );
    }

    // ------------------------------------------------------------------
    // Passe 22 — heartbeat, payload silence, relance bornée, exit code
    // ------------------------------------------------------------------

    #[test]
    fn payload_silence_bandes_zero_champ_etat_heartbeat() {
        let silence = silence_payload();
        assert!(!silence.cava_alive, "le silence porte l'état « mort »");
        assert_eq!(silence.bands, vec![0.0; 16]);
        assert!(silence.heartbeat_ms > 0, "heartbeat présent");
        let hex_silence = energy_to_hex_oklch(0.0);
        assert_eq!(silence.top_left, hex_silence);
        assert_eq!(silence.top_right, hex_silence);
        assert_eq!(silence.bot_left, hex_silence);
        assert_eq!(silence.bot_right, hex_silence);
        assert!(silence.band_colors.iter().all(|hex| hex == &hex_silence));
        // Passe 36 : le silence publie energy_avg = 0 (énergie AVANT plancher)
        // tant dans la struct que dans le JSON sérialisé.
        assert_eq!(silence.energy_avg, 0.0, "silence : énergie vraie nulle");
        // Sérialisation : le champ d'état est bien présent dans le JSON écrit.
        let json = serde_json::to_string(&silence).unwrap();
        assert!(json.contains("\"cava_alive\":false"), "json={json}");
        assert!(json.contains("\"heartbeat_ms\":"), "json={json}");
        assert!(json.contains("\"energy_avg\":0"), "json={json}");
    }

    #[test]
    fn payload_vivant_comporte_heartbeat_et_cava_alive() {
        let mut sm = SlidingMax::new();
        let payload = payload_vivant(&[5.0; 16], &mut sm);
        assert!(payload.cava_alive);
        assert!(payload.heartbeat_ms > 0);
        let json = serde_json::to_string(&payload).unwrap();
        assert!(json.contains("\"cava_alive\":true"), "json={json}");
        assert!(json.contains("\"heartbeat_ms\":"), "json={json}");
    }

    // ------------------------------------------------------------------
    // Passe 36 — énergie distincte des couleurs (champ energy_avg)
    // ------------------------------------------------------------------

    #[test]
    fn trames_nulles_vivantes_publient_energy_avg_zero() {
        // Silence de TRAMES NULLES (CAVA vivant, flux muet) : même contrat que
        // le silence de mort — energy_avg = 0 (les hex, elles, sont planchées).
        let mut sm = SlidingMax::new();
        let payload = payload_vivant(&[0.0; 16], &mut sm);
        assert!(payload.cava_alive, "trames nulles ≠ mort du flux");
        assert_eq!(payload.bands, vec![0.0; 16]);
        assert_eq!(payload.energy_avg, 0.0, "énergie vraie nulle au silence");
    }

    #[test]
    fn energy_avg_egal_la_moyenne_des_energies_de_zone_avant_plancher() {
        // energy_avg = moyenne des 4 énergies de zone (mêmes valeurs qui
        // alimentent energy_to_hex_oklch), normalisation identique aux bandes.
        let mut sm = SlidingMax::new();
        let payload = payload_vivant(&[50.0; 16], &mut sm);
        // Max glissant neuf, trame uniforme : effective_max = 50*1.2 → bandes
        // 83.333… → énergies de zone 83.333… → energy_avg 83.333…
        let attendu = avg(&bands_to_colors(&payload.bands));
        assert!(
            (payload.energy_avg - attendu).abs() < 1e-9,
            "energy_avg={} ≠ moyenne des zones {attendu}",
            payload.energy_avg
        );
        assert!(
            (payload.energy_avg - 100.0 / 1.2).abs() < 1e-9,
            "cas uniforme calibré : attendu ~83.333"
        );
    }

    #[test]
    fn energy_avg_avant_plancher_tandis_que_les_hex_sont_planchees() {
        // Amorce le max glissant (trame forte) puis trame faible : les
        // énergies de zone retombent ~3.33/100 — zone où le plancher
        // luminance s'applique aux hex. Le payload porte ALORS les deux
        // vérités : hex planchées (luminance ≥ 0.08) ET energy_avg bas.
        let mut sm = SlidingMax::new();
        let _ = payload_vivant(&[100.0; 16], &mut sm);
        let payload = payload_vivant(&[4.0; 16], &mut sm);
        let attendu = avg(&bands_to_colors(&payload.bands));
        assert!((payload.energy_avg - attendu).abs() < 1e-9);
        assert!(
            payload.energy_avg < 10.0,
            "énergie vraie basse : {}",
            payload.energy_avg
        );
        let canal = |hex: &str, i: usize| {
            let v = u8::from_str_radix(&hex[i..i + 2], 16).unwrap() as f64 / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        for hex in [
            &payload.top_left,
            &payload.top_right,
            &payload.bot_left,
            &payload.bot_right,
        ] {
            // L'hex publiée est bien le token PLANCHÉ de l'énergie vraie :
            // même sortie que le pipeline garde-fou alimenté par energy_avg.
            assert_eq!(
                *hex,
                energy_to_hex_oklch(attendu),
                "hex = f(énergie vraie) planchée"
            );
            // Luminance linéaire décodée ~0.079 : le plancher est ENGAGÉ (une
            // énergie 3.33 non planchée donnerait ~0.007). Tolérance : la
            // quantification u8 de linear_to_hex peut perdre ~0.0008.
            let lum = 0.2126 * canal(hex, 1) + 0.7152 * canal(hex, 3) + 0.0722 * canal(hex, 5);
            assert!(
                lum >= MINIMUM_LUMINANCE - 0.002,
                "hex {hex} non planchée (luminance linéaire {lum})"
            );
        }
    }

    // ------------------------------------------------------------------
    // Passe 37 — P2-5 : TRANCHES DU SERPENT distinctes (§5 architecture)
    //
    // Parcours spécifié (architecture-pleamar.md:141-151) : périphérique,
    // « serpent de la bande 1 vers la 16 » — haut balayé gauche→droite
    // (bandes 1–5), flancs alternés (6/8/10 gauche, 7/9/11 droite, de haut
    // en bas), bas balayé gauche→droite (12–16). L'ancien mapping moyennait
    // la MÊME tranche haut pour TL et TR (de facto 2 zones, audit conseil
    // Feuille_de_route:170/643/704) : ces tests l'épinglent au contra.
    // ------------------------------------------------------------------

    #[test]
    fn zones_serpent_quatre_coins_exclusifs() {
        // Les 4 bandes de coin du serpent n'allument QUE leur zone :
        // bande 1 (idx 0) → TL, 5 (idx 4) → TR, 12 (idx 11) → BL,
        // 16 (idx 15) → BR. L'ancien mapping rendait les coins 1 et 5
        // MUETS (aucune tranche) et 12/16 indiscernables (BL == BR).
        for (indice, zone) in [(0usize, 0usize), (4, 1), (11, 2), (15, 3)] {
            let mut bandes = vec![0.0; 16];
            bandes[indice] = 100.0;
            let zones = bands_to_colors(&bandes);
            for (z, &energie) in zones.iter().enumerate() {
                if z == zone {
                    assert!(
                        energie > 0.0,
                        "bande {indice} (coin du serpent) doit allumer la zone {z} : {zones:?}"
                    );
                } else {
                    assert!(
                        energie == 0.0,
                        "bande {indice} ne doit PAS allumer la zone {z} : {zones:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn zones_serpent_flancs_exclusifs_gauche_droite() {
        // Flancs alternés : 6/8/10 GAUCHE (idx 5/7/9), 7/9/11 DROITE
        // (idx 6/8/10). Une bande de flanc ne fuit JAMAIS vers les zones
        // de l'autre côté — l'ancien code moyennait bands[5..=9] vs
        // bands[6..=10] : contamination croisée 7,9 ↔ 8,10.
        let mut droit = vec![0.0; 16];
        droit[6] = 100.0; // bande 7 (1-based) : flanc DROIT
        let zones = bands_to_colors(&droit);
        assert!(
            zones[1] > 0.0 && zones[3] > 0.0,
            "flanc droit → TR/BR : {zones:?}"
        );
        assert!(
            zones[0] == 0.0 && zones[2] == 0.0,
            "flanc droit ne fuit pas à gauche : {zones:?}"
        );

        let mut gauche = vec![0.0; 16];
        gauche[5] = 100.0; // bande 6 (1-based) : flanc GAUCHE
        let zones = bands_to_colors(&gauche);
        assert!(
            zones[0] > 0.0 && zones[2] > 0.0,
            "flanc gauche → TL/BL : {zones:?}"
        );
        assert!(
            zones[1] == 0.0 && zones[3] == 0.0,
            "flanc gauche ne fuit pas à droite : {zones:?}"
        );
    }

    #[test]
    fn zones_serpent_rampe_montante_valeurs_exactes() {
        // Rampe montante bandes 1..8 (idx 0..7 = 10..80), 9..16 muettes.
        // Valeurs attendues recalculées À LA MAIN (jamais via
        // bands_to_colors — sinon le test se vautrerait avec le code) :
        //   TL = 0.7×avg(10,20,30) + 0.3×avg(60,80,0) = 14 + 14 = 28
        //   TR = 0.7×avg(30,40,50) + 0.3×avg(70,0,0)  = 28 + 7  = 35
        //   BL = 0.7×0            + 0.3×avg(60,80,0)  = 0  + 14  = 14
        //   BR = 0.7×0            + 0.3×avg(70,0,0)   = 0  + 7   = 7
        // L'ANCIEN mapping donnait [33.6, 30, 12.6, 9] — le SENS de
        // l'asymétrie du haut est inversé : le serpent traverse le haut
        // gauche→droite (1→5), la rampe montante culmine à droite.
        let bandes: Vec<f64> = (0..16)
            .map(|i| if i < 8 { (i + 1) as f64 * 10.0 } else { 0.0 })
            .collect();
        let zones = bands_to_colors(&bandes);
        let attendu = [28.0, 35.0, 14.0, 7.0];
        for (obtenu, &attend) in zones.iter().zip(&attendu) {
            assert!(
                (obtenu - attend).abs() < 1e-9,
                "zones {zones:?} ≠ attendu {attendu:?}"
            );
        }
        assert!(
            zones[1] > zones[0],
            "rampe montante : TR > TL (serpent L→R)"
        );
    }

    #[test]
    fn zones_serpent_rampe_descendante_asymetrie_inversee() {
        // Même rampe en DESCENDANT (80..10) : l'ordre des tranches
        // s'inverse, TL domine — l'asymétrie suit le parcours dans les
        // deux sens (pin du conseil, Feuille_de_route:728).
        let bandes: Vec<f64> = (0..16)
            .map(|i| if i < 8 { (8 - i) as f64 * 10.0 } else { 0.0 })
            .collect();
        let zones = bands_to_colors(&bandes);
        assert!(
            zones[0] > zones[1],
            "rampe descendante : TL > TR ({zones:?})"
        );
        assert!(
            zones[0] > zones[2] && zones[2] > zones[3],
            "ordre des tranches respecté TL > BL > BR : {zones:?}"
        );
    }

    #[test]
    fn zones_serpent_symetrie_et_aucune_bande_morte() {
        // Audio symétrique → zones symétriques (TL == TR, BL == BR) : la
        // distinction gauche/droite est portée par les TRANCHES, pas par
        // un biais caché.
        let zones = bands_to_colors(&[50.0; 16]);
        assert!(
            (zones[0] - zones[1]).abs() < 1e-9 && (zones[2] - zones[3]).abs() < 1e-9,
            "entrée symétrique → sortie symétrique : {zones:?}"
        );
        // Et AUCUNE bande n'est morte : chacune des 16 allume au moins une
        // zone (les centres 3 et 14 sont les frontières de dégradé
        // partagées, §5:152). L'ancien mapping rendait les bandes 1 et 5
        // muettes pour les zones.
        for indice in 0..16 {
            let mut bandes = vec![0.0; 16];
            bandes[indice] = 100.0;
            assert!(
                bands_to_colors(&bandes).iter().any(|&e| e > 0.0),
                "bande {indice} (idx 0-based) n'allume aucune zone"
            );
        }
    }

    #[test]
    fn champ_energy_avg_additif_dans_le_json_et_compte_dans_l_empreinte() {
        // ADDITIF (contrat passe 22 étendu) : la clé apparaît dans le JSON ;
        // l'empreinte de mémoïsation la couvre (un changement d'énergie est
        // une écriture, un silence répété reste muet).
        let base = silence_payload();
        let json = serde_json::to_string(&base).unwrap();
        assert!(json.contains("\"energy_avg\":"), "json={json}");
        let mut modifie = base.clone();
        modifie.energy_avg = 42.5;
        let json2 = serde_json::to_string(&modifie).unwrap();
        assert!(json2.contains("\"energy_avg\":42.5"), "json={json2}");
        assert_ne!(
            empreinte(&base),
            empreinte(&modifie),
            "l'énergie fait partie de l'état"
        );
    }

    #[test]
    fn reader_interrompu_publie_silence_et_heartbeat() {
        // FAKE READER (Cursor) : deux trames valides puis EOF — la mort du
        // lecteur publie le payload silence. Aucun vrai CAVA, aucun PipeWire.
        let dossier =
            std::env::temp_dir().join(format!("islansia-cava-test-{}-silence", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        let sortie = dossier.join("colors-silence.json");
        let trames = "1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16;\n0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;\n";
        let mut sm = SlidingMax::new();
        // last_write vieilli : la première trame vivante est réellement écrite
        // (cadence 100 ms inchangée), puis le silence l'écrase à l'EOF.
        let mut last_write = Instant::now() - Duration::from_millis(200);
        let mut editeur = Editeur::new(sortie.clone());
        boucle_lecture(Cursor::new(trames), &mut editeur, &mut sm, &mut last_write)
            .expect("le lecteur factice se termine normalement (EOF = mort simulée)");
        let json = std::fs::read_to_string(&sortie).unwrap();
        let payload: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(payload["cava_alive"], serde_json::json!(false));
        let bandes = payload["bands"].as_array().expect("bands en tableau");
        assert_eq!(bandes.len(), 16, "16 bandes dans le silence");
        assert!(bandes.iter().all(|b| b.as_f64().unwrap() == 0.0));
        assert!(payload["heartbeat_ms"].as_u64().unwrap() > 0);
        assert_eq!(
            payload["top_left"],
            serde_json::json!(energy_to_hex_oklch(0.0))
        );
        assert_eq!(payload["band_colors"].as_array().unwrap().len(), 16);
        let _ = std::fs::remove_file(&sortie);
        let _ = std::fs::remove_dir(&dossier);
    }

    #[test]
    #[cfg(unix)]
    fn morts_repetees_epuisent_la_relance_et_sortent_en_5() {
        // « true » se termine immédiatement : chaque tentative meurt au
        // premier EOF. Après épuisement du budget (3 tentatives, backoff nul
        // en test), le pont sort avec le code distinct EXIT_MORT_CAVA —
        // jamais de code 0 après la mort de CAVA.
        let politique = PolitiqueRelance {
            max_tentatives: 3,
            backoff_initial: Duration::ZERO,
        };
        let prive = prive_test("relance");
        let config = ecrire_config(&prive).expect("config unique par PID écrite");
        let dossier = prive.with_extension("sortie-relance");
        std::fs::create_dir_all(&dossier).unwrap();
        let sortie = dossier.join("colors-relance.json");
        let code = boucle_de_vie("true", &config, &sortie, &politique);
        assert_eq!(
            code, EXIT_MORT_CAVA,
            "le code de mort de CAVA est distinct de 0"
        );
        assert_eq!(EXIT_MORT_CAVA, 5, "code documenté = 5");
        let json = std::fs::read_to_string(&sortie).unwrap();
        assert!(
            json.contains("\"cava_alive\":false"),
            "le dernier payload écrit est le silence : {json}"
        );
        let _ = std::fs::remove_file(&sortie);
        let _ = std::fs::remove_file(&config);
        let _ = std::fs::remove_dir(&dossier);
        let _ = std::fs::remove_dir(&prive);
    }

    #[test]
    #[cfg(unix)]
    fn binaire_absent_sort_en_1_et_n_ecrit_rien() {
        // Binaire absent : échec de lancement → code 1 (comportement conservé),
        // AUCUN payload écrit — CAVA n'a jamais vécu, colors.json n'est pas
        // touché (le silence n'a de sens qu'après une mort, pas avant une vie).
        let politique = PolitiqueRelance {
            max_tentatives: 3,
            backoff_initial: Duration::ZERO,
        };
        let prive = prive_test("absent");
        let config = ecrire_config(&prive).unwrap();
        let dossier = prive.with_extension("sortie-absent");
        std::fs::create_dir_all(&dossier).unwrap();
        let sortie = dossier.join("colors-absent.json");
        let code = boucle_de_vie(
            "islansia-cava-binaire-test-absent",
            &config,
            &sortie,
            &politique,
        );
        assert_eq!(code, 1);
        assert!(
            !sortie.exists(),
            "aucun payload ne doit être écrit sans CAVA vivant"
        );
        let _ = std::fs::remove_file(&config);
        let _ = std::fs::remove_dir(&dossier);
        let _ = std::fs::remove_dir(&prive);
    }

    #[test]
    #[cfg(unix)]
    fn config_ecrite_nom_unique_par_pid() {
        // Passe 22 conservée (noms uniques par PID + compteur, contenu intact)
        // ; passe 33 : ils vivent dans le RÉPERTOIRE PRIVÉ du test (0700), plus
        // jamais dans l'espace partagé /tmp/islansia-cava.
        use std::os::unix::fs::PermissionsExt;
        let prive = prive_test("unique");
        let premier = ecrire_config(&prive).unwrap();
        let second = ecrire_config(&prive).unwrap();
        assert_ne!(premier, second, "les noms de config doivent être uniques");
        let nom = premier.file_name().unwrap().to_string_lossy();
        assert!(nom.contains(&std::process::id().to_string()), "nom={nom}");
        assert!(premier.starts_with(&prive), "conf dans le répertoire privé");
        let mode = std::fs::metadata(&premier).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "conf 0600 (mode={mode:o})");
        let contenu = std::fs::read_to_string(&premier).unwrap();
        assert!(contenu.contains("bars = 16"));
        assert!(contenu.contains("data_format = ascii"));
        let _ = std::fs::remove_dir_all(&prive);
    }

    /// Répertoire privé de test (sous le temp dir, jamais le runtime réel) —
    /// même construction que `repertoire_prive_sous` : 0700 garanti.
    #[cfg(unix)]
    fn prive_test(tag: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!(
            "islansia-cava-test-{}-prive-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let prive = repertoire_prive_sous(&base).expect("répertoire privé de test");
        for dossier in [&base, &prive] {
            let mode = std::fs::metadata(dossier).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700, "privé 0700 : {dossier:?}");
        }
        prive
    }

    // ------------------------------------------------------------------
    // Passe 33 (Phase 2 P2-1) — répertoire privé, verrou exclusif,
    // cible canonique, balayages, cleanup par panique
    // ------------------------------------------------------------------

    #[test]
    #[cfg(unix)]
    fn repertoire_prive_sous_est_idempotent_et_0700_meme_si_preexistant() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!(
            "islansia-cava-test-{}-prive-preexistant",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        // Simule la création par session-manuelle.sh (umask courant) : le
        // chmod explicite de `repertoire_prive_sous` doit le ramener à 0700.
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(base.join("pont")).unwrap();
        let prive = repertoire_prive_sous(&base).unwrap();
        assert_eq!(prive, base.join("pont"));
        for dossier in [&base, &prive] {
            let mode = std::fs::metadata(dossier).unwrap().permissions().mode();
            assert_eq!(
                mode & 0o777,
                0o700,
                "préexistant ramené à 0700 : {dossier:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    #[cfg(unix)]
    fn config_residu_de_pid_recycle_est_reclame() {
        // Résidu d'une vie antérieure au même pid (crash SIGKILL + recyclage) :
        // `create_new` échoue (AlreadyExists) → réclamation sûre (répertoire
        // privé, pids vivants uniques) puis re-création exclusive.
        let prive = prive_test("residu");
        let chemin = prive.join(format!("cava-{}-999.conf", std::process::id()));
        std::fs::write(&chemin, "residu-crash-sans-nettoyage").unwrap();
        ecrire_config_au(&chemin).expect("résidu réclamé");
        let contenu = std::fs::read_to_string(&chemin).unwrap();
        assert!(
            contenu.contains("data_format = ascii"),
            "la config réclamée a le bon contenu : {contenu}"
        );
        let _ = std::fs::remove_dir_all(&prive);
    }

    #[test]
    fn empreinte_fnv1a64_est_stable_et_distincte() {
        // Vecteurs FNV-1a 64 publiés : déterminisme et valeurs imposées.
        assert_eq!(empreinte_fnv1a64(b""), 0xcbf29ce484222325);
        assert_eq!(empreinte_fnv1a64(b"a"), 0xaf63dc4c8601ec8c);
        assert_eq!(
            empreinte_fnv1a64(b"/tmp/a.json"),
            empreinte_fnv1a64(b"/tmp/a.json"),
            "déterministe"
        );
        assert_ne!(
            empreinte_fnv1a64(b"/tmp/a.json"),
            empreinte_fnv1a64(b"/tmp/b.json"),
            "cibles distinctes → empreintes distinctes"
        );
    }

    #[test]
    #[cfg(unix)]
    fn cible_canonique_resout_les_liens_avec_et_sans_fichier() {
        use std::os::unix::fs::symlink;
        let base =
            std::env::temp_dir().join(format!("islansia-cava-test-{}-cible", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("reel")).unwrap();
        std::fs::write(base.join("reel/colors.json"), "{}").unwrap();
        symlink(base.join("reel"), base.join("lien")).unwrap();
        // Fichier EXISTANT : les deux chemins résolvent au même inode cible.
        assert_eq!(
            cible_canonique(&base.join("lien/colors.json")),
            cible_canonique(&base.join("reel/colors.json")),
            "lien symbolique passe 23 → même cible"
        );
        // Fichier ENCORE INEXISTANT (première vie) : canonicalisation par le
        // parent — même verrou pour `state/neuf.json` et sa cible tmpfs.
        assert_eq!(
            cible_canonique(&base.join("lien/neuf.json")),
            cible_canonique(&base.join("reel/neuf.json")),
            "canonicalisation par le parent quand le fichier n'existe pas"
        );
        assert_ne!(
            cible_canonique(&base.join("lien/neuf.json")),
            cible_canonique(&base.join("lien/colors.json")),
            "fichiers distincts → cibles distinctes"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    #[cfg(unix)]
    fn verrou_exclut_le_second_pont_meme_cible_et_reprend_apres_liberation() {
        let prive = prive_test("verrou");
        let cible_a = PathBuf::from(format!(
            "/tmp/islansia-cava-test-{}-cible-a.json",
            std::process::id()
        ));
        let cible_b = PathBuf::from(format!(
            "/tmp/islansia-cava-test-{}-cible-b.json",
            std::process::id()
        ));
        let premier = verrou::acquerir(&cible_a, &prive).expect("premier pont acquis");
        // Second pont, MÊME cible : refus TYPOÉ avec le pid du titulaire.
        match verrou::acquerir(&cible_a, &prive) {
            Err(verrou::ErreurPont::DejaActif {
                titulaire,
                verrou: chemin,
                ..
            }) => {
                assert_eq!(titulaire, Some(std::process::id()), "pid titulaire cité");
                assert_eq!(
                    std::fs::read_to_string(&chemin).unwrap().trim(),
                    std::process::id().to_string(),
                    "le verrou porte le pid du titulaire"
                );
            }
            autre => panic!("refus DejaActif attendu, obtenu : {autre:?}"),
        }
        // Cible DISTINCTE : pas de conflit (verrou par cible, pas global).
        let autre = verrou::acquerir(&cible_b, &prive).expect("cible distincte");
        drop(autre);
        // Libération (drop = fermeture fd) → reprise immédiate possible.
        drop(premier);
        verrou::acquerir(&cible_a, &prive).expect("verrou repris après libération");
        // Nettoyage du test : verrou relâché puis fichiers retirés.
        let _ = std::fs::remove_dir_all(&prive);
    }

    #[test]
    #[cfg(unix)]
    fn verrou_partage_entre_le_lien_et_sa_cible_reelle() {
        use std::os::unix::fs::symlink;
        let prive = prive_test("verrou-lien");
        let base = std::env::temp_dir().join(format!(
            "islansia-cava-test-{}-verrou-lien-sortie",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("reel")).unwrap();
        std::fs::write(base.join("reel/colors.json"), "{}").unwrap();
        symlink(base.join("reel"), base.join("lien")).unwrap();
        // Deux chemins, MÊME cible canonique → le second est refusé.
        let premier =
            verrou::acquerir(&base.join("lien/colors.json"), &prive).expect("verrou par le lien");
        let second = verrou::acquerir(&base.join("reel/colors.json"), &prive);
        assert!(
            matches!(second, Err(verrou::ErreurPont::DejaActif { .. })),
            "le chemin direct doit viser le MÊME verrou que le lien : {second:?}"
        );
        drop(premier);
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&prive);
    }

    #[test]
    #[cfg(unix)]
    fn balayage_confs_retire_les_morts_et_conserve_les_vivants() {
        let prive = prive_test("balayage");
        // conf du TESTEUR lui-même (pid vivant) : conservée.
        let vivante = prive.join(format!("cava-{}-0.conf", std::process::id()));
        std::fs::write(&vivante, "vivante").unwrap();
        // conf d'un pid MORT : réellement mort (enfant récolté), pas une
        // invention — spawn « true » puis wait = pid disparu de /proc.
        let mut mort = Command::new("true")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn true");
        let pid_mort = mort.id();
        mort.wait().unwrap();
        let morte = prive.join(format!("cava-{pid_mort}-0.conf"));
        std::fs::write(&morte, "morte").unwrap();
        // Entités hors motif strict : TOUJOURS conservées.
        let etrangere = prive.join("cava-abc.conf");
        std::fs::write(&etrangere, "hors-motif").unwrap();
        balayer_confs_mortes(&prive);
        assert!(vivante.exists(), "conf d'un pid vivant conservée");
        assert!(!morte.exists(), "conf d'un pid mort réclamée");
        assert!(etrangere.exists(), "hors motif : jamais touchée");
        let _ = std::fs::remove_dir_all(&prive);
    }

    #[test]
    #[cfg(unix)]
    fn balayage_tmp_ne_touche_que_le_motif_a_pid_mort() {
        let prive = prive_test("tmp");
        let dossier = prive.with_extension("sortie-tmp");
        std::fs::create_dir_all(&dossier).unwrap();
        let sortie = dossier.join("colors.json");
        // pid réellement mort (enfant récolté).
        let mut mort = Command::new("true").stdout(Stdio::null()).spawn().unwrap();
        let pid_mort = mort.id();
        mort.wait().unwrap();
        // Motif EXACT du pont à pid mort → retiré.
        let tmp_mort = dossier.join(format!(".colors.json.{pid_mort}.tmp"));
        std::fs::write(&tmp_mort, "{}").unwrap();
        // Même motif à pid VIVANT (le testeur) → conservé.
        let tmp_vivant = dossier.join(format!(".colors.json.{}.tmp", std::process::id()));
        std::fs::write(&tmp_vivant, "{}").unwrap();
        // Autre nom → jamais touché.
        let autre = dossier.join(format!(".autres.json.{pid_mort}.tmp"));
        std::fs::write(&autre, "{}").unwrap();
        // Fichier de sortie lui-même → jamais touché.
        std::fs::write(&sortie, "{\"final\":true}").unwrap();
        balayer_tmp_sortie(&sortie);
        assert!(!tmp_mort.exists(), "temporaire à pid mort réclamé");
        assert!(tmp_vivant.exists(), "temporaire d'un pid vivant conservé");
        assert!(autre.exists(), "autre nom : jamais touché");
        assert!(sortie.exists(), "le fichier de sortie n'est jamais touché");
        let _ = std::fs::remove_dir_all(&dossier);
        let _ = std::fs::remove_dir_all(&prive);
    }

    #[test]
    fn nettoyeur_sauve_la_sortie_sur_panique() {
        // PANIQUE (déroutement) : le garde RAII retire conf et tmp — preuve
        // du chemin « panic » du cleanup total (le verrou, lui, est seulement
        // relâché par fermeture : fixture jamais déliée, cf. mod verrou).
        let base =
            std::env::temp_dir().join(format!("islansia-cava-test-{}-panique", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let conf = base.join("cava-1-0.conf");
        let tmp = base.join(".colors.json.1.tmp");
        std::fs::write(&conf, "conf").unwrap();
        std::fs::write(&tmp, "tmp").unwrap();
        let resultat = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let nettoyeur = Nettoyeur {
                conf: Some(conf.clone()),
                tmp: Some(tmp.clone()),
                verrou: None,
            };
            let _ = &nettoyeur;
            panic!("boom");
        }));
        assert!(resultat.is_err(), "la panique a bien eu lieu");
        assert!(!conf.exists(), "conf retirée à la panique");
        assert!(!tmp.exists(), "tmp retiré à la panique");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    #[cfg(unix)]
    fn write_atomic_et_nom_tmp_partagent_le_meme_fichier() {
        // write_atomic utilise l'UNIQUE constructeur nom_tmp_sortie : le
        // nettoyage (garde/signaux/balayage) vise exactement le bon fichier.
        let prive = prive_test("tmpname");
        let dossier = prive.with_extension("sortie-tmpname");
        std::fs::create_dir_all(&dossier).unwrap();
        let sortie = dossier.join("colors.json");
        let attendu = dossier.join(format!(".colors.json.{}.tmp", std::process::id()));
        assert_eq!(nom_tmp_sortie(&sortie), Some(attendu.clone()));
        write_atomic(&sortie, "{\"ok\":true}").unwrap();
        assert!(sortie.exists(), "sortie écrite");
        assert!(!attendu.exists(), "temporaire renommé (plus aucun .tmp)");
        let _ = std::fs::remove_dir_all(&dossier);
        let _ = std::fs::remove_dir_all(&prive);
    }

    // ------------------------------------------------------------------
    // Passe 23 (action 6) — mémoïsation : silence = zéro écriture
    // ------------------------------------------------------------------

    #[test]
    fn memoisation_trame_identique_ne_reecrit_pas() {
        // Deux trames VIVANTES identiques : la seconde (heartbeat différent
        // ou non) ne doit PAS réécrire le fichier — l'empreinte (payload
        // sérialisé sans heartbeat) est identique. Une trame CHANGÉE réécrit.
        let dossier =
            std::env::temp_dir().join(format!("islansia-cava-test-{}-memo", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        let sortie = dossier.join("colors-memo.json");
        let mut sm = SlidingMax::new();
        let mut editeur = Editeur::new(sortie.clone());

        let trame = [5.0_f64; 16];
        let premier = payload_vivant(&trame, &mut sm);
        assert!(
            editeur.publier(&premier).expect("première écriture"),
            "le premier payload d'une vie est toujours écrit"
        );
        assert_eq!(editeur.ecrits, 1);

        let second = payload_vivant(&trame, &mut sm); // max glissant inchangé → contenu identique
        assert!(
            !editeur.publier(&second).expect("payload identique"),
            "une trame identique ne doit PAS réécrire"
        );
        assert_eq!(editeur.ecrits, 1, "toujours UNE seule écriture");

        // Deux payloads ne différant QUE par le heartbeat ne réécrivent pas :
        // le heartbeat est un horodatage, hors empreinte par construction.
        let mut meme_contenu_autre_heartbeat = second.clone();
        meme_contenu_autre_heartbeat.heartbeat_ms = second.heartbeat_ms.wrapping_add(5_000);
        assert!(
            !editeur
                .publier(&meme_contenu_autre_heartbeat)
                .expect("heartbeat seul ne change rien"),
            "un payload ne différant que par le heartbeat ne doit PAS réécrire"
        );
        assert_eq!(editeur.ecrits, 1);

        // Une trame CHANGÉE réécrit exactement une fois. (Vecteur choisi pour
        // changer le contenu NORMALISÉ : une trame uniforme plus haute ne
        // changerait rien — headroom 1.2 — ex. 5→90 donne 83.33 dans les
        // deux cas ; la retombée à zéro change bandes ET couleurs.)
        let retombee = payload_vivant(&[0.0_f64; 16], &mut sm);
        assert!(
            editeur.publier(&retombee).expect("payload changé"),
            "un contenu différent doit réécrire"
        );
        assert_eq!(editeur.ecrits, 2);

        // Le fichier écrit porte le heartbeat RÉEL du payload (jamais le 0
        // de l'empreinte) et le contenu du dernier payload écrit.
        let json = std::fs::read_to_string(&sortie).unwrap();
        let ecrit: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            ecrit["heartbeat_ms"],
            serde_json::json!(retombee.heartbeat_ms)
        );
        assert!(json.contains("\"cava_alive\":true"), "json={json}");
        let _ = std::fs::remove_file(&sortie);
        let _ = std::fs::remove_dir(&dossier);
    }

    #[test]
    fn silence_mort_toujours_ecrit_meme_si_contenu_identique() {
        // À la mort de CAVA, le silence est TOUJOURS écrit (jamais mémoïsé) :
        // le heartbeat du fichier doit porter l'heure de la mort, même si le
        // contenu est identique au dernier payload écrit.
        let dossier = std::env::temp_dir().join(format!(
            "islansia-cava-test-{}-silforce",
            std::process::id()
        ));
        std::fs::create_dir_all(&dossier).unwrap();
        let sortie = dossier.join("colors-silforce.json");
        let mut editeur = Editeur::new(sortie.clone());

        // Un payload vivant identique au silence (bandes nulles) mais
        // cava_alive:true, puis la mort : le silence diffère (état) puis une
        // seconde mort réécrit MALGRÉ une empreinte identique.
        let mut vivant_muet = silence_payload();
        vivant_muet.cava_alive = true;
        assert!(editeur.publier(&vivant_muet).unwrap());
        editeur.publier_silence().expect("premier silence écrit");
        assert_eq!(editeur.ecrits, 2);
        let premier_silence = std::fs::read_to_string(&sortie).unwrap();

        // Deuxième mort : contenu identique, écrit FORCÉMENT quand même.
        std::thread::sleep(Duration::from_millis(2)); // heartbeat ≠ garanti
        editeur.publier_silence().expect("second silence écrit");
        assert_eq!(
            editeur.ecrits, 3,
            "le silence de mort ne doit jamais être mémoïsé"
        );
        let second_silence = std::fs::read_to_string(&sortie).unwrap();
        assert!(
            second_silence.contains("\"cava_alive\":false"),
            "json={second_silence}"
        );
        let a: serde_json::Value = serde_json::from_str(&premier_silence).unwrap();
        let b: serde_json::Value = serde_json::from_str(&second_silence).unwrap();
        assert!(
            b["heartbeat_ms"].as_u64().unwrap() >= a["heartbeat_ms"].as_u64().unwrap(),
            "le heartbeat avance (heure de la mort)"
        );
        let _ = std::fs::remove_file(&sortie);
        let _ = std::fs::remove_dir(&dossier);
    }

    #[test]
    fn boucle_lecture_memoise_et_le_silence_reste_publie() {
        // Bout-en-bout (fake reader) : 2 trames vivantes identiques → UNE
        // seule écriture vivante (mémoïsation), puis EOF → le silence est
        // publié. Total : 2 écritures, pas 3.
        let dossier =
            std::env::temp_dir().join(format!("islansia-cava-test-{}-boucle", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        let sortie = dossier.join("colors-boucle.json");
        let trame = "5;5;5;5;5;5;5;5;5;5;5;5;5;5;5;5;\n";
        let trames = format!("{trame}{trame}");
        let mut sm = SlidingMax::new();
        let mut last_write = Instant::now() - Duration::from_millis(200);
        let mut editeur = Editeur::new(sortie.clone());
        boucle_lecture(Cursor::new(trames), &mut editeur, &mut sm, &mut last_write)
            .expect("lecteur factice normal");
        assert_eq!(
            editeur.ecrits, 2,
            "1 vivant (première trame) + 1 silence forcé ; la trame identique n'a PAS réécrit"
        );
        let json = std::fs::read_to_string(&sortie).unwrap();
        let payload: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(payload["cava_alive"], serde_json::json!(false));
        let _ = std::fs::remove_file(&sortie);
        let _ = std::fs::remove_dir(&dossier);
    }

    #[test]
    fn reprise_apres_silence_reecrit_le_vivant() {
        // Après une mort (silence écrit), la reprise d'un flux vivant avec le
        // MÊME contenu numérique réécrit : l'état `cava_alive` a changé
        // (false→true) — l'empreinte diffère, jamais de fichier figé au
        // silence alors que CAVA revit.
        let dossier =
            std::env::temp_dir().join(format!("islansia-cava-test-{}-reprise", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        let sortie = dossier.join("colors-reprise.json");
        let mut sm = SlidingMax::new();
        let mut editeur = Editeur::new(sortie.clone());
        let mut last_write = Instant::now() - Duration::from_millis(200);

        let trame = "5;5;5;5;5;5;5;5;5;5;5;5;5;5;5;5;\n";
        boucle_lecture(Cursor::new(trame), &mut editeur, &mut sm, &mut last_write)
            .expect("première vie");
        assert_eq!(editeur.ecrits, 2, "vivant + silence");

        let mut sm2 = SlidingMax::new(); // nouveau flux, max glissant neuf
        let mut last_write2 = Instant::now() - Duration::from_millis(200);
        boucle_lecture(Cursor::new(trame), &mut editeur, &mut sm2, &mut last_write2)
            .expect("reprise après relance");
        assert_eq!(
            editeur.ecrits, 4,
            "le vivant de la reprise doit réécrire (cava_alive false→true) + silence"
        );
        let _ = std::fs::remove_file(&sortie);
        let _ = std::fs::remove_dir(&dossier);
    }

    // ------------------------------------------------------------------
    // Passe 22 — parité OKLCH cava ↔ core
    // ------------------------------------------------------------------

    #[test]
    fn parite_oklch_cava_core_zero_divergence() {
        // `energy_to_hex_oklch` (copie locale du pont) et
        // `islansia_core::color::token_from_energy` (autorité, §5) doivent
        // produire EXACTEMENT les mêmes #rrggbb. Vecteurs : balayage 0..100
        // au pas de 1 (silence 0, max 100, et la zone du plancher luminance
        // où la bissection s'engage) + points adverses (valeurs produites
        // par le max glissant 41.666/83.333, fractions non décimales).
        let mut energies: Vec<f64> = (0..=100).map(|i| i as f64).collect();
        energies.extend([
            0.1, 0.5, 4.0, 8.0, 12.5, 33.333, 41.666, 50.0, 66.666, 83.333, 99.999,
        ]);
        let mut divergences = Vec::new();
        for &energie in &energies {
            let cava = energy_to_hex_oklch(energie);
            let token = islansia_core::color::token_from_energy(energie / 100.0, MINIMUM_LUMINANCE);
            let core = linear_to_hex(
                token.linear_srgb[0],
                token.linear_srgb[1],
                token.linear_srgb[2],
            );
            if cava != core {
                divergences.push(format!("{energie} : cava={cava} core={core}"));
            }
        }
        assert!(
            divergences.is_empty(),
            "divergence OKLCH cava↔core sur {} vecteur(s) : {:?}",
            divergences.len(),
            divergences
        );
        // Points imposés lisibles : silence (plancher luminance engagé) et max.
        let silence_core = {
            let token = islansia_core::color::token_from_energy(0.0, MINIMUM_LUMINANCE);
            linear_to_hex(
                token.linear_srgb[0],
                token.linear_srgb[1],
                token.linear_srgb[2],
            )
        };
        assert_eq!(
            energy_to_hex_oklch(0.0),
            silence_core,
            "silence : mêmes hex"
        );
        let max_core = {
            let token = islansia_core::color::token_from_energy(1.0, MINIMUM_LUMINANCE);
            linear_to_hex(
                token.linear_srgb[0],
                token.linear_srgb[1],
                token.linear_srgb[2],
            )
        };
        assert_eq!(energy_to_hex_oklch(100.0), max_core, "max : mêmes hex");
    }
}
