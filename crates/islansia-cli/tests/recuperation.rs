//! Route N1 « dernière génération valide » de bout en bout : bascule du pointeur,
//! lancement du shell depuis le payload devenu courant, sonde de readiness par
//! l'IPC de la scène, rétablissement du pointeur en cas d'échec.
//!
//! T1 utilise le binaire pleamar épinglé et une session KWin virtuelle isolée
//! (aucun contact avec le bureau réel, même mécanique que `session_jetable.sh`) ;
//! il est ignoré quand pleamar ou KWin sont absents. T2 simule un shell qui meurt
//! avant la readiness et vérifie la transaction (pointeur rétabli, rapport N2).

use islansia_core::generation::GenerationStore;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

const SCENE: &str = "sonde-n1.plm";
const SOCKET: &str = "bench-n1";

static SERIE: Mutex<()> = Mutex::new(());

/// Binaire pleamar épinglé (`Islansia-amont/pleamar/target/release/pleamar`),
/// résolu depuis la racine du dépôt.
fn pleamar_epingle() -> Option<PathBuf> {
    let chemin = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../Islansia-amont/pleamar/target/release/pleamar");
    chemin.canonicalize().ok().filter(|p| p.is_file())
}

struct Banc {
    racine: tempfile::TempDir,
    _serie: MutexGuard<'static, ()>,
    kwin: Option<Child>,
}

impl Banc {
    fn nouveau() -> Self {
        let serie = SERIE.lock().unwrap_or_else(|erreur| erreur.into_inner());
        let racine = tempfile::tempdir().unwrap();
        for dossier in ["home", "state", "runtime"] {
            fs::create_dir_all(racine.path().join(dossier)).unwrap();
        }
        fs::set_permissions(
            racine.path().join("runtime"),
            fs::Permissions::from_mode(0o700),
        )
        .unwrap();
        Self {
            racine,
            _serie: serie,
            kwin: None,
        }
    }

    fn chemin(&self, relatif: &str) -> PathBuf {
        self.racine.path().join(relatif)
    }

    fn etat_islansia(&self) -> PathBuf {
        self.chemin("state/islansia")
    }

    /// Le store, construit exactement comme la CLI : racine UNIQUE = annuaire
    /// d'état islansia — le store crée lui-même `generations/` dessous (le
    /// double `generations/generations` est corrigé, passe 24).
    fn store(&self) -> GenerationStore {
        GenerationStore::new(self.etat_islansia())
    }

    /// Deux générations activées : la première saine, la seconde active (celle
    /// « qui plante »). Rend les deux identifiants.
    fn deux_generations(&self) -> (String, String) {
        let source = self.chemin("source");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join(SCENE), "scene SondeN1 {}\n").unwrap();
        let store = self.store();
        let premier = store.stage(&source, Default::default()).unwrap();
        store.activate(&premier.generation, |_| Ok(())).unwrap();
        let second = store.stage(&source, Default::default()).unwrap();
        store.activate(&second.generation, |_| Ok(())).unwrap();
        (premier.generation, second.generation)
    }

    /// Session KWin virtuelle isolée : bus D-Bus privé, socket Wayland dans le
    /// runtime du banc, sortie quand le fichier sentinelle apparaît.
    fn demarrer_kwin(&mut self) {
        let sentinelle = self.chemin("sentinel");
        let script = self.chemin("session.sh");
        fs::write(
            &script,
            format!(
                "#!/bin/sh\nwhile [ ! -e {} ]; do sleep 0.1; done\n",
                sentinelle.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let mut commande = Command::new("dbus-run-session");
        commande
            .arg("--")
            .arg("kwin_wayland")
            .args([
                "--virtual",
                "--socket",
                SOCKET,
                "--width",
                "1280",
                "--height",
                "720",
                "--no-lockscreen",
                "--no-global-shortcuts",
                "--no-kactivities",
                "--exit-with-session",
            ])
            .arg(&script)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", self.chemin("home"))
            .env("XDG_CONFIG_HOME", self.chemin("home/.config"))
            .env("XDG_DATA_HOME", self.chemin("home/.local/share"))
            .env("XDG_RUNTIME_DIR", self.chemin("runtime"))
            .env("LANG", "C.UTF-8")
            .stdin(Stdio::null())
            .stdout(fs::File::create(self.chemin("kwin.log")).unwrap())
            .stderr(fs::File::create(self.chemin("kwin.err")).unwrap());
        let enfant = commande.spawn().expect("dbus-run-session doit se lancer");
        self.kwin = Some(enfant);
        let socket = self.chemin("runtime").join(SOCKET);
        let limite = Instant::now() + Duration::from_secs(30);
        while !socket.exists() {
            assert!(
                Instant::now() < limite,
                "socket KWin jamais apparu : {}",
                fs::read_to_string(self.chemin("kwin.err")).unwrap_or_default()
            );
            thread::sleep(Duration::from_millis(200));
        }
    }

    fn commande(&self, chemin_pleamar: &Path) -> Command {
        let mut commande = Command::new(env!("CARGO_BIN_EXE_islansia"));
        commande
            .arg("safe-mode")
            .env_clear()
            .env(
                "PATH",
                format!(
                    "{}:/usr/bin:/bin",
                    chemin_pleamar.parent().unwrap().display()
                ),
            )
            .env("HOME", self.chemin("home"))
            .env("XDG_STATE_HOME", self.chemin("state"))
            .env("XDG_RUNTIME_DIR", self.chemin("runtime"))
            .env("WAYLAND_DISPLAY", SOCKET)
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=no-bus")
            .env("ISLANSIA_READY_TIMEOUT_MS", "20000")
            .env("ISLANSIA_STOP_GRACE_MS", "800");
        commande
    }

    fn rapport(&self) -> PathBuf {
        self.etat_islansia().join("n2-report.md")
    }

    fn enregistrement(&self) -> PathBuf {
        self.etat_islansia().join("pleamar.pid")
    }

    fn assert_sans_chemin(&self, texte: &str) {
        let racine = self.racine.path().to_string_lossy().into_owned();
        assert!(!texte.contains(&racine), "chemin exposé : {texte}");
    }
}

impl Drop for Banc {
    fn drop(&mut self) {
        // La sentinelle fait sortir kwin_wayland (--exit-with-session) : aucun
        // orphelin ne subsiste après le banc.
        let _ = fs::File::create(self.chemin("sentinel"));
        if let Some(enfant) = self.kwin.as_mut() {
            let limite = Instant::now() + Duration::from_secs(10);
            while enfant.try_wait().unwrap().is_none() {
                if Instant::now() >= limite {
                    let _ = enfant.kill();
                    let _ = enfant.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

fn texte(octets: &[u8]) -> String {
    String::from_utf8(octets.to_vec()).unwrap()
}

/// Faux pleamar partagé par les tests : `--check` accepte tout, `--scene` meurt
/// immédiatement, `--say` répond « pas de scène ». Rend son chemin.
fn ecrire_faux_pleamar_mort(banc: &Banc) -> PathBuf {
    let bin = banc.chemin("bin");
    fs::create_dir_all(&bin).unwrap();
    let faux = bin.join("pleamar");
    fs::write(
        &faux,
        "#!/bin/bash\ncase \"${1:-}\" in\n--check) exit 0 ;;\n--scene) exit 1 ;;\n--say) echo \"there is no scene running\" >&2; exit 1 ;;\n*) exit 2 ;;\nesac\n",
    )
    .unwrap();
    fs::set_permissions(&faux, fs::Permissions::from_mode(0o755)).unwrap();
    faux
}

fn vivant_avec_scene(pid: u32) -> Option<String> {
    let statut = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let suite = statut.split(") ").nth(1)?;
    let etat = suite.split_whitespace().next()?;
    if etat.starts_with('Z') || etat.starts_with('X') {
        return None;
    }
    let ligne = fs::read_to_string(format!("/proc/{pid}/cmdline")).ok()?;
    Some(ligne.replace('\0', " "))
}

fn tuer(pid: u32) {
    let _ = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status();
    let limite = Instant::now() + Duration::from_secs(5);
    while vivant_avec_scene(pid).is_some() {
        if Instant::now() >= limite {
            let _ = Command::new("kill")
                .args(["-KILL", &pid.to_string()])
                .status();
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// La route N1 lance le shell depuis le payload restauré, sonde sa readiness par
/// l'IPC, laisse le shell en marche détaché et écrit l'enregistrement PID.
#[test]
fn generation_precedente_lance_le_shell_et_le_sonde_bout_en_bout() {
    let Some(pleamar) = pleamar_epingle() else {
        eprintln!("pleamar épinglé absent : test ignoré (aucune session de secours simulée)");
        return;
    };
    if Command::new("kwin_wayland")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("kwin_wayland absent : test ignoré (aucune session virtuelle possible)");
        return;
    }
    let mut banc = Banc::nouveau();
    banc.demarrer_kwin();
    let (premier, second) = banc.deux_generations();

    let sortie: Output = banc.commande(&pleamar).output().unwrap();
    assert_eq!(
        sortie.status.code(),
        Some(0),
        "stdout={} stderr={}",
        texte(&sortie.stdout),
        texte(&sortie.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&sortie.stdout).unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "level": "n1", "route": "restore_last_valid_generation" })
    );

    // Le pointeur est resté sur la génération restaurée.
    let store = banc.store();
    assert_eq!(store.current().unwrap().unwrap().generation, premier);
    assert_ne!(premier, second);

    // L'enregistrement PID du lanceur est écrit en 0600, au format « pid start ».
    let enregistrement = banc.enregistrement();
    let contenu = fs::read_to_string(&enregistrement).unwrap();
    let parties = contenu.trim().split(' ').collect::<Vec<_>>();
    assert_eq!(parties.len(), 2, "{contenu}");
    let pid: u32 = parties[0].parse().unwrap();
    assert!(
        parties[1].chars().all(|c| c.is_ascii_digit()),
        "instant de démarrage attendu : {contenu}"
    );
    assert_eq!(
        fs::metadata(&enregistrement).unwrap().permissions().mode() & 0o777,
        0o600
    );

    // Le shell survit à la sortie de la CLI et porte bien la scène du payload.
    let ligne = vivant_avec_scene(pid)
        .unwrap_or_else(|| panic!("shell de récupération mort après la sortie de la CLI"));
    assert!(ligne.contains("--scene sonde-n1.plm"), "{ligne}");
    tuer(pid);
    assert!(vivant_avec_scene(pid).is_none(), "shell non arrêté");
    banc.assert_sans_chemin(&texte(&sortie.stdout));
}

/// Un shell qui meurt avant la readiness rétablit l'ancien pointeur et la cascade
/// se poursuit jusqu'au rapport N2 (roue figée absente, aucune substitution).
#[test]
fn shell_jamais_pret_retablit_le_pointeur_puis_rapport_n2() {
    let banc = Banc::nouveau();
    let (premier, second) = banc.deux_generations();

    // Faux pleamar : --check accepte tout, --scene meurt immédiatement.
    let faux = ecrire_faux_pleamar_mort(&banc);

    let sortie = banc
        .commande(&faux)
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    assert_eq!(sortie.status.code(), Some(4), "{}", texte(&sortie.stderr));
    let rapport = texte(&sortie.stdout);
    for attendu in [
        "shell de récupération jamais prêt",
        "absence de configuration préexistante non confirmée",
        "# Islansia — niveau N2",
    ] {
        assert!(rapport.contains(attendu), "{attendu} absent : {rapport}");
    }
    // Le rapport écrit en 0600 est identique à celui affiché.
    assert_eq!(fs::read_to_string(banc.rapport()).unwrap(), rapport);
    assert_eq!(
        fs::metadata(banc.rapport()).unwrap().permissions().mode() & 0o777,
        0o600
    );

    // La transaction a rétabli le pointeur d'avant bascule (la génération active
    // « qui plante »), sans jamais prétendre avoir récupéré la session.
    let store = banc.store();
    assert_eq!(store.current().unwrap().unwrap().generation, second);
    assert_ne!(premier, second);
    assert!(
        !banc.enregistrement().exists(),
        "enregistrement PID écrit pour un shell mort"
    );
    banc.assert_sans_chemin(&rapport);
}

/// Racine unique (passe 24) : la CLI et le store pointent la MÊME arborescence —
/// `current.json` et `generations/` vivent directement sous l'état islansia, le
/// doublon `generations/generations` est absent, et le rollback exécuté par le
/// binaire réel opère bien sur ces chemins.
#[test]
fn la_cli_et_le_store_partagent_la_meme_racine_sans_double_generations() {
    let banc = Banc::nouveau();
    let (premier, second) = banc.deux_generations();
    let etat = banc.etat_islansia();

    // Chemins réels écrits par le store utilisé par la CLI : un seul niveau.
    assert!(
        etat.join("current.json").is_file(),
        "pointeur à la racine de l'état"
    );
    assert!(
        etat.join("generations")
            .join(&premier)
            .join("payload")
            .join(SCENE)
            .is_file(),
        "génération à un seul niveau sous l'état"
    );
    assert!(
        !etat.join("generations/generations").exists(),
        "le doublon generations/generations ne doit plus exister"
    );
    assert!(
        etat.join("store.lock").is_file(),
        "verrou du store à la racine"
    );

    // Le binaire réel (safe-mode) opère sur cette même racine : le rollback
    // bascule le pointeur partagé puis le rétablit à l'état d'avant bascule.
    let faux = ecrire_faux_pleamar_mort(&banc);
    let sortie = banc
        .commande(&faux)
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    assert_eq!(sortie.status.code(), Some(4), "{}", texte(&sortie.stderr));
    let store = banc.store();
    assert_eq!(
        store.current_pointer().unwrap().unwrap().generation,
        second,
        "le pointeur physique lu par le store est celui écrit par la CLI"
    );
    assert!(
        fs::read_to_string(etat.join("current.json"))
            .unwrap()
            .contains(&second),
        "current.json sous l'état est LE pointeur utilisé"
    );
    banc.assert_sans_chemin(&texte(&sortie.stdout));
}
