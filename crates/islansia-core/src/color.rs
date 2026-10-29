use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Oklch {
    pub l: f64,
    pub c: f64,
    pub h_degrees: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorToken {
    pub oklch: Oklch,
    pub linear_srgb: [f64; 3],
    pub relative_luminance: f64,
}

impl Oklch {
    pub fn to_linear_srgb(self) -> [f64; 3] {
        let h = self.h_degrees.to_radians();
        let a = self.c * h.cos();
        let b = self.c * h.sin();
        let l = (self.l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
        let m = (self.l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
        let s = (self.l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
        [
            4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
            -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
            -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
        ]
        .map(|channel| channel.clamp(0.0, 1.0))
    }
}

pub fn relative_luminance(linear_srgb: [f64; 3]) -> f64 {
    0.2126 * linear_srgb[0] + 0.7152 * linear_srgb[1] + 0.0722 * linear_srgb[2]
}

pub fn contrast_ratio(first: [f64; 3], second: [f64; 3]) -> f64 {
    let a = relative_luminance(first);
    let b = relative_luminance(second);
    let (light, dark) = if a > b { (a, b) } else { (b, a) };
    (light + 0.05) / (dark + 0.05)
}

pub fn token_from_energy(energy: f64, minimum_luminance: f64) -> ColorToken {
    let energy = if energy.is_finite() {
        energy.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let base = Oklch {
        l: 0.16 + energy * 0.82,
        c: 0.07 + (std::f64::consts::PI * energy).sin() * 0.19,
        h_degrees: 300.0 - energy * 210.0,
    };
    let minimum_luminance = minimum_luminance.clamp(0.0, 1.0);
    let mut chosen = base;
    if relative_luminance(base.to_linear_srgb()) < minimum_luminance {
        let mut low = base.l;
        let mut high = 1.0;
        for _ in 0..24 {
            let mid = (low + high) / 2.0;
            let candidate = Oklch { l: mid, ..base };
            if relative_luminance(candidate.to_linear_srgb()) < minimum_luminance {
                low = mid;
            } else {
                high = mid;
            }
        }
        chosen = Oklch { l: high, ..base };
    }
    let linear_srgb = chosen.to_linear_srgb();
    ColorToken {
        oklch: chosen,
        linear_srgb,
        relative_luminance: relative_luminance(linear_srgb),
    }
}

pub fn tokens_from_bands(bands: &[f64], minimum_luminance: f64) -> Result<Vec<ColorToken>> {
    if ![4, 8, 16].contains(&bands.len()) {
        return Err(IslansiaError::InvalidConfig(
            "le Color Engine accepte 4, 8 ou 16 bandes".to_owned(),
        ));
    }
    Ok(bands
        .iter()
        .map(|energy| token_from_energy(*energy, minimum_luminance))
        .collect())
}

/// Domaine rapide mémoire seul. Aucun chemin de fichier ni appel de reload
/// n’existe dans ce type ; sa fréquence est bornée à 60 Hz.
#[derive(Debug, Clone)]
pub struct FastColorDomain {
    max_hz: u32,
    last_publish_ms: Option<u64>,
}

impl FastColorDomain {
    pub fn new(max_hz: u32) -> Result<Self> {
        if max_hz == 0 || max_hz > 60 {
            return Err(IslansiaError::InvalidConfig(
                "fréquence rapide hors de 1..60 Hz".to_owned(),
            ));
        }
        Ok(Self {
            max_hz,
            last_publish_ms: None,
        })
    }

    pub fn publish(
        &mut self,
        now_ms: u64,
        bands: &[f64],
        minimum_luminance: f64,
    ) -> Result<Option<Vec<ColorToken>>> {
        let interval = (1000 + self.max_hz as u64 - 1) / self.max_hz as u64;
        if self
            .last_publish_ms
            .map(|last| now_ms.saturating_sub(last) < interval)
            .unwrap_or(false)
        {
            return Ok(None);
        }
        let tokens = tokens_from_bands(bands, minimum_luminance)?;
        self.last_publish_ms = Some(now_ms);
        Ok(Some(tokens))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_sombre_et_energie_lumineuse() {
        let silence = token_from_energy(0.0, 0.0);
        let fort = token_from_energy(1.0, 0.0);
        assert!(fort.relative_luminance > silence.relative_luminance);
    }

    #[test]
    fn garde_fou_luminance_non_desactivable() {
        let token = token_from_energy(0.0, 0.25);
        assert!(token.relative_luminance >= 0.249);
    }

    #[test]
    fn seize_bandes_et_rejet_autre_taille() {
        assert_eq!(tokens_from_bands(&[0.5; 16], 0.08).unwrap().len(), 16);
        assert!(tokens_from_bands(&[0.5; 3], 0.08).is_err());
    }

    #[test]
    fn publication_plafonnee_a_soixante_hertz() {
        let mut domain = FastColorDomain::new(60).unwrap();
        let mut publications = 0;
        for now in 0..1000 {
            if domain.publish(now, &[0.0; 16], 0.08).unwrap().is_some() {
                publications += 1;
            }
        }
        assert!(publications <= 60, "{publications} publications");
    }

    #[test]
    fn contraste_noir_blanc_standard() {
        let ratio = contrast_ratio([0.0; 3], [1.0; 3]);
        assert!((ratio - 21.0).abs() < 0.001);
    }
}
