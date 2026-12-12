//! Sous-commande `debug-report` : rapport markdown filtré, en environnement vidé,
//! sans session réelle. Le banc vérifie le contenu attendu de `to_markdown()`, la
//! redaction (aucun chemin du banc, aucun titre ni secret) et l'identité entre le
//! rapport affiché sur stdout et la copie écrite dans l'état.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Banc {
    racine: tempfile::TempDir,
}

impl Banc {
    fn new() -> Self {
        let racine = tempfile::tempdir().unwrap();
        for dossier in ["home", "config", "state", "cache", "tmp"] {
            std::fs::create_dir(racine.path().join(dossier)).unwrap();
        }
        Self { racine }
    }

    fn chemin(&self, relatif: &str) -> PathBuf {
        self.racine.path().join(relatif)
    }

    /// Aucune variable de la session réelle n'est transmise : pas de
    /// WAYLAND_DISPLAY ni de HYPRLAND_INSTANCE_SIGNATURE — la détection doit
    /// répondre `unknown` sans prétendre des capacités.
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

    fn assert_aucune_ecriture_hors_etat(&self) {
        for dossier in ["home", "config", "cache", "tmp"] {
            let contenu = std::fs::read_dir(self.racine.path().join(dossier))
                .unwrap()
                .count();
            assert_eq!(contenu, 0, "écriture inattendue dans {dossier}");
        }
    }

    fn rapport_etat(&self) -> PathBuf {
        self.chemin("state/islansia/debug-report.md")
    }
}

fn texte(octets: &[u8]) -> String {
    String::from_utf8(octets.to_vec()).unwrap()
}

#[test]
fn rapport_debug_markdown_sur_stdout_copie_0600_identique() {
    let banc = Banc::new();
    let sortie = banc
        .commande()
        .arg("debug-report")
        .env("WAYLAND_DISPLAY", "marqueur-affichage-secret")
        .env("HYPRLAND_INSTANCE_SIGNATURE", "marqueur-instance-secrete")
        .env("XDG_CURRENT_DESKTOP", "marqueur-bureau-secret")
        .output()
        .unwrap();
    assert_eq!(sortie.status.code(), Some(0));
    let stdout = texte(&sortie.stdout);
    assert!(!stdout.is_empty(), "stdout vide");
    // Sections attendues de `to_markdown()`.
    assert!(
        stdout.starts_with("# Rapport de diagnostic Islansia\n"),
        "titre absent : {stdout}"
    );
    for section in [
        "- Données privées : non collectées ; chemins et secrets filtrés",
        "## Versions",
        "## Capacités",
        "## Journaux techniques filtrés",
    ] {
        assert!(stdout.contains(section), "section absente : {section}");
    }
    // Versions réellement embarquées.
    assert!(stdout.contains("- islansia : `0.1.0`"), "{stdout}");
    assert!(
        stdout.contains(
            "- pleamar_epingle : `0.4.31 (commit 0fe8d911f3c06542022bc9ccdbe60a7204e11eb6)`"
        ),
        "{stdout}"
    );
    // Détection honnête : les marqueurs injectés font répondre `hyprland`
    // (comme detect_n_exporte_aucune_valeur_privee) mais ne sortent jamais,
    // et aucune capacité n'est prétendue sans sonde.
    assert!(stdout.contains("\"compositor\": \"hyprland\""), "{stdout}");
    assert!(stdout.contains("\"complete\": false"), "{stdout}");
    // Journaux d'état d'un annuaire vierge.
    for journal in [
        "inventaire_preexistant : unknown",
        "generations_valides : aucune",
        "generation_courante : aucune",
        "enregistrement_instance : absent",
        "enregistrement_superviseur : absent",
        "drapeau_arret_superviseur : absent",
        "rapport_n2 : absent",
    ] {
        assert!(stdout.contains(journal), "journal absent : {journal}");
    }
    // Redaction : ni chemin du banc ni marqueur privé injecté.
    let racine = banc.racine.path().to_string_lossy().into_owned();
    assert!(!stdout.contains(racine.as_str()), "chemin du banc exposé");
    for marqueur in [
        "marqueur-affichage-secret",
        "marqueur-instance-secrete",
        "marqueur-bureau-secret",
    ] {
        assert!(!stdout.contains(marqueur), "{marqueur} exposé");
    }
    // La copie écrite est identique au rapport affiché, en 0600.
    let fichier = banc.rapport_etat();
    let ecrit = std::fs::read_to_string(&fichier).unwrap();
    assert_eq!(ecrit, stdout, "copie d'état différente du stdout");
    let mode = std::fs::metadata(&fichier).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "copie d'état non privée");
    banc.assert_aucune_ecriture_hors_etat();
}

#[test]
fn rapport_debug_filtre_les_tentatives_n1_du_rapport_n2() {
    let banc = Banc::new();
    let etat = banc.chemin("state/islansia");
    std::fs::create_dir_all(&etat).unwrap();
    // Rapport N2 semé avec du contenu privé : le rapport de diagnostic doit
    // en sortir uniquement les lignes déjà filtrées puis re-filtrées. Les cas
    // adverses de la passe 26 sont semés dans la 3ᵉ tentative (Authorization:
    // Bearer, jetons sans clé dans une URL, chemin encapsulé en milieu de mot).
    std::fs::write(
        etat.join("n2-report.md"),
        "# Islansia — niveau N2\n\n## Tentatives N1\n\n\
         - configuration préexistante : échec /home/autre/chemin.mp3\n\
         - dernière génération valide : title=TitrePrive password=hunt2\n\
         - roue figée marea-plm : Authorization: Bearer sk-test-123 depuis https://user:pass@exemple.invalid/hook cwd=/home/x/x.mp3\n\n\
         ## Générations Islansia valides\n\nAucune génération valide.\n",
    )
    .unwrap();
    let sortie = banc.executer(&["debug-report"]);
    assert_eq!(sortie.status.code(), Some(0));
    let stdout = texte(&sortie.stdout);
    assert!(stdout.contains("rapport_n2 : present"), "{stdout}");
    // Les tentatives N1 sont reprises, avec la redaction vérifiée.
    assert!(
        stdout.contains("tentative_n1 - configuration préexistante : échec <path>"),
        "{stdout}"
    );
    // Passe 26 : le masquage multi-mots avale TOUTE la fin de ligne derrière
    // `title=` (choix du conseil Fable) — `password=hunt2` n'apparaît plus
    // comme mot séparé, d'où UN `<redacted>` au lieu de deux (renforcement,
    // jamais affaiblissement : TitrePrive et hunt2 restent interdits).
    assert!(
        stdout.contains("tentative_n1 - dernière génération valide : <redacted>"),
        "{stdout}"
    );
    // Jetons sans clé : `Authorization:` avale toute la fin de ligne (Bearer,
    // URL à identifiants, chemin encapsulé) en un seul `<redacted>`.
    assert!(
        stdout.contains("tentative_n1 - roue figée marea-plm : <redacted>"),
        "{stdout}"
    );
    // Fuites interdites : secrets, titres, jetons, chemins du banc.
    let racine = banc.racine.path().to_string_lossy().into_owned();
    for interdit in [
        "TitrePrive",
        "hunt2",
        "autre",
        "chemin.mp3",
        "sk-test-123",
        "user:pass",
        "x.mp3",
        "exemple.invalid",
        racine.as_str(),
    ] {
        assert!(!stdout.contains(interdit), "fuite : {interdit}");
    }
    let ecrit = std::fs::read_to_string(banc.rapport_etat()).unwrap();
    assert_eq!(ecrit, stdout);
}

#[test]
fn rapport_debug_hors_etat_ecrit_son_dossier_et_reste_reproductible() {
    let banc = Banc::new();
    let premier = banc.executer(&["debug-report"]);
    assert_eq!(premier.status.code(), Some(0));
    assert!(banc.rapport_etat().is_file());
    let deuxieme = banc.executer(&["debug-report"]);
    assert_eq!(deuxieme.status.code(), Some(0));
    // Une seconde exécution remplace la copie proprement (écriture atomique).
    let stdout = texte(&deuxieme.stdout);
    let ecrit = std::fs::read_to_string(banc.rapport_etat()).unwrap();
    assert_eq!(ecrit, stdout);
    // Sans aucun marqueur de session injecté : détection `unknown`, capacités
    // indisponibles, aucune prétention.
    assert!(stdout.contains("\"compositor\": \"unknown\""), "{stdout}");
    assert!(Path::new(&banc.chemin("state/islansia")).is_dir());
}
