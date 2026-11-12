use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MARQUEURS_PRIVES: [&str; 3] = [
    "marqueur-instance-secrete",
    "marqueur-affichage-secret",
    "marqueur-bureau-secret",
];

fn configuration_livree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/default.json")
}

fn configuration_livree_json() -> Value {
    serde_json::from_slice(&std::fs::read(configuration_livree()).unwrap()).unwrap()
}

struct Isolation {
    racine: tempfile::TempDir,
}

impl Isolation {
    fn new() -> Self {
        let racine = tempfile::tempdir().unwrap();
        for dossier in ["home", "config", "state", "cache", "tmp", "fichiers"] {
            std::fs::create_dir(racine.path().join(dossier)).unwrap();
        }
        Self { racine }
    }

    fn fichier(&self, nom: &str) -> PathBuf {
        self.racine.path().join("fichiers").join(nom)
    }

    /// Aucune variable de la session réelle n’est transmise.
    fn commande(&self) -> Command {
        let racine = self.racine.path();
        let mut commande = Command::new(env!("CARGO_BIN_EXE_islansia"));
        commande
            .env_clear()
            .env("HOME", racine.join("home"))
            .env("XDG_CONFIG_HOME", racine.join("config"))
            .env("XDG_STATE_HOME", racine.join("state"))
            .env("XDG_CACHE_HOME", racine.join("cache"))
            .env("TMPDIR", racine.join("tmp"));
        commande
    }

    fn executer(&self, arguments: &[&str]) -> Output {
        self.commande().args(arguments).output().unwrap()
    }

    fn assert_aucune_ecriture(&self) {
        for dossier in ["home", "config", "state", "cache", "tmp"] {
            let contenu = std::fs::read_dir(self.racine.path().join(dossier))
                .unwrap()
                .count();
            assert_eq!(contenu, 0, "écriture inattendue dans {dossier}");
        }
    }
}

fn texte(octets: &[u8]) -> String {
    String::from_utf8(octets.to_vec()).unwrap()
}

#[test]
fn check_config_accepte_la_configuration_livree() {
    let isolation = Isolation::new();
    let livree = configuration_livree();
    let sortie = isolation.executer(&["check-config", livree.to_str().unwrap()]);
    assert_eq!(sortie.status.code(), Some(0));
    assert_eq!(
        texte(&sortie.stdout).trim(),
        r#"{"schema_version":1,"valid":true}"#
    );
    isolation.assert_aucune_ecriture();
}

#[test]
fn default_config_identique_a_la_configuration_livree() {
    let isolation = Isolation::new();
    let sortie = isolation.executer(&["default-config"]);
    assert_eq!(sortie.status.code(), Some(0));
    let produite: Value = serde_json::from_slice(&sortie.stdout).unwrap();
    assert_eq!(produite, configuration_livree_json());
    isolation.assert_aucune_ecriture();
}

#[test]
fn configurations_invalides_refusees_sans_chemin_dans_le_message() {
    let isolation = Isolation::new();
    let mut champ_inconnu = configuration_livree_json();
    champ_inconnu["command"] = Value::from("refused");
    let mut schema_futur = configuration_livree_json();
    schema_futur["schema_version"] = Value::from(2);
    let mut hors_bornes = configuration_livree_json();
    hors_bornes["island"]["spectrum"]["max_frequency_hz"] = Value::from(120);
    let cas = [
        (
            "tronque.json",
            Some(r#"{"schema_version": 1, "island": "#.to_owned()),
        ),
        ("champ_inconnu.json", Some(champ_inconnu.to_string())),
        ("schema_futur.json", Some(schema_futur.to_string())),
        ("hors_bornes.json", Some(hors_bornes.to_string())),
        ("absent.json", None),
    ];
    for (nom, contenu) in cas {
        let chemin = isolation.fichier(nom);
        if let Some(contenu) = contenu {
            std::fs::write(&chemin, contenu).unwrap();
        }
        let sortie = isolation.executer(&["check-config", chemin.to_str().unwrap()]);
        assert_eq!(sortie.status.code(), Some(2), "{nom} accepté");
        assert!(sortie.stdout.is_empty(), "{nom} : sortie standard non vide");
        let erreur = texte(&sortie.stderr);
        assert!(erreur.starts_with("islansia: "), "{nom} : {erreur}");
        assert!(
            !erreur.contains(isolation.racine.path().to_str().unwrap()),
            "{nom} : chemin exposé dans le message"
        );
    }
    isolation.assert_aucune_ecriture();
}

#[test]
fn migration_v0_en_memoire_sans_reecriture() {
    let isolation = Isolation::new();
    let mut ancienne = configuration_livree_json();
    let ile = ancienne.as_object_mut().unwrap().remove("island").unwrap();
    ancienne["bubble"] = ile;
    ancienne["schema_version"] = Value::from(0);
    let chemin = isolation.fichier("v0.json");
    std::fs::write(&chemin, ancienne.to_string()).unwrap();
    let avant = std::fs::read(&chemin).unwrap();
    let sortie = isolation.executer(&["check-config", chemin.to_str().unwrap()]);
    assert_eq!(sortie.status.code(), Some(0));
    assert_eq!(
        texte(&sortie.stdout).trim(),
        r#"{"schema_version":1,"valid":true}"#
    );
    assert_eq!(std::fs::read(&chemin).unwrap(), avant);
    isolation.assert_aucune_ecriture();
}

#[test]
fn detect_n_exporte_aucune_valeur_privee() {
    let isolation = Isolation::new();
    let sortie = isolation
        .commande()
        .arg("detect")
        .env("HYPRLAND_INSTANCE_SIGNATURE", MARQUEURS_PRIVES[0])
        .env("WAYLAND_DISPLAY", MARQUEURS_PRIVES[1])
        .env("XDG_CURRENT_DESKTOP", MARQUEURS_PRIVES[2])
        .env("XDG_SESSION_TYPE", "wayland")
        .output()
        .unwrap();
    assert_eq!(sortie.status.code(), Some(0));
    let rapport = texte(&sortie.stdout);
    for marqueur in MARQUEURS_PRIVES {
        assert!(!rapport.contains(marqueur), "{marqueur} exporté");
    }
    let json: Value = serde_json::from_str(&rapport).unwrap();
    assert_eq!(json["compositor"], "hyprland");
    assert_eq!(json["evidence"]["hyprland_instance"], "present");
    assert_eq!(json["evidence"]["wayland_display"], "present");
    assert_eq!(json["capabilities"]["complete"], false);
    let etats = json["capabilities"]["entries"].as_object().unwrap();
    assert!(etats.values().all(|etat| etat == "unknown"));
    isolation.assert_aucune_ecriture();
}

#[test]
fn detect_hors_session_ne_suppose_aucune_capacite() {
    let isolation = Isolation::new();
    let sortie = isolation.executer(&["detect"]);
    assert_eq!(sortie.status.code(), Some(0));
    let json: Value = serde_json::from_slice(&sortie.stdout).unwrap();
    assert_eq!(json["compositor"], "unknown");
    assert_eq!(json["session_type"], Value::Null);
    let etats = json["capabilities"]["entries"].as_object().unwrap();
    assert_eq!(etats["layer_shell"], "unavailable");
    assert_eq!(etats["session_lock"], "unavailable");
    assert!(etats.values().all(|etat| etat != "available"));
    isolation.assert_aucune_ecriture();
}

#[test]
fn doctor_hors_session_rapporte_adapter_unavailable() {
    let isolation = Isolation::new();
    let sortie = isolation.executer(&["doctor"]);
    assert_eq!(sortie.status.code(), Some(0));
    let json: Value = serde_json::from_slice(&sortie.stdout).unwrap();
    assert_eq!(json["detected"], "unknown");
    assert_eq!(json["adapter"], "unknown");
    assert!(json["snapshot_error"]
        .as_str()
        .unwrap()
        .contains("indisponible"));
    isolation.assert_aucune_ecriture();
}

#[test]
fn focus_workspace_hors_session_retourne_erreur_typer() {
    let isolation = Isolation::new();
    let sortie = isolation.executer(&["focus-workspace", "1"]);
    assert_eq!(sortie.status.code(), Some(2));
    let erreur = texte(&sortie.stderr);
    assert!(erreur.starts_with("islansia: "));
    isolation.assert_aucune_ecriture();
}

#[test]
fn commande_inconnue_refusee() {
    let isolation = Isolation::new();
    let sortie = isolation.executer(&["install"]);
    assert_eq!(sortie.status.code(), Some(2));
    assert!(sortie.stdout.is_empty());
    isolation.assert_aucune_ecriture();
}
