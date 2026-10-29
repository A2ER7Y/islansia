use std::path::PathBuf;

/// Erreurs publiques du noyau. Aucune donnée privée n’est incluse dans les messages.
#[derive(Debug, thiserror::Error)]
pub enum IslansiaError {
    #[error("capacité indisponible pour {compositor}: {capability}")]
    Unsupported {
        compositor: &'static str,
        capability: String,
    },
    #[error("état invalide: {0}")]
    InvalidState(String),
    #[error("configuration invalide: {0}")]
    InvalidConfig(String),
    #[error("chemin refusé: {0}")]
    UnsafePath(PathBuf),
    #[error("conflit détecté: {0}")]
    Conflict(String),
    #[error("échec du contrôle de santé: {0}")]
    HealthCheck(String),
    #[error("échec d’entrée/sortie: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON invalide: {0}")]
    Json(#[from] serde_json::Error),
    #[error("TOML invalide: {0}")]
    Toml(#[from] toml::de::Error),
}

pub type Result<T> = std::result::Result<T, IslansiaError>;
