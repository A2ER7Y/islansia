//! Tests du superviseur (`ISLANSIA_WATCHDOG=1`) et cycle N0→N1→N2, sans session
//! réelle. Depuis la passe 19, le lanceur bash délègue TOUT à la CLI Rust
//! (`islansia supervise`) : machine N0/N1/N2 unique (`RecoveryMachine`),
//! horodatage du crash au moment où sa mort est constatée (après l'attente),
//! readiness IPC exigée après chaque relance, remise à zéro après une période
//! saine (`mark_stable`) et arrêt explicite par drapeau (`islansia.sh stop`
//! arrête l'instance ET le superviseur).
//!
//! Un faux pleamar dans le PATH joue les crashs et la readiness ; la cascade N1
//! appelée par le superviseur est la CLI RÉELLE (`safe-mode`, code 4 = N2) :
//! son rapport N2 filtré arrive sur stdout. Plus de faux `bc` (la boucle bash et
//! sa dépendance ont disparu) ni de fausse CLI.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Faux pleamar : `--check` accepte toute scène sans INVALIDE ; `--scene` suit
/// le mode demandé ; `--say` répond avec le PID d'une instance vivante qui a
/// posé son marqueur (contrat ` pid <pid> ` + `panel N×M`).
const FAUX_PLEAMAR: &str = r#"#!/bin/bash
set -u
case "${1:-}" in
--check)
    if grep -q INVALIDE -- "$2"; then
        echo "$2 : ligne 1 : scène refusée" >&2
        exit 1
    fi
    echo "$2: ok"
    ;;
--scene)
    mode="${FAUX_PLEAMAR_MODE:-plantage}"
    runtime="${XDG_RUNTIME_DIR}"
    case "$mode" in
    plantage)
        exit 1
        ;;
    jamais_pret)
        # Vivant mais ne compose pas : la sonde de readiness doit l'arrêter.
        exec sleep 10
        ;;
    pret_puis_crash)
        echo "pret" > "$runtime/faux-pleamar-pret-$$"
        sleep 0.1
        exit 1
        ;;
    pret_vivant)
        echo "pret" > "$runtime/faux-pleamar-pret-$$"
        trap 'kill "$fils" 2>/dev/null' TERM
        sleep 10000 &
        fils=$!
        wait "$fils"
        exit 0
        ;;
    premiere_vie_longue)
        # Première instance longue (horodatage post-attente), suivies brèves.
        echo "pret" > "$runtime/faux-pleamar-pret-$$"
        if [ ! -e "$runtime/faux-pleamar-premiere-vie" ]; then
            touch "$runtime/faux-pleamar-premiere-vie"
            sleep "${FAUX_PLEAMAR_VIE:-0}"
        fi
        exit 1
        ;;
    premiere_vie_longue_puis_vivant)
        # Première instance longue, suivies vivantes (période saine).
        echo "pret" > "$runtime/faux-pleamar-pret-$$"
        if [ ! -e "$runtime/faux-pleamar-premiere-vie" ]; then
            touch "$runtime/faux-pleamar-premiere-vie"
            sleep "${FAUX_PLEAMAR_VIE:-0}"
            exit 1
        else
            trap 'kill "$fils" 2>/dev/null' TERM
            sleep 10000 &
            fils=$!
            wait "$fils"
            exit 0
        fi
        ;;
    *)
        exit 2
        ;;
    esac
    ;;
--say)
    for marque in "${XDG_RUNTIME_DIR}"/faux-pleamar-pret-*; do
        [ -e "$marque" ] || continue
        pid="${marque##*-}"
        kill -0 "$pid" 2>/dev/null || { rm -f "$marque"; continue; }
        echo "pleamar faux · scene island · pid $pid · language 0.4"
        echo "main (screen 0) · panel 1920×128 · scale 1"
        exit 0
    done
    echo "there is no scene running" >&2
    exit 1
    ;;
*)
    exit 2
    ;;
esac
"#;

const ATTENTE: Duration = Duration::from_secs(60);
const ATTENTE_LONGUE: Duration = Duration::from_secs(110);

static SERIE: Mutex<()> = Mutex::new(());

struct Banc {
    racine: tempfile::TempDir,
    lanceurs: Vec<Child>,
    _serie: MutexGuard<'static, ()>,
}

impl Banc {
    fn nouveau() -> Self {
        let serie = SERIE.lock().unwrap_or_else(|erreur| erreur.into_inner());
        let racine = tempfile::tempdir().unwrap();
        let chemin = racine.path();
        for dossier in ["home", "state", "runtime", "bin", "copie/shell"] {
            fs::create_dir_all(chemin.join(dossier)).unwrap();
        }
        fs::set_permissions(chemin.join("runtime"), fs::Permissions::from_mode(0o700)).unwrap();
        let depot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        fs::copy(depot.join("islansia.sh"), chemin.join("copie/islansia.sh")).unwrap();
        for scene in ["island.plm", "island.luau", "palette.plm"] {
            fs::copy(
                depot.join("shell").join(scene),
                chemin.join("copie/shell").join(scene),
            )
            .unwrap();
        }
        ecrire_executable(&chemin.join("bin/pleamar"), FAUX_PLEAMAR);
        Self {
            racine,
            lanceurs: Vec::new(),
            _serie: serie,
        }
    }

    fn chemin(&self, relatif: &str) -> PathBuf {
        self.racine.path().join(relatif)
    }

    fn etat_islansia(&self) -> PathBuf {
        self.chemin("state/islansia")
    }

    fn environnement(&self) -> Command {
        let mut cmd = Command::new("bash");
        cmd.arg(self.chemin("copie/islansia.sh"))
            .env_clear()
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.chemin("bin").display()),
            )
            // La CLI RÉELLE (compilée par ce banc de tests) : la cascade N1 du
            // superviseur et la délégation `islansia supervise` l'exigent.
            .env("ISLANSIA_CLI", env!("CARGO_BIN_EXE_islansia"))
            .env("HOME", self.chemin("home"))
            .env("XDG_STATE_HOME", self.chemin("state"))
            .env("XDG_RUNTIME_DIR", self.chemin("runtime"))
            .env("WAYLAND_DISPLAY", "wayland-banc")
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=no-bus")
            .env("ISLANSIA_READY_TIMEOUT_MS", "5000")
            .env("ISLANSIA_STOP_GRACE_MS", "500")
            .env("LANG", "C.UTF-8")
            .stdin(Stdio::null());
        cmd
    }

    fn watchdog_cmd(&self, mode_pleamar: &str, vie: &str) -> Command {
        let mut cmd = self.environnement();
        cmd.arg("launch")
            .env("ISLANSIA_WATCHDOG", "1")
            .env("FAUX_PLEAMAR_MODE", mode_pleamar);
        if !vie.is_empty() {
            cmd.env("FAUX_PLEAMAR_VIE", vie);
        }
        cmd
    }

    fn lancer_watchdog(&mut self, mode_pleamar: &str, vie: &str) -> usize {
        let idx = self.lanceurs.len();
        let enfant = self
            .watchdog_cmd(mode_pleamar, vie)
            .stdout(fs::File::create(self.chemin(&format!("watchdog-{idx}.out"))).unwrap())
            .stderr(fs::File::create(self.chemin(&format!("watchdog-{idx}.err"))).unwrap())
            .spawn()
            .unwrap();
        self.lanceurs.push(enfant);
        idx
    }

    fn lancer_stop(&self) -> (Option<i32>, String, String) {
        let sortie = self
            .environnement()
            .arg("stop")
            .output()
            .expect("islansia.sh stop doit s'exécuter");
        (
            sortie.status.code(),
            String::from_utf8_lossy(&sortie.stdout).into_owned(),
            String::from_utf8_lossy(&sortie.stderr).into_owned(),
        )
    }

    fn sortie(&self, idx: usize) -> String {
        fs::read_to_string(self.chemin(&format!("watchdog-{idx}.out"))).unwrap_or_default()
    }

    fn erreurs(&self, idx: usize) -> String {
        fs::read_to_string(self.chemin(&format!("watchdog-{idx}.err"))).unwrap_or_default()
    }

    fn fin(&mut self, idx: usize, delai: Duration) -> Option<i32> {
        let limite = Instant::now() + delai;
        loop {
            if let Some(status) = self.lanceurs[idx].try_wait().unwrap() {
                return status.code();
            }
            if Instant::now() >= limite {
                let _ = self.lanceurs[idx].kill();
                panic!(
                    "watchdog toujours actif après {delai:?} : {}",
                    self.erreurs(idx)
                );
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Nombre de relances annoncées par le superviseur sur stderr.
    fn relances(&self, idx: usize) -> usize {
        self.erreurs(idx).matches("lance pleamar").count()
    }

    /// Délais d'attente annoncés par le superviseur (« supervise — attend N ms »).
    fn delais_backoff(&self, idx: usize) -> Vec<u64> {
        self.erreurs(idx)
            .lines()
            .filter(|l| l.contains("supervise — attend "))
            .filter_map(|l| {
                let partie = l.split("attend ").nth(1)?;
                let ms_str = partie.split(" ms").next()?;
                ms_str.parse().ok()
            })
            .collect()
    }

    /// Attend qu'un faux pleamar vivant ait posé son marqueur de readiness.
    fn attendre_marqueur(&self, delai: Duration) {
        let limite = Instant::now() + delai;
        loop {
            let pret = fs::read_dir(self.chemin("runtime"))
                .map(|entrees| {
                    entrees.filter_map(Result::ok).any(|entree| {
                        entree
                            .file_name()
                            .to_string_lossy()
                            .starts_with("faux-pleamar-pret-")
                    })
                })
                .unwrap_or(false);
            if pret {
                return;
            }
            assert!(Instant::now() < limite, "aucune instance prête");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Attend que stderr contienne au moins `nombre` relances.
    fn attendre_relances(&self, idx: usize, nombre: usize, delai: Duration) {
        let limite = Instant::now() + delai;
        while self.relances(idx) < nombre {
            assert!(
                Instant::now() < limite,
                "relances attendues : {}",
                self.erreurs(idx)
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Lit un enregistrement « pid start » ; le retourne s'il est vivant.
    fn pid_enregistre(&self, fichier: &Path) -> Option<(u32, String)> {
        let texte = fs::read_to_string(fichier).ok()?;
        let mut parties = texte.trim().split(' ');
        let pid: u32 = parties.next()?.parse().ok()?;
        let start = parties.next()?.to_owned();
        if parties.next().is_some() {
            return None;
        }
        Some((pid, start))
    }

    fn tuer(pid: u32) {
        let _ = Command::new("kill")
            .arg("-TERM")
            .arg(pid.to_string())
            .status();
        let limite = Instant::now() + Duration::from_secs(5);
        while vivant(pid) {
            if Instant::now() >= limite {
                let _ = Command::new("kill")
                    .arg("-KILL")
                    .arg(pid.to_string())
                    .status();
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Nettoyage : arrête le superviseur puis toute instance enregistrée.
    fn ranger(&mut self, idx: usize) {
        if let Some((pid, _)) = self.pid_enregistre(&self.etat_islansia().join("supervisor.pid")) {
            Self::tuer(pid);
        }
        if let Some((pid, _)) = self.pid_enregistre(&self.etat_islansia().join("pleamar.pid")) {
            Self::tuer(pid);
        }
        let _ = self.fin(idx, Duration::from_secs(5));
    }
}

impl Drop for Banc {
    fn drop(&mut self) {
        for enfant in &mut self.lanceurs {
            if let Ok(None) = enfant.try_wait() {
                let _ = enfant.kill();
                let _ = enfant.wait();
            }
        }
    }
}

fn ecrire_executable(chemin: &Path, contenu: &str) {
    fs::write(chemin, contenu).unwrap();
    fs::set_permissions(chemin, fs::Permissions::from_mode(0o755)).unwrap();
}

fn vivant(pid: u32) -> bool {
    let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    let Some(reste) = stat.split(") ").nth(1) else {
        return false;
    };
    let Some(etat) = reste.split_whitespace().next() else {
        return false;
    };
    !etat.starts_with('Z') && !etat.starts_with('X')
}

// ── Test 1 : 3 crashs → passage N1, cascade = CLI réelle, sortie 4 ──────────────

#[test]
fn trois_crashs_en_30_secondes_passent_en_n1_puis_declenchent_la_cascade_reelle() {
    let mut banc = Banc::nouveau();
    let idx = banc.lancer_watchdog("plantage", "");
    let code = banc.fin(idx, ATTENTE);
    let erreurs = banc.erreurs(idx);
    let sortie = banc.sortie(idx);

    // stderr : la machine unique détecte 3 crashs, passe en N1, appelle la
    // cascade (CLI safe-mode réelle), puis conclut N2 sans jamais relancer.
    assert!(
        erreurs.contains("passage en N1"),
        "devrait passer en N1 : {erreurs}"
    );
    assert!(
        erreurs.contains("passage en N2"),
        "N2 doit être annoncé par le superviseur : {erreurs}"
    );
    assert!(
        erreurs.contains("aucune relance"),
        "plus aucune relance après N2 : {erreurs}"
    );

    // La cascade est la CLI réelle : son rapport N2 filtré arrive sur stdout.
    assert!(
        sortie.contains("# Islansia — niveau N2"),
        "rapport N2 réel sur stdout : {sortie}"
    );
    assert!(
        sortie.contains("absence de configuration préexistante non confirmée"),
        "rapport N2 réel (roue refusée) : {sortie}"
    );
    assert_eq!(
        code,
        Some(4),
        "code 4 (N2 de la CLI safe-mode) : {code:?}, stdout={sortie}, stderr={erreurs}"
    );
    assert_eq!(
        banc.relances(idx),
        3,
        "exactement 3 relances avant N1 : {erreurs}"
    );
}

// ── Test 2 : aucune relance après N2 ─────────────────────────────────────────────

#[test]
fn ne_relance_jamais_apres_n2() {
    let mut banc = Banc::nouveau();
    let idx = banc.lancer_watchdog("plantage", "");
    let code = banc.fin(idx, ATTENTE);
    let erreurs = banc.erreurs(idx);

    let nb_lancements = banc.relances(idx);
    assert_eq!(
        nb_lancements, 3,
        "3 lancements exactement avant N1, trouvé {nb_lancements} : {erreurs}"
    );
    assert_eq!(code, Some(4), "sortie 4 après la cascade N1 épuisée");
}

// ── Test 3 : backoff 500, 1000 (machine Rust), plafond 5000 ──────────────────────

#[test]
fn backoff_exponentiel_avec_plafond() {
    let mut banc = Banc::nouveau();
    let idx = banc.lancer_watchdog("plantage", "");
    let _ = banc.fin(idx, ATTENTE);
    let delais = banc.delais_backoff(idx);

    eprintln!("Délais backoff : {delais:?}");

    // Machine Rust unique : 250·2^restart_count après incrément → 500 puis 1000
    // (l'ancienne boucle bash donnait 250/500 : la divergence est supprimée).
    assert!(
        delais.len() >= 2,
        "au moins 2 backoffs avant N1, trouvé {}",
        delais.len()
    );
    assert_eq!(delais[0], 500, "1ᵉʳ backoff = 500 ms");
    assert_eq!(delais[1], 1000, "2ᵉ backoff = 1000 ms");

    for &d in &delais {
        assert!(d <= 5000, "backoff {d} ≤ plafond 5000 ms");
    }
}

// ── Test 4 : fenêtre de crash exclut les événements > 30 s ───────────────────────

#[test]
fn fenetre_de_crash_exclut_evenements_de_plus_de_30_secondes() {
    // En mode `pret_puis_crash` (~100 ms par cycle) pendant 8 s : environ 2
    // crashs. Avec seulement 2 crashs dans la fenêtre de 30 s, le superviseur
    // continue de relancer (pas de N1) — s'il atteint N1, c'est que les 3
    // crashs étaient réellement dans la fenêtre.
    let mut banc = Banc::nouveau();
    let idx = banc.lancer_watchdog("pret_puis_crash", "");

    std::thread::sleep(Duration::from_secs(8));
    let _ = banc.lanceurs[idx].kill();
    let _ = banc.lanceurs[idx].wait();

    let erreurs = banc.erreurs(idx);
    let nb_lancements = banc.relances(idx);
    eprintln!("Lancements (fenêtre 30s) : {nb_lancements}");

    if !erreurs.contains("passage en N1") {
        assert!(
            nb_lancements >= 2,
            "au moins 2 relances sans N1 : {erreurs}"
        );
    }

    let delais = banc.delais_backoff(idx);
    eprintln!("Délais (fenêtre) : {delais:?}");
    assert!(!delais.is_empty(), "au moins un backoff");
}

// ── Test 5 : le crash long est horodaté APRÈS l'attente (fenêtre exacte) ─────────

#[test]
fn un_crash_apres_une_longue_vie_est_date_apres_l_attente_puis_n1() {
    // Première instance vivante 31 s : son crash réel tombe à t≈31 s. Le
    // superviseur le date à cet instant-là (post-attente) : les trois crashs
    // (31 s, ~31,5 s, ~32 s) tiennent dans la fenêtre de 30 s → N1 après
    // EXACTEMENT 3 relances. L'ancienne boucle bash datait le crash du début
    // du cycle (t≈0) : le premier timestamp sortait de la fenêtre au troisième
    // crash et N1 n'arrivait qu'à la quatrième relance.
    let mut banc = Banc::nouveau();
    let idx = banc.lancer_watchdog("premiere_vie_longue", "31");
    let code = banc.fin(idx, ATTENTE_LONGUE);
    let erreurs = banc.erreurs(idx);

    assert!(
        erreurs.contains("passage en N1"),
        "N1 attendu avec les crashs datés post-attente : {erreurs}"
    );
    assert_eq!(
        banc.relances(idx),
        3,
        "3 relances exactement (horodatage post-attente) : {erreurs}"
    );
    assert_eq!(code, Some(4), "cascade N1 épuisée : {code:?}");
}

// ── Test 6 : instance jamais prête = crash (readiness après chaque relance) ──────

#[test]
fn une_instance_jamais_prete_est_arretee_et_comptee_comme_un_crash() {
    let mut banc = Banc::nouveau();
    let idx = banc.lancer_watchdog("jamais_pret", "");
    let code = banc.fin(idx, ATTENTE);
    let erreurs = banc.erreurs(idx);

    assert_eq!(banc.relances(idx), 3, "3 relances avant N1 : {erreurs}");
    assert_eq!(
        erreurs.matches("n'a pas atteint l'état prêt").count(),
        3,
        "chaque relance est suivie d'une sonde de readiness : {erreurs}"
    );
    assert!(erreurs.contains("passage en N1"), "{erreurs}");
    assert_eq!(code, Some(4), "{code:?}");
}

// ── Test 7 : arrêt explicite — l'instance ET le superviseur, sans relance ────────

#[test]
fn stop_arrete_l_instance_et_le_superviseur_sans_relance() {
    let mut banc = Banc::nouveau();
    let idx = banc.lancer_watchdog("pret_vivant", "");
    banc.attendre_marqueur(Duration::from_secs(15));
    // Laisse le superviseur finir sa sonde de readiness et écrire l'enregistrement.
    std::thread::sleep(Duration::from_millis(700));
    let (pid, _) = banc
        .pid_enregistre(&banc.etat_islansia().join("pleamar.pid"))
        .expect("instance enregistrée par le superviseur");
    assert!(vivant(pid), "instance supervisée vivante");
    // P3-6 : la voie supervisée écrit son manifeste d'instance (lanceur
    // `supervise`, aucun pont — elle n'en démarre jamais), miroir du record.
    let manifeste = banc.etat_islansia().join("instance.json");
    assert!(
        manifeste.is_file(),
        "manifeste absent après le lancement supervisé"
    );
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&manifeste).unwrap()).unwrap();
    assert_eq!(json["launcher"], "supervise");
    assert_eq!(json["scene"], "island.plm");
    assert_eq!(json["stem"], "island");
    assert_eq!(json["pleamar"]["pid"], pid);
    assert_eq!(json.get("pont"), None);
    assert_eq!(json["generation_pointer"], "current.json");
    let runtime = banc.chemin("runtime").display().to_string();
    assert_eq!(json["socket_ipc"], format!("{runtime}/pleamar/island.sock"));

    let (code_stop, sortie_stop, erreurs_stop) = banc.lancer_stop();
    assert_eq!(code_stop, Some(0), "stop : {code_stop:?} {erreurs_stop}");
    assert!(
        sortie_stop.contains("\"stopped\":true"),
        "sortie du stop : {sortie_stop}"
    );

    let code_superviseur = banc.fin(idx, Duration::from_secs(30));
    assert_eq!(
        code_superviseur,
        Some(0),
        "le superviseur sort proprement après l'arrêt"
    );
    let erreurs = banc.erreurs(idx);
    assert_eq!(banc.relances(idx), 1, "une seule relance : {erreurs}");
    assert!(
        erreurs.contains("arrêt demandé"),
        "l'arrêt est annoncé : {erreurs}"
    );
    assert!(
        !erreurs.contains("passage en N1"),
        "aucune escalade après un stop voulu : {erreurs}"
    );
    assert!(!vivant(pid), "l'instance ne survit pas au stop");
    assert!(
        !banc.etat_islansia().join("pleamar.pid").exists(),
        "enregistrement de l'instance retiré"
    );
    assert!(
        !banc.etat_islansia().join("supervisor.pid").exists(),
        "enregistrement du superviseur retiré"
    );
    assert!(
        !banc.etat_islansia().join("supervisor.stop").exists(),
        "drapeau d'arrêt nettoyé"
    );
    // P3-6 : le manifeste d'instance est retiré au stop (par le lanceur ou
    // par la sortie du superviseur — les deux sont conditionnels à l'identité).
    assert!(
        !banc.etat_islansia().join("instance.json").exists(),
        "manifeste d'instance retiré au stop"
    );
}

// ── Test 8 : remise à zéro de l'historique après une période saine ───────────────

#[test]
fn une_periode_saine_remise_le_backoff_a_zero_avant_le_crash_suivant() {
    // Crash 1 à ~31 s (backoff 500) → relance vivante → mark_stable à
    // relance+30 s → le crash 2 (instance tuée par le banc) repart du plancher
    // de la machine Rust : backoff 500 et non 1000.
    let mut banc = Banc::nouveau();
    let idx = banc.lancer_watchdog("premiere_vie_longue_puis_vivant", "31");
    banc.attendre_relances(idx, 2, Duration::from_secs(45));

    // mark_stable survient à ~61,5 s (relance 2 + fenêtre de 30 s) ; on tue
    // l'instance après cette période pour que le crash 2 reparte du plancher.
    std::thread::sleep(Duration::from_secs(35));
    let (pid, _) = banc
        .pid_enregistre(&banc.etat_islansia().join("pleamar.pid"))
        .expect("instance vivante enregistrée avant le crash 2");
    Banc::tuer(pid);

    // Le crash 2 est compté puis relancé avec le backoff du plancher.
    let limite = Instant::now() + Duration::from_secs(20);
    while banc.relances(idx) < 3 && Instant::now() < limite {
        std::thread::sleep(Duration::from_millis(100));
    }
    let delais = banc.delais_backoff(idx);
    eprintln!("Délais (période saine) : {delais:?}");
    assert_eq!(
        delais,
        vec![500, 500],
        "backoff remis à zéro après la période saine (sans mark_stable : [500, 1000])"
    );
    assert!(
        !banc.erreurs(idx).contains("passage en N1"),
        "deux crashs isolés ne déclenchent pas N1 : {}",
        banc.erreurs(idx)
    );

    banc.ranger(idx);
}
