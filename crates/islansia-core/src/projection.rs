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
//! et les DEUX champs du matériau du panneau notifications (lot 3) :
//! `panel_variant` et `panel_lens_path`, écrits à la RACINE de la projection
//! (noms de `IslansiaConfig` tels quels) pour le câblage du consommateur
//! scène par le Master juste après le lot 3 — d'ici là, island.luau les
//! ignore (clés sans lecteur, tolérance éprouvée par config_bridge T7/T8 :
//! fichier lu et appliqué, clés sans effet, aucun runtime error).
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

/// Stem de la scène île : le lanceur la démarre avec `SCENE_FILE=island.plm`
/// (islansia.sh:9) et le dossier `files` suit ce stem (amont
/// `logic_luau.rs:508-514`). Toute scène renommée (sonde) possède son propre
/// dossier : la projection cible la scène réelle « island » uniquement.
pub const ISLAND_SCENE: &str = "island";

/// Contenu projeté : les champs mappés vers les faits consommés, plus les
/// deux champs du panneau notifications (lot 3, consommateur câblé par le
/// Master ensuite). La structure reprend les noms de `IslansiaConfig` tels
/// quels (aucun nom inventé), pour que le Luau lise un arbre de forme config.rs.
pub fn island_projection(config: &IslansiaConfig) -> serde_json::Value {
    json!({
        "schema_version": config.schema_version,
        "panel_variant": config.panel_variant,
        "panel_lens_path": config.panel_lens_path,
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
    })
}

/// Chemin de la projection sous une base de données explicite (XDG_DATA_HOME
/// ou `$HOME/.local/share` en production, répertoire temporaire en test).
pub fn scene_projection_path(base: &Path) -> PathBuf {
    base.join("pleamar")
        .join(ISLAND_SCENE)
        .join("state")
        .join("config.json")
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
    let path = scene_projection_path(base);
    let mut payload = serde_json::to_vec_pretty(&island_projection(config))?;
    payload.push(b'\n');
    atomic::write(&path, &payload)?;
    Ok(path)
}

/// Écrit la projection vers la base de données de l'utilisateur. Échoue
/// proprement si la base est inaccessible : l'app Paramètres affiche l'échec
/// sans jamais casser l'enregistrement de la configuration elle-même.
pub fn write_island_projection(config: &IslansiaConfig) -> Result<PathBuf> {
    write_island_projection_to(&data_base(), config)
}

#[cfg(test)]
mod tests {
    use super::*;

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
            4,
            "schema_version + panel_variant + panel_lens_path + island seulement"
        );
        assert_eq!(value["schema_version"], 1);
        assert_eq!(value["panel_variant"], "b");
        assert_eq!(value["panel_lens_path"], "/images/lentille.png");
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
    fn projection_panneau_ecrit_variant_et_lentille() {
        // Défauts : variante "a", pas de lentille — projetés tels quels.
        let value = island_projection(&IslansiaConfig::default());
        assert_eq!(value["panel_variant"], "a");
        assert_eq!(value["panel_lens_path"], "");
        // Valeurs choisies : projetées SANS transformation (le Luau consomme
        // la chaîne brute ; la borne 4096 est le domaine de validate()).
        let config = IslansiaConfig {
            panel_variant: "b".to_owned(),
            panel_lens_path: "lentille.webp".to_owned(),
            ..IslansiaConfig::default()
        };
        let value = island_projection(&config);
        assert_eq!(value["panel_variant"], "b");
        assert_eq!(value["panel_lens_path"], "lentille.webp");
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
        assert_eq!(value["panel_lens_path"], "");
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
}
