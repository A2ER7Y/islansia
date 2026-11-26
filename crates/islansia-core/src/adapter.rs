use crate::capability::{Capability, CapabilitySet, CapabilityState, CompositorKind, SupportLevel};
use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub output: Option<String>,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeSurfaceState {
    pub id: String,
    pub output: Option<String>,
    pub visible: bool,
    pub autohide: Option<bool>,
    pub geometry: Option<[i32; 4]>,
    /// Configuration opaque conservée pour restauration, jamais journalisée.
    pub configuration: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompositorSnapshot {
    pub compositor: CompositorKind,
    pub version: Option<String>,
    pub workspaces: Vec<Workspace>,
    pub native_surfaces: Vec<NativeSurfaceState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuspensionToken {
    pub snapshot: CompositorSnapshot,
}

/// Contrat unique. Les écritures natives appartiennent aux implémentations,
/// jamais à l’UI ni aux scripts de thème.
pub trait CompositorAdapter {
    fn kind(&self) -> CompositorKind;
    fn capabilities(&self) -> &CapabilitySet;
    fn snapshot(&self) -> Result<CompositorSnapshot>;
    fn suspend_native_surfaces(&mut self) -> Result<SuspensionToken>;
    fn restore_native_surfaces(&mut self, token: &SuspensionToken) -> Result<()>;
    fn workspaces(&self) -> Result<Vec<Workspace>>;
    fn focus_workspace(&mut self, id: &str) -> Result<()>;
}

/// Adaptateur natif conservateur : tant que la sonde/IPC de la version épinglée
/// n’est pas implémentée, chaque mutation est refusée explicitement.
#[derive(Debug, Clone)]
pub struct UnavailableAdapter {
    capabilities: CapabilitySet,
}

impl UnavailableAdapter {
    pub fn new(kind: CompositorKind) -> Self {
        let support = match kind {
            CompositorKind::Hyprland | CompositorKind::KdePlasma => {
                SupportLevel::ImplementedUnvalidated
            }
            CompositorKind::Denial => SupportLevel::ExperimentalDegraded,
            CompositorKind::PleamarWm => SupportLevel::Experimental,
            CompositorKind::Unknown => SupportLevel::Unknown,
        };
        let mut capabilities = CapabilitySet::unknown(kind, support);
        if kind == CompositorKind::Denial {
            capabilities.set(Capability::LayerShell, CapabilityState::Unavailable);
        }
        Self { capabilities }
    }

    fn unsupported(&self, capability: &str) -> IslansiaError {
        IslansiaError::Unsupported {
            compositor: self.kind().as_str(),
            capability: capability.to_owned(),
        }
    }
}

impl CompositorAdapter for UnavailableAdapter {
    fn kind(&self) -> CompositorKind {
        self.capabilities.compositor
    }

    fn capabilities(&self) -> &CapabilitySet {
        &self.capabilities
    }

    fn snapshot(&self) -> Result<CompositorSnapshot> {
        Err(self.unsupported("snapshot_native_non_sonde"))
    }

    fn suspend_native_surfaces(&mut self) -> Result<SuspensionToken> {
        Err(self.unsupported("config_suspend_restore"))
    }

    fn restore_native_surfaces(&mut self, _token: &SuspensionToken) -> Result<()> {
        Err(self.unsupported("config_suspend_restore"))
    }

    fn workspaces(&self) -> Result<Vec<Workspace>> {
        Err(self.unsupported("workspaces"))
    }

    fn focus_workspace(&mut self, _id: &str) -> Result<()> {
        Err(self.unsupported("workspaces"))
    }
}

/// Mock explicite pour les tests de contrat, jamais utilisé par la détection.
#[derive(Debug, Clone)]
pub struct MockAdapter {
    capabilities: CapabilitySet,
    snapshot: CompositorSnapshot,
    suspended: bool,
}

impl MockAdapter {
    pub fn new(kind: CompositorKind, snapshot: CompositorSnapshot) -> Self {
        let support = match kind {
            CompositorKind::Denial => SupportLevel::ExperimentalDegraded,
            CompositorKind::PleamarWm => SupportLevel::Experimental,
            CompositorKind::Unknown => SupportLevel::Unknown,
            _ => SupportLevel::ImplementedUnvalidated,
        };
        let mut capabilities = CapabilitySet::unknown(kind, support);
        for capability in [Capability::Workspaces, Capability::ConfigSuspendRestore] {
            capabilities.set(capability, CapabilityState::Available);
        }
        Self {
            capabilities,
            snapshot,
            suspended: false,
        }
    }
}

impl CompositorAdapter for MockAdapter {
    fn kind(&self) -> CompositorKind {
        self.capabilities.compositor
    }

    fn capabilities(&self) -> &CapabilitySet {
        &self.capabilities
    }

    fn snapshot(&self) -> Result<CompositorSnapshot> {
        Ok(self.snapshot.clone())
    }

    fn suspend_native_surfaces(&mut self) -> Result<SuspensionToken> {
        self.capabilities
            .require(Capability::ConfigSuspendRestore)?;
        if self.suspended {
            return Err(IslansiaError::InvalidState(
                "surfaces déjà suspendues".to_owned(),
            ));
        }
        let token = SuspensionToken {
            snapshot: self.snapshot.clone(),
        };
        for surface in &mut self.snapshot.native_surfaces {
            surface.visible = false;
        }
        self.suspended = true;
        Ok(token)
    }

    fn restore_native_surfaces(&mut self, token: &SuspensionToken) -> Result<()> {
        if token.snapshot.compositor != self.kind() {
            return Err(IslansiaError::Conflict(
                "jeton de restauration d’un autre compositeur".to_owned(),
            ));
        }
        self.snapshot = token.snapshot.clone();
        self.suspended = false;
        Ok(())
    }

    fn workspaces(&self) -> Result<Vec<Workspace>> {
        self.capabilities.require(Capability::Workspaces)?;
        Ok(self.snapshot.workspaces.clone())
    }

    fn focus_workspace(&mut self, id: &str) -> Result<()> {
        self.capabilities.require(Capability::Workspaces)?;
        if !self
            .snapshot
            .workspaces
            .iter()
            .any(|workspace| workspace.id == id)
        {
            return Err(IslansiaError::InvalidState(
                "workspace absent de la source native".to_owned(),
            ));
        }
        for workspace in &mut self.snapshot.workspaces {
            workspace.active = workspace.id == id;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(kind: CompositorKind) -> CompositorSnapshot {
        CompositorSnapshot {
            compositor: kind,
            version: Some("mock".to_owned()),
            workspaces: vec![Workspace {
                id: "1".to_owned(),
                name: "un".to_owned(),
                output: Some("DP-1".to_owned()),
                active: true,
            }],
            native_surfaces: vec![NativeSurfaceState {
                id: "panel-principal".to_owned(),
                output: Some("DP-1".to_owned()),
                visible: false,
                autohide: Some(true),
                geometry: Some([3, 0, 1913, 44]),
                configuration: serde_json::json!({"offset": 3, "length": 1913}),
            }],
        }
    }

    #[test]
    fn contrat_identique_pour_les_quatre_cibles() {
        for kind in [
            CompositorKind::Hyprland,
            CompositorKind::KdePlasma,
            CompositorKind::Denial,
            CompositorKind::PleamarWm,
        ] {
            let original = snapshot(kind);
            let mut adapter = MockAdapter::new(kind, original.clone());
            let token = adapter.suspend_native_surfaces().unwrap();
            assert!(adapter
                .snapshot()
                .unwrap()
                .native_surfaces
                .iter()
                .all(|surface| !surface.visible));
            adapter.restore_native_surfaces(&token).unwrap();
            assert_eq!(adapter.snapshot().unwrap(), original);
            adapter.focus_workspace("1").unwrap();
        }
    }

    #[test]
    fn adaptateur_reel_non_sonde_refuse_la_mutation() {
        let mut adapter = UnavailableAdapter::new(CompositorKind::KdePlasma);
        assert!(matches!(
            adapter.suspend_native_surfaces(),
            Err(IslansiaError::Unsupported { .. })
        ));
    }

    #[test]
    fn restauration_exacte_autohide_et_geometrie() {
        let kind = CompositorKind::KdePlasma;
        let original = snapshot(kind);
        let mut adapter = MockAdapter::new(kind, original);
        let token = adapter.suspend_native_surfaces().unwrap();
        adapter.restore_native_surfaces(&token).unwrap();
        let restored = &adapter.snapshot().unwrap().native_surfaces[0];
        assert_eq!(restored.autohide, Some(true));
        assert_eq!(restored.geometry, Some([3, 0, 1913, 44]));
        assert!(!restored.visible);
    }
}
