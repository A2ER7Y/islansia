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

// ── P3-6 (passe 46) : manifeste d'instance RuntimeInstance ──────────────────

#[test]
fn instance_write_ecrit_0600_et_pids_lit_la_vue_brute() {
    let isolation = Isolation::new();
    let sortie = isolation
        .commande()
        .args([
            "instance",
            "write",
            "--launcher",
            "launch",
            "--scene",
            "island.plm",
            "--stem",
            "island",
            "--pleamar-pid",
            "4242",
            "--pleamar-start",
            "999",
            "--pleamar-at",
            "1731590000123",
            "--pleamar-binary",
            "/bin/pleamar",
            "--socket",
            "/run/user/99/pleamar/island.sock",
            "--pont-pid",
            "4243",
            "--pont-start",
            "1000",
            "--pont-at",
            "1731590000456",
            "--pont-binary",
            "/bin/cava",
            "--pont-cible",
            "/data/colors.json",
        ])
        .env("WAYLAND_DISPLAY", "w-banc")
        .output()
        .unwrap();
    assert_eq!(sortie.status.code(), Some(0), "{}", texte(&sortie.stderr));
    let chemin = isolation.racine.path().join("state/islansia/instance.json");
    assert!(chemin.is_file(), "manifeste non écrit");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&chemin).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "manifeste non privé");
    }
    let json: Value = serde_json::from_slice(&std::fs::read(&chemin).unwrap()).unwrap();
    assert_eq!(json["format"], 1);
    assert_eq!(json["launcher"], "launch");
    assert_eq!(json["scene"], "island.plm");
    assert_eq!(json["stem"], "island");
    assert_eq!(json["pleamar"]["pid"], 4242);
    assert_eq!(json["pleamar"]["start_ticks"], "999");
    assert_eq!(
        json["pleamar"]["started_at_unix_ms"].as_u64(),
        Some(1_731_590_000_123)
    );
    assert_eq!(json["pleamar"]["binary"], "/bin/pleamar");
    assert_eq!(json["pont"]["pid"], 4243);
    assert_eq!(
        json["pont"]["started_at_unix_ms"].as_u64(),
        Some(1_731_590_000_456)
    );
    assert_eq!(json["pont"]["cible"], "/data/colors.json");
    assert_eq!(json["generation_pointer"], "current.json");
    assert_eq!(json["socket_ipc"], "/run/user/99/pleamar/island.sock");
    assert_eq!(
        json["environment"],
        serde_json::json!({"WAYLAND_DISPLAY": "w-banc"})
    );
    // Vue brute pour la réconciliation : mêmes valeurs que le schéma.
    let vue = isolation.executer(&["instance", "pids"]);
    assert_eq!(vue.status.code(), Some(0));
    assert_eq!(texte(&vue.stdout), "pleamar 4242 999\npont 4243 1000\n");
    // L'identité relaie les valeurs du manifeste, jamais recalculées.
    let json2: Value = serde_json::from_slice(&std::fs::read(&chemin).unwrap()).unwrap();
    assert_eq!(json2["pleamar"]["pid"], 4242);
}

#[test]
fn instance_pids_absent_sort_1_et_etats_incoherents_sont_refuses() {
    let isolation = Isolation::new();
    // Manifeste absent : pas de vue, exit 1, aucune sortie, aucune écriture.
    let vue = isolation.executer(&["instance", "pids"]);
    assert_eq!(vue.status.code(), Some(1), "{}", texte(&vue.stderr));
    assert!(vue.stdout.is_empty());
    isolation.assert_aucune_ecriture();
    // Pont partiel : refus typé (jamais un manifeste à moitié écrit).
    let sortie = isolation
        .commande()
        .args([
            "instance",
            "write",
            "--launcher",
            "launch",
            "--scene",
            "island.plm",
            "--stem",
            "island",
            "--pleamar-pid",
            "4242",
            "--pleamar-start",
            "999",
            "--pleamar-at",
            "1",
            "--pleamar-binary",
            "/bin/pleamar",
            "--pont-pid",
            "4243",
        ])
        .output()
        .unwrap();
    assert_eq!(sortie.status.code(), Some(2));
    assert!(texte(&sortie.stderr).contains("islansia: "));
    // Lanceur inconnu : refus typé.
    let sortie = isolation
        .commande()
        .args([
            "instance",
            "write",
            "--launcher",
            "autre",
            "--scene",
            "island.plm",
            "--stem",
            "island",
            "--pleamar-pid",
            "4242",
            "--pleamar-start",
            "999",
            "--pleamar-at",
            "1",
            "--pleamar-binary",
            "/bin/pleamar",
        ])
        .output()
        .unwrap();
    assert_eq!(sortie.status.code(), Some(2));
    // Manifeste illisible : exit 2, message sans chemin.
    let dossier = isolation.racine.path().join("state/islansia");
    std::fs::create_dir_all(&dossier).unwrap();
    std::fs::write(dossier.join("instance.json"), "manifeste tronqué {").unwrap();
    let vue = isolation.executer(&["instance", "pids"]);
    assert_eq!(vue.status.code(), Some(2));
    let erreur = texte(&vue.stderr);
    assert!(erreur.contains("illisible"), "{erreur}");
    assert!(
        !erreur.contains(dossier.to_str().unwrap()),
        "chemin exposé : {erreur}"
    );
}
