use crate::capability::{Capability, CapabilitySet, CapabilityState, CompositorKind, SupportLevel};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectionReport {
    pub format: u32,
    pub detected_at_unix: u64,
    pub compositor: CompositorKind,
    pub session_type: Option<String>,
    pub bedrock: bool,
    pub capabilities: CapabilitySet,
    pub evidence: BTreeMap<String, String>,
    pub limitations: Vec<String>,
}

impl DetectionReport {
    pub fn detect() -> Self {
        let vars = [
            "XDG_SESSION_TYPE",
            "XDG_CURRENT_DESKTOP",
            "HYPRLAND_INSTANCE_SIGNATURE",
            "WAYLAND_DISPLAY",
            "BEDROCK_STRATA",
        ];
        let values = vars
            .iter()
            .map(|name| ((*name).to_owned(), std::env::var(name).ok()))
            .collect::<BTreeMap<_, _>>();
        let bedrock = Path::new("/bedrock/etc/os-release").exists()
            || values
                .get("BEDROCK_STRATA")
                .and_then(|v| v.as_ref())
                .is_some();
        Self::from_values(&values, bedrock)
    }

    /// Sonde pure et testable. Les valeurs d’environnement ne sont pas recopiées
    /// dans le rapport : seules leur présence et des identifiants non sensibles le sont.
    pub fn from_values(values: &BTreeMap<String, Option<String>>, bedrock: bool) -> Self {
        let desktop = values
            .get("XDG_CURRENT_DESKTOP")
            .and_then(|value| value.as_deref())
            .unwrap_or("")
            .to_ascii_lowercase();
        let compositor = if values
            .get("HYPRLAND_INSTANCE_SIGNATURE")
            .and_then(|value| value.as_ref())
            .is_some()
        {
            CompositorKind::Hyprland
        } else if desktop.contains("kde") || desktop.contains("plasma") {
            CompositorKind::KdePlasma
        } else if desktop.contains("denial") {
            CompositorKind::Denial
        } else if desktop.contains("pleamar") {
            CompositorKind::PleamarWm
        } else {
            CompositorKind::Unknown
        };
        let support = match compositor {
            CompositorKind::Hyprland | CompositorKind::KdePlasma => SupportLevel::Specified,
            CompositorKind::Denial => SupportLevel::ExperimentalDegraded,
            CompositorKind::PleamarWm => SupportLevel::Experimental,
            CompositorKind::Unknown => SupportLevel::Unknown,
        };
        let mut capabilities = CapabilitySet::unknown(compositor, support);
        if compositor == CompositorKind::Denial {
            capabilities.set(Capability::LayerShell, CapabilityState::Unavailable);
        }
        if values
            .get("WAYLAND_DISPLAY")
            .and_then(|value| value.as_ref())
            .is_none()
        {
            capabilities.set(Capability::LayerShell, CapabilityState::Unavailable);
            capabilities.set(Capability::SessionLock, CapabilityState::Unavailable);
        }
        let mut evidence = BTreeMap::new();
        evidence.insert(
            "hyprland_instance".to_owned(),
            if compositor == CompositorKind::Hyprland {
                "present".to_owned()
            } else {
                "absent".to_owned()
            },
        );
        evidence.insert(
            "wayland_display".to_owned(),
            if values
                .get("WAYLAND_DISPLAY")
                .and_then(|value| value.as_ref())
                .is_some()
            {
                "present".to_owned()
            } else {
                "absent".to_owned()
            },
        );
        evidence.insert("desktop_match".to_owned(), compositor.as_str().to_owned());
        Self {
            format: 1,
            detected_at_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            compositor,
            session_type: values
                .get("XDG_SESSION_TYPE")
                .and_then(|value| value.clone()),
            bedrock,
            capabilities,
            evidence,
            limitations: vec![
                "Les protocoles Wayland, versions, GPU, sorties, IPC et pages natives restent à sonder.".to_owned(),
                "Unknown ne signifie ni disponible ni absent.".to_owned(),
                "Ce rapport ne certifie aucune cible de release.".to_owned(),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_hyprland_ne_deduit_pas_les_protocoles() {
        let values = BTreeMap::from([
            (
                "HYPRLAND_INSTANCE_SIGNATURE".to_owned(),
                Some("test".to_owned()),
            ),
            ("WAYLAND_DISPLAY".to_owned(), Some("wayland-1".to_owned())),
        ]);
        let report = DetectionReport::from_values(&values, false);
        assert_eq!(report.compositor, CompositorKind::Hyprland);
        assert_eq!(
            report.capabilities.state(Capability::LayerShell),
            CapabilityState::Unknown
        );
        assert!(!report.capabilities.complete);
    }

    #[test]
    fn hors_wayland_lock_et_layer_sont_indisponibles() {
        let values = BTreeMap::from([("XDG_CURRENT_DESKTOP".to_owned(), Some("KDE".to_owned()))]);
        let report = DetectionReport::from_values(&values, false);
        assert_eq!(report.compositor, CompositorKind::KdePlasma);
        assert_eq!(
            report.capabilities.state(Capability::SessionLock),
            CapabilityState::Unavailable
        );
    }

    #[test]
    fn aucun_identifiant_d_instance_n_est_exporte() {
        let values = BTreeMap::from([(
            "HYPRLAND_INSTANCE_SIGNATURE".to_owned(),
            Some("identifiant-prive".to_owned()),
        )]);
        let report = DetectionReport::from_values(&values, false);
        let json = serde_json::to_string(&report).unwrap();
        assert!(!json.contains("identifiant-prive"));
    }
}
