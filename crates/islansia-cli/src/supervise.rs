//! Superviseur de la scène principale : LA machine N0/N1/N2 du dépôt
//! (`RecoveryMachine` de islansia-core), unique autorité de supervision. Le
//! lanceur bash délègue tout ce module via `islansia supervise`
//! (`ISLANSIA_WATCHDOG=1`) et ne réimplémente ni backoff, ni fenêtre de
//! crashs, ni cascade.
//!
//! Garanties reprises du watchdog bash historique, désormais en un seul lieu :
//! - horloge monotone (`Instant`) et crash horodaté au moment où sa mort est
//!   constatée (après l'attente), jamais au début du cycle ;
//! - readiness IPC (` pid <pid> ` + `panel N×M`, même contrat que
//!   `wait_ready` du lanceur) exigée après CHAQUE lancement : une instance
//!   qui ne compose pas est arrêtée puis comptée comme un crash ;
//! - historique remis à zéro après une période saine de la durée de la
//!   fenêtre de crashs (`mark_stable`) ;
//! - arrêt explicite : un drapeau (`supervisor.stop`) est vérifié avant
//!   chaque relance et à chaque tour de boucle ; le PID du superviseur est
//!   enregistré (`supervisor.pid`) pour que `islansia.sh stop` l'attende
//!   proprement.
//!
//! La cascade N1 reste UNIQUE : le superviseur appelle la CLI `safe-mode`
//! existante en sous-processus (exit 0 = récupéré, 4 = N2, tout autre code =
//! échec menant à N2) ; aucune machine N1 n'est dupliquée ici. Le choix du
//! sous-processus plutôt qu'un appel in-process de `run_n1` : la CLI possède
//! déjà l'état de la cascade (adaptateur, roue figée, enregistrement du shell
//! de récupération détaché) et son contrat de codes de sortie est documenté ;
//! le duplicer dans la boucle de supervision recréerait deux chemins N1.

use crate::{
    ensure_private_dir, ready_timeout_ms, state_dir, stop_grace_ms, write_pid_record, N2_EXIT_CODE,
};
use islansia_core::runtime_instance::{
    LauncherKind, ManifestState, RuntimeInstance, INSTANCE_FILE,
};
use islansia_core::supervisor::{
    pid_start_time, terminate_external, ProcessCommand, ProcessControl, ProcessRole, RecoveryLevel,
    SingleProcess, Supervisor, TickOutcome, CRASH_WINDOW_MS,
};
use islansia_core::{IslansiaError, Result};
use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

const STOP_FLAG_FILE: &str = "supervisor.stop";
const SUPERVISOR_PID_FILE: &str = "supervisor.pid";
const SHELL_PID_FILE: &str = "pleamar.pid";
const TICK_MS: u64 = 100;
const SURVEILLANCE_MS: u64 = 200;

/// Sous-commande `islansia supervise` : boucle de supervision longue durée.
pub fn run(scene_dir: &Path, scene: &Path) -> Result<i32> {
    let nom = scene
        .file_name()
        .ok_or_else(|| IslansiaError::InvalidState("scène sans nom de fichier".to_owned()))?
        .to_string_lossy()
        .into_owned();
    let stem = scene
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    if stem.is_empty() || !scene_dir.join(&nom).is_file() {
        return Err(IslansiaError::InvalidState(
            "scène principale absente".to_owned(),
        ));
    }
    let dossier_etat = state_dir()?;
    ensure_private_dir(&dossier_etat)?;
    let drapeau = dossier_etat.join(STOP_FLAG_FILE);
    let superviseur_enregistrement = dossier_etat.join(SUPERVISOR_PID_FILE);
    // Un seul superviseur : un enregistrement vivant refuse le second.
    if let Some((pid, start)) = lire_enregistrement(&superviseur_enregistrement) {
        if pid_start_time(pid).as_deref() == Some(start.as_str()) {
            return Err(IslansiaError::Conflict(
                "un superviseur est déjà actif ; utilisez islansia.sh stop".to_owned(),
            ));
        }
    }
    let moi = std::process::id();
    let mon_instant = pid_start_time(moi).ok_or_else(|| {
        IslansiaError::InvalidState("instant de démarrage du superviseur illisible".to_owned())
    })?;
    islansia_core::atomic::write(
        &superviseur_enregistrement,
        format!("{moi} {mon_instant}\n").as_bytes(),
    )?;
    let grace = Duration::from_millis(stop_grace_ms());
    let commande = ProcessCommand::new("pleamar", ["--scene", nom.as_str(), "--no-hud"])
        .current_dir(scene_dir)
        .env("PLEAMAR_NO_RELAUNCH", "1");
    let mut supervise = Supervisor::new(SingleProcess::new(commande, grace));
    let resultat = boucle(
        &mut supervise,
        &stem,
        scene_dir,
        &dossier_etat,
        &drapeau,
        grace,
    );
    retirer_enregistrement_si(&superviseur_enregistrement, moi);
    resultat
}

/// Boucle N0 : drapeau d'arrêt avant tout, relances par la machine Rust,
/// readiness après chaque lancement, cascade N1 puis plus aucune relance.
fn boucle(
    supervise: &mut Supervisor<SingleProcess>,
    stem: &str,
    dossier_scene: &Path,
    dossier_etat: &Path,
    drapeau: &Path,
    grace: Duration,
) -> Result<i32> {
    let shell_enregistrement = dossier_etat.join(SHELL_PID_FILE);
    let origine = Instant::now();
    let mut essai = 0_u32;
    let mut attendu: Option<u64> = None;
    supervise.start()?;
    essai += 1;
    let mut dernier_pid = apres_lancement(supervise, stem, dossier_scene, dossier_etat, essai)?;
    let mut dernier_evenement: Option<u64> = None;
    loop {
        if drapeau_present(drapeau) {
            eprintln!("islansia: supervise — arrêt demandé ; instance arrêtée.");
            let _ = supervise
                .processes_mut()
                .terminate_and_wait(ProcessRole::Runtime);
            if let Some(pid) = dernier_pid {
                retirer_enregistrement_si(&shell_enregistrement, pid);
                retirer_manifeste_si(dossier_etat, pid);
            }
            return Ok(0);
        }
        // Une instance constatée morte n'a plus d'enregistrement à défendre.
        if let Some(pid) = dernier_pid {
            if supervise.processes().pid().is_none() {
                retirer_enregistrement_si(&shell_enregistrement, pid);
                retirer_manifeste_si(dossier_etat, pid);
                dernier_pid = None;
            }
        }
        let maintenant = monotone_ms(origine);
        match supervise.tick(maintenant)? {
            // Niveau N0 inatteignable depuis un tick de la boucle N0 : traité
            // comme un tour sain par prudence exhaustive.
            TickOutcome::Healthy | TickOutcome::Fallback(RecoveryLevel::N0) => {
                if periode_saine_ecoulee(dernier_evenement, maintenant) {
                    supervise.mark_stable();
                    dernier_evenement = None;
                }
            }
            TickOutcome::Waiting { restart_at_ms } => {
                dernier_evenement = Some(maintenant);
                // Le délai de backoff n'est annoncé qu'une fois par relance
                // programmée : le tick répète Waiting jusqu'à l'échéance.
                if attendu != Some(restart_at_ms) {
                    eprintln!(
                        "islansia: supervise — attend {} ms avant la prochaine relance.",
                        restart_at_ms.saturating_sub(maintenant)
                    );
                    attendu = Some(restart_at_ms);
                }
            }
            TickOutcome::Restarted => {
                essai += 1;
                dernier_evenement = Some(maintenant);
                attendu = None;
                dernier_pid = apres_lancement(supervise, stem, dossier_scene, dossier_etat, essai)?;
            }
            TickOutcome::Fallback(RecoveryLevel::N1) => {
                return cascade_n1(supervise, dossier_etat, drapeau, grace);
            }
            TickOutcome::Fallback(RecoveryLevel::N2) => {
                eprintln!("islansia: supervise — passage en N2 ; aucune relance.");
                return Ok(N2_EXIT_CODE);
            }
        }
        std::thread::sleep(Duration::from_millis(TICK_MS));
    }
}

/// Après un lancement réussi : enregistrement PID (pour `islansia.sh stop`),
/// mise à jour du manifeste d'instance (P3-6 — chaque relance met à jour),
/// annonce, puis sonde de readiness. Une instance jamais prête est arrêtée
/// (grâce TERM puis KILL) : le tick suivant la comptera comme un crash avec
/// l'instant réel de sa mort.
fn apres_lancement(
    supervise: &mut Supervisor<SingleProcess>,
    stem: &str,
    dossier_scene: &Path,
    dossier_etat: &Path,
    essai: u32,
) -> Result<Option<u32>> {
    let Some(pid) = supervise.processes().pid() else {
        // Lancement raté (ex. pleamar absent) : le tick suivant le comptera.
        return Ok(None);
    };
    write_pid_record(pid)?;
    // P3-6 : la voie supervisée écrit son manifeste sans le pont (elle ne
    // démarre jamais le pont, passes 19/41 — le pont reste réconcilié par
    // son record). Un échec d'écriture n'annule jamais la supervision : le
    // manifeste est une vue de diagnostic, l'enregistrement PID reste
    // l'autorité du stop.
    if let Err(erreur) = ecrire_manifeste_instance(dossier_etat, stem, pid) {
        eprintln!("islansia: supervise — manifeste d'instance non écrit : {erreur}");
    }
    eprintln!("islansia: supervise — lance pleamar (essai {essai}).");
    let vivant = || supervise.processes_mut().is_running(ProcessRole::Runtime);
    match attendre_readiness(
        stem,
        dossier_scene,
        pid,
        Duration::from_millis(ready_timeout_ms()),
        vivant,
    ) {
        Readiness::Pret | Readiness::Mort => Ok(Some(pid)),
        Readiness::TempsDepasse => {
            eprintln!(
                "islansia: supervise — la scène n'a pas atteint l'état prêt ; instance arrêtée."
            );
            supervise
                .processes_mut()
                .terminate_and_wait(ProcessRole::Runtime)?;
            Ok(Some(pid))
        }
    }
}

/// Cascade N1 : la CLI `safe-mode` existante en sous-processus. Exit 0 : la
/// session est rétablie — le superviseur surveille le shell de reprise via
/// l'enregistrement PID, et passe en N2 s'il meurt. Tout autre code : N2,
/// plus aucune relance.
fn cascade_n1(
    supervise: &mut Supervisor<SingleProcess>,
    dossier_etat: &Path,
    drapeau: &Path,
    grace: Duration,
) -> Result<i32> {
    eprintln!(
        "islansia: supervise — crashs répétés en moins de {} secondes, passage en N1.",
        CRASH_WINDOW_MS / 1000
    );
    let executable = std::env::current_exe().map_err(|_| {
        IslansiaError::InvalidState("chemin de la CLI introuvable pour la cascade".to_owned())
    })?;
    let sortie = std::process::Command::new(executable)
        .arg("safe-mode")
        .stdin(Stdio::null())
        .output()
        .map_err(|erreur| {
            IslansiaError::InvalidState(format!("cascade N1 non lancée ({erreur})"))
        })?;
    // Relais de la sortie : le rapport N2 est déjà filtré par la CLI.
    if !sortie.stdout.is_empty() {
        let _ = std::io::stdout().write_all(&sortie.stdout);
        let _ = std::io::stdout().flush();
    }
    if !sortie.stderr.is_empty() {
        let _ = std::io::stderr().write_all(&sortie.stderr);
        let _ = std::io::stderr().flush();
    }
    let reponse = String::from_utf8_lossy(&sortie.stdout).into_owned();
    match sortie.status.code() {
        Some(0) if route_frozen(&reponse) => {
            eprintln!("islansia: supervise — la roue figée s'est arrêtée ; passage en N2 ; aucune relance.");
            supervise.fallback_failed();
            Ok(N2_EXIT_CODE)
        }
        Some(0) => {
            eprintln!("islansia: supervise — N1 a rétabli un shell ; surveillance de la reprise.");
            surveiller_reprise(supervise, dossier_etat, drapeau, grace)
        }
        _ => {
            eprintln!("islansia: supervise — N1 épuisé, passage en N2 ; aucune relance.");
            supervise.fallback_failed();
            Ok(N2_EXIT_CODE)
        }
    }
}

/// N1 réussi : le shell de reprise est détaché de la CLI. Son PID et son
/// instant de démarrage sont gardés en mémoire ici (l'enregistrement fichier
/// peut être retiré par un stop) et vérifiés contre /proc à chaque tour :
/// un PID réutilisé n'est jamais pris pour le shell de reprise.
fn surveiller_reprise(
    supervise: &mut Supervisor<SingleProcess>,
    dossier_etat: &Path,
    drapeau: &Path,
    grace: Duration,
) -> Result<i32> {
    let shell_enregistrement = dossier_etat.join(SHELL_PID_FILE);
    let Some((pid, start)) = lire_enregistrement(&shell_enregistrement) else {
        // Reprise sans instance (existant restauré) : rien à superviser.
        eprintln!("islansia: supervise — reprise sans instance à superviser ; superviseur arrêté.");
        return Ok(0);
    };
    loop {
        if drapeau_present(drapeau) {
            eprintln!("islansia: supervise — arrêt demandé ; shell de reprise arrêté.");
            let _ = terminate_external(pid, &start, grace);
            retirer_enregistrement_si(&shell_enregistrement, pid);
            retirer_manifeste_si(dossier_etat, pid);
            return Ok(0);
        }
        if pid_start_time(pid).as_deref() != Some(start.as_str()) {
            eprintln!("islansia: supervise — le shell de reprise s'est arrêté ; passage en N2 ; aucune relance.");
            supervise.fallback_failed();
            retirer_enregistrement_si(&shell_enregistrement, pid);
            retirer_manifeste_si(dossier_etat, pid);
            return Ok(N2_EXIT_CODE);
        }
        std::thread::sleep(Duration::from_millis(SURVEILLANCE_MS));
    }
}

/// Manifeste d'instance (P3-6) écrit par la voie supervisée : `launcher:
/// supervise`, aucun pont (elle n'en démarre jamais). L'instant /proc est la
/// même lecture que l'enregistrement PID — le manifeste n'est que le MIROIR
/// groupé de cet état, jamais une autorité de plus.
fn ecrire_manifeste_instance(dossier_etat: &Path, stem: &str, pid: u32) -> Result<()> {
    let binaire = std::fs::read_link(format!("/proc/{pid}/exe"))
        .map(|chemin| chemin.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "pleamar".to_owned());
    let manifeste = RuntimeInstance::saisir(
        LauncherKind::Supervise,
        &format!("{stem}.plm"),
        stem,
        pid,
        &binaire,
    )?;
    manifeste.write(&dossier_etat.join(INSTANCE_FILE))
}

/// Retrait conditionnel du manifeste : il n'est retiré que s'il décrit
/// encore CE pid — le manifeste d'un autre lanceur n'est jamais effacé.
fn retirer_manifeste_si(dossier_etat: &Path, pid: u32) {
    if let ManifestState::Present(manifeste) =
        RuntimeInstance::load(&dossier_etat.join(INSTANCE_FILE))
    {
        if manifeste.pleamar.pid == pid {
            let _ = std::fs::remove_file(dossier_etat.join(INSTANCE_FILE));
        }
    }
}

/// Résultat de la sonde de readiness.
pub(crate) enum Readiness {
    Pret,
    Mort,
    TempsDepasse,
}

/// Contrat `wait_ready` du lanceur : `pleamar --say <stem> hello describe`
/// répond avec notre PID et un `panel N×M` non vide — pleamar ne sert
/// `describe` qu'au moment d'une composition, une instance qui ne compose
/// pas n'est jamais prête. Autorité unique : le lanceur de récupération N1
/// et le superviseur partagent cette sonde.
pub(crate) fn attendre_readiness(
    stem: &str,
    dossier: &Path,
    pid: u32,
    delai: Duration,
    mut vivant: impl FnMut() -> bool,
) -> Readiness {
    let echeance = Instant::now() + delai;
    while Instant::now() < echeance {
        if !vivant() {
            return Readiness::Mort;
        }
        if let Ok(sortie) = std::process::Command::new("pleamar")
            .args(["--say", stem, "hello", "describe"])
            .current_dir(dossier)
            .stdin(Stdio::null())
            .output()
        {
            let reponse = format!(
                "{}{}",
                String::from_utf8_lossy(&sortie.stdout),
                String::from_utf8_lossy(&sortie.stderr),
            );
            if reponse.contains(&format!(" pid {pid} ")) && panel_renseigne(&reponse) {
                return Readiness::Pret;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Readiness::TempsDepasse
}

/// Horloge monotone (`Instant`) : la fenêtre de crashs ne dépend jamais d'un
/// saut d'horloge système.
fn monotone_ms(origine: Instant) -> u64 {
    u64::try_from(origine.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// « panel N×M » avec N et M non nuls : même contrat de readiness que le lanceur
/// (`wait_ready`) — pleamar ne sert `describe` qu'au moment d'une composition.
fn panel_renseigne(answer: &str) -> bool {
    let mut suite = answer;
    while let Some(index) = suite.find("panel ") {
        let mut characters = suite[index + "panel ".len()..].chars().peekable();
        if dimensions_non_nulles(&mut characters) {
            return true;
        }
        suite = &suite[index + "panel ".len()..];
    }
    false
}

fn dimensions_non_nulles(characters: &mut std::iter::Peekable<std::str::Chars<'_>>) -> bool {
    for pass in 0..2 {
        let mut value = 0_u32;
        let mut digits = 0_usize;
        while let Some(&character) = characters.peek() {
            match character.to_digit(10) {
                Some(digit) => {
                    value = value.saturating_mul(10).saturating_add(digit);
                    digits += 1;
                    characters.next();
                }
                None => break,
            }
        }
        if digits == 0 || value == 0 {
            return false;
        }
        if pass == 0 && characters.next() != Some('×') {
            return false;
        }
    }
    true
}

/// Période saine : aucun crash ni relance pendant une fenêtre complète —
/// l'historique peut être remis à zéro (backoff repartant du plancher).
fn periode_saine_ecoulee(dernier_evenement: Option<u64>, maintenant: u64) -> bool {
    dernier_evenement
        .map(|moment| maintenant.saturating_sub(moment) >= CRASH_WINDOW_MS)
        .unwrap_or(false)
}

fn route_frozen(reponse: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(reponse)
        .ok()
        .and_then(|valeur| {
            valeur
                .get("route")
                .and_then(|route| route.as_str())
                .map(|route| route == "frozen_marea_plm")
        })
        .unwrap_or(false)
}

fn drapeau_present(drapeau: &Path) -> bool {
    drapeau.exists()
}

/// Enregistrement au format du lanceur : « pid start ».
fn lire_enregistrement(chemin: &Path) -> Option<(u32, String)> {
    let texte = std::fs::read_to_string(chemin).ok()?;
    let mut parties = texte.trim().split(' ');
    let pid = parties.next()?.parse().ok()?;
    let start = parties.next()?.to_owned();
    if parties.next().is_some() {
        return None;
    }
    Some((pid, start))
}

/// L'enregistrement d'un PID n'est retiré que s'il décrit encore ce PID :
/// l'enregistrement d'un shell de reprise écrit par la CLI n'est jamais
/// écrasé par erreur.
fn retirer_enregistrement_si(chemin: &Path, pid: u32) {
    if let Some((enregistre, _)) = lire_enregistrement(chemin) {
        if enregistre == pid {
            let _ = std::fs::remove_file(chemin);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_manifeste_est_ecrit_mis_a_jour_et_retire_conditionnellement() {
        let dossier = tempfile::tempdir().unwrap();
        let pid = std::process::id();
        ecrire_manifeste_instance(dossier.path(), "island", pid).unwrap();
        let chemin = dossier.path().join(INSTANCE_FILE);
        match RuntimeInstance::load(&chemin) {
            ManifestState::Present(manifeste) => {
                assert_eq!(manifeste.launcher, LauncherKind::Supervise);
                assert_eq!(manifeste.pleamar.pid, pid);
                assert_eq!(manifeste.scene, "island.plm");
                assert!(
                    manifeste.pont.is_none(),
                    "la voie supervisée n'a pas de pont"
                );
            }
            autre => panic!("manifeste attendu : {autre:?}"),
        }
        // Le retrait est CONDITIONNEL : le manifeste d'un autre pid survit.
        retirer_manifeste_si(dossier.path(), pid.wrapping_add(1));
        assert!(chemin.exists());
        retirer_manifeste_si(dossier.path(), pid);
        assert!(!chemin.exists());
        // Un manifeste absent ne fait jamais échouer le retrait.
        retirer_manifeste_si(dossier.path(), pid);
    }

    #[test]
    fn la_route_roue_figee_est_reconnue_dans_la_sortie_de_la_cascade() {
        assert!(route_frozen(
            "{\"level\":\"n1\",\"route\":\"frozen_marea_plm\"}"
        ));
        assert!(!route_frozen(
            "{\"level\":\"n1\",\"route\":\"restore_last_valid_generation\"}"
        ));
        assert!(!route_frozen(""));
        assert!(!route_frozen("# Islansia — niveau N2\n\ntentatives"));
    }

    #[test]
    fn une_periode_saine_de_la_duree_de_la_fenetre_autorise_la_remise_a_zero() {
        assert!(!periode_saine_ecoulee(None, 1_000));
        assert!(!periode_saine_ecoulee(Some(30_000), 59_999));
        assert!(periode_saine_ecoulee(Some(30_000), 60_000));
    }

    #[test]
    fn un_enregistrement_est_retire_seulement_si_le_pid_correspond() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("pleamar.pid");
        std::fs::write(&chemin, "42 99999\n").unwrap();
        retirer_enregistrement_si(&chemin, 7);
        assert!(chemin.exists());
        retirer_enregistrement_si(&chemin, 42);
        assert!(!chemin.exists());
    }

    #[test]
    fn un_enregistrement_incomplet_est_refuse() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("pleamar.pid");
        std::fs::write(&chemin, "42\n").unwrap();
        assert_eq!(lire_enregistrement(&chemin), None);
        std::fs::write(&chemin, "42 1 3\n").unwrap();
        assert_eq!(lire_enregistrement(&chemin), None);
    }
}
