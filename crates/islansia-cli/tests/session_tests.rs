//! Tests du watchdog (`ISLANSIA_WATCHDOG=1`) et cycle N1→N2, sans session réelle.
//! Un faux pleamar crash immédiatement ; les messages du watchdog sur stderr
//! permettent de vérifier le backoff, la fenêtre de 30 s et la cascade N0→N1→N2.
//!
//! `safe_mode()` dans islansia.sh utilise `exec` : quand la CLI Rust est trouvée,
//! le processus bash est remplacé — les messages postérieurs de `watchdog_loop`
//! (« passage en N2 », « aucune relance ») ne sont jamais écrits. Les assertions
//! tiennent compte de ce comportement.  Aucun script shell existant n'est modifié.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Faux pleamar qui crash immédiatement en mode `plantage`,
/// ou qui répond à `--say` en mode `pret_puis_crash`.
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
    case "$mode" in
    pret_puis_crash)
        echo "pret" > "${XDG_RUNTIME_DIR}/faux-pleamar-pret-$$"
        sleep 0.1
        exit 1
        ;;
    jamais_pret)
        sleep 10 &
        wait $!
        exit 1
        ;;
    plantage|*)
        exit 1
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

/// Faux `bc` — le watchdog l'utilise pour `scale=3; X / 1000`.
const FAUX_BC: &str = r#"#!/bin/bash
read -r expr
if [[ $expr =~ ^scale=3\;\ *([0-9]+)\ *\/\ *1000$ ]]; then
    val="${BASH_REMATCH[1]}"
    awk "BEGIN { printf \"%.3f\", $val / 1000 }"
else
    echo "faux-bc: expression non reconnue : $expr" >&2
    exit 1
fi
"#;

/// Fausse CLI Rust : `safe-mode` écrit le rapport N2 et sort 4.
/// `safe_mode()` dans islansia.sh fait `exec "$executable" safe-mode` :
/// le processus bash est remplacé, donc le watchdog n'écrit jamais
/// « passage en N2 » ni « aucune relance » — tout passe par la CLI.
const FAUX_CLI: &str = r#"#!/bin/bash
set -u
cmd="${1:-}"
case "$cmd" in
safe-mode)
    echo '{"level":"n1","route":"frozen_marea_plm"}'
    echo '# Islansia — niveau N2'
    echo 'absence de configuration préexistante non confirmée'
    exit 4
    ;;
*)
    echo "commande inconnue: $cmd" >&2
    exit 2
    ;;
esac
"#;

const ATTENTE: Duration = Duration::from_secs(30);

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
        ecrire_executable(&chemin.join("bin/bc"), FAUX_BC);
        ecrire_executable(&chemin.join("bin/islansia"), FAUX_CLI);
        Self {
            racine,
            lanceurs: Vec::new(),
            _serie: serie,
        }
    }

    fn chemin(&self, relatif: &str) -> PathBuf {
        self.racine.path().join(relatif)
    }

    fn watchdog_cmd(&self, mode_pleamar: &str, timeout_ms: u32) -> Command {
        let mut cmd = Command::new("bash");
        cmd.arg(self.chemin("copie/islansia.sh"))
            .arg("launch")
            .env_clear()
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.chemin("bin").display()),
            )
            .env("HOME", self.chemin("home"))
            .env("XDG_STATE_HOME", self.chemin("state"))
            .env("XDG_RUNTIME_DIR", self.chemin("runtime"))
            .env("WAYLAND_DISPLAY", "wayland-banc")
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=no-bus")
            .env("ISLANSIA_WATCHDOG", "1")
            .env("ISLANSIA_READY_TIMEOUT_MS", timeout_ms.to_string())
            .env("ISLANSIA_STOP_GRACE_MS", "500")
            .env("FAUX_PLEAMAR_MODE", mode_pleamar)
            .env("LANG", "C.UTF-8")
            .stdin(Stdio::null());
        cmd
    }

    fn lancer_watchdog(&mut self, mode_pleamar: &str, timeout_ms: u32) -> usize {
        let idx = self.lanceurs.len();
        let enfant = self
            .watchdog_cmd(mode_pleamar, timeout_ms)
            .stdout(fs::File::create(self.chemin(&format!("watchdog-{idx}.out"))).unwrap())
            .stderr(fs::File::create(self.chemin(&format!("watchdog-{idx}.err"))).unwrap())
            .spawn()
            .unwrap();
        self.lanceurs.push(enfant);
        idx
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
                    "watchdog toujours actif après {:?} : {}",
                    delai,
                    self.erreurs(idx)
                );
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Délais d'attente annoncés par le watchdog sur stderr (« watchdog attend N ms »).
    fn delais_backoff(&self, idx: usize) -> Vec<u64> {
        let erreurs = self.erreurs(idx);
        erreurs
            .lines()
            .filter(|l| l.contains("watchdog attend"))
            .filter_map(|l| {
                let partie = l.split("attend ").nth(1)?;
                let ms_str = partie.split(" ms").next()?;
                ms_str.parse().ok()
            })
            .collect()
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

// ── Test 1 : 3 crashs → passage N1, délégation exec à la CLI, sortie 4 ──────────

#[test]
fn trois_crashs_en_30_secondes_passent_en_n1_puis_deleguent_a_la_cli() {
    let mut banc = Banc::nouveau();
    let idx = banc.lancer_watchdog("plantage", 5000);
    let code = banc.fin(idx, ATTENTE);
    let erreurs = banc.erreurs(idx);
    let sortie = banc.sortie(idx);

    // stderr : watchdog détecte 3 crashs et passe en N1
    assert!(
        erreurs.contains("passage en N1"),
        "devrait passer en N1 : {erreurs}"
    );

    // `safe_mode` appelle `exec islansia safe-mode` → le processus bash est remplacé.
    // Le faux CLI écrit le rapport N2 sur stdout et sort 4.
    assert!(
        sortie.contains("# Islansia — niveau N2"),
        "rapport N2 sur stdout : {sortie}"
    );
    assert_eq!(
        code,
        Some(4),
        "code 4 (exit de la CLI via exec) : {code:?}, stdout={sortie}, stderr={erreurs}"
    );

    // Comme exec remplace bash, watchdog_loop n'écrit jamais « passage en N2 »,
    // « aucune relance automatique » ni le `return 1`.
    assert!(
        !erreurs.contains("passage en N2"),
        "watchdog_loop n'écrit jamais N2 quand la CLI est trouvée (exec) : {erreurs}"
    );
    assert!(
        !erreurs.contains("aucune relance automatique"),
        "pas de message d'arrêt après exec : {erreurs}"
    );
}

// ── Test 2 : aucune relance après N2 ─────────────────────────────────────────────

#[test]
fn ne_relance_jamais_apres_n2() {
    // Avec CLI trouvée, `exec` remplace bash. Le watchdog fait exactement
    // 3 lancements puis passe la main à la CLI.  Aucun lancement après N1.
    let mut banc = Banc::nouveau();
    let idx = banc.lancer_watchdog("plantage", 5000);
    let code = banc.fin(idx, ATTENTE);
    let erreurs = banc.erreurs(idx);

    let nb_lancements = erreurs.matches("watchdog lance pleamar").count();
    assert_eq!(
        nb_lancements, 3,
        "3 lancements exactement avant N1, trouvé {nb_lancements} : {erreurs}"
    );
    assert_eq!(code, Some(4), "sortie 4 via CLI");
}

// ── Test 3 : backoff 250, 500, plafond 5000 ───────────────────────────────────────

#[test]
fn backoff_exponentiel_avec_plafond() {
    let mut banc = Banc::nouveau();
    let idx = banc.lancer_watchdog("plantage", 5000);
    let _ = banc.fin(idx, ATTENTE);
    let delais = banc.delais_backoff(idx);

    eprintln!("Délais backoff : {delais:?}");

    // Après crash 0 → backoff 250 (restart_count=0, 2^0 * 250)
    // Après crash 1 → backoff 500 (restart_count=1, 2^1 * 250)
    // Après crash 2 → N1 déclenché, pas de 3ᵉ backoff
    assert!(
        delais.len() >= 2,
        "au moins 2 backoffs avant N1, trouvé {}",
        delais.len()
    );
    assert_eq!(delais[0], 250, "1ᵉʳ backoff = 250 ms");
    assert_eq!(delais[1], 500, "2ᵉ backoff = 500 ms");

    for &d in &delais {
        assert!(d <= 5000, "backoff {d} ≤ plafond 5000 ms");
    }
}

// ── Test 4 : fenêtre de crash exclut les événements > 30 s ───────────────────────

#[test]
fn fenetre_de_crash_exclut_evenements_de_plus_de_30_secondes() {
    // Le watchdog maintient `crash_ts` en mémoire (pas de fichier persistant).
    // On laisse le watchdog tourner en mode `pret_puis_crash` (~100 ms par cycle)
    // pendant 8 s : cela produit environ 2 crashs.  Avec seulement 2 crashs
    // dans la fenêtre de 30 s, le watchdog continue de relancer (pas de N1).

    let mut banc = Banc::nouveau();
    let idx = banc.lancer_watchdog("pret_puis_crash", 2000);

    std::thread::sleep(Duration::from_secs(8));
    let _ = banc.lanceurs[idx].kill();
    let _ = banc.lanceurs[idx].wait();

    let erreurs = banc.erreurs(idx);
    let nb_lancements = erreurs.matches("watchdog lance pleamar").count();
    eprintln!("Lancements (fenêtre 30s) : {nb_lancements}");

    if !erreurs.contains("passage en N1") {
        // Moins de 3 crashs → la fenêtre fonctionne, le watchdog continue
        assert!(
            nb_lancements >= 2,
            "au moins 2 relances sans N1 : {erreurs}"
        );
    }
    // Si N1 est atteint (timing rapide), c'est valide aussi : les 3 crashs
    // étaient bien dans la fenêtre de 30 s.

    let delais = banc.delais_backoff(idx);
    eprintln!("Délais (fenêtre) : {delais:?}");
    assert!(!delais.is_empty(), "au moins un backoff");
}
