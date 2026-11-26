//! Projection des réglages vers le dossier `files` de la scène île (passe 21).
//!
//! Le service `files` de pleamar est **confiné** au dossier files de la scène :
//! ni chemin absolu, ni `..` (amont `src/platform/files.rs:26-34`, message
//! « no `..`, no full paths »), et le dossier vaut
//! `$XDG_DATA_HOME/pleamar/<stem-du-.plm>/` (`files.rs:13-23`, l'owner étant le
//! stem du `.plm`, amont `src/logic_luau.rs:508-514`). La scène ne peut donc
//! pas lire le `$XDG_CONFIG_HOME/islansia/config.json` de l'app Paramètres
//! (`crates/islansia-settings/src/main.rs:941-947`). La route honnête est une
//! **projection** : après chaque enregistrement, l'app réécrit ici les champs
//! MAPPÉS dans `state/config.json` du dossier files de la scène, que
//! `shell/island.luau` surveille selon le motif éprouvé de colors.json
//! (`sys.watch("files:…")` + `sys.ask("files.read", …, "json")`). Un changement
//! de réglage est ainsi visible sans redémarrage (watcher mtime 4×/s,
//! `files.rs:166-186` ; écriture atomique via `atomic::write`).
//!
//! La projection contient les champs consommés par l'île — table de
//! mapping dans `shell/island.luau` :
//! - `island.opacity.resting` (config.rs:20) → fact `cfg_op_resting` ;
//! - `island.opacity.active` (config.rs:21) → fact `cfg_op_active` ;
//! - `island.animation.reduced_motion` (config.rs:38) → fact `motion.reduced` ;
//! - `island.spectrum.enabled` (config.rs:56) → fact `spectrum_on`.
//!
//! et le champ du matériau du panneau (lot 3, consommateur câblé par la
//! refonte Vitreus) : `panel_variant`, écrit à la RACINE de la projection
//! (nom de `IslansiaConfig` tel quel).
//!
//! ainsi que les trois réglages fractionnels du verre (refonte Vitreus, lot
//! UI) : `glass_mix`, `audio_volume`, `brightness_level`, au TOP-LEVEL de la
//! projection, écrits SEULEMENT quand la configuration porte le réglage
//! (`Some`) — réglage non géré (`None`, ou clé absente d'un vieux
//! config.json) = clé ABSENTE de la projection, JAMAIS `null` (le contrat
//! de consommation scène teste la présence de la clé). Les valeurs sont
//! projetées telles quelles : déjà bornées, l'app n'écrit QUE des fractions
//! 0..1 (curseur GUI 0..=100 % → /100) et `validate()` refuse tout ce qui
//! en sortirait (config.rs, refus typé).
//!
//! `panel_lens_path` n'est PAS projeté (décision refonte Vitreus, 2026-11-15)
//! : (1) la scène ne peut PAS le consommer — `lens = image from <texte>` est
//! refusé au pin 0.4.31 (« expected a quoted string here », sonde p2b du banc)
//! ; (2) pleamar amont journalise le CONTENU des fichiers watchés
//! (`logic · Data("files:state/config.json", Text("…"))` au boot et à chaque
//! écriture — constat banc d'intégration, même classe que la ligne
//! `service:media` amont documentée passe 15) : projeter un chemin
//! utilisateur l'écrirait en clair au journal à chaque enregistrement
//! (§20.1 r.8). Le champ reste déclaré dans `IslansiaConfig` et le schéma
//! (deny_unknown_fields — jamais de retrait de champ de config), simplement
//! sans projection ; le Luau n'en fait rien.
//!
//! Les autres champs sans consommateur ne sont volontairement pas projetés
//! (étiquetés « non mappés » dans island.luau). Avant toute projection, la
//! scène garde ses défauts déclarés — identiques aux défauts d'`IslansiaConfig`.
//!
//! INVARIANT DE BORNES (passe 52, P3-14) : la projection reçoit une config
//! DÉJÀ validée — le seul appel réel (`islansia-settings`, Save) vérifie
//! `validate()` puis `save_atomic()` (qui re-valide) AVANT de projeter
//! (`main.rs:365-382`), donc les opacités projetées sont finies et dans
//! 0..1 (`config.rs:270-278`, refus typé). Défense en profondeur côté
//! consommation : `island.luau` re-borne les faits `cfg_op_*` sur [0,100]
//! (`clamp_pct`, island.luau:172-176) et ignore les types non numériques —
//! un `state/config.json` édité à la main avec des valeurs hors bornes ne
//! peut pas pousser la scène hors [0,100] % (épinglé par config_bridge T6).

use crate::atomic;
use crate::config::IslansiaConfig;
use crate::Result;
use serde_json::json;
use std::path::{Path, PathBuf};

/// Stem de la scène île par défaut : le lanceur la démarre avec
/// `SCENE_FILE=island.plm` (islansia.sh:9) et le dossier `files` suit ce stem
/// (amont `logic_luau.rs:508-514`). Toute scène renommée (sonde) possède son
/// propre dossier : la projection cible la scène réelle « island » uniquement.
pub const ISLAND_SCENE: &str = "island";

/// Stem cible de la projection — refonte Vitreus (M19) : la variable
/// `ISLANSIA_SCENE_STEM` la redirige vers le stem d'une scène alternative
/// (ex. `vitreus-island`, lancée par `ISLANSIA_SCENE_FILE`), le dossier
/// `files` suivant le stem du `.plm` (amont `logic_luau.rs:508-514`). Sans la
/// variable, le défaut reste « island » — comportement inchangé, repli
/// préservé. La validation est FAIL-CLOSED : seul le charset
/// `[A-Za-z0-9_-]` est accepté (les séparateurs de chemin et `.` sont
/// exclus — la projection ne peut jamais écrire hors du dossier `files`
/// prévu) ; toute autre forme est une erreur typée, jamais un repli
/// silencieux.
fn stem_projection_valide(valeur: &str) -> Result<String> {
    let non_vide = !valeur.is_empty();
    let charset_ok = valeur
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if non_vide && charset_ok && valeur.len() <= 64 {
        Ok(valeur.to_owned())
    } else {
        Err(crate::IslansiaError::InvalidConfig(
            "ISLANSIA_SCENE_STEM invalide: stem de fichier simple attendu ([A-Za-z0-9_-], <= 64)"
                .to_owned(),
        ))
    }
}

/// Stem de la scène ciblée par la projection : `ISLANSIA_SCENE_STEM` valide,
/// sinon `ISLAND_SCENE` (défaut). L'app Paramètres fait remonter l'erreur
/// typée sans casser l'enregistrement de la configuration.
pub fn island_scene_stem() -> Result<String> {
    match std::env::var_os("ISLANSIA_SCENE_STEM") {
        Some(value) if !value.is_empty() => stem_projection_valide(&value.to_string_lossy()),
        _ => Ok(ISLAND_SCENE.to_owned()),
    }
}

/// Contenu projeté : les champs mappés vers les faits consommés, plus le
/// champ du panneau notifications (lot 3, consommateur câblé par la refonte
/// Vitreus). `panel_lens_path` n'est pas projeté (voir le module — aucun
/// consommateur scène possible au pin + journalisation amont du contenu).
/// La structure reprend les noms de `IslansiaConfig` tels quels (aucun nom
/// inventé), pour que le Luau lise un arbre de forme config.rs.
pub fn island_projection(config: &IslansiaConfig) -> serde_json::Value {
    let mut projection = json!({
        "schema_version": config.schema_version,
        "panel_variant": config.panel_variant,
        "island": {
            "opacity": {
                "resting": config.island.opacity.resting,
                "active": config.island.opacity.active,
            },
            "animation": {
                "reduced_motion": config.island.animation.reduced_motion,
            },
            "spectrum": {
                "enabled": config.island.spectrum.enabled,
            },
        }
    });
    let racine = projection
        .as_object_mut()
        .expect("projection littérale : la racine est toujours un objet");
    // Verre, volume, luminosité (refonte Vitreus) : la clé n'est écrite QUE
    // si la configuration porte le réglage — `None` (réglage non géré, ou
    // champ absent d'un vieux config.json) = clé ABSENTE, JAMAIS `null`
    // (les consommateurs scène testent la présence). Valeur telle quelle :
    // déjà bornée par le GUI (curseur 0..=100 %) et par validate().
    for (cle, valeur) in [
        ("glass_mix", config.glass_mix),
        ("audio_volume", config.audio_volume),
        ("brightness_level", config.brightness_level),
    ] {
        if let Some(valeur) = valeur {
            racine.insert(cle.to_owned(), json!(valeur));
        }
    }
    projection
}

/// Chemin de la projection sous une base de données explicite (XDG_DATA_HOME
/// ou `$HOME/.local/share` en production, répertoire temporaire en test) —
/// scène par défaut.
pub fn scene_projection_path(base: &Path) -> PathBuf {
    base.join("pleamar")
        .join(ISLAND_SCENE)
        .join("state")
        .join("config.json")
}

/// Chemin de la projection pour un stem de scène explicite (refonte Vitreus,
/// M19). Le stem est re-validé ici même quand il ne vient pas de
/// l'environnement : le chemin produit reste confiné à
/// `<base>/pleamar/<stem>/state/config.json`.
pub fn scene_projection_path_for(base: &Path, stem: &str) -> Result<PathBuf> {
    let stem = stem_projection_valide(stem)?;
    Ok(base
        .join("pleamar")
        .join(stem)
        .join("state")
        .join("config.json"))
}

fn data_base() -> PathBuf {
    let variable = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    variable("XDG_DATA_HOME")
        .or_else(|| variable("HOME").map(|home| home.join(".local/share")))
        .unwrap_or_else(std::env::temp_dir)
}

/// Écrit la projection sous une base explicite (variable isolée pour les tests,
/// sans toucher à l'environnement du processus). Écriture atomique : le watcher
/// de la scène ne lit jamais un fichier à moitié écrit.
pub fn write_island_projection_to(base: &Path, config: &IslansiaConfig) -> Result<PathBuf> {
    write_island_projection_to_stem(base, ISLAND_SCENE, config)
}

/// Écrit la projection pour un stem de scène explicite (refonte Vitreus, M19)
/// — même écriture atomique, dossier `files` du stem choisi.
pub fn write_island_projection_to_stem(
    base: &Path,
    stem: &str,
    config: &IslansiaConfig,
) -> Result<PathBuf> {
    let path = scene_projection_path_for(base, stem)?;
    let mut payload = serde_json::to_vec_pretty(&island_projection(config))?;
    payload.push(b'\n');
    atomic::write(&path, &payload)?;
    Ok(path)
}

/// Écrit la projection vers la base de données de l'utilisateur. Échoue
/// proprement si la base est inaccessible ou si le stem de scène demandé est
/// invalide : l'app Paramètres affiche l'échec sans jamais casser
/// l'enregistrement de la configuration elle-même.
pub fn write_island_projection(config: &IslansiaConfig) -> Result<PathBuf> {
    let stem = island_scene_stem()?;
    write_island_projection_to_stem(&data_base(), &stem, config)
}

/// Chemin que prendra [`write_island_projection`] pour la base de
/// l'utilisateur — résolu SANS rien écrire, pour la voie CLI de l'app
/// Paramètres (`--print-path projection`) et pour tout vérificateur du banc :
/// le stem suit `ISLANSIA_SCENE_STEM` (défaut « island »), fail-closed
/// identique.
pub fn user_island_projection_path() -> Result<PathBuf> {
    let stem = island_scene_stem()?;
    scene_projection_path_for(&data_base(), &stem)
}

/// Chemin du store de verre partagé : `<base config>/velotia/glass.json`.
/// C'est le fichier que l'île lit via le symlink `state/glass.json` (Glass-1)
/// et qu'omnitia lit directement — une seule source de vérité pour le verre.
pub fn glass_store_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("velotia").join("glass.json")
}

/// Glass-2 : écrit le store de verre partagé. `glass_mix` → `smoke` (l'île en
/// tire `tint = 22% + 45%*smoke`, formule Vitreus). Les autres paramètres du
/// store (blur, rim, milk, opacity, pv) sont PRÉSERVÉS s'ils existent ;
/// `glass_mix` absent = `smoke` inchangé (jamais `null`). Écriture atomique :
/// le watcher de l'île ne lit jamais un fichier à moitié écrit.
pub fn write_glass_store_to(path: &Path, config: &IslansiaConfig) -> Result<PathBuf> {
    let mut store = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| json!({}));
    if let Some(mix) = config.glass_mix {
        store["smoke"] = json!(mix);
    }
    let mut payload = serde_json::to_vec_pretty(&store)?;
    payload.push(b'\n');
    atomic::write(path, &payload)?;
    Ok(path.to_path_buf())
}

/// Écrit le store de verre partagé vers le chemin utilisateur (`glass_store_path`).
pub fn write_glass_store(config: &IslansiaConfig) -> Result<PathBuf> {
    write_glass_store_to(&glass_store_path(), config)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Glass-2 : `glass_mix` → `smoke`, les autres paramètres du store sont
    /// préservés, et `glass_mix` absent laisse `smoke` inchangé (jamais null).
    #[test]
    fn write_glass_store_mappe_glass_mix_vers_smoke_et_preserve_le_reste() {
        let dir = std::env::temp_dir().join(format!(
            "islansia-glass2-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("glass.json");
        std::fs::write(&path, r#"{"blur":0.3,"rim":2.0,"smoke":0.1}"#).unwrap();
        let config = IslansiaConfig {
            glass_mix: Some(0.8),
            ..IslansiaConfig::default()
        };
        write_glass_store_to(&path, &config).unwrap();
        let store: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(store["smoke"], json!(0.8), "glass_mix → smoke");
        assert_eq!(store["blur"], json!(0.3), "blur préservé");
        assert_eq!(store["rim"], json!(2.0), "rim préservé");
        // glass_mix absent : smoke inchangé, pas de null
        let config2 = IslansiaConfig {
            glass_mix: None,
            ..IslansiaConfig::default()
        };
        write_glass_store_to(&path, &config2).unwrap();
        let store2: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            store2["smoke"],
            json!(0.8),
            "glass_mix absent : smoke inchangé"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Le résolveur de la voie CLI compose EXACTEMENT les mêmes pièces que
    /// l'écriture : stem de l'environnement (ou « island ») + base
    /// XDG/HOME + tronc `pleamar/<stem>/state/config.json`. Vérification
    /// auto-cohérente SANS mutation d'environnement (muter l'env dans les
    /// tests parallèles de core serait une course) : le stem lu deux fois
    /// de suite est le même segment du chemin produit.
    #[test]
    fn le_chemin_projection_utilisateur_compose_stem_et_base() {
        let stem = island_scene_stem().unwrap();
        let chemin = user_island_projection_path().unwrap();
        let suffixe = PathBuf::from("pleamar")
            .join(&stem)
            .join("state")
            .join("config.json");
        assert!(
            chemin.ends_with(&suffixe),
            "{chemin:?} doit finir par {suffixe:?}"
        );
    }

    #[test]
    fn la_projection_ne_contient_que_les_champs_mappes() {
        let mut config = IslansiaConfig::default();
        config.island.opacity.resting = 0.35;
        config.island.opacity.active = 0.9;
        config.island.animation.reduced_motion = true;
        config.island.spectrum.enabled = false;
        config.panel_variant = "b".to_owned();
        config.panel_lens_path = "/images/lentille.png".to_owned();
        let value = island_projection(&config);
        let root = value.as_object().unwrap();
        assert_eq!(
            root.len(),
            3,
            "schema_version + panel_variant + island seulement"
        );
        assert_eq!(value["schema_version"], 1);
        assert_eq!(value["panel_variant"], "b");
        // panel_lens_path n'est PAS projeté : aucun consommateur scène au pin
        // + pleamar journalise le contenu des fichiers watchés (§20.1 r.8).
        assert!(value.get("panel_lens_path").is_none());
        let island = value["island"].as_object().unwrap();
        assert_eq!(
            island.keys().collect::<Vec<_>>(),
            vec!["animation", "opacity", "spectrum"]
        );
        assert_eq!(value["island"]["opacity"]["resting"], 0.35);
        assert_eq!(value["island"]["opacity"]["active"], 0.9);
        assert_eq!(value["island"]["animation"]["reduced_motion"], true);
        assert_eq!(value["island"]["spectrum"]["enabled"], false);
        // Aucun champ non mappé ne s'introduit dans la projection.
        assert!(value["island"].get("geometry").is_none());
        assert!(value["island"].get("enabled").is_none());
        assert!(value["island"]["opacity"].get("monochrome").is_none());
        assert!(value["island"]["animation"].get("duration_scale").is_none());
        assert!(value.get("language").is_none());
        assert!(value.get("theme").is_none());
    }

    #[test]
    fn projection_panneau_ecrit_variant_sans_chemin() {
        // Défauts : variante "a" — projetée telle quelle.
        let value = island_projection(&IslansiaConfig::default());
        assert_eq!(value["panel_variant"], "a");
        assert!(value.get("panel_lens_path").is_none());
        // Valeur choisie : projetée SANS transformation ; le chemin de
        // lentille configuré NE SORT JAMAIS dans la projection (aucun
        // consommateur scène + journalisation amont du contenu, §20.1 r.8).
        let config = IslansiaConfig {
            panel_variant: "b".to_owned(),
            panel_lens_path: "lentille.webp".to_owned(),
            ..IslansiaConfig::default()
        };
        let value = island_projection(&config);
        assert_eq!(value["panel_variant"], "b");
        assert!(value.get("panel_lens_path").is_none());
    }

    #[test]
    fn le_chemin_suit_la_convention_du_dossier_files() {
        let base = Path::new("/data");
        assert_eq!(
            scene_projection_path(base),
            PathBuf::from("/data/pleamar/island/state/config.json")
        );
    }

    #[test]
    fn ecriture_atomique_et_relecture() {
        let directory = tempfile::tempdir().unwrap();
        let mut config = IslansiaConfig::default();
        config.island.opacity.resting = 0.4;
        config.island.animation.reduced_motion = true;
        let path = write_island_projection_to(directory.path(), &config).unwrap();
        assert_eq!(path, scene_projection_path(directory.path()));
        let entries: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["config.json".to_owned()]);
        let text = std::fs::read_to_string(&path).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["island"]["opacity"]["resting"], 0.4);
        assert_eq!(value["island"]["animation"]["reduced_motion"], true);
        assert_eq!(value["island"]["spectrum"]["enabled"], true);
        assert_eq!(value["panel_variant"], "a");
        assert!(value.get("panel_lens_path").is_none());
    }

    #[test]
    fn une_second_ecriture_remplace_le_fichier_sans_temporaire_orphelin() {
        let directory = tempfile::tempdir().unwrap();
        let mut config = IslansiaConfig::default();
        config.island.spectrum.enabled = false;
        write_island_projection_to(directory.path(), &config).unwrap();
        config.island.spectrum.enabled = true;
        let path = write_island_projection_to(directory.path(), &config).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"enabled\": true"));
        let entries: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["config.json".to_owned()]);
    }

    // Refonte Vitreus (M19) : la projection suit un stem de scène explicite,
    // confiné au charset des stems de fichiers — jamais hors du dossier files.
    #[test]
    fn la_projection_suite_le_stem_explicite() {
        let base = Path::new("/data");
        assert_eq!(
            scene_projection_path_for(base, "vitreus-island").unwrap(),
            PathBuf::from("/data/pleamar/vitreus-island/state/config.json")
        );
        // Le défaut reste « island » : la chaîne existante est inchangée.
        assert_eq!(
            scene_projection_path(base).to_string_lossy(),
            "/data/pleamar/island/state/config.json"
        );
        let directory = tempfile::tempdir().unwrap();
        let config = IslansiaConfig::default();
        let path =
            write_island_projection_to_stem(directory.path(), "vitreus-island", &config).unwrap();
        assert_eq!(
            path,
            directory
                .path()
                .join("pleamar")
                .join("vitreus-island")
                .join("state")
                .join("config.json")
        );
        let text = std::fs::read_to_string(&path).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["panel_variant"], "a");
        // Aucun fichier ne fuit vers le dossier de la scène par défaut.
        assert!(!scene_projection_path(directory.path()).exists());
    }

    #[test]
    fn le_stem_projection_refuse_les_formes_hostiles() {
        let base = Path::new("/data");
        for hostile in [
            "",
            "..",
            "a/b",
            "a.b",
            "a b",
            "a\nb",
            "../island",
            "/absolu",
            "a\\b",
        ] {
            let err = scene_projection_path_for(base, hostile).unwrap_err();
            assert!(
                err.to_string().contains("stem de fichier simple attendu"),
                "refus typé attendu pour une forme hostile"
            );
        }
        let long: String = "a".repeat(65);
        assert!(scene_projection_path_for(base, &long).is_err());
        // Formes légitimes acceptées.
        assert!(scene_projection_path_for(base, "vitreus-island").is_ok());
        assert!(scene_projection_path_for(base, "probe_1").is_ok());
    }

    // Verre, volume, luminosité (refonte Vitreus, lot UI) : le contrat
    // projection est orienté PRÉSENCE — une clé n'existe QUE si le réglage
    // est porté, jamais une clé `null`.
    #[test]
    fn les_reglages_verre_absents_produisent_des_cles_absentes() {
        let value = island_projection(&IslansiaConfig::default());
        let root = value.as_object().unwrap();
        assert_eq!(
            root.len(),
            3,
            "schema_version + panel_variant + island seulement quand le verre n'est pas géré"
        );
        // Absent du fichier = réglage non géré = la clé NE SORT PAS (jamais
        // un null que le Luau devrait distinguer d'une absence).
        for cle in ["glass_mix", "audio_volume", "brightness_level"] {
            assert!(
                value.get(cle).is_none(),
                "{cle} doit être ABSENT de la projection quand le réglage n'est pas géré"
            );
        }
    }

    #[test]
    fn les_reglages_verre_presents_projetes_tels_quels_au_top_level() {
        let mut config = IslansiaConfig {
            glass_mix: Some(0.37),
            audio_volume: Some(0.0),
            brightness_level: Some(1.0),
            ..IslansiaConfig::default()
        };
        let value = island_projection(&config);
        // Top-level, valeurs exactes (déjà bornées par le GUI et validate()),
        // aucune transformation de nom (noms de IslansiaConfig tels quels).
        assert_eq!(value["glass_mix"], 0.37);
        assert_eq!(value["audio_volume"], 0.0);
        assert_eq!(value["brightness_level"], 1.0);
        // Portage partiel : la clé non renseignée reste ABSENTE, jamais null.
        config.brightness_level = None;
        let value = island_projection(&config);
        assert_eq!(value["glass_mix"], 0.37);
        assert_eq!(value["audio_volume"], 0.0);
        assert!(value.get("brightness_level").is_none());
    }

    // Le stem `vitreus` (scène vitreus posée à côté de l'île) suit la même
    // redirection que `vitreus-island` : dossier files propre au stem,
    // jamais de fuite vers la scène « island ».
    #[test]
    fn la_projection_suite_le_stem_vitreus() {
        let base = Path::new("/data");
        assert_eq!(
            scene_projection_path_for(base, "vitreus").unwrap(),
            PathBuf::from("/data/pleamar/vitreus/state/config.json")
        );
        let directory = tempfile::tempdir().unwrap();
        let config = IslansiaConfig {
            glass_mix: Some(0.5),
            ..IslansiaConfig::default()
        };
        let path = write_island_projection_to_stem(directory.path(), "vitreus", &config).unwrap();
        assert_eq!(
            path,
            directory
                .path()
                .join("pleamar")
                .join("vitreus")
                .join("state")
                .join("config.json")
        );
        let text = std::fs::read_to_string(&path).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["glass_mix"], 0.5);
        // Aucun fichier ne fuit vers le dossier de la scène par défaut.
        assert!(!scene_projection_path(directory.path()).exists());
    }
}
