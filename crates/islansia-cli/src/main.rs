use clap::{Parser, Subcommand};
use islansia_core::adapter_factory;
use islansia_core::config::IslansiaConfig;
use islansia_core::detection::DetectionReport;
use islansia_core::generation::GenerationStore;
use islansia_core::runtime_instance::{
    LauncherKind, ManifestState, PontInstance, ProcessInstance, RuntimeInstance, INSTANCE_FILE,
};
use islansia_core::safe_mode::{
    detect_preexisting_shells, run_n1, state_label, write_n2_report, ConfirmedContext, LaunchGuard,
    N1Outcome, PreexistingRecord, RecoveryAttempt,
};
use islansia_core::supervisor::{
    pid_start_time, start_pair, FallbackRoute, ProcessCommand, ProcessControl, ProcessRole,
    SingleProcess,
};
use islansia_core::IslansiaError;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

mod debug_report;
mod supervise;

const PREEXISTING_FILE: &str = "preexisting.json";
const N2_REPORT_FILE: &str = "n2-report.md";
pub(crate) const N2_EXIT_CODE: i32 = 4;

#[derive(Debug, Parser)]
#[clap(
    name = "islansia",
    version,
    about = "Commandes de diagnostic non destructives d’Islansia"
)]
struct Cli {
    #[clap(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Détecte la session sans prétendre sonder les protocoles natifs.
    Detect,
    /// Valide et migre en mémoire une configuration, sans l’écrire.
    CheckConfig { path: PathBuf },
    /// Affiche la configuration par défaut sur stdout.
    DefaultConfig,
    /// Inventaire de l’existant, préalable à toute roue de secours.
    #[clap(subcommand)]
    Inventory(Inventory),
    /// Sonde les adaptateurs natifs (IPC Hyprland, D-Bus KWin) et affiche un diagnostic.
    Doctor,
    /// Rapport de diagnostic Super+B : versions, capacités détectées et journaux
    /// techniques filtrés, en markdown sur stdout (copie 0600 dans l'état).
    DebugReport,
    /// Active le workspace natif identifié par {id} si le compositeur le permet.
    FocusWorkspace { id: String },
    /// Liste les workspaces natifs si le compositeur le permet.
    ListWorkspaces,
    /// Cascade N1 (configuration préexistante, génération valide, roue figée), puis rapport N2.
    SafeMode,
    /// Supervise la scène principale : machine N0/N1/N2 unique (RecoveryMachine),
    /// readiness après chaque relance, arrêt explicite par drapeau (islansia.sh stop).
    Supervise {
        /// Dossier contenant la scène (répertoire courant de pleamar).
        #[clap(long)]
        scene_dir: PathBuf,
        /// Fichier de scène dans ce dossier (ex. island.plm).
        #[clap(long)]
        scene: PathBuf,
    },
    /// Manifeste d'instance (P3-6) : écrit/mis à jour par les lanceurs, lu
    /// en vue brute par le lanceur bash. Les records `pleamar.pid`/`pont.pid`
    /// restent l'autorité des pid ; `instance.json` n'est qu'une vue groupée.
    #[clap(subcommand)]
    Instance(Box<InstanceCommand>),
}

#[derive(Debug, Subcommand)]
enum InstanceCommand {
    /// Écrit ou met à jour le manifeste d'instance (0600, écriture atomique).
    /// L'environnement capturé est la liste fermée du noyau, lue dans
    /// l'environnement de CE processus (celui que l'île recevra).
    Write(Box<InstanceWrite>),
    /// Identités des processus du manifeste, au format des records
    /// (« pleamar pid start », « pont pid start ») : vue brute pour la
    /// réconciliation du stop — l'invocateur vérifie lui-même /proc.
    Pids,
}

/// Arguments de `islansia instance write` (boxing clippy : la variante est
/// bien plus large que `Pids`).
#[derive(Debug, clap::Args)]
struct InstanceWrite {
    /// Type de lanceur : launch | supervise | recuperation.
    #[clap(long)]
    launcher: String,
    /// Fichier de scène (ex. island.plm).
    #[clap(long)]
    scene: String,
    /// Stème de la scène (ex. island).
    #[clap(long)]
    stem: String,
    #[clap(long)]
    pleamar_pid: u32,
    /// Instant /proc du record pleamar.pid (miroir, jamais recalculé).
    #[clap(long)]
    pleamar_start: String,
    /// Instant de démarrage mural (unix ms), capturé à la naissance.
    #[clap(long)]
    pleamar_at: u64,
    #[clap(long)]
    pleamar_binary: String,
    /// Socket IPC attendu de la scène (absent : aucun écrit).
    #[clap(long)]
    socket: Option<String>,
    #[clap(long)]
    pont_pid: Option<u32>,
    #[clap(long)]
    pont_start: Option<String>,
    #[clap(long)]
    pont_at: Option<u64>,
    #[clap(long)]
    pont_binary: Option<String>,
    /// Sortie cible du pont (colors.json) — miroir du record pont.pid.
    #[clap(long)]
    pont_cible: Option<String>,
}

#[derive(Debug, Subcommand)]
enum Inventory {
    /// État enregistré et types de configuration de shell détectés.
    Status,
    /// Confirme explicitement l’absence de configuration préexistante.
    ConfirmEmpty,
}

fn run(cli: Cli) -> islansia_core::Result<i32> {
    match cli.command {
        Command::Detect => {
            println!(
                "{}",
                serde_json::to_string_pretty(&DetectionReport::detect())?
            );
        }
        Command::CheckConfig { path } => {
            let config = IslansiaConfig::load(&path)?;
            println!(
                "{}",
                serde_json::to_string(&serde_json::json!({
                    "valid": true,
                    "schema_version": config.schema_version
                }))?
            );
        }
        Command::DefaultConfig => {
            println!(
                "{}",
                serde_json::to_string_pretty(&IslansiaConfig::default())?
            );
        }
        Command::Inventory(Inventory::Status) => {
            let state = preexisting_record()?.load();
            println!(
                "{}",
                serde_json::json!({
                    "preexisting": state_label(&state),
                    "detected": detect_preexisting_shells(&config_home()?),
                })
            );
        }
        Command::Inventory(Inventory::ConfirmEmpty) => {
            let detected = detect_preexisting_shells(&config_home()?);
            if !detected.is_empty() {
                return Err(IslansiaError::Conflict(format!(
                    "configuration de shell préexistante détectée ({}) : le vide ne peut pas être confirmé",
                    detected.join(", ")
                )));
            }
            ensure_private_dir(&state_dir()?)?;
            preexisting_record()?.record_absent_confirmed()?;
            println!("{}", serde_json::json!({ "preexisting": "absent" }));
        }
        Command::Doctor => {
            let report = DetectionReport::detect();
            let adapter = adapter_factory::from_detection(&report);
            let snapshot = adapter.snapshot();
            let workspaces = adapter.workspaces();
            let summary = serde_json::json!({
                "detected": report.compositor.as_str(),
                "adapter": adapter.kind().as_str(),
                "snapshot": snapshot.as_ref().ok(),
                "workspaces_count": workspaces.as_ref().map(|list| list.len()).unwrap_or(0),
                "workspaces_error": workspaces.err().map(|e| e.to_string()),
                "snapshot_error": snapshot.err().map(|e| e.to_string()),
            });
            println!("{}", serde_json::to_string_pretty(&summary)?);
        }
        Command::DebugReport => return debug_report::run(),
        Command::FocusWorkspace { id } => {
            let report = DetectionReport::detect();
            let mut adapter = adapter_factory::from_detection(&report);
            adapter.focus_workspace(&id)?;
            println!(
                "{}",
                serde_json::to_string(&serde_json::json!({
                    "workspace": id,
                    "compositor": report.compositor.as_str(),
                    "focused": true,
                }))?
            );
        }
        Command::ListWorkspaces => {
            let report = DetectionReport::detect();
            let adapter = adapter_factory::from_detection(&report);
            let workspaces = adapter.workspaces()?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "compositor": report.compositor.as_str(),
                    "workspaces": workspaces,
                }))?
            );
        }
        Command::SafeMode => return safe_mode(),
        Command::Supervise { scene_dir, scene } => return supervise::run(&scene_dir, &scene),
        Command::Instance(command) => return instance(*command),
    }
    Ok(0)
}

/// Manifeste d'instance (P3-6) : un seul schéma (le noyau), écrit par les
/// trois écrivains (launch via ce CLI, supervise et relance N1 en Rust) et
/// lu en vue brute par le lanceur bash. Échec d'écriture = erreur typée :
/// l'appelant (launch) dégrade honnêtement sans jamais bloquer l'île.
fn instance(command: InstanceCommand) -> islansia_core::Result<i32> {
    match command {
        InstanceCommand::Write(arguments) => instance_write(*arguments),
        InstanceCommand::Pids => {
            let chemin = state_dir()?.join(INSTANCE_FILE);
            match RuntimeInstance::load(&chemin) {
                ManifestState::Present(manifeste) => {
                    println!(
                        "pleamar {} {}",
                        manifeste.pleamar.pid, manifeste.pleamar.start_ticks
                    );
                    if let Some(pont) = &manifeste.pont {
                        println!("pont {} {}", pont.pid, pont.start_ticks);
                    }
                    Ok(0)
                }
                // Absent : pas de vue (exit 1, sans sortie) — le lanceur
                // conserve alors exactement son comportement des records seuls.
                ManifestState::Absent => Ok(1),
                ManifestState::Unreadable => Err(IslansiaError::InvalidState(
                    "manifeste d'instance illisible".to_owned(),
                )),
            }
        }
    }
}

fn instance_write(arguments: InstanceWrite) -> islansia_core::Result<i32> {
    let InstanceWrite {
        launcher,
        scene,
        stem,
        pleamar_pid,
        pleamar_start,
        pleamar_at,
        pleamar_binary,
        socket,
        pont_pid,
        pont_start,
        pont_at,
        pont_binary,
        pont_cible,
    } = arguments;
    let launcher = match launcher.as_str() {
        "launch" => LauncherKind::Launch,
        "supervise" => LauncherKind::Supervise,
        "recuperation" => LauncherKind::Recuperation,
        autre => {
            return Err(IslansiaError::InvalidState(format!(
                "type de lanceur inconnu pour le manifeste ({autre})"
            )))
        }
    };
    let pont = match (pont_pid, pont_start, pont_at, pont_binary, pont_cible) {
        (Some(pid), Some(start), Some(at), Some(binary), Some(cible)) => Some(PontInstance {
            pid,
            start_ticks: start,
            started_at_unix_ms: at,
            binary,
            cible,
        }),
        (None, None, None, None, None) => None,
        _ => {
            return Err(IslansiaError::InvalidState(
                "champs du pont incomplets pour le manifeste d'instance".to_owned(),
            ))
        }
    };
    if scene.is_empty() || stem.is_empty() {
        return Err(IslansiaError::InvalidState(
            "scène ou stème vide pour le manifeste d'instance".to_owned(),
        ));
    }
    let manifeste = RuntimeInstance {
        format: 1,
        launcher,
        scene,
        stem,
        pleamar: ProcessInstance {
            pid: pleamar_pid,
            start_ticks: pleamar_start,
            started_at_unix_ms: pleamar_at,
            binary: pleamar_binary,
        },
        pont,
        socket_ipc: socket.filter(|socket| !socket.is_empty()),
        generation_pointer: islansia_core::runtime_instance::GENERATION_POINTER.to_owned(),
        environment: RuntimeInstance::capturer_environnement(),
    };
    let dossier = state_dir()?;
    ensure_private_dir(&dossier)?;
    manifeste.write(&dossier.join(INSTANCE_FILE))?;
    Ok(0)
}

fn home() -> Option<String> {
    std::env::var("HOME").ok().filter(|home| !home.is_empty())
}

fn base_dir(variable: &str, fallback: &str) -> islansia_core::Result<PathBuf> {
    std::env::var_os(variable)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| home().map(|home| PathBuf::from(home).join(fallback)))
        .ok_or_else(|| IslansiaError::InvalidState(format!("{variable} et HOME absents")))
}

pub(crate) fn state_dir() -> islansia_core::Result<PathBuf> {
    Ok(base_dir("XDG_STATE_HOME", ".local/state")?.join("islansia"))
}

fn config_home() -> islansia_core::Result<PathBuf> {
    base_dir("XDG_CONFIG_HOME", ".config")
}

fn preexisting_record() -> islansia_core::Result<PreexistingRecord> {
    Ok(PreexistingRecord::new(state_dir()?.join(PREEXISTING_FILE)))
}

pub(crate) fn ensure_private_dir(path: &Path) -> islansia_core::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    Ok(())
}

fn route_name(route: FallbackRoute) -> &'static str {
    match route {
        FallbackRoute::RestoreUserConfiguration => "restore_user_configuration",
        FallbackRoute::RestoreLastValidGeneration => "restore_last_valid_generation",
        FallbackRoute::FrozenMareaPlm => "frozen_marea_plm",
    }
}

/// Une génération candidate doit passer `pleamar --check` depuis son propre dossier.
fn scene_health_check(payload: &Path) -> islansia_core::Result<()> {
    let (scene, _) = payload_scene(payload)?;
    let status = std::process::Command::new("pleamar")
        .args(["--check", scene.as_str()])
        .current_dir(payload)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| IslansiaError::HealthCheck("pleamar absent".to_owned()))?;
    if status.success() {
        Ok(())
    } else {
        Err(IslansiaError::HealthCheck(
            "scène refusée par pleamar --check".to_owned(),
        ))
    }
}

/// La scène d'un payload : exactement un fichier `.plm` à sa racine. Son nom sert
/// à `--scene` et son stem à `--say` ; un payload sans scène ou ambigu est refusé
/// sans lancement.
fn payload_scene(payload: &Path) -> islansia_core::Result<(String, String)> {
    let entries = std::fs::read_dir(payload)
        .map_err(|_| IslansiaError::HealthCheck("payload de génération illisible".to_owned()))?;
    let mut scene = None;
    for entry in entries {
        let entry = entry.map_err(|_| {
            IslansiaError::HealthCheck("payload de génération illisible".to_owned())
        })?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".plm") || !path.is_file() {
            continue;
        }
        let stem = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        if stem.is_empty() {
            continue;
        }
        if scene.is_some() {
            return Err(IslansiaError::HealthCheck(
                "payload de génération ambigu : plusieurs scènes".to_owned(),
            ));
        }
        scene = Some((name, stem));
    }
    scene.ok_or_else(|| IslansiaError::HealthCheck("payload de génération sans scène".to_owned()))
}

pub(crate) fn ready_timeout_ms() -> u64 {
    std::env::var("ISLANSIA_READY_TIMEOUT_MS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(15_000)
}

pub(crate) fn stop_grace_ms() -> u64 {
    std::env::var("ISLANSIA_STOP_GRACE_MS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(5_000)
}

/// Le shell de récupération doit rester en marche après la sortie de cette CLI :
/// l'enregistrement PID du lanceur (même format, même emplacement) permet à
/// `islansia.sh stop` de l'arrêter.
pub(crate) fn write_pid_record(pid: u32) -> islansia_core::Result<()> {
    let start = pid_start_time(pid).ok_or_else(|| {
        IslansiaError::InvalidState("instant de démarrage du shell illisible".to_owned())
    })?;
    let directory = state_dir()?;
    ensure_private_dir(&directory)?;
    islansia_core::atomic::write(
        &directory.join("pleamar.pid"),
        format!("{pid} {start}\n").as_bytes(),
    )
}

/// Route N1 « dernière génération valide » : lance pleamar depuis le payload
/// devenu courant et sonde sa readiness via l'IPC de la scène. Succès : le shell
/// reste en marche, détaché de cette CLI (enregistrement PID écrit pour `stop`).
/// Échec : l'instance est arrêtée (SIGTERM puis SIGKILL après le délai de grâce)
/// et la transaction de `run_n1` rétablit l'ancien pointeur.
fn launch_recovery_shell(payload: &Path) -> islansia_core::Result<()> {
    let (scene, stem) = payload_scene(payload)?;
    let command = ProcessCommand::new("pleamar", ["--scene", scene.as_str(), "--no-hud"])
        .current_dir(payload)
        .env("PLEAMAR_NO_RELAUNCH", "1")
        // Sorties coupées : le shell survit à cette CLI et ne doit garder aucun
        // tube ouvert du lanceur.
        .detach_output();
    let mut process = SingleProcess::new(command, Duration::from_millis(stop_grace_ms()));
    start_pair(&mut process)?;
    let Some(pid) = process.pid() else {
        return Err(IslansiaError::HealthCheck(
            "shell de récupération sans PID".to_owned(),
        ));
    };
    // Même sonde de readiness que le superviseur : une seule autorité du contrat.
    let vivant = || process.is_running(ProcessRole::Runtime);
    match supervise::attendre_readiness(
        stem.as_str(),
        payload,
        pid,
        Duration::from_millis(ready_timeout_ms()),
        vivant,
    ) {
        supervise::Readiness::Pret => {}
        supervise::Readiness::Mort | supervise::Readiness::TempsDepasse => {
            process.terminate_and_wait(ProcessRole::Runtime)?;
            return Err(IslansiaError::HealthCheck(
                "shell de récupération jamais prêt".to_owned(),
            ));
        }
    }
    write_pid_record(pid)?;
    // P3-6 : chaque relance met à jour le manifeste d'instance (vue de
    // diagnostic, jamais une autorité du lancement — un échec d'écriture
    // n'annule pas la récupération, il est annoncé honnêtement).
    if let Err(erreur) = ecrire_manifeste_relance(&scene, &stem, pid) {
        eprintln!("islansia: manifeste d'instance non écrit : {erreur}");
    }
    // Détachement volontaire : le shell doit survivre à cette CLI. Sans Drop, le
    // child n'est jamais récolté ici ; init le réappropriera à la sortie du
    // processus de récupération.
    std::mem::forget(process);
    Ok(())
}

/// Manifeste de la relance N1 : même structure que le superviseur, marquée
/// `recuperation`. Le binaire est la vérité vivante `/proc/<pid>/exe` quand
/// elle est lisible, sinon le programme du lancement.
fn ecrire_manifeste_relance(scene: &str, stem: &str, pid: u32) -> islansia_core::Result<()> {
    let binaire = std::fs::read_link(format!("/proc/{pid}/exe"))
        .map(|chemin| chemin.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "pleamar".to_owned());
    let manifeste =
        RuntimeInstance::saisir(LauncherKind::Recuperation, scene, stem, pid, &binaire)?;
    let dossier = state_dir()?;
    ensure_private_dir(&dossier)?;
    manifeste.write(&dossier.join(INSTANCE_FILE))
}

/// Roue figée fournie explicitement par `ISLANSIA_FROZEN_PLEAMAR` et `ISLANSIA_FROZEN_MAREA` :
/// rien n’est téléchargé ni substitué quand elle manque. Elle ne se relance jamais d’elle-même
/// après une mise à jour de son binaire.
enum FrozenWheel {
    Ready(SingleProcess),
    Missing,
}

impl FrozenWheel {
    fn from_env() -> Self {
        let runtime = std::env::var_os("ISLANSIA_FROZEN_PLEAMAR").map(PathBuf::from);
        let scene = std::env::var_os("ISLANSIA_FROZEN_MAREA").map(PathBuf::from);
        let (runtime, scene) = match (runtime, scene) {
            (Some(runtime), Some(scene)) if runtime.is_file() && scene.is_file() => {
                (runtime, scene)
            }
            _ => return Self::Missing,
        };
        let (runtime, directory, name) = match (
            runtime.canonicalize(),
            scene
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty()),
            scene.file_name(),
        ) {
            (Ok(runtime), Some(directory), Some(name)) => (runtime, directory, name),
            (Ok(runtime), None, Some(name)) => (runtime, Path::new("."), name),
            _ => return Self::Missing,
        };
        let command = ProcessCommand::new(
            runtime,
            [
                OsString::from("--scene"),
                name.to_os_string(),
                OsString::from("--no-hud"),
            ],
        )
        .current_dir(directory)
        .env("PLEAMAR_NO_RELAUNCH", "1");
        Self::Ready(SingleProcess::new(command, Duration::from_secs(5)))
    }

    /// Attend la fin de la roue figée lancée par N1.
    fn wait(&mut self) -> Option<ExitStatus> {
        match self {
            Self::Ready(process) => {
                while process.is_running(ProcessRole::Runtime) {
                    std::thread::sleep(Duration::from_millis(200));
                }
                process.last_exit()
            }
            Self::Missing => None,
        }
    }
}

impl ProcessControl for FrozenWheel {
    fn is_running(&mut self, role: ProcessRole) -> bool {
        match self {
            Self::Ready(process) => process.is_running(role),
            Self::Missing => false,
        }
    }

    fn terminate_and_wait(&mut self, role: ProcessRole) -> islansia_core::Result<()> {
        match self {
            Self::Ready(process) => process.terminate_and_wait(role),
            Self::Missing => Ok(()),
        }
    }

    fn spawn(&mut self, role: ProcessRole) -> islansia_core::Result<()> {
        match self {
            Self::Ready(process) => process.spawn(role),
            Self::Missing => Err(IslansiaError::InvalidState(
                "roue figée absente : aucune substitution ne sera téléchargée".to_owned(),
            )),
        }
    }
}

/// N1 dans l’ordre du noyau, puis N2 : rapport filtré écrit en 0600 et affiché, sans
/// restauration de snapshot. Code 0 si N1 a récupéré la session, `N2_EXIT_CODE` sinon.
fn safe_mode() -> islansia_core::Result<i32> {
    let state = state_dir()?;
    ensure_private_dir(&state)?;
    let home = home();
    let record = preexisting_record()?;
    // Instantané confirmé (passe 44) : l'inventaire chargé et la détection
    // capturés au MÊME instant ; la garde de lancement porte aussi le reluteur
    // que `run_n1` invoque avant chaque spawn — refus typé si l'environnement
    // a changé (inventaire muté, compositeur, type de session, socket, version).
    let mut guard = LaunchGuard {
        confirmed: ConfirmedContext {
            preexisting: record.load(),
            detection: DetectionReport::detect(),
        },
        // Relecture à l'instant du lancement : l'inventaire est rechargé du
        // disque et la détection re-parsée — la comparaison (`revalidate_context`)
        // ferme la fenêtre entre la confirmation et le spawn effectif.
        revalidate: || ConfirmedContext {
            preexisting: record.load(),
            detection: DetectionReport::detect(),
        },
    };
    // Adaptateur natif réel : la route « configuration préexistante » tente la
    // restauration de l'existant ; une capacité manquante reste une incapacité
    // typée enregistrée dans les tentatives, jamais un succès fictif.
    let mut adapter = adapter_factory::from_detection(&guard.confirmed.detection);
    // Racine UNIQUE du store : l'annuaire d'état islansia — le store crée
    // lui-même `generations/`, `staging/`, `history/`, `current.json` et
    // `store.lock` dessous (le doublon `generations/generations` est corrigé).
    let generations = GenerationStore::new(&state);
    let mut frozen = FrozenWheel::from_env();
    let outcome = run_n1(
        &mut guard,
        &mut *adapter,
        &generations,
        scene_health_check,
        launch_recovery_shell,
        &mut frozen,
        home.as_deref(),
    );
    let attempts = match outcome {
        N1Outcome::Recovered {
            route: FallbackRoute::FrozenMareaPlm,
            mut attempts,
        } => {
            println!(
                "{}",
                serde_json::json!({
                    "level": "n1",
                    "route": route_name(FallbackRoute::FrozenMareaPlm),
                })
            );
            let status = frozen.wait();
            if status.map_or(false, |status| status.success()) {
                return Ok(0);
            }
            attempts.push(RecoveryAttempt {
                route: FallbackRoute::FrozenMareaPlm,
                error: Some(match status {
                    Some(status) => format!("roue figée arrêtée anormalement ({status})"),
                    None => "roue figée arrêtée anormalement".to_owned(),
                }),
            });
            attempts
        }
        N1Outcome::Recovered { route, .. } => {
            println!(
                "{}",
                serde_json::json!({ "level": "n1", "route": route_name(route) })
            );
            return Ok(0);
        }
        N1Outcome::Exhausted { attempts } => attempts,
    };
    // P3-6 : lecture LECTURE SEULE du manifeste d'instance pour le
    // diagnostic — le rapport N2 porte des étiquettes (lanceur, scène,
    // pids), jamais les chemins ni l'environnement capturés ; le manifeste
    // ne devient jamais une autorité de la cascade.
    let instance_etat = islansia_core::runtime_instance::RuntimeInstance::load(
        &state.join(islansia_core::runtime_instance::INSTANCE_FILE),
    );
    let instance = match &instance_etat {
        islansia_core::runtime_instance::ManifestState::Present(manifeste) => Some(manifeste),
        _ => None,
    };
    let report = write_n2_report(
        &state.join(N2_REPORT_FILE),
        &attempts,
        &generations,
        home.as_deref(),
        instance,
    )?;
    print!("{report}");
    Ok(N2_EXIT_CODE)
}

fn main() {
    match run(Cli::parse()) {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("islansia: {error}");
            std::process::exit(2);
        }
    }
}
