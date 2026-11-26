//! # Statuts des réglages (P3-16)
//!
//! Chaque champ de `schemas/config-v1.schema.json` porte UN statut explicite.
//! La table machine `STATUTS_REGLAGES` (dans `mod tests`) épingle
//! l'exhaustivité : ajouter un champ au schéma sans le classer, ou retirer du
//! schéma un champ encore classé, fait échouer les tests. La GUI n'est pas
//! une source de valeurs : elle lit le disque ou `IslansiaConfig::default()`.
//!
//! | Statut | Signification | Champs |
//! |---|---|---|
//! | `câblé` | consommateur runtime vérifié — projection chaude vers la scène (crates/islansia-core/src/projection.rs:58-65 → table de mapping shell/island.luau) ou lecture Rust (crates/islansia-core/src/privacy.rs:271-299) | `island.opacity.resting`, `island.opacity.active`, `island.animation.reduced_motion`, `island.spectrum.enabled`, `privacy.clipboard_history`, `privacy.clipboard_text_only`, `privacy.mask_media_on_lock`, `privacy.mask_lyrics_on_lock`, `privacy.mask_notifications_on_lock` |
//! | `sans consommateur-réservé` | borné par refus typé pour un futur consommateur (constantes DOCK_AUTO_HIDE_DELAY_MS_MAX, PRIVACY_CLIPBOARD_TTL_SECONDS_MAX, MEDIA_LYRICS_FAILURE_TTL_SECONDS_MAX), non exposé par l'app Paramètres | `dock.auto_hide_delay_ms`, `privacy.clipboard_ttl_seconds`, `media.lyrics_failure_ttl_seconds` |
//! | `constant` | valeur unique imposée dans cette version (const du schéma + `IslansiaConfig::validate`) — pas un réglage utilisateur | `schema_version`, `dock.thumbnail_width`, `dock.thumbnail_height`, `extensions.auto_update` |
//! | `non câblé` | aucun lecteur runtime aujourd'hui — la scène code ses valeurs en dur (« champs non mappés », shell/island.luau) ; la plupart sont exposés et persistés par l'app Paramètres, quelques-uns seulement déclarés | tous les autres champs du schéma — dont les trois réglages du verre (refonte Vitreus : `glass_mix`, `audio_volume`, `brightness_level`, `Option<f64>` 0..1, projetés seulement si renseignés et exposés par l'app Paramètres, consommateur scène câblé ensuite) |
//! | `retiré` | champ supprimé du schéma et du code | aucun — le retrait destructif est interdit tant que `deny_unknown_fields` protège les configs existantes (leçon passe 52) |

use crate::geometry::{Alignment, AttachMode, Edge, GeometrySettings, OutputPolicy};
use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Miniatures du dock : UNE SEULE valeur est acceptée dans cette version
/// (constat P3-14 — le conseil relevait un champ présenté comme réglable mais
/// à valeur unique). Le champ reste sérialisé : le retirer ferait refuser par
/// `deny_unknown_fields` tout `config.json` existant qui le porte, et le
/// schéma `schemas/config-v1.schema.json` l'épingle en `const`. L'app
/// Paramètres ne l'expose PAS (aucun message/row thumbnail — vérifié passe
/// 52) : c'est une constante du schéma, pas un réglage utilisateur.
pub const DOCK_THUMBNAIL_WIDTH: u32 = 320;
pub const DOCK_THUMBNAIL_HEIGHT: u32 = 180;

/// Bornes des seuils sans consommateur câblé aujourd'hui (constat P3-14 :
/// « seuils trop permissifs » — trois champs entiers n'avaient AUCUNE borne).
/// Toute valeur hors borne est un refus typé au chargement comme à
/// l'enregistrement ; un futur consommateur élargit la borne avec la version
/// de schéma qui va avec.
pub const DOCK_AUTO_HIDE_DELAY_MS_MAX: u32 = 10_000;
pub const PRIVACY_CLIPBOARD_TTL_SECONDS_MAX: u64 = 86_400;
pub const MEDIA_LYRICS_FAILURE_TTL_SECONDS_MAX: u64 = 604_800;

/// Matériau du panneau notifications (lot 3) : DEUX variantes exactes, pas
/// plus. Toute autre chaîne est un REFUS TYPÉ de `validate()` citant les
/// valeurs attendues — jamais un clamp : une valeur inconnue ne peut pas être
/// « corrigée » silencieusement, elle signifie que le fichier ne vient pas de
/// cette version du schéma. Les valeurs non-chaîne (nombre, null, booléen,
/// conteneur) sont refusées par serde avant `validate()` (refus typé aussi).
pub const PANEL_VARIANTS: &[&str] = &["a", "b"];

/// Borne de longueur du chemin d'image de lentille (`panel_lens_path`, vide =
/// pas de lentille). PREMIÈRE borne de longueur portée par un champ texte de
/// cette configuration — les autres textes (`theme.active`,
/// `island.outputs.mode.outputs`) n'en portent aucune, absence documentée et
/// assumée : elle est introduite ICI comme garde-fou explicite pour qu'un
/// chemin démesuré ne transite ni dans config.json, ni dans la projection,
/// ni au journal (§20.1). 4096 = plafond d'un chemin Linux étendu, très
/// au-dessus de tout usage réel.
pub const PANEL_LENS_PATH_MAX_LEN: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Fr,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OpacitySettings {
    pub resting: f64,
    pub active: f64,
}

impl Default for OpacitySettings {
    fn default() -> Self {
        Self {
            resting: 0.50,
            active: 0.80,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AnimationSettings {
    pub enabled: bool,
    pub duration_scale: f64,
    pub reduced_motion: bool,
    pub stagger_ms: u32,
}

impl Default for AnimationSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            duration_scale: 1.0,
            reduced_motion: false,
            stagger_ms: 40,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpectrumSettings {
    pub enabled: bool,
    pub bands: u8,
    pub max_frequency_hz: u32,
    pub gain: f64,
    pub monochrome: bool,
}

impl Default for SpectrumSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            bands: 16,
            max_frequency_hz: 60,
            gain: 1.0,
            monochrome: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IslandSettings {
    pub enabled: bool,
    pub attach: AttachMode,
    pub edge: Edge,
    pub alignment: Alignment,
    pub outputs: OutputPolicy,
    pub geometry: GeometrySettings,
    pub opacity: OpacitySettings,
    pub animation: AnimationSettings,
    pub spectrum: SpectrumSettings,
    pub hide_on_lock: bool,
}

impl Default for IslandSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            attach: AttachMode::Auto,
            edge: Edge::Top,
            alignment: Alignment::Center,
            outputs: OutputPolicy::Primary,
            geometry: GeometrySettings::default(),
            opacity: OpacitySettings::default(),
            animation: AnimationSettings::default(),
            spectrum: SpectrumSettings::default(),
            hide_on_lock: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockDisplayMode {
    Intelligent,
    Normal,
    Hidden,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DockSettings {
    pub enabled: bool,
    pub display_mode: DockDisplayMode,
    pub auto_hide_delay_ms: u32,
    pub magnification: bool,
    pub thumbnail_width: u32,
    pub thumbnail_height: u32,
}

impl Default for DockSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            display_mode: DockDisplayMode::Intelligent,
            auto_hide_delay_ms: 500,
            magnification: false,
            thumbnail_width: DOCK_THUMBNAIL_WIDTH,
            thumbnail_height: DOCK_THUMBNAIL_HEIGHT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PrivacySettings {
    pub clipboard_history: bool,
    pub clipboard_text_only: bool,
    pub clipboard_ttl_seconds: u64,
    pub clear_clipboard_on_lock: bool,
    pub mask_media_on_lock: bool,
    pub mask_lyrics_on_lock: bool,
    pub mask_notifications_on_lock: bool,
    pub debug_include_logs: bool,
}

impl Default for PrivacySettings {
    fn default() -> Self {
        Self {
            clipboard_history: false,
            clipboard_text_only: true,
            clipboard_ttl_seconds: 3600,
            clear_clipboard_on_lock: true,
            mask_media_on_lock: true,
            mask_lyrics_on_lock: true,
            mask_notifications_on_lock: true,
            debug_include_logs: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MediaSettings {
    pub enabled: bool,
    pub lyrics_enabled: bool,
    pub lyrics_cache_quota_bytes: u64,
    pub lyrics_failure_ttl_seconds: u64,
    pub lyrics_recalibration_ms: u32,
}

impl Default for MediaSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            lyrics_enabled: true,
            lyrics_cache_quota_bytes: 500 * 1024 * 1024,
            lyrics_failure_ttl_seconds: 86_400,
            lyrics_recalibration_ms: 2500,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoUpdatePolicy {
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExtensionSettings {
    pub auto_update: AutoUpdatePolicy,
    pub plugins_enabled: bool,
    pub mods_enabled: bool,
}

impl Default for ExtensionSettings {
    fn default() -> Self {
        Self {
            auto_update: AutoUpdatePolicy::None,
            plugins_enabled: false,
            mods_enabled: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThemeSettings {
    pub active: String,
    pub minimum_luminance: f64,
    pub minimum_contrast: f64,
    pub high_contrast: bool,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            active: "nuit".to_owned(),
            minimum_luminance: 0.08,
            minimum_contrast: 4.5,
            high_contrast: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IslansiaConfig {
    pub schema_version: u32,
    pub language: Language,
    pub island: IslandSettings,
    pub dock: DockSettings,
    pub privacy: PrivacySettings,
    pub media: MediaSettings,
    pub extensions: ExtensionSettings,
    pub theme: ThemeSettings,
    /// Matériau du panneau notifications : "a" (verre sobre) ou "b" (lentille).
    /// Refus typé hors [`PANEL_VARIANTS`]. Champ PROJETÉ vers
    /// `state/config.json` (projection.rs) et exposé par l'app Paramètres
    /// (page Thème) ; le consommateur scène est câblé par le Master juste
    /// après ce lot — statut « non câblé » assumé d'ici là.
    pub panel_variant: String,
    /// Chemin de l'image de lentille pour le bending du verre (vide = pas de
    /// lentille), borné par [`PANEL_LENS_PATH_MAX_LEN`] en refus typé.
    /// L'existence du fichier n'est PAS vérifiée ici : une configuration
    /// valable avec un asset pas encore posé ne doit pas bloquer tout
    /// chargement — le repli (pas de lentille) est du ressort du consommateur.
    pub panel_lens_path: String,
    /// Mix du verre de l'île (refonte Vitreus, lot UI) : fraction bornée
    /// 0.0..=1.0 (`validate()` en REFUS TYPÉ, patron des opacités — jamais de
    /// clamp au chargement ; le clamp est à l'écriture GUI, où le curseur ne
    /// produit QUE des pour cents 0..=100 → /100). `None` = le réglage n'est
    /// pas géré : l'île garde le sien et la projection omet la clé (jamais de
    /// `null`). Champ ABSENT du fichier = `None` (serde `default` du
    /// conteneur) — un vieux config.json charge tel quel ; `null` explicite
    /// est un refus typé ([`fraction_optionnelle`]) et la clé n'est écrite
    /// QUE si renseignée (`skip_serializing_if`).
    #[serde(
        deserialize_with = "fraction_optionnelle",
        skip_serializing_if = "Option::is_none"
    )]
    pub glass_mix: Option<f64>,
    /// Volume audio de l'île — même contrat que [`IslansiaConfig::glass_mix`].
    #[serde(
        deserialize_with = "fraction_optionnelle",
        skip_serializing_if = "Option::is_none"
    )]
    pub audio_volume: Option<f64>,
    /// Luminosité de l'île — même contrat que [`IslansiaConfig::glass_mix`].
    #[serde(
        deserialize_with = "fraction_optionnelle",
        skip_serializing_if = "Option::is_none"
    )]
    pub brightness_level: Option<f64>,
}

impl Default for IslansiaConfig {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            language: Language::Fr,
            island: IslandSettings::default(),
            dock: DockSettings::default(),
            privacy: PrivacySettings::default(),
            media: MediaSettings::default(),
            extensions: ExtensionSettings::default(),
            theme: ThemeSettings::default(),
            panel_variant: "a".to_owned(),
            panel_lens_path: String::new(),
            glass_mix: None,
            audio_volume: None,
            brightness_level: None,
        }
    }
}

impl IslansiaConfig {
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(IslansiaError::InvalidConfig(format!(
                "schéma {} non supporté",
                self.schema_version
            )));
        }
        self.island.geometry.validate()?;
        if !self.island.opacity.resting.is_finite()
            || !self.island.opacity.active.is_finite()
            || !(0.0..=1.0).contains(&self.island.opacity.resting)
            || !(0.0..=1.0).contains(&self.island.opacity.active)
        {
            return Err(IslansiaError::InvalidConfig(
                "opacité hors de 0..1".to_owned(),
            ));
        }
        if self.island.animation.duration_scale < 0.0
            || self.island.animation.duration_scale > 4.0
            || self.island.animation.stagger_ms > 200
        {
            return Err(IslansiaError::InvalidConfig(
                "animation hors bornes".to_owned(),
            ));
        }
        if ![4, 8, 16].contains(&self.island.spectrum.bands)
            || self.island.spectrum.max_frequency_hz == 0
            || self.island.spectrum.max_frequency_hz > 60
            || !(0.0..=4.0).contains(&self.island.spectrum.gain)
        {
            return Err(IslansiaError::InvalidConfig(
                "spectre hors bornes (4/8/16 bandes, 60 Hz maximum)".to_owned(),
            ));
        }
        if self.media.lyrics_cache_quota_bytes == 0
            || self.media.lyrics_cache_quota_bytes > 2 * 1024 * 1024 * 1024
            || !(2000..=3000).contains(&self.media.lyrics_recalibration_ms)
        {
            return Err(IslansiaError::InvalidConfig(
                "cache ou recalage des paroles hors bornes".to_owned(),
            ));
        }
        if !(0.0..=1.0).contains(&self.theme.minimum_luminance)
            || !(1.0..=21.0).contains(&self.theme.minimum_contrast)
        {
            return Err(IslansiaError::InvalidConfig(
                "garde-fou de contraste invalide".to_owned(),
            ));
        }
        if self.dock.auto_hide_delay_ms > DOCK_AUTO_HIDE_DELAY_MS_MAX {
            return Err(IslansiaError::InvalidConfig(format!(
                "délai d'auto-masquage du dock hors bornes (0..={DOCK_AUTO_HIDE_DELAY_MS_MAX} ms)"
            )));
        }
        if self.dock.thumbnail_width != DOCK_THUMBNAIL_WIDTH
            || self.dock.thumbnail_height != DOCK_THUMBNAIL_HEIGHT
        {
            return Err(IslansiaError::InvalidConfig(format!(
                "miniatures limitées à {DOCK_THUMBNAIL_WIDTH}×{DOCK_THUMBNAIL_HEIGHT} dans cette version"
            )));
        }
        if self.privacy.clipboard_ttl_seconds > PRIVACY_CLIPBOARD_TTL_SECONDS_MAX {
            return Err(IslansiaError::InvalidConfig(format!(
                "durée de conservation du presse-papiers hors bornes \
                 (0..={PRIVACY_CLIPBOARD_TTL_SECONDS_MAX} s)"
            )));
        }
        if self.media.lyrics_failure_ttl_seconds > MEDIA_LYRICS_FAILURE_TTL_SECONDS_MAX {
            return Err(IslansiaError::InvalidConfig(format!(
                "durée de cache d'échec des paroles hors bornes \
                 (0..={MEDIA_LYRICS_FAILURE_TTL_SECONDS_MAX} s)"
            )));
        }
        if !PANEL_VARIANTS.contains(&self.panel_variant.as_str()) {
            return Err(IslansiaError::InvalidConfig(
                "panneau notifications : panel_variant invalide, \"a\" ou \"b\" attendu".to_owned(),
            ));
        }
        if self.panel_lens_path.chars().count() > PANEL_LENS_PATH_MAX_LEN {
            return Err(IslansiaError::InvalidConfig(format!(
                "panneau notifications : panel_lens_path trop long, \
                 {PANEL_LENS_PATH_MAX_LEN} caractères maximum"
            )));
        }
        for (nom, valeur) in [
            ("glass_mix", self.glass_mix),
            ("audio_volume", self.audio_volume),
            ("brightness_level", self.brightness_level),
        ] {
            if let Some(valeur) = valeur {
                if !valeur.is_finite() || !(0.0..=1.0).contains(&valeur) {
                    return Err(IslansiaError::InvalidConfig(format!("{nom} hors de 0..1")));
                }
            }
        }
        Ok(())
    }

    pub fn reset_geometry(&mut self) {
        self.island.geometry = GeometrySettings::default();
    }

    pub fn load(path: &Path) -> Result<Self> {
        let mut text = String::new();
        File::open(path)?.read_to_string(&mut text)?;
        let value: serde_json::Value = serde_json::from_str(&text)?;
        let migrated = migrate(value)?;
        let config: Self = serde_json::from_value(migrated)?;
        config.validate()?;
        Ok(config)
    }

    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        self.validate()?;
        let mut payload = serde_json::to_vec_pretty(self)?;
        payload.push(b'\n');
        crate::atomic::write(path, &payload)
    }
}

/// Migration explicite v0 → v1. Les versions invalides et futures sont
/// refusées par une erreur typée, JAMAIS converties en v0 par un cast
/// (constat P3-14 : l'ancien `as_u64().unwrap_or(0) as u32` transformait
/// chaîne, flottant, négatif, booléen, conteneur et entier hors u64 en v0,
/// donc en migration silencieuse vers v1 — mesuré par sonde, 10 formes
/// acceptées à tort avant correctif). Décisions de tranche :
/// - champ ABSENT = fichier hérité v0 → migration (contrat
///   `migrations/v0-to-v1.json`, « from: 0 ») ;
/// - `schema_version: 0` explicite = même traitement v0 ;
/// - entier > [`CURRENT_SCHEMA_VERSION`] = refus « version de schéma X non
///   supportée (attendu ≤ Y) » ;
/// - tout autre type ou valeur (chaîne, flottant, négatif, booléen, conteneur,
///   entier hors u64) = refus typé. Le message ne recopie JAMAIS une valeur
///   arbitraire (chaîne/conteneur) : seul le nom de type passe au journal
///   (§20.1 — pas de contenu privé).
pub fn migrate(mut value: serde_json::Value) -> Result<serde_json::Value> {
    let object = value
        .as_object_mut()
        .ok_or_else(|| IslansiaError::InvalidConfig("la racine doit être un objet".to_owned()))?;
    let version = match object.get("schema_version") {
        None => 0u64,
        Some(serde_json::Value::Number(number)) => number.as_u64().ok_or_else(|| {
            IslansiaError::InvalidConfig(format!(
                "version de schéma {number} invalide : entier entre 0 et \
                 {CURRENT_SCHEMA_VERSION} attendu"
            ))
        })?,
        Some(other) => {
            return Err(IslansiaError::InvalidConfig(format!(
                "version de schéma invalide : {} trouvé, entier attendu",
                json_value_type(other)
            )))
        }
    };
    if version > u64::from(CURRENT_SCHEMA_VERSION) {
        return Err(IslansiaError::InvalidConfig(format!(
            "version de schéma {version} non supportée (attendu ≤ {CURRENT_SCHEMA_VERSION})"
        )));
    }
    if version == 0 {
        if !object.contains_key("island") {
            if let Some(bubble) = object.remove("bubble") {
                object.insert("island".to_owned(), bubble);
            }
        }
        object.insert(
            "schema_version".to_owned(),
            serde_json::Value::from(CURRENT_SCHEMA_VERSION),
        );
    }
    Ok(value)
}

/// Nom de type JSON pour un message d'erreur : la valeur elle-même n'est
/// jamais recopiée (une chaîne arbitraire ne doit pas transiter au journal).
fn json_value_type(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "booléen",
        serde_json::Value::Number(_) => "nombre non entier",
        serde_json::Value::String(_) => "chaîne",
        serde_json::Value::Array(_) => "liste",
        serde_json::Value::Object(_) => "objet",
    }
}

/// Désérialisation des trois réglages fractionnels du verre (refonte
/// Vitreus : `glass_mix`, `audio_volume`, `brightness_level`). Champ ABSENT
/// = `None` (réglage non géré — `serde(default)` du conteneur, compat
/// ascendante avec les configs pré-lot) ; nombre = réglage porté (les
/// bornes 0..1 restent le domaine de [`IslansiaConfig::validate`], patron
/// des opacités) ; `null` explicite est un REFUS TYPÉ, jamais hérité ni
/// assimilé à « absent » — même distinction absent/null que les champs du
/// panneau (test `migration_champs_panneau_absents_herites_jamais_refuses`).
/// La sérialisation OMET le champ si `None` (`skip_serializing_if`) :
/// aucun `null` n'est jamais écrit dans un config.json.
fn fraction_optionnelle<'de, D>(deserializer: D) -> std::result::Result<Option<f64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    deserializer.deserialize_option(VisiteurFraction)
}

/// Visiteur du réglage optionnel : refuse `null`/`unit`, délègue le contenu
/// (toute précision numérique) à [`VisiteurFractionNombre`].
struct VisiteurFraction;

impl<'de> serde::de::Visitor<'de> for VisiteurFraction {
    type Value = Option<f64>;

    fn expecting(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.write_str("un nombre (réglage porté) ou un champ absent (réglage non géré)")
    }

    fn visit_none<E>(self) -> std::result::Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        Err(E::custom(
            "null explicite refusé : omets la clé (réglage non géré) plutôt que d'écrire null",
        ))
    }

    fn visit_unit<E>(self) -> std::result::Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        self.visit_none()
    }

    fn visit_some<D>(self, deserializer: D) -> std::result::Result<Self::Value, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer
            .deserialize_f64(VisiteurFractionNombre)
            .map(Some)
    }
}

/// Visiteur du nombre du réglage : seuls les TYPES acceptables sont posés
/// ici (u64 / i64 / f64 de serde_json) — le domaine 0..1 reste celui de
/// `validate()`, jamais dupliqué côté sérialisation.
struct VisiteurFractionNombre;

impl<'de> serde::de::Visitor<'de> for VisiteurFractionNombre {
    type Value = f64;

    fn expecting(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.write_str("un nombre")
    }

    fn visit_f64<E>(self, value: f64) -> std::result::Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        Ok(value)
    }

    fn visit_u64<E>(self, value: u64) -> std::result::Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        Ok(value as f64)
    }

    fn visit_i64<E>(self, value: i64) -> std::result::Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        Ok(value as f64)
    }
}

/// Thème déclaratif : aucune commande, destination ou template exécutable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeDefinition {
    pub name: String,
    pub background: String,
    pub foreground: String,
    pub opacity_resting: f64,
    pub opacity_active: f64,
    pub reduced_motion: bool,
}

impl ThemeDefinition {
    pub fn from_toml(text: &str) -> Result<Self> {
        let theme: Self = toml::from_str(text)?;
        if theme.name.trim().is_empty()
            || !(0.0..=1.0).contains(&theme.opacity_resting)
            || !(0.0..=1.0).contains(&theme.opacity_active)
        {
            return Err(IslansiaError::InvalidConfig("thème hors bornes".to_owned()));
        }
        Ok(theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // — P3-15 : cohérence schéma ↔ défauts (une seule autorité : config.rs).
    // Le schéma `schemas/config-v1.schema.json` ne porte pas de mots-clés
    // `default` : ses valeurs imposées sont des `const` (version de schéma,
    // miniatures, auto_update) et des `enum`. Tout `const` ou `default` du
    // schéma qui diverge des défauts d'ici, tout champ présent d'un seul
    // côté (`additionalProperties: false`), tout défaut hors enum et tout
    // écart de type font échouer le test en nommant le champ divergent.
    // Les bornes restent le domaine de `validate()` — ce test épingle les
    // valeurs PAR DÉFAUT et la structure, pas les plages.
    fn charger_schema() -> serde_json::Value {
        let chemin = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../schemas/config-v1.schema.json"
        );
        let texte = std::fs::read_to_string(chemin)
            .unwrap_or_else(|erreur| panic!("schéma introuvable ({chemin}) : {erreur}"));
        serde_json::from_str(&texte).unwrap_or_else(|erreur| panic!("schéma illisible : {erreur}"))
    }

    fn chemin_enfant(parent: &str, cle: &str) -> String {
        if parent.is_empty() {
            cle.to_owned()
        } else {
            format!("{parent}.{cle}")
        }
    }

    /// Marqueur des réglages OPTIONNELS du verre dans le schéma : un champ
    /// absent des défauts sérialisés est légitime UNIQUEMENT pour les nœuds
    /// ainsi étiquetés (`$comment` « optionnel ») — jamais un laissez-passer
    /// générique.
    fn champ_optionnel(noeud: &serde_json::Value) -> bool {
        noeud
            .get("$comment")
            .and_then(serde_json::Value::as_str)
            .map_or(false, |commentaire| commentaire.contains("optionnel"))
    }

    fn verifier_feuille(
        schema_feuille: &serde_json::Value,
        valeur: &serde_json::Value,
        chemin: &str,
        divergences: &mut Vec<String>,
    ) {
        if let Some(constante) = schema_feuille.get("const") {
            if constante != valeur {
                divergences.push(format!(
                    "{chemin} : const du schéma {constante} ≠ défaut config.rs {valeur}"
                ));
            }
        }
        if let Some(defaut) = schema_feuille.get("default") {
            if defaut != valeur {
                divergences.push(format!(
                    "{chemin} : default du schéma {defaut} ≠ défaut config.rs {valeur}"
                ));
            }
        }
        if let Some(serde_json::Value::Array(choix)) = schema_feuille.get("enum") {
            if !choix.contains(valeur) {
                divergences.push(format!("{chemin} : défaut {valeur} hors enum du schéma"));
            }
        }
        if let Some(type_attendu) = schema_feuille.get("type").and_then(|v| v.as_str()) {
            let conforme = match type_attendu {
                "number" => valeur.is_number(),
                "integer" => valeur
                    .as_f64()
                    .map(|nombre| nombre.fract() == 0.0)
                    .unwrap_or(false),
                "boolean" => valeur.is_boolean(),
                "string" => valeur.is_string(),
                "object" => valeur.is_object(),
                _ => true,
            };
            if !conforme {
                divergences.push(format!(
                    "{chemin} : type du schéma {type_attendu} ≠ défaut {valeur}"
                ));
            }
        }
    }

    fn comparer(
        schema: &serde_json::Value,
        valeur: &serde_json::Value,
        chemin: &str,
        divergences: &mut Vec<String>,
    ) {
        // Objet de schéma avec "properties" → récursion structurelle.
        if let Some(serde_json::Value::Object(props)) = schema.get("properties") {
            match valeur {
                serde_json::Value::Object(valeurs) => {
                    for (cle, noeud_enfant) in props {
                        let chemin_fils = chemin_enfant(chemin, cle);
                        match valeurs.get(cle) {
                            Some(valeur_fille) => {
                                comparer(noeud_enfant, valeur_fille, &chemin_fils, divergences);
                            }
                            None => {
                                // Réglages optionnels du verre (refonte
                                // Vitreus) : `skip_serializing_if` — un
                                // réglage non géré n'est jamais sérialisé
                                // (absent = pas géré, jamais null). Le
                                // marqueur `$comment` du schéma rend
                                // l'exception EXPLICITE : tout autre champ
                                // du schéma absent des défauts reste un
                                // échec, la garde anti-dérive est intacte
                                // (test `schema_marque_les_reglages_verre_optionnels`).
                                if champ_optionnel(noeud_enfant) {
                                    continue;
                                }
                                divergences.push(format!(
                                    "{chemin_fils} : présent au schéma, absent des défauts config.rs"
                                ))
                            }
                        }
                    }
                    for cle in valeurs.keys() {
                        if !props.contains_key(cle) {
                            divergences.push(format!(
                                "{} : présent dans les défauts, interdit par additionalProperties: false du schéma",
                                chemin_enfant(chemin, cle)
                            ));
                        }
                    }
                }
                _ => divergences.push(format!("{chemin} : le schéma attend un objet")),
            }
            return;
        }
        // Feuille (const/default/enum/type, ou oneOf comme island.outputs :
        // un seul réglage, forme interne validée par serde).
        verifier_feuille(schema, valeur, chemin, divergences);
    }

    #[test]
    fn schema_et_defauts_config_coherents() {
        let schema = charger_schema();
        let defauts =
            serde_json::to_value(IslansiaConfig::default()).expect("défauts sérialisables");
        let mut divergences = Vec::new();
        comparer(&schema, &defauts, "", &mut divergences);
        assert!(
            divergences.is_empty(),
            "défauts divergents schéma ↔ config.rs : {divergences:#?}"
        );
    }

    // — P3-16 : métadonnées de statut par réglage. Miroir machine de la
    // table « Statuts des réglages » en tête de fichier ; les cinq statuts
    // y sont documentés avec leurs consommateurs. `retiré` n'a AUCUNE entrée
    // dans cette version — il reste dans STATUTS_CONNUS pour que le choix
    // explicite « retiré = aucun » soit classable si un jour il existe.
    const CABLE: &str = "câblé";
    const RESERVE_SANS_CONSOMMATEUR: &str = "sans consommateur-réservé";
    const CONSTANT: &str = "constant";
    const NON_CABLE: &str = "non câblé";
    const RETIRE: &str = "retiré";
    const STATUTS_CONNUS: &[&str] = &[
        CABLE,
        RESERVE_SANS_CONSOMMATEUR,
        CONSTANT,
        NON_CABLE,
        RETIRE,
    ];

    /// Un chemin par champ feuille du schéma ; `island.outputs` (oneOf) est
    /// une feuille : un réglage = un statut.
    const STATUTS_REGLAGES: &[(&str, &str)] = &[
        // câblé — projection chaude (crates/islansia-core/src/projection.rs:58-65)
        ("island.opacity.resting", CABLE),
        ("island.opacity.active", CABLE),
        ("island.animation.reduced_motion", CABLE),
        ("island.spectrum.enabled", CABLE),
        // câblé — lecture Rust (crates/islansia-core/src/privacy.rs:271-299)
        ("privacy.clipboard_history", CABLE),
        ("privacy.clipboard_text_only", CABLE),
        ("privacy.mask_media_on_lock", CABLE),
        ("privacy.mask_lyrics_on_lock", CABLE),
        ("privacy.mask_notifications_on_lock", CABLE),
        // sans consommateur-réservé — bornés par refus typé, non exposés GUI
        ("dock.auto_hide_delay_ms", RESERVE_SANS_CONSOMMATEUR),
        ("privacy.clipboard_ttl_seconds", RESERVE_SANS_CONSOMMATEUR),
        (
            "media.lyrics_failure_ttl_seconds",
            RESERVE_SANS_CONSOMMATEUR,
        ),
        // constant — const du schéma + validate()
        ("schema_version", CONSTANT),
        ("dock.thumbnail_width", CONSTANT),
        ("dock.thumbnail_height", CONSTANT),
        ("extensions.auto_update", CONSTANT),
        // non câblé — aucun lecteur runtime (« champs non mappés »,
        // shell/island.luau ; la scène code ses valeurs en dur)
        ("language", NON_CABLE),
        ("island.enabled", NON_CABLE),
        ("island.attach", NON_CABLE),
        ("island.edge", NON_CABLE),
        ("island.alignment", NON_CABLE),
        ("island.outputs", NON_CABLE),
        ("island.hide_on_lock", NON_CABLE),
        ("island.geometry.margin_edge_pct", NON_CABLE),
        ("island.geometry.margin_lateral_pct", NON_CABLE),
        ("island.geometry.offset_x_pct", NON_CABLE),
        ("island.geometry.offset_y_pct", NON_CABLE),
        ("island.geometry.compact_width_pct", NON_CABLE),
        ("island.geometry.min_width_pct", NON_CABLE),
        ("island.geometry.max_width_pct", NON_CABLE),
        ("island.geometry.compact_height_pct", NON_CABLE),
        ("island.geometry.expanded_height_pct", NON_CABLE),
        ("island.geometry.radius_px", NON_CABLE),
        ("island.geometry.border_px", NON_CABLE),
        ("island.geometry.padding_px", NON_CABLE),
        ("island.geometry.safe_area", NON_CABLE),
        ("island.geometry.exclusive_zone", NON_CABLE),
        ("island.animation.enabled", NON_CABLE),
        ("island.animation.duration_scale", NON_CABLE),
        ("island.animation.stagger_ms", NON_CABLE),
        ("island.spectrum.bands", NON_CABLE),
        ("island.spectrum.max_frequency_hz", NON_CABLE),
        ("island.spectrum.gain", NON_CABLE),
        ("island.spectrum.monochrome", NON_CABLE),
        ("dock.enabled", NON_CABLE),
        ("dock.display_mode", NON_CABLE),
        ("dock.magnification", NON_CABLE),
        ("privacy.clear_clipboard_on_lock", NON_CABLE),
        ("privacy.debug_include_logs", NON_CABLE),
        ("media.enabled", NON_CABLE),
        ("media.lyrics_enabled", NON_CABLE),
        ("media.lyrics_cache_quota_bytes", NON_CABLE),
        ("media.lyrics_recalibration_ms", NON_CABLE),
        ("extensions.plugins_enabled", NON_CABLE),
        ("extensions.mods_enabled", NON_CABLE),
        ("theme.active", NON_CABLE),
        ("theme.minimum_luminance", NON_CABLE),
        ("theme.minimum_contrast", NON_CABLE),
        ("theme.high_contrast", NON_CABLE),
        // non câblé — panneau notifications (lot 3) : champs PROJETÉS vers
        // state/config.json (projection.rs) et exposés par l'app Paramètres
        // (page Thème), mais SANS lecteur runtime aujourd'hui — le
        // consommateur scène (island.plm/island.luau) est câblé par le
        // Master juste après ce lot ; reclasser en « câblé » à ce moment-là.
        ("panel_variant", NON_CABLE),
        ("panel_lens_path", NON_CABLE),
        // non câblé — verre, volume, luminosité (refonte Vitreus, lot UI) :
        // `Option<f64>` borné 0..1 par validate() en refus typé (jamais de
        // clamp au chargement, le curseur GUI écrit 0..=100 % → /100),
        // sérialisé seulement si renseigné (`skip_serializing_if` — absent =
        // pas géré, jamais null), PROJETÉ au top-level seulement si
        // renseigné (projection.rs) et exposé par l'app Paramètres
        // (section « Verre », page Thème) ; le consommateur scène est
        // câblé ensuite ; reclasser en « câblé » à ce moment-là.
        ("glass_mix", NON_CABLE),
        ("audio_volume", NON_CABLE),
        ("brightness_level", NON_CABLE),
    ];

    fn chemins_feuille(schema: &serde_json::Value, prefixe: &str, sortie: &mut Vec<String>) {
        match schema.get("properties") {
            Some(serde_json::Value::Object(props)) => {
                for (cle, noeud) in props {
                    let chemin = chemin_enfant(prefixe, cle);
                    chemins_feuille(noeud, &chemin, sortie);
                }
            }
            _ => sortie.push(prefixe.to_owned()),
        }
    }

    #[test]
    fn statuts_reglages_couvrant_tout_le_schema() {
        let schema = charger_schema();
        let mut feuilles = Vec::new();
        chemins_feuille(&schema, "", &mut feuilles);
        assert!(
            feuilles.len() >= 61,
            "énumération du schéma suspecte : {feuilles:?}"
        );

        let non_classes: Vec<&str> = feuilles
            .iter()
            .map(String::as_str)
            .filter(|chemin| {
                !STATUTS_REGLAGES
                    .iter()
                    .any(|(chemin_classe, _)| chemin_classe == chemin)
            })
            .collect();
        assert!(
            non_classes.is_empty(),
            "champs du schéma sans statut listé : {non_classes:?}"
        );

        let obsoletes: Vec<&str> = STATUTS_REGLAGES
            .iter()
            .map(|(chemin, _)| *chemin)
            .filter(|chemin| !feuilles.iter().any(|feuille| feuille == chemin))
            .collect();
        assert!(
            obsoletes.is_empty(),
            "statuts listés pour des champs absents du schéma : {obsoletes:?}"
        );

        for (chemin, statut) in STATUTS_REGLAGES {
            assert!(
                STATUTS_CONNUS.contains(statut),
                "statut inconnu pour {chemin} : {statut}"
            );
        }
    }

    #[test]
    fn defauts_valides_et_confidentiels() {
        let config = IslansiaConfig::default();
        config.validate().unwrap();
        assert!(config.privacy.mask_lyrics_on_lock);
        assert!(!config.extensions.plugins_enabled);
        assert_eq!(config.island.spectrum.max_frequency_hz, 60);
    }

    #[test]
    fn migration_v0_et_rejet_du_futur() {
        let migrated = migrate(serde_json::json!({
            "bubble": {"enabled": true}
        }))
        .unwrap();
        assert_eq!(migrated["schema_version"], 1);
        assert!(migrated.get("island").is_some());
        assert!(migrate(serde_json::json!({"schema_version": 99})).is_err());
    }

    #[test]
    fn version_1_exacte_intacte_et_version_0_explicite_migree() {
        let valeur = serde_json::json!({"schema_version": 1, "island": {"enabled": true}});
        let migre = migrate(valeur.clone()).unwrap();
        assert_eq!(migre, valeur, "v1 courante : aucune mutation");
        let migre = migrate(serde_json::json!(
            {"schema_version": 0, "bubble": {"enabled": true}}
        ))
        .unwrap();
        assert_eq!(migre["schema_version"], 1);
        assert!(migre.get("island").is_some());
    }

    #[test]
    fn versions_mal_typees_refusees_jamais_converties_en_v0() {
        // Constat P3-14 : l'ancien cast `as_u64().unwrap_or(0)` transformait
        // chacune de ces formes en v0, donc en migration silencieuse vers v1
        // (8 formes ACCEPTÉES à tort, mesuré par sonde avant correctif).
        for texte in [
            r#"{"schema_version": "99"}"#,
            r#"{"schema_version": "1"}"#,
            r#"{"schema_version": -1}"#,
            r#"{"schema_version": 1.5}"#,
            r#"{"schema_version": 0.5}"#,
            r#"{"schema_version": 1e30}"#,
            r#"{"schema_version": 99999999999999999999}"#,
            r#"{"schema_version": true}"#,
            r#"{"schema_version": null}"#,
            r#"{"schema_version": [1]}"#,
            r#"{"schema_version": {"v": 1}}"#,
        ] {
            let valeur: serde_json::Value = serde_json::from_str(texte).unwrap();
            let erreur = migrate(valeur).unwrap_err();
            assert!(
                erreur.to_string().contains("version de schéma"),
                "message sans mention typée pour {texte} : {erreur}"
            );
        }
        // La valeur arbitraire d'une chaîne ne transite JAMAIS au journal.
        let erreur = migrate(serde_json::json!({"schema_version": "99"})).unwrap_err();
        assert!(erreur.to_string().contains("chaîne"));
        assert!(!erreur.to_string().contains("99"));
    }

    #[test]
    fn version_future_refusee_avec_message_type_exact() {
        let erreur = migrate(serde_json::json!({"schema_version": 99})).unwrap_err();
        assert_eq!(
            erreur.to_string(),
            "configuration invalide: version de schéma 99 non supportée (attendu ≤ 1)"
        );
        let erreur = migrate(serde_json::json!({"schema_version": 4294967297u64})).unwrap_err();
        assert!(
            erreur.to_string().contains("4294967297"),
            "au-delà de u32 aussi refusé : {erreur}"
        );
    }

    #[test]
    fn chargement_refuse_les_versions_mal_typees_et_futures() {
        let directory = tempfile::tempdir().unwrap();
        for (nom, texte) in [
            ("future", r#"{"schema_version": 99}"#),
            ("chaine", r#"{"schema_version": "1"}"#),
            ("negatif", r#"{"schema_version": -1}"#),
            ("flottant", r#"{"schema_version": 0.5}"#),
        ] {
            let path = directory.path().join(format!("{nom}.json"));
            std::fs::write(&path, texte).unwrap();
            let erreur = IslansiaConfig::load(&path).unwrap_err();
            assert!(
                erreur.to_string().contains("version de schéma"),
                "{nom} : {erreur}"
            );
        }
        // Le fichier légitime v1 charge toujours.
        let path = directory.path().join("v1.json");
        std::fs::write(&path, r#"{"schema_version": 1}"#).unwrap();
        IslansiaConfig::load(&path).unwrap();
    }

    #[test]
    fn miniatures_constante_unique_documentee() {
        assert_eq!(DOCK_THUMBNAIL_WIDTH, 320);
        assert_eq!(DOCK_THUMBNAIL_HEIGHT, 180);
        let mut config = IslansiaConfig::default();
        config.validate().unwrap();
        config.dock.thumbnail_width = 640;
        let erreur = config.validate().unwrap_err();
        assert!(
            erreur.to_string().contains("miniatures limitées à 320×180"),
            "{erreur}"
        );
        config.dock.thumbnail_width = DOCK_THUMBNAIL_WIDTH;
        config.dock.thumbnail_height = 641;
        assert!(config.validate().is_err());
    }

    #[test]
    fn seuils_sans_consommateur_bornes_par_refus_type() {
        let mut config = IslansiaConfig::default();
        config.validate().unwrap();
        config.dock.auto_hide_delay_ms = DOCK_AUTO_HIDE_DELAY_MS_MAX;
        config.validate().unwrap();
        config.dock.auto_hide_delay_ms = DOCK_AUTO_HIDE_DELAY_MS_MAX + 1;
        assert!(config.validate().unwrap_err().to_string().contains("dock"));
        config.dock.auto_hide_delay_ms = 500;
        config.privacy.clipboard_ttl_seconds = PRIVACY_CLIPBOARD_TTL_SECONDS_MAX;
        config.validate().unwrap();
        config.privacy.clipboard_ttl_seconds = PRIVACY_CLIPBOARD_TTL_SECONDS_MAX + 1;
        assert!(config
            .validate()
            .unwrap_err()
            .to_string()
            .contains("presse-papiers"));
        config.privacy.clipboard_ttl_seconds = 3600;
        config.media.lyrics_failure_ttl_seconds = MEDIA_LYRICS_FAILURE_TTL_SECONDS_MAX;
        config.validate().unwrap();
        config.media.lyrics_failure_ttl_seconds = MEDIA_LYRICS_FAILURE_TTL_SECONDS_MAX + 1;
        assert!(config
            .validate()
            .unwrap_err()
            .to_string()
            .contains("paroles"));
    }

    #[test]
    fn variante_panneau_bornee_par_refus_type() {
        let mut config = IslansiaConfig::default();
        config.validate().unwrap(); // défaut "a" accepté
        config.panel_variant = "b".to_owned();
        config.validate().unwrap(); // "b" accepté
        for mauvaise in ["c", "", "A", "ab"] {
            config.panel_variant = mauvaise.to_owned();
            let message = config.validate().unwrap_err().to_string();
            assert!(
                message.contains("panel_variant")
                    && message.contains("\"a\"")
                    && message.contains("\"b\""),
                "{mauvaise} : message sans valeurs attendues : {message}"
            );
        }
        // Types JSON non chaîne : refus typés par serde AVANT validate()
        // (jamais convertis en chaîne, jamais clampés).
        for valeur in [
            serde_json::json!(2),
            serde_json::json!(null),
            serde_json::json!(true),
            serde_json::json!(["a"]),
        ] {
            let objet = serde_json::json!({"schema_version": 1, "panel_variant": valeur});
            assert!(
                serde_json::from_value::<IslansiaConfig>(objet).is_err(),
                "type non chaîne accepté à tort : {valeur}"
            );
        }
    }

    #[test]
    fn chemin_lentille_borne_longueur_refus_type() {
        let mut config = IslansiaConfig::default();
        config.validate().unwrap(); // vide = pas de lentille
        config.panel_lens_path = "x".repeat(PANEL_LENS_PATH_MAX_LEN);
        config.validate().unwrap(); // borne inclusive
        config.panel_lens_path = "x".repeat(PANEL_LENS_PATH_MAX_LEN + 1);
        let message = config.validate().unwrap_err().to_string();
        assert!(
            message.contains("panel_lens_path") && message.contains("4096"),
            "message sans borne nommée : {message}"
        );
        // Le contenu du chemin ne transite JAMAIS au message (§20.1).
        assert!(!message.contains("xxxx"), "{message}");
    }

    #[test]
    fn migration_champs_panneau_absents_herites_jamais_refuses() {
        // v0 héritée : AUCUN champ panneau → défauts, jamais refusés.
        let migre = migrate(serde_json::json!({"bubble": {"enabled": true}})).unwrap();
        let config: IslansiaConfig = serde_json::from_value(migre).unwrap();
        config.validate().unwrap();
        assert_eq!(config.panel_variant, "a");
        assert_eq!(config.panel_lens_path, "");
        // v1 explicite sans les champs panneau (fichier existant pré-lot) :
        // même héritage, par le défaut du struct (serde container default).
        let directory = tempfile::tempdir().unwrap();
        let fichier = directory.path().join("v1-sans-panneau.json");
        std::fs::write(&fichier, r#"{"schema_version": 1}"#).unwrap();
        let config = IslansiaConfig::load(&fichier).unwrap();
        assert_eq!(config.panel_variant, "a");
        assert_eq!(config.panel_lens_path, "");
        // Distinction absent/null : null EXPLICITE est refusé, pas hérité.
        let objet = serde_json::json!({"schema_version": 1, "panel_variant": null});
        assert!(serde_json::from_value::<IslansiaConfig>(objet).is_err());
    }

    #[test]
    fn schema_panneau_parite_enum_et_borne_sans_default() {
        let schema = charger_schema();
        let variant = &schema["properties"]["panel_variant"];
        assert_eq!(variant["enum"], serde_json::json!(["a", "b"]));
        assert!(
            variant.get("default").is_none() && variant.get("const").is_none(),
            "le schéma ne porte AUCUN mot-clé default (4 const) — ne pas en introduire"
        );
        let lentille = &schema["properties"]["panel_lens_path"];
        assert_eq!(lentille["type"], "string");
        assert_eq!(lentille["maxLength"], 4096);
        assert!(
            lentille.get("default").is_none() && lentille.get("const").is_none(),
            "le schéma ne porte AUCUN mot-clé default (4 const) — ne pas en introduire"
        );
    }

    // — Verre, volume, luminosité (refonte Vitreus, lot UI) : réglages
    // optionnels, compatibles ascendante par l'ABSENCE.
    #[test]
    fn reglages_verre_herites_les_nuls_explicites_refuses() {
        let directory = tempfile::tempdir().unwrap();
        let fichier = directory.path().join("v1-sans-verre.json");
        std::fs::write(&fichier, r#"{"schema_version": 1}"#).unwrap();
        let config = IslansiaConfig::load(&fichier).unwrap();
        config.validate().unwrap();
        assert_eq!(config.glass_mix, None, "absent = pas géré");
        assert_eq!(config.audio_volume, None);
        assert_eq!(config.brightness_level, None);
        // Distinction absent/null (patron des champs du panneau) : null
        // EXPLICITE est refusé, jamais assimilé à « non géré ».
        for cle in ["glass_mix", "audio_volume", "brightness_level"] {
            let mut objet = serde_json::Map::new();
            objet.insert("schema_version".to_owned(), serde_json::json!(1));
            objet.insert(cle.to_owned(), serde_json::Value::Null);
            assert!(
                serde_json::from_value::<IslansiaConfig>(serde_json::Value::Object(objet)).is_err(),
                "null explicite accepté à tort pour {cle}"
            );
        }
    }

    #[test]
    fn reglages_verre_seuls_omis_puis_sauvegarde_fidele() {
        // Les trois clés None n'apparaissent JAMAIS dans le JSON écrit :
        // absent = pas géré (contrat projection — pas de null).
        let objet = serde_json::to_value(IslansiaConfig::default()).unwrap();
        assert!(objet.get("glass_mix").is_none());
        assert!(objet.get("audio_volume").is_none());
        assert!(objet.get("brightness_level").is_none());
        // Réglé : la clé part avec la valeur exacte.
        let config = IslansiaConfig {
            glass_mix: Some(0.37),
            ..IslansiaConfig::default()
        };
        let objet = serde_json::to_value(config).unwrap();
        assert_eq!(objet["glass_mix"], 0.37);
        assert!(objet.get("audio_volume").is_none());
        // Round-trip complet : ce qui est chargé est ce qui a été écrit.
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.json");
        let config = IslansiaConfig {
            audio_volume: Some(0.0),
            brightness_level: Some(1.0),
            ..IslansiaConfig::default()
        };
        config.save_atomic(&path).unwrap();
        let relu = IslansiaConfig::load(&path).unwrap();
        assert_eq!(relu, config);
    }

    #[test]
    fn fractions_verre_bornees_par_refus_type() {
        IslansiaConfig::default().validate().unwrap(); // None = pas géré : valide
        let config = IslansiaConfig {
            glass_mix: Some(0.0),
            audio_volume: Some(1.0),
            brightness_level: Some(0.75),
            ..IslansiaConfig::default()
        };
        config.validate().unwrap(); // bornes incluses
        for (nom, verre, volume, luminosite) in [
            ("glass_mix", Some(1.05), None, None),
            ("glass_mix", Some(-0.01), None, None),
            ("glass_mix", Some(f64::NAN), None, None),
            ("glass_mix", Some(f64::INFINITY), None, None),
            ("audio_volume", None, Some(1.0001), None),
            ("audio_volume", None, Some(-0.001), None),
            ("brightness_level", None, None, Some(2.0)),
            ("brightness_level", None, None, Some(-1.0)),
        ] {
            let config = IslansiaConfig {
                glass_mix: verre,
                audio_volume: volume,
                brightness_level: luminosite,
                ..IslansiaConfig::default()
            };
            let message = config.validate().unwrap_err().to_string();
            assert!(
                message.contains(nom) && message.contains("0..1"),
                "{nom} : message sans refus typé nommé : {message}"
            );
        }
    }

    #[test]
    fn schema_marque_les_reglages_verre_optionnels() {
        let schema = charger_schema();
        let marques: Vec<&str> = schema["properties"]
            .as_object()
            .expect("schéma : racine properties")
            .iter()
            .filter(|(_cle, noeud)| champ_optionnel(noeud))
            .map(|(cle, _)| cle.as_str())
            .collect();
        assert_eq!(
            marques,
            ["audio_volume", "brightness_level", "glass_mix"],
            "SEULS les trois réglages du verre sont marqués optionnels"
        );
        for cle in ["audio_volume", "brightness_level", "glass_mix"] {
            let noeud = &schema["properties"][cle];
            assert_eq!(noeud["type"], "number");
            assert_eq!(noeud["minimum"], 0);
            assert_eq!(noeud["maximum"], 1);
            assert!(
                noeud.get("default").is_none() && noeud.get("const").is_none(),
                "le schéma ne porte AUCUN mot-clé default — ne pas en introduire"
            );
        }
    }

    #[test]
    fn sauvegarde_atomique_et_relecture() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("nested/config.json");
        let mut config = IslansiaConfig::default();
        config.island.opacity.active = 0.9;
        config.save_atomic(&path).unwrap();
        assert_eq!(IslansiaConfig::load(&path).unwrap(), config);
        let entries = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        assert_eq!(entries, vec![std::ffi::OsString::from("config.json")]);
    }

    #[test]
    fn temporaire_orphelin_d_un_crash_ne_bloque_pas_l_enregistrement() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.json");
        let orphan = directory
            .path()
            .join(format!(".config.json.{}.tmp", std::process::id()));
        std::fs::write(&orphan, "écriture interrompue").unwrap();
        IslansiaConfig::default().save_atomic(&path).unwrap();
        assert_eq!(
            IslansiaConfig::load(&path).unwrap(),
            IslansiaConfig::default()
        );
    }

    #[test]
    fn configuration_inconnue_ou_invalide_refusee() {
        assert!(serde_json::from_value::<IslansiaConfig>(serde_json::json!({
            "schema_version": 1,
            "commande": "rm -rf /"
        }))
        .is_err());
        let mut config = IslansiaConfig::default();
        config.island.spectrum.max_frequency_hz = 240;
        assert!(config.validate().is_err());
    }

    #[test]
    fn theme_declaratif_refuse_champ_executable() {
        assert!(ThemeDefinition::from_toml(
            r##"name = "hostile"
background = "#000000"
foreground = "#ffffff"
opacity_resting = 0.5
opacity_active = 0.8
reduced_motion = false
command = "sh"
"##
        )
        .is_err());
    }
}
