use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const CRASH_WINDOW_MS: u64 = 30_000;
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
        assert_eq!(
            fallback_route(false, false),
            FallbackRoute::FrozenMareaPlm
        );
    }

    struct MockProcesses {
        running: BTreeMap<&'static str, bool>,
        waits: Vec<ProcessRole>,
    }

    impl ProcessControl for MockProcesses {
        fn is_running(&mut self, role: ProcessRole) -> bool {
            self.running
                .get(match role {
                    ProcessRole::Scene => "scene",
                    ProcessRole::Runtime => "runtime",
                })
                .copied()
                .unwrap_or(false)
        }

        fn terminate_and_wait(&mut self, role: ProcessRole) -> crate::Result<()> {
            self.running.insert(
                match role {
                    ProcessRole::Scene => "scene",
                    ProcessRole::Runtime => "runtime",
                },
                false,
            );
            self.waits.push(role);
            Ok(())
        }

        fn spawn(&mut self, role: ProcessRole) -> crate::Result<()> {
            self.running.insert(
                match role {
                    ProcessRole::Scene => "scene",
                    ProcessRole::Runtime => "runtime",
                },
                true,
            );
            Ok(())
        }
    }

    #[test]
    fn processus_manquant_tue_et_attend_l_autre() {
        let mut processes = MockProcesses {
            running: BTreeMap::from([("scene", true), ("runtime", false)]),
            waits: Vec::new(),
        };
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
}
