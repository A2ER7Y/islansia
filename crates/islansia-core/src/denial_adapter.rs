//! Adaptateur pour Denial WM.
//!
//! Au commit épinglé, Denial ne publie pas `layer_shell`. L’adaptateur reste
//! conservateur : chaque mutation est refusée explicitement. Il fournit les
//! sondes qu’une version future pourrait dévoiler sans inventer de capacités.

use crate::adapter::{CompositorAdapter, CompositorSnapshot, SuspensionToken, Workspace};
use crate::capability::{Capability, CapabilitySet, CapabilityState, CompositorKind, SupportLevel};
use crate::{IslansiaError, Result};

/// Adaptateur Denial : layer_shell explicitement indisponible, tout le reste inconnu.
#[derive(Debug, Clone)]
pub struct DenialAdapter {
    capabilities: CapabilitySet,
}

impl DenialAdapter {
    pub fn new() -> Self {
        let mut capabilities =
            CapabilitySet::unknown(CompositorKind::Denial, SupportLevel::ExperimentalDegraded);
        capabilities.set(Capability::LayerShell, CapabilityState::Unavailable);
        Self { capabilities }
    }

    fn unsupported(&self, capability: &str) -> IslansiaError {
        IslansiaError::Unsupported {
            compositor: self.kind().as_str(),
            capability: capability.to_owned(),
        }
    }
}

impl Default for DenialAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl CompositorAdapter for DenialAdapter {
    fn kind(&self) -> CompositorKind {
        CompositorKind::Denial
    }

    fn capabilities(&self) -> &CapabilitySet {
        &self.capabilities
    }

    fn snapshot(&self) -> Result<CompositorSnapshot> {
        Err(self.unsupported("snapshot"))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::Capability;

    #[test]
    fn layershell_est_indisponible() {
        let adapter = DenialAdapter::new();
        assert_eq!(
            adapter.capabilities().state(Capability::LayerShell),
            CapabilityState::Unavailable
        );
    }

    #[test]
    fn focus_workspace_refuse() {
        let mut adapter = DenialAdapter::new();
        assert!(matches!(
            adapter.focus_workspace("1"),
            Err(IslansiaError::Unsupported { .. })
        ));
    }

    #[test]
    fn suspend_refuse() {
        let mut adapter = DenialAdapter::new();
        assert!(matches!(
            adapter.suspend_native_surfaces(),
            Err(IslansiaError::Unsupported { .. })
        ));
    }
}
