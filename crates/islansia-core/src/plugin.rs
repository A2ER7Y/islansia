use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const PLUGIN_API: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    pub plugin_api: u32,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub themes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginAvailability {
    Enabled,
    Disabled,
    ReadyToEnable,
    IncompatibleApi,
}

#[derive(Debug, Clone)]
pub struct InstalledPlugin {
    pub manifest: PluginManifest,
    /// Installé ≠ activé : toujours faux à l’installation.
    pub enabled: bool,
    pub approved_fingerprint: Option<String>,
}

impl InstalledPlugin {
    pub fn new(manifest: PluginManifest) -> Self {
        Self {
            manifest,
            enabled: false,
            approved_fingerprint: None,
        }
    }

    pub fn availability(&self) -> PluginAvailability {
        if self.manifest.plugin_api != PLUGIN_API {
            PluginAvailability::IncompatibleApi
        } else if self.enabled {
            PluginAvailability::Enabled
        } else if self.approved_fingerprint.is_some() {
            PluginAvailability::ReadyToEnable
        } else {
            PluginAvailability::Disabled
        }
    }

    pub fn enable(&mut self, approved_fingerprint: String) -> Result<()> {
        if self.manifest.plugin_api != PLUGIN_API {
            return Err(IslansiaError::Unsupported {
                compositor: "pleamar",
                capability: format!("plugin_api_{}", self.manifest.plugin_api),
            });
        }
        if approved_fingerprint.is_empty() {
            return Err(IslansiaError::Conflict(
                "approbation explicite requise".to_owned(),
            ));
        }
        self.approved_fingerprint = Some(approved_fingerprint);
        self.enabled = true;
        Ok(())
    }

    pub fn disable(&mut self) {
        self.enabled = false;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModManifest {
    pub name: String,
    pub core_api: u32,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
    #[serde(default)]
    pub extension_points: Vec<String>,
}

/// Tri topologique déterministe. Les mods restent des manifests à composer sur
/// une copie ; aucun patch n’est appliqué ici.
pub fn order_mods(mods: &[ModManifest]) -> Result<Vec<String>> {
    let by_name = mods
        .iter()
        .map(|manifest| (manifest.name.clone(), manifest))
        .collect::<BTreeMap<_, _>>();
    if by_name.len() != mods.len() {
        return Err(IslansiaError::Conflict("mods homonymes".to_owned()));
    }
    for manifest in mods {
        if manifest.core_api != 1 {
            return Err(IslansiaError::Unsupported {
                compositor: "islansia",
                capability: format!("core_api_{}", manifest.core_api),
            });
        }
        for dependency in &manifest.dependencies {
            if !by_name.contains_key(dependency) {
                return Err(IslansiaError::InvalidState(format!(
                    "dépendance absente: {dependency}"
                )));
            }
        }
        for conflict in &manifest.conflicts {
            if by_name.contains_key(conflict) {
                return Err(IslansiaError::Conflict(format!(
                    "mods incompatibles: {} / {conflict}",
                    manifest.name
                )));
            }
        }
    }
    let mut remaining = by_name.keys().cloned().collect::<BTreeSet<_>>();
    let mut ordered = Vec::new();
    while !remaining.is_empty() {
        let next = remaining
            .iter()
            .find(|name| {
                by_name[*name]
                    .dependencies
                    .iter()
                    .all(|dependency| ordered.contains(dependency))
            })
            .cloned();
        match next {
            Some(name) => {
                remaining.remove(&name);
                ordered.push(name);
            }
            None => {
                return Err(IslansiaError::InvalidState(
                    "cycle de dépendances des mods".to_owned(),
                ));
            }
        }
    }
    Ok(ordered)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin(api: u32) -> PluginManifest {
        PluginManifest {
            name: "clock".to_owned(),
            version: "1.0.0".to_owned(),
            plugin_api: api,
            permissions: vec!["clock".to_owned()],
            themes: Vec::new(),
        }
    }

    #[test]
    fn installe_desactive_et_api_verifiee() {
        let mut installed = InstalledPlugin::new(plugin(1));
        assert!(!installed.enabled);
        assert_eq!(installed.availability(), PluginAvailability::Disabled);
        assert!(installed.enable(String::new()).is_err());
        installed.enable("fingerprint-approuve".to_owned()).unwrap();
        assert!(installed.enabled);
        assert_eq!(installed.availability(), PluginAvailability::Enabled);
        let incompatible = InstalledPlugin::new(plugin(99));
        assert_eq!(
            incompatible.availability(),
            PluginAvailability::IncompatibleApi
        );
    }

    #[test]
    fn mods_tri_deterministe_conflits_et_cycles() {
        let a = ModManifest {
            name: "a".to_owned(),
            core_api: 1,
            dependencies: vec!["b".to_owned()],
            conflicts: Vec::new(),
            extension_points: Vec::new(),
        };
        let b = ModManifest {
            name: "b".to_owned(),
            core_api: 1,
            dependencies: Vec::new(),
            conflicts: Vec::new(),
            extension_points: Vec::new(),
        };
        assert_eq!(order_mods(&[a.clone(), b.clone()]).unwrap(), vec!["b", "a"]);
        let mut conflict = b.clone();
        conflict.conflicts.push("a".to_owned());
        assert!(order_mods(&[a.clone(), conflict]).is_err());
        let mut cycle_b = b;
        cycle_b.dependencies.push("a".to_owned());
        assert!(order_mods(&[a, cycle_b]).is_err());
    }
}
