use crate::IslansiaError;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::PathBuf;
#[cfg(unix)]
use std::process::{Child, Command, Stdio};
#[cfg(unix)]
use std::time::{Duration, Instant};

/// Fenêtre glissante de comptage des crashs ; c'est aussi la durée d'une
/// période saine après laquelle la boucle de supervision remet l'historique à
/// zéro (`mark_stable`). Autorité unique de la constante : le lanceur bash et
/// les bancs ne la redéfinissent plus.
pub const CRASH_WINDOW_MS: u64 = 30_000;
const MAX_CRASHES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryLevel {
    N0,
    N1,
    N2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupervisorAction {
    Restart { delay_ms: u64 },
    EnterFallbackN1,
    EnterTtyN2,
}

#[derive(Debug, Clone)]
pub struct RecoveryMachine {
    level: RecoveryLevel,
    crashes_ms: VecDeque<u64>,
    restart_count: u32,
}

impl Default for RecoveryMachine {
    fn default() -> Self {
        Self {
            level: RecoveryLevel::N0,
            crashes_ms: VecDeque::new(),
            restart_count: 0,
        }
    }
}

impl RecoveryMachine {
    pub fn level(&self) -> RecoveryLevel {
        self.level
    }

    pub fn on_crash(&mut self, now_ms: u64) -> SupervisorAction {
        while self
            .crashes_ms
            .front()
            .map(|timestamp| now_ms.saturating_sub(*timestamp) > CRASH_WINDOW_MS)
            .unwrap_or(false)
        {
            self.crashes_ms.pop_front();
        }
        self.crashes_ms.push_back(now_ms);
        if self.crashes_ms.len() >= MAX_CRASHES {
            self.level = RecoveryLevel::N1;
            return SupervisorAction::EnterFallbackN1;
        }
        self.restart_count += 1;
        SupervisorAction::Restart {
            delay_ms: self.backoff_ms(),
        }
    }

    pub fn on_fallback_failed(&mut self) -> SupervisorAction {
        self.level = RecoveryLevel::N2;
        SupervisorAction::EnterTtyN2
    }

    pub fn on_stable_start(&mut self) {
        self.level = RecoveryLevel::N0;
        self.crashes_ms.clear();
        self.restart_count = 0;
    }

    fn backoff_ms(&self) -> u64 {
        (250_u64.saturating_mul(1_u64 << self.restart_count.min(4))).min(5_000)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackRoute {
    RestoreUserConfiguration,
    RestoreLastValidGeneration,
    FrozenMareaPlm,
}

/// La roue de secours figée ne meuble que le vide ; elle ne remplace jamais l’existant.
pub fn fallback_route(
    preexisting_configuration: bool,
    last_valid_generation: bool,
) -> FallbackRoute {
    if preexisting_configuration {
        FallbackRoute::RestoreUserConfiguration
    } else if last_valid_generation {
        FallbackRoute::RestoreLastValidGeneration
    } else {
        FallbackRoute::FrozenMareaPlm
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessRole {
    Scene,
    Runtime,
}

/// Interface de contrôle pour éviter les zombies et tester les crashs sans tuer
/// de vrais processus. Une seule paire scène/runtime est gérée.
pub trait ProcessControl {
    fn is_running(&mut self, role: ProcessRole) -> bool;
    fn terminate_and_wait(&mut self, role: ProcessRole) -> crate::Result<()>;
    fn spawn(&mut self, role: ProcessRole) -> crate::Result<()>;
}

pub fn reconcile_pair<P: ProcessControl>(
    processes: &mut P,
    recovery: &mut RecoveryMachine,
    now_ms: u64,
) -> crate::Result<Option<SupervisorAction>> {
    let scene = processes.is_running(ProcessRole::Scene);
    let runtime = processes.is_running(ProcessRole::Runtime);
    if scene && runtime {
        return Ok(None);
    }
    if scene {
        processes.terminate_and_wait(ProcessRole::Scene)?;
    }
    if runtime {
        processes.terminate_and_wait(ProcessRole::Runtime)?;
    }
    let action = recovery.on_crash(now_ms);
    Ok(Some(action))
}

/// Démarre la paire uniquement après le délai de backoff, sous le contrôle de l’appelant.
pub fn start_pair<P: ProcessControl>(processes: &mut P) -> crate::Result<()> {
    processes.spawn(ProcessRole::Runtime)?;
    if let Err(error) = processes.spawn(ProcessRole::Scene) {
        let _ = processes.terminate_and_wait(ProcessRole::Runtime);
        return Err(error);
    }
    Ok(())
}

/// Instant de démarrage d'un processus vivant (champ 22 de /proc/PID/stat) :
/// il distingue un PID réutilisé, comme le fait le lanceur. Un zombie n'est
/// plus vivant (état Z ou X).
#[cfg(unix)]
pub fn pid_start_time(pid: u32) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = stat.split(") ").nth(1)?;
    let fields = rest.split_whitespace().collect::<Vec<_>>();
    let state = fields.first().copied().unwrap_or_default();
    if state.starts_with('Z') || state.starts_with('X') {
        return None;
    }
    let start = fields.get(19)?;
    if !start.is_empty() && start.chars().all(|character| character.is_ascii_digit()) {
        Some((*start).to_owned())
    } else {
        None
    }
}

/// Termine un processus qui n'est pas notre enfant — typiquement le shell de
/// reprise N1, détaché de la CLI — en revérifiant à chaque étape que le PID
/// porte toujours l'instant de démarrage attendu : un PID réutilisé par un
/// autre programme n'est jamais signalé. SIGTERM puis SIGKILL après la grâce.
/// `Ok(true)` : le processus visé ne tourne plus (arrêté, ou déjà parti, ou
/// PID réutilisé — rien à faire) ; `Ok(false)` : il a survécu à la grâce.
#[cfg(unix)]
pub fn terminate_external(pid: u32, start_time: &str, grace: Duration) -> crate::Result<bool> {
    let toujours_le_meme = || pid_start_time(pid).as_deref() == Some(start_time);
    if !toujours_le_meme() {
        return Ok(true);
    }
    let brut = i32::try_from(pid)
        .map_err(|_| IslansiaError::InvalidState("PID hors intervalle".to_owned()))?;
    let Some(identifiant) = rustix::process::Pid::from_raw(brut) else {
        return Err(IslansiaError::InvalidState("PID invalide".to_owned()));
    };
    let _ = rustix::process::kill_process(identifiant, rustix::process::Signal::Term);
    let echeance = Instant::now() + grace;
    while Instant::now() < echeance {
        if !toujours_le_meme() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    if toujours_le_meme() {
        let _ = rustix::process::kill_process(identifiant, rustix::process::Signal::Kill);
    }
    let echeance = Instant::now() + grace;
    while Instant::now() < echeance {
        if !toujours_le_meme() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(false)
}

/// Programme et arguments d’un processus supervisé, exécutés sans shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessCommand {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub current_dir: Option<PathBuf>,
    pub env: Vec<(OsString, OsString)>,
    /// Sorties (stdout/stderr) déconnectées du parent : requis pour un processus
    /// détaché qui survivrait à son lanceur — sinon il garde les tubes ouverts
    /// et quiconque collecte la sortie du lanceur attend un EOF qui n'arrive
    /// jamais.
    pub detach_output: bool,
}

impl ProcessCommand {
    pub fn new<P, I, A>(program: P, args: I) -> Self
    where
        P: Into<PathBuf>,
        I: IntoIterator<Item = A>,
        A: Into<OsString>,
    {
        Self {
            program: program.into(),
            args: args.into_iter().map(Into::into).collect(),
            current_dir: None,
            env: Vec::new(),
            detach_output: false,
        }
    }

    pub fn current_dir(mut self, directory: impl Into<PathBuf>) -> Self {
        self.current_dir = Some(directory.into());
        self
    }

    pub fn env(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    pub fn detach_output(mut self) -> Self {
        self.detach_output = true;
        self
    }

    #[cfg(unix)]
    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(&self.args)
            .envs(self.env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::null());
        if self.detach_output {
            command.stdout(Stdio::null()).stderr(Stdio::null());
        }
        if let Some(directory) = &self.current_dir {
            command.current_dir(directory);
        }
        command
    }
}

/// Une seule paire runtime/scène en processus enfants. Seuls des enfants non
/// encore récoltés sont signalés : leur PID ne peut pas avoir été réutilisé.
#[cfg(unix)]
#[derive(Debug)]
pub struct ChildProcesses {
    runtime: ProcessCommand,
    scene: ProcessCommand,
    grace: Duration,
    runtime_child: Option<Child>,
    scene_child: Option<Child>,
}

#[cfg(unix)]
impl ChildProcesses {
    /// `grace` sépare SIGTERM de SIGKILL lors d’un arrêt.
    pub fn new(runtime: ProcessCommand, scene: ProcessCommand, grace: Duration) -> Self {
        Self {
            runtime,
            scene,
            grace,
            runtime_child: None,
            scene_child: None,
        }
    }

    pub fn pid(&self, role: ProcessRole) -> Option<u32> {
        match role {
            ProcessRole::Runtime => self.runtime_child.as_ref(),
            ProcessRole::Scene => self.scene_child.as_ref(),
        }
        .map(Child::id)
    }

    fn slot(&mut self, role: ProcessRole) -> &mut Option<Child> {
        match role {
            ProcessRole::Runtime => &mut self.runtime_child,
            ProcessRole::Scene => &mut self.scene_child,
        }
    }
}

#[cfg(unix)]
fn stop_child(mut child: Child, grace: Duration) -> std::io::Result<()> {
    if child.try_wait()?.is_some() {
        return Ok(());
    }
    let _ = rustix::process::kill_process(
        rustix::process::Pid::from_child(&child),
        rustix::process::Signal::Term,
    );
    let deadline = Instant::now() + grace;
    while Instant::now() < deadline {
        if child.try_wait()?.is_some() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    child.kill()?;
    child.wait().map(|_| ())
}

#[cfg(unix)]
impl ProcessControl for ChildProcesses {
    fn is_running(&mut self, role: ProcessRole) -> bool {
        let slot = self.slot(role);
        let running = match slot {
            Some(child) => match child.try_wait() {
                Ok(None) => true,
                Ok(Some(_)) => false,
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    false
                }
            },
            None => false,
        };
        if !running {
            *slot = None;
        }
        running
    }

    fn terminate_and_wait(&mut self, role: ProcessRole) -> crate::Result<()> {
        let grace = self.grace;
        match self.slot(role).take() {
            Some(child) => Ok(stop_child(child, grace)?),
            None => Ok(()),
        }
    }

    fn spawn(&mut self, role: ProcessRole) -> crate::Result<()> {
        if self.is_running(role) {
            return Err(IslansiaError::Conflict(
                "processus supervisé déjà lancé".to_owned(),
            ));
        }
        let command = match role {
            ProcessRole::Runtime => &self.runtime,
            ProcessRole::Scene => &self.scene,
        };
        let child = command.command().spawn()?;
        *self.slot(role) = Some(child);
        Ok(())
    }
}

#[cfg(unix)]
impl Drop for ChildProcesses {
    fn drop(&mut self) {
        let _ = self.terminate_and_wait(ProcessRole::Scene);
        let _ = self.terminate_and_wait(ProcessRole::Runtime);
    }
}

/// pleamar exécute sa scène dans son propre processus : la paire runtime/scène y est un
/// seul enfant, et la scène n’existe que tant qu’il tourne.
#[cfg(unix)]
#[derive(Debug)]
pub struct SingleProcess {
    command: ProcessCommand,
    grace: Duration,
    child: Option<Child>,
    last_exit: Option<std::process::ExitStatus>,
}

#[cfg(unix)]
impl SingleProcess {
    /// `grace` sépare SIGTERM de SIGKILL lors d’un arrêt.
    pub fn new(command: ProcessCommand, grace: Duration) -> Self {
        Self {
            command,
            grace,
            child: None,
            last_exit: None,
        }
    }

    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }

    /// Statut du dernier processus terminé de lui-même, relevé par `is_running`.
    pub fn last_exit(&self) -> Option<std::process::ExitStatus> {
        self.last_exit
    }
}

#[cfg(unix)]
impl ProcessControl for SingleProcess {
    fn is_running(&mut self, _: ProcessRole) -> bool {
        let running = match &mut self.child {
            Some(child) => match child.try_wait() {
                Ok(None) => true,
                Ok(Some(status)) => {
                    self.last_exit = Some(status);
                    false
                }
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    false
                }
            },
            None => false,
        };
        if !running {
            self.child = None;
        }
        running
    }

    fn terminate_and_wait(&mut self, _: ProcessRole) -> crate::Result<()> {
        match self.child.take() {
            Some(child) => Ok(stop_child(child, self.grace)?),
            None => Ok(()),
        }
    }

    fn spawn(&mut self, role: ProcessRole) -> crate::Result<()> {
        let running = self.is_running(role);
        match role {
            ProcessRole::Runtime if running => Err(IslansiaError::Conflict(
                "processus supervisé déjà lancé".to_owned(),
            )),
            ProcessRole::Runtime => {
                self.child = Some(self.command.command().spawn()?);
                Ok(())
            }
            ProcessRole::Scene if running => Ok(()),
            ProcessRole::Scene => Err(IslansiaError::InvalidState(
                "scène sans son runtime".to_owned(),
            )),
        }
    }
}

#[cfg(unix)]
impl Drop for SingleProcess {
    fn drop(&mut self) {
        let _ = self.terminate_and_wait(ProcessRole::Runtime);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickOutcome {
    Healthy,
    Waiting { restart_at_ms: u64 },
    Restarted,
    Fallback(RecoveryLevel),
}

/// Applique le backoff de `reconcile_pair` : aucun `start_pair` avant l’échéance,
/// et plus aucune relance une fois N1 ou N2 atteint.
#[derive(Debug)]
pub struct Supervisor<P: ProcessControl> {
    processes: P,
    recovery: RecoveryMachine,
    restart_at_ms: Option<u64>,
    last_start_error: Option<String>,
}

impl<P: ProcessControl> Supervisor<P> {
    pub fn new(processes: P) -> Self {
        Self {
            processes,
            recovery: RecoveryMachine::default(),
            restart_at_ms: None,
            last_start_error: None,
        }
    }

    pub fn start(&mut self) -> crate::Result<()> {
        start_pair(&mut self.processes)
    }

    /// Un lancement qui échoue compte comme un crash.
    pub fn tick(&mut self, now_ms: u64) -> crate::Result<TickOutcome> {
        if self.recovery.level() != RecoveryLevel::N0 {
            return Ok(TickOutcome::Fallback(self.recovery.level()));
        }
        if let Some(restart_at_ms) = self.restart_at_ms {
            if now_ms < restart_at_ms {
                return Ok(TickOutcome::Waiting { restart_at_ms });
            }
            self.restart_at_ms = None;
            return Ok(match start_pair(&mut self.processes) {
                Ok(()) => {
                    self.last_start_error = None;
                    TickOutcome::Restarted
                }
                Err(error) => {
                    self.last_start_error = Some(error.to_string());
                    let action = self.recovery.on_crash(now_ms);
                    self.schedule(action, now_ms)
                }
            });
        }
        Ok(
            match reconcile_pair(&mut self.processes, &mut self.recovery, now_ms)? {
                None => TickOutcome::Healthy,
                Some(action) => self.schedule(action, now_ms),
            },
        )
    }

    pub fn fallback_failed(&mut self) -> SupervisorAction {
        self.restart_at_ms = None;
        self.recovery.on_fallback_failed()
    }

    pub fn mark_stable(&mut self) {
        self.recovery.on_stable_start();
    }

    pub fn level(&self) -> RecoveryLevel {
        self.recovery.level()
    }

    pub fn last_start_error(&self) -> Option<&str> {
        self.last_start_error.as_deref()
    }

    pub fn processes(&self) -> &P {
        &self.processes
    }

    /// Accès muable aux processus gérés : le superviseur de la CLI arrête
    /// lui-même une instance jamais prête avant de la compter comme un crash.
    pub fn processes_mut(&mut self) -> &mut P {
        &mut self.processes
    }

    fn schedule(&mut self, action: SupervisorAction, now_ms: u64) -> TickOutcome {
        match action {
            SupervisorAction::Restart { delay_ms } => {
                let restart_at_ms = now_ms.saturating_add(delay_ms);
                self.restart_at_ms = Some(restart_at_ms);
                TickOutcome::Waiting { restart_at_ms }
            }
            SupervisorAction::EnterFallbackN1 => TickOutcome::Fallback(RecoveryLevel::N1),
            SupervisorAction::EnterTtyN2 => TickOutcome::Fallback(RecoveryLevel::N2),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn trois_crashs_en_trente_secondes_passent_a_n1() {
        let mut machine = RecoveryMachine::default();
        assert!(matches!(
            machine.on_crash(1_000),
            SupervisorAction::Restart { delay_ms: 500 }
        ));
        assert!(matches!(
            machine.on_crash(2_000),
            SupervisorAction::Restart { delay_ms: 1_000 }
        ));
        assert_eq!(machine.on_crash(3_000), SupervisorAction::EnterFallbackN1);
        assert_eq!(machine.level(), RecoveryLevel::N1);
        assert_eq!(machine.on_fallback_failed(), SupervisorAction::EnterTtyN2);
    }

    #[test]
    fn fenetre_de_crash_bornee_et_backoff_borne() {
        let mut machine = RecoveryMachine::default();
        machine.on_crash(1);
        machine.on_crash(2);
        assert!(matches!(
            machine.on_crash(40_000),
            SupervisorAction::Restart { .. }
        ));
        assert_eq!(machine.level(), RecoveryLevel::N0);
        for value in 1..20 {
            if let SupervisorAction::Restart { delay_ms } = machine.on_crash(50_000 + value) {
                assert!(delay_ms <= 5_000);
            }
        }
    }

    #[test]
    fn restauration_prioritaire_et_marea_seulement_dans_le_vide() {
        assert_eq!(
            fallback_route(true, true),
            FallbackRoute::RestoreUserConfiguration
        );
        assert_eq!(
            fallback_route(false, true),
            FallbackRoute::RestoreLastValidGeneration
        );
        assert_eq!(fallback_route(false, false), FallbackRoute::FrozenMareaPlm);
    }

    struct MockProcesses {
        running: BTreeMap<&'static str, bool>,
        waits: Vec<ProcessRole>,
        spawns: Vec<ProcessRole>,
        refused: Option<ProcessRole>,
    }

    impl MockProcesses {
        fn new(scene: bool, runtime: bool) -> Self {
            Self {
                running: BTreeMap::from([("scene", scene), ("runtime", runtime)]),
                waits: Vec::new(),
                spawns: Vec::new(),
                refused: None,
            }
        }
    }

    fn name(role: ProcessRole) -> &'static str {
        match role {
            ProcessRole::Scene => "scene",
            ProcessRole::Runtime => "runtime",
        }
    }

    impl ProcessControl for MockProcesses {
        fn is_running(&mut self, role: ProcessRole) -> bool {
            self.running.get(name(role)).copied().unwrap_or(false)
        }

        fn terminate_and_wait(&mut self, role: ProcessRole) -> crate::Result<()> {
            self.running.insert(name(role), false);
            self.waits.push(role);
            Ok(())
        }

        fn spawn(&mut self, role: ProcessRole) -> crate::Result<()> {
            if self.refused == Some(role) {
                return Err(IslansiaError::InvalidState("lancement refusé".to_owned()));
            }
            self.running.insert(name(role), true);
            self.spawns.push(role);
            Ok(())
        }
    }

    #[test]
    fn le_redemarrage_attend_l_echeance_du_backoff() {
        let mut supervisor = Supervisor::new(MockProcesses::new(true, true));
        assert_eq!(supervisor.tick(500).unwrap(), TickOutcome::Healthy);
        supervisor.processes.running.insert("scene", false);
        assert_eq!(
            supervisor.tick(1_000).unwrap(),
            TickOutcome::Waiting {
                restart_at_ms: 1_500
            }
        );
        assert_eq!(supervisor.processes.waits, vec![ProcessRole::Runtime]);
        assert_eq!(
            supervisor.tick(1_499).unwrap(),
            TickOutcome::Waiting {
                restart_at_ms: 1_500
            }
        );
        assert!(supervisor.processes.spawns.is_empty());
        assert_eq!(supervisor.tick(1_500).unwrap(), TickOutcome::Restarted);
        assert_eq!(
            supervisor.processes.spawns,
            vec![ProcessRole::Runtime, ProcessRole::Scene]
        );
        assert_eq!(supervisor.tick(1_600).unwrap(), TickOutcome::Healthy);
    }

    #[test]
    fn trois_crashs_rapides_arretent_les_relances_en_n1_puis_n2() {
        let mut supervisor = Supervisor::new(MockProcesses::new(true, true));
        let mut now = 1_000;
        for _ in 0..2 {
            supervisor.processes.running.insert("scene", false);
            let TickOutcome::Waiting { restart_at_ms } = supervisor.tick(now).unwrap() else {
                panic!("relance attendue");
            };
            now = restart_at_ms;
            assert_eq!(supervisor.tick(now).unwrap(), TickOutcome::Restarted);
            now += 100;
        }
        supervisor.processes.running.insert("scene", false);
        assert_eq!(
            supervisor.tick(now).unwrap(),
            TickOutcome::Fallback(RecoveryLevel::N1)
        );
        let spawns = supervisor.processes.spawns.len();
        assert_eq!(
            supervisor.tick(now + 60_000).unwrap(),
            TickOutcome::Fallback(RecoveryLevel::N1)
        );
        assert_eq!(supervisor.processes.spawns.len(), spawns);
        assert!(!supervisor.processes.is_running(ProcessRole::Runtime));
        assert_eq!(supervisor.fallback_failed(), SupervisorAction::EnterTtyN2);
        assert_eq!(
            supervisor.tick(now + 61_000).unwrap(),
            TickOutcome::Fallback(RecoveryLevel::N2)
        );
    }

    #[test]
    fn echec_de_lancement_compte_comme_un_crash_et_arrete_le_runtime() {
        let mut processes = MockProcesses::new(false, false);
        processes.refused = Some(ProcessRole::Scene);
        let mut supervisor = Supervisor::new(processes);
        assert!(supervisor.start().is_err());
        assert_eq!(supervisor.processes.waits, vec![ProcessRole::Runtime]);
        let mut now = 1_000;
        let mut outcome = supervisor.tick(now).unwrap();
        while let TickOutcome::Waiting { restart_at_ms } = outcome {
            now = restart_at_ms;
            outcome = supervisor.tick(now).unwrap();
        }
        assert_eq!(outcome, TickOutcome::Fallback(RecoveryLevel::N1));
        assert_eq!(
            supervisor.last_start_error(),
            Some("état invalide: lancement refusé")
        );
        assert!(!supervisor.processes.is_running(ProcessRole::Runtime));
    }

    #[test]
    fn cinquante_tick_rapides_n_engendrent_pas_de_boucle_de_redemarrage() {
        // Plus de 40 redémarrages par seconde indiquerait un bug :
        // le backoff minimal (250 ms entre redémarrages effectifs) doit
        // limiter la cadence bien en deçà.
        let mut supervisor = Supervisor::new(MockProcesses::new(true, true));
        let mut restarts = 0u32;
        let mut now = 0u64;
        for _ in 0..50 {
            supervisor.processes.running.insert("scene", false);
            match supervisor.tick(now).unwrap() {
                TickOutcome::Waiting { restart_at_ms } => {
                    now = restart_at_ms;
                }
                TickOutcome::Restarted => {
                    restarts += 1;
                    now += 1;
                }
                TickOutcome::Fallback(_) => break,
                TickOutcome::Healthy => unreachable!("la scène est tombée"),
            }
        }
        assert!(
            restarts <= 2,
            "boucle de redémarrage rapide : {restarts} relances en 50 ticks"
        );
        // Après 2 crashs en rafale le troisième déclenche N1 (MAX_CRASHES=3
        // dans la fenêtre de 30 s) : aucun tick ne devrait redémarrer au-delà.
        assert_eq!(
            supervisor.tick(now + 60_000).unwrap(),
            TickOutcome::Fallback(RecoveryLevel::N1)
        );
    }

    #[test]
    fn mille_ticks_sains_ne_produisent_jamais_n1() {
        let mut supervisor = Supervisor::new(MockProcesses::new(true, true));
        for tick in 0..1000u64 {
            let outcome = supervisor.tick(tick).unwrap();
            assert_eq!(outcome, TickOutcome::Healthy);
        }
        assert_eq!(supervisor.level(), RecoveryLevel::N0);
    }

    #[test]
    fn processus_manquant_tue_et_attend_l_autre() {
        let mut processes = MockProcesses::new(true, false);
        let mut recovery = RecoveryMachine::default();
        let action = reconcile_pair(&mut processes, &mut recovery, 1_000).unwrap();
        assert!(matches!(action, Some(SupervisorAction::Restart { .. })));
        assert_eq!(processes.waits, vec![ProcessRole::Scene]);
        assert!(!processes.is_running(ProcessRole::Scene));
        assert!(!processes.is_running(ProcessRole::Runtime));
        start_pair(&mut processes).unwrap();
        assert!(processes.is_running(ProcessRole::Scene));
        assert!(processes.is_running(ProcessRole::Runtime));
    }

    #[cfg(unix)]
    mod processus_reels {
        use super::super::*;
        use std::sync::{Mutex, MutexGuard};

        static SERIE: Mutex<()> = Mutex::new(());

        /// « Aucun enfant » n’est vérifiable que si un seul test lance des processus.
        fn serie() -> MutexGuard<'static, ()> {
            SERIE.lock().unwrap_or_else(|poison| poison.into_inner())
        }

        fn sleep(seconds: &str) -> ProcessCommand {
            ProcessCommand::new("sleep", [seconds])
        }

        /// Enfants directs du processus de test, vivants ou zombies.
        fn enfants() -> Vec<String> {
            let me = std::process::id().to_string();
            std::fs::read_dir("/proc")
                .unwrap()
                .filter_map(|entry| {
                    let pid = entry.ok()?.file_name().into_string().ok()?;
                    pid.parse::<u32>().ok()?;
                    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
                    let field = |name: &str| {
                        status
                            .lines()
                            .find_map(|line| line.strip_prefix(name))
                            .map(str::trim)
                            .unwrap_or("")
                            .to_owned()
                    };
                    (field("PPid:") == me).then(|| format!("{pid} {}", field("State:")))
                })
                .collect()
        }

        fn attendre<F: FnMut() -> bool>(mut condition: F) {
            let deadline = Instant::now() + Duration::from_secs(10);
            while !condition() {
                assert!(Instant::now() < deadline, "délai dépassé");
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        fn existe(pid: u32) -> bool {
            std::path::Path::new(&format!("/proc/{pid}")).exists()
        }

        #[test]
        fn scene_morte_runtime_arrete_recolte_et_relance_apres_backoff() {
            let _serie = serie();
            let processes = ChildProcesses::new(sleep("30"), sleep("0.1"), Duration::from_secs(2));
            let mut supervisor = Supervisor::new(processes);
            supervisor.start().unwrap();
            let runtime = supervisor.processes.pid(ProcessRole::Runtime).unwrap();
            attendre(|| !supervisor.processes.is_running(ProcessRole::Scene));
            assert_eq!(
                supervisor.tick(1_000).unwrap(),
                TickOutcome::Waiting {
                    restart_at_ms: 1_500
                }
            );
            assert!(!existe(runtime));
            assert!(enfants().is_empty(), "{:?}", enfants());
            assert_eq!(
                supervisor.tick(1_200).unwrap(),
                TickOutcome::Waiting {
                    restart_at_ms: 1_500
                }
            );
            assert_eq!(supervisor.processes().pid(ProcessRole::Runtime), None);
            assert_eq!(supervisor.tick(1_500).unwrap(), TickOutcome::Restarted);
            assert!(supervisor.processes().pid(ProcessRole::Runtime).is_some());
            drop(supervisor);
            assert!(enfants().is_empty(), "{:?}", enfants());
        }

        #[test]
        fn echec_de_lancement_de_la_scene_arrete_et_recolte_le_runtime() {
            let _serie = serie();
            let absent = ProcessCommand::new("/chemin/inexistant/pleamar", ["scene.plm"]);
            let mut processes = ChildProcesses::new(sleep("30"), absent, Duration::from_secs(2));
            let message = start_pair(&mut processes).unwrap_err().to_string();
            assert!(!message.contains("/chemin/inexistant"), "{message}");
            assert_eq!(processes.pid(ProcessRole::Runtime), None);
            attendre(|| enfants().is_empty());
            assert!(enfants().is_empty(), "{:?}", enfants());
        }

        #[test]
        fn sigterm_ignore_puis_sigkill_apres_le_delai_de_grace() {
            let _serie = serie();
            let ignore_term = ProcessCommand::new("sh", ["-c", "trap '' TERM; exec sleep 30"]);
            let mut processes =
                ChildProcesses::new(ignore_term, sleep("30"), Duration::from_millis(300));
            processes.spawn(ProcessRole::Runtime).unwrap();
            let pid = processes.pid(ProcessRole::Runtime).unwrap();
            attendre(|| {
                std::fs::read(format!("/proc/{pid}/cmdline"))
                    .map(|cmdline| cmdline.starts_with(b"sleep\0"))
                    .unwrap_or(false)
            });
            let start = Instant::now();
            processes.terminate_and_wait(ProcessRole::Runtime).unwrap();
            assert!(start.elapsed() >= Duration::from_millis(300));
            assert!(!existe(pid));
            assert!(enfants().is_empty(), "{:?}", enfants());
        }

        #[test]
        fn une_seule_paire_et_aucun_orphelin_a_la_fin() {
            let _serie = serie();
            let mut processes =
                ChildProcesses::new(sleep("30"), sleep("30"), Duration::from_secs(2));
            start_pair(&mut processes).unwrap();
            let runtime = processes.pid(ProcessRole::Runtime);
            assert!(matches!(
                processes.spawn(ProcessRole::Runtime),
                Err(IslansiaError::Conflict(_))
            ));
            assert_eq!(processes.pid(ProcessRole::Runtime), runtime);
            assert_eq!(enfants().len(), 2, "{:?}", enfants());
            drop(processes);
            assert!(enfants().is_empty(), "{:?}", enfants());
        }

        #[test]
        fn processus_unique_porte_runtime_et_scene() {
            let _serie = serie();
            let mut process = SingleProcess::new(sleep("30"), Duration::from_secs(2));
            assert!(matches!(
                process.spawn(ProcessRole::Scene),
                Err(IslansiaError::InvalidState(_))
            ));
            start_pair(&mut process).unwrap();
            let pid = process.pid().unwrap();
            assert!(process.is_running(ProcessRole::Runtime));
            assert!(process.is_running(ProcessRole::Scene));
            assert!(matches!(
                process.spawn(ProcessRole::Runtime),
                Err(IslansiaError::Conflict(_))
            ));
            assert_eq!(enfants().len(), 1, "{:?}", enfants());
            process.terminate_and_wait(ProcessRole::Scene).unwrap();
            assert!(!existe(pid));
            assert!(!process.is_running(ProcessRole::Runtime));
            assert!(enfants().is_empty(), "{:?}", enfants());
        }

        #[test]
        fn processus_unique_mort_compte_comme_un_crash_puis_relance() {
            let _serie = serie();
            let mut supervisor =
                Supervisor::new(SingleProcess::new(sleep("0.1"), Duration::from_secs(2)));
            supervisor.start().unwrap();
            attendre(|| !supervisor.processes.is_running(ProcessRole::Runtime));
            assert_eq!(
                supervisor
                    .processes()
                    .last_exit()
                    .map(|status| status.success()),
                Some(true)
            );
            assert_eq!(
                supervisor.tick(1_000).unwrap(),
                TickOutcome::Waiting {
                    restart_at_ms: 1_500
                }
            );
            assert_eq!(supervisor.tick(1_500).unwrap(), TickOutcome::Restarted);
            assert!(supervisor.processes().pid().is_some());
            drop(supervisor);
            assert!(enfants().is_empty(), "{:?}", enfants());
        }

        #[test]
        fn processus_unique_avec_dossier_et_environnement() {
            let _serie = serie();
            let dossier = tempfile::tempdir().unwrap();
            let commande = ProcessCommand::new(
                "sh",
                [
                    "-c",
                    "pwd -P > sortie; printf '%s' \"$ISLANSIA_ESSAI\" >> sortie",
                ],
            )
            .current_dir(dossier.path())
            .env("ISLANSIA_ESSAI", "valeur");
            let mut process = SingleProcess::new(commande, Duration::from_secs(2));
            start_pair(&mut process).unwrap();
            attendre(|| !process.is_running(ProcessRole::Runtime));
            let sortie = std::fs::read_to_string(dossier.path().join("sortie")).unwrap();
            let attendu = dossier.path().canonicalize().unwrap();
            assert_eq!(sortie, format!("{}\nvaleur", attendu.display()));
            assert!(enfants().is_empty(), "{:?}", enfants());
        }

        #[test]
        fn processus_externe_termine_apres_sa_grace() {
            let _serie = serie();
            let mut externe = Command::new("sleep").arg("30").spawn().unwrap();
            let pid = externe.id();
            let start = pid_start_time(pid).unwrap();
            assert!(terminate_external(pid, &start, Duration::from_millis(200)).unwrap());
            let _ = externe.wait();
            assert!(!existe(pid));
            assert!(enfants().is_empty(), "{:?}", enfants());
        }

        #[test]
        fn processus_externe_epargne_si_l_instant_de_demarrage_ne_correspond_pas() {
            let _serie = serie();
            let mut externe = Command::new("sleep").arg("30").spawn().unwrap();
            let pid = externe.id();
            assert!(terminate_external(pid, "123456789", Duration::from_millis(50)).unwrap());
            std::thread::sleep(Duration::from_millis(100));
            assert!(
                existe(pid),
                "le PID réutilisé présumé n'aurait pas dû être signalé"
            );
            let _ = externe.kill();
            let _ = externe.wait();
            assert!(enfants().is_empty(), "{:?}", enfants());
        }

        #[test]
        fn instant_de_demarrage_du_processus_courant_est_stable() {
            let _serie = serie();
            let premier = pid_start_time(std::process::id()).unwrap();
            assert!(
                !premier.is_empty() && premier.chars().all(|c| c.is_ascii_digit()),
                "{premier}"
            );
            assert_eq!(pid_start_time(std::process::id()), Some(premier));
            assert_eq!(pid_start_time(u32::MAX), None);
        }
    }
}
