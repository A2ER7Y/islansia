//! Pont CAVA → Color Engine.
//!
//! Lit la sortie ascii de CAVA (16 bandes), normalise via max glissant sur
//! ~3 s (headroom 20% au-dessus du max historique → évite la saturation
//! permanente), convertit chaque bande en token OKLCH via
//! `islansia-core::color::token_from_energy`, et écrit le résultat en JSON :
//! 4 couleurs hex de zone (top_left/top_right/bot_left/bot_right) +
//! 16 bandes normalisées 0–100 + 16 couleurs hex par bande (colonne `band_colors`).
//!
//! Chemin de sortie : `--output CHEMIN` ou `ISLANSIA_CAVA_OUTPUT`,
//! sinon `/tmp/islansia-colors.json`. Écriture atomique (temp + rename).
//!
//! Garde-fou luminance (§5) : les tokens ne tombent jamais sous une luminance
//! plancher → le silence reste visible.

use std::collections::VecDeque;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Plafond du max glissant : on garde au moins le max des ~3 dernières secondes.
/// CAVA à 60 Hz → ~180 trames. On en garde 200 pour être large.
const SLIDING_WINDOW_FRAMES: usize = 200;
/// Multiplicateur de headroom : le max effectif = max_historique * HEADROOM.
/// Une bande à 30% du max relatif ne sature pas — elle reste proportionnelle.
const HEADROOM: f64 = 1.20;

/// Luminance plancher pour le garde-fou accessibilité (§5).
/// 0 = pas de plancher (on utilise le token_from_energy standard).
const MINIMUM_LUMINANCE: f64 = 0.08;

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

fn bands_to_colors(bands: &[f64]) -> [f64; 4] {
    let top_left = avg(&bands[1..=3]);
    let top_right = avg(&bands[1..=3]);
    let bot_left = avg(&bands[11..=15]);
    let bot_right = avg(&bands[11..=15]);

    let left = avg(&bands[5..=9]);
    let right = avg(&bands[6..=10]);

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
            let g2 = (-1.2684380046 * l32 + 2.6097574011 * m32 - 0.3413193965 * s32).clamp(0.0, 1.0);
            let b2 = (-0.0041960863 * l32 - 0.7034186147 * m32 + 1.7076147010 * s32).clamp(0.0, 1.0);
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
    format!("#{:02x}{:02x}{:02x}", gamma(r), gamma(g), gamma(b))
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

fn write_atomic(path: &Path, json: &str) -> io::Result<()> {
    let Some(parent) = path.parent() else {
        return std::fs::write(path, json);
    };
    std::fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(
        ".{}.tmp",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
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

fn main() -> io::Result<()> {
    let tmpdir = std::env::temp_dir().join("islansia-cava");
    std::fs::create_dir_all(&tmpdir)?;
    let config_path = tmpdir.join("cava.conf");
    let config = "\
[general]
framerate = 60
bars = 16

[output]
method = raw
raw_target = /dev/stdout
data_format = ascii
channels = mono
";
    std::fs::write(&config_path, config)?;

    let mut child = spawn_cava("cava", &config_path)?;

    let stdout = child.stdout.take().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "stdout de CAVA absent malgré Stdio::piped()",
        )
    })?;
    let reader = io::BufReader::new(stdout);

    let output_path = output_path();
    let mut last_write = Instant::now();
    let mut sliding_max = SlidingMax::new();

    for line in reader.lines() {
        let line = line?;
        if let Some(raw_bands) = parse_cava_line(&line) {
            let bands = sliding_max.push_and_scale(&raw_bands);
            let energies = bands_to_colors(&bands);

            // Couleurs de zone via OKLCH (plus la vieille palette hex simple)
            let band_colors: Vec<String> = bands.iter().map(|&e| energy_to_hex_oklch(e)).collect();

            let payload = ColorsPayload {
                top_left: energy_to_hex_oklch(energies[0]),
                top_right: energy_to_hex_oklch(energies[1]),
                bot_left: energy_to_hex_oklch(energies[2]),
                bot_right: energy_to_hex_oklch(energies[3]),
                bands: bands.clone(),
                band_colors,
            };

            if last_write.elapsed() >= Duration::from_millis(100) {
                let json = serde_json::to_string(&payload)? + "\n";
                write_atomic(&output_path, &json)?;
                last_write = Instant::now();
            }
        }
    }

    let _ = child.wait();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rejette_ligne_incomplete() {
        assert!(parse_cava_line("1;2;3").is_none());
        assert!(parse_cava_line("").is_none());
    }

    #[test]
    fn spawn_echoue_proprement_si_binaire_absent() {
        let error = spawn_cava("islansia-cava-binaire-test-absent", Path::new("/dev/null"))
            .err()
            .expect("le lancement d'un binaire inexistant doit échouer");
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
    fn max_glissant_amortit_les_pics() {
        let mut sm = SlidingMax::new();
        // Première trame : pic=100 → max glissant = 100 * 1.20 = 120
        let b1 = sm.push_and_scale(&[0.0, 50.0, 100.0, 25.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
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
        assert!(lum > 128.0, "énergie max doit être lumineuse, luminance={lum}");
    }
}
