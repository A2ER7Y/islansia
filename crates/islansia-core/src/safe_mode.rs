//! Cascade de secours N1 et sortie N2. La roue figée marea-plm ne meuble que le
//! vide initial confirmé ; elle ne remplace jamais une configuration préexistante.

use crate::adapter::{CompositorAdapter, SuspensionToken};
use crate::generation::GenerationStore;
use crate::privacy::redact_text;
use crate::supervisor::{start_pair, FallbackRoute, ProcessControl};
use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// État de l’environnement avant le premier lancement d’Islansia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreexistingState {
    /// Inventaire absent ou illisible : rien n’en est déduit.
    Unknown,
    /// Absence de configuration préexistante confirmée explicitement.
    Absent,
    Present(SuspensionToken),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredState {
    Absent,
    Present,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PreexistingFile {
    format: u32,
    state: StoredState,
    token: Option<SuspensionToken>,
}

/// Inventaire écrit une seule fois, avant la première suspension des surfaces
/// natives : le réécrire pourrait perdre le jeton de restauration de l’utilisateur.
#[derive(Debug, Clone)]
pub struct PreexistingRecord {
    path: PathBuf,
}

impl PreexistingRecord {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// À n’appeler qu’après confirmation explicite du vide initial.
    pub fn record_absent_confirmed(&self) -> Result<()> {
        self.write(StoredState::Absent, None)
    }

    pub fn record_present(&self, token: &SuspensionToken) -> Result<()> {
        self.write(StoredState::Present, Some(token.clone()))
    }

    pub fn load(&self) -> PreexistingState {
        let Ok(bytes) = std::fs::read(&self.path) else {
            return PreexistingState::Unknown;
        };
        match serde_json::from_slice::<PreexistingFile>(&bytes) {
            Ok(PreexistingFile {
                format: 1,
                state: StoredState::Absent,
                token: None,
            }) => PreexistingState::Absent,
            Ok(PreexistingFile {
                format: 1,
                state: StoredState::Present,
                token: Some(token),
            }) => PreexistingState::Present(token),
            _ => PreexistingState::Unknown,
        }
    }

    /// Après restauration de l’existant au stop ou à la désinstallation.
    pub fn clear(&self) -> Result<()> {
        match std::fs::remove_file(&self.path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }

    fn write(&self, state: StoredState, token: Option<SuspensionToken>) -> Result<()> {
        if std::fs::symlink_metadata(&self.path).is_ok() {
            return Err(IslansiaError::Conflict(
                "inventaire préexistant déjà enregistré".to_owned(),
            ));
        }
        let mut payload = serde_json::to_vec_pretty(&PreexistingFile {
            format: 1,
            state,
            token,
        })?;
        payload.push(b'\n');
        crate::atomic::write(&self.path, &payload)
    }
}

/// Emplacements, relatifs au dossier de configuration de l’utilisateur, qui signalent une
/// configuration de shell existante. La liste est partielle : n’y rien trouver ne prouve pas
/// le vide, qui reste à confirmer explicitement.
const SHELL_CONFIGURATIONS: [(&str, &str); 10] = [
    ("quickshell", "quickshell"),
    ("waybar", "waybar"),
    ("ags", "ags"),
    ("astal", "astal"),
    ("eww", "eww"),
    ("ignis", "ignis"),
    ("hyprpanel", "hyprpanel"),
    ("pleamar/autostart", "pleamar"),
    ("pleamar/shells", "pleamar"),
    ("plasma-org.kde.plasma.desktop-appletsrc", "plasma"),
];

/// Types de configuration de shell présents, jamais leurs chemins. Un lien cassé compte.
pub fn detect_preexisting_shells(config_home: &Path) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    for (relative, kind) in SHELL_CONFIGURATIONS {
        if std::fs::symlink_metadata(config_home.join(relative)).is_ok() && !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    kinds
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryAttempt {
    pub route: FallbackRoute,
    /// Message filtré : ni chemin personnel ni secret.
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum N1Outcome {
    Recovered {
        route: FallbackRoute,
        attempts: Vec<RecoveryAttempt>,
    },
    Exhausted {
        attempts: Vec<RecoveryAttempt>,
    },
}

/// Ordre imposé : configuration préexistante, dernière génération valide après
/// health check, puis marea-plm figée seulement si le vide initial est confirmé.
pub fn run_n1<A, P, H>(
    preexisting: &PreexistingState,
    adapter: &mut A,
    generations: &GenerationStore,
    health_check: H,
    frozen: &mut P,
    home: Option<&str>,
) -> N1Outcome
where
    A: CompositorAdapter,
    P: ProcessControl,
    H: FnMut(&Path) -> Result<()>,
{
    let mut attempts = Vec::new();
    if let PreexistingState::Present(token) = preexisting {
        let route = FallbackRoute::RestoreUserConfiguration;
        if record(
            &mut attempts,
            route,
            adapter.restore_native_surfaces(token),
            home,
        ) {
            return N1Outcome::Recovered { route, attempts };
        }
    }
    let route = FallbackRoute::RestoreLastValidGeneration;
    let rollback = generations.rollback_with_health_check(health_check);
    if record(&mut attempts, route, rollback.map(|_| ()), home) {
        return N1Outcome::Recovered { route, attempts };
    }
    let route = FallbackRoute::FrozenMareaPlm;
    let frozen_start = match preexisting {
        PreexistingState::Absent => start_pair(frozen),
        PreexistingState::Present(_) => Err(IslansiaError::InvalidState(
            "roue figée refusée : une configuration préexistante existe".to_owned(),
        )),
        PreexistingState::Unknown => Err(IslansiaError::InvalidState(
            "roue figée refusée : absence de configuration préexistante non confirmée".to_owned(),
        )),
    };
    if record(&mut attempts, route, frozen_start, home) {
        return N1Outcome::Recovered { route, attempts };
    }
    N1Outcome::Exhausted { attempts }
}

fn record(
    attempts: &mut Vec<RecoveryAttempt>,
    route: FallbackRoute,
    result: Result<()>,
    home: Option<&str>,
) -> bool {
    let error = result
        .err()
        .map(|error| redact_text(&error.to_string(), home));
    let succeeded = error.is_none();
    attempts.push(RecoveryAttempt { route, error });
    succeeded
}

fn route_label(route: FallbackRoute) -> &'static str {
    match route {
        FallbackRoute::RestoreUserConfiguration => "configuration préexistante",
        FallbackRoute::RestoreLastValidGeneration => "dernière génération valide",
        FallbackRoute::FrozenMareaPlm => "roue figée marea-plm",
    }
}

/// Rapport lisible depuis un TTY, écrit en 0600. Islansia ne restaure jamais de
/// snapshot système : cette action reste manuelle.
pub fn write_n2_report(
    path: &Path,
    attempts: &[RecoveryAttempt],
    generations: &GenerationStore,
    home: Option<&str>,
) -> Result<String> {
    let mut report = String::from("# Islansia — niveau N2\n\n");
    report.push_str("La session graphique n’a pas pu être récupérée automatiquement.\n");
    report.push_str(
        "Islansia n’a restauré aucun snapshot BTRFS/snapper : cette restauration reste une action manuelle décrite dans RESTORE.md.\n\n",
    );
    report.push_str("## Tentatives N1\n\n");
    for attempt in attempts {
        let result = attempt.error.as_deref().unwrap_or("réussie");
        writeln!(
            report,
            "- {} : {}",
            route_label(attempt.route),
            redact_text(result, home)
        )
        .expect("écriture dans String");
    }
    report.push_str("\n## Générations Islansia valides\n\n");
    match generations.valid_generations() {
        Ok(manifests) if manifests.is_empty() => report.push_str("Aucune génération valide.\n"),
        Ok(manifests) => {
            for manifest in manifests {
                writeln!(report, "- `{}`", manifest.generation).expect("écriture dans String");
            }
        }
        Err(error) => writeln!(
            report,
            "Liste indisponible : {}",
            redact_text(&error.to_string(), home)
        )
        .expect("écriture dans String"),
    }
    report.push_str("\n## Depuis un TTY\n\n");
    report.push_str("1. Lire ce rapport : il ne contient ni chemin personnel ni secret.\n");
    report.push_str("2. Relancer ou réparer le compositeur avec ses outils natifs.\n");
    report.push_str(
        "3. Pour revenir à une génération listée ou restaurer un snapshot, suivre RESTORE.md.\n",
    );
    crate::atomic::write(path, report.as_bytes())?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::{CompositorSnapshot, MockAdapter, NativeSurfaceState, UnavailableAdapter};
    use crate::capability::CompositorKind;
    use crate::supervisor::{
        ProcessRole, RecoveryLevel, Supervisor, SupervisorAction, TickOutcome,
    };
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

    #[derive(Default)]
    struct FakeState {
        running: BTreeMap<&'static str, bool>,
        spawns: Vec<ProcessRole>,
        refuse_spawn: bool,
    }

    #[derive(Clone, Default)]
    struct FakeProcesses(Rc<RefCell<FakeState>>);

    fn name(role: ProcessRole) -> &'static str {
        match role {
            ProcessRole::Scene => "scene",
            ProcessRole::Runtime => "runtime",
        }
    }

    impl ProcessControl for FakeProcesses {
        fn is_running(&mut self, role: ProcessRole) -> bool {
            self.0
                .borrow()
                .running
                .get(name(role))
                .copied()
                .unwrap_or(false)
        }

        fn terminate_and_wait(&mut self, role: ProcessRole) -> Result<()> {
            self.0.borrow_mut().running.insert(name(role), false);
            Ok(())
        }

        fn spawn(&mut self, role: ProcessRole) -> Result<()> {
            let mut state = self.0.borrow_mut();
            if state.refuse_spawn {
                return Err(IslansiaError::InvalidState("lancement refusé".to_owned()));
            }
            state.running.insert(name(role), true);
            state.spawns.push(role);
            Ok(())
        }
    }

    fn snapshot() -> CompositorSnapshot {
        CompositorSnapshot {
            compositor: CompositorKind::KdePlasma,
            version: Some("mock".to_owned()),
            workspaces: Vec::new(),
            native_surfaces: vec![NativeSurfaceState {
                id: "panel-principal".to_owned(),
                output: Some("DP-1".to_owned()),
                visible: true,
                autohide: Some(true),
                geometry: Some([3, 0, 1913, 44]),
                configuration: serde_json::json!({"offset": 3, "length": 1913}),
            }],
        }
    }

    fn source() -> tempfile::TempDir {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("island.plm"), "scene Test {}").unwrap();
        directory
    }

    /// Deux générations activées : la seconde est celle qui plante.
    fn store_with_previous(root: &Path) -> (GenerationStore, String, String) {
        let source = source();
        let store = GenerationStore::new(root);
        let first = store.stage(source.path(), BTreeMap::new()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let second = store.stage(source.path(), BTreeMap::new()).unwrap();
        store.activate(&second.generation, |_| Ok(())).unwrap();
        (store, first.generation, second.generation)
    }

    fn current(store: &GenerationStore) -> Option<String> {
        store.current().unwrap().map(|pointer| pointer.generation)
    }

    fn routes(attempts: &[RecoveryAttempt]) -> Vec<(FallbackRoute, bool)> {
        attempts
            .iter()
            .map(|attempt| (attempt.route, attempt.error.is_none()))
            .collect()
    }

    #[cfg(unix)]
    #[test]
    fn detection_des_shells_existants_par_types_sans_chemin() {
        let configuration = tempfile::tempdir().unwrap();
        assert!(detect_preexisting_shells(configuration.path()).is_empty());
        std::fs::create_dir(configuration.path().join("quickshell")).unwrap();
        std::fs::write(
            configuration
                .path()
                .join("plasma-org.kde.plasma.desktop-appletsrc"),
            "",
        )
        .unwrap();
        std::fs::create_dir_all(configuration.path().join("pleamar/shells")).unwrap();
        std::fs::create_dir_all(configuration.path().join("pleamar/autostart")).unwrap();
        std::os::unix::fs::symlink("/inexistant", configuration.path().join("waybar")).unwrap();
        assert_eq!(
            detect_preexisting_shells(configuration.path()),
            vec!["quickshell", "waybar", "pleamar", "plasma"]
        );
    }

    #[test]
    fn inventaire_absent_ou_illisible_reste_inconnu() {
        let directory = tempfile::tempdir().unwrap();
        let record = PreexistingRecord::new(directory.path().join("preexisting.json"));
        assert_eq!(record.load(), PreexistingState::Unknown);
        for content in [
            "{\"format\": 1, \"state\": \"absent\"",
            "{\"format\": 1, \"state\": \"absent\", \"token\": null, \"devine\": true}",
            "{\"format\": 2, \"state\": \"absent\", \"token\": null}",
            "{\"format\": 1, \"state\": \"present\", \"token\": null}",
        ] {
            std::fs::write(directory.path().join("preexisting.json"), content).unwrap();
            assert_eq!(record.load(), PreexistingState::Unknown, "{content}");
        }
    }

    #[test]
    fn inventaire_enregistre_une_seule_fois_en_0600() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state/preexisting.json");
        let record = PreexistingRecord::new(&path);
        let token = SuspensionToken {
            snapshot: snapshot(),
        };
        record.record_present(&token).unwrap();
        assert_eq!(record.load(), PreexistingState::Present(token.clone()));
        assert!(matches!(
            record.record_absent_confirmed(),
            Err(IslansiaError::Conflict(_))
        ));
        assert_eq!(record.load(), PreexistingState::Present(token));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        record.clear().unwrap();
        record.clear().unwrap();
        record.record_absent_confirmed().unwrap();
        assert_eq!(record.load(), PreexistingState::Absent);
    }

    #[test]
    fn configuration_preexistante_restauree_en_premier_sans_toucher_aux_generations() {
        let root = tempfile::tempdir().unwrap();
        let (store, _, failing) = store_with_previous(root.path());
        let original = snapshot();
        let mut adapter = MockAdapter::new(CompositorKind::KdePlasma, original.clone());
        let token = adapter.suspend_native_surfaces().unwrap();
        let frozen = FakeProcesses::default();
        let outcome = run_n1(
            &PreexistingState::Present(token),
            &mut adapter,
            &store,
            |_| panic!("aucun health check attendu"),
            &mut frozen.clone(),
            None,
        );
        assert!(matches!(
            outcome,
            N1Outcome::Recovered {
                route: FallbackRoute::RestoreUserConfiguration,
                ..
            }
        ));
        assert_eq!(adapter.snapshot().unwrap(), original);
        assert_eq!(current(&store), Some(failing));
        assert!(frozen.0.borrow().spawns.is_empty());
    }

    #[test]
    fn restauration_native_impossible_puis_derniere_generation_valide() {
        let root = tempfile::tempdir().unwrap();
        let (store, previous, _) = store_with_previous(root.path());
        let token = SuspensionToken {
            snapshot: snapshot(),
        };
        let frozen = FakeProcesses::default();
        let outcome = run_n1(
            &PreexistingState::Present(token),
            &mut UnavailableAdapter::new(CompositorKind::KdePlasma),
            &store,
            |payload| {
                assert!(payload.join("island.plm").is_file());
                Ok(())
            },
            &mut frozen.clone(),
            None,
        );
        let N1Outcome::Recovered { route, attempts } = outcome else {
            panic!("récupération attendue");
        };
        assert_eq!(route, FallbackRoute::RestoreLastValidGeneration);
        assert_eq!(
            routes(&attempts),
            vec![
                (FallbackRoute::RestoreUserConfiguration, false),
                (FallbackRoute::RestoreLastValidGeneration, true),
            ]
        );
        assert!(attempts[0]
            .error
            .as_deref()
            .unwrap()
            .contains("config_suspend_restore"));
        assert_eq!(current(&store), Some(previous));
        assert!(frozen.0.borrow().spawns.is_empty());
    }

    #[test]
    fn configuration_preexistante_jamais_remplacee_par_marea() {
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let frozen = FakeProcesses::default();
        let outcome = run_n1(
            &PreexistingState::Present(SuspensionToken {
                snapshot: snapshot(),
            }),
            &mut UnavailableAdapter::new(CompositorKind::KdePlasma),
            &store,
            |_| Ok(()),
            &mut frozen.clone(),
            None,
        );
        let N1Outcome::Exhausted { attempts } = outcome else {
            panic!("aucune route sûre attendue");
        };
        assert_eq!(
            routes(&attempts),
            vec![
                (FallbackRoute::RestoreUserConfiguration, false),
                (FallbackRoute::RestoreLastValidGeneration, false),
                (FallbackRoute::FrozenMareaPlm, false),
            ]
        );
        assert!(frozen.0.borrow().spawns.is_empty());
    }

    #[test]
    fn vide_initial_non_confirme_interdit_marea() {
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let frozen = FakeProcesses::default();
        let outcome = run_n1(
            &PreexistingState::Unknown,
            &mut UnavailableAdapter::new(CompositorKind::Unknown),
            &store,
            |_| Ok(()),
            &mut frozen.clone(),
            None,
        );
        assert!(matches!(outcome, N1Outcome::Exhausted { .. }));
        assert!(frozen.0.borrow().spawns.is_empty());
    }

    #[test]
    fn marea_seulement_dans_le_vide_confirme_et_apres_les_generations() {
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let frozen = FakeProcesses::default();
        let outcome = run_n1(
            &PreexistingState::Absent,
            &mut UnavailableAdapter::new(CompositorKind::Hyprland),
            &store,
            |_| Ok(()),
            &mut frozen.clone(),
            None,
        );
        let N1Outcome::Recovered { route, attempts } = outcome else {
            panic!("roue figée attendue");
        };
        assert_eq!(route, FallbackRoute::FrozenMareaPlm);
        assert_eq!(
            routes(&attempts),
            vec![
                (FallbackRoute::RestoreLastValidGeneration, false),
                (FallbackRoute::FrozenMareaPlm, true),
            ]
        );
        assert_eq!(
            frozen.0.borrow().spawns,
            vec![ProcessRole::Runtime, ProcessRole::Scene]
        );

        let root = tempfile::tempdir().unwrap();
        let (store, previous, _) = store_with_previous(root.path());
        let frozen = FakeProcesses::default();
        let outcome = run_n1(
            &PreexistingState::Absent,
            &mut UnavailableAdapter::new(CompositorKind::Hyprland),
            &store,
            |_| Ok(()),
            &mut frozen.clone(),
            None,
        );
        assert!(matches!(
            outcome,
            N1Outcome::Recovered {
                route: FallbackRoute::RestoreLastValidGeneration,
                ..
            }
        ));
        assert_eq!(current(&store), Some(previous));
        assert!(frozen.0.borrow().spawns.is_empty());
    }

    #[test]
    fn health_check_refuse_laisse_le_pointeur_et_passe_a_la_suite() {
        let root = tempfile::tempdir().unwrap();
        let (store, _, failing) = store_with_previous(root.path());
        let frozen = FakeProcesses::default();
        frozen.0.borrow_mut().refuse_spawn = true;
        let outcome = run_n1(
            &PreexistingState::Absent,
            &mut UnavailableAdapter::new(CompositorKind::Hyprland),
            &store,
            |_| Err(IslansiaError::HealthCheck("scène refusée".to_owned())),
            &mut frozen.clone(),
            None,
        );
        let N1Outcome::Exhausted { attempts } = outcome else {
            panic!("aucune route sûre attendue");
        };
        assert_eq!(current(&store), Some(failing));
        assert_eq!(
            routes(&attempts),
            vec![
                (FallbackRoute::RestoreLastValidGeneration, false),
                (FallbackRoute::FrozenMareaPlm, false),
            ]
        );
        assert!(!frozen.0.borrow().running.values().any(|running| *running));
    }

    #[test]
    fn n2_rapport_tty_filtre_sans_snapshot() {
        let root = tempfile::tempdir().unwrap();
        let (store, previous, failing) = store_with_previous(root.path());
        let reports = tempfile::tempdir().unwrap();
        let path = reports.path().join("n2.md");
        let attempts = vec![
            RecoveryAttempt {
                route: FallbackRoute::RestoreUserConfiguration,
                error: Some("échec dans /home/alice/.config/kde token=abc".to_owned()),
            },
            RecoveryAttempt {
                route: FallbackRoute::FrozenMareaPlm,
                error: Some("roue figée refusée".to_owned()),
            },
        ];
        let report = write_n2_report(&path, &attempts, &store, Some("/home/alice")).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), report);
        for expected in [
            "aucun snapshot",
            "RESTORE.md",
            "configuration préexistante",
            "roue figée marea-plm",
            &previous,
            &failing,
        ] {
            assert!(report.contains(expected), "{expected} absent");
        }
        for forbidden in ["alice", "abc"] {
            assert!(!report.contains(forbidden), "fuite : {forbidden}");
        }
        assert_eq!(std::fs::read_dir(reports.path()).unwrap().count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn trois_crashs_puis_n1_epuise_puis_n2_avec_rapport() {
        let processes = FakeProcesses::default();
        {
            let mut state = processes.0.borrow_mut();
            state.running.insert("scene", true);
            state.running.insert("runtime", true);
        }
        let mut supervisor = Supervisor::new(processes.clone());
        let mut now = 1_000;
        let outcome = loop {
            processes.0.borrow_mut().running.insert("scene", false);
            match supervisor.tick(now).unwrap() {
                TickOutcome::Waiting { restart_at_ms } => {
                    assert_eq!(
                        supervisor.tick(restart_at_ms).unwrap(),
                        TickOutcome::Restarted
                    );
                    now = restart_at_ms + 100;
                }
                other => break other,
            }
        };
        assert_eq!(outcome, TickOutcome::Fallback(RecoveryLevel::N1));
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let frozen = FakeProcesses::default();
        let N1Outcome::Exhausted { attempts } = run_n1(
            &PreexistingState::Unknown,
            &mut UnavailableAdapter::new(CompositorKind::KdePlasma),
            &store,
            |_| Ok(()),
            &mut frozen.clone(),
            None,
        ) else {
            panic!("N1 doit être épuisé");
        };
        assert_eq!(supervisor.fallback_failed(), SupervisorAction::EnterTtyN2);
        assert_eq!(
            supervisor.tick(now + 60_000).unwrap(),
            TickOutcome::Fallback(RecoveryLevel::N2)
        );
        let reports = tempfile::tempdir().unwrap();
        let report =
            write_n2_report(&reports.path().join("n2.md"), &attempts, &store, None).unwrap();
        assert!(report.contains("Aucune génération valide."));
        assert!(frozen.0.borrow().spawns.is_empty());
    }
}
