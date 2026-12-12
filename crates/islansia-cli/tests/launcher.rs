//! Lanceur `islansia.sh` piloté par un faux pleamar : cycle de vie, identité de l’instance,
//! état prêt et conflits de session, sans session graphique ni configuration réelle.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Même interface que pleamar 0.4.31 pour `--check`, `--scene` et `--say NOM hello describe`.
const FAUX_PLEAMAR: &str = r#"#!/bin/bash
set -u
marques="$XDG_RUNTIME_DIR/faux-pleamar"
case "${1:-}" in
--check)
    if grep -q INVALIDE -- "$2"; then
        echo "$2 : ligne 1 : scène refusée" >&2
        exit 1
    fi
    echo "$2: ok"
    ;;
--scene)
    echo "$$" >> "$XDG_RUNTIME_DIR/faux-pleamar-pids"
    mode="${FAUX_PLEAMAR_MODE:-normal}"
    if [ "$mode" = plantage ]; then exit 1; fi
    if [ "$mode" = sourd_a_sigterm ]; then
        trap '' TERM
    else
        trap 'rm -f "$marques/$$"; exit 0' TERM INT HUP
    fi
    mkdir -p "$marques"
    if [ "$mode" != jamais_pret ]; then echo pret > "$marques/$$"; fi
    while :; do sleep 0.05; done
    ;;
--say)
    for marque in "$marques"/*; do
        [ -e "$marque" ] || continue
        pid="${marque##*/}"
        kill -0 "$pid" 2>/dev/null || continue
        echo "pleamar faux · scene $2 · pid $pid · language 0.4"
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

const ATTENTE: Duration = Duration::from_secs(10);
const ARRETE: &str = r#"{"stopped":true}"#;
const PERIME: &str = r#"{"stopped":false,"stale_record_removed":true}"#;
const ACTIF: &str = r#"{"recorded_running":true}"#;
const INACTIF: &str = r#"{"recorded_running":false}"#;

/// Les faux shells d’un test sont visibles de toute la machine : un seul test à la fois.
static SERIE: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy)]
struct Lancement(usize);

struct Banc {
    racine: tempfile::TempDir,
    lanceurs: Vec<Child>,
    auxiliaires: Vec<Child>,
    _serie: MutexGuard<'static, ()>,
}

impl Banc {
    fn nouveau() -> Self {
        let serie = SERIE.lock().unwrap_or_else(|erreur| erreur.into_inner());
        let racine = tempfile::tempdir().unwrap();
        let chemin = racine.path();
        for dossier in [
            "home",
            "state",
            "runtime",
            "autre-runtime",
            "bin",
            "copie/shell",
        ] {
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
            auxiliaires: Vec::new(),
            _serie: serie,
        }
    }

    fn chemin(&self, relatif: &str) -> PathBuf {
        self.racine.path().join(relatif)
    }

    fn bus(&self) -> String {
        format!("unix:path={}/bus", self.chemin("runtime").display())
    }

    /// Aucune variable de la session réelle n’est transmise.
    fn lanceur(&self, arguments: &[&str]) -> Command {
        let mut commande = Command::new("bash");
        commande
            .arg(self.chemin("copie/islansia.sh"))
            .args(arguments)
            .env_clear()
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.chemin("bin").display()),
            )
            .env("HOME", self.chemin("home"))
            .env("XDG_STATE_HOME", self.chemin("state"))
            .env("XDG_RUNTIME_DIR", self.chemin("runtime"))
            .env("WAYLAND_DISPLAY", "wayland-banc")
            .env("DBUS_SESSION_BUS_ADDRESS", self.bus())
            .env("ISLANSIA_READY_TIMEOUT_MS", "5000")
            .env("ISLANSIA_STOP_GRACE_MS", "1000")
            .env("ISLANSIA_CLI", env!("CARGO_BIN_EXE_islansia"))
            .env("LANG", "C.UTF-8")
            .stdin(Stdio::null());
        commande
    }

    fn executer(&self, arguments: &[&str]) -> Output {
        self.lanceur(arguments).output().unwrap()
    }

    fn statut(&self) -> String {
        texte(&self.executer(&["status"]).stdout).trim().to_owned()
    }

    fn arreter(&self) -> String {
        let sortie = self.executer(&["stop"]);
        assert_eq!(sortie.status.code(), Some(0), "{}", texte(&sortie.stderr));
        texte(&sortie.stdout).trim().to_owned()
    }

    fn lancer(&mut self, ajuster: impl FnOnce(&mut Command)) -> Lancement {
        let numero = self.lanceurs.len();
        let mut commande = self.lanceur(&["launch"]);
        ajuster(&mut commande);
        let enfant = commande
            .stdout(fs::File::create(self.chemin(&format!("lancement-{numero}.out"))).unwrap())
            .stderr(fs::File::create(self.chemin(&format!("lancement-{numero}.err"))).unwrap())
            .spawn()
            .unwrap();
        self.lanceurs.push(enfant);
        Lancement(numero)
    }

    fn sortie(&self, lancement: Lancement) -> String {
        fs::read_to_string(self.chemin(&format!("lancement-{}.out", lancement.0)))
            .unwrap_or_default()
    }

    fn erreurs(&self, lancement: Lancement) -> String {
        fs::read_to_string(self.chemin(&format!("lancement-{}.err", lancement.0)))
            .unwrap_or_default()
    }

    fn pid_lanceur(&self, lancement: Lancement) -> u32 {
        self.lanceurs[lancement.0].id()
    }

    /// Délai mesuré par le lanceur jusqu’à l’état prêt.
    fn attendre_pret(&self, lancement: Lancement) -> u64 {
        let pret = attendre(ATTENTE, || {
            self.sortie(lancement).contains(r#"{"ready":true"#)
        });
        assert!(pret, "jamais prêt : {}", self.erreurs(lancement));
        let sortie = self.sortie(lancement);
        let ligne = sortie
            .lines()
            .find(|ligne| ligne.starts_with(r#"{"ready""#))
            .unwrap();
        let json: serde_json::Value = serde_json::from_str(ligne).unwrap();
        json["readiness_ms"].as_u64().unwrap()
    }

    fn fin(&mut self, lancement: Lancement) -> ExitStatus {
        let limite = Instant::now() + ATTENTE;
        loop {
            if let Some(statut) = self.lanceurs[lancement.0].try_wait().unwrap() {
                return statut;
            }
            if Instant::now() >= limite {
                let _ = self.lanceurs[lancement.0].kill();
                panic!("lanceur toujours actif : {}", self.erreurs(lancement));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn enregistrement(&self) -> Option<(u32, u64)> {
        let contenu = fs::read_to_string(self.chemin("state/islansia/pleamar.pid")).ok()?;
        let (pid, debut) = contenu.trim().split_once(' ')?;
        Some((pid.parse().ok()?, debut.parse().ok()?))
    }

    fn enregistrement_absent(&self) -> bool {
        !self.chemin("state/islansia/pleamar.pid").exists()
    }

    fn ecrire_enregistrement(&self, contenu: &str) {
        let dossier = self.chemin("state/islansia");
        fs::create_dir_all(&dossier).unwrap();
        fs::write(dossier.join("pleamar.pid"), format!("{contenu}\n")).unwrap();
    }

    /// Chemin du manifeste d'instance (P3-6) dans l'état du banc.
    fn manifeste(&self) -> PathBuf {
        self.chemin("state/islansia/instance.json")
    }

    fn ecrire_manifeste(&self, contenu: &str) {
        let dossier = self.chemin("state/islansia");
        fs::create_dir_all(&dossier).unwrap();
        fs::write(self.manifeste(), contenu).unwrap();
    }

    /// PID de chaque faux pleamar lancé avec `--scene`, dans l’ordre.
    fn faux_pleamar(&self) -> Vec<u32> {
        fs::read_to_string(self.chemin("runtime/faux-pleamar-pids"))
            .unwrap_or_default()
            .lines()
            .filter_map(|ligne| ligne.trim().parse().ok())
            .collect()
    }

    fn auxiliaire(&mut self, mut commande: Command) -> u32 {
        let enfant = commande
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let pid = enfant.id();
        self.auxiliaires.push(enfant);
        pid
    }

    /// Processus nommé comme un shell concurrent, avec l’environnement donné et rien d’autre.
    fn faux_shell(&mut self, nom: &str, environnement: &[(&str, String)]) -> u32 {
        let binaire = self.chemin(&format!("bin/{nom}"));
        if !binaire.exists() {
            let sleep = ["/usr/bin/sleep", "/bin/sleep"]
                .into_iter()
                .find(|chemin| Path::new(chemin).exists())
                .unwrap();
            fs::copy(sleep, &binaire).unwrap();
        }
        let mut commande = Command::new(&binaire);
        commande.arg("30").env_clear();
        for (variable, valeur) in environnement {
            commande.env(variable, valeur);
        }
        self.auxiliaire(commande)
    }

    fn assert_refus_pour_conflit(&mut self, nom: &str) {
        let lancement = self.lancer(|_| {});
        assert_eq!(self.fin(lancement).code(), Some(2));
        assert!(
            self.erreurs(lancement)
                .contains(&format!("un autre shell ({nom})")),
            "{}",
            self.erreurs(lancement)
        );
        assert!(self.faux_pleamar().is_empty());
        assert!(self.enregistrement_absent());
    }

    /// Un PID n’est visé que s’il désigne encore un faux pleamar de ce banc.
    fn tuer_faux_pleamar_restants(&self) {
        let racine = self.racine.path().to_string_lossy().into_owned();
        for pid in self.faux_pleamar() {
            let ligne = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            if String::from_utf8_lossy(&ligne).contains(&racine) {
                signaler(pid, "-KILL");
            }
        }
    }
}

impl Drop for Banc {
    fn drop(&mut self) {
        for enfant in self.lanceurs.iter_mut().chain(self.auxiliaires.iter_mut()) {
            if let Ok(None) = enfant.try_wait() {
                let _ = enfant.kill();
                let _ = enfant.wait();
            }
        }
        self.tuer_faux_pleamar_restants();
    }
}

fn ecrire_executable(chemin: &Path, contenu: &str) {
    fs::write(chemin, contenu).unwrap();
    fs::set_permissions(chemin, fs::Permissions::from_mode(0o755)).unwrap();
}

fn texte(octets: &[u8]) -> String {
    String::from_utf8(octets.to_vec()).unwrap()
}

fn attendre(delai: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let limite = Instant::now() + delai;
    loop {
        if condition() {
            return true;
        }
        if Instant::now() >= limite {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// État et instant de démarrage (champs 3 et 22 de `/proc/PID/stat`).
fn etat_proc(pid: u32) -> Option<(char, u64)> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let reste = &stat[stat.rfind(") ")? + 2..];
    let champs: Vec<&str> = reste.split_whitespace().collect();
    Some((
        champs.first()?.chars().next()?,
        champs.get(19)?.parse().ok()?,
    ))
}

fn vivant(pid: u32) -> bool {
    matches!(etat_proc(pid), Some((etat, _)) if etat != 'Z' && etat != 'X')
}

fn demarrage(pid: u32) -> u64 {
    etat_proc(pid).unwrap().1
}

fn signaler(pid: u32, signal: &str) {
    let _ = Command::new("kill")
        .arg(signal)
        .arg(pid.to_string())
        .stderr(Stdio::null())
        .status();
}

#[test]
fn lancement_pret_puis_arret_propre() {
    let mut banc = Banc::nouveau();
    let lancement = banc.lancer(|_| {});
    assert!(banc.attendre_pret(lancement) < ATTENTE.as_millis() as u64);
    let (pid, debut) = banc.enregistrement().expect("enregistrement absent");
    assert_eq!(demarrage(pid), debut);
    assert_eq!(banc.statut(), ACTIF);
    assert_eq!(banc.arreter(), ARRETE);
    assert_eq!(banc.fin(lancement).code(), Some(0));
    assert!(!vivant(pid));
    assert_eq!(banc.statut(), INACTIF);
    assert!(banc.enregistrement_absent());
    assert_eq!(fs::read_dir(banc.chemin("home")).unwrap().count(), 0);
}

#[test]
fn double_lancement_refuse_sans_toucher_la_premiere_instance() {
    let mut banc = Banc::nouveau();
    let premier = banc.lancer(|_| {});
    banc.attendre_pret(premier);
    let (pid, _) = banc.enregistrement().unwrap();
    let second = banc.lancer(|_| {});
    assert_eq!(banc.fin(second).code(), Some(2));
    assert!(banc.erreurs(second).contains("déjà lancé"));
    assert!(vivant(pid));
    assert_eq!(banc.enregistrement().unwrap().0, pid);
    assert_eq!(banc.faux_pleamar(), vec![pid]);
    assert_eq!(banc.arreter(), ARRETE);
    assert_eq!(banc.fin(premier).code(), Some(0));
}

#[test]
fn enregistrement_perime_retire_sans_signal() {
    let mut banc = Banc::nouveau();
    let mut termine = Command::new("true").spawn().unwrap();
    termine.wait().unwrap();
    for contenu in [
        format!("{} 1", termine.id()),
        "4242".to_owned(),
        "illisible".to_owned(),
    ] {
        banc.ecrire_enregistrement(&contenu);
        assert_eq!(banc.statut(), INACTIF, "{contenu}");
        assert_eq!(banc.arreter(), PERIME, "{contenu}");
        assert!(banc.enregistrement_absent(), "{contenu}");
    }
    banc.ecrire_enregistrement("4242");
    let lancement = banc.lancer(|_| {});
    banc.attendre_pret(lancement);
    assert!(banc
        .erreurs(lancement)
        .contains("enregistrement périmé retiré sans envoyer de signal"));
    assert_eq!(banc.arreter(), ARRETE);
    assert_eq!(banc.fin(lancement).code(), Some(0));
}

#[test]
fn pid_reutilise_par_un_autre_programme_jamais_signale() {
    let mut banc = Banc::nouveau();
    let mut sleep = Command::new("sleep");
    sleep.arg("30");
    let etranger = banc.auxiliaire(sleep);
    banc.ecrire_enregistrement(&format!("{etranger} {}", demarrage(etranger)));
    assert_eq!(banc.statut(), INACTIF);
    assert_eq!(banc.arreter(), PERIME);
    assert!(vivant(etranger));
}

#[test]
fn meme_scene_mais_autre_demarrage_jamais_signale() {
    let mut banc = Banc::nouveau();
    let mut scene = Command::new(banc.chemin("bin/pleamar"));
    scene
        .args(["--scene", "island.plm", "--no-hud"])
        .current_dir(banc.chemin("copie/shell"))
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("XDG_RUNTIME_DIR", banc.chemin("runtime"));
    let pid = banc.auxiliaire(scene);
    banc.ecrire_enregistrement(&format!("{pid} {}", demarrage(pid) + 1));
    assert_eq!(banc.statut(), INACTIF);
    assert_eq!(banc.arreter(), PERIME);
    assert!(vivant(pid));
    banc.ecrire_enregistrement(&format!("{pid} {}", demarrage(pid)));
    assert_eq!(banc.statut(), ACTIF);
    assert_eq!(banc.arreter(), ARRETE);
    assert!(!vivant(pid));
}

#[test]
fn scene_invalide_refusee_sans_lancement() {
    let mut banc = Banc::nouveau();
    let scene = banc.chemin("copie/shell/island.plm");
    let mut contenu = fs::read_to_string(&scene).unwrap();
    contenu.push_str("\nINVALIDE\n");
    fs::write(&scene, contenu).unwrap();
    let lancement = banc.lancer(|_| {});
    assert_eq!(banc.fin(lancement).code(), Some(2));
    assert!(banc.erreurs(lancement).contains("scène refusée"));
    assert!(banc.faux_pleamar().is_empty());
    assert!(banc.enregistrement_absent());
}

#[test]
fn etat_pret_jamais_atteint_arrete_l_instance() {
    let mut banc = Banc::nouveau();
    let lancement = banc.lancer(|commande| {
        commande
            .env("FAUX_PLEAMAR_MODE", "jamais_pret")
            .env("ISLANSIA_READY_TIMEOUT_MS", "400");
    });
    assert_eq!(banc.fin(lancement).code(), Some(3));
    assert!(banc
        .erreurs(lancement)
        .contains("n’a pas atteint l’état prêt"));
    assert!(!banc.sortie(lancement).contains(r#""ready":true"#));
    let lances = banc.faux_pleamar();
    assert_eq!(lances.len(), 1);
    assert!(attendre(ATTENTE, || !vivant(lances[0])));
    assert!(banc.enregistrement_absent());
}

#[test]
fn plantage_avant_l_etat_pret() {
    let mut banc = Banc::nouveau();
    let lancement = banc.lancer(|commande| {
        commande.env("FAUX_PLEAMAR_MODE", "plantage");
    });
    assert_eq!(banc.fin(lancement).code(), Some(3));
    assert!(!banc.sortie(lancement).contains(r#""ready":true"#));
    assert!(banc.enregistrement_absent());
}

#[test]
fn sigterm_ignore_puis_sigkill_apres_le_delai_de_grace() {
    let mut banc = Banc::nouveau();
    let lancement = banc.lancer(|commande| {
        commande.env("FAUX_PLEAMAR_MODE", "sourd_a_sigterm");
    });
    banc.attendre_pret(lancement);
    let (pid, _) = banc.enregistrement().unwrap();
    let arret = banc
        .lanceur(&["stop"])
        .env("ISLANSIA_STOP_GRACE_MS", "300")
        .output()
        .unwrap();
    assert_eq!(texte(&arret.stdout).trim(), ARRETE);
    assert!(!vivant(pid));
    assert_eq!(banc.fin(lancement).code(), Some(137));
    assert!(banc.enregistrement_absent());
}

#[test]
fn mode_secours_et_inventaire_delegues_a_la_cli() {
    let banc = Banc::nouveau();
    let statut = banc.executer(&["inventory", "status"]);
    assert_eq!(statut.status.code(), Some(0), "{}", texte(&statut.stderr));
    let json: serde_json::Value = serde_json::from_slice(&statut.stdout).unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "preexisting": "unknown", "detected": [] })
    );
    let ancienne_option = banc.executer(&["safe-mode", "--no-preexisting-configuration"]);
    assert_eq!(ancienne_option.status.code(), Some(2));
    assert!(texte(&ancienne_option.stderr).contains("inventory confirm-empty"));
    let secours = banc.executer(&["safe-mode"]);
    assert_eq!(secours.status.code(), Some(4));
    assert!(texte(&secours.stdout).contains("# Islansia — niveau N2"));
    assert_eq!(banc.executer(&["inventory"]).status.code(), Some(2));
    assert_eq!(
        banc.executer(&["inventory", "confirm-empty"]).status.code(),
        Some(0)
    );
}

#[test]
fn premier_lancement_signale_l_inventaire_manquant_sans_l_ecrire() {
    let mut banc = Banc::nouveau();
    let premier = banc.lancer(|_| {});
    banc.attendre_pret(premier);
    assert!(banc
        .erreurs(premier)
        .contains("inventaire de l’existant non enregistré"));
    assert!(!banc.chemin("state/islansia/preexisting.json").exists());
    assert_eq!(banc.arreter(), ARRETE);
    assert_eq!(banc.fin(premier).code(), Some(0));
    assert_eq!(
        banc.executer(&["inventory", "confirm-empty"]).status.code(),
        Some(0)
    );
    let second = banc.lancer(|_| {});
    banc.attendre_pret(second);
    assert!(!banc.erreurs(second).contains("inventaire"));
    assert_eq!(banc.arreter(), ARRETE);
    assert_eq!(banc.fin(second).code(), Some(0));
}

#[test]
fn scene_tuee_sans_chemin_dans_les_messages() {
    let mut banc = Banc::nouveau();
    let lancement = banc.lancer(|_| {});
    banc.attendre_pret(lancement);
    let (pid, _) = banc.enregistrement().unwrap();
    signaler(pid, "-KILL");
    assert_eq!(banc.fin(lancement).code(), Some(137));
    assert!(banc.enregistrement_absent());
    let racine = banc.racine.path().to_string_lossy().into_owned();
    let erreurs = banc.erreurs(lancement);
    assert!(!erreurs.contains(&racine), "chemin exposé : {erreurs}");
}

#[test]
fn lanceur_interrompu_arrete_sa_scene() {
    let mut banc = Banc::nouveau();
    let lancement = banc.lancer(|_| {});
    banc.attendre_pret(lancement);
    let (pid, _) = banc.enregistrement().unwrap();
    signaler(banc.pid_lanceur(lancement), "-TERM");
    assert_eq!(banc.fin(lancement).code(), Some(143));
    assert!(!vivant(pid));
    assert!(banc.enregistrement_absent());
}

#[test]
fn lanceur_tue_puis_arret_par_l_enregistrement() {
    let mut banc = Banc::nouveau();
    let lancement = banc.lancer(|_| {});
    banc.attendre_pret(lancement);
    let (pid, _) = banc.enregistrement().unwrap();
    signaler(banc.pid_lanceur(lancement), "-KILL");
    assert_eq!(banc.fin(lancement).signal(), Some(9));
    assert!(vivant(pid));
    assert_eq!(banc.statut(), ACTIF);
    assert_eq!(banc.arreter(), ARRETE);
    assert!(attendre(ATTENTE, || !vivant(pid)));
    assert!(banc.enregistrement_absent());
}

#[test]
fn shell_de_la_meme_session_refuse() {
    let mut banc = Banc::nouveau();
    let environnement = [
        ("WAYLAND_DISPLAY", "wayland-banc".to_owned()),
        (
            "XDG_RUNTIME_DIR",
            banc.chemin("runtime").display().to_string(),
        ),
        ("DBUS_SESSION_BUS_ADDRESS", banc.bus()),
    ];
    banc.faux_shell("waybar", &environnement);
    banc.assert_refus_pour_conflit("waybar");
}

#[test]
fn meme_affichage_designe_par_chemin_absolu_refuse() {
    let mut banc = Banc::nouveau();
    let environnement = [
        (
            "WAYLAND_DISPLAY",
            banc.chemin("runtime/wayland-banc").display().to_string(),
        ),
        (
            "XDG_RUNTIME_DIR",
            banc.chemin("autre-runtime").display().to_string(),
        ),
    ];
    banc.faux_shell("waybar", &environnement);
    banc.assert_refus_pour_conflit("waybar");
}

#[test]
fn shell_partageant_le_bus_refuse() {
    let mut banc = Banc::nouveau();
    let environnement = [
        ("WAYLAND_DISPLAY", "wayland-autre".to_owned()),
        (
            "XDG_RUNTIME_DIR",
            banc.chemin("autre-runtime").display().to_string(),
        ),
        (
            "DBUS_SESSION_BUS_ADDRESS",
            format!("{},guid=0123456789abcdef", banc.bus()),
        ),
    ];
    banc.faux_shell("ignis", &environnement);
    banc.assert_refus_pour_conflit("ignis");
}

#[test]
fn shell_sans_affichage_connu_refuse() {
    let mut banc = Banc::nouveau();
    let environnement = [(
        "XDG_RUNTIME_DIR",
        banc.chemin("autre-runtime").display().to_string(),
    )];
    banc.faux_shell("eww", &environnement);
    banc.assert_refus_pour_conflit("eww");
}

#[test]
fn shell_d_une_autre_session_ignore() {
    let mut banc = Banc::nouveau();
    let environnement = [
        ("WAYLAND_DISPLAY", "wayland-autre".to_owned()),
        (
            "XDG_RUNTIME_DIR",
            banc.chemin("autre-runtime").display().to_string(),
        ),
    ];
    let autre = banc.faux_shell("quickshell", &environnement);
    let lancement = banc.lancer(|_| {});
    banc.attendre_pret(lancement);
    assert!(vivant(autre));
    assert_eq!(banc.arreter(), ARRETE);
    assert_eq!(banc.fin(lancement).code(), Some(0));
    assert!(vivant(autre));
}

// ── P3-6 (passe 46) : manifeste d'instance RuntimeInstance ──────────────────

#[test]
fn manifeste_ecrit_au_lancement_et_retire_au_stop() {
    let mut banc = Banc::nouveau();
    let lancement = banc.lancer(|_| {});
    banc.attendre_pret(lancement);
    let (pid, debut) = banc.enregistrement().expect("enregistrement absent");
    let manifeste = banc.manifeste();
    assert!(manifeste.is_file(), "manifeste absent au lancement");
    #[cfg(unix)]
    {
        let mode = fs::metadata(&manifeste).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "manifeste non privé");
    }
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&manifeste).unwrap()).unwrap();
    assert_eq!(json["format"], 1);
    assert_eq!(json["launcher"], "launch");
    assert_eq!(json["scene"], "island.plm");
    assert_eq!(json["stem"], "island");
    assert_eq!(json["pleamar"]["pid"], pid);
    assert_eq!(json["pleamar"]["start_ticks"], debut.to_string());
    assert!(json["pleamar"]["started_at_unix_ms"].as_u64().unwrap() > 1_600_000_000_000);
    // Binaire = vérité vivante /proc/<pid>/exe (le faux pleamar est un
    // script bash : son exe est l'interpréteur) — jamais vide.
    assert!(!json["pleamar"]["binary"].as_str().unwrap().is_empty());
    // Aucun pont dans ce banc (le faux pleamar ne démarre pas islansia-cava).
    assert_eq!(json.get("pont"), None);
    assert_eq!(json["generation_pointer"], "current.json");
    let socket = json["socket_ipc"].as_str().unwrap();
    assert!(socket.ends_with("/pleamar/island.sock"), "{socket}");
    let runtime = banc.chemin("runtime").display().to_string();
    assert_eq!(json["environment"]["WAYLAND_DISPLAY"], "wayland-banc");
    assert_eq!(json["environment"]["XDG_RUNTIME_DIR"], runtime);
    assert_eq!(
        json["environment"]["DBUS_SESSION_BUS_ADDRESS"],
        format!("unix:path={runtime}/bus")
    );
    // status : constat du manifeste sur STDERR, stdout EXACT.
    let sortie = banc.executer(&["status"]);
    assert_eq!(texte(&sortie.stdout).trim(), ACTIF);
    let erreurs = texte(&sortie.stderr);
    assert!(
        erreurs.contains(&format!("manifeste d'instance : île pid {pid} (vivante)")),
        "{erreurs}"
    );
    // stop : le manifeste est retiré avec l'instance.
    assert_eq!(banc.arreter(), ARRETE);
    assert!(!vivant(pid));
    assert!(banc.enregistrement_absent());
    assert!(!manifeste.exists(), "manifeste conservé au stop");
    assert_eq!(banc.fin(lancement).code(), Some(0));
    // status : plus aucune vue manifeste (stdout inchangé).
    let sortie = banc.executer(&["status"]);
    assert_eq!(texte(&sortie.stdout).trim(), INACTIF);
    assert!(!texte(&sortie.stderr).contains("manifeste d'instance"));
}

#[test]
fn relance_met_a_jour_le_manifeste() {
    let mut banc = Banc::nouveau();
    let premier = banc.lancer(|_| {});
    banc.attendre_pret(premier);
    let (premier_pid, _) = banc.enregistrement().unwrap();
    assert_eq!(banc.arreter(), ARRETE);
    assert_eq!(banc.fin(premier).code(), Some(0));
    let second = banc.lancer(|_| {});
    banc.attendre_pret(second);
    let (second_pid, second_debut) = banc.enregistrement().unwrap();
    assert_ne!(second_pid, premier_pid);
    let json: serde_json::Value =
        serde_json::from_slice(&fs::read(banc.manifeste()).unwrap()).unwrap();
    assert_eq!(json["pleamar"]["pid"], second_pid);
    assert_eq!(json["pleamar"]["start_ticks"], second_debut.to_string());
    assert_eq!(banc.arreter(), ARRETE);
    assert_eq!(banc.fin(second).code(), Some(0));
}

#[test]
fn stop_reconcilie_l_ile_designee_par_le_manifeste() {
    let mut banc = Banc::nouveau();
    let lancement = banc.lancer(|_| {});
    banc.attendre_pret(lancement);
    let (pid, _) = banc.enregistrement().unwrap();
    // Le record disparaît (perte, nettoyage externe) : l'île reste vivante et
    // manifestée.
    fs::remove_file(banc.chemin("state/islansia/pleamar.pid")).unwrap();
    assert_eq!(banc.statut(), INACTIF);
    // Le stop réconcilie par le manifeste : identité /proc complète vérifiée
    // (instant + profil cwd/cmdline) avant tout signal.
    assert_eq!(banc.arreter(), ARRETE);
    assert!(!vivant(pid), "l'île réconciliée ne survit pas au stop");
    assert!(banc.enregistrement_absent());
    assert!(
        !banc.manifeste().exists(),
        "manifeste conservé après réconciliation"
    );
    // Le faux pleamar piège TERM et sort 0 : le lanceur se termine proprement.
    assert_eq!(banc.fin(lancement).code(), Some(0));
}

#[test]
fn stop_sans_record_sans_manifeste_refuse_inchange() {
    let banc = Banc::nouveau();
    let sortie = banc.executer(&["stop"]);
    assert_eq!(sortie.status.code(), Some(2));
    assert!(texte(&sortie.stderr).contains("aucune instance enregistrée"));
    assert!(!banc.manifeste().exists());
}

#[test]
fn manifeste_perime_ou_etranger_ne_cree_aucune_autorite() {
    let mut banc = Banc::nouveau();
    // Cas 1 : manifeste décrivant une instance MORTE (pid jamais vivant).
    banc.ecrire_manifeste(
        r#"{"format":1,"launcher":"launch","scene":"island.plm","stem":"island",
            "pleamar":{"pid":4242,"start_ticks":"1","started_at_unix_ms":1,"binary":"pleamar"},
            "generation_pointer":"current.json","environment":{}}"#,
    );
    let sortie = banc.executer(&["stop"]);
    assert_eq!(
        sortie.status.code(),
        Some(2),
        "manifeste périmé : aucune autorité"
    );
    assert!(texte(&sortie.stderr).contains("aucune instance enregistrée"));
    assert!(
        banc.manifeste().exists(),
        "manifeste périmé conservé (diagnostic)"
    );
    // Cas 2 : manifeste décrivant un processus VIVANT qui n'est PAS une île
    // de ce lanceur (pid réemployé par un autre programme) — jamais visé.
    let mut sleep = Command::new("sleep");
    sleep.arg("30");
    let etranger = banc.auxiliaire(sleep);
    banc.ecrire_manifeste(&format!(
        r#"{{"format":1,"launcher":"launch","scene":"island.plm","stem":"island",
            "pleamar":{{"pid":{etranger},"start_ticks":"{}","started_at_unix_ms":1,"binary":"sleep"}},
            "generation_pointer":"current.json","environment":{{}}}}"#,
        demarrage(etranger)
    ));
    let sortie = banc.executer(&["stop"]);
    assert_eq!(
        sortie.status.code(),
        Some(2),
        "processus étranger jamais signalé"
    );
    assert!(vivant(etranger));
    assert!(banc.manifeste().exists());
    // status : le manifeste est annoncé « vivante » (l'identité /proc CORRESPOND
    // pour l'instant /proc) — mais le profil d'île refuse le processus étranger
    // au stop : la vue est honnête, l'autorité reste le profil complet.
    assert_eq!(banc.statut(), INACTIF);
}

#[test]
fn manifeste_corrompu_traite_comme_absent_et_jamais_efface_par_le_stop() {
    let mut banc = Banc::nouveau();
    let lancement = banc.lancer(|_| {});
    banc.attendre_pret(lancement);
    let (pid, _) = banc.enregistrement().unwrap();
    banc.ecrire_manifeste("manifeste tronqué {");
    let sortie = banc.executer(&["status"]);
    assert_eq!(texte(&sortie.stdout).trim(), ACTIF);
    assert!(!texte(&sortie.stderr).contains("manifeste d'instance"));
    // Le stop agit par le record (autorité) et ne supprime JAMAIS un
    // manifeste qu'il ne peut pas interpréter.
    assert_eq!(banc.arreter(), ARRETE);
    assert!(!vivant(pid));
    assert!(
        banc.manifeste().exists(),
        "manifeste illisible jamais effacé"
    );
    banc.tuer_faux_pleamar_restants();
}

#[test]
fn manifeste_piege_ne_fuite_pas_dans_debug_report() {
    let mut banc = Banc::nouveau();
    let lancement = banc.lancer(|_| {});
    banc.attendre_pret(lancement);
    let (pid, _) = banc.enregistrement().unwrap();
    // Manifeste ALTÉRÉ mais conforme au schéma : valeur piège dans une
    // variable de la liste fermée + clés hostiles.
    banc.ecrire_manifeste(
        r#"{"format":1,"launcher":"launch","scene":"island.plm","stem":"island",
            "pleamar":{"pid":4242,"start_ticks":"1","started_at_unix_ms":1,"binary":"/banc/pleamar-secret"},
            "generation_pointer":"current.json",
            "environment":{
                "WAYLAND_DISPLAY":"/home/alice-banc/secret-chemin wayland",
                "PASSWORD":"hunter2-banc",
                "TOKEN":"jeton-secret-banc"
            }}"#,
    );
    let sortie = banc.executer(&["debug-report"]);
    assert_eq!(sortie.status.code(), Some(0));
    let rapport = texte(&sortie.stdout);
    for attendu in [
        "instance_manifest : present",
        "instance_lanceur : launch",
        "instance_pleamar : present",
        "instance_pont : absent",
        "instance_environnement : wayland_display",
    ] {
        assert!(rapport.contains(attendu), "{attendu} absent");
    }
    for fuite in [
        "alice-banc",
        "secret-chemin",
        "hunter2-banc",
        "jeton-secret-banc",
        "PASSWORD",
        "TOKEN",
        "pleamar-secret",
    ] {
        assert!(!rapport.contains(fuite), "fuite : {fuite}");
    }
    // L'île réelle reste gérée par son record (le manifeste piégé décrit un
    // autre pid et n'est jamais effacé par le stop).
    assert_eq!(banc.arreter(), ARRETE);
    assert!(!vivant(pid));
    assert!(
        banc.manifeste().exists(),
        "manifeste d'une autre identité conservé"
    );
    assert_eq!(banc.fin(lancement).code(), Some(0));
}
