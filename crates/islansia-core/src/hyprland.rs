use crate::{IslansiaError, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HyprlandSockets {
    pub command: PathBuf,
    pub events: PathBuf,
}

/// Résolution officielle par instance. Aucun chemin historique `/tmp/hypr`.
pub fn sockets(runtime_dir: &Path, instance: &str) -> Result<HyprlandSockets> {
    if instance.is_empty()
        || instance.contains('/')
        || instance.contains('\\')
        || instance == "."
        || instance == ".."
    {
        return Err(IslansiaError::InvalidConfig(
            "identifiant d’instance Hyprland invalide".to_owned(),
        ));
    }
    let root = runtime_dir.join("hypr").join(instance);
    Ok(HyprlandSockets {
        command: root.join(".socket.sock"),
        events: root.join(".socket2.sock"),
    })
}

pub fn sockets_from_env() -> Result<HyprlandSockets> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or_else(|| {
        IslansiaError::InvalidConfig("XDG_RUNTIME_DIR absent".to_owned())
    })?;
    let instance = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").map_err(|_| {
        IslansiaError::InvalidConfig("HYPRLAND_INSTANCE_SIGNATURE absent".to_owned())
    })?;
    sockets(Path::new(&runtime), &instance)
}

/// Requête synchrone courte. La connexion commande n’est jamais conservée ;
/// seul un abonné distinct peut garder `.socket2.sock` ouvert.
pub fn command(socket: &Path, payload: &[u8], timeout: Duration) -> Result<Vec<u8>> {
    if payload.contains(&b'\n') || payload.len() > 4096 {
        return Err(IslansiaError::InvalidConfig(
            "commande IPC multiligne ou trop longue".to_owned(),
        ));
    }
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    stream.write_all(payload)?;
    stream.shutdown(std::net::Shutdown::Write)?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response)?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::thread;

    #[test]
    fn chemins_officiels_et_validation() {
        let paths = sockets(Path::new("/run/user/1000"), "abc123").unwrap();
        assert_eq!(
            paths.command,
            PathBuf::from("/run/user/1000/hypr/abc123/.socket.sock")
        );
        assert_eq!(
            paths.events,
            PathBuf::from("/run/user/1000/hypr/abc123/.socket2.sock")
        );
        assert!(sockets(Path::new("/run"), "../bad").is_err());
    }

    #[test]
    fn connexion_commande_courte_et_stderr_lue() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("command.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            stream.read_to_end(&mut request).unwrap();
            assert_eq!(request, b"j/workspaces");
            stream.write_all(b"[]").unwrap();
        });
        let response = command(&path, b"j/workspaces", Duration::from_secs(1)).unwrap();
        assert_eq!(response, b"[]");
        server.join().unwrap();
    }

    #[test]
    fn pas_de_commande_multiligne() {
        assert!(command(Path::new("/inexistant"), b"a\nb", Duration::from_secs(1)).is_err());
    }
}
