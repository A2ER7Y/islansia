use crate::geometry::{Alignment, AttachMode, Edge, GeometrySettings, OutputPolicy};
use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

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
            thumbnail_width: 320,
            thumbnail_height: 180,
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
        if self.dock.thumbnail_width != 320 || self.dock.thumbnail_height != 180 {
            return Err(IslansiaError::InvalidConfig(
                "miniatures limitées à 320×180 dans cette version".to_owned(),
            ));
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
        let parent = path.parent().ok_or_else(|| {
            IslansiaError::UnsafePath(path.to_path_buf())
        })?;
        std::fs::create_dir_all(parent)?;
        let temporary = temporary_path(path);
        let payload = serde_json::to_vec_pretty(self)?;
        {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(&temporary)?;
            file.write_all(&payload)?;
            file.write_all(b"\n")?;
            file.sync_all()?;
        }
        if let Err(error) = std::fs::rename(&temporary, path) {
            let _ = std::fs::remove_file(&temporary);
            return Err(error.into());
        }
        File::open(parent)?.sync_all()?;
        Ok(())
    }
}

fn temporary_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("config.json");
    path.with_file_name(format!(".{name}.{}.tmp", std::process::id()))
}

/// Migration explicite v0 → v1. Une version future est refusée, jamais devinée.
pub fn migrate(mut value: serde_json::Value) -> Result<serde_json::Value> {
    let object = value.as_object_mut().ok_or_else(|| {
        IslansiaError::InvalidConfig("la racine doit être un objet".to_owned())
    })?;
    let version = object
        .get("schema_version")
        .and_then(|value| value.as_u64())
        .unwrap_or(0) as u32;
    if version > CURRENT_SCHEMA_VERSION {
        return Err(IslansiaError::InvalidConfig(format!(
            "schéma futur {version} refusé"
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
            return Err(IslansiaError::InvalidConfig(
                "thème hors bornes".to_owned(),
            ));
        }
        Ok(theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn sauvegarde_atomique_et_relecture() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("nested/config.json");
        let mut config = IslansiaConfig::default();
        config.island.opacity.active = 0.9;
        config.save_atomic(&path).unwrap();
        assert_eq!(IslansiaConfig::load(&path).unwrap(), config);
        assert!(!temporary_path(&path).exists());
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
