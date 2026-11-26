//! Pont CAVA → Color Engine : capture de spectre audio en temps réel.
//!
//! Ce module lance `cava` en subprocess avec une configuration temporaire
//! (16 bandes, source pipewire, sortie raw binaire 16-bit little-endian —
//! hauteurs de barres NON SIGNÉES, mesure passe 42),
//! lit la sortie standard frame par frame, normalise chaque bande en 0.0–1.0,
//! convertit les énergies en [`ColorToken`] via [`super::color::tokens_from_bands`]
//! et expose le résultat dans un buffer thread-safe.
//!
//! # Plateforme
//! Uniquement disponible sous Unix (`#[cfg(unix)]`). La compilation sous
//! Windows ou wasm ignore ce module.

use crate::color::{tokens_from_bands, ColorToken};
use crate::{IslansiaError, Result};
use std::io::{BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[cfg(test)]
use std::time::{Duration, Instant};

/// Tampon partagé contenant les derniers [`ColorToken`] calculés.
///
/// Le verrou est acquis uniquement lors de l'écriture (depuis le thread
/// de lecture) ou de la lecture (depuis le consommateur) ; il n'est pas
/// gardé pendant l'attente I/O.
pub type ColorBuffer = Arc<Mutex<Vec<ColorToken>>>;

/// Largeur fixe du spectre : 16 bandes (basses → aigus).
pub const BAND_COUNT: usize = 16;

/// Taille d'une frame brute en octets : 16 bandes × 2 octets (u16 LE — mesure
/// passe 42 ; le décodage actuel lit `i16`, voir
/// `trame_reelle_mesuree_distingue_i16_de_u16`).
const FRAME_BYTES: usize = BAND_COUNT * 2;

/// Luminance minimale passée à [`tokens_from_bands`] pour garantir
/// la lisibilité même sur les bandes silencieuses.
#[allow(dead_code)]
const DEFAULT_MINIMUM_LUMINANCE: f64 = 0.08;

/// Contenu de la configuration temporaire de cava.
///
/// - 16 bandes (basses → aigus)
/// - source = pipewire (utilise le périphérique audio par défaut)
/// - sortie brute NON SIGNÉE 16-bit little-endian (hauteurs de barres
///   0..65535 — `output/raw.c` v0.10.2 borne à 2^16-1 puis écrit 2 octets ;
///   mesure passe 42)
/// - pas de smoothing pour une réactivité maximale
///
/// # ATTENTION — mesure passe 42 (2026-11-14), module NON VIVANT
///
/// Aucun binaire n'appelle [`start_bridge`] (le pont de production est le
/// crate `islansia-cava`, chemin ascii). Si ce chemin était un jour
/// réintroduit : `data_format` absent = binaire u16 LE NON SIGNÉ (le
/// décodage `i16` de [`decode_frame`] est FAUX pour les hauteurs > 32767) ;
/// sans `channels = mono`, le défaut stéréo inverse l'ordre des bandes
/// (miroir, graves au centre — doc embarquée :153-154, mesuré) ; cava peut
/// ajouter un échappement « \x1b]0;cava\x07 » en fin de flux.
const CAVA_CONFIG: &str = "\
[general]\n\
framerate = 60\n\
bars = 16\n\
autosens = 0\n\
sensitivity = 100\n\
\n\
[output]\n\
method = raw\n\
raw_target = /dev/stdout\n\
bit_format = 16bit\n\
\n\
[smoothing]\n\
monstercat = 0\n\
integral = 0\n\
noise_reduction = 0\n\
\n\
[input]\n\
method = pipewire\n\
";

/// Écrit une configuration cava temporaire sur le disque et retourne son chemin.
///
/// Le nom de fichier est unique par appel (PID + compteur atomique) : plusieurs
/// ponts — ou plusieurs tests exécutés en parallèle par `cargo test` — ne
/// partagent jamais le même chemin, donc le nettoyage best-effort de l'un ne
/// peut pas supprimer le fichier que l'autre vient d'écrire.
fn write_temp_config() -> Result<std::path::PathBuf> {
    static COMPTEUR: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join("islansia-cava");
    std::fs::create_dir_all(&dir).map_err(|e| {
        IslansiaError::Io(std::io::Error::new(
            e.kind(),
            format!("impossible de créer le dossier de config cava: {e}"),
        ))
    })?;
    let unique = COMPTEUR.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("cava-{}-{unique}.conf", std::process::id()));
    std::fs::write(&path, CAVA_CONFIG).map_err(|e| {
        IslansiaError::Io(std::io::Error::new(
            e.kind(),
            format!("impossible d'écrire la config cava: {e}"),
        ))
    })?;
    Ok(path)
}

/// (cfg(test)) Fabrique de processus de remplacement pour [`spawn_cava`] :
/// le test de contrat de `start_bridge` injecte un « cava factice » qui
/// écrit une trame raw déterministe sur stdout, sans dépendre du binaire
/// cava réel ni de pipewire.
#[cfg(test)]
type FabriqueCava = fn() -> Result<Child>;

#[cfg(test)]
static SURCHARGE_SPAWN: Mutex<Option<FabriqueCava>> = Mutex::new(None);

/// Lance `cava` avec la configuration indiquée et retourne le handle enfant.
fn spawn_cava(config_path: &std::path::Path) -> Result<Child> {
    #[cfg(test)]
    {
        if let Ok(garde) = SURCHARGE_SPAWN.lock() {
            if let Some(fabrique) = *garde {
                return fabrique();
            }
        }
    }
    Command::new("cava")
        .arg("-p")
        .arg(config_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                IslansiaError::InvalidState(
                    "cava est introuvable — installez cava >= 0.10.2".to_owned(),
                )
            } else {
                IslansiaError::Io(std::io::Error::new(
                    e.kind(),
                    format!("échec du lancement de cava: {e}"),
                ))
            }
        })
}

/// Tente de tuer le processus cava proprement (SIGTERM) puis brutalement (SIGKILL).
fn kill_cava(child: &mut Child) {
    // Ignore les erreurs — le processus a peut-être déjà quitté.
    let _ = child.kill();
    // Attends brièvement pour éviter les zombies.
    let _ = child.wait();
}

/// Décode une frame brute de 32 octets en 16 valeurs f64 normalisées 0.0–1.0.
///
/// # Interprétation des octets — MESURE PASSE 42 (2026-11-14)
///
/// cava 0.10.2 écrit en binaire 16bit des hauteurs NON SIGNÉES u16 LE
/// 0..65535 (`output/raw.c:8-19` : borne à 2^16-1 puis écrit 2 octets ;
/// mesuré sur signal connu : sinus pleine échelle → 42942, bruit saturé →
/// 65535, 10,5 % des valeurs d'une capture ≥ 32768). Ce décodage lit `i16`
/// puis replie par `unsigned_abs` et normalise par 32767 — FAUX pour ce
/// format (repli au-delà de 32767, échelle ×2 partout). Comportement épinglé
/// volontairement par `trame_reelle_mesuree_distingue_i16_de_u16`, qui
/// affirme les DEUX interprétations sur une trame réelle. Le module n'est
/// PAS vivant (aucun binaire n'appelle [`start_bridge`] — le pont de
/// production est `islansia-cava`, chemin ascii) : toute réintroduction
/// devra décoder `u16::from_le_bytes([lo, hi]) as f64 / 65535.0`, imposer
/// `channels = mono` (défaut stéréo = bandes en miroir, graves au centre)
/// et tolérer l'échappement final « \x1b]0;cava\x07 ».
fn decode_frame(frame: &[u8; FRAME_BYTES]) -> [f64; BAND_COUNT] {
    let mut bands = [0.0f64; BAND_COUNT];
    for (i, chunk) in frame.chunks_exact(2).enumerate() {
        let raw = i16::from_le_bytes([chunk[0], chunk[1]]);
        // Valeur absolue : l'amplitude audio oscille autour de 0.
        let normalized = (raw.unsigned_abs() as f64) / (i16::MAX as f64);
        bands[i] = normalized.clamp(0.0, 1.0);
    }
    bands
}

/// Boucle de lecture principale : lit stdout de cava frame par frame,
/// décode, convertit en tokens et met à jour le buffer partagé.
///
/// Cette fonction est bloquante et conçue pour être exécutée dans un thread dédié.
/// Elle retourne lorsque le flux stdout se termine (cava quitte) ou en cas
/// d'erreur I/O.
fn read_loop(child: &mut Child, buffer: &ColorBuffer, minimum_luminance: f64) -> Result<()> {
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| IslansiaError::InvalidState("stdout cava déjà consommé".to_owned()))?;

    let mut reader = BufReader::with_capacity(FRAME_BYTES * 8, stdout);
    let mut frame_buf = [0u8; FRAME_BYTES];

    loop {
        match reader.read_exact(&mut frame_buf) {
            Ok(()) => {
                let bands = decode_frame(&frame_buf);
                let tokens = tokens_from_bands(&bands, minimum_luminance).unwrap_or_default();
                if let Ok(mut guard) = buffer.lock() {
                    *guard = tokens;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                // Fin normale du flux (cava a quitté).
                return Ok(());
            }
            Err(e) => {
                return Err(IslansiaError::Io(std::io::Error::new(
                    e.kind(),
                    format!("erreur de lecture du flux cava: {e}"),
                )));
            }
        }
    }
}

/// Démarre le pont CAVA → Color Engine dans un thread d'arrière-plan.
///
/// # Arguments
/// * `minimum_luminance` — luminance plancher passée à [`tokens_from_bands`]
///   (par défaut [`DEFAULT_MINIMUM_LUMINANCE`]).
///
/// # Retourne
/// * [`ColorBuffer`] — LE tampon partagé alimenté par le thread de lecture :
///   le même `Arc` que celui cloné dans le thread, initialisé avec 16 tokens
///   de silence (contrat épinglé par le test
///   `contrat_start_bridge_le_handle_rendu_voit_le_buffer_du_thread`).
/// * [`std::thread::JoinHandle`] — handle du thread de lecture (peut être
///   détaché si la surveillance de panique n'est pas nécessaire).
///
/// # Erreurs
/// Retourne `Err` si la config temporaire ne peut pas être écrite ou si le
/// thread ne peut pas être créé. L'échec de lancement de cava lui-même est
/// ASYNCHRONE et silencieux par conception (pont best-effort) : le thread se
/// termine sans toucher au buffer, qui reste au silence.
pub fn start_bridge(minimum_luminance: f64) -> Result<(ColorBuffer, std::thread::JoinHandle<()>)> {
    // Le buffer partagé est créé AVANT le spawn : l'Arc cloné dans le thread
    // est le MÊME que celui rendu à l'appelant — le contrat « le handle voit
    // ce que le thread écrit » est tenu par construction. (Avant la passe 35,
    // la closure construisait un buffer privé et la fonction en rendait un
    // second, jamais écrit : l'appelant lisait du silence pour toujours.)
    let buffer: ColorBuffer = Arc::new(Mutex::new(vec![
        super::color::token_from_energy(
            0.0,
            minimum_luminance
        );
        BAND_COUNT
    ]));
    let handle = start_bridge_with_buffer(Arc::clone(&buffer), minimum_luminance)?;
    Ok((buffer, handle))
}

/// Démarre le pont en fournissant un buffer externe.
///
/// Cœur du spawn partagé : [`start_bridge`] construit le buffer partagé puis
/// lui délègue le lancement du thread. Accepte un [`ColorBuffer`] déjà
/// construit — utile aux tests ou lorsque l'appelant veut pré-remplir le
/// buffer — et alimente EXACTEMENT ce buffer depuis le thread de lecture.
pub fn start_bridge_with_buffer(
    buffer: ColorBuffer,
    minimum_luminance: f64,
) -> Result<std::thread::JoinHandle<()>> {
    let config_path = write_temp_config()?;

    let buffer_clone = Arc::clone(&buffer);
    let handle = std::thread::Builder::new()
        .name("islansia-cava-bridge".to_owned())
        .spawn(move || {
            let mut child = match spawn_cava(&config_path) {
                Ok(c) => c,
                Err(_) => return,
            };

            if let Err(e) = read_loop(&mut child, &buffer_clone, minimum_luminance) {
                eprintln!("[cava-bridge] erreur de lecture: {e}");
            }
            kill_cava(&mut child);
            let _ = std::fs::remove_file(&config_path);
        })
        .map_err(|e| {
            IslansiaError::InvalidState(format!("impossible de créer le thread cava: {e}"))
        })?;

    Ok(handle)
}

/// Lit l'état actuel du buffer sans attente.
///
/// Retourne un clone du vecteur de tokens. Utiliser [`read_buffer_direct`] si
/// l'appelant préfère éviter l'allocation.
pub fn read_buffer(buffer: &ColorBuffer) -> Vec<ColorToken> {
    buffer.lock().map(|guard| guard.clone()).unwrap_or_default()
}

/// Lit l'état actuel du buffer et applique une fonction de transformation
/// sans allocation intermédiaire.
pub fn read_buffer_direct<F, T>(buffer: &ColorBuffer, f: F) -> Option<T>
where
    F: FnOnce(&[ColorToken]) -> T,
{
    buffer.lock().ok().map(|guard| f(&guard))
}

/// Taille du buffer en nombre de tokens (nombre de bandes).
pub fn buffer_len(buffer: &ColorBuffer) -> usize {
    buffer.lock().map(|g| g.len()).unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // --- decode_frame -------------------------------------------------------

    #[test]
    fn decode_silence_total() {
        let frame = [0u8; FRAME_BYTES];
        let bands = decode_frame(&frame);
        assert_eq!(bands.len(), BAND_COUNT);
        for b in bands {
            assert!((b - 0.0).abs() < f64::EPSILON, "silence != 0.0, got {b}");
        }
    }

    #[test]
    fn decode_max_amplitude() {
        let mut frame = [0u8; FRAME_BYTES];
        // i16::MAX = 32767 = 0xFF 0x7F en LE
        for chunk in frame.chunks_exact_mut(2) {
            chunk[0] = 0xFF;
            chunk[1] = 0x7F;
        }
        let bands = decode_frame(&frame);
        for b in bands {
            let expected = (i16::MAX as f64) / (i16::MAX as f64);
            assert!((b - expected).abs() < f64::EPSILON, "max != 1.0, got {b}");
        }
    }

    #[test]
    fn decode_valeur_negative_i16() {
        // -1 en i16 LE = 0xFF 0xFF
        let mut frame = [0xFFu8; FRAME_BYTES];
        // Ajuste pour que ce soit bien -1 partout
        for chunk in frame.chunks_exact_mut(2) {
            chunk[0] = 0xFF;
            chunk[1] = 0xFF;
        }
        let bands = decode_frame(&frame);
        let expected = 1.0 / (i16::MAX as f64);
        for b in bands {
            assert!(
                (b - expected).abs() < 1e-9,
                "-1 normalisé != 1/32767, got {b}"
            );
        }
    }

    #[test]
    fn decode_douze_cents_quarante_deux() {
        // 1242 en i16 LE : 1242 = 0x04DA → [0xDA, 0x04]
        let mut frame = [0u8; FRAME_BYTES];
        for chunk in frame.chunks_exact_mut(2) {
            chunk[0] = 0xDA;
            chunk[1] = 0x04;
        }
        let bands = decode_frame(&frame);
        let expected = 1242.0 / (i16::MAX as f64);
        for b in bands {
            assert!(
                (b - expected).abs() < 1e-9,
                "1242 normalisé != 1242/32767, got {b}"
            );
        }
    }

    #[test]
    fn trame_reelle_mesuree_distingue_i16_de_u16() {
        // Mesure passe 42 (2026-11-14) — cava 0.10.2-7.fc44, entrée fifo
        // isolée (aucun contact PipeWire ni état de session), sortie
        // `method = raw` + `bit_format = 16bit` (le format que CAVA_CONFIG
        // demande), sinus pleine échelle 440+4400 Hz : trame réelle capturée
        // verbatim, contenant 0xA7BE = 42942 > i16::MAX. Source v0.10.2
        // (output/raw.c:8-19 : borne à 2^16-1 puis 2 octets) + doc embarquée
        // (« '16bit' (0-65530) ») : hauteurs NON SIGNÉES u16 LE. Ce test
        // affirme les DEUX interprétations et distingue celle du format
        // mesuré (u16) du comportement actuel du décodage (i16 replié) —
        // le module étant NON VIVANT, aucun changement fonctionnel sans
        // re-mesure et sans câblage réel.
        let trame_reelle: [u16; BAND_COUNT] = [
            6, 29879, 4, 76, 42942, 18, 2848, 1332, 1332, 2848, 18, 42942, 76, 4, 29879, 6,
        ];
        let mut octets = [0u8; FRAME_BYTES];
        for (chunk, &v) in octets.chunks_exact_mut(2).zip(trame_reelle.iter()) {
            chunk[0] = (v & 0xFF) as u8;
            chunk[1] = (v >> 8) as u8;
        }

        // (1) Interprétation u16 — celle du format MESURÉ (cava écrit des
        // hauteurs non signées) : bande 4 = 42942/65535 = 0.6553…
        let u16_bande4 = 42942.0f64 / 65535.0;

        // (2) Comportement ACTUEL épinglé : repli i16 — 42942 (0xA7BE) se
        // replie en 65536-42942 = 22594, normalisé par 32767 = 0.6895…
        let repli_bande4 = 22594.0f64 / 32767.0;
        let decode_actuel = decode_frame(&octets);
        for (i, &v) in trame_reelle.iter().enumerate() {
            let attendu = if v > i16::MAX as u16 {
                (65536.0 - v as f64) / 32767.0
            } else {
                v as f64 / 32767.0
            };
            assert!(
                (decode_actuel[i] - attendu).abs() < 1e-9,
                "repli i16 inattendu bande {i} : {} ≠ {attendu}",
                decode_actuel[i]
            );
        }

        // (3) Les DEUX interprétations sont DISTINCTES sur cette trame
        // réelle : quiconque change le décodage sans re-mesure casse (2),
        // quiconque prétend que i16 ≡ u16 casse (3).
        assert!(
            (u16_bande4 - repli_bande4).abs() > 1e-2,
            "les deux interprétations doivent être distinguables"
        );
        // Et l'ÉCHELLE diffère dès les faibles hauteurs (le « facteur 2 » du
        // conseil, PROJECT_CONTEXT.md:1347) : 6 est publié 6/32767 au lieu
        // de 6/65535 — un rapport 65535/32767 ≈ 2.00003, deux fois trop fort.
        let rapport = decode_actuel[0] / (6.0f64 / 65535.0);
        assert!(
            (rapport - 2.0).abs() < 1e-3,
            "échelle attendue ×2, got {rapport}"
        );
    }

    // --- tokens_from_bands via données mockées -------------------------------

    #[test]
    fn seize_bandes_produisent_seize_tokens() {
        let bands = [0.5; BAND_COUNT];
        let tokens = tokens_from_bands(&bands, DEFAULT_MINIMUM_LUMINANCE).unwrap();
        assert_eq!(tokens.len(), BAND_COUNT);
    }

    #[test]
    fn tokens_avec_minimum_luminance_respectent_le_plancher() {
        let bands = [0.0; BAND_COUNT];
        let tokens = tokens_from_bands(&bands, DEFAULT_MINIMUM_LUMINANCE).unwrap();
        for t in &tokens {
            assert!(
                t.relative_luminance >= DEFAULT_MINIMUM_LUMINANCE - f64::EPSILON,
                "luminance {} < plancher {}",
                t.relative_luminance,
                DEFAULT_MINIMUM_LUMINANCE
            );
        }
    }

    #[test]
    fn tokens_ordre_croissant_energie() {
        let bands: [f64; BAND_COUNT] = std::array::from_fn(|i| i as f64 / (BAND_COUNT - 1) as f64);
        let tokens = tokens_from_bands(&bands, 0.0).unwrap();
        // Vérifie que les luminances sont globalement croissantes (pas
        // strictement à cause d'OKLCH, mais la tendance générale).
        let lums: Vec<f64> = tokens.iter().map(|t| t.relative_luminance).collect();
        // On vérifie que le max est bien supérieur au min.
        let min_lum = lums.iter().cloned().fold(f64::INFINITY, f64::min);
        let max_lum = lums.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        assert!(max_lum > min_lum, "pas de variation de luminance");
    }

    // --- Buffer thread-safe -------------------------------------------------

    #[test]
    fn buffer_initialise_vide_puis_ecrit() {
        let buffer: ColorBuffer = Arc::new(Mutex::new(vec![
            super::super::color::token_from_energy(
                0.0, 0.08
            );
            BAND_COUNT
        ]));
        assert_eq!(buffer_len(&buffer), BAND_COUNT);

        // Écriture mockée (simule ce que ferait read_loop).
        let bands = [0.8; BAND_COUNT];
        let tokens = tokens_from_bands(&bands, 0.08).unwrap();
        {
            let mut guard = buffer.lock().unwrap();
            *guard = tokens;
        }
        assert_eq!(buffer_len(&buffer), BAND_COUNT);

        let read = read_buffer(&buffer);
        assert_eq!(read.len(), BAND_COUNT);
        // Vérifie qu'on a bien des tokens avec une luminance non nulle.
        for t in &read {
            assert!(t.relative_luminance > 0.0);
        }
    }

    #[test]
    fn read_buffer_direct_applique_la_fermeture() {
        let bands = [0.3; BAND_COUNT];
        let tokens = tokens_from_bands(&bands, 0.08).unwrap();
        let buffer: ColorBuffer = Arc::new(Mutex::new(tokens));

        let count = read_buffer_direct(&buffer, |tokens| tokens.len());
        assert_eq!(count, Some(BAND_COUNT));

        let first_lum = read_buffer_direct(&buffer, |tokens| tokens[0].relative_luminance);
        assert!(first_lum.is_some());
        assert!(first_lum.unwrap() > 0.0);
    }

    #[test]
    fn buffer_concurrence_deux_threads() {
        let buffer: ColorBuffer = Arc::new(Mutex::new(vec![
            super::super::color::token_from_energy(
                0.0, 0.08
            );
            BAND_COUNT
        ]));

        let writer_buffer = Arc::clone(&buffer);
        let writer = std::thread::spawn(move || {
            for step in 0..10 {
                let energy = step as f64 / 9.0;
                let bands = [energy; BAND_COUNT];
                let tokens = tokens_from_bands(&bands, 0.08).unwrap();
                {
                    let mut guard = writer_buffer.lock().unwrap();
                    *guard = tokens;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        });

        let reader_buffer = Arc::clone(&buffer);
        let reader = std::thread::spawn(move || {
            let mut seen_lengths = std::collections::HashSet::new();
            for _ in 0..20 {
                let len = buffer_len(&reader_buffer);
                seen_lengths.insert(len);
                std::thread::sleep(Duration::from_millis(1));
            }
            seen_lengths
        });

        writer.join().unwrap();
        let seen = reader.join().unwrap();
        assert!(seen.contains(&BAND_COUNT));
    }

    // --- write_temp_config --------------------------------------------------

    #[test]
    fn config_temporaire_contient_les_cles_attendues() {
        let path = write_temp_config().unwrap();
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("bars = 16"));
        assert!(content.contains("method = raw"));
        assert!(content.contains("bit_format = 16bit"));
        assert!(content.contains("method = pipewire"));
        // Nettoyage.
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn config_temporaire_est_un_fichier_valide() {
        let path = write_temp_config().unwrap();
        assert!(
            path.exists(),
            "le chemin {path:?} n'existe pas après écriture"
        );
        assert!(path.is_file());
        // Supprime le fichier pour ne pas interférer avec les autres tests.
        let _ = std::fs::remove_file(&path);
        // Supprime aussi le dossier parent s'il est vide.
        let _ = std::fs::remove_dir(path.parent().unwrap());
    }

    #[test]
    fn config_temporaire_dossier_parent_cree() {
        // Teste que write_temp_config crée bien le dossier parent.
        let path = write_temp_config().unwrap();
        let parent = path.parent().unwrap();
        assert!(parent.exists(), "le dossier parent {parent:?} n'existe pas");
        assert!(parent.is_dir());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(parent);
    }

    // --- Décodage d'une trame mockée complète (simule cava) ------------------

    #[test]
    fn trame_mockee_puis_tokens() {
        // Simule 16 bandes avec des énergies variées.
        let mut frame = [0u8; FRAME_BYTES];
        let values: [i16; BAND_COUNT] = [
            0, 1000, 5000, 12000, 20000, 25000, 30000, 32767, 32767, 30000, 25000, 20000, 12000,
            5000, 1000, 0,
        ];
        for (i, val) in values.iter().enumerate() {
            let bytes = val.to_le_bytes();
            frame[i * 2] = bytes[0];
            frame[i * 2 + 1] = bytes[1];
        }

        let bands = decode_frame(&frame);
        assert_eq!(bands.len(), BAND_COUNT);

        // La bande 0 et 15 doivent être ~0.
        assert!(bands[0] < 1e-6);
        assert!(bands[15] < 1e-6);

        // La bande 7 (i16::MAX) doit être ~1.0.
        assert!((bands[7] - 1.0).abs() < 1e-6);

        // Conversion en tokens.
        let tokens = tokens_from_bands(&bands, DEFAULT_MINIMUM_LUMINANCE).unwrap();
        assert_eq!(tokens.len(), BAND_COUNT);
        for t in &tokens {
            assert!(t.relative_luminance >= DEFAULT_MINIMUM_LUMINANCE - f64::EPSILON);
        }
    }

    // --- Contrat start_bridge (Phase 2 P2-3) ---------------------------------

    /// Fabrique le « cava factice » du test de contrat : un processus qui
    /// écrit UNE trame sonore (16 bandes à i16::MAX, 32 octets raw LE) sur
    /// stdout puis termine — le EOF fait sortir read_loop normalement.
    fn fabrique_cava_factice() -> Result<Child> {
        // 0xFF 0x7F = i16::MAX en little-endian ; printf interprète
        // \377\177 comme des échappements octaux (shell POSIX).
        let trame = "\\377\\177".repeat(BAND_COUNT);
        Command::new("sh")
            .arg("-c")
            .arg(format!("printf '{trame}'"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                IslansiaError::Io(std::io::Error::new(
                    e.kind(),
                    format!("échec du lancement du cava factice: {e}"),
                ))
            })
    }

    /// Garde RAII de la surcharge : le lanceur factice ne fuit jamais dans
    /// les autres tests (tous exécutés en parallèle dans le même binaire).
    struct GardeSurchargeSpawn;

    impl GardeSurchargeSpawn {
        fn poser(fabrique: FabriqueCava) -> Self {
            *SURCHARGE_SPAWN.lock().unwrap() = Some(fabrique);
            GardeSurchargeSpawn
        }
    }

    impl Drop for GardeSurchargeSpawn {
        fn drop(&mut self) {
            *SURCHARGE_SPAWN.lock().unwrap() = None;
        }
    }

    #[test]
    fn contrat_start_bridge_le_handle_rendu_voit_le_buffer_du_thread() {
        // Contrat de start_bridge (P2-3) : le ColorBuffer rendu est LE buffer
        // alimenté par le thread du pont. Preuve : un cava factice (surcharge
        // du lanceur — aucune dépendance au binaire cava réel) écrit une
        // trame SONORE via le chemin interne réel (read_loop) depuis LE
        // thread spawné par start_bridge ; le handle rendu doit la voir.
        // Avant correctif, la closure du thread construisait un buffer privé
        // (TODO l'admettait) et le handle rendu restait au silence pour
        // toujours — ce test échouait.
        let _garde = GardeSurchargeSpawn::poser(fabrique_cava_factice);

        let (buffer, handle) =
            start_bridge(DEFAULT_MINIMUM_LUMINANCE).expect("démarrage du pont : config + thread");

        // Le silence initial vaut 0.08 (plancher de luminance) ; la trame
        // sonore (énergie 1.0) produit des luminances bien au-delà de 0.5.
        let mut trame_vue = false;
        let echeance = Instant::now() + Duration::from_secs(5);
        while Instant::now() < echeance {
            let tokens = read_buffer(&buffer);
            if tokens.len() == BAND_COUNT && tokens.iter().all(|t| t.relative_luminance > 0.5) {
                trame_vue = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }

        assert!(
            trame_vue,
            "le ColorBuffer rendu par start_bridge n'a jamais vu la trame \
             écrite par le thread : buffer non partagé"
        );
        handle
            .join()
            .expect("le thread du pont ne doit pas paniquer");
    }
}
