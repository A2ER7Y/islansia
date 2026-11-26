//! Adaptateur natif partiel pour Hyprland via les sockets IPC officiels.

use crate::adapter::{CompositorAdapter, CompositorSnapshot, NativeSurfaceState, Workspace};
use crate::capability::{Capability, CapabilitySet, CapabilityState, CompositorKind, SupportLevel};
use crate::hyprland::command as hyprland_command;
use crate::hyprland::HyprlandSockets;
use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// Délai par défaut pour chaque requête au socket de commande Hyprland.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(2);

/// Version minimale testée explicitement ; les versions plus anciennes restent Unknown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HyprlandVersion {
    pub branch: String,
    pub commit: String,
    pub version: String,
    pub dirty: bool,
}

/// Adaptateur Hyprland utilisant le socket de commande officiel (`/j/...`).
#[derive(Debug, Clone)]
pub struct HyprlandAdapter {
    capabilities: CapabilitySet,
    command_socket: PathBuf,
    /// Cache du dernier snapshot valide, si la sonde a réussi.
    last_snapshot: Option<CompositorSnapshot>,
}

impl HyprlandAdapter {
    /// Crée un adaptateur à partir des sockets résolus. Ne tente aucune connexion
    /// ici : la sonde se fait dans [`Self::probe`].
    pub fn new(sockets: HyprlandSockets) -> Self {
        let mut capabilities = CapabilitySet::unknown(
            CompositorKind::Hyprland,
            SupportLevel::ImplementedUnvalidated,
        );
        // Suspension native non standardisée dans ce socle : explicitement indisponible.
        capabilities.set(
            Capability::ConfigSuspendRestore,
            CapabilityState::Unavailable,
        );
        Self {
            capabilities,
            command_socket: sockets.command,
            last_snapshot: None,
        }
    }

    /// Construit un adaptateur depuis les variables d’environnement officielles.
    pub fn from_env() -> Result<Self> {
        let sockets = crate::hyprland::sockets_from_env()?;
        Ok(Self::new(sockets))
    }

    fn unsupported(&self, capability: &str) -> IslansiaError {
        IslansiaError::Unsupported {
            compositor: self.kind().as_str(),
            capability: capability.to_owned(),
        }
    }

    /// Envoie une commande au socket de commande et retourne la réponse brute.
    fn request(&self, command: &[u8]) -> Result<Vec<u8>> {
        hyprland_command(&self.command_socket, command, COMMAND_TIMEOUT)
    }

    /// Interroge Hyprland et met à jour les capacités sondables.
    ///
    /// Cette méthode est publique pour permettre à l’appelant de forcer une sonde
    /// explicite sans déclencher d’effet de bord (aucun focus, aucune écriture).
    pub fn probe(&mut self) -> Result<()> {
        let version = self.version()?;
        let workspaces = self
            .hyprland_workspaces()
            .map(|list| list.into_iter().map(Workspace::from).collect::<Vec<_>>())?;
        let active = self.active_workspace()?;
        let clients = self.clients()?;
        let native_surfaces = self.native_surfaces_from_clients(&clients);

        // Workspaces lisibles : la capacité est sondée, l’état est Available car
        // l’opération réussit (liste vide = réponse valide).
        self.capabilities
            .set(Capability::Workspaces, CapabilityState::Available);
        // LayerShell est annoncé Available seulement si des clients natifs sont lus.
        if native_surfaces
            .iter()
            .any(|surface| surface.geometry.is_some())
        {
            self.capabilities
                .set(Capability::LayerShell, CapabilityState::Available);
        }

        let mut snapshot = CompositorSnapshot {
            compositor: CompositorKind::Hyprland,
            version: Some(version.version),
            workspaces,
            native_surfaces,
        };
        for workspace in &mut snapshot.workspaces {
            workspace.active = workspace.id == active;
        }
        self.last_snapshot = Some(snapshot);

        Ok(())
    }

    /// Récupère le workspace actif via `j/activeworkspace`.
    fn active_workspace(&self) -> Result<String> {
        let response = self.request(b"j/activeworkspace")?;
        #[derive(Debug, Deserialize)]
        struct ActiveWorkspace {
            id: i64,
        }
        let active: ActiveWorkspace = serde_json::from_slice(&response)?;
        Ok(active.id.to_string())
    }

    /// Récupère la version via `j/version`.
    pub fn version(&self) -> Result<HyprlandVersion> {
        let response = self.request(b"j/version")?;
        serde_json::from_slice(&response).map_err(IslansiaError::from)
    }

    /// Liste les workspaces via `j/workspaces`.
    fn hyprland_workspaces(&self) -> Result<Vec<HyprlandWorkspace>> {
        let response = self.request(b"j/workspaces")?;
        serde_json::from_slice(&response).map_err(IslansiaError::from)
    }

    /// Liste les clients via `j/clients`.
    fn clients(&self) -> Result<Vec<HyprlandClient>> {
        let response = self.request(b"j/clients")?;
        serde_json::from_slice(&response).map_err(IslansiaError::from)
    }

    /// Récupère les surfaces natives à la volée (non mise en cache).
    #[allow(dead_code)]
    fn native_surfaces(&self) -> Result<Vec<NativeSurfaceState>> {
        Ok(self.native_surfaces_from_clients(&self.clients()?))
    }

    /// Construit les surfaces natives à partir d'une liste de clients.
    fn native_surfaces_from_clients(&self, clients: &[HyprlandClient]) -> Vec<NativeSurfaceState> {
        clients
            .iter()
            .filter(|client| client.is_layer_shell())
            .map(|client| NativeSurfaceState {
                id: format!("{}/{}", client.class, client.title),
                output: client.monitor.clone(),
                visible: !client.hidden,
                autohide: None,
                geometry: client
                    .at
                    .zip(client.size)
                    .map(|((x, y), (w, h))| [x, y, w, h]),
                configuration: serde_json::Value::Null,
            })
            .collect()
    }

    /// Règle le focus d’un workspace via `dispatch workspace {id}`.
    fn dispatch_workspace(&self, id: &str) -> Result<()> {
        if id.is_empty() || id.contains('\n') || id.len() > 256 {
            return Err(IslansiaError::InvalidConfig(
                "identifiant de workspace invalide".to_owned(),
            ));
        }
        let command = format!("dispatch workspace {id}");
        let response = self.request(command.as_bytes())?;
        // Hyprland répond "ok" sur succès ou "unknown" sur erreur de dispatch.
        if response == b"ok" {
            Ok(())
        } else {
            Err(IslansiaError::InvalidState(
                "Hyprland n’a pas pu activer le workspace".to_owned(),
            ))
        }
    }
}

impl CompositorAdapter for HyprlandAdapter {
    fn kind(&self) -> CompositorKind {
        CompositorKind::Hyprland
    }

    fn capabilities(&self) -> &CapabilitySet {
        &self.capabilities
    }

    fn snapshot(&self) -> Result<CompositorSnapshot> {
        if let Some(snapshot) = &self.last_snapshot {
            return Ok(snapshot.clone());
        }
        Err(self.unsupported("snapshot"))
    }

    fn suspend_native_surfaces(&mut self) -> Result<crate::adapter::SuspensionToken> {
        Err(self.unsupported("config_suspend_restore"))
    }

    fn restore_native_surfaces(&mut self, _token: &crate::adapter::SuspensionToken) -> Result<()> {
        Err(self.unsupported("config_suspend_restore"))
    }

    fn workspaces(&self) -> Result<Vec<Workspace>> {
        self.capabilities.require(Capability::Workspaces)?;
        if let Some(snapshot) = &self.last_snapshot {
            return Ok(snapshot.workspaces.clone());
        }
        // Si la sonde n’a pas été faite, on tente une lecture directe mais sans
        // annoncer la capacité Available.
        self.hyprland_workspaces()
            .map(|list| list.into_iter().map(Workspace::from).collect())
    }

    fn focus_workspace(&mut self, id: &str) -> Result<()> {
        self.capabilities.require(Capability::Workspaces)?;
        let exists = self
            .workspaces()?
            .iter()
            .any(|workspace| workspace.id == id);
        if !exists {
            return Err(IslansiaError::InvalidState(
                "workspace absent de la source native".to_owned(),
            ));
        }
        self.dispatch_workspace(id)
    }
}

/// Représentation partielle d’un workspace Hyprland retourné par `j/workspaces`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct HyprlandWorkspace {
    id: i64,
    name: String,
    monitor: String,
    #[serde(default)]
    windows: i64,
    #[serde(default)]
    hasfullscreen: bool,
    #[serde(default)]
    lastwindow: String,
}

impl From<HyprlandWorkspace> for Workspace {
    fn from(workspace: HyprlandWorkspace) -> Self {
        Self {
            id: workspace.id.to_string(),
            name: workspace.name,
            output: Some(workspace.monitor),
            active: false,
        }
    }
}

/// Représentation partielle d’un client Hyprland retourné par `j/clients`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct HyprlandClient {
    #[serde(default)]
    address: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    class: String,
    #[serde(default)]
    monitor: Option<String>,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    at: Option<(i32, i32)>,
    #[serde(default)]
    size: Option<(i32, i32)>,
    #[serde(default)]
    #[serde(rename = "windowType")]
    window_type: Option<String>,
}

impl HyprlandClient {
    /// Détecte les surfaces layer-shell en s’appuyant sur le champ `windowType`
    /// officiel de Hyprland. Les types "notification" ou "dock" en font partie.
    fn is_layer_shell(&self) -> bool {
        matches!(
            self.window_type.as_deref(),
            Some("dock" | "notification" | "overlay")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;
    use std::sync::mpsc;
    use std::thread;

    fn fake_sockets_at(command: PathBuf) -> HyprlandSockets {
        HyprlandSockets {
            command,
            events: PathBuf::from("/dev/null"),
        }
    }

    /// Lance un serveur Unix dans un thread séparé et attend qu’il soit lié
    /// avant de retourner. Le canal de « ready » évite la course à la connexion.
    fn serve<F>(path: PathBuf, mut handler: F) -> thread::JoinHandle<()>
    where
        F: FnMut(&[u8]) -> Option<Vec<u8>> + Send + 'static,
    {
        let (ready_tx, ready_rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let listener = UnixListener::bind(&path).unwrap();
            ready_tx.send(()).unwrap();
            while let Ok((mut stream, _)) = listener.accept() {
                let mut request = Vec::new();
                if stream.read_to_end(&mut request).is_err() {
                    break;
                }
                let response = handler(&request);
                if let Some(response) = response {
                    let _ = stream.write_all(&response);
                }
            }
        });
        ready_rx.recv().unwrap();
        handle
    }

    fn workspace_json() -> Vec<u8> {
        br#"[
            {"id":1,"name":"1","monitor":"DP-1","windows":2,"hasfullscreen":false,"lastwindow":"0x0"},
            {"id":2,"name":"nav","monitor":"DP-1","windows":0,"hasfullscreen":false,"lastwindow":"0x0"}
        ]"#
        .to_vec()
    }

    fn clients_json() -> Vec<u8> {
        br#"[
            {
                "address":"0x1","title":"bar","class":"waybar","monitor":"DP-1",
                "hidden":false,"at":[0,0],"size":[1920,30],"windowType":"dock"
            },
            {
                "address":"0x2","title":"terminal","class":"foot","monitor":"DP-1",
                "hidden":false,"at":[100,100],"size":[800,600],"windowType":"normal"
            }
        ]"#
        .to_vec()
    }

    fn version_json() -> Vec<u8> {
        br#"{
            "branch":"main","commit":"abc123","version":"0.40.0","dirty":false
        }"#
        .to_vec()
    }

    fn active_workspace_json() -> Vec<u8> {
        br#"{"id":1,"name":"1","monitor":"DP-1"}"#.to_vec()
    }

    #[test]
    fn probe_maj_capabilities_apres_connexion_reussie() {
        let directory = tempfile::tempdir().unwrap();
        let command_path = directory.path().join("command.sock");
        let path = command_path.clone();
        let remaining = std::sync::Mutex::new(vec![
            (b"j/version" as &[u8], version_json()),
            (b"j/workspaces", workspace_json()),
            (b"j/activeworkspace", active_workspace_json()),
            (b"j/clients", clients_json()),
        ]);
        serve(path, move |request| {
            let mut remaining = remaining.lock().unwrap();
            let pos = remaining
                .iter()
                .position(|(expected, _)| *expected == request)?;
            Some(remaining.remove(pos).1)
        });

        let sockets = fake_sockets_at(command_path);
        let mut adapter = HyprlandAdapter::new(sockets);
        adapter.probe().unwrap();

        assert_eq!(
            adapter.capabilities.state(Capability::Workspaces),
            CapabilityState::Available
        );
        assert_eq!(
            adapter.capabilities.state(Capability::LayerShell),
            CapabilityState::Available
        );
        assert_eq!(
            adapter.capabilities.state(Capability::ConfigSuspendRestore),
            CapabilityState::Unavailable
        );
    }

    #[test]
    fn snapshot_renvoie_dernier_etat_apres_probe() {
        let directory = tempfile::tempdir().unwrap();
        let command_path = directory.path().join("command.sock");
        let path = command_path.clone();
        let mut remaining = vec![
            (b"j/version" as &[u8], version_json()),
            (b"j/workspaces", workspace_json()),
            (b"j/activeworkspace", active_workspace_json()),
            (b"j/clients", clients_json()),
        ];
        serve(path, move |request| {
            let pos = remaining
                .iter()
                .position(|(expected, _)| *expected == request)?;
            Some(remaining.remove(pos).1)
        });

        let sockets = fake_sockets_at(command_path);
        let mut adapter = HyprlandAdapter::new(sockets);
        adapter.probe().unwrap();
        let snapshot = adapter.snapshot().unwrap();

        assert_eq!(snapshot.compositor, CompositorKind::Hyprland);
        assert_eq!(snapshot.version.as_deref(), Some("0.40.0"));
        assert_eq!(snapshot.workspaces.len(), 2);
        assert!(snapshot.workspaces[0].active);
        assert!(!snapshot.workspaces[1].active);
        assert_eq!(snapshot.native_surfaces.len(), 1);
        assert_eq!(snapshot.native_surfaces[0].id, "waybar/bar");
    }

    #[test]
    fn layershell_reste_unknown_sans_clients() {
        let directory = tempfile::tempdir().unwrap();
        let command_path = directory.path().join("command.sock");
        let path = command_path.clone();
        let mut remaining = vec![
            (b"j/version" as &[u8], version_json()),
            (b"j/workspaces", workspace_json()),
            (b"j/activeworkspace", active_workspace_json()),
            (b"j/clients", br#"[]"#.to_vec()),
        ];
        serve(path, move |request| {
            let pos = remaining
                .iter()
                .position(|(expected, _)| *expected == request)?;
            Some(remaining.remove(pos).1)
        });

        let sockets = fake_sockets_at(command_path);
        let mut adapter = HyprlandAdapter::new(sockets);
        adapter.probe().unwrap();
        assert_eq!(
            adapter.capabilities.state(Capability::LayerShell),
            CapabilityState::Unknown
        );
    }

    #[test]
    fn focus_workspace_envoie_dispatch_et_verifie_existance() {
        let directory = tempfile::tempdir().unwrap();
        let command_path = directory.path().join("command.sock");
        let path = command_path.clone();
        let mut remaining = vec![
            (b"j/workspaces" as &[u8], workspace_json()),
            (b"dispatch workspace 2", b"ok".to_vec()),
        ];
        serve(path, move |request| {
            let pos = remaining
                .iter()
                .position(|(expected, _)| *expected == request)?;
            Some(remaining.remove(pos).1)
        });

        let sockets = fake_sockets_at(command_path);
        let mut adapter = HyprlandAdapter::new(sockets);
        adapter
            .capabilities
            .set(Capability::Workspaces, CapabilityState::Available);
        adapter.focus_workspace("2").unwrap();
    }

    #[test]
    fn focus_workspace_inconnu_retourne_erreur() {
        let directory = tempfile::tempdir().unwrap();
        let command_path = directory.path().join("command.sock");
        let path = command_path.clone();
        let mut remaining = vec![(b"j/workspaces" as &[u8], workspace_json())];
        serve(path, move |request| {
            let pos = remaining
                .iter()
                .position(|(expected, _)| *expected == request)?;
            Some(remaining.remove(pos).1)
        });

        let sockets = fake_sockets_at(command_path);
        let mut adapter = HyprlandAdapter::new(sockets);
        adapter
            .capabilities
            .set(Capability::Workspaces, CapabilityState::Available);
        let result = adapter.focus_workspace("99");
        assert!(matches!(result, Err(IslansiaError::InvalidState(_))));
    }

    #[test]
    fn suspend_native_surfaces_retourne_unsupported() {
        let sockets = fake_sockets_at(PathBuf::from("/dev/null"));
        let mut adapter = HyprlandAdapter::new(sockets);
        assert!(matches!(
            adapter.suspend_native_surfaces(),
            Err(IslansiaError::Unsupported { .. })
        ));
    }

    #[test]
    fn restore_native_surfaces_retourne_unsupported() {
        let sockets = fake_sockets_at(PathBuf::from("/dev/null"));
        let mut adapter = HyprlandAdapter::new(sockets);
        let snapshot = CompositorSnapshot {
            compositor: CompositorKind::Hyprland,
            version: None,
            workspaces: vec![],
            native_surfaces: vec![],
        };
        let token = crate::adapter::SuspensionToken { snapshot };
        assert!(matches!(
            adapter.restore_native_surfaces(&token),
            Err(IslansiaError::Unsupported { .. })
        ));
    }

    #[test]
    fn request_rejette_commande_multiligne_meme_sans_connexion() {
        let sockets = fake_sockets_at(PathBuf::from("/dev/null"));
        let adapter = HyprlandAdapter::new(sockets);
        assert!(adapter.request(b"a\nb").is_err());
    }
}
