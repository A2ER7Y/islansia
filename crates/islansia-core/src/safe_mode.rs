//! Cascade de secours N1 et sortie N2. La roue figée marea-plm ne meuble que le
//! vide initial confirmé ; elle ne remplace jamais une configuration préexistante.

use crate::adapter::{CompositorAdapter, SuspensionToken};
use crate::detection::DetectionReport;
use crate::generation::GenerationStore;
use crate::privacy::redact_text;
use crate::runtime_instance::RuntimeInstance;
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
/// Création EXCLUSIVE (`create_new`, passe 44) : une seconde écriture — même
/// concurrente — est refusée avec un conflit typé, jamais écrasée.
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
        let mut payload = serde_json::to_vec_pretty(&PreexistingFile {
            format: 1,
            state,
            token,
        })?;
        payload.push(b'\n');
        // Création exclusive (passe 44) : l'ancienne course check-then-write
        // (symlink_metadata puis écriture atomique — un renommage écrasant)
        // laissait deux confirmations concurrentes réussir toutes les deux et
        // le dernier rename écraser le jeton du premier. `create_new` est
        // atomique côté noyau : la vérification et la création sont une seule
        // opération, l'écrasement est structurellement impossible.
        crate::atomic::write_exclusive(&self.path, &payload).map_err(|error| match error {
            IslansiaError::Io(io) if io.kind() == std::io::ErrorKind::AlreadyExists => {
                IslansiaError::Conflict("inventaire préexistant déjà enregistré".to_owned())
            }
            other => other,
        })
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

/// Étiquette stable de l'état d'inventaire (rapports JSON et messages d'erreur ;
/// le jeton n'est jamais imprimé).
pub fn state_label(state: &PreexistingState) -> &'static str {
    match state {
        PreexistingState::Unknown => "unknown",
        PreexistingState::Absent => "absent",
        PreexistingState::Present(_) => "present",
    }
}

/// Instantané du contexte confirmé au démarrage de N1 : l'état d'inventaire
/// chargé et le rapport de détection capturés au MÊME instant. `run_n1` le
/// revalide à l'instant de chaque lancement — la comparaison ferme la course
/// TOCTOU entre la confirmation et le spawn effectif.
#[derive(Debug, Clone)]
pub struct ConfirmedContext {
    pub preexisting: PreexistingState,
    pub detection: DetectionReport,
}

/// Garde de lancement N1 : l'instantané confirmé au démarrage (`confirmed`)
/// et le reluteur qui reconstruit le contexte à l'instant du lancement
/// (`revalidate`) — une seule entité conceptuelle, passée en UN paramètre.
pub struct LaunchGuard<R> {
    pub confirmed: ConfirmedContext,
    pub revalidate: R,
}

/// Revalidation avant lancement : le contexte relu doit correspondre à
/// l'instantané confirmé. Champs comparés — les seuls déterministes de
/// `DetectionReport` :
///
/// - inventaire : `PreexistingState` entier (`Absent`/`Unknown` exacts ;
///   `Present` avec le MÊME jeton — un autre instantané de surfaces est une
///   autre session) ;
/// - `compositor` : le compositeur confirmé ;
/// - `session_type` : `XDG_SESSION_TYPE` (égalité exacte des `Option`) ;
/// - `bedrock` ;
/// - `evidence["wayland_display"]` : présence du socket — la VALEUR du socket
///   n'est jamais recopiée dans le rapport (règle de confidentialité de la
///   détection), présence + compositeur sont le contrat ;
/// - `evidence["compositor_version"]` : une version confirmée exige une
///   version relue IDENTIQUE (`Some` confirmé ⇒ `Some` égal relu ; `None`
///   confirmé n'a rien confirmé et n'exige rien).
///
/// Non comparés : `format` et `detected_at_unix` (horodatages), `capabilities`
/// et `evidence["wayland_protocols"]`/`["wayland_outputs"]` (sondes
/// wayland-info à la disponibilité variable), `evidence["hyprland_instance"]`/
/// `["desktop_match"]` (dérivés de `compositor`).
///
/// Divergence ⇒ `IslansiaError::Conflict` : le lancement est refusé avant tout
/// spawn et avant toute bascule du pointeur.
pub fn revalidate_context(confirmed: &ConfirmedContext, fresh: &ConfirmedContext) -> Result<()> {
    if fresh.preexisting != confirmed.preexisting {
        return Err(IslansiaError::Conflict(format!(
            "inventaire préexistant modifié entre la confirmation et le lancement \
             (confirmé : {}, relu : {})",
            state_label(&confirmed.preexisting),
            state_label(&fresh.preexisting),
        )));
    }
    if fresh.detection.compositor != confirmed.detection.compositor {
        return Err(IslansiaError::Conflict(format!(
            "compositeur modifié entre la confirmation et le lancement \
             (confirmé : {}, relu : {})",
            confirmed.detection.compositor.as_str(),
            fresh.detection.compositor.as_str(),
        )));
    }
    if fresh.detection.session_type != confirmed.detection.session_type {
        return Err(IslansiaError::Conflict(format!(
            "type de session modifié entre la confirmation et le lancement \
             (confirmé : {:?}, relu : {:?})",
            confirmed.detection.session_type, fresh.detection.session_type,
        )));
    }
    if fresh.detection.bedrock != confirmed.detection.bedrock {
        return Err(IslansiaError::Conflict(
            "présence de bedrock modifiée entre la confirmation et le lancement".to_owned(),
        ));
    }
    let confirmed_socket = confirmed
        .detection
        .evidence
        .get("wayland_display")
        .map(String::as_str)
        .unwrap_or("absent");
    let fresh_socket = fresh
        .detection
        .evidence
        .get("wayland_display")
        .map(String::as_str)
        .unwrap_or("absent");
    if fresh_socket != confirmed_socket {
        return Err(IslansiaError::Conflict(format!(
            "socket Wayland modifié entre la confirmation et le lancement \
             (confirmé : {confirmed_socket}, relu : {fresh_socket})"
        )));
    }
    if let Some(version) = confirmed.detection.evidence.get("compositor_version") {
        if fresh
            .detection
            .evidence
            .get("compositor_version")
            .map(String::as_str)
            != Some(version.as_str())
        {
            return Err(IslansiaError::Conflict(format!(
                "version du compositeur modifiée ou introuvable au lancement \
                 (confirmée : {version})"
            )));
        }
    }
    Ok(())
}

/// Ordre imposé : configuration préexistante, dernière génération valide
/// transactionnelle (revalidation du contexte confirmé, bascule du pointeur,
/// lancement du shell depuis le payload devenu courant, sonde de readiness —
/// pointeur rétabli à l'ancien état si le shell ne devient pas prêt), puis
/// marea-plm figée seulement si le vide initial est confirmé ET que le
/// contexte revalidé correspond. Chaque lancement revalide l'instantané
/// (`revalidate`) juste avant son spawn : une divergence — inventaire muté,
/// compositeur, type de session, socket ou version changés — est un refus
/// typé AVANT toute bascule du pointeur et tout spawn.
pub fn run_n1<H, L, P, R>(
    guard: &mut LaunchGuard<R>,
    adapter: &mut dyn CompositorAdapter,
    generations: &GenerationStore,
    health_check: H,
    mut launch_recovery: L,
    frozen: &mut P,
    home: Option<&str>,
) -> N1Outcome
where
    P: ProcessControl,
    H: FnMut(&Path) -> Result<()>,
    L: FnMut(&Path) -> Result<()>,
    R: FnMut() -> ConfirmedContext,
{
    let mut attempts = Vec::new();
    if let PreexistingState::Present(token) = &guard.confirmed.preexisting {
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
    // Revalidation à l'instant du lancement (passe 44) : l'inventaire relu et
    // la détection re-parsée doivent correspondre à l'instantané confirmé. Le
    // refus typé précède la bascule : en cas de divergence, le pointeur n'a
    // jamais bougé. Sinon la transaction s'exécute : instantané du pointeur
    // avant bascule (c'est l'état auquel la transaction revient si le shell
    // lancé depuis le payload restauré n'atteint jamais la readiness). Lu
    // SANS valider la génération active (elle peut être corrompue : le
    // rollback est justement là pour la quitter) ; un pointeur illisible ou
    // absent n'a rien à rétablir.
    let attempt = revalidate_context(&guard.confirmed, &(guard.revalidate)()).and_then(|()| {
        let saved_pointer = generations.current_pointer().ok().flatten();
        match generations.rollback_with_health_check(health_check) {
            Err(error) => Err(error),
            Ok(_) => {
                let launched = match generations.current_payload() {
                    Ok(Some(payload)) => launch_recovery(&payload),
                    Ok(None) => Err(IslansiaError::InvalidState(
                        "payload de génération introuvable après rollback".to_owned(),
                    )),
                    Err(error) => Err(error),
                };
                if launched.is_err() {
                    if let Some(pointer) = saved_pointer.as_ref() {
                        // Rétablissement de contrôle : son échec ne doit pas masquer
                        // l'échec du lancement déjà enregistré.
                        let _ = generations.restore_pointer(pointer);
                    }
                }
                launched
            }
        }
    });
    if record(&mut attempts, route, attempt, home) {
        return N1Outcome::Recovered { route, attempts };
    }
    let route = FallbackRoute::FrozenMareaPlm;
    let frozen_start = match &guard.confirmed.preexisting {
        PreexistingState::Absent => revalidate_context(&guard.confirmed, &(guard.revalidate)())
            .and_then(|()| start_pair(frozen)),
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
/// snapshot système : cette action reste manuelle. `instance` est la vue
/// LECTURE SEULE du manifeste d'instance (P3-6) au moment de la cascade : le
/// rapport n'en énonce que des étiquettes (lanceur, scène, pids) — jamais les
/// chemins ni l'environnement capturé (§20.1 r.8) ; le manifeste ne devient
/// jamais une autorité de la cascade.
pub fn write_n2_report(
    path: &Path,
    attempts: &[RecoveryAttempt],
    generations: &GenerationStore,
    home: Option<&str>,
    instance: Option<&RuntimeInstance>,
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
    report.push_str("\n## Instance au moment de la cascade\n\n");
    match instance {
        Some(instance) => {
            writeln!(
                report,
                "Manifeste d'instance présent : lanceur `{}`, scène `{}`, île pid {} enregistrée, pont {}.",
                instance.launcher.label(),
                instance.scene,
                instance.pleamar.pid,
                instance
                    .pont
                    .as_ref()
                    .map(|_| "enregistré")
                    .unwrap_or("absent"),
            )
            .expect("écriture dans String");
        }
        None => report.push_str("Manifeste d'instance absent ou illisible.\n"),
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
    use crate::capability::{CapabilitySet, CompositorKind, SupportLevel};
    use crate::supervisor::{
        ProcessRole, RecoveryLevel, Supervisor, SupervisorAction, TickOutcome,
    };
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

    /// Détection de référence des tests : champs d'identité déterministes
    /// (compositeur, session, socket présent, version confirmée).
    fn detection_confirmee() -> DetectionReport {
        DetectionReport {
            format: 1,
            detected_at_unix: 0,
            compositor: CompositorKind::KdePlasma,
            session_type: Some("wayland".to_owned()),
            bedrock: false,
            capabilities: CapabilitySet::unknown(
                CompositorKind::KdePlasma,
                SupportLevel::Specified,
            ),
            evidence: BTreeMap::from([
                ("wayland_display".to_owned(), "present".to_owned()),
                ("compositor_version".to_owned(), "kwin 6.7.5".to_owned()),
            ]),
            limitations: Vec::new(),
        }
    }

    /// Contexte confirmé figé : le relecteur reconstruit à chaque appel un
    /// contexte ÉGAL (valeurs identiques, objets distincts) — aucun test qui
    /// ne porte pas sur la revalidation n'est perturbé par la passe 44.
    fn contexte(state: PreexistingState) -> LaunchGuard<impl FnMut() -> ConfirmedContext> {
        let detection = detection_confirmee();
        LaunchGuard {
            confirmed: ConfirmedContext {
                preexisting: state.clone(),
                detection: detection.clone(),
            },
            revalidate: move || ConfirmedContext {
                preexisting: state.clone(),
                detection: detection.clone(),
            },
        }
    }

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
        let mut guard = contexte(PreexistingState::Present(token));
        let outcome = run_n1(
            &mut guard,
            &mut adapter,
            &store,
            |_| panic!("aucun health check attendu"),
            |_| panic!("aucun lancement attendu"),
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
        let mut guard = contexte(PreexistingState::Present(token));
        let outcome = run_n1(
            &mut guard,
            &mut UnavailableAdapter::new(CompositorKind::KdePlasma),
            &store,
            |payload| {
                assert!(payload.join("island.plm").is_file());
                Ok(())
            },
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
        let mut guard = contexte(PreexistingState::Present(SuspensionToken {
            snapshot: snapshot(),
        }));
        let outcome = run_n1(
            &mut guard,
            &mut UnavailableAdapter::new(CompositorKind::KdePlasma),
            &store,
            |_| panic!("aucun health check attendu"),
            |_| panic!("aucun lancement attendu"),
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
        let mut guard = contexte(PreexistingState::Unknown);
        let outcome = run_n1(
            &mut guard,
            &mut UnavailableAdapter::new(CompositorKind::Unknown),
            &store,
            |_| panic!("aucun health check attendu"),
            |_| panic!("aucun lancement attendu"),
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
        let mut guard = contexte(PreexistingState::Absent);
        let outcome = run_n1(
            &mut guard,
            &mut UnavailableAdapter::new(CompositorKind::Hyprland),
            &store,
            |_| panic!("aucun health check attendu"),
            |_| panic!("aucun lancement attendu"),
            &mut frozen.clone(),
            None,
        );
        let N1Outcome::Recovered { route, attempts } = outcome else {
            panic!("roue figée attendue")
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
        let mut guard = contexte(PreexistingState::Absent);
        let outcome = run_n1(
            &mut guard,
            &mut UnavailableAdapter::new(CompositorKind::Hyprland),
            &store,
            |_| Ok(()),
            |payload| {
                assert!(payload.join("island.plm").is_file());
                Ok(())
            },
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
        let mut guard = contexte(PreexistingState::Absent);
        let outcome = run_n1(
            &mut guard,
            &mut UnavailableAdapter::new(CompositorKind::Hyprland),
            &store,
            |_| Err(IslansiaError::HealthCheck("scène refusée".to_owned())),
            |_| panic!("aucun lancement attendu"),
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
    fn shell_jamais_pret_retablit_l_ancien_pointeur_et_passe_a_la_suite() {
        let root = tempfile::tempdir().unwrap();
        let (store, previous, failing) = store_with_previous(root.path());
        let frozen = FakeProcesses::default();
        let mut payloads = Vec::new();
        let mut guard = contexte(PreexistingState::Present(SuspensionToken {
            snapshot: snapshot(),
        }));
        let outcome = run_n1(
            &mut guard,
            &mut UnavailableAdapter::new(CompositorKind::KdePlasma),
            &store,
            |_| Ok(()),
            |payload| {
                payloads.push(payload.to_path_buf());
                Err(IslansiaError::HealthCheck(
                    "readiness non atteinte".to_owned(),
                ))
            },
            &mut frozen.clone(),
            None,
        );
        let N1Outcome::Exhausted { attempts } = outcome else {
            panic!("aucune route sûre attendue")
        };
        assert_eq!(
            routes(&attempts),
            vec![
                (FallbackRoute::RestoreUserConfiguration, false),
                (FallbackRoute::RestoreLastValidGeneration, false),
                (FallbackRoute::FrozenMareaPlm, false),
            ]
        );
        assert_eq!(
            store.current().unwrap().unwrap().generation,
            failing,
            "le pointeur doit être rétabli à l'ancien état"
        );
        assert_eq!(
            payloads,
            vec![root
                .path()
                .join("generations")
                .join(&previous)
                .join("payload")]
        );
        assert!(frozen.0.borrow().spawns.is_empty());
    }

    #[test]
    fn shell_pret_sur_la_generation_precedente_termine_la_transaction() {
        let root = tempfile::tempdir().unwrap();
        let (store, previous, _) = store_with_previous(root.path());
        let frozen = FakeProcesses::default();
        let mut guard = contexte(PreexistingState::Absent);
        let outcome = run_n1(
            &mut guard,
            &mut UnavailableAdapter::new(CompositorKind::Hyprland),
            &store,
            |_| Ok(()),
            |payload| {
                assert!(payload.join("island.plm").is_file());
                Ok(())
            },
            &mut frozen.clone(),
            None,
        );
        let N1Outcome::Recovered { route, attempts } = outcome else {
            panic!("récupération attendue")
        };
        assert_eq!(route, FallbackRoute::RestoreLastValidGeneration);
        assert_eq!(routes(&attempts), vec![(route, true)]);
        assert_eq!(store.current().unwrap().unwrap().generation, previous);
        assert!(frozen.0.borrow().spawns.is_empty());
    }

    #[test]
    fn revalidation_correspondante_autorise_le_lancement_nominal() {
        let root = tempfile::tempdir().unwrap();
        let (store, previous, _) = store_with_previous(root.path());
        let mut frozen = FakeProcesses::default();
        // Le relecteur reconstruit un contexte ÉGAL mais distinct : la
        // comparaison porte sur les champs, pas sur l'identité des objets.
        let mut guard = LaunchGuard {
            confirmed: ConfirmedContext {
                preexisting: PreexistingState::Absent,
                detection: detection_confirmee(),
            },
            revalidate: || ConfirmedContext {
                preexisting: PreexistingState::Absent,
                detection: detection_confirmee(),
            },
        };
        let mut lancements = Vec::new();
        let outcome = run_n1(
            &mut guard,
            &mut UnavailableAdapter::new(CompositorKind::Hyprland),
            &store,
            |_| Ok(()),
            |payload| {
                lancements.push(payload.to_path_buf());
                Ok(())
            },
            &mut frozen,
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
        assert_eq!(lancements.len(), 1);
    }

    #[test]
    fn inventaire_mute_entre_confirmation_et_lancement_refuse_avant_toute_bascule() {
        let root = tempfile::tempdir().unwrap();
        let (store, _, failing) = store_with_previous(root.path());
        let frozen = FakeProcesses::default();
        // TOCTOU simulé : entre la confirmation (Absent) et le lancement, un
        // autre processus a suspendu les surfaces natives et enregistré
        // Present — relire l'inventaire doit refuser les deux lancements.
        let mut guard = LaunchGuard {
            confirmed: ConfirmedContext {
                preexisting: PreexistingState::Absent,
                detection: detection_confirmee(),
            },
            revalidate: || ConfirmedContext {
                preexisting: PreexistingState::Present(SuspensionToken {
                    snapshot: snapshot(),
                }),
                detection: detection_confirmee(),
            },
        };
        let outcome = run_n1(
            &mut guard,
            &mut UnavailableAdapter::new(CompositorKind::Hyprland),
            &store,
            |_| panic!("aucun health check attendu"),
            |_| panic!("aucun lancement attendu"),
            &mut frozen.clone(),
            None,
        );
        let N1Outcome::Exhausted { attempts } = outcome else {
            panic!("aucun lancement attendu après divergence d'inventaire");
        };
        assert_eq!(
            routes(&attempts),
            vec![
                (FallbackRoute::RestoreLastValidGeneration, false),
                (FallbackRoute::FrozenMareaPlm, false),
            ]
        );
        for attempt in &attempts {
            assert!(
                attempt
                    .error
                    .as_deref()
                    .unwrap_or_default()
                    .contains("inventaire préexistant modifié"),
                "{attempt:?}"
            );
        }
        // La bascule du pointeur est postérieure à la revalidation : jamais
        // touchée, même si une génération valide existait.
        assert_eq!(current(&store), Some(failing));
        assert!(frozen.0.borrow().spawns.is_empty());
    }

    #[test]
    fn environnement_mute_entre_confirmation_et_lancement_refuse_avant_tout_spawn() {
        let root = tempfile::tempdir().unwrap();
        let (store, _, failing) = store_with_previous(root.path());
        let frozen = FakeProcesses::default();
        // TOCTOU simulé : la détection re-parsée diverge de l'instantané
        // confirmé sur un champ d'identité (compositeur, socket, version).
        for (mutant, attendu) in [
            ("compositeur", "compositeur modifié"),
            ("socket", "socket Wayland modifié"),
            ("version", "version du compositeur modifiée"),
        ] {
            let mut guard = LaunchGuard {
                confirmed: ConfirmedContext {
                    preexisting: PreexistingState::Absent,
                    detection: detection_confirmee(),
                },
                revalidate: || {
                    let mut fresh = detection_confirmee();
                    match mutant {
                        "compositeur" => fresh.compositor = CompositorKind::Hyprland,
                        "socket" => {
                            fresh
                                .evidence
                                .insert("wayland_display".to_owned(), "absent".to_owned());
                        }
                        _ => {
                            fresh
                                .evidence
                                .insert("compositor_version".to_owned(), "kwin 6.8.0".to_owned());
                        }
                    }
                    ConfirmedContext {
                        preexisting: PreexistingState::Absent,
                        detection: fresh,
                    }
                },
            };
            let outcome = run_n1(
                &mut guard,
                &mut UnavailableAdapter::new(CompositorKind::Hyprland),
                &store,
                |_| panic!("aucun health check attendu : {mutant}"),
                |_| panic!("aucun lancement attendu : {mutant}"),
                &mut frozen.clone(),
                None,
            );
            let N1Outcome::Exhausted { attempts } = outcome else {
                panic!("aucun lancement attendu après divergence : {mutant}");
            };
            assert_eq!(
                routes(&attempts),
                vec![
                    (FallbackRoute::RestoreLastValidGeneration, false),
                    (FallbackRoute::FrozenMareaPlm, false),
                ],
                "{mutant}"
            );
            assert!(
                attempts[0]
                    .error
                    .as_deref()
                    .unwrap_or_default()
                    .contains(attendu),
                "{mutant} : {attempts:?}"
            );
        }
        // Pointeur intact et rien de lancé, pour chaque mutation.
        assert_eq!(current(&store), Some(failing));
        assert!(frozen.0.borrow().spawns.is_empty());
    }

    #[test]
    fn creations_concurrentes_une_seule_gagne_l_autre_est_refusee() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state/preexisting.json");
        let record = PreexistingRecord::new(&path);
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let jeton = SuspensionToken {
            snapshot: snapshot(),
        };
        // L'un enregistre un jeton, l'autre confirme le vide : la création
        // exclusive (`create_new`) fait gagner exactement une écriture, le
        // contenu relu est celui du gagnant (jamais un mélange, jamais un
        // écrasement du jeton de restauration).
        let record_a = record.clone();
        let barrier_a = barrier.clone();
        let jeton_a = jeton;
        let record_b = record.clone();
        let barrier_b = barrier;
        let handles = [
            std::thread::spawn(move || {
                barrier_a.wait();
                record_a.record_present(&jeton_a)
            }),
            std::thread::spawn(move || {
                barrier_b.wait();
                record_b.record_absent_confirmed()
            }),
        ];
        let results: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        let gagnants = results.iter().filter(|result| result.is_ok()).count();
        let conflits = results
            .iter()
            .filter(|result| matches!(result, Err(IslansiaError::Conflict(_))))
            .count();
        assert_eq!(
            gagnants, 1,
            "exactement une création exclusive : {results:?}"
        );
        assert_eq!(
            conflits, 1,
            "l'autre doit être un conflit typé : {results:?}"
        );
        match record.load() {
            PreexistingState::Absent | PreexistingState::Present(_) => {}
            autre => panic!("contenu cohérent attendu : {autre:?}"),
        }
    }

    #[test]
    fn n2_rapport_porte_les_etiquettes_du_manifeste_instance_sans_valeurs_privees() {
        let root = tempfile::tempdir().unwrap();
        let (store, _previous, _failing) = store_with_previous(root.path());
        let reports = tempfile::tempdir().unwrap();
        let path = reports.path().join("n2.md");
        let attempts = vec![RecoveryAttempt {
            route: FallbackRoute::RestoreLastValidGeneration,
            error: None,
        }];
        let manifeste = RuntimeInstance {
            format: 1,
            launcher: crate::runtime_instance::LauncherKind::Supervise,
            scene: "island.plm".to_owned(),
            stem: "island".to_owned(),
            pleamar: crate::runtime_instance::ProcessInstance {
                pid: 4242,
                start_ticks: "77".to_owned(),
                started_at_unix_ms: 1,
                binary: "/banc/exe-lu".to_owned(),
            },
            pont: None,
            socket_ipc: Some("/run/user/99/pleamar/island.sock".to_owned()),
            generation_pointer: crate::runtime_instance::GENERATION_POINTER.to_owned(),
            environment: BTreeMap::from([(
                "WAYLAND_DISPLAY".to_owned(),
                "wayland-prive-banc".to_owned(),
            )]),
        };
        let report = write_n2_report(&path, &attempts, &store, None, Some(&manifeste)).unwrap();
        for attendu in [
            "## Instance au moment de la cascade",
            "lanceur `supervise`",
            "scène `island.plm`",
            "île pid 4242 enregistrée",
            "pont absent",
        ] {
            assert!(report.contains(attendu), "{attendu} absent");
        }
        for interdit in [
            "wayland-prive-banc",
            "/run/user",
            "pleamar/island.sock",
            "/banc/exe-lu",
        ] {
            assert!(!report.contains(interdit), "fuite : {interdit}");
        }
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
        let report = write_n2_report(&path, &attempts, &store, Some("/home/alice"), None).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), report);
        for expected in [
            "aucun snapshot",
            "RESTORE.md",
            "configuration préexistante",
            "roue figée marea-plm",
            &previous,
            &failing,
            "Manifeste d'instance absent ou illisible.",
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
        let mut guard = contexte(PreexistingState::Unknown);
        let N1Outcome::Exhausted { attempts } = run_n1(
            &mut guard,
            &mut UnavailableAdapter::new(CompositorKind::KdePlasma),
            &store,
            |_| panic!("aucun health check attendu"),
            |_| panic!("aucun lancement attendu"),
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
            write_n2_report(&reports.path().join("n2.md"), &attempts, &store, None, None).unwrap();
        assert!(report.contains("Aucune génération valide."));
        assert!(frozen.0.borrow().spawns.is_empty());
    }
}
