use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompositorKind {
    Hyprland,
    KdePlasma,
    Denial,
    PleamarWm,
    Unknown,
}

impl CompositorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hyprland => "hyprland",
            Self::KdePlasma => "kde_plasma",
            Self::Denial => "denial",
            Self::PleamarWm => "pleamar_wm",
            Self::Unknown => "unknown",
        }
    }
}

/// Niveau de support revendiqué pour un compositeur.
///
/// [`SupportLevel::ImplementedUnvalidated`] est le plafond honnête tant que la
/// cible native n'a pas passé la validation (action 8, passe 25) : le code
/// existe et passe ses tests hors cible (mocks, sondes), mais aucune preuve
/// native datée ne porte la revendication. Monter au-dessus exige une preuve
/// exécutable datée (porte `scripts/validate_artifacts.py`, champ
/// `release_evidence`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportLevel {
    /// Spécifié dans l'architecture de référence. Valeur conservée pour la
    /// rétro-compatibilité de sérialisation ; à ne plus revendiquer sans
    /// preuve native (préférer [`SupportLevel::ImplementedUnvalidated`]).
    Specified,
    /// Implémenté et testé hors cible native (mocks, sondes), jamais validé
    /// sur la cible : plafond courant de toute la matrice de support.
    ImplementedUnvalidated,
    Experimental,
    ExperimentalDegraded,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Workspaces,
    Borders,
    BlurRules,
    DragToWorkspace,
    ConfigSuspendRestore,
    LayerShell,
    SessionLock,
    Thumbnails,
    DataControl,
    ExtWorkspace,
    OutputManagement,
    NativeSettings,
}

pub const ALL_CAPABILITIES: [Capability; 12] = [
    Capability::Workspaces,
    Capability::Borders,
    Capability::BlurRules,
    Capability::DragToWorkspace,
    Capability::ConfigSuspendRestore,
    Capability::LayerShell,
    Capability::SessionLock,
    Capability::Thumbnails,
    Capability::DataControl,
    Capability::ExtWorkspace,
    Capability::OutputManagement,
    Capability::NativeSettings,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityState {
    Available,
    Unavailable,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilitySet {
    pub compositor: CompositorKind,
    pub support: SupportLevel,
    pub entries: BTreeMap<Capability, CapabilityState>,
    /// Faux tant que les protocoles et services réels n’ont pas tous été sondés.
    pub complete: bool,
}

impl CapabilitySet {
    pub fn unknown(compositor: CompositorKind, support: SupportLevel) -> Self {
        let entries = ALL_CAPABILITIES
            .iter()
            .copied()
            .map(|capability| (capability, CapabilityState::Unknown))
            .collect();
        Self {
            compositor,
            support,
            entries,
            complete: false,
        }
    }

    pub fn set(&mut self, capability: Capability, state: CapabilityState) {
        self.entries.insert(capability, state);
    }

    pub fn state(&self, capability: Capability) -> CapabilityState {
        self.entries
            .get(&capability)
            .copied()
            .unwrap_or(CapabilityState::Unknown)
    }

    pub fn require(&self, capability: Capability) -> Result<()> {
        if self.state(capability) == CapabilityState::Available {
            return Ok(());
        }
        Err(IslansiaError::Unsupported {
            compositor: self.compositor.as_str(),
            capability: format!("{capability:?} ({:?})", self.state(capability)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_capacite_inconnue_n_est_jamais_un_succes() {
        let capabilities =
            CapabilitySet::unknown(CompositorKind::KdePlasma, SupportLevel::Specified);
        assert!(capabilities.require(Capability::LayerShell).is_err());
    }

    #[test]
    fn implemented_unvalidated_se_serialise_en_snake_case() {
        let serialise = serde_json::to_string(&SupportLevel::ImplementedUnvalidated).unwrap();
        assert_eq!(serialise, "\"implemented_unvalidated\"");
    }

    #[test]
    fn niveaux_historiques_toujours_deserialisables() {
        assert_eq!(
            serde_json::from_str::<SupportLevel>("\"specified\"").unwrap(),
            SupportLevel::Specified
        );
        assert_eq!(
            serde_json::from_str::<SupportLevel>("\"implemented_unvalidated\"").unwrap(),
            SupportLevel::ImplementedUnvalidated
        );
    }

    #[test]
    fn denial_epingle_n_annonce_pas_layer_shell() {
        let mut capabilities =
            CapabilitySet::unknown(CompositorKind::Denial, SupportLevel::ExperimentalDegraded);
        capabilities.set(Capability::LayerShell, CapabilityState::Unavailable);
        assert_eq!(
            capabilities.state(Capability::LayerShell),
            CapabilityState::Unavailable
        );
    }
}
