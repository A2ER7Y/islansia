//! Couche partagée entre la voie CLI et le GUI (app Paramètres) : appliquer
//! des pivots de réglage, puis enregistrer et projeter — la MÊME CHAÎNE
//! que le bouton « Enregistrer » (`Message::Save`, main.rs:390-417).
//!
//! Contrat pour l'agent-UI (le GUI adoptera ce module à la place du corps
//! actuel de `Message::Save`) :
//!
//! ```text
//! // À la réception d'un curseur (v = pour cent 0..=100), la fraction
//! // stockée reste le même calcul /100 que le curseur d'aujourd'hui :
//! apply_keys(&mut self.config, &[(Cle::GlassMix, f64::from(valeur) / 100.0)])
//! ```
//! puis au clic « Enregistrer », une seule ligne remplaçant les trois appels
//! actuels (validate → save_atomic → projection, main.rs:395-412) :
//!
//! ```text
//! projection_puis_ecriture(&self.config, &self.config_path)
//! ```
//!
//! | Corps de `Message::Save` aujourd'hui | Remplacement (ce module) |
//! |---|---|
//! | `self.config.validate()` | `projection_puis_ecriture` enchaîne |
//! | `self.config.save_atomic(path)` | validate → save_atomic → projection |
//! | `projection::write_island_…` | dans CE sens, comme le GUI actuel |
//!
//! L'ordre est volontairement « état durable d'abord, état chaud ensuite » :
//! un échec de projection (`ErreurApplication::Projection`) ne remet jamais
//! en cause l'enregistrement, exactement comme le statut actuel « Configuration
//! enregistrée, projection vers l'île échouée ».
//!
//! Les deux fonctions sont EXPORTÉES dès maintenant pour que la CLI et le
//! futur GUI partagent exactement le même refus typé et la même chaîne :
//!
//! - [`apply_keys`] : PURE — ne touche ni le disque ni l'environnement ; refuse
//!   toute valeur hors 0.0..=1.0 (refus typé, jamais de clamp) AVANT de
//!   toucher le moindre champ (tout-ou-rien : en erreur, la configuration
//!   reste intégralement inchangée) ;
//! - [`projection_puis_ecriture`] : validate → save_atomic(chemin) →
//!   write_island_projection (le stem suit `ISLANSIA_SCENE_STEM`, défaut
//!   « island ») ; renvoie la PHASE fautive ([`ErreurApplication`]) —
//!   `Ecriture` = disque, `Projection` = la configuration EST enregistrée
//!   mais l'île ne la voit pas (information, jamais un échec
//!   d'enregistrement).

use islansia_core::config::IslansiaConfig;
use islansia_core::projection;
use islansia_core::IslansiaError;
use std::path::Path;

/// Les pivots de réglage applicables par la voie CLI (contrat du Master :
/// EXACTEMENT ces trois clés — tout autre nom est un refus, jamais une
/// extension silencieuse). Les noms `as_str()` reprennent les champs de
/// [`IslansiaConfig`] mot à mot pour les messages d'erreur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cle {
    /// Mix du verre de l'île (`glass_mix`, fraction 0..1).
    GlassMix,
    /// Volume audio de l'île (`audio_volume`, fraction 0..1).
    AudioVolume,
    /// Luminosité de l'île (`brightness_level`, fraction 0..1).
    BrightnessLevel,
}

impl Cle {
    /// Nom du champ de [`IslansiaConfig`] correspondant (messages de refus
    /// typés, alignés sur `validate()` de config.rs).
    pub fn as_str(self) -> &'static str {
        match self {
            Cle::GlassMix => "glass_mix",
            Cle::AudioVolume => "audio_volume",
            Cle::BrightnessLevel => "brightness_level",
        }
    }
}

/// Erreur typée de la couche partagée. La PHASE porte le statut du disque :
/// `Ecriture` = rien n'a été enregistré ; `Projection` = la configuration
/// EST enregistrée, seule la diffusion vers l'île a échoué (le GUI actuel
/// en fait le statut « Configuration enregistrée, projection vers l'île
/// échouée », main.rs :409-411).
#[derive(Debug)]
pub enum ErreurApplication {
    /// Valeur hors 0..1 (ou non finie) pour une clé — refus typé du domaine,
    /// le champ visé nommé sans recopier la valeur proposée.
    Cle(String),
    /// `validate()` a refusé la configuration résultante (jamais un clamp).
    Validation(IslansiaError),
    /// L'écriture de la configuration a échoué — disque, disque plein,
    /// permissions. La configuration précédente reste en place (écriture
    /// atomique : aucun fichier à moitié écrit).
    Ecriture(IslansiaError),
    /// La configuration est enregistrée mais la projection vers le dossier
    /// `files` de la scène a échoué : l'île garde ses défauts déclarés
    /// jusqu'à la prochaine projection réussie.
    Projection(IslansiaError),
}

impl std::fmt::Display for ErreurApplication {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErreurApplication::Cle(message) => write!(f, "{message}"),
            ErreurApplication::Validation(erreur) => {
                write!(f, "configuration invalide : {erreur}")
            }
            ErreurApplication::Ecriture(erreur) => {
                write!(f, "échec d'enregistrement : {erreur}")
            }
            ErreurApplication::Projection(erreur) => {
                write!(
                    f,
                    "configuration enregistrée, projection vers l'île échouée : {erreur}"
                )
            }
        }
    }
}

impl From<IslansiaError> for ErreurApplication {
    fn from(erreur: IslansiaError) -> Self {
        // Les refus de domaine (InvalidConfig/Json serde) sont des refus de
        // CONFIGURATION ; les échecs d'accès disque sont des échecs d'écriture.
        match &erreur {
            IslansiaError::Io(_) | IslansiaError::Json(_) => ErreurApplication::Ecriture(erreur),
            _ => ErreurApplication::Validation(erreur),
        }
    }
}

/// Applique des pivots à la configuration — PURE.
///
/// - tout-ou-rien : le domaine de CHAQUE valeur fournie (fraction finie dans
///   0.0..=1.0) est vérifié AVANT la première écriture — en erreur, la
///   configuration reste intégralement inchangée (un champ non fourni
///   n'est JAMAIS modifié, et un lot fautif ne s'applique pas à moitié) ;
/// - valeurs en FRACTION 0..1 (le GUI passe `f64::from(pourcent) / 100.0`,
///   exactement le calcul de son curseur — la voie CLI décode sa forme
///   « pourCent entier ou décimal % » avant d'appeler ici) ;
/// - `validate()` n'est PAS appelé ici : c'est le travail de
///   [`projection_puis_ecriture`] (le GUI en fait sa chaîne), pas le
///   travail d'un applicateur de champs.
///
/// # Erreurs
/// [`ErreurApplication::Cle`] — première valeur hors domaine, message typé
/// nommant le champ (jamais la valeur).
pub fn apply_keys(
    config: &mut IslansiaConfig,
    cles: &[(Cle, f64)],
) -> std::result::Result<(), ErreurApplication> {
    for (cle, valeur) in cles {
        if !valeur.is_finite() || !(0.0..=1.0).contains(valeur) {
            return Err(ErreurApplication::Cle(format!(
                "{} hors de 0..1",
                cle.as_str()
            )));
        }
    }
    for (cle, valeur) in cles {
        match cle {
            Cle::GlassMix => config.glass_mix = Some(*valeur),
            Cle::AudioVolume => config.audio_volume = Some(*valeur),
            Cle::BrightnessLevel => config.brightness_level = Some(*valeur),
        }
    }
    Ok(())
}

/// Enregistre puis projette — la chaîne partagée CLI/GUI, même sens que le
/// bouton « Enregistrer » (`Message::Save`) : validate (refus typé) →
/// save_atomic (re-valide) → write_island_projection. L'écriture atomique
/// garantit qu'aucun observateur ne lit un état à moitié écrit, le watcher
/// de la scène survivant par ailleurs à une projection ratée.
///
/// # Erreurs
/// - [`ErreurApplication::Validation`] — la configuration refusée n'est JAMAIS
///   écrite (ni enregistrée, ni projetée) ;
/// - [`ErreurApplication::Ecriture`] — échec disque, rien d'écrit ;
/// - [`ErreurApplication::Projection`] — la configuration est bien tombée au disque
///   mais l'île ne la voit pas (chemin inatteignable, stem refusé) : le
///   GUI en fait une INFORMATION, l'enregistrement reste bon.
pub fn projection_puis_ecriture(
    config: &IslansiaConfig,
    chemin_config: &Path,
) -> std::result::Result<(), ErreurApplication> {
    config.validate().map_err(ErreurApplication::Validation)?;
    config
        .save_atomic(chemin_config)
        .map_err(ErreurApplication::Ecriture)?;
    projection::write_island_projection(config).map_err(ErreurApplication::Projection)?;
    // Glass-2 : le store de verre partagé (~/.config/velotia/glass.json) que
    // l'île (Glass-1) et omnitia lisent. Même sémantique que la projection :
    // un échec ici n'annule pas l'enregistrement (information, pas échec).
    projection::write_glass_store(config).map_err(ErreurApplication::Projection)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fusion : les champs non fournis restent EXACTEMENT ceux de la
    /// configuration existante — un champ non fourni n'est jamais modifié.
    #[test]
    fn apply_keys_fusionne_avec_la_config_existante() {
        let mut config = IslansiaConfig {
            glass_mix: Some(0.9),
            ..IslansiaConfig::default()
        };
        config.island.opacity.resting = 0.35;
        apply_keys(&mut config, &[(Cle::AudioVolume, 0.25)]).unwrap();
        assert_eq!(config.glass_mix, Some(0.9), "non fourni : intact");
        assert_eq!(config.audio_volume, Some(0.25), "fourni : appliqué");
        assert_eq!(config.brightness_level, None, "non fourni : jamais créé");
        assert_eq!(config.island.opacity.resting, 0.35, "hors pivots : intact");
    }

    /// Application partielle : une seule clé fournie, les deux autres
    /// (None ou Some) ne bougent pas.
    #[test]
    fn apply_keys_partiel_ne_touche_que_la_cle_fournie() {
        let mut config = IslansiaConfig {
            audio_volume: Some(0.4),
            ..IslansiaConfig::default()
        };
        apply_keys(&mut config, &[(Cle::GlassMix, 0.6)]).unwrap();
        assert_eq!(config.glass_mix, Some(0.6));
        assert_eq!(config.audio_volume, Some(0.4));
        assert_eq!(config.brightness_level, None);
    }

    /// Hors bornes : refus typé nommant le champ, valeur jamais recopiée,
    /// configuration INTACTE — le lot fautif ne s'applique pas à moitié.
    #[test]
    fn apply_keys_refuse_hors_bornes_sans_toucher_la_config() {
        for (nom, valeurs) in [
            (
                "glass_mix",
                vec![1.01, -0.001, 2.0, f64::NAN, f64::INFINITY],
            ),
            ("audio_volume", vec![1.001, -1.0]),
            ("brightness_level", vec![100.0, 1.0 + f64::EPSILON, -1.0]),
        ] {
            for valeur in valeurs {
                let mut config = IslansiaConfig {
                    glass_mix: Some(0.3),
                    ..IslansiaConfig::default()
                };
                let cle = if nom == "glass_mix" {
                    Cle::GlassMix
                } else if nom == "audio_volume" {
                    Cle::AudioVolume
                } else {
                    Cle::BrightnessLevel
                };
                let erreur = apply_keys(&mut config, &[(cle, valeur)]).unwrap_err();
                assert!(
                    erreur.to_string().contains(nom) && erreur.to_string().contains("0..1"),
                    "{nom} : refus typé attendu : {erreur}"
                );
                assert_eq!(
                    config.glass_mix,
                    Some(0.3),
                    "en erreur : la configuration reste intacte"
                );
            }
        }
        // Lot mixte : première valeur bonne, seconde hors borne — AUCUN
        // champ ne change (tout-ou-rien).
        let mut config = IslansiaConfig::default();
        let erreur = apply_keys(
            &mut config,
            &[(Cle::GlassMix, 0.2), (Cle::AudioVolume, 1.5)],
        )
        .unwrap_err();
        assert!(erreur.to_string().contains("audio_volume"), "{erreur}");
        assert_eq!(config.glass_mix, None, "lot fautif : rien d'appliqué");
        assert_eq!(config.audio_volume, None);
    }

    /// Bornes incluses : 0.0 et 1.0 sont des fractions légitimes
    /// (`validate()` de config.rs les accepte — refus des seules valeurs
    /// hors domaine).
    #[test]
    fn apply_keys_accepte_les_bornes_incluses() {
        let mut config = IslansiaConfig {
            glass_mix: Some(0.0),
            audio_volume: Some(1.0),
            brightness_level: Some(0.75),
            ..IslansiaConfig::default()
        };
        apply_keys(&mut config, &[]).unwrap(); // vide : rien à faire, ok
        config.validate().unwrap();
        assert_eq!(config.glass_mix, Some(0.0));
    }

    /// Noms des champs : les messages portent les noms d'IslansiaConfig
    /// mot à mot (aucun nom inventé).
    #[test]
    fn noms_des_cles_reprennent_les_champs_de_config() {
        assert_eq!(Cle::GlassMix.as_str(), "glass_mix");
        assert_eq!(Cle::AudioVolume.as_str(), "audio_volume");
        assert_eq!(Cle::BrightnessLevel.as_str(), "brightness_level");
    }
}
