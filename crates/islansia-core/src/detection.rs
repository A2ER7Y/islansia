use crate::capability::{Capability, CapabilitySet, CapabilityState, CompositorKind, SupportLevel};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};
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
        Self::from_values_with_probe(
            values,
            bedrock,
            probe_wayland_info,
            probe_compositor_version,
        )
    }

    /// Version testable de `from_values` : la sonde Wayland est injectable.
    fn from_values_with_probe(
        values: &BTreeMap<String, Option<String>>,
        bedrock: bool,
        mut probe_wayland: impl FnMut() -> WaylandInfo,
        mut probe_version: impl FnMut(CompositorKind) -> Option<String>,
    ) -> Self {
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
        // implemented_unvalidated (passe 25) : les adaptateurs sont testés hors
        // cible native ; aucune validation native datée ne porte ces revendications.
        let support = match compositor {
            CompositorKind::Hyprland | CompositorKind::KdePlasma => {
                SupportLevel::ImplementedUnvalidated
            }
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

        let wayland_info = probe_wayland();
        apply_protocol_evidence(&mut capabilities, &mut evidence, &wayland_info);

        let compositor_version = probe_version(compositor);
        if let Some(version) = compositor_version {
            evidence.insert("compositor_version".to_owned(), version);
        }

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
                "Les versions, GPU, sorties, IPC et pages natives restent partiellement à sonder."
                    .to_owned(),
                "Unknown ne signifie ni disponible ni absent.".to_owned(),
                "Ce rapport ne certifie aucune cible de release.".to_owned(),
            ],
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WaylandInfo {
    pub protocols: BTreeMap<String, u32>,
    pub outputs: Vec<WaylandOutput>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaylandOutput {
    pub name: String,
    pub description: Option<String>,
    pub logical_x: Option<i32>,
    pub logical_y: Option<i32>,
    pub logical_width: Option<u32>,
    pub logical_height: Option<u32>,
}

/// Exécute `wayland-info` ou `weston-info` et parse la sortie.
/// Si aucun outil n’est disponible, retourne une structure vide : les capacités restent Unknown.
pub fn probe_wayland_info() -> WaylandInfo {
    if let Some(output) = run_wayland_info("wayland-info") {
        return parse_wayland_info(&output);
    }
    if let Some(output) = run_wayland_info("weston-info") {
        return parse_wayland_info(&output);
    }
    WaylandInfo::default()
}

fn run_wayland_info(command: &str) -> Option<String> {
    let output = Command::new(command).stdin(Stdio::null()).output().ok()?;
    if output.status.success() {
        String::from_utf8(output.stdout).ok()
    } else {
        None
    }
}

/// Parse la sortie de wayland-info/weston-info.
/// Reconnait les lignes d’interface, les blocs xdg_output_v1 et les capacités seat.
pub fn parse_wayland_info(output: &str) -> WaylandInfo {
    let mut info = WaylandInfo::default();
    let mut current_output: Option<WaylandOutput> = None;

    for line in output.lines() {
        let trimmed = line.trim_start();
        if let Some(protocol) = parse_interface_line(trimmed) {
            info.protocols.insert(protocol.name, protocol.version);
            continue;
        }

        if trimmed.starts_with("xdg_output_v1") {
            if let Some(out) = current_output.take() {
                info.outputs.push(out);
            }
            current_output = Some(WaylandOutput {
                name: String::new(),
                description: None,
                logical_x: None,
                logical_y: None,
                logical_width: None,
                logical_height: None,
            });
            continue;
        }

        if let Some(out) = current_output.as_mut() {
            if let Some((key, value)) = trimmed.split_once(':') {
                let key = key.trim();
                let value = value.trim();
                match key {
                    "name" => out.name = unquote(value),
                    "description" => out.description = Some(unquote(value)),
                    "logical_x" => out.logical_x = parse_number(value).map(|v| v as i32),
                    "logical_y" => out.logical_y = parse_number(value).map(|v| v as i32),
                    "logical_width" => out.logical_width = parse_number(value),
                    "logical_height" => out.logical_height = parse_number(value),
                    _ => {}
                }
            }
        }
    }

    if let Some(out) = current_output.take() {
        info.outputs.push(out);
    }

    info
}

struct ProtocolLine {
    name: String,
    version: u32,
}

fn parse_interface_line(line: &str) -> Option<ProtocolLine> {
    if !line.starts_with("interface: '") {
        return None;
    }
    let rest = &line["interface: '".len()..];
    let name_end = rest.find('\'')?;
    let name = rest[..name_end].to_owned();
    let after_name = &rest[name_end..];
    let version_part = after_name
        .split(',')
        .find(|part| part.contains("version:"))?;
    let version = version_part.split(':').nth(1)?.trim().parse().ok()?;
    Some(ProtocolLine { name, version })
}

fn unquote(value: &str) -> String {
    value.trim_matches('\'').to_owned()
}

fn parse_number(value: &str) -> Option<u32> {
    value
        .split(',')
        .next()
        .and_then(|part| part.trim().parse().ok())
}

fn apply_protocol_evidence(
    capabilities: &mut CapabilitySet,
    evidence: &mut BTreeMap<String, String>,
    info: &WaylandInfo,
) {
    let mut found: Vec<String> = Vec::new();

    for (protocol, version) in &info.protocols {
        found.push(format!("{}:v{}", protocol, version));
        match protocol.as_str() {
            "zwlr_layer_shell_v1" => {
                capabilities.set(Capability::LayerShell, CapabilityState::Available)
            }
            "ext_session_lock_manager_v1" => {
                capabilities.set(Capability::SessionLock, CapabilityState::Available)
            }
            "ext_data_control_manager_v1" => {
                capabilities.set(Capability::DataControl, CapabilityState::Available)
            }
            "ext_image_copy_capture_manager_v1" | "ext_image_copy_capture" => {
                capabilities.set(Capability::Thumbnails, CapabilityState::Available)
            }
            "zwp_linux_dmabuf_v1" => {
                // Présence requise mais pas suffisante pour déclarer une capacité métier.
            }
            "org_kde_plasma_shell" => {
                if capabilities.compositor == CompositorKind::KdePlasma {
                    capabilities.set(Capability::NativeSettings, CapabilityState::Available);
                }
            }
            "ext_workspace_manager_v1" | "ext_workspace" => {
                capabilities.set(Capability::ExtWorkspace, CapabilityState::Available)
            }
            "zxdg_output_manager_v1" | "kde_output_management_v2" => {
                capabilities.set(Capability::OutputManagement, CapabilityState::Available)
            }
            "org_kde_plasma_virtual_desktop_management" => {
                capabilities.set(Capability::Workspaces, CapabilityState::Available)
            }
            "zwlr_foreign_toplevel_manager_v1" => {
                capabilities.set(Capability::Borders, CapabilityState::Available)
            }
            _ => {}
        }
    }

    if !info.outputs.is_empty() {
        let summary: Vec<String> = info
            .outputs
            .iter()
            .map(|o| {
                let mut parts = vec![o.name.clone()];
                if let (Some(w), Some(h)) = (o.logical_width, o.logical_height) {
                    parts.push(format!("{}x{}", w, h));
                }
                parts.join("=")
            })
            .collect();
        evidence.insert("wayland_outputs".to_owned(), summary.join(", "));
    }

    if !found.is_empty() {
        evidence.insert("wayland_protocols".to_owned(), found.join(", "));
    }
}

/// Interroge le compositeur pour sa version quand une commande locale et sûre existe.
fn probe_compositor_version(compositor: CompositorKind) -> Option<String> {
    match compositor {
        CompositorKind::Hyprland => run_simple_command("hyprctl", &["version"]),
        CompositorKind::KdePlasma => run_simple_command("kwin_wayland", &["--version"])
            .or_else(|| run_simple_command("kde-shell", &["--version"])),
        _ => None,
    }
}

fn run_simple_command(command: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(command)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.lines().next().unwrap_or(trimmed).to_owned())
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
        let report =
            DetectionReport::from_values_with_probe(&values, false, WaylandInfo::default, |_| None);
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

    #[test]
    fn wayland_info_layer_shell_declare_disponible() {
        let output = "interface: 'zwlr_layer_shell_v1',\tversion:  5, name: 64";
        let info = parse_wayland_info(output);
        assert_eq!(info.protocols.get("zwlr_layer_shell_v1"), Some(&5));

        let mut capabilities =
            CapabilitySet::unknown(CompositorKind::Unknown, SupportLevel::Unknown);
        let mut evidence = BTreeMap::new();
        apply_protocol_evidence(&mut capabilities, &mut evidence, &info);
        assert_eq!(
            capabilities.state(Capability::LayerShell),
            CapabilityState::Available
        );
    }

    #[test]
    fn wayland_info_protocole_inconnu_reste_inconnu() {
        let output = "interface: 'wl_compositor',\tversion:  6, name: 1";
        let info = parse_wayland_info(output);
        assert!(info.protocols.contains_key("wl_compositor"));

        let mut capabilities =
            CapabilitySet::unknown(CompositorKind::Unknown, SupportLevel::Unknown);
        let mut evidence = BTreeMap::new();
        apply_protocol_evidence(&mut capabilities, &mut evidence, &info);
        assert_eq!(
            capabilities.state(Capability::LayerShell),
            CapabilityState::Unknown
        );
    }

    #[test]
    fn wayland_info_absent_tout_reste_inconnu() {
        let info = WaylandInfo::default();
        let mut capabilities =
            CapabilitySet::unknown(CompositorKind::KdePlasma, SupportLevel::Specified);
        let mut evidence = BTreeMap::new();
        apply_protocol_evidence(&mut capabilities, &mut evidence, &info);
        for cap in [
            Capability::LayerShell,
            Capability::SessionLock,
            Capability::DataControl,
            Capability::Thumbnails,
        ] {
            assert_eq!(capabilities.state(cap), CapabilityState::Unknown);
        }
        assert!(evidence.get("wayland_protocols").is_none());
    }

    #[test]
    fn wayland_info_parse_outputs_et_protocoles() {
        let output = concat!(
            "interface: 'zxdg_output_manager_v1',\tversion:  3, name: 33\n",
            "\txdg_output_v1\n",
            "\t\toutput: 67\n",
            "\t\tname: 'DP-3'\n",
            "\t\tdescription: 'ASUS'\n",
            "\t\tlogical_x: 0, logical_y: 0\n",
            "\t\tlogical_width: 2560, logical_height: 1440\n",
        );
        let info = parse_wayland_info(output);
        assert_eq!(info.outputs.len(), 1);
        let out = &info.outputs[0];
        assert_eq!(out.name, "DP-3");
        assert_eq!(out.description.as_deref(), Some("ASUS"));
        assert_eq!(out.logical_x, Some(0));
        assert_eq!(out.logical_width, Some(2560));
    }

    #[test]
    fn wayland_info_kde_native_settings_disponible() {
        let output = "interface: 'org_kde_plasma_shell',\tversion:  8, name: 22";
        let info = parse_wayland_info(output);
        let mut capabilities =
            CapabilitySet::unknown(CompositorKind::KdePlasma, SupportLevel::Specified);
        let mut evidence = BTreeMap::new();
        apply_protocol_evidence(&mut capabilities, &mut evidence, &info);
        assert_eq!(
            capabilities.state(Capability::NativeSettings),
            CapabilityState::Available
        );
    }

    #[test]
    fn wayland_info_kde_plasma_shell_sans_kde_reste_inconnu() {
        let output = "interface: 'org_kde_plasma_shell',\tversion:  8, name: 22";
        let info = parse_wayland_info(output);
        let mut capabilities =
            CapabilitySet::unknown(CompositorKind::Hyprland, SupportLevel::Specified);
        let mut evidence = BTreeMap::new();
        apply_protocol_evidence(&mut capabilities, &mut evidence, &info);
        assert_eq!(
            capabilities.state(Capability::NativeSettings),
            CapabilityState::Unknown
        );
    }

    #[test]
    fn foreign_toplevel_manager_declare_borders_disponible() {
        let output = "interface: 'zwlr_foreign_toplevel_manager_v1',\tversion:  3, name: 7";
        let info = parse_wayland_info(output);
        let mut capabilities =
            CapabilitySet::unknown(CompositorKind::Hyprland, SupportLevel::Specified);
        let mut evidence = BTreeMap::new();
        apply_protocol_evidence(&mut capabilities, &mut evidence, &info);
        assert_eq!(
            capabilities.state(Capability::Borders),
            CapabilityState::Available
        );
    }

    #[test]
    fn parse_interface_accepte_variants_ext_workspace() {
        for (line, name) in [
            (
                "interface: 'ext_workspace_manager_v1',\tversion:  1, name: 1",
                "ext_workspace_manager_v1",
            ),
            (
                "interface: 'ext_workspace',\tversion:  1, name: 1",
                "ext_workspace",
            ),
            (
                "interface: 'ext_image_copy_capture_manager_v1',\tversion:  1, name: 1",
                "ext_image_copy_capture_manager_v1",
            ),
        ] {
            let info = parse_wayland_info(line);
            assert!(info.protocols.contains_key(name), "missing {}", name);
        }
    }
}
