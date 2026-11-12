//! Inventaire de l’existant et cascade de secours de la CLI, en environnement vidé : la roue
//! figée est simulée par un script, sans session graphique ni configuration réelle.

use islansia_core::adapter::{CompositorSnapshot, SuspensionToken};
use islansia_core::capability::CompositorKind;
use islansia_core::safe_mode::PreexistingRecord;
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};

/// Consigne ses arguments, son dossier courant et `PLEAMAR_NO_RELAUNCH`, puis sort avec le
/// code demandé.
const FAUSSE_ROUE: &str = r#"#!/bin/sh
printf '%s\n' "$*" "$(pwd -P)" "${PLEAMAR_NO_RELAUNCH:-}" > "$FAUSSE_ROUE_TRACE"
exit "${FAUSSE_ROUE_CODE:-0}"
"#;

struct Banc {
    racine: tempfile::TempDir,
}

impl Banc {
    fn new() -> Self {
        let racine = tempfile::tempdir().unwrap();
        for dossier in ["home", "config", "state", "cache", "tmp", "roue"] {
            std::fs::create_dir(racine.path().join(dossier)).unwrap();
        }
        let roue = racine.path().join("roue/pleamar");
        std::fs::write(&roue, FAUSSE_ROUE).unwrap();
        std::fs::set_permissions(&roue, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(racine.path().join("roue/marea.plm"), "scene Roue {}\n").unwrap();
        Self { racine }
    }

    fn chemin(&self, relatif: &str) -> PathBuf {
        self.racine.path().join(relatif)
    }

    /// Aucune variable de la session réelle n’est transmise.
    fn commande(&self) -> Command {
        let mut commande = Command::new(env!("CARGO_BIN_EXE_islansia"));
        commande
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", self.chemin("home"))
            .env("XDG_CONFIG_HOME", self.chemin("config"))
            .env("XDG_STATE_HOME", self.chemin("state"))
            .env("XDG_CACHE_HOME", self.chemin("cache"))
            .env("TMPDIR", self.chemin("tmp"));
        commande
    }

    fn executer(&self, arguments: &[&str]) -> Output {
        self.commande().args(arguments).output().unwrap()
    }

    fn secours_avec_roue(&self, code: &str) -> Output {
        self.commande()
            .arg("safe-mode")
            .env("ISLANSIA_FROZEN_PLEAMAR", self.chemin("roue/pleamar"))
            .env("ISLANSIA_FROZEN_MAREA", self.chemin("roue/marea.plm"))
            .env("FAUSSE_ROUE_TRACE", self.chemin("tmp/trace"))
            .env("FAUSSE_ROUE_CODE", code)
            .output()
            .unwrap()
    }

    fn trace(&self) -> Option<String> {
        std::fs::read_to_string(self.chemin("tmp/trace")).ok()
    }

    fn inventaire(&self) -> PathBuf {
        self.chemin("state/islansia/preexisting.json")
    }

    fn rapport(&self) -> PathBuf {
        self.chemin("state/islansia/n2-report.md")
    }

    fn assert_sans_chemin(&self, texte: &str) {
        let racine = self.racine.path().to_string_lossy().into_owned();
        assert!(!texte.contains(&racine), "chemin exposé : {texte}");
    }
}

fn texte(octets: &[u8]) -> String {
    String::from_utf8(octets.to_vec()).unwrap()
}

fn mode(chemin: &std::path::Path) -> u32 {
    std::fs::metadata(chemin).unwrap().permissions().mode() & 0o777
}

#[test]
fn inventaire_inconnu_par_defaut_sans_ecriture() {
    let banc = Banc::new();
    let sortie = banc.executer(&["inventory", "status"]);
    assert_eq!(sortie.status.code(), Some(0));
    let json: Value = serde_json::from_slice(&sortie.stdout).unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "preexisting": "unknown", "detected": [] })
    );
    assert_eq!(
        std::fs::read_dir(banc.chemin("state")).unwrap().count(),
        0,
        "status a écrit dans l’état"
    );
}

#[test]
fn configuration_detectee_par_types_et_vide_refuse() {
    let banc = Banc::new();
    std::fs::create_dir(banc.chemin("config/quickshell")).unwrap();
    std::fs::write(
        banc.chemin("config/plasma-org.kde.plasma.desktop-appletsrc"),
        "",
    )
    .unwrap();
    let sortie = banc.executer(&["inventory", "status"]);
    let json: Value = serde_json::from_slice(&sortie.stdout).unwrap();
    assert_eq!(
        json["detected"],
        serde_json::json!(["quickshell", "plasma"])
    );
    let refus = banc.executer(&["inventory", "confirm-empty"]);
    assert_eq!(refus.status.code(), Some(2));
    let erreur = texte(&refus.stderr);
    assert!(
        erreur.contains("quickshell") && erreur.contains("plasma"),
        "{erreur}"
    );
    banc.assert_sans_chemin(&erreur);
    assert!(!banc.inventaire().exists());
}

#[test]
fn vide_confirme_une_seule_fois_dans_un_dossier_prive() {
    let banc = Banc::new();
    let sortie = banc.executer(&["inventory", "confirm-empty"]);
    assert_eq!(sortie.status.code(), Some(0), "{}", texte(&sortie.stderr));
    assert_eq!(texte(&sortie.stdout).trim(), r#"{"preexisting":"absent"}"#);
    assert_eq!(mode(&banc.inventaire()), 0o600);
    assert_eq!(mode(&banc.chemin("state/islansia")), 0o700);
    let second = banc.executer(&["inventory", "confirm-empty"]);
    assert_eq!(second.status.code(), Some(2));
    let statut: Value =
        serde_json::from_slice(&banc.executer(&["inventory", "status"]).stdout).unwrap();
    assert_eq!(statut["preexisting"], "absent");
}

#[test]
fn inventaire_inconnu_rapport_n2_sans_lancer_la_roue() {
    let banc = Banc::new();
    let sortie = banc.secours_avec_roue("0");
    assert_eq!(sortie.status.code(), Some(4), "{}", texte(&sortie.stderr));
    let rapport = texte(&sortie.stdout);
    for attendu in [
        "# Islansia — niveau N2",
        "aucun snapshot",
        "RESTORE.md",
        "absence de configuration préexistante non confirmée",
    ] {
        assert!(rapport.contains(attendu), "{attendu} absent : {rapport}");
    }
    assert_eq!(std::fs::read_to_string(banc.rapport()).unwrap(), rapport);
    assert_eq!(mode(&banc.rapport()), 0o600);
    assert_eq!(banc.trace(), None, "roue figée lancée sans vide confirmé");
    banc.assert_sans_chemin(&rapport);
}

#[test]
fn vide_confirme_lance_la_roue_figee_sans_relance_automatique() {
    let banc = Banc::new();
    banc.executer(&["inventory", "confirm-empty"]);
    let sortie = banc.secours_avec_roue("0");
    assert_eq!(sortie.status.code(), Some(0), "{}", texte(&sortie.stderr));
    let json: Value = serde_json::from_slice(&sortie.stdout).unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "level": "n1", "route": "frozen_marea_plm" })
    );
    let trace = banc.trace().expect("roue figée non lancée");
    let lignes: Vec<&str> = trace.lines().collect();
    let dossier = banc.chemin("roue").canonicalize().unwrap();
    assert_eq!(
        lignes,
        vec!["--scene marea.plm --no-hud", dossier.to_str().unwrap(), "1"]
    );
    assert!(!banc.rapport().exists());
}

#[test]
fn roue_figee_arretee_anormalement_passe_en_n2() {
    let banc = Banc::new();
    banc.executer(&["inventory", "confirm-empty"]);
    let sortie = banc.secours_avec_roue("1");
    assert_eq!(sortie.status.code(), Some(4));
    let rapport = texte(&sortie.stdout);
    assert!(
        rapport.contains("roue figée arrêtée anormalement"),
        "{rapport}"
    );
    assert!(banc.rapport().exists());
}

#[test]
fn roue_figee_absente_passe_en_n2_sans_substitution() {
    let banc = Banc::new();
    banc.executer(&["inventory", "confirm-empty"]);
    let sortie = banc.executer(&["safe-mode"]);
    assert_eq!(sortie.status.code(), Some(4));
    let rapport = texte(&sortie.stdout);
    assert!(rapport.contains("roue figée absente"), "{rapport}");
}

#[test]
fn configuration_preexistante_jamais_remplacee_par_la_roue() {
    let banc = Banc::new();
    PreexistingRecord::new(banc.inventaire())
        .record_present(&SuspensionToken {
            snapshot: CompositorSnapshot {
                compositor: CompositorKind::KdePlasma,
                version: None,
                workspaces: Vec::new(),
                native_surfaces: Vec::new(),
            },
        })
        .unwrap();
    let sortie = banc.secours_avec_roue("0");
    assert_eq!(sortie.status.code(), Some(4));
    let rapport = texte(&sortie.stdout);
    for attendu in [
        "configuration préexistante",
        "config_suspend_restore",
        "une configuration préexistante existe",
    ] {
        assert!(rapport.contains(attendu), "{attendu} absent : {rapport}");
    }
    assert_eq!(
        banc.trace(),
        None,
        "roue figée lancée par-dessus l’existant"
    );
}
