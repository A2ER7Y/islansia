use crate::adapter::{CompositorAdapter, CompositorSnapshot, SuspensionToken, Workspace};
use crate::capability::{Capability, CapabilitySet, CapabilityState, CompositorKind, SupportLevel};
use crate::{IslansiaError, Result};
use std::process::Output;
use std::sync::Arc;

/// Abstraction du lanceur de commandes D-Bus. Permet d’injecter un mock dans les
/// tests unitaires sans session KWin réelle.
pub trait DbusRunner: std::fmt::Debug + Send + Sync {
    fn run(&self, args: &[&str]) -> Result<Output>;
}

/// Lanceur réel utilisant `gdbus`.
#[derive(Debug, Clone)]
pub struct GdbusRunner;

impl DbusRunner for GdbusRunner {
    fn run(&self, args: &[&str]) -> Result<Output> {
        Ok(std::process::Command::new("gdbus").args(args).output()?)
    }
}

/// Adaptateur natif partiel pour KDE Plasma / KWin.
///
/// Seule la lecture des bureaux virtuels est sondee via D-Bus ; les mutations
/// natives (focus, suspension, restauration) restent explicitement refusees
/// tant que l’autorite native ou un script KWin valide n’est pas integre.
#[derive(Debug, Clone)]
pub struct KwinAdapter {
    capabilities: CapabilitySet,
    runner: Arc<dyn DbusRunner>,
}

impl KwinAdapter {
    /// Construit un adaptateur avec le lanceur `gdbus` reel et sonde KWin.
    pub fn new() -> Self {
        Self::with_runner(Arc::new(GdbusRunner))
    }

    /// Construit un adaptateur avec un lanceur injecte. Utile pour les tests.
    pub fn with_runner(runner: Arc<dyn DbusRunner>) -> Self {
        let mut capabilities =
            CapabilitySet::unknown(CompositorKind::KdePlasma, SupportLevel::Specified);
        // KDE dispose d’une autorité native de réglages (System Settings).
        capabilities.set(Capability::NativeSettings, CapabilityState::Available);
        if Self::probe_workspaces(&runner).is_ok() {
            capabilities.set(Capability::Workspaces, CapabilityState::Available);
        }
        Self {
            capabilities,
            runner,
        }
    }

    /// Réfait une sonde sans muter l'adaptateur (retourne une snapshot fraêche).
    pub fn probe(&self) -> Result<CompositorSnapshot> {
        self.snapshot()
    }

    fn unsupported(&self, capability: &str) -> IslansiaError {
        IslansiaError::Unsupported {
            compositor: self.kind().as_str(),
            capability: capability.to_owned(),
        }
    }

    fn probe_workspaces(runner: &Arc<dyn DbusRunner>) -> Result<Vec<Workspace>> {
        let desktops = Self::call_get_property(
            runner,
            "org.kde.KWin.VirtualDesktopManager",
            "virtualDesktops",
        )?;
        let names =
            Self::call_get_property(runner, "org.kde.KWin.VirtualDesktopManager", "desktopNames")
                .unwrap_or_default();
        let current = Self::call_get_property(
            runner,
            "org.kde.KWin.VirtualDesktopManager",
            "currentDesktop",
        )
        .unwrap_or_default();
        Self::parse_workspaces(&desktops, &names, &current)
    }

    fn call_get_property(
        runner: &Arc<dyn DbusRunner>,
        interface: &str,
        property: &str,
    ) -> Result<String> {
        let output = runner.run(&[
            "call",
            "--session",
            "--dest",
            "org.kde.KWin",
            "--object-path",
            "/VirtualDesktopManager",
            "--method",
            "org.freedesktop.DBus.Properties.Get",
            interface,
            property,
        ])?;
        if !output.status.success() {
            return Err(IslansiaError::InvalidState(format!(
                "gdbus a echoue pour {property}: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn parse_workspaces(desktops: &str, names: &str, current: &str) -> Result<Vec<Workspace>> {
        let ids = parse_string_list(desktops).ok_or_else(|| {
            IslansiaError::InvalidState("reponse D-Bus des bureaux invalide".to_owned())
        })?;
        let names = parse_string_list(names).unwrap_or_default();
        let current = current
            .trim()
            .trim_start_matches("(<objectpath '")
            .trim_end_matches("'>,)")
            .trim_end_matches('>')
            .to_owned();

        let mut workspaces = Vec::with_capacity(ids.len());
        for (index, id) in ids.iter().enumerate() {
            let name = names.get(index).cloned().unwrap_or_else(|| id.clone());
            workspaces.push(Workspace {
                id: id.clone(),
                name,
                output: None,
                active: id == &current,
            });
        }
        Ok(workspaces)
    }
}

impl Default for KwinAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl CompositorAdapter for KwinAdapter {
    fn kind(&self) -> CompositorKind {
        CompositorKind::KdePlasma
    }

    fn capabilities(&self) -> &CapabilitySet {
        &self.capabilities
    }

    fn snapshot(&self) -> Result<CompositorSnapshot> {
        let workspaces = Self::probe_workspaces(&self.runner).unwrap_or_default();
        Ok(CompositorSnapshot {
            compositor: CompositorKind::KdePlasma,
            version: None,
            workspaces,
            native_surfaces: vec![],
        })
    }

    fn suspend_native_surfaces(&mut self) -> Result<SuspensionToken> {
        Err(self.unsupported("config_suspend_restore"))
    }

    fn restore_native_surfaces(&mut self, _token: &SuspensionToken) -> Result<()> {
        Err(self.unsupported("config_suspend_restore"))
    }

    fn workspaces(&self) -> Result<Vec<Workspace>> {
        self.capabilities.require(Capability::Workspaces)?;
        Self::probe_workspaces(&self.runner)
    }

    fn focus_workspace(&mut self, id: &str) -> Result<()> {
        self.capabilities.require(Capability::Workspaces)?;
        if id.is_empty() || id.contains('\n') || id.len() > 256 {
            return Err(IslansiaError::InvalidConfig(
                "identifiant de workspace invalide".to_owned(),
            ));
        }
        let output = self.runner.run(&[
            "call",
            "--session",
            "--dest",
            "org.kde.KWin",
            "--object-path",
            "/VirtualDesktopManager",
            "--method",
            "org.kde.KWin.VirtualDesktopManager.SetCurrentDesktop",
            id,
        ])?;
        if !output.status.success() {
            return Err(IslansiaError::InvalidState(format!(
                "KWin n’a pas pu activer le bureau {id}: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(())
    }
}

/// Parse une liste de chaines telle que retournee par `gdbus` :
/// `(<['Desktop 1', 'Desktop 2']>,)` ou
/// `(<[objectpath '/VirtualDesktopManager/Desktops/0']>,)`.
fn parse_string_list(output: &str) -> Option<Vec<String>> {
    let start = output.find('[')?;
    let end = output.rfind(']')?;
    if end <= start {
        return None;
    }
    let inner = &output[start + 1..end];
    if inner.trim().is_empty() {
        return Some(Vec::new());
    }
    inner
        .split("', '")
        .map(|item| {
            let item = item.trim();
            let item = item
                .trim_start_matches("objectpath '")
                .trim_start_matches('\'');
            let item = item.trim_end_matches('\'');
            Some(item.to_owned())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;
    use std::sync::Mutex;

    #[derive(Debug, Default)]
    struct MockDbusRunner {
        script: Mutex<Vec<Output>>,
        cursor: Mutex<usize>,
    }

    impl DbusRunner for MockDbusRunner {
        fn run(&self, _args: &[&str]) -> Result<Output> {
            let script = self.script.lock().unwrap();
            let mut cursor = self.cursor.lock().unwrap();
            if script.is_empty() {
                return Ok(output(0, ""));
            }
            let response = script[*cursor].clone();
            *cursor = (*cursor + 1) % script.len();
            Ok(response)
        }
    }

    fn output(status: i32, stdout: &str) -> Output {
        Output {
            status: ExitStatus::from_raw(status),
            stdout: stdout.as_bytes().to_vec(),
            stderr: vec![],
        }
    }

    fn probe_script() -> Vec<Output> {
        vec![
            output(
                0,
                "(<[objectpath '/VirtualDesktopManager/Desktops/0', '/VirtualDesktopManager/Desktops/1']>,)",
            ),
            output(0, "(<['Principal', 'Secondaire']>,)"),
            output(0, "(<objectpath '/VirtualDesktopManager/Desktops/1'>,)"),
        ]
    }

    #[test]
    fn capacites_kde_avec_native_settings_disponible() {
        let runner = Arc::new(MockDbusRunner::default());
        let adapter = KwinAdapter::with_runner(runner);
        assert_eq!(adapter.kind(), CompositorKind::KdePlasma);
        assert_eq!(
            adapter.capabilities().state(Capability::NativeSettings),
            CapabilityState::Available
        );
    }

    #[test]
    fn workspaces_reste_inconnu_sans_kwin() {
        let runner = Arc::new(MockDbusRunner::default());
        let adapter = KwinAdapter::with_runner(runner);
        assert_eq!(
            adapter.capabilities().state(Capability::Workspaces),
            CapabilityState::Unknown
        );
    }

    #[test]
    fn workspaces_disponible_quand_sonde_reussit() {
        let runner = Arc::new(MockDbusRunner {
            script: Mutex::new(probe_script()),
            cursor: Mutex::new(0),
        });
        let adapter = KwinAdapter::with_runner(runner);
        assert_eq!(
            adapter.capabilities().state(Capability::Workspaces),
            CapabilityState::Available
        );
    }

    #[test]
    fn workspaces_renvoi_invalide_produit_erreur() {
        let runner = Arc::new(MockDbusRunner {
            script: Mutex::new(vec![output(0, "reponse invalide")]),
            cursor: Mutex::new(0),
        });
        let adapter = KwinAdapter::with_runner(runner);
        assert!(adapter.workspaces().is_err());
    }

    #[test]
    fn workspaces_renvoi_les_bureaux_sondes() {
        let runner = Arc::new(MockDbusRunner {
            script: Mutex::new(probe_script()),
            cursor: Mutex::new(0),
        });
        let adapter = KwinAdapter::with_runner(runner);
        let workspaces = adapter.workspaces().unwrap();
        assert_eq!(workspaces.len(), 2);
        assert_eq!(workspaces[0].id, "/VirtualDesktopManager/Desktops/0");
        assert_eq!(workspaces[0].name, "Principal");
        assert!(!workspaces[0].active);
        assert_eq!(workspaces[1].id, "/VirtualDesktopManager/Desktops/1");
        assert_eq!(workspaces[1].name, "Secondaire");
        assert!(workspaces[1].active);
    }

    #[test]
    fn snapshot_minimal_si_sonde_echoue() {
        let runner = Arc::new(MockDbusRunner::default());
        let adapter = KwinAdapter::with_runner(runner);
        let snapshot = adapter.snapshot().unwrap();
        assert_eq!(snapshot.compositor, CompositorKind::KdePlasma);
        assert_eq!(snapshot.version, None);
        assert!(snapshot.workspaces.is_empty());
        assert!(snapshot.native_surfaces.is_empty());
    }

    #[test]
    fn snapshot_inclut_les_workspaces_quand_sonde_reussit() {
        let runner = Arc::new(MockDbusRunner {
            script: Mutex::new(probe_script()),
            cursor: Mutex::new(0),
        });
        let adapter = KwinAdapter::with_runner(runner);
        let snapshot = adapter.snapshot().unwrap();
        assert_eq!(snapshot.workspaces.len(), 2);
        assert!(snapshot.native_surfaces.is_empty());
    }

    #[test]
    fn focus_workspace_requiert_workspaces() {
        let runner = Arc::new(MockDbusRunner::default());
        let mut adapter = KwinAdapter::with_runner(runner);
        assert!(matches!(
            adapter.focus_workspace("/VirtualDesktopManager/Desktops/0"),
            Err(IslansiaError::Unsupported { .. })
        ));
    }

    #[test]
    fn focus_workspace_valide_envoie_setcurrentdesktop() {
        #[derive(Debug)]
        struct RecordingRunner(Mutex<Vec<Vec<String>>>);
        impl DbusRunner for RecordingRunner {
            fn run(&self, args: &[&str]) -> Result<Output> {
                self.0
                    .lock()
                    .unwrap()
                    .push(args.iter().map(|s| (*s).to_owned()).collect());
                Ok(output(0, ""))
            }
        }
        let runner = Arc::new(RecordingRunner(Mutex::new(Vec::new())));
        let mut adapter = KwinAdapter::with_runner(runner.clone());
        adapter
            .capabilities
            .set(Capability::Workspaces, CapabilityState::Available);
        adapter
            .focus_workspace("/VirtualDesktopManager/Desktops/1")
            .unwrap();
        let calls = runner.0.lock().unwrap();
        let last = calls.last().expect("aucun appel enregistre");
        assert!(
            last.iter().any(|arg| arg.ends_with("SetCurrentDesktop")),
            "method missing in {last:?}"
        );
        assert!(last.contains(&"/VirtualDesktopManager/Desktops/1".to_owned()));
    }

    #[test]
    fn focus_workspace_id_invalide_retourne_erreur() {
        let runner = Arc::new(MockDbusRunner::default());
        let mut adapter = KwinAdapter::with_runner(runner);
        adapter
            .capabilities
            .set(Capability::Workspaces, CapabilityState::Available);
        assert!(adapter.focus_workspace("").is_err());
        assert!(adapter.focus_workspace("a\nb").is_err());
    }

    #[test]
    fn suspend_restore_sont_unsupported() {
        let runner = Arc::new(MockDbusRunner::default());
        let mut adapter = KwinAdapter::with_runner(runner);
        assert!(matches!(
            adapter.suspend_native_surfaces(),
            Err(IslansiaError::Unsupported { .. })
        ));

        let token = SuspensionToken {
            snapshot: adapter.snapshot().unwrap(),
        };
        assert!(matches!(
            adapter.restore_native_surfaces(&token),
            Err(IslansiaError::Unsupported { .. })
        ));
    }

    #[test]
    fn parse_liste_vide() {
        assert_eq!(parse_string_list("(<[]>,)"), Some(Vec::<String>::new()));
    }

    #[test]
    fn parse_liste_de_chaines() {
        assert_eq!(
            parse_string_list("(<['a', 'b c']>,)"),
            Some(vec!["a".to_owned(), "b c".to_owned()])
        );
    }

    #[test]
    fn parse_liste_d_objectpaths() {
        assert_eq!(
            parse_string_list(
                "(<[objectpath '/VirtualDesktopManager/Desktops/0', '/VirtualDesktopManager/Desktops/1']>,)"
            ),
            Some(vec![
                "/VirtualDesktopManager/Desktops/0".to_owned(),
                "/VirtualDesktopManager/Desktops/1".to_owned(),
            ])
        );
    }
}
