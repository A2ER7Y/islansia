use crate::capability::CapabilitySet;
use crate::config::PrivacySettings;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebugReport {
    pub format: u32,
    pub created_at_unix: u64,
    pub product: String,
    pub versions: BTreeMap<String, String>,
    pub capabilities: Option<CapabilitySet>,
    pub technical_logs: Vec<String>,
    pub privacy: BTreeMap<String, bool>,
}

impl DebugReport {
    /// Seuls des champs techniques sont acceptés. Il n’existe volontairement
    /// aucun paramètre titre, parole, presse-papiers, secret ou chemin personnel.
    pub fn new(
        versions: BTreeMap<String, String>,
        capabilities: Option<CapabilitySet>,
        technical_logs: &[String],
        home: Option<&str>,
    ) -> Self {
        let mut privacy = BTreeMap::new();
        privacy.insert("paths_redacted".to_owned(), true);
        privacy.insert("secrets_redacted".to_owned(), true);
        privacy.insert("media_not_collected".to_owned(), true);
        privacy.insert("clipboard_not_collected".to_owned(), true);
        Self {
            format: 1,
            created_at_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            product: "Islansia".to_owned(),
            versions: versions
                .into_iter()
                .map(|(key, value)| (key, redact_text(&value, home)))
                .collect(),
            capabilities,
            technical_logs: technical_logs
                .iter()
                .map(|line| redact_text(line, home))
                .collect(),
            privacy,
        }
    }

    pub fn to_markdown(&self) -> crate::Result<String> {
        let mut output = String::from("# Rapport de diagnostic Islansia\n\n");
        writeln!(output, "- Date Unix : {}", self.created_at_unix).expect("écriture dans String");
        output.push_str("- Données privées : non collectées ; chemins et secrets filtrés\n\n");
        output.push_str("## Versions\n\n");
        for (name, version) in &self.versions {
            writeln!(output, "- {} : `{}`", name, version).expect("écriture dans String");
        }
        if let Some(capabilities) = &self.capabilities {
            output.push_str("\n## Capacités\n\n```json\n");
            output.push_str(&serde_json::to_string_pretty(capabilities)?);
            output.push_str("\n```\n");
        }
        output.push_str("\n## Journaux techniques filtrés\n\n```text\n");
        for line in &self.technical_logs {
            output.push_str(line);
            output.push('\n');
        }
        output.push_str("```\n");
        Ok(output)
    }
}

/// Redaction défensive au collecteur et à l’export. La structure du rapport
/// reste la protection principale : les données sensibles n’y entrent jamais.
pub fn redact_text(input: &str, home: Option<&str>) -> String {
    let input = home
        .filter(|home| !home.is_empty())
        .map(|home| input.replace(home, "<home>"))
        .unwrap_or_else(|| input.to_owned());
    input
        .split_whitespace()
        .map(|word| {
            let lower = word.to_ascii_lowercase();
            let sensitive_key = [
                "password",
                "passwd",
                "token",
                "secret",
                "api_key",
                "apikey",
                "title",
                "lyrics",
                "clipboard",
                "track_title",
                "authorization",
                "cookie",
            ]
            .iter()
            .any(|key| {
                lower.starts_with(&format!("{key}="))
                    || lower.starts_with(&format!("{key}:"))
                    || lower.starts_with(&format!("--{key}"))
            });
            if sensitive_key {
                "<redacted>"
            } else if word.starts_with('/') || word.starts_with("file://") {
                "<path>"
            } else if lower.contains("password=")
                || lower.contains("token=")
                || lower.contains("secret=")
                || lower.contains("authorization:")
            {
                "<redacted>"
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockVisibility {
    pub clock: bool,
    pub media_metadata: bool,
    pub lyrics: bool,
    pub notifications: bool,
    pub clipboard_preview: bool,
    pub limited_media_controls: bool,
}

pub fn lock_visibility(locked: bool, settings: &PrivacySettings) -> LockVisibility {
    if !locked {
        return LockVisibility {
            clock: true,
            media_metadata: true,
            lyrics: true,
            notifications: true,
            clipboard_preview: settings.clipboard_history,
            limited_media_controls: true,
        };
    }
    LockVisibility {
        clock: true,
        media_metadata: !settings.mask_media_on_lock,
        lyrics: !settings.mask_lyrics_on_lock,
        notifications: !settings.mask_notifications_on_lock,
        clipboard_preview: false,
        limited_media_controls: true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardDecision {
    Store,
    Ignore,
}

pub fn clipboard_decision(
    settings: &PrivacySettings,
    mime: &str,
    source_app: &str,
    sensitive_marker: bool,
    ignored_apps: &[String],
) -> ClipboardDecision {
    if !settings.clipboard_history
        || (settings.clipboard_text_only && !mime.eq_ignore_ascii_case("text/plain"))
        || sensitive_marker
        || ignored_apps.iter().any(|app| app == source_app)
    {
        return ClipboardDecision::Ignore;
    }
    ClipboardDecision::Store
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapport_filtre_chemins_secrets_titres_et_paroles() {
        let logs = vec![
            "failed /home/alice/private/song.mp3 password=hunter2".to_owned(),
            "title=MaChanson lyrics=paroleSecrete token=abc".to_owned(),
        ];
        let report = DebugReport::new(BTreeMap::new(), None, &logs, Some("/home/alice"));
        let markdown = report.to_markdown().unwrap();
        for forbidden in ["alice", "hunter2", "MaChanson", "paroleSecrete", "abc"] {
            assert!(!markdown.contains(forbidden), "fuite: {forbidden}");
        }
    }

    #[test]
    fn lock_masque_donnees_privees_par_defaut() {
        let visibility = lock_visibility(true, &PrivacySettings::default());
        assert!(visibility.clock);
        assert!(!visibility.media_metadata);
        assert!(!visibility.lyrics);
        assert!(!visibility.notifications);
        assert!(!visibility.clipboard_preview);
    }

    #[test]
    fn presse_papiers_refuse_contenu_sensible() {
        let settings = PrivacySettings {
            clipboard_history: true,
            ..PrivacySettings::default()
        };
        assert_eq!(
            clipboard_decision(&settings, "text/plain", "keepassxc", true, &[]),
            ClipboardDecision::Ignore
        );
        assert_eq!(
            clipboard_decision(&settings, "image/png", "viewer", false, &[]),
            ClipboardDecision::Ignore
        );
        assert_eq!(
            clipboard_decision(&settings, "text/plain", "editor", false, &[]),
            ClipboardDecision::Store
        );
    }

    #[test]
    fn les_logs_ne_contiennent_pas_de_champ_media_structure() {
        let json =
            serde_json::to_value(DebugReport::new(BTreeMap::new(), None, &[], None)).unwrap();
        assert!(json.get("media").is_none());
        assert!(json.get("clipboard").is_none());
    }
}
