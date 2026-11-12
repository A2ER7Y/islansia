//! Fabrique d’adaptateurs natifs. Le choix se base sur le rapport de détection ;
//! les sondes coûteuses (IPC, D-Bus) sont différées aux appels `snapshot`/`workspaces`.

use crate::adapter::{CompositorAdapter, UnavailableAdapter};
use crate::capability::CompositorKind;
use crate::denial_adapter::DenialAdapter;
use crate::detection::DetectionReport;
use crate::hyprland_adapter::HyprlandAdapter;
use crate::kwin::KwinAdapter;
use crate::pleamar_wm_adapter::PleamarWmAdapter;

/// Construit l’adaptateur natif approprié pour la session détectée.
///
/// - Hyprland : résolution officielle via `HYPRLAND_INSTANCE_SIGNATURE`.
/// - KDE Plasma : prêt à sonder via D-Bus (`gdbus`) si disponible.
/// - Denial : layer_shell explicitement indisponible, mutations refusées.
/// - pleamar-wm : expérimental, aucune capacité supposée.
/// - Autre : adaptateur conservateur qui refuse explicitement chaque mutation.
pub fn from_detection(report: &DetectionReport) -> Box<dyn CompositorAdapter> {
    match report.compositor {
        CompositorKind::Hyprland => {
            if let Ok(adapter) = HyprlandAdapter::from_env() {
                return Box::new(adapter);
            }
            Box::new(UnavailableAdapter::new(CompositorKind::Hyprland))
        }
        CompositorKind::KdePlasma => Box::new(KwinAdapter::new()),
        CompositorKind::Denial => Box::new(DenialAdapter::new()),
        CompositorKind::PleamarWm => Box::new(PleamarWmAdapter::new()),
        kind => Box::new(UnavailableAdapter::new(kind)),
    }
}

/// Version déterministe pour les tests : force un `HyprlandAdapter` si les sockets
/// sont valides, sinon retombe sur le comportement standard.
pub fn from_detection_or_hyprland(
    report: &DetectionReport,
    hyprland: Option<HyprlandAdapter>,
) -> Box<dyn CompositorAdapter> {
    if report.compositor == CompositorKind::Hyprland {
        if let Some(adapter) = hyprland {
            return Box::new(adapter);
        }
    }
    from_detection(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::{CapabilitySet, CapabilityState, SupportLevel};
    use crate::hyprland::HyprlandSockets;
    use std::collections::BTreeMap;

    fn report(kind: CompositorKind) -> DetectionReport {
        DetectionReport {
            format: 1,
            detected_at_unix: 0,
            compositor: kind,
            session_type: None,
            bedrock: false,
            capabilities: CapabilitySet::unknown(kind, SupportLevel::Specified),
            evidence: BTreeMap::new(),
            limitations: Vec::new(),
        }
    }

    #[test]
    fn hyprland_inconnu_retourne_unavailable_adapter() {
        let report = report(CompositorKind::Unknown);
        let adapter = from_detection(&report);
        assert_eq!(adapter.kind(), CompositorKind::Unknown);
    }

    #[test]
    fn kde_plasma_retourne_kwin_adapter() {
        let report = report(CompositorKind::KdePlasma);
        let adapter = from_detection(&report);
        assert_eq!(adapter.kind(), CompositorKind::KdePlasma);
    }

    #[test]
    fn denial_retourne_denial_adapter() {
        let report = report(CompositorKind::Denial);
        let adapter = from_detection(&report);
        assert_eq!(adapter.kind(), CompositorKind::Denial);
    }

    #[test]
    fn pleamar_wm_retourne_pleamar_wm_adapter() {
        let report = report(CompositorKind::PleamarWm);
        let adapter = from_detection(&report);
        assert_eq!(adapter.kind(), CompositorKind::PleamarWm);
    }

    #[test]
    fn hyprland_avec_sockets_injectes_retourne_adapter_actif() {
        let report = report(CompositorKind::Hyprland);
        let adapter = from_detection_or_hyprland(
            &report,
            Some(HyprlandAdapter::new(HyprlandSockets {
                command: std::path::PathBuf::from("/dev/null"),
                events: std::path::PathBuf::from("/dev/null"),
            })),
        );
        assert_eq!(adapter.kind(), CompositorKind::Hyprland);
        assert_eq!(adapter.capabilities().compositor, CompositorKind::Hyprland);
    }

    #[test]
    fn hyprland_sans_sockets_retombe_sur_unavailable() {
        let report = report(CompositorKind::Hyprland);
        let adapter = from_detection_or_hyprland(&report, None);
        // Le constructeur from_env échoue sans env, donc UnavailableAdapter.
        assert!(matches!(adapter.kind(), CompositorKind::Hyprland));
        assert_eq!(
            adapter
                .capabilities()
                .state(crate::capability::Capability::Workspaces),
            CapabilityState::Unknown
        );
    }
}
