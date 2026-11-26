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
    /// Lignes de journal rédigées d'office par la liste blanche (format non
    /// déclaré) : visibilité de la dégradation honnête dans le markdown.
    #[serde(default)]
    pub allowlist_redacted_lines: usize,
}

/// Allowlist des journaux techniques (passe 26, §13.7 / #177) : le rapport
/// n'accepte que des lignes d'état DÉCLARÉES, produites par la sous-commande
/// `debug-report`. Le booléen marque le format libre (`tentative_n1` reprend
/// les lignes du rapport N2) ; les autres étiquettes suivent
/// `<étiquette> : état`. Toute ligne hors de ces formats est rédigée d'office
/// (`<redacted>`, jamais plantée : dégradation honnête) puis comptée — la
/// structure ne fuit pas, et le compteur rend la dégradation visible.
const PREFIXES_AUTORISES: &[(&str, bool)] = &[
    ("inventaire_preexistant", false),
    ("generations_valides", false),
    ("generation_courante", false),
    ("enregistrement_instance", false),
    ("enregistrement_superviseur", false),
    ("drapeau_arret_superviseur", false),
    ("rapport_n2", false),
    ("tentative_n1", true),
    // Manifeste d'instance (passe 46) : étiquettes d'état SEULEMENT — le
    // lanceur, la présence des processus et les NOMS des clés d'environnement
    // de la liste fermée du noyau ; JAMAIS une valeur (pid non plus, par
    // cohérence avec les autres étiquettes).
    ("instance_manifest", false),
    ("instance_lanceur", false),
    ("instance_pleamar", false),
    ("instance_pont", false),
    ("instance_environnement", false),
];

/// Une ligne de journal est acceptée uniquement si elle commence par un
/// préfixe déclaré suivi du séparateur attendu (` : ` pour les étiquettes,
/// espace seul pour les tentatives N1). Fail-closed : « ` : present »,
/// `inventaire_preexistantX : …` ou toute ligne libre sont refusés.
fn ligne_autorisee(ligne: &str) -> bool {
    PREFIXES_AUTORISES.iter().any(|(prefix, format_libre)| {
        if *format_libre {
            ligne.starts_with(&format!("{prefix} "))
        } else {
            ligne.starts_with(&format!("{prefix} : "))
        }
    })
}

impl DebugReport {
    /// Seuls des champs techniques DÉCLARÉS sont acceptés : versions, capacités,
    /// journaux d'état. Il n'existe volontairement aucun paramètre titre,
    /// parole, presse-papiers, secret ou chemin personnel. Chaque ligne de
    /// journal doit correspondre à un format de `PREFIXES_AUTORISES` ; une
    /// ligne hors liste blanche est rédigée d'office et comptée (dégradation
    /// honnête), les lignes autorisées passent ensuite par `redact_text`.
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
        privacy.insert("logs_allowlisted".to_owned(), true);
        let mut logs = Vec::with_capacity(technical_logs.len());
        let mut allowlist_redacted_lines = 0usize;
        for ligne in technical_logs {
            if ligne_autorisee(ligne) {
                logs.push(redact_text(ligne, home));
            } else {
                logs.push("<redacted>".to_owned());
                allowlist_redacted_lines += 1;
            }
        }
        Self {
            format: 1,
            created_at_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            product: "Islansia".to_owned(),
            versions: versions
                .into_iter()
                .map(|(key, value)| (redact_text(&key, home), redact_text(&value, home)))
                .collect(),
            capabilities,
            technical_logs: logs,
            privacy,
            allowlist_redacted_lines,
        }
    }

    /// Export markdown avec REFILTRAGE systématique (passe 26) : chaque
    /// section produite repasse par `redact_text` — défense en profondeur, un
    /// secret qui aurait échappé au filtre de collecte est rédigé à l'export.
    /// Le `home` est repassé à l'appel (jamais stocké dans le rapport).
    pub fn to_markdown(&self, home: Option<&str>) -> crate::Result<String> {
        let mut output = String::from("# Rapport de diagnostic Islansia\n\n");
        writeln!(output, "- Date Unix : {}", self.created_at_unix).expect("écriture dans String");
        output.push_str("- Données privées : non collectées ; chemins et secrets filtrés\n\n");
        output.push_str("## Versions\n\n");
        for (name, version) in &self.versions {
            writeln!(
                output,
                "- {} : `{}`",
                redact_text(name, home),
                redact_text(version, home)
            )
            .expect("écriture dans String");
        }
        if let Some(capabilities) = &self.capabilities {
            output.push_str("\n## Capacités\n\n```json\n");
            let json = serde_json::to_string_pretty(capabilities)?;
            for ligne in json.lines() {
                writeln!(output, "{}", redact_text(ligne, home)).expect("écriture dans String");
            }
            output.push_str("```\n");
        }
        output.push_str("\n## Journaux techniques filtrés\n\n");
        writeln!(
            output,
            "- lignes de journal hors liste blanche rédigées : {}",
            self.allowlist_redacted_lines
        )
        .expect("écriture dans String");
        output.push_str("\n```text\n");
        for line in &self.technical_logs {
            writeln!(output, "{}", redact_text(line, home)).expect("écriture dans String");
        }
        output.push_str("```\n");
        Ok(output)
    }
}

/// Clés sensibles : un mot commençant par `clé=`, `clé:` ou `--clé` ouvre une
/// valeur masquée. Si la valeur se poursuit sur la ligne (mots suivants),
/// TOUTE la fin de ligne est avalée dans un seul `<redacted>` — choix du
/// conseil Fable : un secret multi-mots (`title=Une Chanson Privée`) ne peut
/// pas être reconstitué mot à mot, on masque tout ce qui suit la clé.
const CLES_SENSIBLES: &[&str] = &[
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
];

/// Motifs de secret ENCLOS dans un mot plus large (pas en tête) :
/// `https://…?token=x`, `foo(password=y)` → le mot entier devient `<redacted>`.
const MOTIFS_SECRET_ENCLOSED: &[&str] = &[
    "password=",
    "passwd=",
    "token=",
    "secret=",
    "api_key=",
    "apikey=",
    "authorization:",
];

/// Séquences de chemin qui trahissent un chemin même ENCAPSULÉ au milieu d'un
/// mot (`cwd=/home/x/x.mp3`, `source file:/tmp/son.mp3`, `home=$HOME/bin`,
/// `<home>/sous/chemin` resté visible avant la passe 26) : le mot ENTIER
/// devient `<path>` — dégradation volontairement plus large que la seule
/// partie chemin, jamais plus étroite.
fn mot_chemin(mot: &str, minuscule: &str) -> bool {
    mot.starts_with('/')
        || minuscule.contains("file:/")
        || minuscule.contains("/home/")
        || minuscule.contains("$home")
        || minuscule.contains("<home>")
}

/// Redaction défensive au collecteur ET à l'export. La structure du rapport et
/// la liste blanche restent la protection principale : les données sensibles
/// n'y entrent jamais ; cette fonction est le filet mot à mot, appliquée ligne
/// par ligne (les sauts de ligne sont conservés).
pub fn redact_text(input: &str, home: Option<&str>) -> String {
    let input = home
        .filter(|home| !home.is_empty() && home != &"/")
        .map(|home| input.replace(home, "<home>"))
        .unwrap_or_else(|| input.to_owned());
    input
        .lines()
        .map(redact_ligne)
        .collect::<Vec<_>>()
        .join("\n")
}

fn redact_ligne(ligne: &str) -> String {
    let mots: Vec<&str> = ligne.split_whitespace().collect();
    let mut sortie: Vec<&str> = Vec::with_capacity(mots.len());
    for (index, mot) in mots.iter().enumerate() {
        let minuscule = mot.to_ascii_lowercase();
        if cle_sensible(mot) {
            // Clé connue : le mot est masqué ; si la valeur se poursuit sur la
            // ligne (mots suivants), TOUTE la fin de ligne est avalée dans le
            // même `<redacted>` — un secret multi-mots ne peut plus fuiter.
            sortie.push("<redacted>");
            if index + 1 < mots.len() {
                break;
            }
        } else if mot_chemin(mot, &minuscule) {
            sortie.push("<path>");
        } else if minuscule.contains("://") && mot.contains('@') {
            // Jeton sans clé : identifiants embarqués dans une URL
            // (https://user:pass@hôte) — le mot entier est masqué.
            sortie.push("<url>");
        } else if MOTIFS_SECRET_ENCLOSED
            .iter()
            .any(|motif| minuscule.contains(motif))
        {
            sortie.push("<redacted>");
        } else {
            sortie.push(mot);
        }
    }
    sortie.join(" ")
}

fn cle_sensible(mot: &str) -> bool {
    let minuscule = mot.to_ascii_lowercase();
    CLES_SENSIBLES.iter().any(|cle| {
        minuscule.starts_with(&format!("{cle}="))
            || minuscule.starts_with(&format!("{cle}:"))
            || minuscule.starts_with(&format!("--{cle}"))
    })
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
        // Les deux lignes sont hors liste blanche : rédigées d'office.
        assert_eq!(report.technical_logs, vec!["<redacted>", "<redacted>"]);
        assert_eq!(report.allowlist_redacted_lines, 2);
        let markdown = report.to_markdown(Some("/home/alice")).unwrap();
        for forbidden in ["alice", "hunter2", "MaChanson", "paroleSecrete", "abc"] {
            assert!(!markdown.contains(forbidden), "fuite: {forbidden}");
        }
    }

    #[test]
    fn allowlist_redige_les_lignes_hors_format_et_compte() {
        let logs = vec![
            "inventaire_preexistant : present".to_owned(),
            "annonce utilisateur title=SecretPrivé".to_owned(),
            "https://exemple.invalid/webhook".to_owned(),
            // Variantes piégées : séparateur faux ou préfixe collé → refusées.
            "inventaire_preexistant :present".to_owned(),
            "inventaire_preexistantX : present".to_owned(),
        ];
        let report = DebugReport::new(BTreeMap::new(), None, &logs, None);
        assert_eq!(
            report.technical_logs,
            vec![
                "inventaire_preexistant : present".to_owned(),
                "<redacted>".to_owned(),
                "<redacted>".to_owned(),
                "<redacted>".to_owned(),
                "<redacted>".to_owned(),
            ]
        );
        assert_eq!(report.allowlist_redacted_lines, 4);
        let markdown = report.to_markdown(None).unwrap();
        assert!(
            !markdown.contains("SecretPrivé"),
            "fuite hors liste blanche"
        );
        assert!(!markdown.contains("annonce"), "ligne entière rédigée");
        assert!(
            markdown.contains("lignes de journal hors liste blanche rédigées : 4"),
            "compteur absent : {markdown}"
        );
    }

    #[test]
    fn journal_autorise_recoit_la_redaction_renforcee() {
        let logs = vec![
            "tentative_n1 - route : échec title=Une Chanson Privée".to_owned(),
            "generations_valides : gen-1, gen-2".to_owned(),
            "generation_courante : gen-2".to_owned(),
        ];
        let report = DebugReport::new(BTreeMap::new(), None, &logs, None);
        assert_eq!(
            report.technical_logs[0],
            "tentative_n1 - route : échec <redacted>"
        );
        assert_eq!(
            report.technical_logs[1],
            "generations_valides : gen-1, gen-2"
        );
        assert_eq!(report.technical_logs[2], "generation_courante : gen-2");
        assert_eq!(report.allowlist_redacted_lines, 0);
    }

    #[test]
    fn refiltrage_a_lexport_absorbe_les_secrets_echappes_au_premier_filtre() {
        // Construit SANS `new` : le filtre de collecte n'a pas vu ces champs —
        // l'export doit quand même les rédiger (défense en profondeur).
        let mut versions = BTreeMap::new();
        versions.insert("module".to_owned(), "1.0 (token=abc123)".to_owned());
        let report = DebugReport {
            format: 1,
            created_at_unix: 0,
            product: "Islansia".to_owned(),
            versions,
            capabilities: None,
            technical_logs: vec![
                "etat : ok".to_owned(),
                "journal_semé password=hunter2fuite".to_owned(),
                "son /banc/home/secret.mp3".to_owned(),
            ],
            privacy: BTreeMap::new(),
            allowlist_redacted_lines: 0,
        };
        let markdown = report.to_markdown(Some("/banc/home")).unwrap();
        for fuite in ["hunter2fuite", "abc123", "/banc/home", "secret.mp3"] {
            assert!(!markdown.contains(fuite), "fuite : {fuite}");
        }
        // Les lignes saines restent lisibles après le refiltrage.
        assert!(markdown.contains("etat : ok"), "{markdown}");
        assert!(markdown.contains("journal_semé <redacted>"), "{markdown}");
        assert!(markdown.contains("son <path>"), "{markdown}");
        assert!(markdown.contains("1.0 <redacted>"), "{markdown}");
    }

    #[test]
    fn chemins_encapsules_masques_meme_en_milieu_de_mot() {
        assert_eq!(redact_text("cwd=/home/x/x.mp3", None), "<path>");
        assert_eq!(redact_text("cwd=/home/x/x.mp3", Some("/home/x")), "<path>");
        assert_eq!(
            redact_text("source file:/tmp/son.mp3 lue", None),
            "source <path> lue"
        );
        assert_eq!(redact_text("home=$HOME/bin", None), "<path>");
        assert_eq!(
            redact_text("échec <home>/sous/chemin.mp3", None),
            "échec <path>"
        );
        // Comportement sain conservé : chemin en début de mot = <path>, le
        // message N2 reste lisible (« échec <path> », jamais vide).
        assert_eq!(
            redact_text("échec /home/autre/chemin.mp3", None),
            "échec <path>"
        );
    }

    #[test]
    fn secrets_multi_mots_derriere_cle_connue_tous_masques() {
        assert_eq!(redact_text("title=Une Chanson Privée", None), "<redacted>");
        assert_eq!(
            redact_text("lecture title=Ma Chanson Secrète finie", None),
            "lecture <redacted>"
        );
        assert_eq!(redact_text("token=abc,def ghi", None), "<redacted>");
        // Valeur mono-mot : le mot seul est masqué, le reste de la ligne
        // reste lisible.
        assert_eq!(redact_text("échec token=abc", None), "échec <redacted>");
        assert!(!redact_text("title=Une Chanson Privée", None).contains("Chanson"));
    }

    #[test]
    fn jetons_sans_cle_dans_urls_et_bearer_masques() {
        assert_eq!(
            redact_text("appel https://user:hunter2@exemple.invalid/hook", None),
            "appel <url>"
        );
        assert_eq!(
            redact_text("webhook https://exemple.invalid/hook?token=abc123", None),
            "webhook <redacted>"
        );
        assert_eq!(
            redact_text("authorization: Bearer sk-test-abc", None),
            "<redacted>"
        );
        assert_eq!(
            redact_text("Authorization: Bearer sk-test-abc", None),
            "<redacted>"
        );
        // URL bénigne sans identifiants ni secret : conservée (lisibilité N2).
        assert_eq!(
            redact_text("miroir https://exemple.invalid/index", None),
            "miroir https://exemple.invalid/index"
        );
    }

    #[test]
    fn redaction_idempotente_pour_le_double_filtre_n2() {
        // Le rapport N2 est filtré à l'écriture puis re-filtré à la reprise
        // (DebugReport::new) et à l'export (to_markdown) : l'idempotence est
        // ce qui garde le rapport lisible sans réintroduire de fuite.
        let premiere = redact_text(
            "échec dans /home/alice/.config/kde token=abc",
            Some("/home/alice"),
        );
        assert_eq!(premiere, "échec dans <path> <redacted>");
        assert_eq!(redact_text(&premiere, Some("/home/alice")), premiere);
    }

    #[test]
    fn les_prefixes_du_manifeste_instance_sont_allowlistes_et_les_autres_refuses() {
        let logs = vec![
            "instance_manifest : present".to_owned(),
            "instance_lanceur : supervise".to_owned(),
            "instance_pleamar : present".to_owned(),
            "instance_pont : absent".to_owned(),
            "instance_environnement : wayland_display,xdg_runtime_dir".to_owned(),
            // Variantes piégées : préfixe collé ou séparateur faux → refusées.
            "instance_manifestX : present".to_owned(),
            "instance_manifest :present".to_owned(),
        ];
        let report = DebugReport::new(BTreeMap::new(), None, &logs, None);
        assert_eq!(report.technical_logs[..5], logs[..5]);
        assert_eq!(report.technical_logs[5], "<redacted>");
        assert_eq!(report.technical_logs[6], "<redacted>");
        assert_eq!(report.allowlist_redacted_lines, 2);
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
