//! Adaptateur expérimental pour pleamar-wm.
//!
//! Aucun protocole natif n’est sondé ici : l’adaptateur se contente de refuser
//! explicitement les mutations, en préservant la capacité `Workspaces` à
//! `Unknown` jusqu’à ce qu’une sonde réelle soit implémentée.

use crate::adapter::{CompositorAdapter, CompositorSnapshot, SuspensionToken, Workspace};
use crate::capability::{CapabilitySet, CompositorKind, SupportLevel};
use crate::{IslansiaError, Result};

/// Adaptateur pleamar-wm : toutes les capacités restent non sondées.
#[derive(Debug, Clone)]
pub struct PleamarWmAdapter {
    capabilities: CapabilitySet,
}

impl PleamarWmAdapter {
    pub fn new() -> Self {
        let capabilities =
            CapabilitySet::unknown(CompositorKind::PleamarWm, SupportLevel::Experimental);
        Self { capabilities }
    }

    fn unsupported(&self, capability: &str) -> IslansiaError {
        IslansiaError::Unsupported {
            compositor: self.kind().as_str(),
            capability: capability.to_owned(),
        }
    }
}

impl Default for PleamarWmAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl CompositorAdapter for PleamarWmAdapter {
    fn kind(&self) -> CompositorKind {
        CompositorKind::PleamarWm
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
    fn workspaces_reste_unknown() {
        let adapter = PleamarWmAdapter::new();
        assert_eq!(
            adapter.capabilities().state(Capability::Workspaces),
            crate::capability::CapabilityState::Unknown
        );
    }

    #[test]
    fn toute_mutation_refusee() {
        let mut adapter = PleamarWmAdapter::new();
        assert!(matches!(
            adapter.focus_workspace("1"),
            Err(IslansiaError::Unsupported { .. })
        ));
        assert!(matches!(
            adapter.suspend_native_surfaces(),
            Err(IslansiaError::Unsupported { .. })
        ));
        assert!(matches!(
            adapter.snapshot(),
            Err(IslansiaError::Unsupported { .. })
        ));
    }
}
