//! Store de générations à racine UNIQUE : `GenerationStore::new(root)` désigne
//! la racine réelle du store — l'annuaire d'état Islansia
//! (`$XDG_STATE_HOME/islansia`), jamais un sous-dossier `generations`. Le store
//! crée lui-même dessous : `generations/` (une par génération), `staging/`,
//! `history/`, `current.json` (pointeur actif) et `store.lock` (verrou
//! exclusif). Le doublon historique `generations/generations` produit par les
//! appelants est corrigé (passe 24) : la CLI passe `state` directement.

use crate::{IslansiaError, Result};
#[cfg(unix)]
use rustix::fs::{flock, FlockOperation};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_FILES: usize = 4096;
const MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: PathBuf,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenerationManifest {
    pub format: u32,
    pub generation: String,
    pub created_at_unix: u64,
    pub parent: Option<String>,
    pub components: BTreeMap<String, String>,
    /// Répertoires créés sous payload/ (champ additif, défaut vide pour les
    /// manifestes plus anciens) : l'inventaire disque exact les exige aussi.
    #[serde(default)]
    pub directories: Vec<PathBuf>,
    pub files: Vec<FileEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurrentPointer {
    pub format: u32,
    pub generation: String,
    pub previous: Option<String>,
    pub activated_at_unix: u64,
}

/// Verrou exclusif du store (flock(2), noyau) : tenu pendant toute transaction
/// (stage, activate, rollback, restore_pointer). La fermeture du fichier le
/// libère ; un crash du processus aussi — ce n'est pas un fichier drapeau.
#[cfg(unix)]
#[derive(Debug)]
pub struct StoreLock {
    _file: File,
}

#[cfg(not(unix))]
#[derive(Debug)]
pub struct StoreLock {}

#[derive(Debug, Clone)]
pub struct GenerationStore {
    root: PathBuf,
}

impl GenerationStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn generations(&self) -> PathBuf {
        self.root.join("generations")
    }

    fn staging(&self) -> PathBuf {
        self.root.join("staging")
    }

    fn pointer_path(&self) -> PathBuf {
        self.root.join("current.json")
    }

    fn lock_path(&self) -> PathBuf {
        self.root.join("store.lock")
    }

    fn generation_dir(&self, id: &str) -> Result<PathBuf> {
        validate_id(id)?;
        Ok(self.generations().join(id))
    }

    /// Verrou exclusif non bloquant sur le store. Un échec `Conflict`
    /// (« store de générations occupé ») signifie qu'une autre transaction est
    /// en cours dans un autre processus : réessayer plus tard. Hors Unix, aucun
    /// verrou inter-processus n'existe (plateforme non supportée).
    #[cfg(unix)]
    pub fn try_lock(&self) -> Result<StoreLock> {
        std::fs::create_dir_all(&self.root)?;
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.lock_path())?;
        match flock(&file, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => Ok(StoreLock { _file: file }),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                Err(IslansiaError::Conflict(
                    "store de générations occupé : une transaction est déjà en cours".to_owned(),
                ))
            }
            Err(error) => Err(IslansiaError::Io(std::io::Error::from(error))),
        }
    }

    #[cfg(not(unix))]
    pub fn try_lock(&self) -> Result<StoreLock> {
        Ok(StoreLock {})
    }

    /// Pointeur actif lu SANS valider le contenu de la génération visée : la
    /// génération active peut être corrompue, le pointeur reste la vérité de ce
    /// qui est actif. `None` = absent ; une erreur ne concerne que le pointeur
    /// lui-même (illisible ou tronqué).
    pub fn current_pointer(&self) -> Result<Option<CurrentPointer>> {
        if !self.pointer_path().exists() {
            return Ok(None);
        }
        Ok(Some(read_json(&self.pointer_path())?))
    }

    pub fn current(&self) -> Result<Option<CurrentPointer>> {
        match self.current_pointer()? {
            Some(pointer) => {
                self.validate_generation(&pointer.generation)?;
                Ok(Some(pointer))
            }
            None => Ok(None),
        }
    }

    pub fn current_payload(&self) -> Result<Option<PathBuf>> {
        Ok(self
            .current()?
            .map(|pointer| self.generations().join(&pointer.generation).join("payload")))
    }

    /// Prépare une génération complète sans modifier le pointeur actif.
    /// Création exclusive : la génération ne peut jamais écraser une existante,
    /// et le verrou exclut deux stagings concurrents.
    pub fn stage(
        &self,
        source: &Path,
        components: BTreeMap<String, String>,
    ) -> Result<GenerationManifest> {
        if !source.is_dir() {
            return Err(IslansiaError::InvalidState(
                "source de génération absente".to_owned(),
            ));
        }
        let _lock = self.try_lock()?;
        let id = new_id();
        let staging_dir = self.staging().join(&id);
        let staged = self.stage_into(&id, &staging_dir, source, components);
        if staged.is_err() {
            let _ = std::fs::remove_dir_all(&staging_dir);
        }
        staged
    }

    fn stage_into(
        &self,
        id: &str,
        staging_dir: &Path,
        source: &Path,
        components: BTreeMap<String, String>,
    ) -> Result<GenerationManifest> {
        let payload = staging_dir.join("payload");
        std::fs::create_dir_all(&payload)?;
        let mut recolte = Recolte::default();
        copy_tree(source, &payload, source, &mut recolte)?;
        let Recolte {
            mut files,
            mut directories,
            ..
        } = recolte;
        files.sort_by(|left, right| left.path.cmp(&right.path));
        directories.sort();
        directories.dedup();
        if files.is_empty() {
            return Err(IslansiaError::InvalidState(
                "génération vide refusée".to_owned(),
            ));
        }
        // Chaîne de parenté lue sans validation : une génération active
        // corrompue n'empêche pas de préparer une révision saine.
        let parent = self.current_pointer()?.map(|pointer| pointer.generation);
        let manifest = GenerationManifest {
            format: 1,
            generation: id.to_owned(),
            created_at_unix: now(),
            parent,
            components,
            directories,
            files,
        };
        write_json_atomic(&staging_dir.join("manifest.json"), &manifest)?;
        let final_dir = self.generation_dir(id)?;
        std::fs::create_dir_all(self.generations())?;
        // Création exclusive (sous verrou) : un répertoire déjà présent — y
        // compris un lien symbolique planté — n'est jamais remplacé par le
        // rename ; l'écrasement est refusé.
        if final_dir.symlink_metadata().is_ok() {
            return Err(IslansiaError::Conflict(format!(
                "génération déjà présente : {id}"
            )));
        }
        std::fs::rename(staging_dir, &final_dir)?;
        self.validate_generation(id)?;
        Ok(manifest)
    }

    pub fn validate_generation(&self, id: &str) -> Result<()> {
        let directory = self.generation_dir(id)?;
        let manifest: GenerationManifest = read_json(&directory.join("manifest.json"))?;
        if manifest.format != 1 || manifest.generation != id {
            return Err(IslansiaError::InvalidState(
                "manifeste de génération incohérent".to_owned(),
            ));
        }
        for entry in &manifest.files {
            validate_relative_path(&entry.path)?;
            let path = directory.join("payload").join(&entry.path);
            let metadata = std::fs::symlink_metadata(&path)?;
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(IslansiaError::UnsafePath(entry.path.clone()));
            }
            let (hash, bytes) = hash_file(&path)?;
            if hash != entry.sha256 || bytes != entry.bytes {
                return Err(IslansiaError::HealthCheck(format!(
                    "hash invalide pour {}",
                    entry.path.display()
                )));
            }
        }
        for declared in &manifest.directories {
            validate_relative_path(declared)?;
            let path = directory.join("payload").join(declared);
            let metadata = std::fs::symlink_metadata(&path)?;
            if !metadata.is_dir() || metadata.file_type().is_symlink() {
                return Err(IslansiaError::UnsafePath(declared.clone()));
            }
        }
        Self::refuse_payload_non_manifeste(&directory, &manifest)
    }

    /// Inventaire disque EXACT (risque #152) : tout fichier ou répertoire
    /// présent sous payload/ mais ABSENT du manifeste est refusé — un artefact
    /// non manifesté ne doit jamais atteindre le health check ni l'exécution.
    /// La marche récursive ne suit jamais les liens symboliques.
    fn refuse_payload_non_manifeste(directory: &Path, manifest: &GenerationManifest) -> Result<()> {
        let payload = directory.join("payload");
        let mut files = BTreeSet::new();
        let mut directories = BTreeSet::new();
        inventory(&payload, &payload, &mut files, &mut directories)?;
        let declares_files: BTreeSet<&Path> = manifest
            .files
            .iter()
            .map(|entry| entry.path.as_path())
            .collect();
        let declares_directories: BTreeSet<&Path> = manifest
            .directories
            .iter()
            .map(|path| path.as_path())
            .collect();
        for present in &directories {
            if !declares_directories.contains(present.as_path()) {
                return Err(IslansiaError::InvalidState(format!(
                    "répertoire non manifesté : {}",
                    present.display()
                )));
            }
        }
        for present in &files {
            if !declares_files.contains(present.as_path()) {
                return Err(IslansiaError::InvalidState(format!(
                    "fichier non manifesté : {}",
                    present.display()
                )));
            }
        }
        Ok(())
    }

    /// Le health check reçoit le payload candidat. En cas d’échec, le pointeur
    /// actif n’a jamais changé : shell, services et thèmes restent sur la même révision.
    /// La réactivation de la génération déjà active est refusée, et le payload
    /// devient immuable (fichiers 0444, répertoires 0555) AVANT la bascule du
    /// pointeur : une fois publiée, une génération ne peut plus être modifiée,
    /// et tout échec ultérieur laisse le pointeur intact.
    pub fn activate<F>(&self, id: &str, mut health_check: F) -> Result<CurrentPointer>
    where
        F: FnMut(&Path) -> Result<()>,
    {
        let _lock = self.try_lock()?;
        self.validate_generation(id)?;
        let candidate_dir = self.generation_dir(id)?;
        health_check(&candidate_dir.join("payload"))?;
        // Lue sans validation : l'active corrompue n'empêche pas de publier une
        // génération saine (sa chaîne reste enregistrée dans l'historique).
        let previous = self.current_pointer()?;
        if previous.as_ref().map(|pointer| pointer.generation.as_str()) == Some(id) {
            return Err(IslansiaError::Conflict(
                "génération déjà active : réactivation refusée".to_owned(),
            ));
        }
        publish_immutable(&candidate_dir.join("payload"))?;
        let pointer = CurrentPointer {
            format: 1,
            generation: id.to_owned(),
            previous: previous.as_ref().map(|current| current.generation.clone()),
            activated_at_unix: now(),
        };
        if let Some(previous) = previous {
            let history = self.root.join("history");
            std::fs::create_dir_all(&history)?;
            write_json_atomic(
                &history.join(format!("{}.json", previous.generation)),
                &previous,
            )?;
        }
        write_json_atomic(&self.pointer_path(), &pointer)?;
        let reread: CurrentPointer = read_json(&self.pointer_path())?;
        if reread != pointer {
            return Err(IslansiaError::HealthCheck(
                "lecture après bascule différente".to_owned(),
            ));
        }
        Ok(pointer)
    }

    /// Rétablit exactement un pointeur antérieur, sans revalider la génération visée :
    /// c'est la contrepartie transactionnelle d'une bascule dont le shell lancé ne
    /// devient pas prêt. Restaurer un pointeur vers une génération corrompue est un
    /// état légitime : `current` continuera de le signaler, la roue N2 listera les
    /// générations valides.
    pub fn restore_pointer(&self, pointer: &CurrentPointer) -> Result<()> {
        let _lock = self.try_lock()?;
        validate_id(&pointer.generation)?;
        write_json_atomic(&self.pointer_path(), pointer)?;
        Ok(())
    }

    pub fn rollback(&self) -> Result<CurrentPointer> {
        self.rollback_with_health_check(|_| Ok(()))
    }

    /// Rollback robuste aux corruptions : il ne dépend PAS de la validité de la
    /// génération active. Le pointeur est lu sans validation du contenu
    /// (`current_pointer`) ; le candidat est la plus récente génération VALIDE
    /// (manifeste + inventaire disque exact, via `valid_generations`) différente
    /// de l'active courante — même corrompue. Le candidat est soumis au health
    /// check avant la bascule ; son entrée d'historique est exigée (on ne bascule
    /// que vers une génération réellement activée, dont la chaîne est connue).
    /// Aucune candidate valide : erreur typée, pointeur intact.
    pub fn rollback_with_health_check<F>(&self, mut health_check: F) -> Result<CurrentPointer>
    where
        F: FnMut(&Path) -> Result<()>,
    {
        let _lock = self.try_lock()?;
        let current = self
            .current_pointer()?
            .ok_or_else(|| IslansiaError::InvalidState("aucune génération active".to_owned()))?;
        let candidate = self
            .valid_generations()?
            .into_iter()
            .find(|manifest| manifest.generation != current.generation)
            .ok_or_else(|| {
                IslansiaError::InvalidState(
                    "aucune génération valide antérieure au rollback".to_owned(),
                )
            })?;
        let candidate_pointer: CurrentPointer = read_json(
            &self
                .root
                .join("history")
                .join(format!("{}.json", candidate.generation)),
        )?;
        health_check(&self.generation_dir(&candidate.generation)?.join("payload"))?;
        let pointer = CurrentPointer {
            format: 1,
            generation: candidate.generation,
            previous: candidate_pointer.previous,
            activated_at_unix: now(),
        };
        write_json_atomic(&self.pointer_path(), &pointer)?;
        Ok(pointer)
    }

    /// Générations au manifeste et à l’inventaire valides, de la plus récente à la plus ancienne.
    pub fn valid_generations(&self) -> Result<Vec<GenerationManifest>> {
        let directory = self.generations();
        if !directory.exists() {
            return Ok(Vec::new());
        }
        let mut manifests = Vec::new();
        for entry in std::fs::read_dir(&directory)? {
            let entry = entry?;
            let Some(id) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if self.validate_generation(&id).is_err() {
                continue;
            }
            manifests.push(read_json::<GenerationManifest>(
                &self.generation_dir(&id)?.join("manifest.json"),
            )?);
        }
        manifests.sort_by(|left, right| {
            right
                .created_at_unix
                .cmp(&left.created_at_unix)
                .then_with(|| right.generation.cmp(&left.generation))
        });
        Ok(manifests)
    }

    pub fn prune_staging(&self) -> Result<()> {
        let _lock = self.try_lock()?;
        if self.staging().exists() {
            std::fs::remove_dir_all(self.staging())?;
        }
        Ok(())
    }
}

pub fn validate_relative_path(path: &Path) -> Result<()> {
    if path.as_os_str().is_empty() || path.is_absolute() {
        return Err(IslansiaError::UnsafePath(path.to_path_buf()));
    }
    if path.components().any(|component| {
        !matches!(component, Component::Normal(_)) || component.as_os_str() == ".."
    }) {
        return Err(IslansiaError::UnsafePath(path.to_path_buf()));
    }
    Ok(())
}

fn validate_id(id: &str) -> Result<()> {
    if id.is_empty()
        || id.len() > 80
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(IslansiaError::InvalidState(
            "identifiant de génération invalide".to_owned(),
        ));
    }
    Ok(())
}

fn new_id() -> String {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("g-{nanos}-{}-{sequence}", std::process::id())
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Récolte incrémentale de la copie : fichiers manifestés, répertoires créés
/// et total cumulé en O(n) — une seule passe, plus de somme recalculée à
/// chaque fichier.
#[derive(Default)]
struct Recolte {
    files: Vec<FileEntry>,
    directories: Vec<PathBuf>,
    total: u64,
}

fn copy_tree(source: &Path, destination: &Path, root: &Path, recolte: &mut Recolte) -> Result<()> {
    if recolte.files.len() >= MAX_FILES {
        return Err(IslansiaError::InvalidState(
            "trop de fichiers dans la génération".to_owned(),
        ));
    }
    for item in std::fs::read_dir(source)? {
        let item = item?;
        let source_path = item.path();
        let relative = source_path
            .strip_prefix(root)
            .map_err(|_| {
                IslansiaError::InvalidState("chemin hors de la source de génération".to_owned())
            })?
            .to_path_buf();
        validate_relative_path(&relative)?;
        let metadata = std::fs::symlink_metadata(&source_path)?;
        if metadata.file_type().is_symlink() {
            return Err(IslansiaError::UnsafePath(relative));
        }
        let destination_path = destination.join(&relative);
        if metadata.is_dir() {
            std::fs::create_dir_all(&destination_path)?;
            recolte.directories.push(relative);
            copy_tree(&source_path, destination, root, recolte)?;
        } else if metadata.is_file() {
            if let Some(parent) = destination_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(&source_path, &destination_path)?;
            let (sha256, bytes) = hash_file(&destination_path)?;
            if recolte.total + bytes > MAX_TOTAL_BYTES {
                return Err(IslansiaError::InvalidState(
                    "génération supérieure à 512 Mio".to_owned(),
                ));
            }
            recolte.total += bytes;
            recolte.files.push(FileEntry {
                path: relative,
                sha256,
                bytes,
            });
        }
    }
    Ok(())
}

fn hash_file(path: &Path) -> Result<(String, u64)> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut bytes = 0_u64;
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
        bytes += count as u64;
    }
    Ok((format!("{:x}", hasher.finalize()), bytes))
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T> {
    let mut text = String::new();
    File::open(path)?.read_to_string(&mut text)?;
    Ok(serde_json::from_str(&text)?)
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let mut payload = serde_json::to_vec_pretty(value)?;
    payload.push(b'\n');
    crate::atomic::write(path, &payload)
}

/// Marche récursive qui ne suit jamais les liens symboliques : récolte les
/// chemins relatifs des fichiers et des répertoires présents sous `directory`.
fn inventory(
    base: &Path,
    directory: &Path,
    files: &mut BTreeSet<PathBuf>,
    directories: &mut BTreeSet<PathBuf>,
) -> Result<()> {
    for item in std::fs::read_dir(directory)? {
        let item = item?;
        let path = item.path();
        let relative = path
            .strip_prefix(base)
            .map_err(|_| IslansiaError::InvalidState("inventaire hors du payload".to_owned()))?
            .to_path_buf();
        validate_relative_path(&relative)?;
        let metadata = std::fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            return Err(IslansiaError::UnsafePath(relative));
        }
        if metadata.is_dir() {
            directories.insert(relative);
            inventory(base, &path, files, directories)?;
        } else if metadata.is_file() {
            files.insert(relative);
        }
    }
    Ok(())
}

/// Publication immuable : fichiers du payload en 0444, répertoires en 0555.
/// Idempotent (réactiver une génération déjà publiée re-parcourt sans erreur) ;
/// une écriture suivante échoue pour un utilisateur ordinaire.
#[cfg(unix)]
fn publish_immutable(payload: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut stack = vec![payload.to_path_buf()];
    while let Some(directory) = stack.pop() {
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o555))?;
        for item in std::fs::read_dir(&directory)? {
            let item = item?;
            let path = item.path();
            let relative = path
                .strip_prefix(payload)
                .map_err(|_| {
                    IslansiaError::InvalidState("payload publié hors de sa racine".to_owned())
                })?
                .to_path_buf();
            let metadata = std::fs::symlink_metadata(&path)?;
            if metadata.file_type().is_symlink() {
                return Err(IslansiaError::UnsafePath(relative));
            }
            if metadata.is_dir() {
                stack.push(path);
            } else if metadata.is_file() {
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444))?;
            }
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn publish_immutable(_payload: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> tempfile::TempDir {
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir(directory.path().join("shell")).unwrap();
        std::fs::write(directory.path().join("shell/island.plm"), "scene Test {}").unwrap();
        std::fs::write(directory.path().join("config.json"), "{}").unwrap();
        directory
    }

    fn components() -> BTreeMap<String, String> {
        BTreeMap::from([
            ("shell".to_owned(), "revision-a".to_owned()),
            ("services".to_owned(), "revision-a".to_owned()),
            ("theme".to_owned(), "revision-a".to_owned()),
        ])
    }

    #[test]
    fn activation_apres_hash_et_health_check() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let manifest = store.stage(source.path(), components()).unwrap();
        let pointer = store
            .activate(&manifest.generation, |payload| {
                assert!(payload.join("shell/island.plm").is_file());
                Ok(())
            })
            .unwrap();
        assert_eq!(pointer.generation, manifest.generation);
        assert!(store.current_payload().unwrap().unwrap().is_dir());
    }

    #[test]
    fn echec_health_check_ne_change_pas_la_generation_active() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let first = store.stage(source.path(), components()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let second = store.stage(source.path(), components()).unwrap();
        assert!(store
            .activate(&second.generation, |_| {
                Err(IslansiaError::HealthCheck("crash simulé".to_owned()))
            })
            .is_err());
        assert_eq!(
            store.current().unwrap().unwrap().generation,
            first.generation
        );
    }

    #[test]
    fn corruption_detectee_avant_bascule() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let manifest = store.stage(source.path(), components()).unwrap();
        let path = root
            .path()
            .join("generations")
            .join(&manifest.generation)
            .join("payload/config.json");
        std::fs::write(path, "corrompu").unwrap();
        assert!(store.activate(&manifest.generation, |_| Ok(())).is_err());
    }

    #[test]
    fn rollback_de_l_ensemble() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let first = store.stage(source.path(), components()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let second = store.stage(source.path(), components()).unwrap();
        store.activate(&second.generation, |_| Ok(())).unwrap();
        assert_eq!(store.rollback().unwrap().generation, first.generation);
    }

    #[test]
    fn chemins_traversants_refuses() {
        assert!(validate_relative_path(Path::new("../secret")).is_err());
        assert!(validate_relative_path(Path::new("/etc/passwd")).is_err());
        assert!(validate_relative_path(Path::new("shell/island.plm")).is_ok());
    }

    #[test]
    fn liens_symboliques_non_copies() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let source = source();
            symlink("/etc/passwd", source.path().join("secret")).unwrap();
            let root = tempfile::tempdir().unwrap();
            let store = GenerationStore::new(root.path());
            assert!(store.stage(source.path(), components()).is_err());
        }
    }

    fn entries(directory: &Path) -> usize {
        std::fs::read_dir(directory)
            .map(|entries| entries.count())
            .unwrap_or(0)
    }

    fn generation_path(root: &Path, id: &str, relative: &str) -> PathBuf {
        root.join("generations").join(id).join(relative)
    }

    /// Rend un fichier du payload à nouveau modifiable : une génération publiée
    /// est immuable (0444/0555) ; les tests de corruption doivent d'abord
    /// ré-autoriser l'écriture, comme un opérateur le ferait hors du store.
    fn rendre_modifiable(path: &Path) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        #[cfg(not(unix))]
        let _ = path;
    }

    #[test]
    fn lien_symbolique_refuse_sans_chemin_absolu_dans_le_message() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let source = source();
            symlink("/etc/passwd", source.path().join("shell/secret")).unwrap();
            let root = tempfile::tempdir().unwrap();
            let store = GenerationStore::new(root.path());
            let message = store
                .stage(source.path(), components())
                .unwrap_err()
                .to_string();
            assert_eq!(message, "chemin refusé: shell/secret");
            assert!(!message.contains(source.path().to_str().unwrap()));
        }
    }

    #[test]
    fn echec_de_staging_nettoie_le_dossier_partiel() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let source = source();
            symlink("/etc/passwd", source.path().join("shell/secret")).unwrap();
            let root = tempfile::tempdir().unwrap();
            let store = GenerationStore::new(root.path());
            assert!(store.stage(source.path(), components()).is_err());
            assert_eq!(entries(&root.path().join("staging")), 0);
            assert_eq!(entries(&root.path().join("generations")), 0);
            assert!(store.current().unwrap().is_none());
        }
    }

    #[test]
    fn crash_pendant_le_staging_nettoye_par_prune() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let first = store.stage(source.path(), components()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let partial = root.path().join("staging/g-interrompue/payload/shell");
        std::fs::create_dir_all(&partial).unwrap();
        std::fs::write(partial.join("island.plm"), "scene Tronq").unwrap();
        store.prune_staging().unwrap();
        assert!(!root.path().join("staging").exists());
        assert_eq!(
            store.current().unwrap().unwrap().generation,
            first.generation
        );
        store.validate_generation(&first.generation).unwrap();
    }

    #[test]
    fn temporaire_orphelin_avant_renommage_ne_bloque_pas_la_bascule() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let first = store.stage(source.path(), components()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let pid = std::process::id();
        for orphan in [
            format!("current.{pid}.tmp"),
            format!(".current.json.{pid}-0-0.tmp"),
        ] {
            std::fs::write(root.path().join(orphan), "{\"format\": 1, \"gen").unwrap();
        }
        assert_eq!(
            store.current().unwrap().unwrap().generation,
            first.generation
        );
        let second = store.stage(source.path(), components()).unwrap();
        store.activate(&second.generation, |_| Ok(())).unwrap();
        assert_eq!(
            store.current().unwrap().unwrap().generation,
            second.generation
        );
    }

    #[test]
    fn pointeur_tronque_refuse_sans_faux_succes() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let first = store.stage(source.path(), components()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let pointer = root.path().join("current.json");
        std::fs::write(&pointer, "{\"format\": 1, \"generation\": \"g-").unwrap();
        let truncated = std::fs::read(&pointer).unwrap();
        assert!(store.current().is_err());
        assert!(store.current_payload().is_err());
        assert!(store.activate(&first.generation, |_| Ok(())).is_err());
        assert!(store.stage(source.path(), components()).is_err());
        assert!(store.rollback().is_err());
        assert_eq!(std::fs::read(&pointer).unwrap(), truncated);
    }

    #[test]
    fn manifeste_tronque_refuse_l_activation_avant_le_health_check() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let first = store.stage(source.path(), components()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let second = store.stage(source.path(), components()).unwrap();
        let manifest = generation_path(root.path(), &second.generation, "manifest.json");
        let bytes = std::fs::read(&manifest).unwrap();
        std::fs::write(&manifest, &bytes[..bytes.len() / 2]).unwrap();
        let mut health_checked = false;
        assert!(store
            .activate(&second.generation, |_| {
                health_checked = true;
                Ok(())
            })
            .is_err());
        assert!(!health_checked);
        assert_eq!(
            store.current().unwrap().unwrap().generation,
            first.generation
        );
    }

    #[test]
    fn lien_symbolique_introduit_dans_le_payload_refuse() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let source = source();
            let root = tempfile::tempdir().unwrap();
            let store = GenerationStore::new(root.path());
            let manifest = store.stage(source.path(), components()).unwrap();
            let copied = generation_path(root.path(), &manifest.generation, "payload/config.json");
            std::fs::remove_file(&copied).unwrap();
            symlink(source.path().join("config.json"), &copied).unwrap();
            let message = store
                .activate(&manifest.generation, |_| Ok(()))
                .unwrap_err()
                .to_string();
            assert_eq!(message, "chemin refusé: config.json");
            assert!(store.current().unwrap().is_none());
        }
    }

    #[test]
    fn manifeste_avec_chemin_traversant_refuse() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let manifest = store.stage(source.path(), components()).unwrap();
        let mut altered = manifest.clone();
        altered.files[0].path = PathBuf::from("../../current.json");
        std::fs::write(
            generation_path(root.path(), &manifest.generation, "manifest.json"),
            serde_json::to_vec(&altered).unwrap(),
        )
        .unwrap();
        assert!(store.validate_generation(&manifest.generation).is_err());
        assert!(store.activate(&manifest.generation, |_| Ok(())).is_err());
        assert!(store.current().unwrap().is_none());
    }

    #[test]
    fn permission_refusee_laisse_le_pointeur_et_le_staging_propres() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let source = source();
            let root = tempfile::tempdir().unwrap();
            let store = GenerationStore::new(root.path());
            let first = store.stage(source.path(), components()).unwrap();
            store.activate(&first.generation, |_| Ok(())).unwrap();
            let generations = root.path().join("generations");
            std::fs::set_permissions(&generations, std::fs::Permissions::from_mode(0o555)).unwrap();
            let probe = generations.join("sonde");
            let privileged = std::fs::write(&probe, "").is_ok();
            if !privileged {
                assert!(store.stage(source.path(), components()).is_err());
                assert_eq!(entries(&root.path().join("staging")), 0);
                assert_eq!(
                    store.current().unwrap().unwrap().generation,
                    first.generation
                );
            }
            std::fs::set_permissions(&generations, std::fs::Permissions::from_mode(0o755)).unwrap();
            let _ = std::fs::remove_file(probe);
        }
    }

    #[test]
    fn rollback_sans_historique_refuse_sans_toucher_au_pointeur() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let first = store.stage(source.path(), components()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let second = store.stage(source.path(), components()).unwrap();
        store.activate(&second.generation, |_| Ok(())).unwrap();
        std::fs::remove_file(
            root.path()
                .join("history")
                .join(format!("{}.json", first.generation)),
        )
        .unwrap();
        assert!(store.rollback().is_err());
        assert_eq!(
            store.current().unwrap().unwrap().generation,
            second.generation
        );
    }

    #[test]
    fn pointeur_retabli_exactement_et_sans_valider_le_contenu() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let first = store.stage(source.path(), components()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let second = store.stage(source.path(), components()).unwrap();
        store.activate(&second.generation, |_| Ok(())).unwrap();
        let saved = store.current().unwrap().unwrap();
        assert_eq!(store.rollback().unwrap().generation, first.generation);
        store.restore_pointer(&saved).unwrap();
        assert_eq!(store.current().unwrap().unwrap(), saved);
        // Un pointeur vers une génération corrompue est un état légitime à rétablir :
        // restore_pointer ne juge pas le contenu, current() continuera de le signaler.
        let corrompu = generation_path(root.path(), &first.generation, "payload/config.json");
        rendre_modifiable(&corrompu);
        std::fs::write(&corrompu, "corrompu").unwrap();
        let corrupted = CurrentPointer {
            format: 1,
            generation: first.generation,
            previous: None,
            activated_at_unix: 0,
        };
        store.restore_pointer(&corrupted).unwrap();
        assert_eq!(
            std::fs::read_to_string(store.pointer_path()).unwrap(),
            serde_json::to_string_pretty(&corrupted).unwrap() + "\n"
        );
        assert!(store.current().is_err());
        // Un identifiant non conforme n'écrit jamais le pointeur.
        assert!(store
            .restore_pointer(&CurrentPointer {
                format: 1,
                generation: "../fuite".to_owned(),
                previous: None,
                activated_at_unix: 0,
            })
            .is_err());
        assert_eq!(
            std::fs::read_to_string(store.pointer_path()).unwrap(),
            serde_json::to_string_pretty(&corrupted).unwrap() + "\n"
        );
    }

    #[test]
    fn rollback_soumet_le_payload_precedent_au_health_check() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let first = store.stage(source.path(), components()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let second = store.stage(source.path(), components()).unwrap();
        store.activate(&second.generation, |_| Ok(())).unwrap();
        let expected = generation_path(root.path(), &first.generation, "payload");
        let mut checked = Vec::new();
        assert!(store
            .rollback_with_health_check(|payload| {
                checked.push(payload.to_path_buf());
                Err(IslansiaError::HealthCheck("scène refusée".to_owned()))
            })
            .is_err());
        assert_eq!(checked, vec![expected]);
        assert_eq!(
            store.current().unwrap().unwrap().generation,
            second.generation
        );
        let pointer = store.rollback_with_health_check(|_| Ok(())).unwrap();
        assert_eq!(pointer.generation, first.generation);
    }

    #[test]
    fn generations_valides_sans_les_corrompues_de_la_plus_recente_a_l_ancienne() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        assert!(store.valid_generations().unwrap().is_empty());
        let ids = (0..3)
            .map(|_| store.stage(source.path(), components()).unwrap().generation)
            .collect::<Vec<_>>();
        std::fs::write(
            generation_path(root.path(), &ids[1], "payload/config.json"),
            "corrompu",
        )
        .unwrap();
        let valid = store
            .valid_generations()
            .unwrap()
            .into_iter()
            .map(|manifest| manifest.generation)
            .collect::<Vec<_>>();
        assert_eq!(valid, vec![ids[2].clone(), ids[0].clone()]);
    }

    #[test]
    fn verrou_exclusif_refuse_le_second_acces_puis_se_relibere() {
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let lock = store.try_lock().unwrap();
        // flock(2) : deux descripteurs distincts du même fichier se disputent le
        // verrou, y compris dans le même processus — un second accès concurrent
        // est refusé avec l'erreur typée « store occupé ».
        assert!(matches!(store.try_lock(), Err(IslansiaError::Conflict(_))));
        drop(lock);
        store.try_lock().unwrap();
    }

    #[test]
    fn stage_refuse_une_generation_deja_presente_creation_exclusive() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        std::fs::create_dir_all(root.path().join("generations/g-existante")).unwrap();
        assert!(matches!(
            store.stage_into(
                "g-existante",
                &root.path().join("staging/g-existante"),
                source.path(),
                components()
            ),
            Err(IslansiaError::Conflict(_))
        ));
        // Le répertoire préexistant n'a jamais été remplacé ni peuplé.
        assert_eq!(entries(&root.path().join("generations/g-existante")), 0);
    }

    #[test]
    fn payload_publie_immuable_et_reactivation_refusee() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let source = source();
            let root = tempfile::tempdir().unwrap();
            let store = GenerationStore::new(root.path());
            let manifest = store.stage(source.path(), components()).unwrap();
            let id = manifest.generation;
            store.activate(&id, |_| Ok(())).unwrap();
            let payload = generation_path(root.path(), &id, "payload");
            let fichier = payload.join("config.json");
            assert_eq!(
                std::fs::metadata(&fichier).unwrap().permissions().mode() & 0o777,
                0o444
            );
            assert_eq!(
                std::fs::metadata(&payload).unwrap().permissions().mode() & 0o777,
                0o555
            );
            assert_eq!(
                std::fs::metadata(payload.join("shell"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o555
            );
            // Une écriture échoue pour un utilisateur ordinaire ; en environnement
            // privilégié (root) la garantie est structurelle (mode 0444) mais
            // l'échec d'écriture n'est pas rejouable.
            if std::fs::write(&fichier, "altéré").is_ok() {
                eprintln!("environnement privilégié : échec d'écriture non rejouable");
            }
            // Réactiver la génération déjà active est refusé, pointeur intact.
            assert!(matches!(
                store.activate(&id, |_| Ok(())),
                Err(IslansiaError::Conflict(_))
            ));
            assert_eq!(store.current().unwrap().unwrap().generation, id);
            // Le payload reste lisible : la génération publiée reste valide.
            store.validate_generation(&id).unwrap();
        }
    }

    #[test]
    fn inventaire_exact_refuse_fichier_et_repertoire_non_manifeste() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let manifest = store.stage(source.path(), components()).unwrap();
        let id = manifest.generation;
        let payload = generation_path(root.path(), &id, "payload");
        // Fichier supplémentaire : refusé, l'activation n'arrive jamais.
        std::fs::write(payload.join("intrus"), "non déclaré").unwrap();
        assert!(store.validate_generation(&id).is_err());
        assert!(store.activate(&id, |_| Ok(())).is_err());
        std::fs::remove_file(payload.join("intrus")).unwrap();
        // Répertoire supplémentaire : refusé lui aussi.
        std::fs::create_dir(payload.join("intrus_dir")).unwrap();
        assert!(store.validate_generation(&id).is_err());
        std::fs::remove_dir(payload.join("intrus_dir")).unwrap();
        store.validate_generation(&id).unwrap();
        store.activate(&id, |_| Ok(())).unwrap();
        assert_eq!(store.current().unwrap().unwrap().generation, id);
    }

    #[test]
    fn les_repertoires_manifestes_retrouves_a_l_inventaire() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(directory.path().join("shell/nested/vide")).unwrap();
        std::fs::write(directory.path().join("shell/island.plm"), "scene Test {}").unwrap();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let manifest = store.stage(directory.path(), components()).unwrap();
        for attendu in ["shell", "shell/nested", "shell/nested/vide"] {
            assert!(
                manifest.directories.contains(&PathBuf::from(attendu)),
                "{attendu}"
            );
        }
        // Un répertoire vide ne casse ni la validation ni l'inventaire exact.
        store.validate_generation(&manifest.generation).unwrap();
    }

    #[test]
    fn rollback_trouve_la_precedente_valide_malgre_une_active_corrompue() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let first = store.stage(source.path(), components()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let second = store.stage(source.path(), components()).unwrap();
        store.activate(&second.generation, |_| Ok(())).unwrap();
        // La génération ACTIVE est corrompue : current() la refuse, mais le
        // rollback ne doit plus en dépendre.
        let active = generation_path(root.path(), &second.generation, "payload/config.json");
        rendre_modifiable(&active);
        std::fs::write(&active, "corrompu").unwrap();
        assert!(store.current().is_err());
        let pointer = store
            .rollback_with_health_check(|payload| {
                assert!(payload.join("shell/island.plm").is_file());
                Ok(())
            })
            .unwrap();
        assert_eq!(pointer.generation, first.generation);
        assert_eq!(
            store.current().unwrap().unwrap().generation,
            first.generation
        );
    }

    #[test]
    fn rollback_saute_les_generations_corrompues_jusqu_a_une_valide() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let first = store.stage(source.path(), components()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let second = store.stage(source.path(), components()).unwrap();
        store.activate(&second.generation, |_| Ok(())).unwrap();
        let third = store.stage(source.path(), components()).unwrap();
        store.activate(&third.generation, |_| Ok(())).unwrap();
        // L'active (troisième) ET la précédente (deuxième) sont corrompues : le
        // rollback cherche la plus récente génération VALIDE restante.
        let corrompue_1 = generation_path(root.path(), &third.generation, "payload/config.json");
        rendre_modifiable(&corrompue_1);
        std::fs::write(&corrompue_1, "corrompu").unwrap();
        let corrompue_2 = generation_path(root.path(), &second.generation, "payload/config.json");
        rendre_modifiable(&corrompue_2);
        std::fs::write(&corrompue_2, "corrompu").unwrap();
        assert!(store.current().is_err());
        let pointer = store.rollback_with_health_check(|_| Ok(())).unwrap();
        assert_eq!(pointer.generation, first.generation);
    }

    #[test]
    fn rollback_sans_autre_generation_valide_refuse_et_laisse_le_pointeur() {
        let source = source();
        let root = tempfile::tempdir().unwrap();
        let store = GenerationStore::new(root.path());
        let first = store.stage(source.path(), components()).unwrap();
        store.activate(&first.generation, |_| Ok(())).unwrap();
        let active = generation_path(root.path(), &first.generation, "payload/config.json");
        rendre_modifiable(&active);
        std::fs::write(&active, "corrompu").unwrap();
        assert!(store.current().is_err());
        let erreur = store.rollback_with_health_check(|_| Ok(())).unwrap_err();
        assert!(
            matches!(
                &erreur,
                IslansiaError::InvalidState(message)
                    if message.contains("aucune génération valide antérieure")
            ),
            "{erreur}"
        );
        // Le pointeur n'a pas bougé : l'état (corrompu) reste rétablissable.
        assert_eq!(
            store.current_pointer().unwrap().unwrap().generation,
            first.generation
        );
    }
}
