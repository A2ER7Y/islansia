//! Manifeste d'instance (Phase 3 P3-6) : état groupé d'une instance Islansia
//! en marche, écrit en 0600 à `$XDG_STATE_HOME/islansia/instance.json`.
//!
//! Le manifeste REGROUPE des vues des records existants et ne les remplace
//! jamais : `pleamar.pid` / `pont.pid` (« pid instant ») restent l'AUTORITÉ
//! des pid, `current.json` reste l'autorité de la génération active (le
//! manifeste n'en porte qu'une RÉFÉRENCE, jamais une copie — un pointeur
//! copié deviendrait périmé à la première bascule). Le champ `start_ticks`
//! de chaque processus est le MIROIR de l'instant /proc du record du même
//! processus (capture unique à la naissance, écrite deux fois) : c'est lui
//! qui rend la réconciliation sûre face au réemploi d'un PID.
//!
//! Écriture : `atomic::write` (temporaires 0600 + renommage) — le manifeste
//! SE MET À JOUR à chaque relance (`launch`, `supervise`, relance N1) ;
//! `write_exclusive` serait faux ici (un second écrivain légitime doit
//! pouvoir remplacer l'état d'une instance morte). Un seul écrivain à la
//! fois : le lanceur ou le superviseur de l'instance courante.
//!
//! Lecture conservatrice (`ManifestState`) : absent = aucun état déduit ;
//! illisible (JSON tronqué, champ inconnu, format futur) = `Unreadable`,
//! jamais une erreur fatale — les consommateurs (arrêt, diagnostic,
//! récupération) dégradent honnêtement et n'inventent aucune autorité.
//!
//! Environnement capturé : liste FERMÉE (§20.1 r.8) de coordonnées de
//! session non secrètes — `WAYLAND_DISPLAY`, `XDG_RUNTIME_DIR`,
//! `DBUS_SESSION_BUS_ADDRESS`. Aucune variable qui pourrait porter un
//! secret (jeton, mot de passe, contenu personnel) n'est jamais capturée ;
//! les consommateurs filtrés (debug-report) n'énoncent que les NOMS des
//! clés de cette liste fermée, jamais les valeurs.

use crate::supervisor::pid_start_time;
use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Nom du fichier manifeste dans l'annuaire d'état (`$XDG_STATE_HOME/islansia`).
pub const INSTANCE_FILE: &str = "instance.json";

/// Référence au pointeur actif du store de générations (passe 24) : le
/// manifeste ne copie JAMAIS le contenu du pointeur ; les consommateurs le
/// relisent en direct à `$XDG_STATE_HOME/islansia/current.json`.
pub const GENERATION_POINTER: &str = "current.json";

/// Liste FERMÉE de l'environnement capturé (§20.1 r.8) : coordonnées de
/// session uniquement. Étendre cette liste exige de prouver que la variable
/// ne peut porter aucun secret ni contenu personnel.
pub const CHAMPS_ENVIRONNEMENT: [&str; 3] = [
    "WAYLAND_DISPLAY",
    "XDG_RUNTIME_DIR",
    "DBUS_SESSION_BUS_ADDRESS",
];

/// Qui a écrit le manifeste : le lanceur (`launch`), le superviseur
/// (`supervise`, voie ISLANSIA_WATCHDOG=1) ou le shell de relance N1
/// (`recuperation`) — valeurs fermées, jamais un texte libre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LauncherKind {
    Launch,
    Supervise,
    Recuperation,
}

impl LauncherKind {
    /// Étiquette stable pour les rapports filtrés (jamais un chemin, jamais
    /// une valeur d'environnement).
    pub fn label(self) -> &'static str {
        match self {
            LauncherKind::Launch => "launch",
            LauncherKind::Supervise => "supervise",
            LauncherKind::Recuperation => "recuperation",
        }
    }
}

/// Identité d'un processus de l'instance : pid, instant /proc du record
/// (miroir de `pleamar.pid` / `pont.pid`), instant de démarrage mural
/// (unix ms, capture à la naissance) et binaire (`/proc/<pid>/exe` quand
/// lisible, sinon le programme du lancement — la vérité vivante reste
/// `/proc/<pid>/exe`, relue par les diagnostics).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessInstance {
    pub pid: u32,
    pub start_ticks: String,
    pub started_at_unix_ms: u64,
    pub binary: String,
}

/// Le pont CAVA démarré par CE lanceur : absent quand la voie supervisée
/// tourne (elle ne démarre pas le pont, passes 19/41) ou quand aucun pont
/// n'a pu être lancé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PontInstance {
    pub pid: u32,
    pub start_ticks: String,
    pub started_at_unix_ms: u64,
    pub binary: String,
    /// Sortie cible du Color Engine (colors.json) — miroir du troisième
    /// champ du record `pont.pid`.
    pub cible: String,
}

/// Le manifeste d'instance : champs fermés (`deny_unknown_fields` — un
/// manifeste hostile ou d'un format futur est illisible, jamais partiellement
/// cru). Les valeurs d'environnement et les chemins restent dans ce fichier
/// privé 0600 ; aucun consommateur filtré ne les énonce.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeInstance {
    pub format: u32,
    pub launcher: LauncherKind,
    pub scene: String,
    pub stem: String,
    pub pleamar: ProcessInstance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pont: Option<PontInstance>,
    /// Socket IPC attendu de la scène (convention amont : pleamar sert
    /// `$XDG_RUNTIME_DIR/pleamar/<stem>.sock`) — champ de diagnostic,
    /// jamais énoncé par les consommateurs filtrés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket_ipc: Option<String>,
    pub generation_pointer: String,
    pub environment: BTreeMap<String, String>,
}

/// État du manifeste à la lecture : conservateur, sans erreur fatale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestState {
    /// Absent : aucune instance n'a été manifestée (ou stop propre).
    Absent,
    /// Présent mais illisible (JSON tronqué, champ inconnu, format futur) :
    /// aucun état n'en est déduit, l'anomalie reste annonçable.
    Unreadable,
    Present(RuntimeInstance),
}

impl RuntimeInstance {
    /// Capture l'état d'un processus vivant au moment du lancement : instant
    /// /proc (via `pid_start_time`, la même lecture que les records), instant
    /// mural unix ms, socket attendu et environnement de la liste fermée.
    /// Les écrivains Rust (superviseur, relance N1) l'utilisent ; le CLI
    /// construit la même structure depuis les arguments du lanceur bash.
    pub fn saisir(
        launcher: LauncherKind,
        scene: &str,
        stem: &str,
        pid: u32,
        binaire: &str,
    ) -> Result<Self> {
        let start_ticks = pid_start_time(pid).ok_or_else(|| {
            IslansiaError::InvalidState(format!(
                "instant de démarrage du processus {pid} illisible"
            ))
        })?;
        if scene.is_empty() || stem.is_empty() {
            return Err(IslansiaError::InvalidState(
                "scène ou stème vide pour le manifeste d'instance".to_owned(),
            ));
        }
        Ok(Self {
            format: 1,
            launcher,
            scene: scene.to_owned(),
            stem: stem.to_owned(),
            pleamar: ProcessInstance {
                pid,
                start_ticks,
                started_at_unix_ms: maintenant_unix_ms(),
                binary: binaire.to_owned(),
            },
            pont: None,
            socket_ipc: socket_attendu(stem),
            generation_pointer: GENERATION_POINTER.to_owned(),
            environment: Self::capturer_environnement(),
        })
    }

    /// Écriture atomique du manifeste (temporaires 0600 + renommage) : la
    /// mise à jour par une relance est légitime, contrairement à
    /// `write_exclusive` (réservé aux fichiers écrits une seule fois).
    pub fn write(&self, path: &Path) -> Result<()> {
        let mut payload = serde_json::to_vec_pretty(self)?;
        payload.push(b'\n');
        crate::atomic::write(path, &payload)
    }

    /// Lecture conservatrice : absent, illisible ou présent — jamais d'erreur
    /// fatale, jamais un manifeste partiellement cru.
    pub fn load(path: &Path) -> ManifestState {
        let Ok(bytes) = std::fs::read(path) else {
            return ManifestState::Absent;
        };
        match serde_json::from_slice::<RuntimeInstance>(&bytes) {
            Ok(manifeste) if manifeste.format == 1 => ManifestState::Present(manifeste),
            _ => ManifestState::Unreadable,
        }
    }

    /// Retrait best-effort (arrêt du stop, sortie du superviseur) : l'absence
    /// préalable n'est pas une erreur.
    pub fn remove(path: &Path) -> Result<()> {
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }

    /// Capture de l'environnement du processus courant : liste fermée
    /// uniquement, valeurs vides ignorées.
    pub fn capturer_environnement() -> BTreeMap<String, String> {
        Self::capturer_environnement_avec(|nom| std::env::var(nom).ok())
    }

    /// Variante injectable pour les tests (l'environnement d'un processus de
    /// test est global et partagé entre fils d'exécution parallèles).
    pub fn capturer_environnement_avec(
        lookup: impl Fn(&str) -> Option<String>,
    ) -> BTreeMap<String, String> {
        CHAMPS_ENVIRONNEMENT
            .iter()
            .filter_map(|nom| {
                lookup(nom)
                    .filter(|valeur| !valeur.is_empty())
                    .map(|valeur| ((*nom).to_owned(), valeur))
            })
            .collect()
    }
}

/// Socket IPC attendu de la scène : la convention amont sert
/// `$XDG_RUNTIME_DIR/pleamar/<stem>.sock` (socket primaire du stème ; une
/// seconde instance du même stème répond sous `<stem>-<pid>.sock`, passe 39).
/// Sans `XDG_RUNTIME_DIR`, aucune attente n'est écrite.
fn socket_attendu(stem: &str) -> Option<String> {
    std::env::var("XDG_RUNTIME_DIR")
        .ok()
        .filter(|runtime| !runtime.is_empty())
        .map(|runtime| format!("{runtime}/pleamar/{stem}.sock"))
}

fn maintenant_unix_ms() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemple(pid: u32, start_ticks: &str) -> RuntimeInstance {
        RuntimeInstance {
            format: 1,
            launcher: LauncherKind::Launch,
            scene: "island.plm".to_owned(),
            stem: "island".to_owned(),
            pleamar: ProcessInstance {
                pid,
                start_ticks: start_ticks.to_owned(),
                started_at_unix_ms: 1_731_590_000_123,
                binary: "/bin/pleamar".to_owned(),
            },
            pont: Some(PontInstance {
                pid: pid + 1,
                start_ticks: "999".to_owned(),
                started_at_unix_ms: 1_731_590_000_456,
                binary: "/bin/islansia-cava".to_owned(),
                cible: "/data/pleamar/island/state/colors.json".to_owned(),
            }),
            socket_ipc: Some("/run/user/99/pleamar/island.sock".to_owned()),
            generation_pointer: GENERATION_POINTER.to_owned(),
            environment: BTreeMap::from([
                ("WAYLAND_DISPLAY".to_owned(), "wayland-banc".to_owned()),
                (
                    "DBUS_SESSION_BUS_ADDRESS".to_owned(),
                    "unix:path=/run/user/99/bus".to_owned(),
                ),
            ]),
        }
    }

    #[test]
    fn ecriture_en_0600_et_champs_exact_aller_retour() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(INSTANCE_FILE);
        let manifeste = exemple(4242, "1234567");
        manifeste.write(&path).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "manifeste non privé");
        }
        match RuntimeInstance::load(&path) {
            ManifestState::Present(relu) => assert_eq!(relu, manifeste),
            autre => panic!("état inattendu : {autre:?}"),
        }
    }

    #[test]
    fn mise_a_jour_ecrase_et_garde_le_dernier_etat() {
        // Contrairement à write_exclusive (inventaire, passe 44), le
        // manifeste SE MET À JOUR : la relance remplace l'état précédent.
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(INSTANCE_FILE);
        exemple(4242, "1").write(&path).unwrap();
        let relance = exemple(4243, "2");
        relance.write(&path).unwrap();
        match RuntimeInstance::load(&path) {
            ManifestState::Present(relu) => assert_eq!(relu, relance),
            autre => panic!("état inattendu : {autre:?}"),
        }
    }

    #[test]
    fn suppression_puis_absence_idempotente() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(INSTANCE_FILE);
        assert!(matches!(
            RuntimeInstance::load(&path),
            ManifestState::Absent
        ));
        exemple(4242, "1").write(&path).unwrap();
        RuntimeInstance::remove(&path).unwrap();
        assert!(matches!(
            RuntimeInstance::load(&path),
            ManifestState::Absent
        ));
        // Un second retrait (stop concurrent, sortie du superviseur) n'échoue pas.
        RuntimeInstance::remove(&path).unwrap();
    }

    #[test]
    fn lecture_conservatrice_de_tout_manifeste_hors_format() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(INSTANCE_FILE);
        for (nom, contenu) in [
            ("garbage", b"pas du json".to_vec()),
            (
                "tronque",
                br#"{"format": 1, "launcher": "launch", "sc"#.to_vec(),
            ),
            (
                "format_futur",
                br#"{"format": 2, "launcher": "launch"}"#.to_vec(),
            ),
            (
                "champ_inconnu",
                br#"{"format": 1, "launcher": "launch", "scene": "island.plm", "stem": "island",
                    "pleamar": {"pid": 1, "start_ticks": "1", "started_at_unix_ms": 1, "binary": "pleamar"},
                    "generation_pointer": "current.json", "environment": {}, "piege": "valeur"}"#
                    .to_vec(),
            ),
        ] {
            std::fs::write(&path, &contenu).unwrap();
            assert!(
                matches!(RuntimeInstance::load(&path), ManifestState::Unreadable),
                "{nom} cru comme présent"
            );
        }
    }

    #[test]
    fn environnement_capture_limitee_a_la_liste_fermee() {
        let capture = RuntimeInstance::capturer_environnement_avec(|nom| match nom {
            "WAYLAND_DISPLAY" => Some("wayland-banc".to_owned()),
            "XDG_RUNTIME_DIR" => Some(String::new()), // vide : ignoré
            "DBUS_SESSION_BUS_ADDRESS" => None,       // absent : ignoré
            autre => panic!("variable hors liste fermée sondée : {autre}"),
        });
        assert_eq!(
            capture,
            BTreeMap::from([("WAYLAND_DISPLAY".to_owned(), "wayland-banc".to_owned())])
        );
    }

    #[test]
    fn saisir_capture_l_instant_proc_le_socket_et_la_reference_du_pointeur() {
        let pid = std::process::id();
        let manifeste = RuntimeInstance::saisir(
            LauncherKind::Supervise,
            "island.plm",
            "island",
            pid,
            "pleamar",
        )
        .unwrap();
        assert_eq!(manifeste.launcher, LauncherKind::Supervise);
        assert_eq!(manifeste.pleamar.pid, pid);
        assert_eq!(
            manifeste.pleamar.start_ticks,
            pid_start_time(pid).unwrap(),
            "miroir de l'instant /proc du record"
        );
        assert_eq!(manifeste.generation_pointer, GENERATION_POINTER);
        assert!(manifeste.pont.is_none());
        if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR") {
            assert_eq!(
                manifeste.socket_ipc.as_deref(),
                Some(format!("{runtime}/pleamar/island.sock").as_str())
            );
        }
        for nom in manifeste.environment.keys() {
            assert!(
                CHAMPS_ENVIRONNEMENT.contains(&nom.as_str()),
                "variable hors liste fermée capturée : {nom}"
            );
        }
        // Un pid mort (jamais vu) est refusé sans manifeste écrit.
        assert!(RuntimeInstance::saisir(
            LauncherKind::Supervise,
            "island.plm",
            "island",
            u32::MAX,
            "pleamar"
        )
        .is_err());
    }
}
