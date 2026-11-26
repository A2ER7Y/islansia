//! Sous-commande `debug-report` : rapport de diagnostic Super+B construit à
//! partir des données réellement disponibles (versions compilées, capacités
//! détectées sans prétendre une session, état de l'annuaire `state`), puis
//! imprimé en markdown filtré sur stdout. La structure `DebugReport`, la liste
//! blanche des journaux (passe 26 : toute ligne hors format déclaré est
//! rédigée et comptée) et la redaction restent l'autorité unique de
//! `islansia-core::privacy` ; ce module ne fournit que des étiquettes d'état,
//! jamais de contenu personnel — les formats ci-dessous DOIVENT rester
//! déclarés dans `PREFIXES_AUTORISES` (privacy.rs).

use crate::{home, state_dir, state_label, N2_REPORT_FILE, PREEXISTING_FILE};
use islansia_core::detection::DetectionReport;
use islansia_core::generation::GenerationStore;
use islansia_core::privacy::DebugReport;
use islansia_core::runtime_instance::{
    ManifestState, RuntimeInstance, CHAMPS_ENVIRONNEMENT, INSTANCE_FILE,
};
use islansia_core::safe_mode::PreexistingRecord;
use std::collections::BTreeMap;
use std::path::Path;

/// Copie 0600 du dernier rapport dans l'annuaire d'état : sa lecture depuis un
/// TTY ne dépend ni du presse-papier ni d'un terminal encore ouvert.
const RAPPORT_FILE: &str = "debug-report.md";

/// `versions.lock` et le manifeste de `islansia-core` sont figés à la
/// compilation : le binaire annonce les mêmes verrous que l'arbre qui l'a
/// produit, sans lire le dépôt à l'exécution.
const VERSIONS_LOCK: &str = include_str!("../../../versions.lock");
const CORE_CARGO: &str = include_str!("../../islansia-core/Cargo.toml");

pub(crate) fn run() -> islansia_core::Result<i32> {
    let state = state_dir()?;
    crate::ensure_private_dir(&state)?;
    let home = home();
    let versions = versions_compilees();
    let capabilities = DetectionReport::detect().capabilities;
    let logs = journaux_techniques(&state);
    let rapport = DebugReport::new(versions, Some(capabilities), &logs, home.as_deref());
    // Refiltrage à l'export (passe 26) : `to_markdown` repasse chaque section
    // par `redact_text` — défense en profondeur après la liste blanche.
    let markdown = rapport.to_markdown(home.as_deref())?;
    islansia_core::atomic::write(&state.join(RAPPORT_FILE), markdown.as_bytes())?;
    print!("{markdown}");
    Ok(0)
}

/// Versions réellement connues du binaire : ses propres crates et les verrous
/// amont épinglés. Aucun chemin personnel n'y entre (la redaction de
/// `DebugReport::new` s'applique de toute façon à chaque valeur).
fn versions_compilees() -> BTreeMap<String, String> {
    let mut versions = BTreeMap::new();
    versions.insert("islansia".to_owned(), env!("CARGO_PKG_VERSION").to_owned());
    versions.insert(
        "islansia_core".to_owned(),
        champ_section(CORE_CARGO, "package", "version").unwrap_or_else(|| "inconnue".to_owned()),
    );
    if let Some(moteur) = champ_section(VERSIONS_LOCK, "pleamar", "runtime_version") {
        let valeur = match champ_section(VERSIONS_LOCK, "pleamar", "commit") {
            Some(commit) => format!("{moteur} (commit {commit})"),
            None => moteur,
        };
        versions.insert("pleamar_epingle".to_owned(), valeur);
    }
    if let Some(commit) = champ_section(VERSIONS_LOCK, "marea_plm", "commit") {
        versions.insert("marea_plm_epingle".to_owned(), commit);
    }
    versions
}

/// Lecture minimale d'une section TOML interne : `[section]` puis la première
/// ligne `champ = "valeur"`. Le format de `versions.lock` et de Cargo.toml est
/// stable et détenu par ce dépôt ; un champ absent reste `None` sans panique.
fn champ_section(source: &str, section: &str, champ: &str) -> Option<String> {
    let entete = format!("[{section}]");
    let mut dans_section = false;
    for ligne in source.lines() {
        let ligne = ligne.trim();
        if ligne.starts_with('[') {
            dans_section = ligne == entete;
            continue;
        }
        if !dans_section {
            continue;
        }
        if let Some((cle, valeur)) = ligne.split_once('=') {
            if cle.trim() == champ {
                return Some(valeur.trim().trim_matches('"').to_owned());
            }
        }
    }
    None
}

/// Journaux techniques : étiquettes d'état de l'annuaire `state`, jamais de
/// contenu de fichier ni de texte d'erreur brut (un texte d'erreur pourrait
/// porter un chemin). Chaque champ est best-effort : une absence devient une
/// étiquette, jamais une erreur.
fn journaux_techniques(state: &Path) -> Vec<String> {
    let mut logs = Vec::new();
    let inventaire = PreexistingRecord::new(state.join(PREEXISTING_FILE)).load();
    logs.push(format!(
        "inventaire_preexistant : {}",
        state_label(&inventaire)
    ));
    // Manifeste d'instance (passe 46) : ÉTIQUETTES SEULEMENT — la présence,
    // le lanceur (valeur fermée) et les NOMS des clés d'environnement de la
    // liste fermée du noyau. Une valeur du manifeste (champ piège, variable
    // hostile) ne peut jamais atteindre le rapport : rien n'est recopié.
    let instance_manifeste = state.join(INSTANCE_FILE);
    match RuntimeInstance::load(&instance_manifeste) {
        ManifestState::Absent => logs.push("instance_manifest : absent".to_owned()),
        ManifestState::Unreadable => logs.push("instance_manifest : illisible".to_owned()),
        ManifestState::Present(manifeste) => {
            logs.push("instance_manifest : present".to_owned());
            logs.push(format!("instance_lanceur : {}", manifeste.launcher.label()));
            logs.push("instance_pleamar : present".to_owned());
            logs.push(format!(
                "instance_pont : {}",
                if manifeste.pont.is_some() {
                    "present"
                } else {
                    "absent"
                }
            ));
            // Noms des clés capturées, filtrés par la liste FERMÉE du noyau :
            // une clé hostile d'un manifeste altéré n'est jamais énoncée.
            let cles: Vec<String> = manifeste
                .environment
                .keys()
                .filter(|cle| CHAMPS_ENVIRONNEMENT.contains(&cle.as_str()))
                .map(|cle| cle.to_ascii_lowercase())
                .collect();
            if cles.is_empty() {
                logs.push("instance_environnement : aucune".to_owned());
            } else {
                logs.push(format!("instance_environnement : {}", cles.join(",")));
            }
        }
    }
    // Même construction que la cascade N1 : une seule autorité des générations,
    // racine UNIQUE = annuaire d'état (le store crée `generations/` dessous).
    let generations = GenerationStore::new(state);
    match generations.valid_generations() {
        Ok(manifests) => {
            let ids: Vec<&str> = manifests
                .iter()
                .map(|manifest| manifest.generation.as_str())
                .collect();
            if ids.is_empty() {
                logs.push("generations_valides : aucune".to_owned());
            } else {
                logs.push(format!("generations_valides : {}", ids.join(", ")));
            }
        }
        Err(_) => logs.push("generations_valides : indisponible".to_owned()),
    }
    match generations.current() {
        Ok(Some(pointeur)) => {
            logs.push(format!("generation_courante : {}", pointeur.generation));
        }
        Ok(None) => logs.push("generation_courante : aucune".to_owned()),
        Err(_) => logs.push("generation_courante : indisponible".to_owned()),
    }
    for (nom, fichier) in [
        ("enregistrement_instance", "pleamar.pid"),
        ("enregistrement_superviseur", "supervisor.pid"),
        ("drapeau_arret_superviseur", "supervisor.stop"),
    ] {
        let etat = if state.join(fichier).exists() {
            "present"
        } else {
            "absent"
        };
        logs.push(format!("{nom} : {etat}"));
    }
    // Tentatives N1 : le rapport N2 est déjà filtré à l'écriture (0600) ; la
    // reprise passe par la liste blanche (format `tentative_n1 ` déclaré) puis
    // la redaction renforcée de `DebugReport::new`, et le refiltrage final de
    // `to_markdown`.
    match std::fs::read_to_string(state.join(N2_REPORT_FILE)) {
        Ok(contenu) => {
            logs.push("rapport_n2 : present".to_owned());
            logs.extend(tentatives_n1(&contenu));
        }
        Err(_) => logs.push("rapport_n2 : absent".to_owned()),
    }
    logs
}

/// Lignes de tentatives de la cascade N1 dans un rapport N2 : une ligne par
/// tentative, préfixée pour rester lisible dans le markdown du diagnostic.
fn tentatives_n1(rapport: &str) -> Vec<String> {
    let mut lignes = Vec::new();
    let mut dans_tentatives = false;
    for ligne in rapport.lines() {
        if ligne.starts_with("## ") {
            dans_tentatives = ligne == "## Tentatives N1";
            continue;
        }
        if dans_tentatives && !ligne.trim().is_empty() {
            lignes.push(format!("tentative_n1 {ligne}"));
        }
    }
    lignes
}

#[cfg(test)]
mod tests {
    use super::*;
    use islansia_core::runtime_instance::CHAMPS_ENVIRONNEMENT;

    /// Un manifeste altéré (champ piège dans l'environnement, valeur hostile
    /// dans une variable de la liste fermée) ne peut PAS fuiter dans le
    /// rapport : les journaux n'énoncent que des étiquettes et des NOMS de
    /// clés de la liste fermée — aucune valeur n'est jamais recopiée.
    #[test]
    fn manifeste_piege_ne_fuite_pas_dans_le_rapport() {
        let banc = tempfile::tempdir().unwrap();
        let state = banc.path().join("islansia");
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(
            state.join(INSTANCE_FILE),
            r#"{
  "format": 1,
  "launcher": "launch",
  "scene": "island.plm",
  "stem": "island",
  "pleamar": {"pid": 4242, "start_ticks": "77", "started_at_unix_ms": 1, "binary": "/banc/exe-secret"},
  "pont": null,
  "generation_pointer": "current.json",
  "environment": {
    "WAYLAND_DISPLAY": "/home/alice-banc/secret-chemin wayland",
    "PASSWORD": "hunter2-banc",
    "TOKEN": "jeton-secret-banc"
  }
}"#,
        )
        .unwrap();
        let logs = journaux_techniques(&state);
        let report = DebugReport::new(BTreeMap::new(), None, &logs, None);
        let markdown = report.to_markdown(None).unwrap();
        for attendu in [
            "instance_manifest : present",
            "instance_lanceur : launch",
            "instance_pleamar : present",
            "instance_pont : absent",
            "instance_environnement : wayland_display",
        ] {
            assert!(markdown.contains(attendu), "{attendu} absent : {markdown}");
        }
        for fuite in [
            "alice-banc",
            "secret-chemin",
            "hunter2-banc",
            "jeton-secret-banc",
            "PASSWORD",
            "TOKEN",
            "exe-secret",
        ] {
            assert!(!markdown.contains(fuite), "fuite : {fuite}");
        }
        // La clé hostile n'est jamais énoncée, même pas par son nom.
        assert!(
            !markdown.contains("instance_environnement : password"),
            "clé hostile énoncée"
        );
    }

    #[test]
    fn manifeste_absent_ou_illisible_donne_des_etiquettes_honnetes() {
        let banc = tempfile::tempdir().unwrap();
        let state = banc.path().join("islansia");
        std::fs::create_dir_all(&state).unwrap();
        let logs = journaux_techniques(&state);
        assert!(logs.contains(&"instance_manifest : absent".to_owned()));
        std::fs::write(state.join(INSTANCE_FILE), "manifeste tronqué").unwrap();
        let logs = journaux_techniques(&state);
        assert!(logs.contains(&"instance_manifest : illisible".to_owned()));
        // Aucune étiquette de processus pour un manifeste non cru.
        assert!(!logs
            .iter()
            .any(|ligne| ligne.starts_with("instance_pleamar")));
        let _ = CHAMPS_ENVIRONNEMENT;
    }

    #[test]
    fn versions_compilees_portent_les_verrous_du_binaire() {
        let versions = versions_compilees();
        assert_eq!(
            versions.get("islansia").map(String::as_str),
            Some(env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(
            versions.get("islansia_core").map(String::as_str),
            Some("0.1.0")
        );
        let pleamar = versions
            .get("pleamar_epingle")
            .expect("verrou pleamar présent dans versions.lock");
        assert!(pleamar.starts_with("0.4.31"), "{pleamar}");
        assert!(pleamar.contains("0fe8d911f3c06542022bc9ccdbe60a7204e11eb6"));
        assert!(versions.contains_key("marea_plm_epingle"));
    }

    #[test]
    fn champ_section_ignore_les_autres_sections_et_lignes_sans_valeur() {
        let source = "[autre]\npleamar = \"x\"\n\n[pleamar]\nruntime_version = \"0.4.31\"\nligne_sans_egal\n";
        assert_eq!(
            champ_section(source, "pleamar", "runtime_version").as_deref(),
            Some("0.4.31")
        );
        assert_eq!(champ_section(source, "pleamar", "absent"), None);
        assert_eq!(champ_section(source, "autre", "runtime_version"), None);
        assert_eq!(
            champ_section(source, "autre", "pleamar").as_deref(),
            Some("x")
        );
    }

    #[test]
    fn tentatives_n1_ne_garde_que_la_section_des_tentatives() {
        let rapport = "# N2\n\n## Tentatives N1\n\n- a : réussie\n\n## Générations\n\n- g-1\n";
        assert_eq!(
            tentatives_n1(rapport),
            vec!["tentative_n1 - a : réussie".to_owned()]
        );
    }
}
