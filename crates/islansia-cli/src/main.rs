use clap::{Parser, Subcommand};
use islansia_core::adapter::UnavailableAdapter;
use islansia_core::adapter_factory;
use islansia_core::config::IslansiaConfig;
use islansia_core::detection::DetectionReport;
use islansia_core::generation::GenerationStore;
use islansia_core::safe_mode::{
    detect_preexisting_shells, run_n1, write_n2_report, N1Outcome, PreexistingRecord,
    PreexistingState, RecoveryAttempt,
};
use islansia_core::supervisor::{
    FallbackRoute, ProcessCommand, ProcessControl, ProcessRole, SingleProcess,
};
use islansia_core::IslansiaError;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

const PREEXISTING_FILE: &str = "preexisting.json";
const N2_REPORT_FILE: &str = "n2-report.md";
const N2_EXIT_CODE: i32 = 4;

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
    /// Active le workspace natif identifié par {id} si le compositeur le permet.
    FocusWorkspace { id: String },
    /// Liste les workspaces natifs si le compositeur le permet.
    ListWorkspaces,
    /// Cascade N1 (configuration préexistante, génération valide, roue figée), puis rapport N2.
    SafeMode,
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
    }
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

fn state_dir() -> islansia_core::Result<PathBuf> {
    Ok(base_dir("XDG_STATE_HOME", ".local/state")?.join("islansia"))
}

fn config_home() -> islansia_core::Result<PathBuf> {
    base_dir("XDG_CONFIG_HOME", ".config")
}

fn preexisting_record() -> islansia_core::Result<PreexistingRecord> {
    Ok(PreexistingRecord::new(state_dir()?.join(PREEXISTING_FILE)))
}

fn ensure_private_dir(path: &Path) -> islansia_core::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    Ok(())
}

fn state_label(state: &PreexistingState) -> &'static str {
    match state {
        PreexistingState::Unknown => "unknown",
        PreexistingState::Absent => "absent",
        PreexistingState::Present(_) => "present",
    }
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
    let status = std::process::Command::new("pleamar")
        .args(["--check", "island.plm"])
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
    let preexisting = preexisting_record()?.load();
    let mut adapter = UnavailableAdapter::new(DetectionReport::detect().compositor);
    let generations = GenerationStore::new(state.join("generations"));
    let mut frozen = FrozenWheel::from_env();
    let outcome = run_n1(
        &preexisting,
        &mut adapter,
        &generations,
        scene_health_check,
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
    let report = write_n2_report(
        &state.join(N2_REPORT_FILE),
        &attempts,
        &generations,
        home.as_deref(),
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
