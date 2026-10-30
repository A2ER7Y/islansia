use crate::{IslansiaError, Result};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Temporaire 0600 au nom unique, `fsync`, renommage puis `fsync` du répertoire.
/// Le temporaire est retiré à chaque échec : un crash, un disque plein ou un
/// temporaire orphelin d’un autre processus ne bloque jamais l’écriture suivante.
pub(crate) fn write(path: &Path, payload: &[u8]) -> Result<()> {
    write_with(path, |file| file.write_all(payload))
}

pub(crate) fn write_with<F>(path: &Path, fill: F) -> Result<()>
where
    F: FnOnce(&mut File) -> std::io::Result<()>,
{
    let name = path
        .file_name()
        .ok_or_else(|| IslansiaError::InvalidState("écriture sans nom de fichier".to_owned()))?
        .to_string_lossy()
        .into_owned();
    let parent = match path.parent() {
        Some(parent) if parent.as_os_str().is_empty() => Path::new("."),
        Some(parent) => parent,
        None => {
            return Err(IslansiaError::InvalidState(
                "écriture sans répertoire parent".to_owned(),
            ))
        }
    };
    std::fs::create_dir_all(parent)?;
    let temporary = temporary_sibling(path, &name);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temporary)?;
    let written = fill(&mut file).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = written.and_then(|()| std::fs::rename(&temporary, path)) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error.into());
    }
    File::open(parent)?.sync_all()?;
    Ok(())
}

fn temporary_sibling(path: &Path, name: &str) -> PathBuf {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(
        ".{name}.{}-{sequence}-{nanos}.tmp",
        std::process::id()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(directory: &Path) -> Vec<String> {
        let mut names = std::fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        names.sort();
        names
    }

    #[test]
    fn ecriture_reussie_en_0600_sans_temporaire_restant() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("nested/state.json");
        write(&path, b"{}\n").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"{}\n");
        assert_eq!(entries(path.parent().unwrap()), vec!["state.json"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn disque_plein_simule_preserve_la_cible_et_retire_le_temporaire() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("current.json");
        std::fs::write(&path, "ancien").unwrap();
        let result = write_with(&path, |file| {
            file.write_all(b"{\"partiel\"")?;
            Err(std::io::Error::from_raw_os_error(28))
        });
        assert!(result.is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "ancien");
        assert_eq!(entries(directory.path()), vec!["current.json"]);
        write(&path, b"nouveau").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "nouveau");
    }

    #[test]
    fn temporaire_orphelin_d_un_ancien_processus_ne_bloque_pas() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.json");
        let pid = std::process::id();
        let orphans = [
            format!(".config.json.{pid}.tmp"),
            format!("config.{pid}.tmp"),
        ];
        for orphan in &orphans {
            std::fs::write(directory.path().join(orphan), "crash").unwrap();
        }
        write(&path, b"{}").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"{}");
        for orphan in &orphans {
            assert!(directory.path().join(orphan).exists());
        }
    }

    #[test]
    fn chemin_sans_nom_de_fichier_refuse() {
        assert!(write(Path::new("/"), b"{}").is_err());
    }
}
