//! Noyau Islansia : contrats, sécurité et logique sans dépendance au renderer.
//!
//! Les intégrations natives ne renvoient jamais un succès fictif. Une capacité
//! non détectée reste `Unknown` et une opération non implémentée retourne une
//! erreur typée `Unsupported`.

#![forbid(unsafe_code)]

pub mod adapter;
mod atomic;
pub mod capability;
pub mod color;
pub mod config;
pub mod detection;
pub mod error;
pub mod generation;
pub mod geometry;
pub mod hyprland;
pub mod launcher;
pub mod lyrics;
pub mod media;
pub mod plugin;
pub mod privacy;
pub mod safe_mode;
pub mod supervisor;

pub use error::{IslansiaError, Result};
